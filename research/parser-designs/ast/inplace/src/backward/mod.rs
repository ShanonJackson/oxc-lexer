//! Block by block, first from right to left, then from left to right.
//!
//! 1. Leaves: names, literals and the members behind them, of this block and 64 tokens more.
//! 2. From right to left every token that opens something makes its node and takes its right side. The node becomes the value of its own last token. See
//!    `right.rs`.
//! 3. From left to right operators take their left side, which is the value of the token in front of them, and learn where they begin.
//! 4. Elements, then statements go from the token in front of a comma, closer or semicolon to the end of the list at their depth, and closers finish the lists.
//!
//! What a later block needs waits, sorted by the token that it waits for.
//!
//! | file | what it does |
//! |---|---|
//! | `builder.rs` | what all share: tokens, ends, values, what waits for a later block, memory |
//! | `lanes.rs` | which tokens take part in which pass, 64 at a time |
//! | `right.rs` | the pass from right to left, and the one that gives operators their left sides |
//! | `expressions.rs`, `functions.rs`, `statements.rs`, `modules.rs` | roles whose nodes no table can describe; statements also have the last pass |
//! | `lists.rs`, `patterns.rs` | elements, sequences and the lists that they are in |
//! | `marks.rs` | comments with a meaning |
pub mod builder;
pub mod expressions;
pub mod functions;
pub mod lanes;
pub mod lists;
pub mod marks;
pub mod modules;
pub mod patterns;
pub mod right;
pub mod statements;

use ast_common::comments::{Marks, comments};
use ast_common::kinds as k;
use ast_common::program::program;
use ast_common::{Design, Input};
use builder::{BEHIND, Builder, MOST, Memory, NO_SEMICOLON};
use joined::pda::auto::Pda;
use joined::roles::*;
use joined::tape::{Out, Tape};
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use oxc_span::SourceType;
use std::mem::MaybeUninit;

#[derive(Default)]
pub struct Backward {
    pda: Pda,
    out: Option<Out>,
    memory: Memory,
    marks: Marks,
    illegal: Vec<u32>,
}

impl Design for Backward {
    fn name(&self) -> &'static str {
        "inplace"
    }
    fn about(&self) -> &'static str {
        "the automaton for JavaScript, then the nodes from right to left, each at its last token"
    }
    fn takes(&self, source_type: SourceType) -> bool {
        // Whether a source is a script or a module has to be known.
        source_type.is_javascript() && !source_type.is_jsx() && !source_type.is_unambiguous()
    }
    fn parse<'a>(&mut self, input: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        self.run(input, MOST, &mut |_| {})
    }
}

/// The passes of `Backward::run`.
pub const PASSES: [&str; 9] = ["comments", "automaton", "leaves", "lanes", "right", "left", "elements", "statements", "program"];

impl Backward {
    /// Calls `mark` with the number of a pass whenever it begins. All but the first two take turns, `block` tokens at a time.
    pub fn run<'a>(&mut self, input: &Input<'a, '_>, block: usize, mark: &mut dyn FnMut(usize)) -> Result<Program<'a>, usize> {
        let n = input.n;
        mark(0);
        let mut comments = comments(input, &mut self.marks);
        mark(1);
        // SAFETY: `Input` promises this room around the kinds.
        let pad = unsafe { std::slice::from_raw_parts(input.kinds.as_ptr().sub(ast_common::BEFORE), ast_common::BEFORE + n + ast_common::BEHIND) };
        let tape = Tape { kinds: input.kinds, spans: input.spans, src: input.text.as_bytes(), n, module: input.module(), pad, own: &[] };
        let out = self.out.get_or_insert_with(|| Out::with_len(2 * n + BEHIND));
        if out.role.len() < n + BEHIND {
            *out = Out::with_len(2 * n + BEHIND);
        }
        self.pda.parse(&tape, out).map_err(|stop| stop.0)?;
        out.role[n..n + BEHIND].fill(CLOSE);
        mark(2);
        // SAFETY: the automaton has accepted the program, so that its lanes describe a tree; they have room in front and behind.
        unsafe {
            let ast = self.pda.ast(&tape, out.role.as_ptr());
            let mut w = Builder::new(*input, ast, out.role.as_mut_ptr(), &mut self.memory, std::mem::take(&mut self.illegal));
            if !self.marks.is_empty() {
                w.find_marked(&self.marks, comments.as_mut_slice());
            }
            let mut directives = MaybeUninit::<AVec<Directive>>::uninit();
            let mut body = MaybeUninit::<AVec<Statement>>::uninit();
            w.directives((input.kinds[0] == k::Hashbang) as usize, directives.as_mut_ptr().cast());
            while w.from < n {
                mark(2);
                w.begin((w.from + block).min(n));
                mark(3);
                w.look_ahead();
                mark(4);
                w.right_sides();
                w.mark_nodes();
                mark(5);
                w.left_sides();
                if w.to == n {
                    *w.closes.wrapping_add(n) = NO_SEMICOLON;
                }
                mark(3);
                w.look_back();
                mark(6);
                w.elements();
                w.sequences();
                mark(7);
                w.statements();
                w.next();
            }
            mark(8);
            w.end_of_program(body.as_mut_ptr().cast());
            self.illegal = std::mem::take(&mut w.leaves.illegal);
            if self.illegal.iter().any(|&t| !w.is_tagged(t as usize)) {
                return Err(self.illegal[0] as usize);
            }
            let program = program(input, comments, directives.assume_init(), body.assume_init());
            mark(9);
            Ok(program)
        }
    }
}

impl Builder<'_, '_, '_> {
    /// Whether the template that a part belongs to has a tag, and may contain any escapes.
    unsafe fn is_tagged(&self, t: usize) -> bool {
        let mut head = t;
        if matches!(self.role(t), TPL_MID | TPL_TAIL) {
            // SAFETY: a part that is not the first one stands in a bracket.
            let d = if self.is(t, TPL_MID) { self.deep(t) - 1 } else { self.deep(t) };
            head = joined::read::opener(self.depth, t, d as u8).unwrap_or(0);
        }
        matches!(self.role(head), TAGGED | TAG_HEAD)
    }
}
