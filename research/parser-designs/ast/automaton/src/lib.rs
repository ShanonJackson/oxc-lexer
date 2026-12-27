//! A token automaton for JavaScript with a builder behind it that turns what it says into `oxc_ast`.
//!
//! 1. The automaton (crate `lanes`) gives every token of the program a role: `(` is a call, a group, the parameters of a function; `=` assigns or begins a
//!    default value. It knows the depth of all brackets in advance, works on up to eight places of the file at a time and does not branch.
//! 2. `ast_common::leaves` makes the nodes of all names and literals, and of members like `a.b.c`, with a loop for each kind.
//! 3. `events` picks out the tokens that are more than a part of an operand: about every second one.
//! 4. The builder takes one step for each event. It has no decisions to make about the grammar, so a step does nothing but write a node, or finish one, and
//!    jump to the step of the next event. Which one that is depends on the event and on the place in the grammar, which is a table of steps.
//!
//! The automaton goes through the whole program first. Points 2 to 4 take turns, 128 or 448 tokens at a time.
//!
//! | file | contents |
//! |---|---|
//! | `lanes/` | the automaton: that of `joined::pda`, without what only its own tree needs |
//! | `build.rs` | the run of the builder over a file |
//! | `events.rs` | windows of tokens: their leaves and events, memory for their nodes |
//! | `comments.rs` | the comments of a window and the tokens that they belong to |
//! | `marks.rs` | comments that say something about a call or a function |
//! | `machine.rs` | what the steps share: the state in eleven registers, open brackets, memory, lists |
//! | `nodes.rs` | layouts of nodes, numbers of variants and operators |
//! | `tables.rs` | what to do about an event in each place of the grammar |
//! | `expressions.rs`, `patterns.rs`, `functions.rs`, `statements.rs`, `modules.rs` | the steps |
//!
//! A step writes a node where the bump pointer is, header and small fields in one store, and leaves the ends of the nodes that end with their last child to a
//! sweep over them when the function is complete (`settle!`). It asks for the address of the next step first (`ahead!`), so that a wrong guess of the processor
//! is found out early.
//!
//! What the automaton does not know is refused, for another parser to take over: what `joined` lists under its limits, and of the newer syntax decorators,
//! `accessor` and `using`.
#![feature(explicit_tail_calls, rust_preserve_none_cc)]
#![allow(incomplete_features, reason = "guaranteed tail calls still change")]
#![allow(unsafe_op_in_unsafe_fn, reason = "nearly every line of a step reads a lane or writes a node")]
#![allow(clippy::missing_safety_doc, reason = "all steps have the condition of `build`: the lanes are those of the program")]
#[macro_use]
mod machine;
mod build;
mod comments;
mod events;
mod expressions;
mod functions;
mod marks;
mod modules;
mod nodes;
mod patterns;
mod statements;
mod tables;

use ast_common::comments::{Marks, comments};
use ast_common::leaves::{Leaves, most};
use ast_common::program::program;
use ast_common::raw::Val;
use ast_common::{BEFORE, BEHIND, Design, Input};
use build::{Memory, build};
use lanes::pda::auto::Pda;
use lanes::tape::{Out, Tape};
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::Program;
use oxc_span::SourceType;

/// How much of the work is done, to see what each part takes.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Lanes,
    Leaves,
    Jumps,
    All,
}

pub struct Automaton {
    part: Part,
    lanes: Pda,
    out: Out,
    memory: Memory,
    /// Only for `Part::Leaves`.
    val: Vec<Val>,
    marks: Marks,
}

impl Automaton {
    fn new(part: Part) -> Self {
        Self { part, lanes: Pda::default(), out: Out::with_len(0), memory: Memory::default(), val: Vec::new(), marks: Marks::default() }
    }
}

impl Design for Automaton {
    fn name(&self) -> &'static str {
        match self.part {
            Part::Lanes => "lanes",
            Part::Leaves => "lanes+leaves",
            Part::Jumps => "lanes+leaves+jumps",
            Part::All => "automaton",
        }
    }
    fn about(&self) -> &'static str {
        match self.part {
            Part::Lanes => "the automaton alone, without a tree",
            Part::Leaves => "the automaton, and the names and literals of the tree",
            Part::Jumps => "the same, and a step for every operator, bracket and keyword that does nothing but jump to the next one",
            Part::All => "a token automaton for JavaScript, then a step for every operator, bracket and keyword that writes its node",
        }
    }
    fn takes(&self, source_type: SourceType) -> bool {
        // Whether a source is a script or a module has to be known.
        source_type.is_javascript() && !source_type.is_jsx() && !source_type.is_unambiguous()
    }
    fn parse<'a>(&mut self, input: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        let n = input.n;
        if self.out.role.len() < n + 64 {
            self.more_room(n);
        }
        // SAFETY: `Input` promises this much room around the kinds and zeros behind the text.
        let tape = unsafe {
            Tape {
                kinds: input.kinds,
                spans: input.spans,
                src: std::slice::from_raw_parts(input.text.as_ptr(), input.text.len() + 64),
                n,
                module: input.module(),
                pad: std::slice::from_raw_parts(input.kinds.as_ptr().sub(BEFORE), BEFORE + n + BEHIND),
            }
        };
        self.lanes.parse(&tape, &mut self.out).map_err(|e| e.0)?;
        // Steps look a few tokens ahead.
        self.out.role[n..n + 64].fill(0);
        if matches!(self.part, Part::Lanes | Part::Leaves) {
            return Ok(self.partly(input));
        }
        let ast = self.lanes.ast(&tape, self.out.role.as_ptr());
        // SAFETY: the lanes are those of the program.
        unsafe { if self.part == Part::Jumps { build::<true>(&mut self.memory, input, ast) } else { build::<false>(&mut self.memory, input, ast) } }
    }
}
impl Automaton {
    #[cold]
    #[inline(never)]
    fn more_room(&mut self, tokens: usize) {
        self.out = Out::with_len(2 * tokens);
    }

    /// An empty program instead of the real one, behind a part of the work.
    #[cold]
    #[inline(never)]
    fn partly<'a>(&mut self, input: &Input<'a, '_>) -> Program<'a> {
        let mut found = AVec::new_in(&input.allocator);
        if self.part == Part::Leaves {
            found = comments(input, &mut self.marks);
            if self.val.len() < input.n + 130 {
                self.val = vec![Val(0); 2 * input.n + 130];
            }
            let block = input.allocator.alloc_layout(std::alloc::Layout::from_size_align(most(input), 64).unwrap());
            // SAFETY: there is room for all of them.
            unsafe { Leaves::new(input, self.val.as_mut_ptr().add(2), block.as_ptr(), Vec::new()).all(input) }
        }
        program(input, found, AVec::new_in(&input.allocator), AVec::new_in(&input.allocator))
    }
}

/// The variants to compare, the best one first. With `AST_PARTS` in the environment also what does only a part of the work.
pub fn all() -> Vec<Box<dyn Design>> {
    let mut v: Vec<Box<dyn Design>> = vec![Box::new(Automaton::new(Part::All))];
    if std::env::var_os("AST_PARTS").is_some() {
        v.push(Box::new(Automaton::new(Part::Lanes)));
        v.push(Box::new(Automaton::new(Part::Leaves)));
        v.push(Box::new(Automaton::new(Part::Jumps)));
    }
    v
}
