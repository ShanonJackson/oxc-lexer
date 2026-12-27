//! The run of the builder over a file: memory, the first and the last step.
use crate::events::{self, Lists, Rest, Ring};
use crate::machine::*;
use crate::nodes::Blank;
use crate::tables::{JUMPS, PROGRAM};
use ast_common::Input;
use ast_common::kinds::Hashbang;
use ast_common::leaves::Leaves;
use ast_common::program::program;
use ast_common::raw::{self, Val};
use lanes::lean::Nodes;
use lanes::read::Ast;
use lanes::roles::*;
use lanes::tape::room;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::{Directive, Program, Statement};
use std::alloc::Layout;
use std::mem::{ManuallyDrop, transmute};

/// The automaton takes programs with up to 120 open brackets. A class opens a frame before its bracket.
const FRAMES: usize = 256;
/// A list takes at most 72 bytes for two tokens.
const LISTED: usize = 64;
const _: () = assert!(align_of::<Frame>() == 8 && size_of::<Frame>().is_multiple_of(8));

/// What stays from one program to the next. A small one runs through most of the code only once, and every line of it has to come from the second cache. So
/// what can stay where it is does, instead of being set up, moved and dropped for each program.
pub struct Memory {
    ring: Box<Ring>,
    frames: Vec<u64>,
    /// Lists under construction
    stack: Vec<u64>,
    ends: Vec<u64>,
    illegal: Vec<u32>,
    lists: Lists,
    cx: Box<Cx>,
}
impl Default for Memory {
    fn default() -> Self {
        let null = std::ptr::null_mut();
        let cx = Cx {
            ends: null,
            limit: null.cast(),
            kinds: null.cast(),
            role: null.cast(),
            arena: 0,
            rest: null.cast(),
            blank: Blank::default(),
            empty: [8, 0, 0, 0],
            scratch: [0; 4],
            nothing: Val(0),
            #[cfg(debug_assertions)]
            reserved: (null.cast(), null.cast(), null),
        };
        let frames = vec![0; FRAMES * size_of::<Frame>() / 8];
        Self { ring: Box::default(), frames, stack: Vec::new(), ends: Vec::new(), illegal: Vec::new(), lists: Lists::default(), cx: Box::new(cx) }
    }
}

/// The program, or the token at which it was refused. With `ONLY_JUMPS` it stays empty, because the steps do nothing.
///
/// # Safety
/// The lanes have to be those of the program.
pub unsafe fn build<'a, const ONLY_JUMPS: bool>(memory: &mut Memory, input: &Input<'a, '_>, ast: Ast) -> Result<Program<'a>, usize> {
    let n = input.n;
    room(&mut memory.stack, (LISTED * n + 4096) / 8);
    room(&mut memory.ends, 2 * n + 64);
    let arena = raw::arena(input.allocator);
    let val = memory.ring.start();
    let text = input.allocator.alloc_layout(Layout::from_size_align_unchecked(input.tokens.cooked_bytes().len() + 64, 64)).as_ptr();
    // Nothing of this outlives the function, except for what lies in the arena.
    let (lasting, ast) = (transmute::<&Input, &'static Input<'static, 'static>>(input), transmute::<Ast, Ast<'static>>(ast));
    let lists = &raw mut memory.lists;
    let leaves = Leaves::new(lasting, val, text, std::mem::take(&mut memory.illegal));
    let mut rest = ManuallyDrop::new(Rest::new(lasting, ast, leaves, &mut *lists));
    let rest: *mut Rest = &raw mut *rest;
    let cx = &raw mut *memory.cx;
    (*cx).ends = memory.ends.as_mut_ptr();
    #[cfg(debug_assertions)]
    {
        ((*cx).reserved.1, (*cx).reserved.2) = (memory.stack.as_ptr().cast::<u8>().add(LISTED * n + 4096), memory.ends.as_ptr().add(2 * n + 64));
    }
    (*cx).kinds = input.kinds.as_ptr();
    (*cx).role = ast.role;
    (*cx).arena = arena;
    (*cx).empty[2] = arena;
    (*cx).rest = rest;
    // The leaf pass has written it.
    (*cx).nothing = *val.sub(1);

    let base = memory.stack.as_mut_ptr().cast::<u8>();
    let null = std::ptr::null_mut();
    let first = (input.kinds[0] == Hashbang) as usize;
    let mut z = St {
        ev: std::ptr::null(),
        i: 0,
        val,
        spans: input.spans.as_ptr().cast(),
        bump: null,
        hole: null,
        fp: memory.frames.as_mut_ptr().cast(),
        top: base.add(16),
        tab: PROGRAM.as_ptr(),
        cx,
        pending: 0,
    };
    frame!(z).base = base;
    frame!(z).list = PROGRAM.as_ptr();
    frame!(z).ends = memory.ends.as_mut_ptr();
    frame!(z).token = first;
    empty!(z, (&raw mut (*rest).directives).cast());
    events::new_block(&mut z, 0);
    begin!(z, base, first);
    if ONLY_JUMPS {
        z.tab = JUMPS.as_ptr();
        empty!(z, (&raw mut (*rest).body).cast());
        (*rest).lists.waiting.never = true;
    }
    events::refill(&mut z);
    let end = pass(z.ev, z.i, z.val, z.spans, z.bump, z.hole, z.fp, z.top, z.tab, z.cx, z.pending);

    let rest = &mut *rest;
    let wrong = if end == DONE_WELL { illegal_template(rest) } else { Some(end) };
    // What was taken comes back, and nothing else in `rest` would have to be dropped.
    std::ptr::write(&mut memory.illegal, std::ptr::read(&rest.leaves.illegal));
    if let Some(token) = wrong {
        return Err(token);
    }
    rest.comments.rest(input, &mut rest.lists.marks);
    if unlikely(!rest.lists.marks.is_empty()) {
        rest.lists.waiting.add(&mut rest.lists.marks, &rest.ast);
    }
    if unlikely(rest.lists.waiting.next < n) {
        rest.lists.waiting.apply(&mut rest.comments.list, n, rest.leaves.val);
    }
    crate::modules::number_defaults(&rest.lists.defaults);
    let directives = transmute::<[u64; 3], AVec<Directive>>(rest.directives);
    Ok(program(input, std::ptr::read(&rest.comments.list), directives, transmute::<[u64; 3], AVec<Statement>>(rest.body)))
}

/// A template may hold illegal escapes only behind a tag: the first one that does not stand there.
fn illegal_template(rest: &Rest) -> Option<usize> {
    if rest.leaves.illegal.is_empty() { None } else { find_illegal(rest) }
}
#[cold]
#[inline(never)]
fn find_illegal(rest: &Rest) -> Option<usize> {
    let mut illegal = rest.leaves.illegal.iter().map(|&i| i as usize).peekable();
    let last = *rest.leaves.illegal.last()? as usize;
    // The roles of the first parts of the templates that are open
    let mut heads = Vec::new();
    (0..=last).find(|&i| {
        let role = rest.ast.role(i);
        let head = match role {
            TPL_MID => heads.last().copied(),
            TPL_TAIL => heads.pop(),
            _ => Some(role),
        };
        if matches!(role, TPL_HEAD | TAG_HEAD) {
            heads.push(role);
        }
        illegal.next_if_eq(&i).is_some() && !matches!(head, Some(TAGGED | TAG_HEAD))
    })
}
