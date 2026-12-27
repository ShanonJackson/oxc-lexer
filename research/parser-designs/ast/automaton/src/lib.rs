//! The automaton for JavaScript.
use ast_common::comments::comments;
use ast_common::leaves::{Leaves, most};
use ast_common::program::program;
use ast_common::raw::Val;
use ast_common::{BEFORE, BEHIND, Design, Input};
use joined::pda::auto::Pda;
use joined::tape::{Out, Tape};
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::Program;
use oxc_span::SourceType;

/// How much of the work is done, to see what each part takes.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Part {
    Lanes,
    Leaves,
    All,
}

pub struct Automaton {
    part: Part,
    lanes: Pda,
    out: Out,
    val: Vec<Val>,
    illegal: Vec<u32>,
}

impl Automaton {
    fn new(part: Part) -> Self {
        Self { part, lanes: Pda::default(), out: Out::with_len(0), val: Vec::new(), illegal: Vec::new() }
    }
}

impl Design for Automaton {
    fn name(&self) -> &'static str {
        match self.part {
            Part::Lanes => "lanes",
            Part::Leaves => "lanes+leaves",
            Part::All => "automaton",
        }
    }
    fn about(&self) -> &'static str {
        "the automaton for JavaScript"
    }
    fn takes(&self, source_type: SourceType) -> bool {
        source_type.is_javascript() && !source_type.is_jsx()
    }
    fn parse<'a>(&mut self, input: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        let n = input.n;
        if self.out.role.len() < n + 64 {
            self.out = Out::with_len(2 * n);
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
                own: &[],
            }
        };
        self.lanes.parse(&tape, &mut self.out).map_err(|e| e.0)?;
        if self.part == Part::Lanes {
            return Ok(program(input, AVec::new_in(&input.allocator), AVec::new_in(&input.allocator), AVec::new_in(&input.allocator)));
        }
        let mut marks = Default::default();
        let comments = comments(input, &mut marks);
        if self.val.len() < n + 130 {
            self.val = vec![Val(0); 2 * n + 130];
        }
        let block = input.allocator.alloc_layout(std::alloc::Layout::from_size_align(most(input), 64).unwrap());
        // SAFETY: there is room for all of them.
        unsafe {
            let mut l = Leaves::new(input, self.val.as_mut_ptr().add(2), block.as_ptr(), std::mem::take(&mut self.illegal));
            l.all(input);
            self.illegal = l.illegal;
        }
        if self.part == Part::Leaves {
            return Ok(program(input, comments, AVec::new_in(&input.allocator), AVec::new_in(&input.allocator)));
        }
        Err(0)
    }
}

/// The variants to compare, the best one first. With `AST_PARTS` in the environment also what does only a part of the work.
pub fn all() -> Vec<Box<dyn Design>> {
    let mut v: Vec<Box<dyn Design>> = vec![Box::new(Automaton::new(Part::All))];
    if std::env::var_os("AST_PARTS").is_some() {
        v.push(Box::new(Automaton::new(Part::Lanes)));
        v.push(Box::new(Automaton::new(Part::Leaves)));
    }
    v
}
