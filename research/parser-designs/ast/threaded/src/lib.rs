//! Recursive descent for JavaScript, JSX and TypeScript in steps that jump to each other, writing the tree of `oxc_ast`.
//!
//! See `engine.rs`, and `ambient.rs` for declaration files, which ordinary functions read. Guaranteed tail calls and the calling convention `preserve_none` are
//! both unstable: `RUSTC_BOOTSTRAP=1`.
#![recursion_limit = "256"]
#![allow(unsafe_op_in_unsafe_fn, unused_unsafe, non_upper_case_globals, private_interfaces, incomplete_features, unused_doc_comments, clippy::missing_safety_doc)]
#![feature(explicit_tail_calls, rust_cold_cc, rust_preserve_none_cc)]
mod ambient;
mod declarations;
mod engine;
mod jsx;
mod lists;
mod names;
mod rare;
mod simd;
mod types;
mod window;

use ast_common::comments::{Marks, comments};
use ast_common::kinds::{Eof, Hashbang, KwAwait, TemplateHead, TemplateNoSub, TemplateTail};
use ast_common::leaves::{Leaves, most};
use ast_common::program::program;
use ast_common::raw::{arena, give_back};
use ast_common::{Design, Input};
use engine::{AHEAD, AHEAD_HERE, AMBIENT, ANY, AWAIT_CTX, AWAITS, Core, FRONT, IN, MODULE, NO, RETURN_CTX, RING, ROOM, Turned, UNDECIDED, VALUES};
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::{CommentContent, Directive, Program, Statement};
use oxc_span::SourceType;
use std::alloc::Layout;
use window::Window;

/// What each part of the work takes, for the program that looks at that: comments, room, leaves, lanes, engine, end.
#[cfg(feature = "clock")]
pub static mut CLOCK: [u64; 8] = [0; 8];
/// What the engine has spent on leaves and classes, which is not its own work
#[cfg(feature = "clock")]
pub static mut INSIDE: u64 = 0;
macro_rules! lap { ($t:ident, $i:literal) => {
    #[cfg(feature = "clock")]
    {
        let now = core::arch::x86_64::_rdtsc();
        CLOCK[$i] += now - $t;
        $t = now;
    }
}; }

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
    applied: Vec<((u32, u32), CommentContent)>,
    vain: Vec<(u32, u32)>,
    turns: Vec<Turned>,
    known: Vec<u32>,
    parens: Vec<lists::Paren>,
    /// The lanes of long programs
    window: Window,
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
        if 2 * (n + 3 * RING) > VALUES {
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
        #[cfg(feature = "clock")]
        let mut t = core::arch::x86_64::_rdtsc();
        let window = if cfg!(not(feature = "plain")) && (n + 128 > RING || self.window.is_there()) { self.window.room(n) } else { None };
        let room = if window.is_some() || cfg!(feature = "checks") { ROOM } else { usize::MAX };
        let core = window.unwrap_or_else(|| at_least(&mut self.lanes, (FRONT + VALUES) / 8 + n + 128).cast()).cast::<Core>();
        let base = core.cast::<u8>().add(FRONT);
        // The lists of at least four entries that `spread` takes begin in front of it.
        let stack = at_least(&mut self.stack, 24 * (n + 64) + 8).add(8);
        lap!(t, 0);
        let mut comments = comments(input, &mut self.marks);
        lap!(t, 1);
        // Declarations are read by functions that make the leaves themselves, unless a comment says something about one or the lexer has found something wrong.
        let functions = input.dts() && self.marks.is_empty() && input.tokens.diagnostics().is_empty();
        // The leaves go up from the middle of the block, everything else goes down from there. The functions need no room for leaves, except where they start
        // the steps, and then `prepare` finds some; so the nodes of all files lie in the same place, at the end of the arena, and there is a good chance that it
        // is in the cache.
        let nodes = NODES * (n + 16);
        let size = if functions { nodes } else { nodes + most(input) };
        let block = input.allocator.alloc_layout(Layout::from_size_align_unchecked(size, 64)).as_ptr();
        let memory = block.add(nodes);

        let leaves_from = if functions { std::ptr::null_mut() } else { memory };
        let mut leaves = Leaves::new(input, base.add(VALUES).cast(), leaves_from, std::mem::take(&mut self.illegal));
        let kinds = input.kinds.as_ptr();
        let ts = input.ts();
        let lost = stack.add(16 * (n + 64));
        *lost = 0;
        self.tagged.clear();
        self.applied.clear();
        self.vain.clear();
        self.turns.clear();
        self.known.clear();
        self.parens.clear();
        // What stands for the end behind an error
        *base.cast::<u16>().sub(1) = engine::END;
        core.write(Core {
            #[cfg(feature = "checks")]
            ends: (block, stack.add(16 * n + 512), stack.add(24 * n + 1024)),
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
            bump: memory,
            top: stack,
            end: stack,
            lost: lost.add(2),
            base,
            marks: &raw mut self.marks,
            comments: comments.as_mut_ptr(),
            comment_count: comments.len(),
            escapes: true,
            tagged: &raw mut self.tagged,
            applied: &raw mut self.applied,
            vain: &raw mut self.vain,
            reached: 0,
            floor: engine::address().saturating_sub(STACK),
            ready: 0,
            made: 0,
            leaves: &raw mut leaves,
            input: (&raw const *input).cast(),
            next_mark: 0,
            low: 0,
            room,
            far: 0,
            turns: &raw mut self.turns,
            known: &raw mut self.known,
            parens: &raw mut self.parens,
            ahead: if functions { AHEAD_HERE } else { AHEAD },
            unusual: false,
            refused: false,
        });
        lap!(t, 2);
        let first = (*kinds == Hashbang) as usize;
        if functions {
            #[cfg(feature = "clock")]
            {
                INSIDE = 0;
            }
            let s = &mut *core.cast::<Core<false>>();
            let end = s.declarations(first, ctx | IN);
            if s.err == NO && input.kinds[end] != Eof {
                s.fail(end);
            }
            s.end = s.top;
        } else {
            (*core).prepare(AHEAD);
            // If the leaves are not all there yet, there can be more of these.
            (*core).escapes = n > AHEAD || !leaves.illegal.is_empty();
            #[cfg(feature = "clock")]
            {
                t = core::arch::x86_64::_rdtsc();
                INSIDE = 0;
            }
            engine::run(core, first, stack, stack);
            #[cfg(feature = "checks")]
            assert!(leaves.bump as usize + 256 <= memory as usize + most(input), "the leaves take more than has been counted");
        }
        lap!(t, 6);
        #[cfg(feature = "clock")]
        {
            CLOCK[6] -= INSIDE;
        }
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
            untagged(input.kinds, &illegal, &mut self.tagged).unwrap_or(NO)
        };
        self.illegal = illegal;
        if err != NO {
            give_back(input.allocator, block, block.add(size));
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
        give_back(input.allocator, block, s.bump);
        let program = program(input, comments, directives, body);
        lap!(t, 7);
        (Ok(program), found)
    }
}
/// The first of the parts of templates with illegal escapes whose template has no tag in front of it. `tagged` has the first tokens of those that have one.
fn untagged(kinds: &[u8], illegal: &[u32], tagged: &mut [u32]) -> Option<usize> {
    let last = *illegal.last()? as usize;
    // What has been read again stands there twice.
    tagged.sort_unstable();
    let mut has_tag = false;
    let mut around = Vec::new();
    let mut illegal = illegal.iter().map(|&i| i as usize);
    let mut next = illegal.next();
    for (i, &kind) in kinds[..=last].iter().enumerate() {
        match kind {
            TemplateNoSub | TemplateHead => {
                around.push(has_tag);
                has_tag = tagged.binary_search(&(i as u32)).is_ok();
            }
            _ => {}
        }
        if next == Some(i) {
            if !has_tag {
                return next;
            }
            next = illegal.next();
        }
        if matches!(kind, TemplateNoSub | TemplateTail) {
            has_tag = around.pop().unwrap_or(false);
        }
    }
    None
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
