//! What all passes share: the lanes of the automaton, the window with the values, what waits for a later block, the ends of nodes, memory.
use super::lanes::{Chain, Masks};
use super::lists::Lists;
use super::marks::Marked;
use super::statements::{Frame, Open};
use crate::nodes::*;
use ast_common::Input;
use ast_common::leaves::{Leaves, id};
use ast_common::raw::{Val, head, vector};
use joined::lean::Nodes;
use joined::read::{Ast, RIGHT};
use joined::roles::*;
use joined::simd::{_MM_HINT_ET0, _mm_prefetch, b, eq, gt, ld, likely, mask, unlikely, zero};
use std::alloc::Layout;

/// The most tokens of a block, a multiple of 64.
pub const MOST: usize = 4096;
/// Entries of the window in front of the block and behind it.
pub const BEFORE: usize = 64;
pub const BEHIND: usize = 256;
/// So far in front of the values lie the places, see `Builder::ends`.
const ENDS: usize = BEFORE + MOST + BEHIND;
/// The automaton refuses deeper programs.
pub const DEPTHS: usize = 128;
/// Loops for events that are no operators.
pub const OTHERS: usize = 5;
/// More than the nodes of a token can take: a tagged template and a statement around it.
pub const MOST_OF_NODES: usize = 144;

/// This bit of a value says that it is a statement or the member of a class, and no expression that still needs a statement around it.
pub const STATEMENT: u64 = 1 << 63;

/// What a closer has to do; in the lane `closes`.
///
/// A list of elements ends here.
pub const LIST: u8 = 0x01;
/// A list of statements or members ends here.
pub const STATEMENTS: u8 = 0x02;
/// A statement may end in front of this without a semicolon.
pub const NO_SEMICOLON: u8 = 0x04;
/// This is the last token of a statement or member.
pub const ITEM: u8 = 0x08;
/// It is not, whatever it looks like: somebody else has taken it.
pub const TAKEN: u8 = 0x10;
/// Lists whose elements have to be changed: 0 is none of them.
pub const KIND: u8 = 0xE0;
pub const PARAMETERS: u8 = 1 << 5;
pub const BOUND_ARRAY: u8 = 2 << 5;
pub const BOUND_OBJECT: u8 = 3 << 5;
pub const TARGET_ARRAY: u8 = 4 << 5;
pub const TARGET_OBJECT: u8 = 5 << 5;
/// The names in the braces of `import` and `export`, which the keyword reads itself.
pub const NO_LIST: u8 = 6 << 5;
/// With `STATEMENTS`: the body of a `switch`.
pub const CASES: u8 = 7 << 5;

/// What becomes of the value in front of token `e`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// It goes to a place of 16 bytes.
    Plain,
    /// The same, for what is assigned to.
    Target,
    /// The same, for what is declared.
    Bound,
    /// The last element of a chain with `?.`
    Chain,
    /// What `for (` begins with if `;` follows, or if `in` or `of` does.
    Init,
    Each,
    /// What stands behind `export`, and behind `export default`.
    Declaration,
    Default,
    /// A block of `try`: only its address goes there, and it is no statement of its own.
    Block,
    LastBlock,
    /// Nothing.
    Ignore,
}

/// The order for a token `e`: what becomes of the value in front of it, `v` as the new value of the token `back` in front of `e` unless it is 0, and what `e`
/// closes. If `e` lies in a later block, it waits.
#[derive(Clone, Copy)]
pub struct Wait {
    pub e: u32,
    pub how: How,
    pub back: u8,
    pub closes: u8,
    /// For the token in front of `e`.
    pub marks: u8,
    pub to: *mut u8,
    pub v: Val,
}

/// What is kept from file to file.
pub struct Memory {
    /// The places and behind them the values, which may be more in number.
    val: Vec<Val>,
    closes: Vec<u8>,
    flags: Vec<u8>,
    pub masks: Vec<Masks>,
    pub events: Vec<i32>,
    pub closers: Vec<i32>,
    /// Those events that have loops of their own, sorted.
    pub others: Box<[[i32; MOST + 8]; OTHERS]>,
    /// Those of the block at hand, and those of earlier ones: the first one to be settled is the last.
    pub fresh: Vec<Wait>,
    pub waits: Vec<Wait>,
    /// By depth, the last right side that was searched for: its token, its end and the level that ended it.
    found: Box<[(u32, u32, u8); 256]>,
    /// By depth, the last bracket that was searched for: its opener, and a token inside of it.
    around: Box<[(u32, u32); 256]>,
    pub lists: Lists,
    pub frames: Box<[Frame; DEPTHS + 1]>,
    pub opens: Vec<Open>,
    pub cases: Vec<*mut u8>,
    /// Values that have to be copied when everything is in its place.
    pub copies: Vec<(*const u8, *mut u8)>,
    /// Nodes that comments say something about, the last one first.
    pub marked: Vec<Marked>,
    /// The highest depth of the last program.
    pub deepest: usize,
    pub blank: Blank,
}
impl Default for Memory {
    fn default() -> Self {
        Self {
            val: Vec::new(),
            closes: vec![0; BEFORE + MOST + BEHIND],
            flags: vec![0; BEFORE + MOST + BEHIND],
            masks: vec![Masks::default(); MOST / 64],
            events: vec![0; MOST + 64],
            closers: vec![0; MOST + 64],
            others: Box::new([[0; MOST + 8]; OTHERS]),
            fresh: Vec::new(),
            waits: Vec::new(),
            found: Box::new([(0, 0, 0); 256]),
            around: Box::new([(0, 0); 256]),
            lists: Lists::default(),
            frames: Box::new([Frame::default(); DEPTHS + 1]),
            opens: Vec::new(),
            cases: Vec::new(),
            copies: Vec::new(),
            marked: Vec::new(),
            deepest: DEPTHS - 1,
            blank: Blank::default(),
        }
    }
}

pub struct Builder<'a, 't, 'm> {
    pub input: Input<'a, 't>,
    pub ast: Ast<'t>,
    pub kinds: *const u8,
    pub spans: *const u32,
    /// The roles, some of which this crate changes.
    pub role: *mut u8,
    pub depth: *const u8,
    pub key: *const u8,
    pub span: *const u8,
    pub n: usize,
    /// The block: its first token, and one past its last.
    pub from: usize,
    pub to: usize,
    /// Lanes that hold only the block and what lies around it. All of them take the number of a token, as if they held the whole program.
    ///
    /// The value that ends with a token
    pub val: *mut Val,
    pub closes: *mut u8,
    pub flags: *mut u8,
    /// The next node, and the end of the room for nodes.
    pub bump: *mut u8,
    pub room: *mut u8,
    pub arena: u64,
    /// The names and literals, up to token `known`.
    pub leaves: Leaves,
    known: usize,
    /// What the first look at the block before this one has left.
    pub chain: Chain,
    pub deepest: usize,
    pub m: &'m mut Memory,
}

impl<'a, 't, 'm> Builder<'a, 't, 'm> {
    /// # Safety
    /// The lanes are those of an accepted program, with room around them, and `leaves` has a block of its own.
    pub unsafe fn new(input: Input<'a, 't>, ast: Ast<'t>, role: *mut u8, m: &'m mut Memory, illegal: Vec<u32>) -> Self {
        if m.val.is_empty() {
            m.val = vec![Val(0); ENDS + BEFORE + MOST + 4 * BEHIND];
        }
        let val = m.val.as_mut_ptr().add(ENDS + BEFORE);
        let bytes = ast_common::leaves::most(&input);
        let memory = input.allocator.alloc_layout(Layout::from_size_align_unchecked(bytes + 64, 64)).as_ptr().add(64);
        let leaves = Leaves::new(&input, val, memory, illegal);
        let (closes, flags) = (m.closes.as_mut_ptr(), m.flags.as_mut_ptr());
        closes.write_bytes(0, m.closes.len());
        flags.write_bytes(0, BEFORE);
        let used = m.deepest + 1;
        m.found[..=used].fill((0, 0, 0));
        m.around[..=used].fill((0, 0));
        m.fresh.clear();
        m.waits.clear();
        m.copies.clear();
        m.marked.clear();
        m.opens.clear();
        m.cases.clear();
        m.frames[..=used].fill(Frame::default());
        m.lists.start(input.allocator, input.n, used);
        // Unless this program stops half way
        m.deepest = DEPTHS - 1;
        let arena = m.lists.arena;
        Self {
            input,
            ast,
            kinds: input.kinds.as_ptr(),
            spans: input.spans.as_ptr().cast(),
            role,
            depth: ast.depth,
            key: ast.key,
            span: ast.span,
            n: input.n,
            from: 0,
            to: 0,
            val,
            closes: closes.add(BEFORE),
            flags: flags.add(BEFORE),
            bump: std::ptr::null_mut(),
            room: std::ptr::null_mut(),
            arena,
            leaves,
            known: 0,
            chain: Chain::default(),
            deepest: 0,
            m,
        }
    }

    // ---- blocks ----

    /// Begins the block up to token `to`.
    pub unsafe fn begin(&mut self, to: usize) {
        self.to = to;
        self.ahead(to + 64);
        self.room_for((to - self.from) * MOST_OF_NODES + 1024);
    }
    /// Moves the window on to the next one.
    pub unsafe fn next(&mut self) {
        let len = self.to - self.from;
        let known = self.known.max(self.to) - self.to;
        let val = self.val.wrapping_add(self.from);
        std::ptr::copy(val.add(len).sub(2), val.sub(2), known + 4);
        *self.ends(self.from) = *self.ends(self.to);
        let closes = self.closes.wrapping_add(self.from);
        let first = *closes.add(len);
        closes.write_bytes(0, len + 1);
        *closes = first;
        let flags = self.flags.wrapping_add(self.from);
        *flags.sub(1) = *flags.add(len).sub(1);
        self.val = self.val.wrapping_sub(len);
        self.closes = self.closes.wrapping_sub(len);
        self.flags = self.flags.wrapping_sub(len);
        self.leaves.val = self.val;
        self.from = self.to;
    }
    /// Makes all leaves in front of token `t`, or a few more. Few programs need them far ahead: for a long template, say.
    #[inline(always)]
    pub unsafe fn ahead(&mut self, t: usize) {
        let t = t.min(self.n);
        if self.known < t {
            self.more_leaves(t);
        }
    }
    #[inline(never)]
    unsafe fn more_leaves(&mut self, t: usize) {
        let len = t.next_multiple_of(64) - self.from + 64;
        if unlikely(ENDS + BEFORE + len > self.m.val.len()) {
            let mut wider = vec![Val(0); 2 * (ENDS + BEFORE + len)];
            wider[..self.m.val.len()].copy_from_slice(&self.m.val);
            self.m.val = wider;
            self.val = self.m.val.as_mut_ptr().add(ENDS + BEFORE).wrapping_sub(self.from);
            self.leaves.val = self.val;
        }
        while self.known < t {
            let to = (self.known + STRETCH).min(t.next_multiple_of(64)).min(self.n);
            self.leaves.stretch(&self.input, self.known, to);
            self.known = to.next_multiple_of(64);
        }
    }

    // ---- tokens ----

    #[inline(always)]
    pub unsafe fn from(&self, t: usize) -> u32 {
        *self.spans.add(2 * t)
    }
    #[inline(always)]
    pub unsafe fn to(&self, t: usize) -> u32 {
        *self.spans.add(2 * t + 1)
    }
    #[inline(always)]
    pub unsafe fn role(&self, t: usize) -> u8 {
        *self.role.add(t)
    }
    #[inline(always)]
    pub unsafe fn is(&self, t: usize, role: u8) -> bool {
        *self.role.add(t) == role
    }
    /// Whether the token in front of `t` has a role.
    #[inline(always)]
    pub unsafe fn behind(&self, t: usize, role: u8) -> bool {
        t != 0 && *self.role.add(t - 1) == role
    }
    #[inline(always)]
    pub unsafe fn kind(&self, t: usize) -> u8 {
        *self.kinds.add(t)
    }
    #[inline(always)]
    pub unsafe fn level(&self, t: usize) -> u8 {
        *self.key.add(t) & 15
    }
    /// The depth behind a token.
    #[inline(always)]
    pub unsafe fn deep(&self, t: usize) -> usize {
        *self.depth.add(t) as usize & (DEPTHS - 1)
    }
    /// The role of the bracket that a token stands in, or `NONE`.
    pub unsafe fn frame(&mut self, t: usize) -> u8 {
        let d = *self.depth.add(t).sub(1);
        if d == 0 {
            return NONE;
        }
        // All tokens of the same depth between the opener and another one inside of the bracket stand in the bracket, too.
        let (o, inside) = self.m.around[d as usize];
        let (mut o, inside) = (o as usize, inside as usize);
        if !(o < t && t <= inside) {
            let known = o < inside && inside < t;
            let mut end = t;
            o = loop {
                let below = mask(gt(b(d), ld(self.depth.add(end).sub(33))));
                if below != 0 {
                    break (end - 1).saturating_sub(below.leading_zeros() as usize);
                }
                // Nothing lies below on the way to the token that was asked for last.
                if end <= inside + 33 && known || end <= 32 {
                    break o;
                }
                end -= 32;
            };
            self.m.around[d as usize] = (o as u32, t as u32);
        }
        self.role(o)
    }

    // ---- ends ----

    /// The closer of the bracket that token `t` opens.
    #[inline(always)]
    pub unsafe fn closer(&mut self, t: usize) -> usize {
        let near = *self.span.add(t) as usize;
        if likely(near != 0) { t + near } else { self.ast.far.closer(t) }
    }
    /// The closer of a long bracket, or anything if the bracket is not long.
    #[inline(always)]
    pub unsafe fn far_closer(&self, t: usize) -> usize {
        let far = self.ast.far;
        let below = *far.mask.as_ptr().add(t / 64) & ((1 << (t % 64)) - 1);
        *far.to.as_ptr().add((*far.rank.as_ptr().add(t / 64) + below.count_ones()) as usize) as usize
    }
    /// One past the last token of the right side of token `t`, which is no bracket.
    #[inline(always)]
    pub unsafe fn end(&mut self, t: usize) -> usize {
        let near = *self.span.add(t) as usize;
        if likely(near != 0) { t + near } else { self.far_end(t) }
    }
    /// The same if it is farther away than a span can say.
    #[cold]
    #[inline(never)]
    pub unsafe fn far_end(&mut self, t: usize) -> usize {
        let bound = match self.role(t) {
            BIN | PRIVATE_IN => self.level(t).min(13),
            r => RIGHT[r as usize],
        };
        let d = *self.depth.add(t);
        // If a long bracket begins among the next tokens, the first of them ends behind all others, and the search goes on behind it.
        let near = joined::spans::K;
        let mut first = t + near + 1;
        let next = self.depth.add(t + 1);
        let opens = mask(gt(ld(next), ld(next.sub(1))));
        let long = opens & mask(eq(ld(self.span.add(t + 1)), zero())) & ((1 << near) - 1);
        if long != 0 {
            first = self.ast.far.closer(t + 1 + long.trailing_zeros() as usize) + 1;
            if self.level(first) <= bound {
                return first;
            }
        }
        self.search(t, first, d, bound)
    }
    /// The first token from `first` on at depth `d` whose level is `bound` or less, if none stands between `t` and `first`.
    pub unsafe fn search(&mut self, t: usize, first: usize, d: u8, bound: u8) -> usize {
        let (from, end, level) = self.m.found[d as usize];
        let (from, end) = (from as usize, end as usize);
        // The search before this one started farther right. What it has passed by does not end this one either.
        let known = level == bound && from >= t && end > from;
        let mut j = first;
        let e = loop {
            if known && j > from {
                break end.max(first);
            }
            if j > self.n {
                break self.n;
            }
            let same = eq(b(d), ld(self.depth.add(j).sub(1)));
            let m = mask(joined::simd::and(same, gt(b(bound + 1), joined::simd::and(ld(self.key.add(j)), b(15)))));
            if likely(m != 0) {
                break j + m.trailing_zeros() as usize;
            }
            let same = mask(same);
            let last = (j + 31).saturating_sub(same.leading_zeros() as usize);
            // Behind the last token of the frame is what that token opens.
            j = if same != 0 && self.ast.is_opener(last) { self.closer(last) + 1 } else { j + 32 };
        };
        self.m.found[d as usize] = (t as u32, e as u32, bound);
        e
    }
    /// Where a statement ends, in the text, if `e` is the first token that does not continue it: behind its semicolon if there is one.
    #[inline(always)]
    pub unsafe fn statement_end(&self, e: usize) -> u32 {
        self.to(e - !self.is(e, SEMI) as usize)
    }

    // ---- values ----

    /// The value that ends with token `t`.
    #[inline(always)]
    pub unsafe fn value(&self, t: usize) -> Val {
        *self.val.wrapping_add(t)
    }
    #[inline(always)]
    pub unsafe fn set(&mut self, t: usize, v: Val) {
        *self.val.wrapping_add(t) = v;
    }
    /// For a closer, the place for its list. For a token that has a left side, `new` and the token that makes a function, their node.
    #[inline(always)]
    pub unsafe fn ends(&self, t: usize) -> *mut *mut u8 {
        self.val.wrapping_add(t).wrapping_sub(ENDS).cast()
    }
    /// The value in front of token `e` belongs to `to`, and `v` takes its place.
    #[inline(always)]
    pub unsafe fn want(&mut self, e: usize, to: *mut u8, how: How, v: Val) {
        self.order(Wait { e: e as u32, how, back: 1, closes: 0, marks: 0, to, v });
    }
    /// The list that ends with the closer `c` belongs to `to`; `v` is the value of the bracket or something around it that ends there, or 0.
    #[inline(always)]
    pub unsafe fn list(&mut self, c: usize, to: *mut u8, closes: u8, v: Val) {
        self.order(Wait { e: c as u32, how: How::Ignore, back: 0, closes, marks: 0, to, v });
    }
    /// The value in front of the closer `c` belongs to `to`, and `v` is the value of the whole bracket.
    #[inline(always)]
    pub unsafe fn bracket(&mut self, c: usize, to: *mut u8, v: Val) {
        self.order(Wait { e: c as u32, how: How::Plain, back: 0, closes: 0, marks: 0, to, v });
    }
    /// `v` ends with token `t`.
    #[inline(always)]
    pub unsafe fn give(&mut self, t: usize, v: Val, marks: u8) {
        self.order(Wait { e: t as u32 + 1, how: How::Ignore, back: 1, closes: 0, marks, to: std::ptr::null_mut(), v });
    }
    #[inline(always)]
    pub unsafe fn order(&mut self, w: Wait) {
        let e = w.e as usize;
        if unlikely(e > self.to) {
            return self.m.fresh.push(w);
        }
        // Callers say how; what does not apply to them vanishes.
        match w.how {
            How::Plain => self.value(e - 1).write(w.to),
            How::Ignore => {}
            _ => return self.settle(w),
        }
        self.finish(&w);
    }
    #[inline(never)]
    pub unsafe fn settle(&mut self, w: Wait) {
        let e = w.e as usize;
        let v = self.value(e.wrapping_sub(1));
        let plain = plain(v);
        match w.how {
            How::Plain => v.write(w.to),
            How::Target => self.target(v).write(w.to),
            How::Bound => v.with_tag(TARGETS[v.tag() as usize]).write(w.to),
            How::Chain => {
                if v.tag() == expression::CHAIN {
                    // Another `?.` of the same chain has done it.
                    return;
                }
                if v.tag() == expression::CALL { v.with_tag(expression::CHAIN_CALL) } else { v }.write(w.to);
            }
            How::Init if v.0 & STATEMENT != 0 => plain.with_tag(expression::INIT_VARIABLES).write(w.to),
            How::Init => v.write(w.to),
            How::Each if v.0 & STATEMENT != 0 => plain.with_tag(target::VARIABLES).write(w.to),
            How::Each => self.target(v).write(w.to),
            How::Declaration => plain.write(w.to),
            How::Default => match (v.0 & STATEMENT != 0, v.tag()) {
                (true, statement::FUNCTION) => plain.with_tag(expression::DEFAULT_FUNCTION),
                (true, _) => plain.with_tag(expression::DEFAULT_CLASS),
                _ => v,
            }
            .write(w.to),
            How::Block | How::LastBlock => {
                w.to.cast::<*mut u8>().write(plain.node());
                *self.closes.wrapping_add(e - 1) |= if w.how == How::Block { TAKEN } else { 0 };
            }
            How::Ignore => {}
        }
        self.finish(&w);
    }
    #[inline(always)]
    unsafe fn finish(&mut self, w: &Wait) {
        let e = w.e as usize;
        if w.v.0 != 0 {
            self.set(e - w.back as usize, w.v);
        }
        if w.marks != 0 {
            *self.closes.wrapping_add(e - 1) |= w.marks;
        }
        if w.closes != 0 {
            *self.ends(e) = w.to;
            *self.closes.wrapping_add(e) = w.closes;
        }
    }
    /// As the left side of an assignment, without parentheses.
    #[inline(always)]
    pub unsafe fn target(&self, mut v: Val) -> Val {
        while unlikely(v.tag() == expression::PAREN) {
            v = Val::read(v.node().add(16));
        }
        v.with_tag(TARGETS[v.tag() as usize])
    }

    // ---- nodes ----

    #[inline(always)]
    pub unsafe fn node(&mut self, size: usize) -> *mut u8 {
        let node = self.bump;
        self.bump = node.add(size);
        debug_assert!(self.bump <= self.room);
        node
    }
    /// Makes sure that so many bytes follow.
    #[inline(always)]
    pub unsafe fn room_for(&mut self, bytes: usize) {
        if unlikely((self.room as usize - self.bump as usize) < bytes) {
            self.grow(bytes);
        }
    }
    #[cold]
    #[inline(never)]
    pub unsafe fn grow(&mut self, bytes: usize) {
        // As much as the rest of the block needs, too
        let size = (28 * (self.n - self.from)).max(bytes + (self.to - self.from) * MOST_OF_NODES + 1024);
        self.bump = self.input.allocator.alloc_layout(Layout::from_size_align_unchecked(size, 8)).as_ptr();
        self.room = self.bump.add(size);
    }
    /// Memory for something whose size does not follow from the tokens of the block.
    pub unsafe fn space(&mut self, bytes: usize) -> *mut u8 {
        self.input.allocator.alloc_layout(Layout::from_size_align_unchecked(bytes, 8)).as_ptr()
    }
    #[inline(always)]
    pub unsafe fn vector(&self, to: *mut u8, items: *const u8, len: usize) {
        vector(to, items, len, self.arena);
    }
    #[inline(always)]
    pub unsafe fn empty(&self, to: *mut u8) {
        self.vector(to, std::ptr::without_provenance(8), 0);
    }
    /// The words of something that is copied.
    #[inline(always)]
    pub unsafe fn copy<const WORDS: usize>(from: *const u8, to: *mut u8) {
        to.cast::<[u64; WORDS]>().write(from.cast::<[u64; WORDS]>().read());
    }
    /// The span of a node that begins with token `s`, up to `end`.
    #[inline(always)]
    pub unsafe fn head(&self, node: *mut u8, s: usize, end: u32, id: u32, small: u32) {
        head(node, self.from(s), end, id, small);
    }
    #[inline(always)]
    pub unsafe fn none(&self, to: *mut u8) {
        Val(NONE_EXPRESSION as u64).write(to);
    }
    /// The node for a reserved word as a name.
    pub unsafe fn word(&mut self, t: usize) -> *mut u8 {
        let node = self.node(32);
        self.head(node, t, self.to(t), id(t, 0), 0);
        let text = &self.input.text[self.from(t) as usize..self.to(t) as usize];
        node.add(16).cast::<oxc_str::Ident>().write(oxc_str::Ident::from(text));
        node
    }
}

/// The most tokens whose leaves are made at once.
const STRETCH: usize = 512;

/// Nodes go to memory that is in no cache if the program is large. The processor fetches it ahead by itself, but not across the end of a page and not as
/// early as it helps here: this asks for what lies a little behind `node`, where the next ones will be.
#[inline(always)]
pub fn soon(node: *mut u8) {
    // SAFETY: a hint cannot fail, whatever the address is.
    unsafe { _mm_prefetch::<_MM_HINT_ET0>(node.wrapping_add(1024).cast()) }
}

/// The value without the bit that says what it is.
#[inline(always)]
pub fn plain(v: Val) -> Val {
    Val(v.0 & !STATEMENT)
}
/// Any value.
pub const PLAIN: usize = 0;
/// The left side of an assignment.
pub const TARGET: usize = 1;
/// The name of a property.
pub const KEY_NAME: usize = 2;
/// What stands in front of `?.`
pub const CHAIN: usize = 3;
/// Needs more than another tag.
pub const SPECIAL: u8 = 0xFF;
/// The tag of a value in front of an operator, by what it is as an expression.
pub static LEFT: [[u8; 256]; 4] = {
    let mut t = [[SPECIAL; 256]; 4];
    let mut i = 0;
    while i < 256 {
        t[PLAIN][i] = i as u8;
        t[TARGET][i] = TARGETS[i];
        if KEYS[i] != 0 {
            t[KEY_NAME][i] = KEYS[i];
        }
        i += 1;
    }
    t[TARGET][expression::PAREN as usize] = SPECIAL;
    t
};

/// Tags of values that no enum of the tree has: `...a` at the end of a pattern, which becomes a field of its own, and `[a]` as the name of a property.
pub const REST_ELEMENT: u8 = 250;
pub const COMPUTED_KEY: u8 = 251;

/// Roles that only this crate has.
///
/// Somebody has dealt with it.
pub const IGNORED: u8 = 2;
/// A string that is a directive
pub const DIRECTIVE: u8 = 3;
/// `with` behind the name of a module
pub const ATTRIBUTES: u8 = 8;
/// `in` behind a private name
pub const PRIVATE_IN: u8 = 126;
