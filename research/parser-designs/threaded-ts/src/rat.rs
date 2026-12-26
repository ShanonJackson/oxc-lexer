//! Threaded recursive descent for JavaScript, TypeScript and JSX. The grammar and what is refused are those of `rdt`, the engine is
//! that of the crate `descent`'s `ra`:
//!
//! * One first pass in SIMD writes the role that every token most likely has, and says for each of them which class follows if it
//!   starts a simple operand (`a`, `1`, `this`, `a.b.c`) and how far that is. Operands are never visited, only the tokens around them.
//! * Every place in the grammar has a table: what to do about the next event, by its class. The table of the current place is the
//!   "return address": a step ends with a jump through it (`become`, a guaranteed tail call), so no step asks where it is.
//! * All state lives in registers; whatever is rare is in a function of its own (rat_rest.rs, rat_types.rs) and costs the frequent
//!   steps nothing. Those functions start the engine again for the expressions and blocks in them.
//!
//! Needs the unstable features `explicit_tail_calls` and `rust_preserve_none_cc`.
use crate::kinds::*;
use crate::roles::*;
use crate::simd::{V, and, eq, ld, likely, lut_js, lut_kind, min, or, sel, sub, sv, unlikely};
use crate::tape::{Out, Tape};
use core::arch::x86_64::*;
use oxc_span::Span;

const IN: u32 = 1;
const YIELD_CTX: u32 = 2;
const AWAIT_CTX: u32 = 4;
/// Inside a function, where `return` may stand.
const RETURN_CTX: u32 = 8;
/// The top level of a module, the only place for `import` and `export`.
const OUTER: u32 = 16;
/// The body of `if`, a loop, `with` or a label: a statement, not a declaration.
const ALONE: u32 = 32;
/// Added to `ALONE` where a plain function may stand all the same: behind `if (..)`, `else` and a label.
const FN_OK: u32 = 64;
/// Set in every context, see `RESERVED`.
const ANY: u32 = 128;
/// In the middle of a conditional, where `(a): b => c` is an arrow function only if a `:` follows.
const TERN: u32 = 256;
/// Behind `declare`, where a pattern needs no value.
const AMBIENT: u32 = 512;
/// What belongs to the function around the code at hand. The other bits belong to a place and follow from the table.
const OWN_CTX: u32 = YIELD_CTX | AWAIT_CTX | RETURN_CTX | ANY | AMBIENT;
/// No context: with it `vain` keeps attempts to read a generic arrow function apart from those to read type arguments, since behind `async`
/// both begin at the same `<`.
const GENERIC: u32 = 1 << 16;
/// The same for the constraint in `infer a extends b`, at `extends`, where the type may be that of a condition.
const INFERRED: u32 = 1 << 17;
/// Not a failure but what came of a look: `({a}) => b` in a type is one of a function, or it is not.
const PATTERN: u32 = 1 << 18;
const NO_PATTERN: u32 = 1 << 19;

/// Modifiers of a type parameter: `const` belongs to classes and functions, `in` and `out` to classes, interfaces and aliases.
const T_CONST: u8 = 1;
const T_IN: u8 = 2;
const T_OUT: u8 = 4;

#[inline(always)]
const fn fresh(ctx: u32) -> u32 {
    (ctx & !TERN) | IN
}
const BP_COMMA: u8 = 1;

/// Token classes, less than 64 of them. What ends an expression comes first, `TPL` to `NAME` are complete operands.
pub mod c {
    macro_rules! consts { ($($n:ident = $v:expr),+ $(,)?) => { $(pub const $n: u8 = $v;)+ } }
    consts! {
        ERR = 0, COMMA = 1, RP = 2, SEMI = 3, COLON = 4, RC = 5, RB = 6, TT = 7, TM = 8, EOF = 9, CLAUSE = 10,
        LP = 11, EQ = 12, LB = 13, ADD = 14, ARROW = 15, QUES = 16, EQL = 17, ANDAND = 18, OROR = 19, DOT = 20, REL = 21, MUL = 22,
        LT = 23, GT = 24, BOR = 25, BAND = 26, NULLISH = 27, AS = 28, BANG = 29, ASOP = 30, QDOT = 31, TH = 32, INCDEC = 33, SHIFT = 34,
        POW = 35, XOR = 36,
        TPL = 37, ID = 38, LIT = 39, THIS = 40, NAME = 41,
        LC = 42, UNOP = 43, FN = 44, NEW = 45, SPREAD = 46, AWAIT = 47, ASYNC = 48, CLASS = 49, IMPORT = 50, JSX = 51, ODD = 52,
        VAR = 53, LET = 54, IF = 55, RETURN = 56, ELSE = 57, FOR = 58, WHILE = 59, EXPORT = 60, THROW = 61, JUMP = 62, RARE = 63,
        // No usual role, which takes the lower six bits only: `keyof`, `readonly`, `unique` and `infer`, which can be names as well
        TW = 64,
        // `switch`, `try` and `do`, whose lower six bits are those of `EOF`, `ODD` and `ELSE`
        SWITCH = 73, TRY = 116, DO = 121,
    }
}

const fn classes(ts: bool) -> [u8; 256] {
    let mut t = [c::ERR; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = c::$c;)+)+ } }
    m! {
        Eof => EOF, Ident | IdentEscaped | KwOf | KwFrom | KwAs | KwStatic | KwUsing => ID,
        String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex | RegExp | KwNull | KwTrue | KwFalse => LIT,
        TemplateNoSub | TemplateNoSubCooked => TPL, TemplateHead | TemplateHeadCooked => TH, TemplateMiddle | TemplateMiddleCooked => TM,
        TemplateTail | TemplateTailCooked => TT, LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB,
        RBracket => RB, Dot => DOT, Ellipsis => SPREAD, Semi => SEMI, Comma => COMMA, Colon => COLON, Question => QUES,
        OptionalChain => QDOT, Nullish => NULLISH, PipePipe => OROR, Arrow => ARROW, Lt | Le | Gt | Ge | KwInstanceof | KwIn => REL,
        Eq => EQ, EqEq | EqEqEq | BangEq | BangEqEq => EQL, Bang | Tilde | KwTypeof | KwVoid | KwDelete => UNOP,
        Plus | Minus => ADD, PlusPlus | MinusMinus => INCDEC, Star | Slash | Percent => MUL, StarStar => POW, Amp => BAND,
        AmpAmp => ANDAND, Pipe => BOR, Caret => XOR, LShift | RShift | URShift => SHIFT,
        PlusEq | MinusEq | StarEq | StarStarEq | SlashEq | PercentEq | AmpEq | AmpAmpEq | PipeEq | PipePipeEq | CaretEq | LShiftEq
            | RShiftEq | URShiftEq | NullishEq => ASOP,
        KwThis => THIS, KwNew => NEW, KwFunction => FN, KwClass => CLASS, KwAsync => ASYNC, KwAwait => AWAIT, KwImport => IMPORT,
        KwExport => EXPORT, KwVar | KwConst => VAR, KwLet => LET, KwIf => IF, KwElse => ELSE, KwFor => FOR, KwWhile | KwWith => WHILE,
        KwReturn => RETURN, KwThrow => THROW, KwBreak | KwContinue => JUMP, KwCase | KwDefault => CLAUSE,
        KwDebugger | KwEnum | KwCatch | KwFinally => RARE, KwSwitch => SWITCH, KwTry => TRY, KwDo => DO,
        KwSuper | KwYield | PrivateIdent | PrivateIdentEscaped | At => ODD, JsxLt => JSX,
    }
    if ts {
        let mut i = KwAbstract;
        while i <= KwUnknown {
            t[i as usize] = c::ID;
            i += 1;
        }
        // A regular expression is an operand but no type.
        m! { Lt => LT, Gt => GT, Bang => BANG, KwAs | KwSatisfies => AS, KwKeyof | KwReadonly | KwUnique | KwInfer => TW, RegExp => ODD, }
    }
    t
}
static CLASS: [[u8; 256]; 2] = [classes(false), classes(true)];

/// The role that a token of a class has unless a step writes another.
static USUAL: [u8; 64] = {
    let mut t = [NONE; 64];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[c::$n as usize] = $c;)+)+ } }
    m! {
        COMMA => SEP, RP | RB | RC => CLOSE, SEMI => SEMI, COLON => PROP_COLON, TT => TPL_TAIL, TM => TPL_MID, CLAUSE => CASE, LP => CALL,
        EQ | ASOP => ASSIGN, LB => INDEX, ADD | EQL | ANDAND | OROR | REL | MUL | LT | GT | BOR | BAND | NULLISH | SHIFT | POW | XOR => BIN,
        ARROW => ARROW, QUES => COND_Q, DOT => DOT, AS => TAS, BANG | UNOP => UNARY, QDOT => QDOT, TH => TPL_HEAD, INCDEC => POSTFIX,
        TPL | LIT => LIT, ID => REF, THIS => THIS, NAME => NAME, LC => BLOCK, FN => FN_DECL, NEW => NEW, SPREAD => SPREAD,
        AWAIT => AWAIT, ASYNC => ASYNC, CLASS => CLASS_DECL, IMPORT => IMPORT, JSX => JSX_ELEM, VAR | LET => VAR, IF => IF,
        RETURN => RETURN, ELSE => ELSE, FOR => FOR, WHILE => WHILE, EXPORT => EXPORT, THROW => THROW, JUMP => BREAK,
    }
    t
};

/// Kinds that can stand as an identifier reference or binding in some context.
const fn is_ident_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || matches!(k, KwLet | KwStatic | KwAsync | KwAwait | KwOf | KwFrom | KwAs | KwYield | KwUsing) || (k >= KwAbstract && k <= KwUnknown)
}
/// Kinds with a name: identifiers and every keyword.
const fn is_name_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || (k >= KwBreak && k != Invalid)
}
const fn is_private(k: u8) -> bool {
    matches!(k, PrivateIdent | PrivateIdentEscaped)
}
const IDENT: u8 = 1;
const NAMED: u8 = 2;
/// Names, strings and numbers.
const KEYED: u8 = 4;
/// Names and private names, what can stand behind a dot.
const DOTTED: u8 = 8;
/// Contextual keywords that can start a declaration.
const WORD: u8 = 16;
/// What can follow `declare`.
const DECLARED: u8 = 32;
static IS: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let k = i as u8;
        if is_ident_kind(k) {
            t[i] |= IDENT;
        }
        if is_name_kind(k) {
            t[i] |= NAMED | KEYED | DOTTED;
        }
        if matches!(k, String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex) {
            t[i] |= KEYED;
        }
        if matches!(k, PrivateIdent | PrivateIdentEscaped) {
            t[i] |= DOTTED;
        }
        if matches!(k, KwType | KwInterface | KwNamespace | KwModule | KwGlobal | KwAbstract | KwDeclare | KwUsing) {
            t[i] |= WORD;
        }
        if matches!(k, KwConst | KwVar | KwLet | KwFunction | KwClass | KwEnum | KwAbstract | KwType | KwInterface | KwNamespace | KwModule | KwGlobal | KwAsync | KwImport) {
            t[i] |= DECLARED;
        }
        i += 1;
    }
    t
};
/// The contexts in which a kind cannot be a name: `yield` in generators, `await` in async code and at the top
/// of modules, anything that is no identifier in all of them.
static RESERVED: [u8; 256] = {
    let mut t = [ANY as u8; 256];
    let mut i = 0;
    while i < 256 {
        if is_ident_kind(i as u8) {
            t[i] = match i as u8 {
                KwYield => YIELD_CTX as u8,
                KwAwait => AWAIT_CTX as u8,
                _ => 0,
            };
        }
        i += 1;
    }
    t
};
/// Whether kind `k` can be a name in `ctx`.
#[inline(always)]
fn is_name(k: u8, ctx: u32) -> bool {
    RESERVED[k as usize] as u32 & ctx == 0
}

const NO: u32 = u32::MAX;
/// No token.
const NOWHERE: usize = usize::MAX;
/// Set in a position: a complete assignment expression ends there, no operator can follow.
const WHOLE: usize = 1 << 63;
/// Set in a position: an operand ends there that no call, member or `=` can follow.
const TAIL: usize = 1 << 62;
/// Set in a class of the `info` lane: the token is not a simple operand but this itself.
const SELF: u8 = 0x80;

/// Answer of `stmt_rare`: it is an expression.
const EXPRESSION: usize = usize::MAX;

pub struct Rat {
    role: *mut u8,
    link: *mut u32,
    /// For each token the class behind the simple operand that it starts, or its own and `SELF`; above that the length of the operand plus one.
    info: *const u16,
    k: *const u8,
    spans: *const Span,
    src: *const u8,
    n: usize,
    err: u32,
    /// The number of `{ a = 1 }` that no pattern has claimed yet, which they need to be legal, and the place of the last one read.
    covers: u32,
    cover: u32,
    /// Every token in front of this one has been read. A literal or a group that turns out to be a pattern or
    /// a parameter list takes its default values and computed keys from there: reading them again would
    /// double the work with every level of `(a = (b = (c = 1) => 1) => 1) => 1`.
    known: usize,
    /// One past the last `?.` seen. No target may have one in its chain.
    chain: u32,
    /// The declaration behind `export default`, which needs no name.
    nameless: usize,
    module: bool,
    ts: bool,
    jsx: bool,
    /// `OWN_CTX` of the code at hand.
    ctx: u32,
    /// The last waiting entry, for functions that start the engine again.
    top: *mut u64,
    /// The last token that the engine has looked at so far, the one it stood at when it met the first error, and the last waiting entry then.
    read: usize,
    stopped: usize,
    failed: *mut u64,
    /// The program is loaded so low that an address could look like an entry of the stack, see `parse`.
    low: bool,
    /// How far the last speculation that failed had come.
    far: usize,
    /// Tokens where an attempt has failed, with its context, in order.
    vain: Vec<(u32, u32)>,
    pending: Vec<u64>,
    lanes: Vec<u16>,
    #[cfg(feature = "trace")]
    pub trace: Vec<usize>,
    #[cfg(feature = "trace")]
    pub places: Vec<(usize, usize)>,
    /// The lines of this source that started the engine.
    #[cfg(feature = "trace")]
    pub starts: Vec<(&'static str, u32)>,
}
impl Default for Rat {
    fn default() -> Self {
        use std::ptr::{null, null_mut};
        Self {
            role: null_mut(),
            link: null_mut(),
            info: null(),
            k: null(),
            spans: null(),
            src: null(),
            n: 0,
            err: NO,
            covers: 0,
            cover: 0,
            known: 0,
            chain: 0,
            nameless: 0,
            module: false,
            ts: false,
            jsx: false,
            ctx: 0,
            top: null_mut(),
            read: 0,
            stopped: 0,
            failed: null_mut(),
            low: false,
            far: 0,
            vain: Vec::new(),
            pending: Vec::new(),
            lanes: Vec::new(),
            #[cfg(feature = "trace")]
            trace: Vec::new(),
            #[cfg(feature = "trace")]
            places: Vec::new(),
            #[cfg(feature = "trace")]
            starts: Vec::new(),
        }
    }
}

macro_rules! k { ($s:expr, $i:expr) => { unsafe { *$s.k.add($i) } }; }
macro_rules! get { ($s:expr, $i:expr) => { unsafe { *$s.role.add($i) } }; }
macro_rules! set { ($s:expr, $i:expr, $r:expr) => { unsafe { *$s.role.add($i) = $r } }; }
macro_rules! link { ($s:expr, $i:expr, $e:expr) => { unsafe { *$s.link.add($i) = $e as u32 } }; }
macro_rules! is { ($k:expr, $w:expr) => { unsafe { *IS.as_ptr().add($k as usize) & $w != 0 } }; }
/// Position and level of a waiting entry.
macro_rules! pos { ($t:expr) => { *($t).cast::<u32>() as usize }; }
macro_rules! lv { ($t:expr) => { *($t).cast::<u32>().add(1) }; }

impl Rat {
    pub fn reserve(&mut self, n: usize) {
        if self.pending.len() < 8 * n + 256 {
            // At most six entries per token and a few for every start of the engine
            self.pending = vec![0; 8 * n + 256];
            self.lanes = vec![0; n + 260];
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        assert!(t.n < 1 << 30 && out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        self.reserve(t.n);
        // Addresses lie on the stack between entries. `cut_short` tells them apart by the upper half, which is a level in an entry. That is
        // not certain if the program or its heap lies below 150 GB: at a fixed address, under valgrind, on macOS. All tables are within 2 GB
        // of each other.
        let low = |a: usize| a >> 32 <= LV_CHAIN as usize + 1;
        self.low = cfg!(feature = "low") || low(T_ONE.as_ptr() as usize) || low(self.pending.as_ptr() as usize);
        self.role = out.role.as_mut_ptr();
        self.link = out.link.as_mut_ptr();
        self.info = self.lanes[4..].as_ptr();
        self.k = t.padded_kinds();
        self.spans = t.spans.as_ptr();
        self.src = t.src.as_ptr();
        self.n = t.n;
        self.err = NO;
        self.covers = 0;
        self.cover = 0;
        self.known = 0;
        self.chain = 0;
        self.nameless = 0;
        self.read = 0;
        self.vain.clear();
        self.module = t.module;
        self.ts = t.ts;
        self.jsx = t.jsx;
        // The tape does not tell a script from a CommonJS module, whose top level is a function body: `return` passes there.
        self.ctx = ANY | if t.module { AWAIT_CTX } else { RETURN_CTX };
        // Links written for nobody go to a slot behind the last token.
        self.pending[..8].fill(t.n as u64 + 60);
        // SAFETY: all lanes were checked to be long enough; the lanes end in `EOF`, which every loop stops at.
        unsafe {
            self.top = self.pending.as_mut_ptr().add(7);
            let info = self.lanes.as_mut_ptr().add(4);
            if t.ts { Self::lanes::<true>(self.k, self.role, info, self.n) } else { Self::lanes::<false>(self.k, self.role, info, self.n) }
            let mut start = 0;
            if t.kinds[0] == Hashbang {
                *self.role = HASHBANG;
                start = 1;
            }
            self.statements(start, L_PROGRAM, self.n + 60, self.ctx);
        }
        if self.covers != 0 {
            let c = self.cover as usize;
            self.fail(c);
        }
        if self.err != NO { Err(self.err as usize) } else { Ok(()) }
    }

    /// The first pass alone, for measuring.
    pub fn first_pass(&mut self, t: &Tape, out: &mut Out) {
        self.reserve(t.n);
        let (k, role) = (t.padded_kinds(), out.role.as_mut_ptr());
        // SAFETY: as in `parse`.
        unsafe {
            let info = self.lanes.as_mut_ptr().add(4);
            if t.ts { Self::lanes::<true>(k, role, info, t.n) } else { Self::lanes::<false>(k, role, info, t.n) }
        }
    }

    /// The usual role of all tokens, and for every token what follows if it starts a simple operand.
    #[inline(never)]
    unsafe fn lanes<const TS: bool>(k: *const u8, role: *mut u8, info: *mut u16, n: usize) {
        unsafe {
            let b = crate::simd::b;
            let mut x = Self::classes::<TS>(k);
            let mut i = 0;
            while i < n + 8 {
                let c0 = x;
                sv(role.add(i), Self::usual(c0));
                x = Self::classes::<TS>(k.add(i + 32));
                let far = _mm256_permute2x128_si256::<0x21>(c0, x);
                let s1 = _mm256_alignr_epi8::<1>(far, c0);
                let s2 = _mm256_alignr_epi8::<2>(far, c0);
                let s3 = _mm256_alignr_epi8::<3>(far, c0);
                let s4 = _mm256_alignr_epi8::<4>(far, c0);
                let s5 = _mm256_alignr_epi8::<5>(far, c0);
                let one = eq(s2, b(c::NAME));
                let two = and(one, eq(s4, b(c::NAME)));
                let after = sel(sel(s1, s3, one), s5, two);
                let y = sub(c0, b(c::TPL));
                // A name behind a dot counts as an operand too: the engine looks behind a dot only if the operand in front was not simple.
                let leaf = eq(min(y, b(c::NAME - c::TPL)), y);
                let hops = _mm256_add_epi8(one, two);
                let act = sel(or(c0, b(SELF)), after, leaf);
                // From the token in front of the operand to the event behind it: 1 without an operand, 2, 4 or 6
                let len = _mm256_add_epi8(and(leaf, sub(b(1), _mm256_add_epi8(hops, hops))), b(1));
                let (lo, hi) = (_mm256_unpacklo_epi8(act, len), _mm256_unpackhi_epi8(act, len));
                sv(info.add(i).cast(), _mm256_permute2x128_si256::<0x20>(lo, hi));
                sv(info.add(i + 16).cast(), _mm256_permute2x128_si256::<0x31>(lo, hi));
                i += 32;
            }
        }
    }
    /// Classes of 32 tokens. What stands behind a dot is a name whatever it is elsewhere, behind `?.` it starts a simple operand.
    #[inline(always)]
    unsafe fn classes<const TS: bool>(k: *const u8) -> V {
        unsafe {
            let b = crate::simd::b;
            let x = ld(k);
            let before = ld(k.sub(1));
            // Identifiers and private names, plain or escaped, and keywords
            let y = and(x, b(!16));
            let name = or(or(eq(y, b(Ident)), eq(y, b(PrivateIdent))), _mm256_cmpgt_epi8(_mm256_setzero_si256(), x));
            let v = if TS { lut_kind(&CLASS[1], x) } else { lut_js(&CLASS[0], x) };
            sel(sel(v, b(c::NAME), and(eq(before, b(Dot)), name)), b(c::ID), and(eq(before, b(OptionalChain)), name))
        }
    }
    #[inline(always)]
    unsafe fn usual(x: V) -> V {
        unsafe {
            use crate::simd::{row, shuf, up};
            let p = USUAL.as_ptr();
            let (b4, b5) = (up::<3>(x), up::<2>(x));
            let lo = sel(shuf(row(p), x), shuf(row(p.add(16)), x), b4);
            let hi = sel(shuf(row(p.add(32)), x), shuf(row(p.add(48)), x), b4);
            sel(lo, hi, b5)
        }
    }
    /// The class of token `i`, as the first pass sees it.
    fn class_of(&self, i: usize) -> u8 {
        // SAFETY: `k` can be read in front of the first token.
        unsafe {
            let k = k!(self, i);
            match *self.k.add(i).sub(1) {
                Dot if is!(k, DOTTED) => c::NAME,
                OptionalChain if is!(k, DOTTED) => c::ID,
                _ => CLASS[self.ts as usize][k as usize],
            }
        }
    }
    /// The usual roles once more, for tokens that are read a second time.
    #[inline(never)]
    fn again(&mut self, from: usize, to: usize) {
        for i in from..to.min(self.n) {
            set!(self, i, USUAL[self.class_of(i) as usize & 63]);
        }
    }

    #[cold]
    #[inline(never)]
    fn fail(&mut self, i: usize) -> usize {
        self.fail_at(i, i, self.top)
    }
    /// An error at token `i`, with the engine at event `p`.
    #[cold]
    #[inline(never)]
    fn fail_at(&mut self, i: usize, p: usize, top: *mut u64) -> usize {
        if self.err == NO {
            self.err = i.min(self.n) as u32;
            self.stopped = p.max(i);
            self.failed = top;
        }
        self.n
    }

    /// Line terminator between tokens `i - 1` and `i`.
    #[inline(never)]
    fn nl(&self, i: usize) -> bool {
        if i == 0 {
            return true;
        }
        // SAFETY: tokens lie inside the source.
        unsafe {
            let mut a = (*self.spans.add(i - 1)).end as usize;
            let b = (*self.spans.add(i)).start as usize;
            while a < b {
                let c = *self.src.add(a);
                if c == b'\n' || c == b'\r' {
                    return true;
                }
                if c == 0xE2 && *self.src.add(a + 1) == 0x80 && (*self.src.add(a + 2) & 0xFE) == 0xA8 {
                    return true;
                }
                a += 1;
            }
            false
        }
    }
    /// The line does not end in front of token `i`. A space or nothing is the usual case.
    #[inline(always)]
    fn goes_on(&self, i: usize) -> bool {
        // SAFETY: tokens lie inside the source, which has room behind it.
        unsafe {
            let end = (*self.spans.add(i - 1)).end;
            let gap = (*self.spans.add(i)).start - end;
            likely(gap <= 1 && *self.src.add(end as usize) > b'\r') || !self.nl(i)
        }
    }
    /// The line ends in front of token `i`. Mostly directly in front of it.
    #[inline(always)]
    fn last_in_line(&self, i: usize) -> bool {
        // SAFETY: as above. No token starts with a line terminator.
        let byte = unsafe { *self.src.add((*self.spans.add(i - 1)).end as usize) };
        likely(byte == b'\n') || self.nl(i)
    }
}

// ---------------------------------------------------------------------------------------------- the engine

/// What the parser is in the middle of, in registers.
#[derive(Clone, Copy)]
struct St {
    role: *mut u8,
    link: *mut u32,
    info: *const u16,
    /// The event at hand: a token that something is decided about.
    p: usize,
    /// The next one, in front of which there may be a simple operand, and its class (with `SELF` if there is none).
    q: usize,
    c: usize,
    /// What to do about the next event if an operand is due in front of it and nothing opens or closes at `p`.
    h: F,
    /// The last waiting entry, and the entry that the current statement or bracket stands on.
    top: *mut u64,
    fp: *mut u64,
    /// What to do about an event, by its class: the place in the grammar. `up` is the place around the bracket.
    tab: *const F,
    up: *const F,
}
impl St {
    /// Everything else, for the rare steps: the pointer lies in front of `info`. The ABI has twelve registers for arguments, and the jump
    /// needs one of them.
    #[inline(always)]
    unsafe fn s(&self) -> *mut Rat {
        unsafe { *self.info.cast::<*mut Rat>().sub(1) }
    }
}
/// One step of the parser. Steps do not return, they jump to the next one.
type Step = unsafe extern "rust-preserve-none" fn(*mut u8, *mut u32, *const u16, usize, usize, usize, F, *mut u64, *mut u64, *const F, *const F) -> usize;
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct F(Step);

/// Parts of a table, chosen by the way an event is reached.
/// The class behind a simple operand
const A: usize = 0;
/// A token where an operand should start
const B: usize = 128;
/// Directly behind a closer or another operand that took several steps: a simple operand (the event is behind it), or the event itself
const C: usize = 256;
const D: usize = 384;
/// The class behind a simple operand that starts a statement, or a token that starts one
const S: usize = 512;
const R: usize = 640;
/// The event directly behind an operand that no call, member or `=` can follow
const E: usize = 768;
const SIZE: usize = 896;
type T = [F; SIZE];

/// Levels of waiting entries, `level << 32 | position`. Below `PLAIN`: what holds statements or an expression.
const OPEN: u32 = 0;
const L_DECL: u32 = 1;
const L_EXPR: u32 = 2;
const L_ARROW: u32 = 3;
const L_METHOD: u32 = 4;
const L_BLOCK: u32 = 5;
const L_CLAUSE: u32 = 6;
const L_PROGRAM: u32 = 7;
/// The body of a namespace.
const L_NS: u32 = 8;
/// What ends with the statement in it. An `if` may have an `else`.
const PLAIN: u32 = 9;
const IF_THEN: u32 = 10;
const STOP: u32 = 11;
/// The bodies of an interface, of a class declaration and of a class expression; only the bracket has these levels.
const L_IFACE: u32 = 12;
const L_CLASS_D: u32 = 13;
const L_CLASS_E: u32 = 14;
/// `try`, `catch`, `finally` and `do`: more may follow the statement in it.
const L_PART: u32 = 15;
/// Whatever ends where an assignment expression ends, then the infix operators by ascending precedence.
const LOW: u32 = 18;
const INFIX: u32 = 19;
const LV_NULLISH: u32 = 19;
const LV_OROR: u32 = 20;
const LV_ANDAND: u32 = 21;
const LV_BOR: u32 = 22;
const LV_XOR: u32 = 23;
const LV_BAND: u32 = 24;
const LV_EQL: u32 = 25;
const LV_REL: u32 = 26;
const LV_SHIFT: u32 = 27;
const LV_ADD: u32 = 28;
const LV_MUL: u32 = 29;
const LV_POW: u32 = 30;
/// An operand that is read on its own.
const LV_UNIT: u32 = 31;
const LV_UNARY: u32 = 33;
/// There is a `?.` in the operand at hand. Such an entry waits for nothing.
const LV_CHAIN: u32 = 34;

macro_rules! step {
    ($(#[$m:meta])* $name:ident $(<$(const $g:ident: $t:ty),+>)?, $z:ident => $body:block) => {
        $(#[$m])*
        unsafe extern "rust-preserve-none" fn $name $(<$(const $g: $t),+>)? (
            role: *mut u8, link: *mut u32, info: *const u16, p: usize, q: usize, c: usize, h: F, top: *mut u64, fp: *mut u64,
            tab: *const F, up: *const F,
        ) -> usize {
            #[allow(unused_mut)]
            let mut $z = St { role, link, info, p, q, c, h, top, fp, tab, up };
            #[cfg(feature = "trace")]
            unsafe {
                (*$z.s()).trace.push($name $(::<$($g),+>)? as Step as usize);
                (*$z.s()).places.push(($z.tab as usize, $z.p));
            }
            unsafe { $body }
        }
    };
}
macro_rules! go { ($z:ident, $f:expr) => { become $f($z.role, $z.link, $z.info, $z.p, $z.q, $z.c, $z.h, $z.top, $z.fp, $z.tab, $z.up) }; }
/// On to the next event, which `$f` takes care of. Finds the one behind it and prepares what will probably be done about that.
macro_rules! next { ($z:ident, $f:expr) => {{
    let f = $f;
    // Two loads, so that the way from one position to the next is a load and an addition
    let w = $z.info.add($z.q + 1).cast::<u8>();
    $z.p = $z.q;
    $z.q += *w.add(1) as usize;
    $z.c = *w as usize;
    $z.h = *$z.tab.add($z.c);
    go!($z, f.0)
}}; }
/// An operand is due behind `p`, and the place is still the same.
macro_rules! same { ($z:ident) => { next!($z, $z.h) }; }
/// An operand is due behind `p`; the place is new.
macro_rules! operand { ($z:ident) => { next!($z, *$z.tab.add($z.c)) }; }
/// An operand ended with `p`.
macro_rules! after { ($z:ident) => { next!($z, *$z.tab.add($z.c + C)) }; }
/// A statement starts behind `p`; `fp` is `top`.
macro_rules! statement { ($z:ident) => { statement!($z, T_STMT) }; ($z:ident, $tab:expr) => {{
    $z.tab = $tab.as_ptr();
    next!($z, *$z.tab.add($z.c + S))
}}; }
/// The next event is not the one behind `p` but at or behind token `$i`.
macro_rules! from_token { ($z:ident, $i:expr) => {{
    let i = $i;
    let w = $z.info.add(i).cast::<u8>();
    $z.q = i - 1 + *w.add(1) as usize;
    $z.c = *w as usize;
}}; }
/// Token `$i` is the event at hand.
macro_rules! event_at { ($z:ident, $i:expr) => {{
    $z.p = $i;
    from_token!($z, $z.p + 1);
    $z.h = *$z.tab.add($z.c);
}}; }
/// `p` does not continue the expression.
macro_rules! other { ($z:ident) => { go!($z, (*$z.tab).0) }; }
macro_rules! role { ($z:ident, $i:expr) => { *$z.role.add($i) }; }
macro_rules! kind { ($z:ident, $i:expr) => { *(*$z.s()).k.add($i) }; }
macro_rules! put { ($z:ident, $i:expr, $e:expr) => { *$z.link.add($i) = $e as u32 }; }
macro_rules! at { ($t:expr, $level:expr, $i:expr) => {{
    let t = $t;
    *t.cast::<u32>() = $i as u32;
    *t.cast::<u32>().add(1) = $level;
}}; }
macro_rules! wait { ($z:ident, $level:expr, $i:expr) => {{
    $z.top = $z.top.add(1);
    at!($z.top, $level, $i);
}}; }
/// Operators that hold at least as tightly as `level` end at `p`.
macro_rules! pop { ($z:ident, $level:expr) => {
    while lv!($z.top) >= $level {
        put!($z, pos!($z.top), $z.p);
        $z.top = $z.top.sub(1);
    }
}; }
/// A bracket or `?` at `i`. Its entry has a double, so there are always two entries to write to.
macro_rules! open { ($z:ident, $tab:expr, $i:expr) => {{
    let t = $z.top;
    *t.add(1) = $z.fp as u64;
    *t.add(2) = $z.up as u64;
    *t.add(3) = $i as u64;
    *t.add(4) = $i as u64;
    $z.fp = t.add(3);
    $z.top = t.add(4);
    $z.up = $z.tab;
    $z.tab = $tab.as_ptr();
}}; }
macro_rules! shut { ($z:ident) => {{
    let t = $z.fp;
    $z.top = t.sub(3);
    $z.tab = $z.up;
    $z.up = *t.sub(1) as *const F;
    $z.fp = *t.sub(2) as *mut u64;
}}; }
/// Everything that waits in this bracket ends at `p`.
macro_rules! settle { ($z:ident) => {{
    put!($z, pos!($z.fp.add(1)), $z.p);
    put!($z, pos!($z.top), $z.p);
    let mut t = $z.fp.add(2);
    while unlikely(t < $z.top) {
        put!($z, pos!(t), $z.p);
        t = t.add(1);
    }
}}; }
/// Everything that waits in this statement ends at `$p`. There are always two entries below `fp` that may be written to.
macro_rules! settle_all { ($z:ident, $p:expr) => {{
    let p = $p;
    put!($z, pos!($z.top), p);
    put!($z, pos!($z.top.sub(1)), p);
    put!($z, pos!($z.top.sub(2)), p);
    let mut t = $z.top.sub(3);
    while unlikely(t > $z.fp) {
        put!($z, pos!(t), p);
        t = t.sub(1);
    }
}}; }
/// Calls something that may use the stack.
macro_rules! call { ($z:ident, $($e:tt)+) => {{
    (*$z.s()).top = $z.top;
    (*$z.s()).$($e)+
}}; }
macro_rules! bad { ($z:ident, $i:expr) => { return (*$z.s()).fail_at($i, $z.p, $z.top) }; }
/// The context in the place at hand.
macro_rules! ctx { ($z:ident) => { (*$z.s()).ctx | place($z.tab) }; }
/// The context for a statement at the place at hand; `top` is what it stands on.
macro_rules! statement_ctx { ($z:ident) => { (*$z.s()).ctx | IN | (*$z.s()).stand($z.tab, $z.top) }; }
/// A statement ended in front of token `$i`, where the next event is looked for; `top` is what it stood on.
macro_rules! next_statement { ($z:ident, $i:expr) => {{
    $z.fp = $z.top;
    if unlikely(lv!($z.top) >= PLAIN) {
        $z.p = $i;
        go!($z, unwind)
    }
    statement!($z)
}}; }
/// `a =` of a declaration behind `p`.
macro_rules! declarator { ($z:ident) => {{
    let i = $z.p + 1;
    if likely(*$z.info.add(i) == c::EQ as u16 | 2 << 8 && role!($z, i) == REF) {
        $z.role.add(i).cast::<u16>().write_unaligned(BIND as u16 | (INIT as u16) << 8);
        wait!($z, LOW, $z.p + 2);
        from_token!($z, $z.p + 3);
        operand!($z)
    }
    go!($z, declarator_rare)
}}; }
/// An object member starts behind `p`, `fp[1]` is written.
macro_rules! member { ($z:ident) => {{
    let i = $z.p + 1;
    if likely(*$z.info.add(i) == c::COLON as u16 | 2 << 8 && is!(kind!($z, i), KEYED)) {
        role!($z, i) = KEY;
        $z.top = $z.fp.add(2);
        at!($z.top, LOW, $z.p + 2);
        from_token!($z, $z.p + 3);
        operand!($z)
    }
    $z.top = $z.fp.add(1);
    next!($z, *$z.tab.add($z.c + S))
}}; }
/// Whether a class ends an expression.
macro_rules! ends { ($c:expr) => { ($c as u8 ^ SELF).wrapping_sub(c::COMMA) <= c::CLAUSE - c::COMMA }; }
/// Behind something that ends in front of token `$i` and that no operator can follow.
macro_rules! whole { ($z:ident, $i:expr) => {{
    let i = $i;
    from_token!($z, i);
    if ends!($z.c) {
        after!($z)
    }
    event_at!($z, i);
    other!($z)
}}; }
/// Behind an operand that ends in front of token `$i` and that no call, member or `=` can follow.
macro_rules! tail { ($z:ident, $i:expr) => {{
    let i = $i;
    from_token!($z, i);
    if $z.c as u8 & SELF == 0 {
        event_at!($z, i);
        other!($z)
    }
    next!($z, *$z.tab.add($z.c - SELF as usize + E))
}}; }

include!("rat_macros.rs");

/// The bits of the context that follow from a table.
#[inline(never)]
fn place(tab: *const F) -> u32 {
    let is = |t: &T| tab == t.as_ptr();
    if is(&T_COND) || is(&T_ONE_TERN) || is(&T_UNIT_TERN) {
        IN | TERN
    } else if is(&T_FOR_DECL) || is(&T_FOR_INIT) || is(&T_SEQ_NO_IN) || is(&T_ONE_NO_IN) || is(&T_UNIT_NO_IN) {
        0
    } else {
        IN
    }
}

step!(infix<const LEVEL: u32>, z => {
    // `&&` and `||` cannot be mixed with `??`.
    let least = if LEVEL == LV_OROR { LV_NULLISH } else { LEVEL };
    if unlikely(lv!(z.top) >= least || LEVEL == LV_ANDAND && lv!(z.top) == LV_NULLISH) {
        go!(z, infix_after::<LEVEL>)
    }
    wait!(z, LEVEL, z.p);
    same!(z)
});
/// The operator in front holds at least as tightly.
step!(infix_after<const LEVEL: u32>, z => {
    while lv!(z.top) >= LEVEL {
        if LEVEL == LV_NULLISH && matches!(lv!(z.top), LV_OROR | LV_ANDAND) {
            bad!(z, z.p)
        }
        put!(z, pos!(z.top), z.p);
        z.top = z.top.sub(1);
    }
    if (LEVEL == LV_OROR || LEVEL == LV_ANDAND) && lv!(z.top) == LV_NULLISH {
        bad!(z, z.p)
    }
    wait!(z, LEVEL, z.p);
    same!(z)
});
/// A comparison where `in` ends the expression.
step!(relation_no_in, z => {
    if kind!(z, z.p) == KwIn {
        go!(z, leave)
    }
    go!(z, infix::<LV_REL>)
});
step!(power, z => {
    // Right associative, and nothing prefixed on its left
    while lv!(z.top) == LV_CHAIN {
        z.top = z.top.sub(1);
    }
    if lv!(z.top) >= LV_UNARY {
        bad!(z, z.p)
    }
    wait!(z, LV_POW, z.p);
    same!(z)
});
step!(question, z => {
    pop!(z, INFIX);
    open!(z, T_COND, z.p);
    operand!(z)
});
/// `a ? :`, `a ? ,` or `a ? )`: perhaps an optional parameter.
step!(cond_empty, z => {
    let q = z.p - 1;
    if q != pos!(z.fp) {
        bad!(z, z.p)
    }
    shut!(z);
    z.p = q;
    if z.tab != T_GROUP.as_ptr() {
        bad!(z, z.p)
    }
    go!(z, group_mark)
});
step!(cond_colon, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    role!(z, z.p) = COND_C;
    shut!(z);
    wait!(z, LOW, z.p);
    operand!(z)
});
/// `=` or `op=` behind `a` or `a.b`.
step!(assign, z => {
    let last = role!(z, z.p - 1);
    if unlikely(!(last == REF || last == NAME) || lv!(z.top) >= INFIX) {
        go!(z, assign_rare)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
/// `=` or `op=` behind a closer or something else.
step!(assign_rare, z => {
    let index = role!(z, z.p - 1) == CLOSE && role!(z, *z.link.add(z.p - 1) as usize) == INDEX;
    if unlikely(!index || lv!(z.top) >= INFIX) {
        while lv!(z.top) == LV_CHAIN {
            z.top = z.top.sub(1);
        }
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        let ctx = ctx!(z);
        call!(z, assign_target(z.p, ctx));
        if (*z.s()).err != NO {
            bad!(z, z.p)
        }
    }
    wait!(z, LOW, z.p);
    same!(z)
});
/// `(` of a call.
step!(call_open, z => {
    if z.c & 0x7F == c::RP as usize {
        // `f()`, `f(a)`, `f(a.b)`
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        from_token!(z, z.q + 1);
        after!(z)
    }
    open!(z, T_ARGS, z.p);
    operand!(z)
});
step!(index_open, z => {
    if likely(z.c == c::RB as usize) {
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        from_token!(z, z.q + 1);
        after!(z)
    }
    open!(z, T_INDEX, z.p);
    operand!(z)
});
/// `)`, `]`, `}` or the end of a template.
step!(close, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    after!(z)
});
/// `)` of a group. In TypeScript `:` may start a return type.
step!(close_group, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    if unlikely(z.c as u8 == c::COLON | SELF) {
        go!(z, group_colon)
    }
    after!(z)
});
step!(comma_list, z => {
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same!(z)
});
/// `f()`, `f(a, )`, `[a, ]`
step!(close_empty, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && role!(z, z.p - 1) != SEP) {
        bad!(z, z.p)
    }
    go!(z, close)
});
/// `[, a]`
step!(hole, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && role!(z, z.p - 1) != SEP) {
        bad!(z, z.p)
    }
    go!(z, comma_list)
});
step!(spread, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && role!(z, z.p - 1) != SEP) {
        bad!(z, z.p)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
step!(comma_seq, z => {
    role!(z, z.p) = SEQ;
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same!(z)
});
/// In a template: the part in front of it still waits for its end.
step!(comma_part, z => {
    role!(z, z.p) = SEQ;
    let mut t = z.fp.add(2);
    while t <= z.top {
        put!(z, pos!(t), z.p);
        t = t.add(1);
    }
    z.top = z.fp.add(2);
    at!(z.top, LOW, z.p);
    same!(z)
});
step!(comma_group, z => {
    if unlikely(matches!(z.c as u8 ^ SELF, c::RP | c::SPREAD)) {
        // Only legal in front of `=>`: the group is read again as parameters.
        go!(z, group_params)
    }
    go!(z, comma_seq)
});
/// `:` or `?` in a group: in TypeScript a parameter.
step!(group_mark, z => {
    if !(*z.s()).ts {
        bad!(z, z.p)
    }
    go!(z, group_params)
});
/// The group around `p` turned out to be a parameter list, which has been read up to `p`.
step!(group_params, z => {
    settle!(z);
    let open = pos!(z.fp);
    shut!(z);
    if lv!(z.top) >= INFIX {
        bad!(z, z.p)
    }
    (*z.s()).known = z.p;
    let ctx = ctx!(z);
    let i = call!(z, arrow_head(open, ctx, 0));
    if kind!(z, i) != Arrow {
        return i;
    }
    event_at!(z, i);
    go!(z, arrow)
});
step!(comma_all, z => {
    role!(z, z.p) = SEQ;
    settle_all!(z, z.p);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    same!(z)
});
step!(group, z => {
    let e = (*z.s()).params_ahead(z.p);
    if e != 0 {
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        if likely(e != LONG) {
            role!(z, z.p) = ARROW_PARAMS;
            event_at!(z, e + 1);
            go!(z, arrow)
        }
        arrow_params!(z)
    }
    role!(z, z.p) = GROUP;
    open!(z, T_GROUP, z.p);
    operand!(z)
});
/// `(a) :` with `p` at the parenthesis: in TypeScript perhaps `(a): T => b`.
step!(group_colon, z => {
    let s = z.s();
    let open = *z.link.add(z.p) as usize;
    if !(*s).ts || !(*s).may_return(z.p + 2) {
        after!(z)
    }
    if (*s).err != NO {
        // Found by a function in front of the group. The attempt would make us forget it.
        bad!(z, z.p)
    }
    let ctx = ctx!(z);
    if !(*s).may_be_params(open) || (*s).in_vain(open, ctx) {
        after!(z)
    }
    let (covers, known) = ((*s).covers, (*s).known);
    (*s).known = z.p + 1;
    let e = call!(z, try_returns(open, ctx, 0, open));
    if e != 0 {
        if lv!(z.top) >= INFIX {
            bad!(z, open)
        }
        whole!(z, e & !WHOLE)
    }
    // Read once more as what it was. Patterns in the group have moved `known`, but nothing behind the parenthesis counts as read now.
    let far = (*s).far.max(z.p);
    (*s).give_up(open, far, (covers, known.min(open)));
    (*s).in_vain_now(open, far, ctx);
    role!(z, open) = GROUP;
    z.p = open;
    from_token!(z, open + 1);
    open!(z, T_PAREN, open);
    operand!(z)
});
step!(array, z => {
    role!(z, z.p) = ARRAY;
    open!(z, T_ARRAY, z.p);
    operand!(z)
});
step!(object, z => {
    role!(z, z.p) = OBJECT;
    open!(z, T_OBJ, z.p);
    member!(z)
});
step!(comma_object, z => {
    settle!(z);
    at!(z.fp.add(1), LOW, z.p);
    member!(z)
});
step!(unary, z => {
    role!(z, z.p) = UNARY;
    wait!(z, LV_UNARY, z.p);
    same!(z)
});
step!(await_, z => {
    if (*z.s()).ctx & AWAIT_CTX == 0 {
        role!(z, z.p) = REF;
        after!(z)
    }
    wait!(z, LV_UNARY, z.p);
    same!(z)
});
/// `await a` as a statement; `await using a = b` is none.
step!(await_statement, z => {
    if unlikely((*z.s()).ctx & AWAIT_CTX == 0 || kind!(z, z.p + 1) == KwUsing || is!(kind!(z, z.p + 2), IDENT) && (*z.s()).is_using(z.p)) {
        go!(z, statement_rare)
    }
    go!(z, await_)
});
step!(primary, z => {
    let free = lv!(z.top) < INFIX;
    let ctx = ctx!(z);
    let i = call!(z, primary(z.p, free, ctx));
    if unlikely(i & (WHOLE | TAIL) != 0) {
        if i & WHOLE != 0 {
            whole!(z, i & !WHOLE)
        }
        tail!(z, i & !TAIL)
    }
    from_token!(z, i);
    after!(z)
});
/// `.a`, the operand in front took several steps.
step!(dot, z => {
    if unlikely(role!(z, z.p + 1) != NAME) {
        bad!(z, z.p + 1)
    }
    same!(z)
});
/// The same in a type, where names are never private.
step!(t_dot, z => {
    if unlikely(role!(z, z.p + 1) != NAME || is_private(kind!(z, z.p + 1))) {
        bad!(z, z.p + 1)
    }
    no_private!(z);
    same!(z)
});
step!(optional, z => {
    let s = z.s();
    (*s).chain = z.p as u32 + 1;
    if lv!(z.top) != LV_CHAIN {
        wait!(z, LV_CHAIN, (*s).n + 60);
    }
    if z.c as u8 & SELF != 0 {
        if !matches!(z.c as u8 ^ SELF, c::LP | c::LB | c::LT) {
            bad!(z, z.p + 1)
        }
        after!(z)
    }
    if !is!(kind!(z, z.p + 1), DOTTED) {
        bad!(z, z.p + 1)
    }
    role!(z, z.p + 1) = NAME;
    same!(z)
});
/// A template behind an operand. `a?.b` cannot be a tag.
step!(tagged, z => {
    if lv!(z.top) == LV_CHAIN {
        bad!(z, z.p)
    }
    role!(z, z.p) = TAGGED;
    after!(z)
});
step!(tagged_long, z => {
    if lv!(z.top) == LV_CHAIN {
        bad!(z, z.p)
    }
    role!(z, z.p) = TAG_HEAD;
    open!(z, T_TPL, z.p);
    operand!(z)
});
step!(template, z => {
    open!(z, T_TPL, z.p);
    operand!(z)
});
step!(postfix, z => {
    let s = z.s();
    if !(*s).goes_on(z.p) {
        other!(z)
    }
    let last = role!(z, z.p - 1);
    if last != REF && !(last == NAME && role!(z, z.p - 2) == DOT && matches!(role!(z, z.p - 3), REF | THIS)) && (*s).target_start(z.p) == NOWHERE {
        bad!(z, z.p)
    }
    tail!(z, z.p + 1)
});
/// `!` behind an operand.
step!(non_null, z => {
    if !(*z.s()).goes_on(z.p) {
        other!(z)
    }
    role!(z, z.p) = NONNULL;
    after!(z)
});
/// `new A(`
step!(new, z => {
    if likely(z.c == c::LP as usize && matches!(role!(z, z.p + 1), REF | THIS)) {
        let open = z.q;
        role!(z, open) = NEWARGS;
        let w = *z.info.add(open + 1);
        if w as u8 & !SELF == c::RP {
            let e = open + (w >> 8) as usize;
            put!(z, open, e);
            put!(z, e, open);
            put!(z, z.p, e + 1);
            from_token!(z, e + 1);
            after!(z)
        }
        wait!(z, LOW, z.p);
        z.p = open;
        from_token!(z, open + 1);
        open!(z, T_NEWARGS, open);
        operand!(z)
    }
    go!(z, primary)
});
step!(close_new, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    put!(z, pos!(z.top), z.p + 1);
    z.top = z.top.sub(1);
    after!(z)
});
step!(close_new_empty, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && role!(z, z.p - 1) != SEP) {
        bad!(z, z.p)
    }
    go!(z, close_new)
});
/// `<` behind an operand of TypeScript.
step!(less, z => {
    if z.c == c::GT as usize
        && kind!(z, z.q + 1) == LParen
        && (z.q == z.p + 2 || role!(z, z.p + 1) == REF && !is_private(kind!(z, z.p + 3)) && !is_private(kind!(z, z.q - 1)))
    {
        // `a<T>(`
        if role!(z, z.p + 1) == REF {
            role!(z, z.p + 1) = TREF;
        }
        role!(z, z.p) = TARGS;
        role!(z, z.q) = CLOSE;
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        from_token!(z, z.q + 1);
        after!(z)
    }
    let ctx = ctx!(z);
    let i = call!(z, type_arguments(z.p, ctx));
    if unlikely(role!(z, z.p - 1) == QDOT) && (i == 0 || kind!(z, i) != LParen) {
        // Here they can only be the types of a call.
        bad!(z, z.p)
    }
    if i == 0 {
        go!(z, infix::<LV_REL>)
    }
    from_token!(z, i);
    after!(z)
});
/// `as T`, `satisfies T`
step!(as_type, z => {
    if !(*z.s()).goes_on(z.p) {
        other!(z)
    }
    if unlikely(lv!(z.top) >= LV_REL) {
        go!(z, as_behind)
    }
    role!(z, z.p) = TAS;
    if likely(ends!(z.c) && z.q == z.p + 2) {
        // One simple type
        if role!(z, z.p + 1) == REF {
            role!(z, z.p + 1) = TREF;
        }
        let e = z.q;
        put!(z, z.p, e);
        if unlikely((*z.s()).is_nullable(e)) {
            bad!(z, e)
        }
        tail!(z, e)
    }
    let ctx = ctx!(z);
    let i = call!(z, ty(z.p + 1, ctx));
    put!(z, z.p, i);
    if unlikely((*z.s()).is_nullable(i)) {
        bad!(z, i)
    }
    tail!(z, i)
});
/// The same behind operators that bind at least as tightly.
step!(as_behind, z => {
    let mut last = LV_POW + 1;
    while lv!(z.top) >= LV_REL {
        if role!(z, pos!(z.top)) == BIN {
            last = lv!(z.top);
        }
        put!(z, pos!(z.top), z.p);
        z.top = z.top.sub(1);
    }
    let ctx = ctx!(z);
    let i = call!(z, casts(z.p, last, ctx));
    tail!(z, i)
});
step!(arrow_name, z => {
    if lv!(z.top) >= INFIX || role!(z, z.p - 1) != REF {
        bad!(z, z.p)
    }
    role!(z, z.p - 1) = BIND;
    go!(z, arrow)
});
step!(arrow_group, z => {
    if lv!(z.top) >= INFIX {
        bad!(z, z.p)
    }
    if role!(z, z.p - 1) == REF {
        // `let =>`, `yield =>`
        role!(z, z.p - 1) = BIND;
        go!(z, arrow)
    }
    let open = *z.link.add(z.p - 1) as usize;
    if role!(z, z.p - 1) != CLOSE || role!(z, open) != GROUP {
        bad!(z, z.p)
    }
    (*z.s()).known = z.p;
    let ctx = ctx!(z);
    let i = call!(z, arrow_head(open, ctx, 0));
    if kind!(z, i) != Arrow {
        return i;
    }
    event_at!(z, i);
    go!(z, arrow)
});
/// `p` is `=>`. `yield` and `await` of the code around it end here.
step!(arrow, z => {
    let s = z.s();
    if !(*s).goes_on(z.p) {
        bad!(z, z.p)
    }
    let old = (*s).ctx;
    if z.c as u8 == c::LC | SELF {
        (*s).ctx = ANY | RETURN_CTX;
        body!(z, L_ARROW, z.p, z.p, z.p + 1, old);
        statement!(z)
    }
    if unlikely(old & (YIELD_CTX | AWAIT_CTX) != 0) {
        go!(z, arrow_apart)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
/// An arrow function whose body is an expression in another context than the code around it.
step!(arrow_apart, z => {
    let s = z.s();
    let around = place(z.tab);
    if around != IN {
        let ctx = (*s).ctx | around;
        let i = call!(z, arrow_body(z.p, ctx, 0));
        whole!(z, i)
    }
    open!(z, T_APART, z.p);
    at!(z.fp, (*s).ctx, z.p);
    (*s).ctx = ANY;
    operand!(z)
});
step!(apart_end, z => { leave_apart!(z, z.p) });
step!(apart_end_or_tagged, z => {
    let i = behind!(z);
    leave_apart!(z, i)
});
/// A function where a declaration cannot stand, but Annex B allows this one.
step!(function_alone, z => {
    if kind!(z, z.p + 1) == Star {
        bad!(z, z.p)
    }
    go!(z, function::<true>)
});
/// `}` where a statement could start. The level of what it closes says how to go on.
step!(brace, z => { go!(z, (*ENDS.as_ptr().add(lv!(z.top) as usize)).0) });
static ENDS: [F; 64] = {
    let mut t = [F(wrong); 64];
    t[OPEN as usize] = F(block_end);
    t[L_DECL as usize] = F(declaration_end);
    t[L_EXPR as usize] = F(function_end);
    t[L_ARROW as usize] = F(arrow_end);
    t[L_METHOD as usize] = F(method_end);
    t[L_BLOCK as usize] = F(read_end);
    t[L_NS as usize] = F(read_end);
    t[L_CLAUSE as usize] = F(switch_end);
    t
};
/// The body of a function ends with `p`: the way back to the code around it, and the end of the two tokens that wait for it.
macro_rules! body_end { ($z:ident) => {{
    let t = $z.top;
    let open = pos!(t);
    put!($z, open, $z.p);
    put!($z, $z.p, open);
    put!($z, pos!(t.sub(1)), $z.p + 1);
    put!($z, pos!(t.sub(2)), $z.p + 1);
    (*$z.s()).ctx = lv!(t.sub(2));
    $z.tab = *t.sub(3) as *const F;
    $z.fp = *t.sub(4) as *mut u64;
    $z.up = *t.sub(5) as *const F;
    $z.top = t.sub(6);
}}; }
step!(declaration_end, z => {
    body_end!(z);
    next_statement!(z, z.p + 1)
});
step!(function_end, z => {
    body_end!(z);
    after!(z)
});
step!(arrow_end, z => {
    body_end!(z);
    whole!(z, z.p + 1)
});
step!(method_end, z => {
    body_end!(z);
    class_member!(z)
});
/// A block that was read on its own.
step!(read_end, z => {
    let open = pos!(z.top);
    put!(z, open, z.p);
    put!(z, z.p, open);
    return z.p + 1
});

step!(leave, z => {
    settle_all!(z, z.p);
    return z.p
});
step!(done, z => { return z.p });
step!(done_behind, z => { return (*z.s()).before(z.p) });
step!(wrong, z => { bad!(z, z.p) });
step!(wrong_or_tagged, z => {
    let i = behind!(z);
    bad!(z, i)
});
step!(leave_or_tagged, z => {
    let i = behind!(z);
    settle_all!(z, i);
    return i
});
/// `**` behind an operand that is read on its own.
step!(leave_power, z => {
    while lv!(z.top) == LV_CHAIN {
        z.top = z.top.sub(1);
    }
    if lv!(z.top) >= LV_UNARY {
        bad!(z, z.p)
    }
    go!(z, leave)
});
/// `<` behind an operand that is read on its own.
step!(leave_less, z => {
    let ctx = ctx!(z);
    let i = call!(z, type_arguments(z.p, ctx));
    if unlikely(role!(z, z.p - 1) == QDOT) && (i == 0 || kind!(z, i) != LParen) {
        bad!(z, z.p)
    }
    if i == 0 {
        go!(z, leave)
    }
    from_token!(z, i);
    after!(z)
});
/// `=>` behind such an operand: a group in front of it would be an arrow function.
step!(leave_arrow, z => {
    if role!(z, z.p - 1) == CLOSE && role!(z, *z.link.add(z.p - 1) as usize) == GROUP {
        bad!(z, z.p)
    }
    go!(z, leave)
});

/// `;`. `OWN`: `fp` is an entry of this statement, `return` or `var`.
step!(semicolon<const OWN: bool>, z => {
    settle_all!(z, z.p);
    let i = z.p + 1;
    if OWN {
        put!(z, pos!(z.fp), i);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z, i)
});
/// The statement ends in front of `p` without a semicolon.
step!(end_here<const OWN: bool>, z => { end!(z, z.p) });
step!(new_line<const OWN: bool>, z => {
    if !(*z.s()).last_in_line(z.p) {
        bad!(z, z.p)
    }
    go!(z, end_here::<OWN>)
});
step!(new_line_or_tagged<const OWN: bool>, z => {
    let i = behind!(z);
    if !(*z.s()).last_in_line(i) {
        bad!(z, i)
    }
    end!(z, i)
});
/// What waits for the end of a statement in front of token `p`: `return`, `if`, `else`, loops.
step!(unwind, z => {
    loop {
        let level = lv!(z.top);
        if level < PLAIN {
            break;
        }
        if unlikely(level >= STOP) {
            if level == STOP {
                return z.p;
            }
            go!(z, part_end)
        }
        if level == IF_THEN && z.c as u8 == c::ELSE | SELF {
            *z.top.cast::<u32>().add(1) = PLAIN;
            wait!(z, PLAIN, z.p);
            z.fp = z.top;
            from_token!(z, z.p + 1);
            statement!(z, T_ALONE_FN)
        }
        put!(z, pos!(z.top), z.p);
        z.top = z.top.sub(1);
    }
    z.fp = z.top;
    statement!(z)
});
step!(block_open, z => {
    wait!(z, OPEN, z.p);
    z.fp = z.top;
    statement!(z)
});
step!(block_end, z => {
    if lv!(z.top) != OPEN {
        go!(z, brace)
    }
    let open = pos!(z.top);
    put!(z, open, z.p);
    put!(z, z.p, open);
    z.top = z.top.sub(1);
    next_statement!(z, z.p + 1)
});
/// `if (`, `while (`, `with (`
step!(head<const LEVEL: u32>, z => {
    let i = z.p + 1;
    if unlikely(z.c as u8 != c::LP | SELF) {
        bad!(z, i)
    }
    if LEVEL == PLAIN && kind!(z, z.p) == KwWith {
        role!(z, z.p) = WITH;
    }
    head!(z, LEVEL, T_HEAD)
});
step!(head_end, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    z.top = z.fp.sub(1);
    z.fp = z.top;
    if lv!(z.top) == IF_THEN {
        statement!(z, T_ALONE_FN)
    }
    statement!(z, T_ALONE)
});
step!(var, z => {
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = T_DECL.as_ptr();
    declarator!(z)
});
/// `var` in place of a declaration; the others cannot stand there.
step!(var_alone, z => {
    if kind!(z, z.p) == KwConst && !((*z.s()).ts && kind!(z, z.p + 1) == KwEnum) {
        bad!(z, z.p)
    }
    go!(z, var)
});
step!(let_, z => {
    let next = kind!(z, z.p + 1);
    if is!(next, IDENT) || next == LBrace || next == LBracket {
        go!(z, var)
    }
    go!(z, statement_rare)
});
step!(let_alone, z => {
    if kind!(z, z.p + 1) == LBracket {
        bad!(z, z.p)
    }
    go!(z, statement_rare)
});
step!(comma_declaration, z => {
    role!(z, z.p) = DSEP;
    settle_all!(z, z.p);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    declarator!(z)
});
step!(declarator_rare, z => {
    if z.tab != T_DECL.as_ptr() {
        // In the head of `for`
        go!(z, declarator_any)
    }
    declarator_typed!(z);
    if kind!(z, z.p + 1) == KwEnum && kind!(z, z.p) == KwConst && (*z.s()).ts {
        let kw = z.p;
        z.top = z.top.sub(1);
        let ctx = (*z.s()).ctx | IN;
        let i = call!(z, enum_decl(kw, ctx));
        from_token!(z, i);
        next_statement!(z, i)
    }
    go!(z, declarator_any)
});
step!(declarator_any, z => {
    let mut ctx = ctx!(z);
    let kw = pos!(z.fp);
    if z.tab == T_DECL.as_ptr() && kw > 0 && role!(z, kw - 1) == MOD {
        // `declare const`
        ctx |= AMBIENT;
    }
    let mut i = z.p + 1;
    let e = match kind!(z, i) {
        LBrace => (*z.s()).names(i, SHORT_BIND, RBrace),
        LBracket => (*z.s()).names(i, BIND, RBracket),
        _ => 0,
    };
    if e != 0 && kind!(z, e + 1) == Eq {
        role!(z, i) = if kind!(z, i) == LBrace { OBJECT_BIND } else { ARRAY_BIND };
        i = e + 1;
    } else {
        i = call!(z, declarator_name(i, ctx));
    }
    if kind!(z, i) == Eq {
        role!(z, i) = INIT;
        wait!(z, LOW, i);
        from_token!(z, i + 1);
        operand!(z)
    }
    whole!(z, i)
});
step!(return_, z => {
    let s = z.s();
    if unlikely((*s).ctx & RETURN_CTX == 0) {
        bad!(z, z.p)
    }
    if unlikely(matches!(z.c as u8 ^ SELF, c::SEMI | c::RC | c::EOF) || !(*s).goes_on(z.p + 1)) {
        let i = (*s).semicolon(z.p + 1);
        put!(z, z.p, i);
        from_token!(z, i);
        next_statement!(z, i)
    }
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = T_RETURN.as_ptr();
    operand!(z)
});
step!(throw, z => {
    if unlikely(!(*z.s()).goes_on(z.p + 1)) {
        bad!(z, z.p + 1)
    }
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = T_RETURN.as_ptr();
    operand!(z)
});
step!(jump, z => {
    if kind!(z, z.p) == KwContinue {
        role!(z, z.p) = CONTINUE;
    }
    let mut i = z.p + 2;
    if unlikely(z.c as u8 != c::SEMI | SELF) {
        let s = z.s();
        i = z.p + 1;
        if is!(kind!(z, i), IDENT) {
            if role!(z, i) != REF {
                go!(z, statement_rare)
            }
            if (*s).goes_on(i) {
                role!(z, i) = LABEL;
                i += 1;
            }
        }
        i = (*s).semicolon(i);
    }
    put!(z, z.p, i);
    from_token!(z, i);
    next_statement!(z, i)
});
step!(label, z => {
    if role!(z, z.p - 1) != REF {
        bad!(z, z.p)
    }
    role!(z, z.p - 1) = LABEL;
    role!(z, z.p) = LABEL_COLON;
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    // A label may name a function, but not where the labelled statement itself could not be one.
    if z.tab == T_STMT.as_ptr() {
        z.tab = T_ALONE_FN.as_ptr();
    }
    next!(z, *z.tab.add(z.c + S))
});
step!(statement_rare, z => {
    let ctx = statement_ctx!(z);
    let i = call!(z, stmt_rare(z.p, ctx));
    if i == EXPRESSION {
        let x = *z.info.add(z.p) as usize & 0x7F;
        go!(z, (*z.tab.add(B + x)).0)
    }
    from_token!(z, i);
    next_statement!(z, i)
});
step!(end_of_file, z => {
    if lv!(z.top) != L_PROGRAM {
        bad!(z, z.p)
    }
    return z.p
});
step!(enter_operand, z => { operand!(z) });
step!(enter_member, z => { member!(z) });
step!(enter_statement, z => { next!(z, *z.tab.add(z.c + S)) });

/// What all places in an expression have in common; `other` is for events that do not continue it.
const fn expression(other: F, other_behind: F) -> T {
    let mut t = [other; SIZE];
    let mut i = 0;
    while i < 128 {
        t[B + i] = F(primary);
        t[C + i] = other_behind;
        i += 1;
    }
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = F($f);)+ } }
    m! { B; LP => group, LB => array, LC => object, UNOP => unary, ADD => unary, BANG => unary, FN => function::<false>, TH => template, AWAIT => await_,
        CLASS => class_expr, NEW => new, JSX => jsx, ASYNC => async_, LT => generic }
    let mut from = A;
    loop {
        m! { from;
            NULLISH => infix::<LV_NULLISH>, OROR => infix::<LV_OROR>, ANDAND => infix::<LV_ANDAND>, BOR => infix::<LV_BOR>,
            XOR => infix::<LV_XOR>, BAND => infix::<LV_BAND>, EQL => infix::<LV_EQL>, REL => infix::<LV_REL>, GT => infix::<LV_REL>,
            SHIFT => infix::<LV_SHIFT>, ADD => infix::<LV_ADD>, MUL => infix::<LV_MUL>, POW => power, QUES => question, AS => as_type,
        }
        if from == E {
            m! { E; LT => infix::<LV_REL>, EQ => wrong, ASOP => wrong, ARROW => wrong }
            break;
        }
        m! { from; LT => less, LP => call_open, LB => index_open, DOT => dot, QDOT => optional, TPL => tagged, TH => tagged_long,
            INCDEC => postfix, BANG => non_null }
        if from == A {
            m! { A; EQ => assign, ASOP => assign, ARROW => arrow_name }
            from = D;
        } else {
            m! { D; EQ => assign_rare, ASOP => assign_rare, ARROW => arrow_group }
            from = E;
        }
    }
    t
}
/// The same with an entry for one class behind any operand.
const fn with(mut t: T, x: u8, f: F) -> T {
    t[A + x as usize] = f;
    t[D + x as usize] = f;
    t[E + x as usize] = f;
    t
}
const fn starting(mut t: T, x: u8, f: F) -> T {
    t[B + x as usize] = f;
    t
}
const fn statements<const OWN: bool>(comma: F) -> T {
    let t = expression(F(new_line::<OWN>), F(new_line_or_tagged::<OWN>));
    let t = with(t, c::SEMI, F(semicolon::<OWN>));
    let t = with(t, c::RC, F(end_here::<OWN>));
    let t = with(t, c::EOF, F(end_here::<OWN>));
    with(t, c::COMMA, comma)
}
const STMT: T = {
    let mut t = statements::<false>(F(comma_all));
    let mut i = 0;
    while i < 128 {
        t[S + i] = t[A + i];
        t[R + i] = F(statement_rare);
        i += 1;
    }
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = $f;)+ } }
    // What can follow a contextual keyword that starts a declaration
    m! { S; ID => F(word), LIT => F(word), LC => F(word), VAR => F(word), LET => F(word),
        FN => F(word), CLASS => F(word), ASYNC => F(word), AWAIT => F(word), ODD => F(word),
        IMPORT => F(word), RARE => F(word), TW => F(word), AS => F(word), COLON => F(label) }
    m! { R; LP => F(group), LB => F(array), UNOP => F(unary), ADD => F(unary), BANG => F(unary), TH => F(template), INCDEC => F(primary),
        NEW => F(new), CLASS => F(class_decl), IMPORT => F(import), JSX => F(jsx), LC => F(block_open), RC => F(block_end), VAR => F(var), LET => F(let_), IF => F(head::<IF_THEN>),
        WHILE => F(head::<PLAIN>), RETURN => F(return_), THROW => F(throw), FN => F(function::<true>), FOR => F(for_), JUMP => F(jump), EXPORT => F(export),
        EOF => F(end_of_file), CLAUSE => F(clause), SWITCH => F(switch_), TRY => F(try_), DO => F(do_), ASYNC => F(async_statement),
        AWAIT => F(await_statement) }
    t
};
/// A statement in a list of them.
static T_STMT: T = STMT;
/// The body of a loop or `with`, where no declaration can stand.
static T_ALONE: T = {
    let mut t = STMT;
    t[R + c::VAR as usize] = F(var_alone);
    t[R + c::LET as usize] = F(let_alone);
    t[R + c::FN as usize] = F(wrong);
    t[R + c::CLASS as usize] = F(wrong);
    t
};
/// Behind `if (..)`, `else` and a label.
static T_ALONE_FN: T = {
    let mut t = STMT;
    t[R + c::VAR as usize] = F(var_alone);
    t[R + c::LET as usize] = F(let_alone);
    t[R + c::FN as usize] = F(function_alone);
    t[R + c::CLASS as usize] = F(wrong);
    t
};
static T_DECL: T = statements::<true>(F(comma_declaration));
static T_RETURN: T = statements::<true>(F(comma_all));
const WRONG: T = expression(F(wrong), F(wrong_or_tagged));
static T_ARGS: T = starting(starting(with(with(WRONG, c::COMMA, F(comma_list)), c::RP, F(close)), c::RP, F(close_empty)), c::SPREAD, F(spread));
static T_NEWARGS: T = starting(starting(with(with(WRONG, c::COMMA, F(comma_list)), c::RP, F(close_new)), c::RP, F(close_new_empty)), c::SPREAD, F(spread));
static T_ARRAY: T = starting(
    starting(starting(with(with(WRONG, c::COMMA, F(comma_list)), c::RB, F(close)), c::RB, F(close_empty)), c::SPREAD, F(spread)),
    c::COMMA,
    F(hole),
);
static T_INDEX: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::RB, F(close));
static T_GROUP: T = with(with(with(WRONG, c::COMMA, F(comma_group)), c::RP, F(close_group)), c::COLON, F(group_mark));
/// `(a)` where no arrow function can be.
static T_PAREN: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::RP, F(close));
static T_HEAD: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::RP, F(head_end));
static T_COND: T = starting(starting(starting(with(WRONG, c::COLON, F(cond_colon)), c::COLON, F(cond_empty)), c::COMMA, F(cond_empty)), c::RP, F(cond_empty));
/// Between the parts of a template.
static T_TPL: T = with(with(with(WRONG, c::COMMA, F(comma_part)), c::TM, F(comma_list)), c::TT, F(close));
/// The body of an arrow function that has another context than the code around it.
static T_APART: T = expression(F(apart_end), F(apart_end_or_tagged));
const LEAVE: T = expression(F(leave), F(leave_or_tagged));
const LEAVE_SEQ: T = with(LEAVE, c::COMMA, F(comma_all));
static T_SEQ: T = LEAVE_SEQ;
static T_ONE: T = LEAVE;
/// In the middle of a conditional.
static T_ONE_TERN: T = starting(LEAVE, 127, F(wrong));
static T_SEQ_NO_IN: T = with(LEAVE_SEQ, c::REL, F(relation_no_in));
static T_ONE_NO_IN: T = with(LEAVE, c::REL, F(relation_no_in));
/// A prefix operator, an operand and what is attached to it, but no infix operator.
const UNIT: T = {
    let mut t = LEAVE;
    let all = [
        c::NULLISH, c::OROR, c::ANDAND, c::BOR, c::XOR, c::BAND, c::EQL, c::REL, c::GT, c::SHIFT, c::ADD, c::MUL, c::QUES, c::AS, c::EQ, c::ASOP,
    ];
    let mut i = 0;
    while i < all.len() {
        t = with(t, all[i], F(leave));
        i += 1;
    }
    t = with(t, c::POW, F(leave_power));
    t[A + c::LT as usize] = F(leave_less);
    t[D + c::LT as usize] = F(leave_less);
    t[E + c::LT as usize] = F(leave);
    with(t, c::ARROW, F(leave_arrow))
};
static T_UNIT: T = UNIT;
static T_UNIT_TERN: T = starting(UNIT, 127, F(wrong));
static T_UNIT_NO_IN: T = starting(UNIT, 126, F(wrong));
/// Outside of a bracket that was read on its own.
static T_DONE: T = {
    let mut t = [F(done); SIZE];
    let mut i = 0;
    while i < 128 {
        t[C + i] = F(done_behind);
        i += 1;
    }
    t
};

/// Starting the engine.
impl Rat {
    /// Where the simple operand in front of event `p` starts.
    #[cold]
    unsafe fn before(&self, p: usize) -> usize {
        unsafe {
            let x = self.class_of(p) as u16;
            for hop in [5, 3, 1] {
                if p >= hop && *self.info.add(p - hop) == x | (hop as u16 + 1) << 8 {
                    return p - hop;
                }
            }
            p
        }
    }
    /// Runs the engine from `first` at token `i` on the entries up to `top`, returns where it stopped.
    #[cfg_attr(feature = "trace", track_caller)]
    unsafe fn engine(&mut self, first: Step, i: usize, top: *mut u64, fp: *mut u64, tab: &'static T, ctx: u32) -> usize {
        unsafe {
            #[cfg(feature = "trace")]
            {
                let l = core::panic::Location::caller();
                self.starts.push((l.file(), l.line()));
            }
            let (outer, old) = (self.top, self.ctx);
            self.ctx = ctx & OWN_CTX;
            // The first four elements hold a pointer to this parser. Every start of the engine writes its own: the compiler may otherwise
            // assume that the steps leave alone what `&mut self` refers to.
            let me: *mut Rat = self;
            (*me).lanes.as_mut_ptr().cast::<*mut Rat>().write_unaligned(me);
            let w = *(*me).info.add(i) as usize;
            let before = i.wrapping_sub(1);
            let q = first((*me).role, (*me).link, (*me).info, before, before.wrapping_add(w >> 8), w & 0xFF, F(wrong), top, fp, tab.as_ptr(), T_DONE.as_ptr());
            (*me).top = outer;
            (*me).ctx = old;
            let at = if (*me).err == NO { q } else { (*me).stopped };
            (*me).read = (*me).read.max(at);
            q
        }
    }
    /// Statements on an entry of their own.
    #[cfg_attr(feature = "trace", track_caller)]
    unsafe fn statements(&mut self, p: usize, level: u32, i: usize, ctx: u32) -> usize {
        unsafe {
            let t = self.top;
            let nobody = self.n as u64 + 60;
            *t.add(1) = nobody;
            *t.add(2) = nobody;
            at!(t.add(3), level, i);
            let tab = if ctx & ALONE == 0 || level != STOP {
                &T_STMT
            } else if ctx & FN_OK != 0 {
                &T_ALONE_FN
            } else {
                &T_ALONE
            };
            self.engine(enter_statement, p, t.add(3), t.add(3), tab, ctx)
        }
    }
    /// An expression, up to whatever ends it.
    #[cfg_attr(feature = "trace", track_caller)]
    unsafe fn expression(&mut self, p: usize, tab: &'static T, level: u32, ctx: u32) -> usize {
        unsafe {
            let t = self.top;
            let nobody = self.n as u64 + 60;
            *t.add(1) = nobody;
            *t.add(2) = nobody;
            at!(t.add(3), level, nobody);
            self.engine(enter_operand, p, t.add(3), t.add(3), tab, ctx)
        }
    }
    /// A bracket at `open` on its own.
    #[cfg_attr(feature = "trace", track_caller)]
    unsafe fn bracket(&mut self, first: Step, open: usize, tab: &'static T, ctx: u32) -> usize {
        unsafe {
            let t = self.top;
            let nobody = self.n as u64 + 60;
            *t.add(1) = nobody;
            *t.add(2) = nobody;
            *t.add(3) = open as u64;
            *t.add(4) = open as u64;
            self.engine(first, open + 1, t.add(4), t.add(3), tab, ctx)
        }
    }
    /// Which statement can stand in a place: the bits of the context that say so.
    unsafe fn stand(&self, tab: *const F, top: *mut u64) -> u32 {
        let (level, i) = unsafe { (lv!(top), pos!(top)) };
        if tab == T_ALONE.as_ptr() {
            ALONE
        } else if tab == T_ALONE_FN.as_ptr() {
            ALONE | FN_OK
        } else if level == L_NS || level == L_PROGRAM && self.module || level == PLAIN && get!(self, i) == EXPORT {
            OUTER
        } else {
            0
        }
    }
}
include!("rat_lists.rs");
include!("rat_steps.rs");
include!("rat_class.rs");
include!("rat_jsx.rs");
include!("rat_flow.rs");
include!("rat_members.rs");
include!("rat_rest.rs");
include!("rat_same.rs");
include!("rat_types.rs");
#[cfg(feature = "trace")]
impl Rat {
    /// The entry of the table at `tab` that led to `step` at token `p`.
    pub fn entry(&self, tab: usize, p: usize, step: usize) -> Option<usize> {
        let c = self.class_of(p) as usize;
        [A, D, S, R, B, E, C].iter().map(|part| tab + (part + c) * 8).find(|&e| {
            // SAFETY: only for the tables of the steps; the two short ones of JSX are left out.
            tab != T_ATTR.as_ptr() as usize && tab != T_CHILD.as_ptr() as usize && unsafe { *(e as *const usize) } == step
        })
    }
}
