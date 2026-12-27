//! What all loops and handlers share: the lanes of the automaton, values and places, the ends of nodes, memory.
//!
//! `val[s]` is the value that begins with token `s`. For names and literals the leaf pass has written it, with all members behind it (`a.b.c`). Whatever has a
//! first token of its own puts its node there. An operator behind an operand finds the token `p` in front of its left side: the nearest one on its left whose
//! right side it does not end. It moves `val[p + 1]` into its node and puts itself there. So there is no stack of operands.
//!
//! Every token that waits for something on its right has a place for it, 16 bytes in a finished node or in a list. When all operators of a block of tokens have
//! had their turn, `val[t + 1]` is copied to `place[t]`. If the right side goes on in the next block, `turn` changes the place as well.
use super::lanes::{BOUNDS, Carry, MOST_TOKENS, Masks, NO_RIGHT};
use super::lists::{DEPTHS, Lists};
use crate::nodes::*;
use ast_common::Input;
use ast_common::leaves::{Leaves, id};
use ast_common::raw::{Val, head, vector};
use joined::lean::Nodes;
use joined::read::Ast;
use joined::roles::*;
use joined::simd::{b, ld, likely, mask, sub, unlikely};
use std::alloc::Layout;

/// What is open at one depth.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Frame {
    /// The last `case`, and where the last one of its `switch` ends.
    pub case: *mut u8,
    pub last: u32,
    /// The closer of the last body of a class.
    pub class_end: u32,
    /// The class that has or will have its body at this depth.
    pub class: *mut u8,
    /// The last `try`.
    pub attempt: *mut u8,
    /// A statement that is the last part of another one: its first token and its last one.
    pub known: (u32, u32),
    /// The closer of the last bracket that somebody has asked about, and its role.
    pub bracket: (u32, u8),
}

/// The search for the end of a right side, remembered by depth and level: from which token and up to where.
#[derive(Clone, Copy)]
pub struct Found {
    file: u32,
    spans: [(u32, u32); 16],
}

/// What is kept from file to file.
pub struct Memory {
    pub val: Vec<Val>,
    pub place: Vec<usize>,
    pub limit: Vec<u8>,
    pub seek: Vec<u8>,
    /// Of one block
    pub flags: Box<[u8; MOST_TOKENS + 128]>,
    pub masks: Box<[Masks; MOST_TOKENS / 64]>,
    pub tokens: Box<[i32; MOST_TOKENS + 64]>,
    pub opens: Box<[i32; MOST_TOKENS + 64]>,
    pub vectors: Box<[*mut u8; MOST_TOKENS + 64]>,
    pub lists: Lists,
    /// Places that handlers have given away: for what begins behind a token.
    pub takes: Vec<(u32, *mut u8)>,
    frames: Box<[Frame; DEPTHS]>,
    found: Box<[Found; DEPTHS]>,
    /// By depth, the last operator whose left side was far away, the token in front of that and the level.
    lefts: Box<[(u32, i32, u8); DEPTHS]>,
    file: u32,
    /// Places of what is assigned to: these expressions get other numbers when everything is in its place.
    targets: Vec<*mut u8>,
    scratch: Box<[u64; 32]>,
    pub blank: Blank,
}
impl Default for Memory {
    fn default() -> Self {
        Self {
            val: Vec::new(),
            place: Vec::new(),
            limit: Vec::new(),
            seek: Vec::new(),
            flags: Box::new([0; MOST_TOKENS + 128]),
            masks: Box::new([Masks::default(); MOST_TOKENS / 64]),
            tokens: Box::new([0; MOST_TOKENS + 64]),
            opens: Box::new([0; MOST_TOKENS + 64]),
            vectors: Box::new([std::ptr::null_mut(); MOST_TOKENS + 64]),
            lists: Lists::default(),
            takes: Vec::new(),
            frames: Box::new([FRAME; DEPTHS]),
            found: Box::new([Found { file: 0, spans: [(0, 0); 16] }; DEPTHS]),
            lefts: Box::new([(0, 0, 0); DEPTHS]),
            file: 0,
            targets: Vec::new(),
            scratch: Box::new([0; 32]),
            blank: Blank::default(),
        }
    }
}
const FRAME: Frame = Frame {
    case: std::ptr::null_mut(),
    last: 0,
    class_end: 0,
    class: std::ptr::null_mut(),
    attempt: std::ptr::null_mut(),
    known: (u32::MAX, 0),
    bracket: (0, 0),
};

/// Entries in front of the first token and behind the last one.
pub const BEFORE: usize = 64;
pub const BEHIND: usize = 256;

/// More than the nodes of a rare token can take, apart from lists: a method with its function, its parameters and its body.
pub const MOST: usize = 384;

pub struct Builder<'a, 't, 'm> {
    pub input: Input<'a, 't>,
    pub ast: Ast<'t>,
    pub kinds: *const u8,
    pub spans: *const u32,
    pub role: *mut u8,
    pub depth: *const u8,
    pub key: *const u8,
    pub span: *const u8,
    pub val: *mut Val,
    pub place: *mut *mut u8,
    /// 16 times the depth behind a token plus one more than the highest level that ends its right side, 16 if it has none.
    pub limit: *mut u8,
    /// 16 times the depth in front of a token plus its level, 15 for the first token of a line that begins a statement.
    pub seek: *mut u8,
    pub n: usize,
    /// The first token of the block at hand. All places of those in front of it have been filled.
    pub from: isize,
    /// A statement may begin with the first token of the program, which comes next.
    pub first: bool,
    /// The next node, and the end of the room for nodes.
    pub bump: *mut u8,
    pub room: *mut u8,
    pub arena: u64,
    /// The names and literals, up to token `known`.
    pub leaves: Leaves,
    known: usize,
    /// How far the handlers of rare tokens have got.
    pub handled: usize,
    pub carry: Carry,
    /// How much work the search for the ends of statements may still take.
    pub patience: isize,
    pub m: &'m mut Memory,
}

impl<'a, 't, 'm> Builder<'a, 't, 'm> {
    /// # Safety
    /// The lanes are those of an accepted program, with room around them, and `m` has room for its tokens.
    pub unsafe fn new(input: Input<'a, 't>, ast: Ast<'t>, role: *mut u8, leaves: Leaves, m: &'m mut Memory) -> Self {
        if cfg!(debug_assertions) {
            m.place.fill(0);
        }
        let n = input.n;
        let limit = m.limit.as_mut_ptr().add(BEFORE);
        // In front of the program: nothing that anybody finds, except that the first statement has a place.
        limit.sub(BEFORE).write_bytes(64, BEFORE);
        *limit.sub(1) = 2;
        m.file = m.file.wrapping_add(1).max(1);
        m.frames.fill(FRAME);
        m.lefts.fill((0, 0, 0));
        m.targets.clear();
        m.takes.clear();
        m.lists.start(input.allocator);
        Self {
            input,
            ast,
            kinds: input.kinds.as_ptr(),
            spans: input.spans.as_ptr().cast(),
            role,
            depth: ast.depth,
            key: ast.key,
            span: ast.span,
            val: m.val.as_mut_ptr().add(BEFORE),
            place: m.place.as_mut_ptr().add(BEFORE).cast(),
            limit,
            seek: m.seek.as_mut_ptr().add(BEFORE),
            n,
            from: 0,
            first: false,
            bump: std::ptr::null_mut(),
            room: std::ptr::null_mut(),
            arena: m.lists.arena,
            leaves,
            known: 0,
            handled: 0,
            carry: Carry::default(),
            patience: 16 * n as isize + 4096,
            m,
        }
    }
    /// Makes all leaves in front of token `t`, or a few more.
    #[inline(always)]
    pub unsafe fn leaves_until(&mut self, t: usize) {
        let t = t.min(self.n);
        if self.known < t {
            self.more_leaves(t);
        }
    }
    #[inline(never)]
    unsafe fn more_leaves(&mut self, t: usize) {
        while self.known < t {
            self.leaves.chunk(&self.input, self.known);
            self.known += 64;
        }
    }
    /// Memory for what nobody reads: 256 bytes.
    #[inline(always)]
    pub fn scratch(&mut self) -> *mut u8 {
        self.m.scratch.as_mut_ptr().cast()
    }

    // ---- tokens ----

    #[inline(always)]
    pub unsafe fn from(&self, k: usize) -> u32 {
        *self.spans.add(2 * k)
    }
    #[inline(always)]
    pub unsafe fn to(&self, k: usize) -> u32 {
        *self.spans.add(2 * k + 1)
    }
    #[inline(always)]
    pub unsafe fn is(&self, k: usize, role: u8) -> bool {
        *self.role.add(k) == role
    }
    /// Whether the token in front of `k` has a role; there may be none.
    #[inline(always)]
    pub unsafe fn behind(&self, k: usize, role: u8) -> bool {
        k != 0 && self.is(k - 1, role)
    }
    #[inline(always)]
    pub unsafe fn level(&self, k: usize) -> u8 {
        *self.key.add(k) & 15
    }
    /// The depth behind a token.
    #[inline(always)]
    pub unsafe fn deep(&self, k: usize) -> usize {
        *self.depth.add(k) as usize & (DEPTHS - 1)
    }
    /// The depth of the frame that a token stands in.
    #[inline(always)]
    pub unsafe fn around(&self, k: usize) -> usize {
        *self.depth.add(k).sub(1) as usize & (DEPTHS - 1)
    }
    #[inline(always)]
    pub unsafe fn frame(&mut self, d: usize) -> &mut Frame {
        &mut *(*self.m.frames).as_mut_ptr().add(d)
    }
    /// Whether a token stands in the body of a class, and in nothing else that is in there.
    #[inline(always)]
    pub unsafe fn in_class(&mut self, k: usize) -> bool {
        let d = self.around(k);
        k < self.frame(d).class_end as usize
    }

    // ---- ends ----

    /// The closer of the bracket that token `k` opens.
    #[inline(always)]
    pub unsafe fn closer(&self, k: usize) -> usize {
        let near = *self.span.add(k) as usize;
        if likely(near != 0) { k + near } else { self.ast.far.closer(k) }
    }
    /// One past the last token of the right side of token `k`, which is no bracket.
    #[inline(always)]
    pub unsafe fn end(&mut self, k: usize) -> usize {
        let near = *self.span.add(k) as usize;
        if likely(near != 0) { k + near } else { self.far_end(k) }
    }
    #[cold]
    #[inline(never)]
    pub unsafe fn far_end(&mut self, k: usize) -> usize {
        let bound = BOUNDS[*self.role.add(k) as usize];
        let bound = match bound {
            0 => self.level(k).min(13),
            NO_RIGHT => joined::read::RIGHT[*self.role.add(k) as usize],
            _ => bound - 1,
        };
        self.search(k, self.deep(k), bound)
    }
    /// The first token behind `k` at depth `d` whose level is `bound` or less. The answer holds for everything between them.
    pub unsafe fn search(&mut self, k: usize, d: usize, bound: u8) -> usize {
        let file = self.m.file;
        let found = &mut self.m.found[d];
        if found.file != file {
            *found = Found { file, spans: [(0, 0); 16] };
        }
        let (from, to) = found.spans[bound as usize];
        if from as usize <= k && k < to as usize {
            return to as usize;
        }
        let e = self.ast.find(k + 1, d as u8, bound);
        found.spans[bound as usize] = (k as u32, e as u32);
        e
    }
    /// The first token behind `k` in the same frame that ends a statement, or the closer of the frame.
    #[inline(always)]
    pub unsafe fn stop(&mut self, k: usize) -> usize {
        let d = self.around(k);
        let m = mask(sub(ld(self.key.add(k + 1)), b((16 * d + 2) as u8)));
        let e = k + 1 + m.trailing_zeros() as usize;
        if likely(m != 0 && *self.depth.add(e).sub(1) as usize == d) { e } else { self.search(k, d, 1) }
    }
    /// Where a statement ends, in the text, if `e` is the first token that does not continue it: behind its semicolon if there is one.
    #[inline(always)]
    pub unsafe fn statement_end(&self, e: usize) -> u32 {
        self.to(e - !self.is(e, SEMI) as usize)
    }

    // ---- values and places ----

    /// The token in front of the left side of the operator at `k`; -1 if the program begins with it.
    #[inline(always)]
    pub unsafe fn left(&mut self, k: usize) -> isize {
        let m = !mask(sub(b(*self.seek.add(k)), ld(self.limit.add(k).sub(32))));
        let p = k as isize - 1 - m.leading_zeros() as isize;
        if likely(m != 0 && *self.depth.offset(p) == *self.depth.add(k).sub(1)) { p } else { self.far_left(k) }
    }
    #[cold]
    #[inline(never)]
    pub unsafe fn far_left(&mut self, k: usize) -> isize {
        let d = self.around(k);
        let key = *self.seek.add(k);
        let waits = |j: isize| *self.depth.offset(j) as usize == d && key.wrapping_sub(*self.limit.offset(j)) < 16;
        let (from, to, level) = self.m.lefts[d];
        let mut j = k as isize - 1;
        while !waits(j) {
            // What the last operator has passed by has ended for this one, too, unless it binds tighter.
            j = if j == from as isize && from != 0 && key & 15 <= level { to as isize } else { j - 1 };
        }
        self.m.lefts[d] = (k as u32, j as i32, key & 15);
        j
    }
    /// The value that begins behind token `p` is a part of another one now, `v`.
    #[inline(always)]
    pub unsafe fn turn(&mut self, p: isize, v: Val) {
        *self.val.offset(p + 1) = v;
        if unlikely(p < self.from) {
            debug_assert!(!(*self.place.offset(p)).is_null(), "nobody has given token {p} a place");
            v.write(*self.place.offset(p));
        }
    }
    /// What begins behind token `k` belongs to `to`.
    #[inline(always)]
    pub unsafe fn take(&mut self, k: usize, to: *mut u8) {
        self.m.takes.push((k as u32, to));
    }
    /// As `take` for something that is declared: a name there is no expression.
    #[inline(always)]
    pub unsafe fn take_bound(&mut self, k: usize, to: *mut u8) {
        if likely(self.is(k + 1, BIND)) {
            self.leaves_until(k + 2);
            (*self.val.add(k + 1)).with_tag(target::BOUND_NAME).write(to);
        } else {
            self.take(k, to);
        }
    }
    /// The value that begins with token `s`, which it has got before anybody takes it.
    #[inline(always)]
    pub unsafe fn put(&mut self, s: usize, v: Val) {
        *self.val.add(s) = v;
    }
    /// Will be the target of an assignment when everything is in its place.
    #[inline(always)]
    pub unsafe fn assigned_to(&mut self, to: *mut u8) {
        self.m.targets.push(to);
    }

    // ---- nodes ----

    #[inline(always)]
    pub unsafe fn node(&mut self, size: usize) -> *mut u8 {
        debug_assert!(self.room as usize - self.bump as usize >= size, "no room for a node");
        let node = self.bump;
        self.bump = node.add(size);
        node
    }
    /// Makes sure that there is room for so many bytes of nodes.
    #[inline(always)]
    pub unsafe fn reserve(&mut self, bytes: usize) {
        if unlikely((self.room as usize - self.bump as usize) < bytes) {
            self.grow(bytes);
        }
    }
    #[cold]
    #[inline(never)]
    unsafe fn grow(&mut self, bytes: usize) {
        let size = (24 * self.n).max(2 * bytes);
        self.bump = self.input.allocator.alloc_layout(Layout::from_size_align_unchecked(size, 8)).as_ptr();
        self.room = self.bump.add(size);
    }
    /// Memory for something whose size does not follow from its token.
    pub unsafe fn space(&mut self, bytes: usize) -> *mut u8 {
        self.input.allocator.alloc_layout(Layout::from_size_align_unchecked(bytes, 8)).as_ptr()
    }
    #[inline(always)]
    pub unsafe fn empty(&self, to: *mut u8) {
        vector(to, std::ptr::without_provenance(8), 0, self.arena);
    }
    /// The words of something that is copied.
    #[inline(always)]
    pub unsafe fn copy<const WORDS: usize>(from: *const u8, to: *mut u8) {
        to.cast::<[u64; WORDS]>().write(from.cast::<[u64; WORDS]>().read());
    }
    /// A second node for the name at token `k`.
    #[inline(always)]
    pub unsafe fn copy_name(&self, k: usize, to: *mut u8) {
        Self::copy::<4>((*self.val.add(k)).node(), to);
        *to.add(8).cast::<u32>() = id(k, 1);
    }
    /// The span of a node that begins with token `s`, up to `end`.
    #[inline(always)]
    pub unsafe fn head(&self, node: *mut u8, s: usize, end: u32, id: u32, small: u32) {
        head(node, self.from(s), end, id, small);
    }
    /// The left side of an assignment, without parentheses.
    #[inline(always)]
    pub unsafe fn target(&self, mut v: Val) -> Val {
        while unlikely(v.tag() == expression::PAREN) {
            v = Val::read(v.node().add(16));
        }
        v.with_tag(TARGETS[v.tag() as usize])
    }

    /// What could not be done before.
    pub unsafe fn finish(&mut self) {
        for &to in &self.m.targets {
            self.target(Val::read(to)).write(to);
        }
        self.m.lists.finish();
    }
}
