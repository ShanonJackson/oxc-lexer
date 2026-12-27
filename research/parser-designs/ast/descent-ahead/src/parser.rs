//! What all rules share: the tokens, the memory for nodes, the stack for lists, and what happens when something is wrong.
use crate::ahead::{END_ENTRY, LATER_ENTRY, MARKED_ENTRY, class, look_ahead};
use crate::nodes::Blank;
use ast_common::Input;
use ast_common::comments::{Marks, applied};
use ast_common::kinds::*;
use ast_common::leaves::{Leaves, STRETCH};
use ast_common::raw::{Val, arena, vector};
use oxc_ast::ast::{Comment, CommentContent};
use oxc_span::Span;
use oxc_syntax::keyword::is_reserved_keyword;

// A context is what a rule has to know of the code around it. Its upper half are flags for what that code allows.

/// `in` is an operator.
pub const IN: u32 = 1 << 16;
/// `yield` is an operator.
pub const YIELD: u32 = 2 << 16;
/// `await` is an operator.
pub const AWAIT: u32 = 4 << 16;
/// `return` is allowed.
pub const RETURN: u32 = 8 << 16;
/// `import` and `export` are allowed.
pub const OUTER: u32 = 16 << 16;
/// The body of `if`, `while` and the like, which cannot be a declaration.
pub const ALONE: u32 = 32 << 16;
/// With `ALONE`: but it can be a function.
pub const FUNCTION_TOO: u32 = 64 << 16;
/// Set in every context: the bit of tokens that are a name in none of them, see `RESERVED`.
pub const ANY: u32 = 128 << 16;
/// Between `?` and `:`, where `(a): b => c` is an arrow function only if another `:` follows.
pub const BRANCH: u32 = 256 << 16;
/// Behind `declare` or in a file of declarations, where a pattern needs no value and a comma can follow a rest element.
pub const AMBIENT: u32 = 512 << 16;
/// In the expression of a decorator, which ends in front of `[`.
pub const DECORATOR: u32 = 1024 << 16;
/// In the callee of `new`, which ends in front of the arguments.
pub const CALLEE: u32 = 2048 << 16;
/// Outside of all functions in a source that is a module only if something in it says so, see `Parser::found`.
pub const UNDECIDED: u32 = 4096 << 16;

/// The bits for all of these.
pub const FLAGS: u32 = 0xFFFF << 16;

// The lower half says which operator waits for the operand that a rule for expressions reads: it goes on up to a token whose class (see `ahead.rs`) is not
// above that of the operator. The byte below the class has all bits, so that one comparison with an entry of the look-ahead is enough.
pub const fn level(class: u8) -> u32 {
    (class as u32) << 8 | 0xFF
}
/// None: everything belongs to the expression, and the comma is an operator, too.
pub const SEQUENCE: u32 = level(class::COMMA - 1);
/// An element of a list, which ends with a comma.
pub const ELEMENT: u32 = level(class::COMMA);
/// The operand of a prefix operator, with calls and members.
pub const PREFIXED: u32 = level(class::POWER);
/// Only the first operand is read, without what follows it.
pub const OPERAND: u32 = level(class::MARKED - 1);
/// The level `ELEMENT` in place of `SEQUENCE`: `a = b, c` is not `a = (b, c)`.
#[inline(always)]
pub const fn without_comma(ctx: u32) -> u32 {
    const { assert!(SEQUENCE | 0x100 == ELEMENT && ELEMENT | 0x100 == ELEMENT) };
    ctx | 0x100
}
/// The other way round.
#[inline(always)]
pub const fn with_comma(ctx: u32) -> u32 {
    debug_assert!(!is_bound(ctx));
    ctx & !0x100
}
/// Whether an operator in front of the operand binds it before an assignment, a conditional or an arrow function could.
#[inline(always)]
pub const fn is_bound(ctx: u32) -> bool {
    ctx as u16 as u32 > ELEMENT
}

/// The context of a function's body, to which `YIELD` and `AWAIT` have to be added.
pub const BODY: u32 = IN | ANY | RETURN | ELEMENT;

/// The context between brackets, for an element of a list.
#[inline(always)]
pub const fn fresh(ctx: u32) -> u32 {
    ctx & (FLAGS & !(BRANCH | DECORATOR | CALLEE)) | IN | ELEMENT
}
// What `Parser::found` says about a source that may be a script or a module.

/// It has syntax that only modules have.
pub const MODULE: u32 = 1;
/// `await` has been an operator outside of all functions where a script could mean the name.
pub const AWAITS: u32 = 2;
/// The same where the name would make no sense.
pub const SURELY_AWAITS: u32 = 4;

/// The bits of `FACTS`.
pub const NAMEISH: u8 = 1;
pub const IDENTISH: u8 = 2;
/// Also a name behind a dot.
pub const PROPERTY: u8 = 8;
/// A key of an object that is one token.
pub const KEY: u8 = 16;
/// Behind a word that may be a modifier: it is the name of the member instead.
pub const ENDS_NAME: u8 = 32;

/// Kinds that can stand as a name in some context.
const fn is_identish(k: u8) -> bool {
    k == Ident
        || k == IdentEscaped
        || matches!(k, KwLet | KwStatic | KwAsync | KwAwait | KwOf | KwFrom | KwAs | KwYield | KwUsing)
        || (k >= KwAbstract && k <= KwUnknown)
}

pub static FACTS: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let k = i as u8;
        if k == Ident || k == IdentEscaped || (k >= KwBreak && k <= KwUsing && k != Invalid) || (k >= KwAbstract && k <= KwUnknown) {
            t[i] |= NAMEISH | PROPERTY | KEY;
        }
        if matches!(k, PrivateIdent | PrivateIdentEscaped) {
            t[i] |= PROPERTY;
        }
        if is_identish(k) {
            t[i] |= IDENTISH;
        }
        if matches!(k, Number | Decimal | Float | Binary | Octal | Hex | String | BigInt) {
            t[i] |= KEY;
        }
        if matches!(k, LParen | Eq | Semi | RBrace | Comma | Colon | Eof | Question | Bang | Lt | At) {
            t[i] |= ENDS_NAME;
        }
        i += 1;
    }
    t
};

/// The contexts in which a kind cannot be a name: `yield` in generators, `await` in async code and at the top of modules, what is no name anywhere in
/// all of them.
static RESERVED: [u8; 256] = {
    let mut t = [(ANY >> 16) as u8; 256];
    let mut i = 0;
    while i < 256 {
        if is_identish(i as u8) {
            t[i] = match i as u8 {
                KwYield => (YIELD >> 16) as u8,
                KwAwait => (AWAIT >> 16) as u8,
                _ => 0,
            };
        }
        i += 1;
    }
    t
};

/// No error yet.
pub const NO_ERROR: usize = usize::MAX;
/// How much of the stack rules may use that call each other. The smallest thread that is of use has 8 MB.
const STACK: usize = 5 << 20;

/// So many tokens get their leaves and their look-ahead at once, just before the rules get there. What the leaves and the nodes above them take, 40 to 50
/// bytes for a token each, is still in the cache then. With debug assertions there are fewer, so that short programs get to the ends of stretches as well.
const AHEAD: usize = if cfg!(debug_assertions) { 128 } else { 2048 };
/// Where the look-ahead of a token exists, there are leaves for so many tokens behind it, more than the longest simple operand has.
const NEAR: usize = 64;
/// The leaves of so many tokens in front of the next stretch stay.
const KEPT: usize = 256;
/// So a rule may look back this far from the last token that it or any other rule has looked at. What lies between a name and something behind it can be a type or
/// an expression of any length: then the rule has to take the leaf of the name first. With debug assertions this is checked everywhere, not only where a
/// stretch ends, and with a distance that short programs get beyond.
pub(crate) const BACK: usize = if cfg!(debug_assertions) { 8 } else { KEPT - NEAR };
const _: () = assert!(AHEAD % 64 == 0 && STRETCH % 64 == 0 && KEPT % 64 == 0 && KEPT > 2 * NEAR);

/// A line of the cache. What is written with vectors begins with one, so that none of them has to go to two lines.
#[derive(Clone, Copy, Default)]
#[repr(C, align(64))]
struct Line([u64; 8]);
/// Eight leaves that are not there.
const NO_LEAVES: Line = Line([0; 8]);
/// The entries of 32 tokens that the look-ahead has not got to.
const LATER_ENTRIES: Line = Line([LATER_ENTRY as u64 * 0x0001_0001_0001_0001; 8]);
/// So many leaves come first in the memory for them, since the pass that makes them may look at the two in front of a stretch.
const FRONT: usize = 8;

/// The working memory of a parser, which it keeps between files.
#[derive(Default)]
pub struct Memory {
    /// The leaves of the last few thousand tokens: for each of them the one that ends with it, see `ast_common::leaves`.
    val: Vec<Line>,
    /// For each token what follows if an expression starts with it, see `ahead.rs`. Between files all of them are `LATER_ENTRY`.
    ahead: Vec<Line>,
    illegal: Vec<u32>,
    list: Vec<u64>,
    vain: Vec<(u32, u32)>,
    marked: Vec<u64>,
    nothing: [Line; 4],
}
impl Memory {
    /// To be called for every file, which has `n` tokens and these marks, before a parser is made for it.
    pub fn prepare(&mut self, n: usize, marks: &Marks) {
        if self.val.is_empty() {
            self.val = vec![NO_LEAVES; (FRONT + KEPT + AHEAD + 64) / 8 + 1];
        }
        if 32 * self.ahead.len() < n + 130 {
            self.ahead = vec![LATER_ENTRIES; (n + 130).div_ceil(32).next_power_of_two()];
        }
        self.nothing = [Line([0; 8]); 4];
        if self.list.capacity() < most_listed(n) {
            // Nothing is in the old one that has to be kept.
            self.list = Vec::with_capacity(most_listed(n).next_power_of_two());
        }
        self.marked.clear();
        if !marks.is_empty() {
            self.marked.resize(n / 64 + 1, 0);
            for m in &marks.list {
                self.marked[m.token as usize / 64] |= 1 << (m.token % 64);
            }
        }
    }
}

/// A parser at work. Its rules take the token to start with and the context, and give back what they made and the token behind it. None of them needs to know
/// how the parser got there.
//
// In this order what is read all the time has the short addresses, below 128.
#[repr(C)]
pub struct Parser<'a, 't> {
    pub(crate) kinds: *const u8,
    pub(crate) spans: *const u64,
    pub(crate) src: *const u8,
    /// `Memory::ahead`
    ahead: *mut u16,
    /// The leaf of token `i` is at `val + i`, which is a place in `Memory::val` if that has the leaf.
    val: *mut Val,
    /// The end of what is free of the block for nodes, a multiple of 8. Nodes take their memory from there downwards, as oxc's arena does: if the arena is
    /// used again for the next file, that one gets the same memory, which is still in the cache, however large the two are.
    pub bump: *mut u8,
    /// The end of the stack on which lists grow whose length nobody knows.
    pub(crate) top: *mut u64,
    /// The third word of every vector.
    pub(crate) arena: u64,
    /// How deep the stack may grow. Once that has been too little nothing is enough.
    floor: usize,
    /// The token at which the program was refused, or `NO_ERROR`. From then on all rules return the end of the file, where every loop ends, and nodes without
    /// a meaning.
    pub err: usize,
    /// The tokens behind comments that say something about the code, a bit for each token. Null if there are none.
    marked: *mut u64,
    pub(crate) ts: bool,
    pub(crate) jsx: bool,
    /// `MODULE` and `AWAITS`.
    pub found: u32,
    pub(crate) n: usize,
    /// The tokens in front of this one have had their leaves, and those from `low` on still have them.
    made: usize,
    low: usize,
    /// The look-ahead of the tokens in front of this one is gone again.
    forgotten: usize,
    /// How many attempts are at work, which may have to go back to where they started.
    attempts: usize,
    leaf_room: Vec<Line>,
    /// Zeros that a node without a meaning points at. Writing to them does no harm.
    nothing: *mut u8,
    /// The number of `{ a = 1 }` that no pattern has claimed yet, which they need to be legal, and the token of the last one.
    pub covers: usize,
    pub(crate) cover: usize,
    /// The last token at which `await` has been a name in an expression, not counting functions that are over: the parameters of `async (a = await) => b`
    /// cannot have one.
    pub(crate) awaited: usize,
    pub input: Input<'a, 't>,
    /// The pass that makes the leaves. It knows the parts of templates with escapes that only a tag makes legal.
    pub(crate) leaves: Leaves,
    marks: &'t Marks,
    pub(crate) comments: *mut [Comment],
    /// Tokens at which an attempt to read something has failed, with the kind of attempt, in order.
    vain: Vec<(u32, u32)>,
    /// The last token that any failed attempt has read.
    reached: usize,
    /// The comments with a meaning that something has claimed.
    claimed: Vec<((u32, u32), CommentContent)>,
    pub(crate) blank: &'t Blank,
    /// The ends of the block for nodes and of the stack.
    #[cfg(debug_assertions)]
    ends: (*mut u8, *mut u64),
    /// The last token that somebody has looked at, see `BACK`.
    #[cfg(debug_assertions)]
    last: std::cell::Cell<usize>,
}

/// The state that an attempt has to restore if it fails.
#[derive(Clone, Copy)]
pub(crate) struct Saved {
    bump: *mut u8,
    top: *mut u64,
    err: usize,
    covers: usize,
    cover: usize,
    found: u32,
    awaited: usize,
    attempts: usize,
    claimed: usize,
    #[cfg(debug_assertions)]
    last: usize,
}

/// The end of the stack. The address of a local variable would do as well, but a function that has one cannot leave the rest to another function without
/// waiting for it, as many rules do.
#[inline(always)]
fn stack_pointer() -> usize {
    let end: usize;
    // SAFETY: this copies a register.
    unsafe { std::arch::asm!("mov {}, rsp", out(reg) end, options(nomem, nostack, preserves_flags)) };
    end
}

/// The most memory that the nodes of `n` tokens can take, without the leaves.
pub fn most(n: usize) -> usize {
    256 * n + 4096
}
/// The longest a stack for lists can get, in words. A file full of directives, which are one token each, needs the most.
fn most_listed(n: usize) -> usize {
    10 * n + 1024
}

impl<'a, 't> Parser<'a, 't> {
    /// Nodes go down from `bump`, leaves up from there.
    ///
    /// # Safety
    /// `memory` has to be prepared for the file, and there have to be `most(n)` bytes in front of `bump` and `ast_common::leaves::most` behind it.
    pub unsafe fn new(input: Input<'a, 't>, bump: *mut u8, marks: &'t Marks, comments: *mut [Comment], blank: &'t Blank, memory: &mut Memory) -> Self {
        memory.vain.clear();
        let mut leaf_room = std::mem::take(&mut memory.val);
        let val = leaf_room.as_mut_ptr().cast::<Val>().add(FRONT);
        let mut parser = Self {
            kinds: input.kinds.as_ptr(),
            spans: input.spans.as_ptr().cast(),
            src: input.text.as_ptr(),
            ahead: memory.ahead.as_mut_ptr().cast(),
            val,
            bump,
            top: memory.list.as_mut_ptr().add(4),
            arena: arena(input.allocator),
            err: NO_ERROR,
            covers: 0,
            cover: 0,
            ts: input.ts(),
            jsx: input.jsx(),
            marked: if marks.is_empty() { std::ptr::null_mut() } else { memory.marked.as_mut_ptr() },
            n: input.n,
            made: 0,
            low: 0,
            forgotten: 0,
            attempts: 0,
            leaf_room,
            nothing: memory.nothing.as_mut_ptr().cast(),
            floor: stack_pointer().saturating_sub(STACK),
            leaves: Leaves::new(&input, val, bump, std::mem::take(&mut memory.illegal)),
            input,
            marks,
            comments,
            vain: std::mem::take(&mut memory.vain),
            reached: 0,
            found: 0,
            awaited: 0,
            claimed: Vec::new(),
            blank,
            #[cfg(debug_assertions)]
            ends: (bump.wrapping_sub(most(input.n)), memory.list.as_mut_ptr().wrapping_add(most_listed(input.n))),
            #[cfg(debug_assertions)]
            last: std::cell::Cell::new(0),
        };
        parser.prepare(0);
        parser
    }
    /// Gives back what can be used again.
    pub unsafe fn finish(mut self, memory: &mut Memory) {
        // The last vector may have gone beyond the end of the file.
        self.forget(self.n + 40);
        memory.vain = self.vain;
        memory.val = self.leaf_room;
        memory.illegal = self.leaves.illegal;
    }

    /// Takes the look-ahead up to token `to` away, so that `Memory::ahead` has nothing but what belongs to the tokens at hand.
    unsafe fn forget(&mut self, to: usize) {
        std::slice::from_raw_parts_mut(self.ahead.add(self.forgotten), to - self.forgotten).fill(LATER_ENTRY);
        self.forgotten = to;
    }

    /// Makes the leaves up to token `p` and further, and the look-ahead for all but the last `NEAR` of them. The rules get here from an entry that says `LATER`
    /// or from a leaf that is not there yet, so that none of them has to think of it.
    #[cold]
    #[inline(never)]
    pub(crate) unsafe fn prepare(&mut self, p: usize) {
        let n = self.n;
        loop {
            let (from, to) = (self.made, n.min(self.made + AHEAD));
            if FRONT + to + 66 > self.low + 8 * self.leaf_room.len() {
                self.move_leaves(from);
            }
            if self.attempts == 0 {
                self.forget(self.low);
            }
            let mut i = from;
            while i < to {
                self.leaves.stretch(&self.input, i, to.min(i + STRETCH));
                i += STRETCH;
            }
            self.made = to;
            let (from, to) = (from.saturating_sub(NEAR), if to == n { n } else { to - NEAR });
            if self.ts { look_ahead::<true>(self.kinds, self.ahead, from, to) } else { look_ahead::<false>(self.kinds, self.ahead, from, to) }
            if to == n {
                // Also behind a dot, where every loop has to end, too.
                std::slice::from_raw_parts_mut(self.ahead.add(n), 8).fill(END_ENTRY);
            }
            let marks = &self.marks.list;
            let first = if marks.is_empty() { 0 } else { marks.partition_point(|m| (m.token as usize) < from) };
            for m in marks[first..].iter().take_while(|m| (m.token as usize) < to.min(n)) {
                *self.ahead.add(m.token as usize) = MARKED_ENTRY;
            }
            if self.made >= n.min(p + NEAR + 1) {
                return;
            }
        }
    }

    /// Makes room for the leaves of a stretch that begins with token `from`: in place of the oldest ones, or in more memory if an attempt may need them again.
    unsafe fn move_leaves(&mut self, from: usize) {
        let low = if self.attempts == 0 { from.saturating_sub(KEPT) } else { self.low };
        let first = self.val.wrapping_add(low).wrapping_sub(FRONT);
        let len = from - low + FRONT;
        if self.attempts == 0 {
            std::ptr::copy(first, self.leaf_room.as_mut_ptr().cast(), len);
        } else {
            let mut more = vec![NO_LEAVES; 2 * self.leaf_room.len()];
            std::ptr::copy_nonoverlapping(first, more.as_mut_ptr().cast(), len);
            self.leaf_room = more;
        }
        self.low = low;
        self.val = self.leaf_room.as_mut_ptr().cast::<Val>().add(FRONT).wrapping_sub(low);
        self.leaves.val = self.val;
    }

    // Tokens. All of these have to be called with a token up to `n`, behind which there is room to look ahead.

    #[inline(always)]
    pub(crate) unsafe fn k(&self, i: usize) -> u8 {
        *self.kinds.add(i)
    }
    /// What follows if a simple operand starts with token `i`, see `ahead.rs`.
    #[inline(always)]
    pub(crate) unsafe fn entry(&self, i: usize) -> u16 {
        #[cfg(debug_assertions)]
        self.look_at(i);
        *self.ahead.add(i)
    }
    /// The leaf that ends with token `i`, which `entry` or an earlier token has shown to be there.
    #[inline(always)]
    pub(crate) unsafe fn made_leaf(&self, i: usize) -> Val {
        debug_assert!(i >= self.low && i < self.made);
        #[cfg(debug_assertions)]
        self.look_at(i);
        *self.val.wrapping_add(i)
    }
    /// The same for the operand that ends in front of token `q`.
    #[inline(always)]
    pub(crate) unsafe fn leaf_before(&self, q: usize) -> Val {
        debug_assert!(q >= self.low && q <= self.made + 1);
        *self.val.wrapping_add(q).wrapping_sub(1)
    }
    /// The leaf that ends with token `i`.
    #[inline(always)]
    pub(crate) unsafe fn leaf(&mut self, i: usize) -> Val {
        if i < self.made { self.made_leaf(i) } else { self.later_leaf(i) }
    }
    /// The same if it is not there yet. Behind an error nothing is made any more.
    #[cold]
    #[inline(never)]
    unsafe fn later_leaf(&mut self, i: usize) -> Val {
        if self.failed() || i >= self.n {
            return self.nothing();
        }
        self.prepare(i);
        self.made_leaf(i)
    }
    /// Whether token `i` is close enough to the last one that somebody has looked at, see `BACK`.
    #[cfg(debug_assertions)]
    fn look_at(&self, i: usize) {
        assert!(i + BACK >= self.last.get(), "token {i} may have no leaf any more, the rules have got to {}", self.last.get());
        self.last.set(self.last.get().max(i));
    }
    #[inline(always)]
    pub(crate) unsafe fn is(&self, i: usize, fact: u8) -> bool {
        *FACTS.get_unchecked(self.k(i) as usize) & fact != 0
    }
    /// Whether token `i` can be a name in `ctx`.
    #[inline(always)]
    pub(crate) unsafe fn is_name(&self, i: usize, ctx: u32) -> bool {
        *RESERVED.get_unchecked(self.k(i) as usize) as u32 & ctx >> 16 == 0
    }
    #[inline(always)]
    pub(crate) unsafe fn start(&self, i: usize) -> u32 {
        *self.spans.add(i).cast()
    }
    /// The end of token `i`.
    #[inline(always)]
    pub(crate) unsafe fn end(&self, i: usize) -> u32 {
        *self.spans.add(i).cast::<u32>().add(1)
    }
    pub(crate) unsafe fn span(&self, p: usize, q: usize) -> Span {
        Span::new(self.start(p), self.end(q - 1))
    }
    pub(crate) unsafe fn text(&self, i: usize) -> &'a str {
        self.input.text.get_unchecked(self.start(i) as usize..self.end(i) as usize)
    }
    /// Whether token `i` is this word, which the lexer has no kind for.
    #[inline]
    pub(crate) unsafe fn is_word(&self, i: usize, word: &str) -> bool {
        self.k(i) == Ident && self.text(i) == word
    }
    /// Whether token `i` is spelled like a word that is a name in no context. The lexer calls every word behind a dot a name.
    pub(crate) unsafe fn is_reserved_word(&self, i: usize) -> bool {
        let text = self.text(i);
        let sometimes = ["let", "static", "implements", "interface", "package", "private", "protected", "public", "await", "yield"];
        is_reserved_keyword(text) && !sometimes.contains(&text)
    }
    /// Whether a line ends between tokens `i - 1` and `i`.
    #[inline]
    pub(crate) unsafe fn nl(&self, i: usize) -> bool {
        if i == 0 {
            return true;
        }
        let mut a = self.end(i - 1) as usize;
        let b = self.start(i) as usize;
        while a < b {
            let c = *self.src.add(a);
            if c == b'\n' || c == b'\r' || c == 0xE2 && *self.src.add(a + 1) == 0x80 && *self.src.add(a + 2) & 0xFE == 0xA8 {
                return true;
            }
            a += 1;
        }
        false
    }

    /// The token behind `kind`, which has to be the one at `p`.
    #[inline(always)]
    pub(crate) unsafe fn expect(&mut self, p: usize, kind: u8) -> usize {
        if self.k(p) == kind { p + 1 } else { self.fail(p) }
    }
    /// The token behind the end of a statement.
    #[inline(always)]
    pub(crate) unsafe fn semicolon(&mut self, p: usize) -> usize {
        if self.k(p) == Semi { p + 1 } else { self.no_semicolon(p) }
    }
    #[inline(never)]
    unsafe fn no_semicolon(&mut self, p: usize) -> usize {
        if matches!(self.k(p), RBrace | Eof) || self.nl(p) { p } else { self.fail(p) }
    }

    // Errors

    /// Refuses the program because of the token at `p`. Gives back the end of the file.
    #[cold]
    #[inline(never)]
    pub(crate) fn fail(&mut self, p: usize) -> usize {
        if self.err == NO_ERROR {
            self.err = p.min(self.n);
        }
        self.n
    }
    #[cold]
    #[inline(never)]
    pub(crate) fn refuse(&mut self, p: usize) -> (Val, usize) {
        self.fail(p);
        (self.nothing(), self.n)
    }
    /// What stands for a node when there has been an error.
    #[inline(always)]
    pub(crate) fn nothing(&self) -> Val {
        Val::new(0, self.nothing)
    }
    #[inline(always)]
    pub(crate) fn failed(&self) -> bool {
        self.err != NO_ERROR
    }
    /// Whether the stack is used up. This refuses the program for good, whatever attempts there are, but does not end the process. Every circle of rules has to
    /// ask in one place.
    #[inline(always)]
    pub(crate) fn full(&mut self, p: usize) -> bool {
        self.is_full() && self.exhaust(p)
    }
    #[inline(always)]
    pub(crate) fn is_full(&self) -> bool {
        stack_pointer() < self.floor
    }
    #[cold]
    #[inline(never)]
    pub(crate) fn exhausted(&mut self, p: usize) -> (Val, usize) {
        self.exhaust(p);
        (self.nothing(), self.n)
    }
    #[cold]
    #[inline(never)]
    fn exhaust(&mut self, p: usize) -> bool {
        self.floor = usize::MAX;
        self.fail(p);
        true
    }
    pub(crate) fn is_exhausted(&self) -> bool {
        self.floor == usize::MAX
    }

    // Attempts. TypeScript has places where only trying shows what something is.

    pub(crate) fn save(&mut self) -> Saved {
        self.attempts += 1;
        let (bump, top, err, covers, cover) = (self.bump, self.top, self.err, self.covers, self.cover);
        Saved {
            bump,
            top,
            err,
            covers,
            cover,
            found: self.found,
            awaited: self.awaited,
            attempts: self.attempts - 1,
            claimed: self.claimed.len(),
            #[cfg(debug_assertions)]
            last: self.last.get(),
        }
    }
    pub(crate) fn restore(&mut self, s: Saved) {
        (self.bump, self.top, self.err, self.covers, self.cover) = (s.bump, s.top, s.err, s.covers, s.cover);
        (self.found, self.awaited, self.attempts) = (s.found, s.awaited, s.attempts);
        #[cfg(debug_assertions)]
        self.last.set(s.last);
        if self.claimed.len() > s.claimed {
            self.take_back(s.claimed);
        }
    }
    /// The attempt has been successful.
    pub(crate) fn keep(&mut self, s: Saved) {
        self.attempts = s.attempts;
    }
    /// The comments that an attempt has claimed are free again.
    #[cold]
    fn take_back(&mut self, count: usize) {
        // SAFETY: nobody else has the comments while the program is read.
        let comments = unsafe { &mut *self.comments };
        for ((from, to), content) in self.claimed.drain(count..) {
            let before = if content == CommentContent::Pure { CommentContent::PureNotApplied } else { CommentContent::NoSideEffectsNotApplied };
            for c in comments[from as usize..to as usize].iter_mut().filter(|c| c.content == content) {
                c.content = before;
            }
        }
    }
    /// Whether the same attempt at `p` has failed before. Without this list the work would double with every level of
    /// `a ? (b, a ? (b, a ? (b, c) : d) : d) : d`: whoever tries to read something around an attempt in another way gets there again.
    #[inline(always)]
    pub(crate) fn in_vain(&self, p: usize, what: u32) -> bool {
        !self.vain.is_empty() && self.vain.binary_search(&(p as u32, what)).is_ok()
    }
    /// Notes that an attempt at `p` has failed after reading up to `end`.
    #[cold]
    pub(crate) fn note(&mut self, p: usize, end: usize, what: u32) {
        // What attempts inside of this one have read counts as well.
        self.reached = self.reached.max(end);
        if self.reached > p + 16
            && let Err(at) = self.vain.binary_search(&(p as u32, what))
        {
            self.vain.insert(at, (p as u32, what));
        }
    }

    // Memory

    /// Room for a node.
    #[inline(always)]
    pub(crate) unsafe fn take(&mut self, size: usize) -> *mut u8 {
        self.bump = self.bump.sub(size);
        ast_common::raw::soon(self.bump.wrapping_sub(ast_common::raw::SOON));
        #[cfg(debug_assertions)]
        assert!(self.bump >= self.ends.0 && self.top <= self.ends.1);
        self.bump
    }
    /// A new node from token `p` up to the one in front of `q`, with its small fields in `small`.
    #[inline(always)]
    pub(crate) unsafe fn node(&mut self, size: usize, p: usize, q: usize, id: u32, small: u32) -> *mut u8 {
        let node = self.take(size);
        self.head(node, p, q, id, small);
        node
    }
    #[inline(always)]
    pub(crate) unsafe fn head(&self, node: *mut u8, p: usize, q: usize, id: u32, small: u32) {
        *node.cast::<u64>() = self.start(p) as u64 | (self.end(q - 1) as u64) << 32;
        *node.cast::<u64>().add(1) = id as u64 | (small as u64) << 32;
    }

    // Lists. Their elements wait on a stack until the end is found, and are copied into the arena then.

    #[inline(always)]
    pub(crate) unsafe fn push(&mut self, v: Val) {
        *self.top = v.0;
        self.top = self.top.add(1);
    }
    /// The elements on the stack from `base` on as a vector of enums at `to`.
    #[inline(always)]
    pub(crate) unsafe fn list(&mut self, base: *mut u64, to: *mut u8) {
        let (top, end) = (self.top, self.bump);
        let len = top.offset_from_unsigned(base);
        let items = self.take(16 * len);
        self.top = base;
        widen(base, top, end);
        vector(to, items, len, self.arena);
    }
    /// The same for elements that are not pointers but nodes of `WORDS` words.
    #[inline(always)]
    pub(crate) unsafe fn structs<const WORDS: usize>(&mut self, base: *mut u64, to: *mut u8) {
        let words = self.top.offset_from_unsigned(base);
        let items = self.take(8 * words);
        // Word by word, for the same reason as in `widen`
        for i in 0..words {
            *items.cast::<u64>().add(i) = *base.add(i);
        }
        self.top = base;
        vector(to, items, words / WORDS, self.arena);
    }
    /// An empty vector.
    #[inline(always)]
    pub(crate) unsafe fn empty(&self, to: *mut u8) {
        vector(to, 8 as *const u8, 0, self.arena);
    }

    // Comments that have an effect

    /// Whether comments in front of token `p` say something about the code behind them.
    #[inline(always)]
    pub(crate) unsafe fn is_marked(&self, p: usize) -> bool {
        !self.marked.is_null() && *self.marked.add(p / 64) >> (p % 64) & 1 != 0
    }
    /// Makes the comments in front of token `p` ordinary ones.
    #[cold]
    pub(crate) unsafe fn unmark(&mut self, p: usize) {
        *self.marked.add(p / 64) &= !(1 << (p % 64));
    }
    /// The comments `/* @__PURE__ */` in front of token `p`.
    #[inline(always)]
    pub(crate) fn pure(&self, p: usize) -> Option<(u32, u32)> {
        self.marks.pure(p)
    }
    #[inline(always)]
    pub(crate) fn no_side_effects(&self, p: usize) -> Option<(u32, u32)> {
        self.marks.no_side_effects(p)
    }
    #[cold]
    pub(crate) unsafe fn applied(&mut self, range: (u32, u32), content: CommentContent) {
        let comments = &mut *self.comments;
        if comments[range.1 as usize - 1].content != content {
            self.claimed.push((range, content));
        }
        applied(comments, range, content);
    }
}

/// Writes the nodes between `from` and `top` as enums of 16 bytes: the number of the variant in the first byte, the pointer in the second half. Begins at `end`
/// with the last ones, always four at a time, so that most lists need no branch: the up to three that are too many go where nothing is yet.
///
/// Each of them is loaded for itself. The last ones have just been written, and a load that takes several stores together has to wait until they have reached
/// the cache.
#[inline(always)]
unsafe fn widen(from: *const u64, mut top: *const u64, mut end: *mut u8) {
    loop {
        for i in 1..=4 {
            Val(*top.sub(i)).write(end.sub(16 * i));
        }
        (top, end) = (top.sub(4), end.sub(4 * 16));
        if top <= from {
            return;
        }
    }
}
