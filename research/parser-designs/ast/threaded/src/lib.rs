//! Recursive descent for JavaScript, JSX and TypeScript in steps that jump to each other, writing the tree of `oxc_ast`.
//!
//! See `engine.rs`. Guaranteed tail calls and the calling convention `preserve_none` are both unstable: `RUSTC_BOOTSTRAP=1`.
#![recursion_limit = "256"]
#![allow(unsafe_op_in_unsafe_fn, unused_unsafe, non_upper_case_globals, private_interfaces, incomplete_features, unused_doc_comments, clippy::missing_safety_doc)]
#![feature(explicit_tail_calls, rust_preserve_none_cc)]
mod declarations;
mod engine;
mod jsx;
mod lists;
mod rare;
mod simd;
mod types;

use ast_common::comments::{Marks, comments};
use ast_common::kinds::{Hashbang, KwAwait, TemplateHead, TemplateMiddle, TemplateNoSub, TemplateTail};
use ast_common::leaves::{Leaves, most};
use ast_common::program::program;
use ast_common::raw::{Val, arena};
use ast_common::{Design, Input};
use engine::{AMBIENT, ANY, AWAIT_CTX, AWAITS, Core, FRONT, MODULE, NO, RETURN_CTX, UNDECIDED, VALUES};
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::{Directive, Program, Statement};
use oxc_span::SourceType;
use std::alloc::Layout;

/// The most bytes that nodes take for each token, those of leaves not counted: `a(){}` is a method, a function, its parameters and its body.
const NODES: usize = 256;

#[derive(Default)]
pub struct Threaded {
    /// `Core`, the classes of the tokens and their values. Most of it is never touched.
    lanes: Vec<u64>,
    /// What waits, and behind that the values that others have taken the place of.
    stack: Vec<u64>,
    marks: Marks,
    illegal: Vec<u32>,
    tagged: Vec<u32>,
    vain: Vec<(u32, u32)>,
}

/// How much of the processor's stack a program may use. Of the grammar only types, patterns, JSX and what is rare need it.
const STACK: usize = 5 << 20;

fn at_least(v: &mut Vec<u64>, words: usize) -> *mut u64 {
    if v.capacity() < words {
        *v = Vec::with_capacity(words);
    }
    v.as_mut_ptr()
}

impl Threaded {
    /// Finds out what a source is that may be a script or a module, and has been read as a module.
    #[inline(never)]
    unsafe fn decide<'a>(&mut self, input: &Input<'a, '_>, mut tree: Result<Program<'a>, usize>, found: u32) -> Result<Program<'a>, usize> {
        let mut module = found & MODULE != 0;
        // `await` can be a name in a script. If the text makes sense in both ways, it is one.
        if !module && (found & AWAITS != 0 || tree.is_err() && input.kinds[..input.n].contains(&KwAwait)) {
            match self.tree(input, true) {
                (Ok(script), found) if found & MODULE == 0 => tree = Ok(script),
                _ => module = true,
            }
        }
        let mut program = tree?;
        program.source_type = program.source_type.with_module(module).with_script(!module);
        Ok(program)
    }

    /// The tree, and what tells whether it is that of a module. If the source type does not say it, the source is read as one unless `script` is set.
    ///
    /// # Safety
    /// The input has to be as `Input::new` makes it.
    unsafe fn tree<'a>(&mut self, input: &Input<'a, '_>, script: bool) -> (Result<Program<'a>, usize>, u32) {
        let n = input.n;
        // The classes lie in front of the values and take two bytes each.
        if 2 * (n + 64) > VALUES {
            return (Err(n), 0);
        }
        let source_type = input.source_type;
        let undecided = source_type.is_unambiguous();
        let mut ctx = ANY;
        if undecided {
            ctx |= if script { UNDECIDED } else { UNDECIDED | AWAIT_CTX };
        } else if source_type.is_module() {
            ctx |= AWAIT_CTX;
        } else if source_type.is_commonjs() {
            // It is the body of a function.
            ctx |= RETURN_CTX;
        }
        if input.dts() {
            ctx |= AMBIENT;
        }
        let core = at_least(&mut self.lanes, (FRONT + VALUES) / 8 + n + 128).cast::<Core>();
        let base = core.cast::<u8>().add(FRONT);
        let stack = at_least(&mut self.stack, 24 * (n + 64));
        let mut comments = comments(input, &mut self.marks);
        let memory = input.allocator.alloc_layout(Layout::from_size_align_unchecked(most(input) + NODES * (n + 16), 64)).as_ptr();

        let val = base.add(VALUES).cast::<Val>();
        let mut leaves = Leaves::new(input, val, memory, std::mem::take(&mut self.illegal));
        leaves.all(input);
        // Behind the last token the engine looks at the values of a few more, which have to be those of no operand.
        for i in 0..16 {
            *val.add(n.next_multiple_of(64) + i) = *val.sub(1);
            if n + i < n.next_multiple_of(64) {
                *val.add(n + i) = *val.sub(1);
            }
        }
        engine::shift(val.sub(2).cast(), n.next_multiple_of(64) + 18);
        let kinds = input.kinds.as_ptr();
        let ts = input.ts();
        if ts {
            engine::lanes::<true>(kinds, base.cast(), n);
        } else {
            engine::lanes::<false>(kinds, base.cast(), n);
        }
        for m in &self.marks.list {
            *base.cast::<u16>().add(m.token as usize) = (engine::c::MARK | engine::SELF) as u16 | 1 << 8;
        }
        let lost = stack.add(16 * (n + 64));
        *lost = 0;
        self.tagged.clear();
        self.vain.clear();
        core.write(Core {
            k: kinds,
            arena: arena(input.allocator),
            spans: input.spans.as_ptr().cast(),
            src: input.text.as_ptr(),
            n,
            ctx,
            module: input.module() || undecided,
            found: 0,
            ts,
            jsx: input.jsx(),
            dts: input.dts(),
            marked: !self.marks.is_empty(),
            arrow_start: 0,
            arrow_types: 0,
            arrow_returns: 0,
            arrow_async: false,
            inside: 0,
            nameless: NO,
            first: 0,
            slot: 0,
            this: 0,
            member: Default::default(),
            covers: 0,
            cover: 0,
            err: NO,
            bump: leaves.bump,
            top: stack,
            end: stack,
            lost: lost.add(2),
            base,
            marks: &raw mut self.marks,
            comments: comments.as_mut_ptr(),
            comment_count: comments.len(),
            escapes: !leaves.illegal.is_empty(),
            tagged: &raw mut self.tagged,
            vain: &raw mut self.vain,
            reached: 0,
            floor: engine::address().saturating_sub(STACK),
        });
        let first = (*kinds == Hashbang) as usize;
        engine::run(core, first, stack);
        let s = &mut *core;
        if undecided && s.err == NO && s.has_module(stack) {
            s.found |= MODULE;
        }
        let found = s.found;
        let illegal = std::mem::take(&mut leaves.illegal);
        let err = if s.err != NO {
            s.err
        } else if s.floor == NO {
            n
        } else if s.covers != 0 {
            s.cover
        } else {
            illegal.iter().map(|&i| i as usize).find(|&i| !self.tagged.contains(&(head(input.kinds, i) as u32))).unwrap_or(NO)
        };
        self.illegal = illegal;
        if err != NO {
            return (Err(err), found);
        }

        // `"use strict"` and the like, then the statements
        let mut lists = [0u64; 6];
        let to = lists.as_mut_ptr().cast::<u8>();
        let top = s.end;
        s.top = top;
        let mut from = stack;
        if input.kinds[first] == ast_common::kinds::String {
            from = s.directives(stack, top, to);
        } else {
            s.vector(to, std::ptr::null(), 0);
        }
        s.enums(from, to.add(24));
        // SAFETY: both are vectors in the arena of this allocator.
        let directives = lists.as_ptr().cast::<AVec<'a, Directive<'a>>>().read();
        let body = lists.as_ptr().add(3).cast::<AVec<'a, Statement<'a>>>().read();
        (Ok(program(input, comments, directives, body)), found)
    }
}
/// The token that starts the template which token `i` is a part of.
fn head(kinds: &[u8], mut i: usize) -> usize {
    let mut depth = 0;
    loop {
        match kinds[i] {
            TemplateNoSub if depth == 0 => return i,
            TemplateTail => depth += 1,
            TemplateHead if depth <= 1 => return i,
            TemplateHead => depth -= 1,
            TemplateMiddle if depth == 0 => depth = 1,
            _ => {}
        }
        i -= 1;
    }
}

impl Design for Threaded {
    fn name(&self) -> &'static str {
        "threaded"
    }
    fn about(&self) -> &'static str {
        "recursive descent in steps that jump to each other"
    }
    fn takes(&self, _: SourceType) -> bool {
        true
    }
    fn parse<'a>(&mut self, input: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        // SAFETY: the input was made by `Input::new`.
        unsafe {
            let (tree, found) = self.tree(input, false);
            if input.source_type.is_unambiguous() { self.decide(input, tree, found) } else { tree }
        }
    }
}

/// The variants to compare, the best one first.
pub fn all() -> Vec<Box<dyn Design>> {
    vec![Box::new(Threaded::default())]
}
