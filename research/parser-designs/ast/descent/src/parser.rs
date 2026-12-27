//! What all rules share: the tokens, the memory for nodes, the stack for lists, and what happens when something is wrong.
use crate::expressions::POWERS;
use crate::nodes::Blank;
use ast_common::Input;
use ast_common::comments::{Marks, applied};
use ast_common::kinds::*;
use ast_common::raw::{Val, arena, vector};
use core::arch::x86_64::*;
use oxc_ast::ast::{Comment, CommentContent};
use oxc_span::Span;
use oxc_syntax::keyword::is_reserved_keyword;

// What the code around a rule allows.

/// `in` is an operator.
pub const IN: u32 = 1;
/// `yield` is an operator.
pub const YIELD: u32 = 2;
/// `await` is an operator.
pub const AWAIT: u32 = 4;
/// `return` is allowed.
pub const RETURN: u32 = 8;
/// `import` and `export` are allowed.
pub const OUTER: u32 = 16;
/// The body of `if`, `while` and the like, which cannot be a declaration.
pub const ALONE: u32 = 32;
/// With `ALONE`: but it can be a function.
pub const FUNCTION_TOO: u32 = 64;
/// Set in every context: the bit of tokens that are a name in none of them, see `RESERVED`.
pub const ANY: u32 = 128;
/// Between `?` and `:`, where `(a): b => c` is an arrow function only if another `:` follows.
pub const BRANCH: u32 = 256;
/// Behind `declare` or in a file of declarations, where a pattern needs no value and a comma can follow a rest element.
pub const AMBIENT: u32 = 512;
/// In the expression of a decorator, which ends in front of `[`.
pub const DECORATOR: u32 = 1024;
/// In the callee of `new`, which ends in front of the arguments.
pub const CALLEE: u32 = 2048;
/// Outside of all functions in a source that is a module only if something in it says so, see `Parser::found`.
pub const UNDECIDED: u32 = 4096;

/// The context of a function's body, to which `YIELD` and `AWAIT` have to be added.
pub const BODY: u32 = IN | ANY | RETURN;

/// The bits for all of these. The upper half of a context is for operators.
pub const FLAGS: u32 = 0xFFFF;

/// The context between brackets.
#[inline(always)]
pub const fn fresh(ctx: u32) -> u32 {
    ctx & (FLAGS & !(BRANCH | DECORATOR | CALLEE)) | IN
}

// What `Parser::found` says about a source that may be a script or a module.

/// It has syntax that only modules have.
pub const MODULE: u32 = 1;
/// `await` has been an operator outside of all functions where a script could mean the name.
pub const AWAITS: u32 = 2;
/// The same where the name would make no sense.
pub const SURELY_AWAITS: u32 = 4;

// How tight an operator binds. A context has such a number in its upper half, and a rule for expressions reads only operators above it. Without one it reads
// all but the comma. These are the numbers in their place, so that one comparison with the context is enough.
pub const ASSIGN: u32 = 1 << 16;
pub const CONDITION: u32 = 2 << 16;
pub const COALESCE: u32 = 3 << 16;
pub const OR: u32 = 4 << 16;
pub const RELATION: u32 = 10 << 16;
pub const POWER: u32 = 14 << 16;
/// What is part of an operand: member access, calls and so on.
pub const SUFFIX: u32 = 15 << 16;
/// Nothing binds as tight as that: only the first operand is read, without what follows it.
pub const OPERAND: u32 = 16 << 16;

/// The bits of `FACTS`.
pub const NAMEISH: u8 = 1;
pub const IDENTISH: u8 = 2;
/// A leaf that is an operand in every context, whatever follows it.
pub const PLAIN: u8 = 4;
/// Also a name behind a dot.
pub const PROPERTY: u8 = 8;
/// A key of an object that is one token.
pub const KEY: u8 = 16;
/// Behind a word that may be a modifier: it is the name of the member instead.
pub const ENDS_NAME: u8 = 32;
/// A name behind a dot that is what the text says, without escapes and without `#`.
pub const WRITTEN: u8 = 64;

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
            if k != IdentEscaped {
                t[i] |= WRITTEN;
            }
        }
        if matches!(k, PrivateIdent | PrivateIdentEscaped) {
            t[i] |= PROPERTY;
        }
        if is_identish(k) {
            t[i] |= IDENTISH;
            if !matches!(k, KwAsync | KwAwait | KwYield) {
                t[i] |= PLAIN;
            }
        }
        if matches!(k, Number | Decimal | Float | Binary | Octal | Hex | String | BigInt) {
            t[i] |= PLAIN | KEY;
        }
        if matches!(k, RegExp | TemplateNoSub | KwThis | KwNull | KwTrue | KwFalse) {
            t[i] |= PLAIN;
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
    let mut t = [ANY as u8; 256];
    let mut i = 0;
    while i < 256 {
        if is_identish(i as u8) {
            t[i] = match i as u8 {
                KwYield => YIELD as u8,
                KwAwait => AWAIT as u8,
                _ => 0,
            };
        }
        i += 1;
    }
    t
};

/// How far the lexer's tables of values have been read. Only the variant without the pass over the leaves needs it.
#[derive(Clone, Copy, Default, Debug)]
pub struct Cursors {
    pub numbers: usize,
    pub strings: usize,
    pub bigints: usize,
    pub templates: usize,
    pub regexes: usize,
    /// How many names with escapes there are in front of which token. Unlike the others such a name can be read more than once.
    pub names: (usize, usize),
}
impl Cursors {
    /// Where they are in front of a token, for a parser that starts in the middle of a file.
    pub fn at(kinds: &[u8], token: usize) -> Self {
        let mut c = Self { names: (0, token), ..Self::default() };
        for &k in &kinds[..token] {
            match k {
                Number | Decimal | Float | Binary | Octal | Hex => c.numbers += 1,
                String => c.strings += 1,
                BigInt => c.bigints += 1,
                TemplateNoSub | TemplateHead | TemplateMiddle | TemplateTail => c.templates += 1,
                IdentEscaped | PrivateIdentEscaped => c.names.0 += 1,
                RegExp => c.regexes += 1,
                _ => {}
            }
        }
        c
    }
}

/// No error yet.
pub const NO_ERROR: usize = usize::MAX;
/// How much of the stack rules may use that call each other. The smallest thread that is of use has 8 MB.
const STACK: usize = 5 << 20;

/// The working memory of a parser, which it keeps between files.
#[derive(Default)]
pub struct Memory {
    list: Vec<u64>,
    vain: Vec<(u32, u32)>,
    marked: Vec<u64>,
}
impl Memory {
    /// To be called once for every file, which has `n` tokens and these marks, before a parser is made for it or for a part of it.
    pub fn prepare(&mut self, n: usize, marks: &Marks) {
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
/// how the parser got there, so that it can also be used for a part of a file: whoever does that has to look at `err` and `covers` afterwards.
///
/// `LEAVES` says whether the nodes of all names and literals exist already.
//
// In this order what is read all the time has the short addresses, below 128.
#[repr(C)]
pub struct Parser<'a, 't, const LEAVES: bool> {
    pub(crate) kinds: *const u8,
    pub(crate) spans: *const u64,
    pub(crate) src: *const u8,
    /// How tight operators bind, for this language.
    pub(crate) powers: *const u32,
    /// The leaf that ends with a token, see `ast_common::leaves`.
    pub(crate) val: *const Val,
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
    /// Zeros that a node without a meaning points at. Writing to them does no harm.
    nothing: *mut u8,
    /// The lexer's decoded text, in the arena.
    pub(crate) cooked: *const u8,
    pub read: Cursors,
    /// The number of `{ a = 1 }` that no pattern has claimed yet, which they need to be legal, and the token of the last one.
    pub covers: usize,
    pub(crate) cover: usize,
    /// The last token at which `await` has been a name in an expression, not counting functions that are over: the parameters of `async (a = await) => b`
    /// cannot have one.
    pub(crate) awaited: usize,
    pub input: Input<'a, 't>,
    marks: &'t Marks,
    pub(crate) comments: *mut [Comment],
    /// Tokens at which an attempt to read something has failed, with the kind of attempt, in order.
    vain: Vec<(u32, u32)>,
    /// The last token that any failed attempt has read.
    reached: usize,
    /// Parts of templates with escapes that only a tag makes legal.
    pub(crate) illegal: Vec<u32>,
    /// The comments with a meaning that something has claimed.
    claimed: Vec<((u32, u32), CommentContent)>,
    pub(crate) blank: &'t Blank,
    /// The ends of the block for nodes and of the stack.
    #[cfg(debug_assertions)]
    ends: (*mut u8, *mut u64),
}

/// The state that an attempt has to restore if it fails.
#[derive(Clone, Copy)]
pub(crate) struct Saved {
    bump: *mut u8,
    top: *mut u64,
    err: usize,
    covers: usize,
    cover: usize,
    illegal: usize,
    read: Cursors,
    found: u32,
    awaited: usize,
    claimed: usize,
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

/// What a parser is put together from.
pub struct Parts<'t> {
    /// From `Leaves`. Not read without `LEAVES`.
    pub val: *const Val,
    /// The end of the block for nodes. For a whole file there have to be `most` bytes in front of it.
    pub bump: *mut u8,
    /// Where the lexer's decoded text lies in the arena.
    pub cooked: *const u8,
    pub marks: &'t Marks,
    pub comments: *mut [Comment],
    /// Parts of templates with illegal escapes that the pass over the leaves has found, the first one at the end.
    pub illegal: Vec<u32>,
    /// How far the lexer's tables have been read in front of the first token. Not used with `LEAVES`.
    pub read: Cursors,
    pub blank: &'t Blank,
}

/// The most memory that the nodes of `n` tokens can take, without the leaves.
pub fn most(n: usize) -> usize {
    256 * n + 4096
}
/// The longest a stack for lists can get, in words. A file full of directives, which are one token each, needs the most.
fn most_listed(n: usize) -> usize {
    10 * n + 1024
}

impl<'a, 't, const LEAVES: bool> Parser<'a, 't, LEAVES> {
    /// # Safety
    /// `memory` has to be prepared for the file, and there have to be `most(n)` bytes in front of `parts.bump`. With `LEAVES` the pass over the leaves has to
    /// be over for all tokens that the rules will see.
    pub unsafe fn new(input: Input<'a, 't>, parts: Parts<'t>, memory: &mut Memory) -> Self {
        let nothing = parts.bump.sub(256);
        std::ptr::write_bytes(nothing, 0, 256);
        memory.vain.clear();
        Self {
            kinds: input.kinds.as_ptr(),
            spans: input.spans.as_ptr().cast(),
            src: input.text.as_ptr(),
            powers: POWERS[input.ts() as usize].as_ptr(),
            val: parts.val,
            bump: nothing,
            top: memory.list.as_mut_ptr().add(4),
            arena: arena(input.allocator),
            err: NO_ERROR,
            covers: 0,
            cover: 0,
            ts: input.ts(),
            jsx: input.jsx(),
            marked: if parts.marks.is_empty() { std::ptr::null_mut() } else { memory.marked.as_mut_ptr() },
            n: input.n,
            nothing,
            floor: stack_pointer().saturating_sub(STACK),
            input,
            marks: parts.marks,
            comments: parts.comments,
            vain: std::mem::take(&mut memory.vain),
            reached: 0,
            read: parts.read,
            found: 0,
            awaited: 0,
            cooked: parts.cooked,
            illegal: parts.illegal,
            claimed: Vec::new(),
            blank: parts.blank,
            #[cfg(debug_assertions)]
            ends: (parts.bump.wrapping_sub(most(input.n)), memory.list.as_mut_ptr().wrapping_add(most_listed(input.n))),
        }
    }
    /// Gives back what can be used again.
    pub fn finish(self, memory: &mut Memory) -> Vec<u32> {
        memory.vain = self.vain;
        self.illegal
    }

    // Tokens. All of these have to be called with a token up to `n`, behind which there is room to look ahead.

    #[inline(always)]
    pub(crate) unsafe fn k(&self, i: usize) -> u8 {
        *self.kinds.add(i)
    }
    #[inline(always)]
    pub(crate) unsafe fn is(&self, i: usize, fact: u8) -> bool {
        *FACTS.get_unchecked(self.k(i) as usize) & fact != 0
    }
    /// Whether token `i` can be a name in `ctx`.
    #[inline(always)]
    pub(crate) unsafe fn is_name(&self, i: usize, ctx: u32) -> bool {
        *RESERVED.get_unchecked(self.k(i) as usize) as u32 & ctx == 0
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

    pub(crate) fn save(&self) -> Saved {
        let (bump, top, err, covers, cover) = (self.bump, self.top, self.err, self.covers, self.cover);
        Saved { bump, top, err, covers, cover, illegal: self.illegal.len(), read: self.read, found: self.found, awaited: self.awaited, claimed: self.claimed.len() }
    }
    pub(crate) fn restore(&mut self, s: Saved) {
        (self.bump, self.top, self.err, self.covers, self.cover) = (s.bump, s.top, s.err, s.covers, s.cover);
        (self.read, self.found, self.awaited) = (s.read, s.found, s.awaited);
        if !LEAVES {
            self.illegal.truncate(s.illegal);
        }
        if self.claimed.len() > s.claimed {
            self.take_back(s.claimed);
        }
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
    /// The same for elements that are not pointers but nodes of `WORDS` words. Begins with the last one, like `widen`: the up to three words that are too many
    /// lie in front of it.
    #[inline(always)]
    pub(crate) unsafe fn structs<const WORDS: usize>(&mut self, base: *mut u64, to: *mut u8) {
        let (mut from, mut end) = (self.top, self.bump);
        let len = from.offset_from_unsigned(base) / WORDS;
        let items = self.take(8 * WORDS * len);
        self.top = base;
        while end > items {
            for i in 1..=WORDS.div_ceil(4) {
                _mm256_storeu_si256(end.cast::<__m256i>().sub(i), _mm256_loadu_si256(from.cast::<__m256i>().sub(i)));
            }
            (from, end) = (from.sub(WORDS), end.sub(8 * WORDS));
        }
        vector(to, items, len, self.arena);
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
/// with the last ones, so that the up to three elements that are too many go where nothing is yet.
#[inline(always)]
unsafe fn widen(from: *const u64, mut top: *const u64, end: *mut u8) {
    let mut end = end.cast::<__m256i>();
    loop {
        (top, end) = (top.sub(4), end.sub(2));
        let v = _mm256_loadu_si256(top.cast());
        let nodes = _mm256_srli_epi64::<{ ast_common::raw::SHIFT as i32 }>(v);
        let (even, odd) = (_mm256_unpacklo_epi64(v, nodes), _mm256_unpackhi_epi64(v, nodes));
        _mm256_storeu_si256(end, _mm256_permute2x128_si256::<0x20>(even, odd));
        _mm256_storeu_si256(end.add(1), _mm256_permute2x128_si256::<0x31>(even, odd));
        if top <= from {
            return;
        }
    }
}
