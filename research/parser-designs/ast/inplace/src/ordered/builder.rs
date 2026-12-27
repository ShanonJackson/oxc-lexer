//! What all handlers share: the lanes of the automaton, places and values, the ends of nodes, memory.
//!
//! A handler belongs to a token that makes a node, or opens a place for one. The contract between them:
//!
//! * `val[s]` is the value that begins with token `s`, if this is a leaf or something in brackets or with an operator in front. For names and literals the leaf
//!   pass has written it, with all members behind it (`a.b.c`).
//! * `place[k]` is where the value belongs that begins behind token `k`: 16 bytes in a finished node or in a list. Whoever makes the place takes the value
//!   (`take`), and whoever makes a value that begins with a token brings it to the place in front of that token (`put`).
//! * An operator behind an operand finds the place in which its left side stands: that of the nearest token on its left whose right side it does not end
//!   (`left`). It moves what stands there into its own node and puts itself there. So there is no stack of operands, and nothing is copied twice.
use super::lists::{DEPTHS, Lists};
use crate::nodes::*;
use ast_common::Input;
use ast_common::leaves::{Leaves, id};
use ast_common::raw::{Val, head, set_end, vector};
use joined::lean::Nodes;
use joined::read::{Ast, RIGHT};
use joined::roles::*;
use joined::simd::{b, ld, likely, mask, sub, unlikely};
use std::alloc::Layout;

/// What is open at one depth.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Frame {
    /// The field that takes the next statement, if this is no element of a list: the body of a loop, say.
    pub field: *mut u8,
    /// The `case` whose statements are being read, or something to write to.
    pub case: *mut u8,
    /// The `try` at hand, its `catch` or something to write to, and the field for the next block of either of them.
    pub attempt: *mut u8,
    pub clause: *mut u8,
    pub part: *mut u8,
    /// The pattern, parameter list, class or `import()` whose inside this is or will be.
    pub owner: *mut u8,
    /// Statements around the one at hand that end with it: 2 * token + 2 of the innermost, plus 1 for an `if` that has its `else`. The field for their end
    /// holds the next one in the same way.
    pub open: u32,
    /// Where the last statement ends: the end of the token in front of the closer.
    pub last: u32,
    /// The role of the bracket.
    pub role: u8,
}

/// Values to be changed when everything is in its place.
#[derive(Clone, Copy)]
pub enum Late {
    /// An expression that is the target of an assignment.
    Target,
    /// The last element of a chain with `?.`.
    Chain,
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
    pub lists: Lists,
    frames: Box<[Frame; DEPTHS]>,
    found: Box<[Found; DEPTHS]>,
    /// By depth, the last operator whose left side was far away, the token with that place and the level.
    lefts: Box<[(u32, i32, u8); DEPTHS]>,
    file: u32,
    late: Vec<(Late, *mut u8)>,
    scratch: Box<[u64; 32]>,
    pub blank: Blank,
}
impl Default for Memory {
    fn default() -> Self {
        let null = std::ptr::null_mut();
        let frame = Frame { field: null, case: null, attempt: null, clause: null, part: null, owner: null, open: 0, last: 0, role: 0 };
        Self {
            val: Vec::new(),
            place: Vec::new(),
            limit: Vec::new(),
            lists: Lists::default(),
            frames: Box::new([frame; DEPTHS]),
            found: Box::new([Found { file: 0, spans: [(0, 0); 16] }; DEPTHS]),
            lefts: Box::new([(0, 0, 0); DEPTHS]),
            file: 0,
            late: Vec::new(),
            scratch: Box::new([0; 32]),
            blank: Blank::default(),
        }
    }
}

/// Entries in front of the first token and behind the last one.
pub const BEFORE: usize = 64;
pub const BEHIND: usize = 192;

/// More than the nodes of a token can take: a method with its function and its parameters.
pub const MOST: usize = 256;

pub struct Builder<'a, 't, 'm> {
    pub input: Input<'a, 't>,
    pub ast: Ast<'t>,
    pub kinds: *const u8,
    pub spans: *const u32,
    /// The roles, in which directives get one of their own.
    pub role: *mut u8,
    pub depth: *const u8,
    pub key: *const u8,
    span: *const u8,
    pub val: *mut Val,
    pub place: *mut *mut u8,
    /// 16 times the depth behind a token plus one more than the highest level that ends its right side, 16 if it has none.
    pub limit: *mut u8,
    pub n: usize,
    /// The next node, and the end of the room for nodes.
    pub bump: *mut u8,
    pub room: *mut u8,
    pub arena: u64,
    /// The names and literals, up to token `known`.
    pub leaves: Leaves,
    known: usize,
    pub m: &'m mut Memory,
}

impl<'a, 't, 'm> Builder<'a, 't, 'm> {
    /// # Safety
    /// The lanes are those of an accepted program, with room around them, and `m` has room for its tokens.
    pub unsafe fn new(input: Input<'a, 't>, ast: Ast<'t>, role: *mut u8, leaves: Leaves, m: &'m mut Memory) -> Self {
        let limit = m.limit.as_mut_ptr().add(BEFORE);
        // In front of the program: nothing that anybody finds, except that the first statement has a place.
        limit.sub(BEFORE).write_bytes(64, BEFORE);
        *limit.sub(1) = 2;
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
            n: input.n,
            bump: std::ptr::null_mut(),
            room: std::ptr::null_mut(),
            arena: 0,
            leaves,
            known: 0,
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

    // ---- ends ----

    /// The closer of the bracket that token `k` opens.
    #[inline(always)]
    pub unsafe fn closer(&self, k: usize) -> usize {
        let near = *self.span.add(k) as usize;
        if likely(near != 0) { k + near } else { self.ast.far.closer(k) }
    }
    /// One past the last token of the right side of token `k`.
    #[inline(always)]
    pub unsafe fn end(&mut self, k: usize) -> usize {
        let near = *self.span.add(k) as usize;
        if likely(near != 0) { k + near } else { self.far_end(k) }
    }
    #[cold]
    #[inline(never)]
    unsafe fn far_end(&mut self, k: usize) -> usize {
        let bound = if self.is(k, BIN) { self.level(k).min(13) } else { RIGHT[*self.role.add(k) as usize] };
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

    // ---- places ----

    /// The token whose place holds the left side of the operator at `k`.
    #[inline(always)]
    pub unsafe fn left(&mut self, k: usize) -> usize {
        let m = !mask(sub(b(*self.key.add(k)), ld(self.limit.add(k).sub(32))));
        let p = k.wrapping_sub(1 + m.leading_zeros() as usize);
        if likely(m != 0 && *self.depth.offset(p as isize) == *self.depth.add(k).sub(1)) { p } else { self.far_left(k) }
    }
    #[cold]
    #[inline(never)]
    unsafe fn far_left(&mut self, k: usize) -> usize {
        let d = self.around(k);
        let key = *self.key.add(k);
        let waits = |j: isize| *self.depth.offset(j) as usize == d && key.wrapping_sub(*self.limit.offset(j)) < 16;
        let (from, to, level) = self.m.lefts[d];
        let mut j = k as isize - 1;
        while !waits(j) {
            // What the last operator has passed by has ended for this one, too, unless it binds tighter.
            j = if j == from as isize && from != 0 && key & 15 <= level { to as isize } else { j - 1 };
        }
        self.m.lefts[d] = (k as u32, j as i32, key & 15);
        j as usize
    }
    /// The place itself.
    #[inline(always)]
    pub unsafe fn left_place(&mut self, k: usize) -> *mut u8 {
        let p = self.left(k);
        *self.place.offset(p as isize)
    }
    /// What begins behind token `k` belongs to `to`.
    #[inline(always)]
    pub unsafe fn take(&mut self, k: usize, to: *mut u8) {
        *self.place.offset(k as isize) = to;
        (*self.val.offset(k as isize + 1)).write(to);
    }
    /// As `take` for something that is declared: a name there is no expression.
    #[inline(always)]
    pub unsafe fn take_bound(&mut self, k: usize, to: *mut u8) {
        *self.place.add(k) = to;
        (*self.val.add(k + 1)).with_tag(target::BOUND_NAME).write(to);
    }
    /// The value that begins with token `s`.
    #[inline(always)]
    pub unsafe fn put(&mut self, s: usize, v: Val) {
        *self.val.add(s) = v;
        v.write(*self.place.offset(s as isize - 1));
    }
    #[inline(always)]
    pub unsafe fn later(&mut self, what: Late, to: *mut u8) {
        self.m.late.push((what, to));
    }

    // ---- nodes ----

    #[inline(always)]
    pub unsafe fn node(&mut self, size: usize) -> *mut u8 {
        let node = self.bump;
        self.bump = node.add(size);
        node
    }
    /// Makes sure that there is room for the nodes of `tokens` tokens.
    #[inline(always)]
    pub unsafe fn reserve(&mut self, tokens: usize) {
        if unlikely((self.room as usize - self.bump as usize) < tokens * MOST) {
            self.grow(tokens * MOST);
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

    // ---- the whole program ----

    /// Starts over for a new file.
    pub fn start(&mut self) {
        let m = &mut *self.m;
        m.file = m.file.wrapping_add(1).max(1);
        let scratch = m.scratch.as_mut_ptr().cast::<u8>();
        let null = std::ptr::null_mut();
        m.frames.fill(Frame { field: null, case: scratch, attempt: scratch, clause: scratch, part: null, owner: scratch, open: 0, last: 0, role: 0 });
        m.lefts.fill((0, 0, 0));
        m.late.clear();
        m.lists.start(self.input.allocator, self.n);
        self.arena = m.lists.arena;
    }
    /// What could not be done before.
    pub unsafe fn finish(&mut self) {
        for d in 0..DEPTHS {
            self.leave(d);
        }
        for i in 0..self.m.late.len() {
            let (what, to) = self.m.late[i];
            let v = Val::read(to);
            match what {
                Late::Target => self.target(v).write(to),
                Late::Chain if v.tag() == expression::CALL => v.with_tag(expression::CHAIN_CALL).write(to),
                Late::Chain => {}
            }
        }
        self.m.lists.finish();
    }
    /// The left side of an assignment, without parentheses.
    #[inline(always)]
    pub unsafe fn target(&self, mut v: Val) -> Val {
        while unlikely(v.tag() == expression::PAREN) {
            v = Val::read(v.node().add(16));
        }
        v.with_tag(TARGETS[v.tag() as usize])
    }
    /// Ends the statements around the last one at depth `d`.
    #[inline(always)]
    pub unsafe fn close(&mut self, d: usize, end: u32) {
        let mut t = self.frame(d).open;
        while t != 0 {
            let node = (*self.val.add((t / 2 - 1) as usize)).node();
            t = node.add(4).cast::<u32>().read();
            set_end(node, end);
        }
        self.frame(d).open = 0;
    }
    /// Ends all that is left of the last frame at depth `d`.
    #[inline(always)]
    pub unsafe fn leave(&mut self, d: usize) {
        let last = self.frame(d).last;
        self.close(d, last);
        set_end(self.frame(d).case, last);
    }
    /// The span of a node that begins with token `s`, up to `end`.
    #[inline(always)]
    pub unsafe fn head(&self, node: *mut u8, s: usize, end: u32, id: u32, small: u32) {
        head(node, self.from(s), end, id, small);
    }
}
