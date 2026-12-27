//! Recursive descent, third generation, looking ahead: `rz`, but every step knows the class and position of the next event when it starts,
//! and what will be done about it if the place in the grammar stays the same. The event list does not depend on decisions, so all this is
//! computed while the step in front of it runs, and a jump that the processor guessed wrong is found out up to ten cycles earlier.
//!
//! * One first pass in SIMD classifies the tokens and says for each of them which class follows if it starts a simple operand (`a`, `1`,
//!   `this`, `a.b.c`) and how far that is. Operands are never visited, only the tokens around them.
//! * Every place in the grammar has a table: what to do about the next event, by its class. The table of the current place is the
//!   "return address": a step ends with a jump through it (`become`, a guaranteed tail call), so no step asks where it is.
//! * All state lives in registers; whatever is rare is in a function of its own and costs the frequent steps nothing.
//! * Blocks and functions are entries on the explicit stack. Only rare constructs still call each other.
//!
//! Needs the unstable features `explicit_tail_calls` and `rust_preserve_none_cc`.
use crate::kinds::*;
use crate::ref_roles::*;
use crate::simd::{V, and, eq, ld, lut_kind, min, or, sel, sub, sv};
use crate::tape::{Out, Tape};
use core::arch::x86_64::*;
use oxc_span::Span;

pub const YIELD_CTX: u32 = 2;
pub const AWAIT_CTX: u32 = 4;
/// Inside a function, where `return` may stand.
pub const RETURN_CTX: u32 = 8;
/// No context, see `RESERVED`.
const ANY: u32 = 128;

/// Token classes. `NORM` maps a class to the role it stands for. The order serves range checks: everything
/// from `CASE` to `TM` ends an expression, `OROR` to `MUL` are infix operators by ascending precedence, `TPL` to `THIS` are
/// complete operands.
pub mod c {
    macro_rules! consts { ($($n:ident = $v:expr),+ $(,)?) => { $(pub const $n: u8 = $v;)+ } }
    consts! {
        LC = 2, TH = 3, CASE = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, SEMI = 11, TM = 12,
        EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, QQ = 18, OROR = 19, ANDAND = 20, BOR = 21, XOR = 22, BAND = 23, EQL = 24, REL = 25,
        SHIFT = 26, ADD = 27, MUL = 28, POW = 31, UNOP = 32, AWAIT = 33, STATIC = 34, TPL = 35, ID = 36, STR = 37, NUM = 38,
        LIT = 40, THIS = 41, SUPER = 42, CLASS = 43, ASYNC = 46, NEW = 47, ELSE = 48, EXPORT = 49, DO = 50, VAR = 51,
        RETURN = 52, THROW = 53, BREAK = 54, CONTINUE = 55, DEBUGGER = 56, IF = 57, FOR = 58, WHILE = 59, YIELD = 60, IMPORT = 61,
        LET = 62, WITH = 63, TRY = 64, CATCH = 67, FINALLY = 68, SWITCH = 69, SPREAD = 71, PRIV = 72, EXTENDS = 74, INCDEC = 75,
        DOT = 76, QDOT = 77, FN = 78, ERR = 79, CM = 88, COMMA = 88, COLON = 93, LP = 101, LB = 102, DEFAULT = 122,
        // A name behind `.` differs from a plain one in a single bit; a name behind `?.` cannot be assigned to.
        NAME = 44, QNAME = 103,
    }
}

pub static RC: [u8; 256] = {
    let mut t = [c::ERR; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = c::$c;)+)+ } }
    m! {
        Eof => EOF, Ident | IdentEscaped | KwOf | KwFrom | KwAs | KwAccessor | KwUsing => ID, String | StringCooked => STR,
        Number | BigInt | Decimal | Float | Binary | Octal | Hex => NUM, PrivateIdent | PrivateIdentEscaped => PRIV,
        RegExp | KwNull | KwTrue | KwFalse => LIT, TemplateNoSub | TemplateNoSubCooked => TPL,
        TemplateHead | TemplateHeadCooked => TH, TemplateMiddle | TemplateMiddleCooked => TM,
        TemplateTail | TemplateTailCooked => TT, LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB,
        RBracket => RB, Dot => DOT, Ellipsis => SPREAD, Semi => SEMI, Comma => COMMA, Colon => COLON, Question => QUES,
        OptionalChain => QDOT, Nullish => QQ, PipePipe => OROR, Arrow => ARROW, Lt | Le | Gt | Ge | KwInstanceof | KwIn => REL,
        Eq => EQ, EqEq | EqEqEq | BangEq | BangEqEq => EQL, Bang | Tilde | KwTypeof | KwVoid | KwDelete => UNOP,
        Plus | Minus => ADD, PlusPlus | MinusMinus => INCDEC, Star | Slash | Percent => MUL, StarStar => POW, Amp => BAND,
        AmpAmp => ANDAND, Pipe => BOR, Caret => XOR, LShift | RShift | URShift => SHIFT,
        PlusEq | MinusEq | StarEq | StarStarEq | SlashEq | PercentEq | AmpEq | AmpAmpEq | PipeEq | PipePipeEq | CaretEq | LShiftEq
            | RShiftEq | URShiftEq | NullishEq => ASOP,
        KwBreak => BREAK, KwCase => CASE, KwCatch => CATCH, KwClass => CLASS, KwConst | KwVar => VAR, KwLet => LET,
        KwContinue => CONTINUE, KwDebugger => DEBUGGER, KwDefault => DEFAULT, KwDo => DO, KwElse => ELSE, KwExport => EXPORT,
        KwExtends => EXTENDS, KwFinally => FINALLY, KwFor => FOR, KwFunction => FN, KwIf => IF, KwImport => IMPORT, KwNew => NEW,
        KwReturn => RETURN, KwSuper => SUPER, KwSwitch => SWITCH, KwThis => THIS, KwThrow => THROW, KwTry => TRY, KwWhile => WHILE,
        KwWith => WITH, KwYield => YIELD, KwStatic => STATIC, KwAsync => ASYNC, KwAwait => AWAIT,
    }
    t
};

const fn is_ident_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || matches!(k, KwLet | KwStatic | KwAsync | KwAwait | KwOf | KwFrom | KwAs | KwYield | KwAccessor | KwUsing)
}
const fn is_name_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || (k >= KwBreak && k != Invalid)
}
const IDENTISH: u8 = 1;
const NAMEISH: u8 = 2;
const KEYISH: u8 = 4;
static IS: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let k = i as u8;
        if is_ident_kind(k) {
            t[i] |= IDENTISH;
        }
        if is_name_kind(k) {
            t[i] |= NAMEISH | KEYISH;
        }
        if matches!(k, String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex) {
            t[i] |= KEYISH;
        }
        i += 1;
    }
    t
};

/// The contexts in which a kind cannot be a name: `yield` in generators, `await` in async code and at the top of modules, anything that is
/// no identifier in all of them.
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
    RESERVED[k as usize] as u32 & (ctx | ANY) == 0
}

const NO: u32 = u32::MAX;
/// No token.
const NONE: usize = usize::MAX;
/// Set in a position: a complete assignment expression ends there, no operator can follow.
const WHOLE: usize = 1 << 63;
/// Set in a class of the `act` lane: the token is not a simple operand but this itself.
const SELF: u8 = 0x80;

/// Answers of `stmt_rare`: it is an expression, or a keyword that is the name of a label.
const EXPRESSION: usize = usize::MAX;
const LABELED: usize = usize::MAX - 1;

pub struct Ra {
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
    /// Every token in front of this one has been read. A literal or a group that turns out to be a pattern or a parameter list takes its
    /// default values and computed keys from there: reading them again would double the work with every level of
    /// `(a = (b = (c = 1) => 1) => 1) => 1`.
    known: usize,
    module: bool,
    ctx: u32,
    /// The last waiting entry, for functions that start the engine again.
    top: *mut u64,
    pending: Vec<u64>,
    lanes: Vec<u16>,
    #[cfg(feature = "trace")]
    pub trace: Vec<usize>,
}
impl Default for Ra {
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
            module: false,
            ctx: 0,
            top: null_mut(),
            pending: Vec::new(),
            lanes: Vec::new(),
            #[cfg(feature = "trace")]
            trace: Vec::new(),
        }
    }
}

macro_rules! k { ($s:expr, $i:expr) => { *$s.k.add($i) }; }
macro_rules! get { ($s:expr, $i:expr) => { *$s.role.add($i) }; }
macro_rules! set { ($s:expr, $i:expr, $r:expr) => { *$s.role.add($i) = $r }; }
macro_rules! link { ($s:expr, $i:expr, $e:expr) => { *$s.link.add($i) = $e as u32 }; }
macro_rules! is { ($k:expr, $w:expr) => { *IS.as_ptr().add($k as usize) & $w != 0 }; }
/// Position and level of a waiting entry.
macro_rules! pos { ($t:expr) => { *($t).cast::<u32>() as usize }; }
macro_rules! lv { ($t:expr) => { *($t).cast::<u32>().add(1) }; }

impl Ra {
    pub fn reserve(&mut self, n: usize) {
        if self.pending.len() < 4 * n + 64 {
            // At most four entries per token
            self.pending = vec![0; 4 * n + 64];
            self.lanes = vec![0; n + 260];
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        assert!(out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        self.reserve(t.n);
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
        self.module = t.module;
        // The tape does not tell a script from a CommonJS module, whose top level is a function body: `return` passes there.
        self.ctx = if t.module { AWAIT_CTX } else { RETURN_CTX };
        // Links written for nobody go to a slot behind the last token.
        self.pending[..8].fill(t.n as u64 + 60);
        // SAFETY: all lanes were checked to be long enough; the lanes end in `EOF`, which every loop stops at.
        unsafe {
            self.top = self.pending.as_mut_ptr().add(7);
            Self::lanes(self.k, self.role, self.lanes.as_mut_ptr().add(4), self.n);
            let mut first = 0;
            if t.kinds[0] == Hashbang {
                *self.role = HASHBANG;
                first = 1;
            }
            self.statements(first, L_PROGRAM, self.n + 60);
            if self.covers != 0 {
                let c = self.cover as usize;
                self.fail(c);
            }
        }
        if self.err != NO { Err(self.err as usize) } else { Ok(()) }
    }

    /// The first pass alone, for measuring.
    pub fn first_pass(&mut self, t: &Tape, out: &mut Out) {
        self.reserve(t.n);
        unsafe { Self::lanes(t.padded_kinds(), out.role.as_mut_ptr(), self.lanes.as_mut_ptr().add(4), t.n) };
    }

    /// Classes of all tokens, names behind a dot recognised, and for every token what follows if it starts a simple operand.
    #[inline(never)]
    unsafe fn lanes(k: *const u8, role: *mut u8, info: *mut u16, n: usize) {
        unsafe {
            let b = crate::simd::b;
            let (mut x, mut names) = Self::classes(k);
            let mut i = 0;
            while i < n + 8 {
                sv(role.add(i), x);
                let (c0, name) = (x, names);
                (x, names) = Self::classes(k.add(i + 32));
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
                let leaf = or(eq(min(y, b(6)), y), name);
                let hops = _mm256_add_epi8(one, two);
                let act = sel(or(c0, b(SELF)), after, leaf);
                // From the token in front of the operand to the event behind it: 1 without an operand, 2, 4 or 6
                let len = _mm256_add_epi8(and(leaf, sub(b(1), _mm256_add_epi8(hops, hops))), b(1));
                let (lo, hi) = (_mm256_unpacklo_epi8(act, len), _mm256_unpackhi_epi8(act, len));
                sv(info.add(i).cast(), _mm256_permute2x128_si256::<0x20>(lo, hi));
                sv(info.add(i + 16).cast(), _mm256_permute2x128_si256::<0x31>(lo, hi));
                i += 32;
            }
            for j in 0..32 {
                *role.add(n + j) = c::EOF;
            }
        }
    }
    #[inline(always)]
    unsafe fn classes(k: *const u8) -> (V, V) {
        unsafe {
            let x = ld(k);
            let before = ld(k.sub(1));
            // Identifiers and private names, plain or escaped, and keywords
            let y = and(x, crate::simd::b(!16));
            let name = or(or(eq(y, crate::simd::b(Ident)), eq(y, crate::simd::b(PrivateIdent))), _mm256_cmpgt_epi8(_mm256_setzero_si256(), x));
            let (a, b) = (and(eq(before, crate::simd::b(Dot)), name), and(eq(before, crate::simd::b(OptionalChain)), name));
            (sel(sel(lut_kind(&RC, x), crate::simd::b(c::NAME), a), crate::simd::b(c::QNAME), b), or(a, b))
        }
    }

    #[cold]
    #[inline(never)]
    fn fail(&mut self, i: usize) -> usize {
        if self.err == NO {
            self.err = i.min(self.n) as u32;
        }
        self.n
    }

    /// Line terminator between tokens `i - 1` and `i`.
    #[inline(never)]
    unsafe fn nl(&self, i: usize) -> bool {
        if i == 0 {
            return true;
        }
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

    /// Whether token `i` is the plain identifier `t`.
    unsafe fn is_word(&self, i: usize, t: &[u8]) -> bool {
        unsafe {
            let s = &*self.spans.add(i);
            k!(self, i) == Ident && std::slice::from_raw_parts(self.src.add(s.start as usize), (s.end - s.start) as usize) == t
        }
    }
    /// The link written for token `i`.
    #[inline(always)]
    unsafe fn linked(&self, i: usize) -> usize {
        unsafe { *self.link.add(i) as usize }
    }
    /// The role of a token that has been read.
    #[inline(always)]
    unsafe fn norm(&self, i: usize) -> u8 {
        unsafe { NORM[get!(self, i) as usize] }
    }

    // ------------------------------------------------------------------------------------------ the engine
}

/// What the parser is in the middle of, in registers.
#[derive(Clone, Copy)]
struct St {
    role: *mut u8,
    link: *mut u32,
    info: *const u16,
    /// The event at hand: a token that something is decided about.
    p: usize,
    /// The next one, in front of which there may be a simple operand, and its class (`SELF` if there is none).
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
    unsafe fn s(&self) -> *mut Ra {
        unsafe { *self.info.cast::<*mut Ra>().sub(1) }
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
type T = [F; 768];

/// Levels of waiting entries, `level << 32 | position`. Below `PLAIN`: what holds statements or an expression.
const OPEN: u32 = 0;
const L_DECL: u32 = 1;
const L_EXPR: u32 = 2;
const L_ARROW: u32 = 3;
const L_BLOCK: u32 = 4;
const L_CLAUSE: u32 = 5;
const L_PROGRAM: u32 = 6;
/// What ends with the statement in it: a statement alone, no declaration. In a `LAX` place (behind `else` and labels) a plain function may
/// stand all the same, and behind an `if`, which may have an `else`.
const PLAIN: u32 = 8;
const LAX: u32 = 9;
const IF_THEN: u32 = 10;
/// A statement that was read on its own: the body of `do`, or anything (behind `export`).
const STOP: u32 = 11;
const STOP_FREE: u32 = 12;
/// Whether a statement that `level` holds has to be one, not a declaration.
#[inline(always)]
fn is_body(level: u32) -> bool {
    level >= PLAIN && level <= STOP
}
/// Whatever ends where an assignment expression ends, then the infix operators at their class.
const LOW: u32 = 18;
const INFIX: u32 = c::OROR as u32;
const UNARY_LV: u32 = 33;
/// Above all operators, so that what comes next takes the way of rare things: a `??`, which `&&` and `||` do not mix with, and the `?.` of an
/// operand, which is nothing to assign to.
const COALESCE: u32 = 40;
const CHAIN: u32 = 41;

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
                (*$z.s()).trace.push($name $(::<$($g),+>)? as Step as usize)
            }
            unsafe { $body }
        }
    };
}
use crate::simd::{likely, unlikely};
macro_rules! tab { ($t:ident) => { $t.as_ptr() }; }
macro_rules! entry { ($z:ident, $i:expr) => { *$z.tab.add($i) }; }
macro_rules! go { ($z:ident, $f:expr) => { become $f($z.role, $z.link, $z.info, $z.p, $z.q, $z.c, $z.h, $z.top, $z.fp, $z.tab, $z.up) }; }
/// On to the next event, which `$f` takes care of. Finds the one behind it and prepares what will probably be done about that.
macro_rules! next { ($z:ident, $f:expr) => {{
    let f = $f;
    // Two loads, so that the way from one position to the next is a load and an addition
    let w = $z.info.add($z.q + 1).cast::<u8>();
    $z.p = $z.q;
    $z.q += *w.add(1) as usize;
    $z.c = *w as usize;
    $z.h = entry!($z, $z.c);
    go!($z, f.0)
}}; }
/// An operand is due behind `p`, and the place is still the same.
macro_rules! same { ($z:ident) => { next!($z, $z.h) }; }
/// An operand is due behind `p`; the place is new.
macro_rules! operand { ($z:ident) => { next!($z, entry!($z, $z.c)) }; }
/// An operand ended with `p`.
macro_rules! after { ($z:ident) => { next!($z, entry!($z, $z.c + C)) }; }
/// A statement starts behind `p`; `fp` is `top`.
macro_rules! statement { ($z:ident) => {{
    $z.tab = tab!(T_STMT);
    next!($z, entry!($z, $z.c + S))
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
    $z.h = entry!($z, $z.c);
}}; }
/// `p` does not continue the expression.
macro_rules! other { ($z:ident) => { go!($z, entry!($z, 0).0) }; }
macro_rules! class_at { ($z:ident, $i:expr) => { *$z.role.add($i) }; }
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
    $z.tab = $tab;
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
macro_rules! bad { ($z:ident, $i:expr) => { return (*$z.s()).fail($i) }; }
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
    let to = $z.role.add($z.p + 1).cast::<u16>();
    if likely(to.read_unaligned() == c::ID as u16 | (c::EQ as u16) << 8) {
        to.write_unaligned(BIND as u16 | (INIT as u16) << 8);
        wait!($z, LOW, $z.p + 2);
        from_token!($z, $z.p + 3);
        operand!($z)
    }
    go!($z, declarator_rare)
}}; }
/// An object member starts behind `p`, `fp[1]` is written.
macro_rules! member { ($z:ident) => {{
    let to = $z.role.add($z.p + 1);
    if likely($z.c == c::COLON as usize && $z.q == $z.p + 2 && (*to).wrapping_sub(c::ID) <= c::NUM - c::ID) {
        *to = KEY;
        $z.top = $z.fp.add(2);
        at!($z.top, LOW, $z.p + 2);
        from_token!($z, $z.p + 3);
        operand!($z)
    }
    go!($z, member_rare)
}}; }
/// Behind something that ends in front of token `$i` and that no operator can follow.
macro_rules! whole { ($z:ident, $i:expr) => {{
    let i = $i;
    from_token!($z, i);
    if matches!($z.c as u8 ^ SELF, c::CM | c::CASE | c::EOF | c::RP | c::RB | c::RC | c::TT | c::COLON | c::SEMI | c::TM) {
        after!($z)
    }
    event_at!($z, i);
    other!($z)
}}; }

step!(infix<const LEVEL: u32>, z => {
    if unlikely(lv!(z.top) >= LEVEL) {
        go!(z, infix_after::<LEVEL>)
    }
    wait!(z, LEVEL, z.p);
    same!(z)
});
/// The operator in front holds at least as tightly.
step!(infix_after<const LEVEL: u32>, z => {
    loop {
        let level = lv!(z.top);
        if level < LEVEL {
            break;
        }
        if unlikely(level == COALESCE) {
            if LEVEL <= c::ANDAND as u32 {
                bad!(z, z.p)
            }
            break;
        }
        put!(z, pos!(z.top), z.p);
        z.top = z.top.sub(1);
    }
    wait!(z, LEVEL, z.p);
    same!(z)
});
/// `??`. Neither side may be an unparenthesised `&&` or `||`.
step!(coalesce, z => {
    loop {
        let level = lv!(z.top);
        if level < INFIX {
            break;
        }
        if level <= c::ANDAND as u32 {
            bad!(z, z.p)
        }
        put!(z, pos!(z.top), z.p);
        z.top = z.top.sub(1);
    }
    wait!(z, COALESCE, z.p);
    same!(z)
});
/// `<`, `instanceof` or `in` where `in` ends the expression.
step!(relation_no_in, z => {
    if k!((*z.s()), z.p) == KwIn {
        go!(z, leave)
    }
    go!(z, infix::<{ c::REL as u32 }>)
});
step!(power, z => {
    while lv!(z.top) == CHAIN {
        z.top = z.top.sub(1);
    }
    // Right associative, and nothing prefixed on its left
    if lv!(z.top) == UNARY_LV {
        bad!(z, z.p)
    }
    wait!(z, c::POW as u32, z.p);
    same!(z)
});
step!(question, z => {
    pop!(z, INFIX);
    open!(z, tab!(T_COND), z.p);
    operand!(z)
});
step!(cond_colon, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    *z.role.add(z.p) = COND_C;
    shut!(z);
    wait!(z, LOW, z.p);
    operand!(z)
});
/// `=` or `op=` behind `a` or `a.b`.
step!(assign, z => {
    if unlikely(class_at!(z, z.p - 1) | (c::ID ^ c::NAME) != c::NAME || lv!(z.top) >= INFIX) {
        go!(z, assign_rare)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
/// `=` or `op=` behind a closer or something else.
step!(assign_rare, z => {
    if lv!(z.top) >= INFIX {
        bad!(z, z.p)
    }
    let last = class_at!(z, z.p - 1);
    if unlikely(!(last == c::RB && class_at!(z, *z.link.add(z.p - 1) as usize) == c::LB) && last != c::ID) {
        call!(z, target_of(z.p, *z.role.add(z.p)));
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
    open!(z, tab!(T_ARGS), z.p);
    operand!(z)
});
step!(index_open, z => {
    if likely(z.c == c::RB as usize) {
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        from_token!(z, z.q + 1);
        after!(z)
    }
    open!(z, tab!(T_INDEX), z.p);
    operand!(z)
});
/// `)` or `]`.
step!(close, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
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
    if unlikely(z.p - 1 != pos!(z.fp) && class_at!(z, z.p - 1) != SEP) {
        bad!(z, z.p)
    }
    go!(z, close)
});
/// `[, a]`
step!(hole, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && class_at!(z, z.p - 1) != SEP) {
        bad!(z, z.p)
    }
    go!(z, comma_list)
});
step!(spread, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && class_at!(z, z.p - 1) != SEP) {
        bad!(z, z.p)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
step!(comma_seq, z => {
    *z.role.add(z.p) = SEQ;
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same!(z)
});
step!(comma_group, z => {
    if unlikely(matches!(z.c as u8 ^ SELF, c::RP | c::SPREAD)) {
        // Only legal in front of `=>`: the elements in front are parameters, the rest is read as such.
        let open = pos!(z.fp);
        settle!(z);
        shut!(z);
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        (*z.s()).known = z.p;
        let i = call!(z, arrow_head(open));
        if class_at!(z, i) != c::ARROW {
            bad!(z, i)
        }
        event_at!(z, i);
        go!(z, arrow)
    }
    go!(z, comma_seq)
});
step!(comma_all, z => {
    *z.role.add(z.p) = SEQ;
    settle_all!(z, z.p);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    same!(z)
});
step!(group, z => {
    let next = z.c as u8;
    if next & 0x7F == c::RP || next == c::CM || next == c::SPREAD | SELF {
        // `() =>`, `(...a) =>`, `(a, b) =>`
        let mut i = z.p + 1;
        while *z.info.add(i) == c::CM as u16 | 2 << 8 && *z.role.add(i) == c::ID {
            i += 2;
        }
        let y = *z.info.add(i);
        if (y == c::RP as u16 | 2 << 8 && *z.role.add(i) == c::ID && *z.info.add(i + 2) as u8 == c::ARROW | SELF)
            || (i == z.p + 1 && (y as u8 == c::RP | SELF || y as u8 == c::SPREAD | SELF))
        {
            if lv!(z.top) >= INFIX {
                bad!(z, z.p)
            }
            let i = call!(z, arrow_head(z.p));
            if class_at!(z, i) != c::ARROW {
                bad!(z, i)
            }
            event_at!(z, i);
            go!(z, arrow)
        }
    }
    *z.role.add(z.p) = GROUP;
    open!(z, tab!(T_GROUP), z.p);
    operand!(z)
});
step!(array, z => {
    *z.role.add(z.p) = ARRAY;
    open!(z, tab!(T_ARRAY), z.p);
    operand!(z)
});
step!(object, z => {
    *z.role.add(z.p) = OBJECT;
    open!(z, tab!(T_OBJ), z.p);
    member!(z)
});
step!(comma_object, z => {
    settle!(z);
    at!(z.fp.add(1), LOW, z.p);
    member!(z)
});
step!(member_rare, z => {
    z.top = z.fp.add(1);
    let i = call!(z, property(z.p + 1));
    if !matches!(class_at!(z, i), c::CM | c::RC) {
        bad!(z, i)
    }
    from_token!(z, i);
    after!(z)
});
step!(unary, z => {
    *z.role.add(z.p) = UNARY;
    wait!(z, UNARY_LV, z.p);
    same!(z)
});
/// Whether this is the head of a `for`, which is over at an `in`.
macro_rules! no_in { ($z:ident) => { $z.tab == tab!(T_SEQ_NO_IN) || $z.tab == tab!(T_ONE_NO_IN) }; }
step!(primary, z => {
    let i = call!(z, primary(z.p, *z.info.add(z.p) as u8 & 0x7F, lv!(z.top), no_in!(z)));
    if unlikely(i & WHOLE != 0) {
        whole!(z, i & !WHOLE)
    }
    from_token!(z, i);
    after!(z)
});
/// `.a`, the operand in front took several steps.
step!(dot, z => {
    if unlikely(class_at!(z, z.p + 1) != c::NAME) {
        bad!(z, z.p + 1)
    }
    same!(z)
});
step!(optional, z => {
    if unlikely(!matches!(class_at!(z, z.p + 1), c::QNAME | c::LP | c::LB)) {
        bad!(z, z.p + 1)
    }
    // Whatever follows, it is not assignable. (`?.` has no link: what is written there when the entry goes matters to nobody.)
    wait!(z, CHAIN, z.p);
    next!(z, entry!(z, D + (z.c & 0x7F)))
});
step!(tagged, z => {
    if unlikely(lv!(z.top) == CHAIN) {
        bad!(z, z.p)
    }
    *z.role.add(z.p) = TAGGED;
    after!(z)
});
step!(tagged_long, z => {
    if unlikely(lv!(z.top) == CHAIN) {
        bad!(z, z.p)
    }
    let i = call!(z, template(z.p, TAG_HEAD));
    from_token!(z, i);
    after!(z)
});
step!(postfix, z => {
    if (*z.s()).nl(z.p) {
        other!(z)
    }
    let last = class_at!(z, z.p - 1);
    let member = last == c::NAME || last == c::RB && class_at!(z, *z.link.add(z.p - 1) as usize) == c::LB;
    if last != c::ID && (lv!(z.top) == CHAIN || !member && call!(z, target_start(z.p)) == NONE) {
        bad!(z, z.p)
    }
    if matches!(class_at!(z, z.p + 1), c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC | c::TPL) {
        event_at!(z, z.p + 1);
        other!(z)
    }
    after!(z)
});
step!(arrow_name, z => {
    if lv!(z.top) >= INFIX || class_at!(z, z.p - 1) != c::ID {
        bad!(z, z.p)
    }
    *z.role.add(z.p - 1) = BIND;
    go!(z, arrow)
});
/// `=>` behind something that took a step: `(a, b) =>`, `let =>`.
step!(arrow_group, z => {
    if class_at!(z, z.p - 1) == c::ID {
        go!(z, arrow_name)
    }
    if lv!(z.top) >= INFIX || class_at!(z, z.p - 1) != c::RP {
        bad!(z, z.p)
    }
    let open = *z.link.add(z.p - 1) as usize;
    if class_at!(z, open) != GROUP {
        bad!(z, z.p)
    }
    (*z.s()).known = z.p;
    let i = call!(z, arrow_head(open));
    event_at!(z, i);
    go!(z, arrow)
});
/// Opens the braces of a function at `$open`: what comes after them needs `fp`, `tab`, `up`, the context, and the two tokens that link to the end.
macro_rules! body { ($z:ident, $level:expr, $fun:expr, $anchor:expr, $open:expr, $ctx:expr) => {{
    let (fun, anchor, open, t) = ($fun, $anchor, $open, $z.top);
    *$z.role.add(open) = FNBODY;
    *t.add(1) = $z.up as u64;
    *t.add(2) = $z.fp as u64;
    *t.add(3) = $z.tab as u64;
    at!(t.add(4), $ctx, anchor);
    at!(t.add(5), OPEN, fun);
    at!(t.add(6), $level, open);
    $z.top = t.add(6);
    $z.fp = $z.top;
    from_token!($z, open + 1);
}}; }
/// `p` is `=>`.
step!(arrow, z => {
    if (*z.s()).nl(z.p) {
        bad!(z, z.p)
    }
    let old = (*z.s()).ctx;
    if z.c as u8 == c::LC | SELF {
        (*z.s()).ctx = RETURN_CTX;
        body!(z, L_ARROW, z.p, z.p, z.p + 1, old);
        statement!(z)
    }
    if unlikely(old & (YIELD_CTX | AWAIT_CTX) != 0) {
        let i = call!(z, arrow_value(z.p, no_in!(z)));
        whole!(z, i)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
step!(function<const DECL: bool>, z => {
    if DECL && unlikely(is_body(lv!(z.top))) && (matches!(lv!(z.top), PLAIN | STOP) || k!((*z.s()), z.p + 1) == Star) {
        bad!(z, z.p)
    }
    let old = (*z.s()).ctx;
    let i = call!(z, function_head(z.p, if DECL { FN_DECL } else { FN_EXPR }));
    if unlikely(class_at!(z, i) != c::LC) {
        bad!(z, i)
    }
    body!(z, if DECL { L_DECL } else { L_EXPR }, z.p, z.p, i, old);
    statement!(z)
});
/// `}` of a function, or of a block that was read on its own.
step!(body_end, z => {
    let level = lv!(z.top);
    let open = pos!(z.top);
    if level == L_CLAUSE {
        return z.p;
    }
    if level > L_BLOCK {
        bad!(z, z.p)
    }
    put!(z, open, z.p);
    put!(z, z.p, open);
    let i = z.p + 1;
    if level == L_BLOCK {
        return i;
    }
    let t = z.top;
    put!(z, pos!(t.sub(1)), i);
    put!(z, pos!(t.sub(2)), i);
    (*z.s()).ctx = lv!(t.sub(2));
    z.top = t.sub(6);
    if level == L_DECL {
        next_statement!(z, i)
    }
    z.tab = *t.sub(3) as *const F;
    z.fp = *t.sub(4) as *mut u64;
    z.up = *t.sub(5) as *const F;
    if level == L_ARROW {
        whole!(z, i)
    }
    after!(z)
});

step!(leave, z => {
    settle_all!(z, z.p);
    return z.p
});
step!(done, z => { return z.p });
step!(done_behind, z => { return (*z.s()).before(z.p) });
step!(wrong, z => { bad!(z, z.p) });
/// Directly behind an operand that ended with a closer: a template, or something that does not belong here.
macro_rules! behind { ($z:ident) => {{
    let i = (*$z.s()).before($z.p);
    if class_at!($z, i) == c::TPL {
        if lv!($z.top) == CHAIN {
            bad!($z, i)
        }
        *$z.role.add(i) = TAGGED;
        from_token!($z, i + 1);
        after!($z)
    }
    i
}}; }
step!(wrong_or_tagged, z => {
    let i = behind!(z);
    bad!(z, i)
});
step!(leave_or_tagged, z => {
    let i = behind!(z);
    settle_all!(z, i);
    return i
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
macro_rules! end { ($z:ident, $i:expr) => {{
    let i = $i;
    settle_all!($z, i);
    if OWN {
        put!($z, pos!($z.fp), i);
    }
    $z.top = $z.fp.sub(OWN as usize);
    from_token!($z, i);
    next_statement!($z, i)
}}; }
/// The statement ends in front of `p` without a semicolon.
step!(end_here<const OWN: bool>, z => { end!(z, z.p) });
step!(new_line<const OWN: bool>, z => {
    if !(*z.s()).nl(z.p) {
        bad!(z, z.p)
    }
    go!(z, end_here::<OWN>)
});
step!(new_line_or_tagged<const OWN: bool>, z => {
    let i = behind!(z);
    if !(*z.s()).nl(i) {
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
        if level >= STOP {
            return z.p;
        }
        if level == IF_THEN && z.c as u8 == c::ELSE | SELF {
            *z.top.cast::<u32>().add(1) = PLAIN;
            wait!(z, LAX, z.p);
            from_token!(z, z.p + 1);
            break;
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
    if unlikely(lv!(z.top) != OPEN) {
        go!(z, body_end)
    }
    let open = pos!(z.top);
    put!(z, open, z.p);
    put!(z, z.p, open);
    z.top = z.top.sub(1);
    next_statement!(z, z.p + 1)
});
step!(head<const LEVEL: u32>, z => {
    let i = z.p + 1;
    if unlikely(class_at!(z, i) != c::LP) {
        bad!(z, i)
    }
    *z.role.add(i) = HEAD;
    let t = z.top;
    at!(t.add(1), LEVEL, z.p);
    *t.add(2) = i as u64;
    *t.add(3) = i as u64;
    z.fp = t.add(2);
    z.top = t.add(3);
    z.tab = tab!(T_HEAD);
    from_token!(z, i + 1);
    operand!(z)
});
step!(head_end, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    z.top = z.fp.sub(1);
    z.fp = z.top;
    statement!(z)
});
step!(var, z => {
    if unlikely(is_body(lv!(z.top))) && k!((*z.s()), z.p) == KwConst {
        bad!(z, z.p)
    }
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = tab!(T_DECL);
    declarator!(z)
});
step!(let_, z => {
    if unlikely(is_body(lv!(z.top))) {
        // A name. `if (a) let` needs a line break or `;` behind it like any expression.
        if class_at!(z, z.p + 1) == c::LB {
            bad!(z, z.p)
        }
        go!(z, statement_rare)
    }
    if class_at!(z, z.p + 1) == c::ID || {
        let next = k!((*z.s()), z.p + 1);
        is!(next, IDENTISH) || next == LBrace || next == LBracket
    } {
        *z.role.add(z.p) = VAR;
        go!(z, var)
    }
    go!(z, statement_rare)
});
step!(comma_declaration, z => {
    *z.role.add(z.p) = DSEP;
    settle_all!(z, z.p);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    declarator!(z)
});
step!(declarator_rare, z => {
    let start = z.p + 1;
    let mut i = start + 1;
    if class_at!(z, start) == c::ID {
        *z.role.add(start) = BIND;
    } else {
        i = call!(z, binding_rare(start));
    }
    if class_at!(z, i) == c::EQ {
        *z.role.add(i) = INIT;
        wait!(z, LOW, i);
        from_token!(z, i + 1);
        operand!(z)
    }
    if i != start + 1 {
        // A pattern without a value
        bad!(z, i)
    }
    whole!(z, i)
});
step!(return_, z => {
    if unlikely((*z.s()).ctx & RETURN_CTX == 0) {
        bad!(z, z.p)
    }
    if unlikely(matches!(z.c as u8 ^ SELF, c::SEMI | c::RC | c::EOF) || (*z.s()).new_line_behind(z.p)) {
        let i = (*z.s()).semicolon(z.p + 1);
        put!(z, z.p, i);
        from_token!(z, i);
        next_statement!(z, i)
    }
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = tab!(T_RETURN);
    operand!(z)
});
step!(throw, z => {
    if unlikely((*z.s()).new_line_behind(z.p)) {
        bad!(z, z.p + 1)
    }
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = tab!(T_RETURN);
    operand!(z)
});
step!(for_, z => {
    let i = call!(z, for_head(z.p));
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    from_token!(z, i);
    statement!(z)
});
step!(jump_, z => {
    if unlikely(z.c as u8 != c::SEMI | SELF) {
        go!(z, statement_rare)
    }
    let i = z.p + 2;
    put!(z, z.p, i);
    from_token!(z, i);
    next_statement!(z, i)
});
step!(label, z => {
    if class_at!(z, z.p - 1) != c::ID {
        bad!(z, z.p)
    }
    *z.role.add(z.p - 1) = LABEL;
    *z.role.add(z.p) = LABEL_COLON;
    // A label may name a function, but not where the labelled statement itself could not be one.
    let level = if matches!(lv!(z.top), PLAIN | STOP) { PLAIN } else { LAX };
    wait!(z, level, z.p);
    z.fp = z.top;
    statement!(z)
});
step!(statement_rare, z => {
    let x = *z.info.add(z.p) as u8 & 0x7F;
    let i = call!(z, stmt_rare(z.p, x));
    if i == EXPRESSION {
        go!(z, T_STMT[B + x as usize].0)
    }
    if i == LABELED {
        event_at!(z, z.p + 1);
        go!(z, label)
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
step!(clause_end, z => {
    if lv!(z.top) != L_CLAUSE {
        bad!(z, z.p)
    }
    return z.p
});
step!(enter_operand, z => { operand!(z) });
step!(enter_member, z => { member!(z) });
step!(enter_statement, z => { statement!(z) });

/// What all places in an expression have in common; `other` is for events that do not continue it.
const fn expression(other: F, other_behind: F) -> T {
    let mut t = [other; 768];
    let mut i = 0;
    while i < 128 {
        t[B + i] = F(primary);
        t[C + i] = other_behind;
        i += 1;
    }
    t[B + c::LP as usize] = F(group);
    t[B + c::LB as usize] = F(array);
    t[B + c::LC as usize] = F(object);
    t[B + c::UNOP as usize] = F(unary);
    t[B + c::ADD as usize] = F(unary);
    t[B + c::FN as usize] = F(function::<false>);
    let mut from = A;
    loop {
        macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[from + c::$x as usize] = F($f);)+ } }
        m! {
            QQ => coalesce, OROR => infix::<{ c::OROR as u32 }>, ANDAND => infix::<{ c::ANDAND as u32 }>, BOR => infix::<{ c::BOR as u32 }>,
            XOR => infix::<{ c::XOR as u32 }>, BAND => infix::<{ c::BAND as u32 }>, EQL => infix::<{ c::EQL as u32 }>,
            REL => infix::<{ c::REL as u32 }>, SHIFT => infix::<{ c::SHIFT as u32 }>, ADD => infix::<{ c::ADD as u32 }>,
            MUL => infix::<{ c::MUL as u32 }>, POW => power, QUES => question, LP => call_open, LB => index_open, DOT => dot,
            QDOT => optional, TPL => tagged, TH => tagged_long, INCDEC => postfix,
        }
        t[from + c::EQ as usize] = if from == A { F(assign) } else { F(assign_rare) };
        t[from + c::ASOP as usize] = t[from + c::EQ as usize];
        t[from + c::ARROW as usize] = if from == A { F(arrow_name) } else { F(arrow_group) };
        if from == D {
            break;
        }
        from = D;
    }
    t
}
/// The same with an entry for one class behind an operand of either sort.
const fn with(mut t: T, x: u8, f: F) -> T {
    t[A + x as usize] = f;
    t[D + x as usize] = f;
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
    with(t, c::CM, comma)
}
static T_STMT: T = {
    let mut t = statements::<false>(F(comma_all));
    let mut i = 0;
    while i < 128 {
        t[S + i] = t[A + i];
        t[R + i] = F(statement_rare);
        i += 1;
    }
    t[S + c::COLON as usize] = F(label);
    macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[R + c::$x as usize] = $f;)+ } }
    m! {
        LP => t[B + c::LP as usize], LB => t[B + c::LB as usize], UNOP => t[B + c::UNOP as usize], ADD => t[B + c::ADD as usize],
        TH => F(primary), INCDEC => F(primary), NEW => F(primary), SUPER => F(primary),
        LC => F(block_open), RC => F(block_end), VAR => F(var), LET => F(let_), IF => F(head::<IF_THEN>), WHILE => F(head::<PLAIN>),
        WITH => F(head::<PLAIN>), RETURN => F(return_), THROW => F(throw), FN => F(function::<true>), FOR => F(for_), BREAK => F(jump_),
        CONTINUE => F(jump_), EOF => F(end_of_file), CASE => F(clause_end), DEFAULT => F(clause_end),
    }
    t
};
static T_DECL: T = statements::<true>(F(comma_declaration));
static T_RETURN: T = statements::<true>(F(comma_all));
const WRONG: T = expression(F(wrong), F(wrong_or_tagged));
static T_ARGS: T = starting(starting(with(with(WRONG, c::CM, F(comma_list)), c::RP, F(close)), c::RP, F(close_empty)), c::SPREAD, F(spread));
static T_ARRAY: T = starting(
    starting(starting(with(with(WRONG, c::CM, F(comma_list)), c::RB, F(close)), c::RB, F(close_empty)), c::SPREAD, F(spread)),
    c::CM,
    F(hole),
);
static T_INDEX: T = with(with(WRONG, c::CM, F(comma_seq)), c::RB, F(close));
static T_GROUP: T = with(with(WRONG, c::CM, F(comma_group)), c::RP, F(close));
/// `(a)` where no arrow function can be.
static T_PAREN: T = with(with(WRONG, c::CM, F(comma_seq)), c::RP, F(close));
static T_HEAD: T = with(with(WRONG, c::CM, F(comma_seq)), c::RP, F(head_end));
static T_OBJ: T = with(with(WRONG, c::CM, F(comma_object)), c::RC, F(close));
static T_COND: T = with(WRONG, c::COLON, F(cond_colon));
const LEAVE: T = expression(F(leave), F(leave_or_tagged));
const LEAVE_SEQ: T = with(LEAVE, c::CM, F(comma_all));
static T_SEQ: T = LEAVE_SEQ;
static T_ONE: T = LEAVE;
static T_SEQ_NO_IN: T = with(LEAVE_SEQ, c::REL, F(relation_no_in));
static T_ONE_NO_IN: T = with(LEAVE, c::REL, F(relation_no_in));
/// Outside of a bracket that was read on its own.
static T_DONE: T = {
    let mut t = [F(done); 768];
    let mut i = 0;
    while i < 128 {
        t[C + i] = F(done_behind);
        i += 1;
    }
    t
};

impl Ra {
    /// Where the simple operand in front of event `p` starts.
    #[cold]
    unsafe fn before(&self, p: usize) -> usize {
        unsafe {
            for hop in [5, 3, 1] {
                if p >= hop && *self.info.add(p - hop) == get!(self, p) as u16 | (hop as u16 + 1) << 8 {
                    return p - hop;
                }
            }
            p
        }
    }
    /// Runs the engine from `first` at token `i` on the entries up to `top`, returns where it stopped.
    unsafe fn engine(&mut self, first: Step, i: usize, top: *mut u64, fp: *mut u64, tab: *const F, up: *const F) -> usize {
        unsafe {
            let outer = self.top;
            // The first four elements hold a pointer to this parser. Every start of the engine writes its own: the compiler may otherwise
            // assume that the steps leave alone what `&mut self` refers to.
            let me: *mut Ra = self;
            (*me).lanes.as_mut_ptr().cast::<*mut Ra>().write_unaligned(me);
            let w = *self.info.add(i) as usize;
            let q = first(self.role, self.link, self.info, i.wrapping_sub(1), i.wrapping_sub(1).wrapping_add(w >> 8), w & 0xFF, F(wrong), top, fp, tab, up);
            self.top = outer;
            q
        }
    }
    /// Statements on an entry of their own.
    unsafe fn statements(&mut self, p: usize, level: u32, i: usize) -> usize {
        unsafe {
            let t = self.top;
            let nobody = self.n as u64 + 60;
            *t.add(1) = nobody;
            *t.add(2) = nobody;
            at!(t.add(3), level, i);
            self.engine(enter_statement, p, t.add(3), t.add(3), tab!(T_STMT), tab!(T_DONE))
        }
    }
    /// An expression, up to whatever ends it.
    unsafe fn expression(&mut self, p: usize, tab: *const F) -> usize {
        unsafe {
            let t = self.top;
            let nobody = self.n as u64 + 60;
            *t.add(1) = nobody;
            *t.add(2) = nobody;
            *t.add(3) = nobody;
            self.engine(enter_operand, p, t.add(3), t.add(3), tab, tab!(T_DONE))
        }
    }
    /// A bracket at `open` on its own.
    unsafe fn bracket(&mut self, first: Step, open: usize, tab: *const F) -> usize {
        unsafe {
            let t = self.top;
            *t.add(1) = 0;
            *t.add(2) = 0;
            *t.add(3) = open as u64;
            *t.add(4) = open as u64;
            self.engine(first, open + 1, t.add(4), t.add(3), tab, tab!(T_DONE))
        }
    }

    // ------------------------------------------------------------------------------------------ expressions, the rest

    /// An assignment expression, up to whatever ends it.
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, tab!(T_ONE)) }
    }
    /// The same, over at an `in` if `no_in`.
    unsafe fn value(&mut self, p: usize, no_in: bool) -> usize {
        unsafe { self.expression(p, if no_in { tab!(T_ONE_NO_IN) } else { tab!(T_ONE) }) }
    }
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, tab!(T_SEQ)) }
    }
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, tab!(T_ARGS)) }
    }
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, tab!(T_ARRAY)) }
    }
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, tab!(T_INDEX)) }
    }
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_member, open, tab!(T_OBJ)) }
    }
    /// `(a)` where no arrow function can be.
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, tab!(T_PAREN)) }
    }

    /// `function name(params)`; returns the position of the brace.
    #[inline(never)]
    unsafe fn function_head(&mut self, p: usize, role: u8) -> usize {
        unsafe {
            set!(self, p, role);
            let mut q = p + 1;
            let mut inner = RETURN_CTX;
            if k!(self, q) == Star {
                set!(self, q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            // The name of a declaration belongs to the code around it, that of an expression to the function.
            if get!(self, q) == c::ID || is_name(k!(self, q), if role == FN_DECL { self.ctx } else { inner }) {
                set!(self, q, BIND);
                q += 1;
            } else if role == FN_DECL {
                return self.fail(q);
            }
            if unlikely(get!(self, q) != c::LP) {
                return self.fail(q);
            }
            set!(self, q, PARAMS);
            self.ctx = inner;
            self.params(q)
        }
    }

    /// Line terminator behind token `i`; a space or nothing is the usual case.
    #[inline(always)]
    unsafe fn new_line_behind(&self, i: usize) -> bool {
        unsafe {
            let end = (*self.spans.add(i)).end;
            let gap = (*self.spans.add(i + 1)).start - end;
            unlikely(gap > 1 || *self.src.add(end as usize) <= b'\r') && self.nl(i + 1)
        }
    }

    /// Parameters of an arrow function; returns the position of `=>`.
    #[inline(never)]
    unsafe fn arrow_head(&mut self, open: usize) -> usize {
        unsafe {
            if self.err != NO {
                return self.n;
            }
            set!(self, open, ARROW_PARAMS);
            self.params(open)
        }
    }

    /// The expression behind the `=>` at `p`, where the code around it is async or a generator: `yield` and `await` end here.
    #[inline(never)]
    unsafe fn arrow_value(&mut self, p: usize, no_in: bool) -> usize {
        unsafe { self.arrow_body(p, 0, no_in) }
    }

    /// Every operand that is not a single token or a bracket. `level` is that of the operator that waits for it. `no_in`: the head of a
    /// `for` around it is over at an `in`.
    #[inline(never)]
    unsafe fn primary(&mut self, p: usize, x: u8, level: u32, no_in: bool) -> usize {
        unsafe {
            let free = level < INFIX;
            match x {
                c::NEW => self.new_expr(p),
                c::TH => self.template(p, TPL_HEAD),
                c::CLASS => self.class(p, CLASS_EXPR),
                c::INCDEC => {
                    set!(self, p, PREFIX);
                    let q = self.operand(p + 1);
                    self.check_target(p + 1, q);
                    link!(self, p, q);
                    self.no_target(q)
                }
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => {
                    let q = self.operand(p + 1);
                    if get!(self, q) == c::POW {
                        return self.fail(q);
                    }
                    link!(self, p, q);
                    // Behind `await a++` the operand cannot go on.
                    if get!(self, q - 1) == c::INCDEC && matches!(get!(self, q), c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC | c::TPL) {
                        return q | WHOLE;
                    }
                    self.no_target(q)
                }
                c::YIELD if self.ctx & YIELD_CTX != 0 => {
                    if !free {
                        return self.fail(p);
                    }
                    self.yield_expr(p, no_in) | WHOLE
                }
                c::ASYNC => {
                    let e = self.async_expr(p, no_in);
                    if e & WHOLE != 0 && !free {
                        return self.fail(p);
                    }
                    e
                }
                c::SUPER => {
                    if k!(self, p + 1) != LParen && !self.is_super_property(p) {
                        return self.fail(p + 1);
                    }
                    p + 1
                }
                c::IMPORT => {
                    if k!(self, p + 1) == LParen {
                        set!(self, p, IMPORT_CALL);
                        self.import_args(p + 1)
                    } else {
                        self.meta(p, b"meta")
                    }
                }
                c::PRIV => {
                    set!(self, p, NAME);
                    // `#a in b` stands where a comparison may start, so not behind a tighter operator.
                    if level >= c::REL as u32 && level != COALESCE || k!(self, p + 1) != KwIn {
                        return self.fail(p + 1);
                    }
                    p + 1
                }
                c::LET | c::STATIC | c::YIELD | c::AWAIT => {
                    set!(self, p, c::ID);
                    p + 1
                }
                _ => self.fail(p),
            }
        }
    }
    /// Behind an operand that is no target and no parameter, whatever its last token looks like: `new a`, `await a`, `++a`.
    #[inline(always)]
    unsafe fn no_target(&mut self, q: usize) -> usize {
        unsafe { if matches!(get!(self, q), c::EQ | c::ASOP | c::ARROW) { self.fail(q) } else { q } }
    }

    /// `super.a` or `super[a]`, but not `super.#a`.
    unsafe fn is_super_property(&self, p: usize) -> bool {
        unsafe { k!(self, p + 1) == LBracket || k!(self, p + 1) == Dot && !matches!(k!(self, p + 2), PrivateIdent | PrivateIdentEscaped) }
    }

    /// `new.target` or `import.meta`.
    unsafe fn meta(&mut self, p: usize, name: &[u8]) -> usize {
        unsafe {
            if k!(self, p + 1) != Dot || !self.is_word(p + 2, name) {
                return self.fail(p + 1);
            }
            set!(self, p, META);
            set!(self, p + 1, DOT);
            set!(self, p + 2, NAME);
            p + 3
        }
    }

    /// The arguments of `import(..)`: one or two, without spread.
    unsafe fn import_args(&mut self, open: usize) -> usize {
        unsafe {
            set!(self, open, CALL);
            let mut q = self.one(open + 1);
            if k!(self, q) == Comma && k!(self, q + 1) != RParen {
                let c = q;
                set!(self, c, SEP);
                q = self.one(c + 1);
                link!(self, c, q);
            }
            if k!(self, q) == Comma {
                set!(self, q, SEP);
                q += 1;
                link!(self, q - 1, q);
            }
            self.close(open, q, c::RP)
        }
    }

    /// Reads `( params ) => body` from `(`; `anchor` is `async`. The parameters have been read as arguments before.
    #[inline(never)]
    unsafe fn arrow_params(&mut self, p: usize, asy: u32, anchor: usize, no_in: bool) -> usize {
        unsafe {
            if self.err != NO {
                return self.n | WHOLE;
            }
            set!(self, p, ARROW_PARAMS);
            let old = self.ctx;
            self.ctx = (old & (YIELD_CTX | AWAIT_CTX)) | asy;
            let q = self.params(p);
            self.ctx = old;
            if get!(self, q) != c::ARROW {
                return self.fail(q);
            }
            let q = self.arrow_body(q, asy, no_in);
            link!(self, anchor, q);
            q | WHOLE
        }
    }

    /// `p` is `=>`.
    unsafe fn arrow_body(&mut self, p: usize, asy: u32, no_in: bool) -> usize {
        unsafe {
            if self.nl(p) {
                return self.fail(p);
            }
            let old = self.ctx;
            // `yield` and, unless the arrow is async, `await` of the code around it end here.
            let q = if get!(self, p + 1) == c::LC {
                self.ctx = RETURN_CTX | asy;
                self.block(p + 1, FNBODY)
            } else {
                self.ctx = asy;
                self.value(p + 1, no_in)
            };
            self.ctx = old;
            link!(self, p, q);
            q
        }
    }

    /// Whether the arguments from `open` to `end` use `await` as a name, leaving out the places where it is one in any case: functions,
    /// the bodies of arrow functions, class fields.
    #[cold]
    unsafe fn has_await(&self, open: usize, end: usize) -> bool {
        unsafe {
            let mut i = if self.err == NO { open + 1 } else { end };
            while i < end {
                let role = self.norm(i);
                if k!(self, i) == KwAwait && role != NAME && role != KEY {
                    return true;
                }
                i = match role {
                    FN_EXPR => {
                        while self.norm(i) != PARAMS {
                            i += 1;
                        }
                        i
                    }
                    PARAMS => self.linked(self.linked(i) + 1) + 1,
                    // Those of an async arrow function have been searched when it was read.
                    ARROW_PARAMS if self.norm(i - 1) == ASYNC => self.linked(i) + 1,
                    ARROW | FIELD => self.linked(i),
                    STATIC_BLOCK => self.linked(i) + 1,
                    _ => i + 1,
                };
            }
            false
        }
    }

    /// An object member that is not `key: value`.
    #[inline(never)]
    unsafe fn property(&mut self, p: usize) -> usize {
        unsafe {
            let x = get!(self, p);
            let k = k!(self, p);
            let next = k!(self, p + 1);
            if x == c::RC {
                return p;
            }
            if x == c::SPREAD {
                let q = self.one(p + 1);
                link!(self, p, q);
                return q;
            }
            if is_name(k, self.ctx) {
                if next == Comma || next == RBrace {
                    set!(self, p, SHORT);
                    return p + 1;
                }
                if next == Eq {
                    set!(self, p, SHORT);
                    set!(self, p + 1, DEFAULT);
                    self.covers += 1;
                    self.cover = p as u32 + 1;
                    let q = self.one(p + 2);
                    link!(self, p + 1, q);
                    return q;
                }
            }
            let mut q = p;
            let mut inner = RETURN_CTX;
            if k == KwAsync && !Self::ends_name(next) && !self.nl(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if k!(self, q) == Star {
                set!(self, q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if k!(self, q) == Ident && q == p && !Self::ends_name(k!(self, q + 1)) {
                if self.is_word(q, b"get") {
                    set!(self, q, GET);
                    q += 1;
                } else if self.is_word(q, b"set") {
                    set!(self, q, SET);
                    q += 1;
                }
            }
            let k = k!(self, q);
            let plain = q == p;
            if k == LBracket {
                q = self.computed_key(q);
            } else if is!(k, KEYISH) {
                set!(self, q, KEY);
                q += 1;
            } else {
                return self.fail(q);
            }
            if k!(self, q) == Colon {
                if !plain {
                    return self.fail(q); // `{ get a: 1 }`
                }
                set!(self, q, PROP_COLON);
                let e = self.one(q + 1);
                link!(self, q, e);
                return e;
            }
            if plain { self.params_and_body(q, inner) } else { self.method(p, q, inner) }
        }
    }

    /// `[ expression ]` as a key, returns the position after `]`.
    unsafe fn computed_key(&mut self, p: usize) -> usize {
        unsafe {
            if p < self.known {
                return self.linked(p) + 1;
            }
            set!(self, p, COMPUTED);
            let q = self.one(p + 1);
            self.close(p, q, c::RB)
        }
    }

    #[inline(always)]
    unsafe fn close(&mut self, open: usize, p: usize, class: u8) -> usize {
        unsafe {
            if unlikely(get!(self, p) != class) {
                return self.fail(p);
            }
            link!(self, open, p);
            link!(self, p, open);
            p + 1
        }
    }

    unsafe fn yield_expr(&mut self, p: usize, no_in: bool) -> usize {
        unsafe {
            let mut q = p + 1;
            if !self.nl(q) {
                let k = k!(self, q);
                if k == Star {
                    set!(self, q, YIELD_STAR);
                    q = self.value(q + 1, no_in);
                } else if !matches!(k, RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | TemplateMiddle | TemplateTail | TemplateMiddleCooked | TemplateTailCooked) {
                    q = self.value(q, no_in);
                }
            }
            link!(self, p, q);
            q
        }
    }

    unsafe fn async_expr(&mut self, p: usize, no_in: bool) -> usize {
        unsafe {
            let k1 = k!(self, p + 1);
            if k1 == Arrow {
                set!(self, p, BIND);
                return self.arrow_body(p + 1, 0, no_in) | WHOLE;
            }
            if !self.nl(p + 1) {
                if k1 == KwFunction {
                    return self.function(p + 1, p, FN_EXPR, AWAIT_CTX);
                }
                if is_name(k1, self.ctx | AWAIT_CTX) && k!(self, p + 2) == Arrow {
                    set!(self, p + 1, BIND);
                    let q = self.arrow_body(p + 2, AWAIT_CTX, no_in);
                    link!(self, p, q);
                    return q | WHOLE;
                }
                if k1 == LParen {
                    set!(self, p, c::ID);
                    set!(self, p + 1, CALL);
                    let q = self.args(p + 1);
                    if get!(self, q) == c::ARROW {
                        // `await` can be a name in arguments, but not in these parameters.
                        if self.ctx & AWAIT_CTX == 0 && self.has_await(p + 1, q) {
                            return self.fail(p);
                        }
                        self.known = q;
                        set!(self, p, ASYNC);
                        return self.arrow_params(p + 1, AWAIT_CTX, p, no_in);
                    }
                    return q;
                }
            }
            set!(self, p, c::ID);
            p + 1
        }
    }

    #[inline(never)]
    unsafe fn template(&mut self, head: usize, role: u8) -> usize {
        unsafe {
            set!(self, head, role);
            let mut part = head;
            let mut p = head;
            loop {
                p = self.seq(p + 1);
                if part != head {
                    link!(self, part, p);
                }
                match get!(self, p) {
                    c::TM => part = p,
                    c::TT => {
                        link!(self, p, head);
                        link!(self, head, p);
                        return p + 1;
                    }
                    _ => return self.fail(p),
                }
            }
        }
    }

    unsafe fn new_expr(&mut self, p: usize) -> usize {
        unsafe {
            if get!(self, p + 1) == c::DOT {
                return self.meta(p, b"target");
            }
            let c = p + 1;
            let x = get!(self, c);
            let mut q = match x {
                c::TPL | c::ID | c::STR | c::NUM | c::LIT | c::THIS => c + 1,
                c::ASYNC if k!(self, c + 1) == KwFunction && !self.nl(c + 1) => self.function(c + 1, c, FN_EXPR, AWAIT_CTX),
                c::LET | c::STATIC | c::ASYNC | c::AWAIT | c::YIELD if is_name(k!(self, c), self.ctx) => {
                    set!(self, c, c::ID);
                    c + 1
                }
                c::NEW => self.new_expr(c),
                c::LP => {
                    set!(self, c, GROUP);
                    self.group(c)
                }
                c::FN => self.function(c, c, FN_EXPR, 0),
                c::CLASS => self.class(c, CLASS_EXPR),
                c::LB => {
                    set!(self, c, ARRAY);
                    self.array(c)
                }
                c::LC => {
                    set!(self, c, OBJECT);
                    self.object(c)
                }
                c::SUPER if self.is_super_property(c) => c + 1,
                c::IMPORT => self.meta(c, b"meta"),
                c::TH => self.template(c, TPL_HEAD),
                _ => return self.fail(c),
            };
            loop {
                match get!(self, q) {
                    c::DOT => {
                        if get!(self, q + 1) != c::NAME {
                            return self.fail(q + 1);
                        }
                        q += 2;
                    }
                    c::LB => q = self.index(q),
                    c::TPL => {
                        set!(self, q, TAGGED);
                        q += 1;
                    }
                    c::TH => q = self.template(q, TAG_HEAD),
                    c::LP => {
                        set!(self, q, NEWARGS);
                        q = self.args(q);
                        break;
                    }
                    c::QDOT => return self.fail(q),
                    // `new a` is nothing to assign to.
                    c::INCDEC if !self.nl(q) => return self.fail(q),
                    _ => {
                        self.no_target(q);
                        break;
                    }
                }
            }
            link!(self, p, q);
            q
        }
    }

    /// A unary expression for code that needs one alone: prefix operators, a primary expression, its postfix chain.
    #[inline(never)]
    unsafe fn operand(&mut self, p: usize) -> usize {
        unsafe {
            let x = get!(self, p);
            let q = match x {
                c::TPL..=c::THIS => p + 1,
                c::UNOP | c::ADD => {
                    set!(self, p, UNARY);
                    let q = self.operand(p + 1);
                    if get!(self, q) == c::POW {
                        return self.fail(q);
                    }
                    link!(self, p, q);
                    return q;
                }
                c::INCDEC | c::PRIV => return self.primary(p, x, UNARY_LV, false),
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => return self.primary(p, x, UNARY_LV, false) & !WHOLE,
                c::LP => {
                    set!(self, p, GROUP);
                    self.group(p)
                }
                c::LB => {
                    set!(self, p, ARRAY);
                    self.array(p)
                }
                c::LC => {
                    set!(self, p, OBJECT);
                    self.object(p)
                }
                c::FN => self.function(p, p, FN_EXPR, 0),
                _ => {
                    let q = self.primary(p, x, UNARY_LV, false);
                    if q & WHOLE != 0 {
                        return self.fail(p);
                    }
                    q
                }
            };
            self.postfix(q)
        }
    }

    unsafe fn postfix(&mut self, mut p: usize) -> usize {
        unsafe {
            let mut chain = false;
            loop {
                match get!(self, p) {
                    c::DOT => {
                        if get!(self, p + 1) != c::NAME {
                            return self.fail(p + 1);
                        }
                        p += 2;
                    }
                    c::LP => {
                        set!(self, p, CALL);
                        p = self.args(p);
                    }
                    c::LB => p = self.index(p),
                    c::QDOT => {
                        chain = true;
                        match get!(self, p + 1) {
                            c::QNAME => p += 2,
                            c::LP | c::LB => p += 1,
                            _ => return self.fail(p + 1),
                        }
                    }
                    c::INCDEC => {
                        if self.nl(p) {
                            return p;
                        }
                        if get!(self, p - 1) != c::ID && self.target_start(p) == NONE {
                            return self.fail(p);
                        }
                        return p + 1;
                    }
                    // `a?.b` cannot be a tag
                    c::TPL | c::TH if chain => return self.fail(p),
                    c::TPL => {
                        set!(self, p, TAGGED);
                        p += 1;
                    }
                    c::TH => p = self.template(p, TAG_HEAD),
                    _ => return p,
                }
            }
        }
    }

    // ------------------------------------------------------------------------------------------ targets

    /// The left side of the `=` or `op=` at `p`, with no operator in front of it, if it does not end with a name or an index.
    #[inline(never)]
    unsafe fn target_of(&mut self, p: usize, x: u8) {
        unsafe {
            if self.err != NO {
                return;
            }
            if x == c::EQ && matches!(get!(self, p - 1), c::RB | c::RC) {
                let open = self.linked(p - 1);
                if matches!(get!(self, open), ARRAY | OBJECT) {
                    self.known = p;
                    self.target_pattern(open);
                    return;
                }
            }
            if self.target_start(p) == NONE {
                self.fail(p);
            }
        }
    }

    /// Any target behind `for (`, where all kinds of expressions can reach from `start` to `end`.
    unsafe fn for_target(&mut self, start: usize, end: usize) {
        unsafe {
            if self.err != NO {
                return;
            }
            let k = k!(self, start);
            if (k == LBracket || k == LBrace) && self.linked(start) == end - 1 {
                self.known = end;
                self.target_pattern(start);
            } else if self.target_start(end) != start {
                self.fail(start);
            }
        }
    }

    /// The operand of `++`.
    unsafe fn check_target(&mut self, start: usize, end: usize) {
        unsafe {
            if !(end == start + 1 && get!(self, start) == c::ID) && self.target_start(end) != start {
                self.fail(start);
            }
        }
    }

    /// Where the target in front of `end` starts: an identifier, a member expression, or either in parentheses. `NONE` if there is no such
    /// thing.
    #[inline(never)]
    unsafe fn target_start(&self, mut end: usize) -> usize {
        unsafe {
            if self.err != NO {
                return NONE; // behind an error the tape has links that were never written
            }
            // `((a.b))`
            let whole = end;
            while self.norm(end - 1) == CLOSE && self.norm(self.linked(end - 1)) == GROUP {
                end -= 1;
            }
            let member = match self.norm(end - 1) {
                REF => true,
                NAME => end > 2 && self.norm(end - 2) == DOT && self.norm(end - 3) != META,
                CLOSE => self.norm(self.linked(end - 1)) == INDEX,
                _ => false,
            };
            let mut start = if member { self.chain_start(end) } else { NONE };
            while end != whole && start != NONE {
                let open = self.linked(end);
                start = if open + 1 == start && !(open > 0 && self.norm(open - 1) == NEW) { open } else { NONE };
                end += 1;
            }
            start
        }
    }

    /// Where the operand starts whose chain of `.a`, `[b]`, `(c)` and templates ends in front of `end`. `NONE` if there is a `?.` in it, or a
    /// `new` that is not over yet. Reads the tree backwards.
    unsafe fn chain_start(&self, end: usize) -> usize {
        unsafe {
            let mut i = end - 1;
            let mut args = 0;
            loop {
                match self.norm(i) {
                    NAME if i > 1 && self.norm(i - 1) == DOT => i -= 2,
                    NAME => return NONE,
                    TAGGED => i -= 1,
                    CLOSE | TPL_TAIL => {
                        let open = self.linked(i);
                        match self.norm(open) {
                            INDEX | CALL | TAG_HEAD => {}
                            NEWARGS => args += 1,
                            role => {
                                i = match role {
                                    FNBODY => self.function_start(open),
                                    CLASS_BODY => self.class_start(open),
                                    _ => open,
                                };
                                break;
                            }
                        }
                        i = open - 1;
                        if self.norm(i) == QDOT {
                            return NONE;
                        }
                    }
                    _ => break,
                }
            }
            while i > 0 && self.norm(i - 1) == NEW {
                if args == 0 {
                    return NONE;
                }
                args -= 1;
                i -= 1;
            }
            i
        }
    }

    /// The first token of the function whose body opens at `open`.
    unsafe fn function_start(&self, open: usize) -> usize {
        unsafe {
            let mut i = self.linked(open - 1) - 1;
            while self.norm(i) != FN_EXPR {
                i -= 1;
            }
            if i > 0 && self.norm(i - 1) == ASYNC { i - 1 } else { i }
        }
    }

    /// The `class` whose body opens at `open`.
    unsafe fn class_start(&self, open: usize) -> usize {
        unsafe {
            let end = self.linked(open) + 1;
            let mut i = open - 1;
            while self.norm(i) != CLASS_EXPR || self.linked(i) != end {
                if matches!(self.norm(i), CLOSE | TPL_TAIL) {
                    i = self.linked(i);
                }
                i -= 1;
            }
            i
        }
    }

    /// An element of an assignment pattern; the literal around it has been read.
    unsafe fn target(&mut self, p: usize) -> usize {
        unsafe {
            let q = self.element_end(p);
            let k = k!(self, p);
            if (k == LBracket || k == LBrace) && self.linked(p) == q - 1 {
                // A pattern itself. With a default value it has been one before.
                return if matches!(get!(self, p), ARRAY_TGT | OBJECT_TGT) { q } else { self.target_pattern(p) };
            }
            if self.target_start(q) != p { self.fail(p) } else { q }
        }
    }

    /// Where the element of a literal that starts at `p` ends, or where its `=` is.
    unsafe fn element_end(&self, mut p: usize) -> usize {
        unsafe {
            loop {
                p = match k!(self, p) {
                    Eq | Comma | RBracket | RBrace => return p,
                    LParen | LBracket | LBrace | TemplateHead | TemplateHeadCooked => self.linked(p) + 1,
                    _ => p + 1,
                };
            }
        }
    }

    /// The literal at `open`, which has been read, as an assignment pattern.
    unsafe fn target_pattern(&mut self, open: usize) -> usize {
        unsafe {
            if self.err != NO {
                return self.n;
            }
            let array = k!(self, open) == LBracket;
            let closer = if array { RBracket } else { RBrace };
            let literal = get!(self, open) == OBJECT;
            set!(self, open, if array { ARRAY_TGT } else { OBJECT_TGT });
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = k!(self, p);
                if k == closer {
                    break;
                }
                if k == Ellipsis {
                    set!(self, p, REST);
                    let q = self.target(p + 1);
                    link!(self, p, q);
                    // Nothing may follow, and an object's rest is no pattern.
                    if k!(self, q) != closer || !array && matches!(get!(self, p + 1), ARRAY_TGT | OBJECT_TGT) {
                        return self.fail(q);
                    }
                    p = q;
                } else if array {
                    if k != Comma {
                        p = self.target(p);
                    }
                    p = self.default(p);
                } else {
                    let colon;
                    if k == LBracket {
                        colon = self.computed_key(p);
                    } else if k!(self, p + 1) == Colon {
                        if !is!(k, KEYISH) {
                            return self.fail(p);
                        }
                        set!(self, p, KEY);
                        colon = p + 1;
                    } else {
                        if !is_name(k, self.ctx) {
                            return self.fail(p);
                        }
                        set!(self, p, SHORT);
                        p += 1;
                        colon = 0;
                        self.covers = self.covers.wrapping_sub((literal && k!(self, p) == Eq) as u32);
                    }
                    if colon != 0 {
                        if k!(self, colon) != Colon {
                            return self.fail(colon);
                        }
                        set!(self, colon, PROP_COLON);
                        p = self.target(colon + 1);
                    }
                    p = self.default(p);
                    if colon != 0 {
                        link!(self, colon, p);
                    }
                }
                link!(self, sep, p);
                if k!(self, p) != Comma {
                    break;
                }
                set!(self, p, SEP);
                sep = p;
                p += 1;
            }
            link!(self, sep, p);
            self.close(open, p, if array { c::RB } else { c::RC })
        }
    }

    /// The `= value` that may follow an element of a pattern.
    #[inline(always)]
    unsafe fn default(&mut self, p: usize) -> usize {
        unsafe { if k!(self, p) == Eq { self.default_value(p) } else { p } }
    }
    #[inline(never)]
    unsafe fn default_value(&mut self, p: usize) -> usize {
        unsafe {
            set!(self, p, DEFAULT);
            if p < self.known {
                return self.linked(p);
            }
            let q = self.one(p + 1);
            link!(self, p, q);
            q
        }
    }

    // ------------------------------------------------------------------------------------------ bindings

    #[inline(always)]
    unsafe fn binding(&mut self, p: usize) -> usize {
        unsafe {
            if likely(get!(self, p) == c::ID) {
                set!(self, p, BIND);
                return p + 1;
            }
            self.binding_rare(p)
        }
    }

    #[inline(never)]
    unsafe fn binding_rare(&mut self, p: usize) -> usize {
        unsafe {
            let k = k!(self, p);
            if is_name(k, self.ctx) {
                set!(self, p, BIND);
                return p + 1;
            }
            match k {
                LBracket => {
                    set!(self, p, ARRAY_BIND);
                    self.binding_list(p, RBracket)
                }
                LBrace => self.object_binding(p),
                _ => self.fail(p),
            }
        }
    }

    /// `( a, b )` of a function: almost always plain names.
    #[inline(always)]
    unsafe fn params(&mut self, open: usize) -> usize {
        unsafe {
            const NAMES: [u8; 16] = [c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA];
            const OUT: [u8; 16] = [BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP];
            const AT: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
            let to = self.role.add(open + 1);
            let x = _mm_loadu_si128(to.cast());
            let fits = _mm_movemask_epi8(_mm_cmpeq_epi8(x, _mm_loadu_si128(NAMES.as_ptr().cast()))) as u32;
            let ends = _mm_movemask_epi8(_mm_cmpeq_epi8(x, _mm_set1_epi8(c::RP as i8))) as u32;
            let first = !fits & fits.wrapping_add(1);
            if likely(first & ends & 0xAAAB != 0) {
                let at = open + 1;
                let len = first.trailing_zeros();
                let inside = _mm_cmpgt_epi8(_mm_set1_epi8(len as i8), _mm_loadu_si128(AT.as_ptr().cast()));
                _mm_storeu_si128(to.cast(), _mm_blendv_epi8(x, _mm_loadu_si128(OUT.as_ptr().cast()), inside));
                let step = _mm256_add_epi32(_mm256_set1_epi32(at as i32 + 2), _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7));
                _mm256_storeu_si256(self.link.add(at).cast(), step);
                _mm256_storeu_si256(self.link.add(at + 8).cast(), _mm256_add_epi32(step, _mm256_set1_epi32(8)));
                let q = at + len as usize;
                link!(self, open, q);
                link!(self, q, open);
                return q + 1;
            }
            self.binding_list(open, RParen)
        }
    }

    /// Elements of an array pattern or a parameter list, holes allowed in the former.
    #[inline(never)]
    unsafe fn binding_list(&mut self, open: usize, closer: u8) -> usize {
        unsafe {
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = k!(self, p);
                if k == closer {
                    break;
                }
                if k == Comma {
                    if closer != RBracket {
                        return self.fail(p);
                    }
                } else if k == Ellipsis {
                    set!(self, p, REST);
                    let q = self.binding(p + 1);
                    link!(self, p, q);
                    p = q;
                    // It is the last one: no default, no comma.
                    if k!(self, p) != closer {
                        return self.fail(p);
                    }
                } else {
                    p = self.binding(p);
                    p = self.default(p);
                }
                link!(self, sep, p);
                if k!(self, p) != Comma {
                    break;
                }
                set!(self, p, SEP);
                sep = p;
                p += 1;
            }
            link!(self, sep, p);
            self.close(open, p, if closer == RParen { c::RP } else { c::RB })
        }
    }

    #[inline(never)]
    unsafe fn object_binding(&mut self, open: usize) -> usize {
        unsafe {
            let literal = open < self.known && get!(self, open) == OBJECT;
            set!(self, open, OBJECT_BIND);
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = k!(self, p);
                if k == RBrace {
                    break;
                }
                if k == Ellipsis {
                    // A name, and the last one.
                    if !is_name(k!(self, p + 1), self.ctx) || k!(self, p + 2) != RBrace {
                        return self.fail(p + 1);
                    }
                    set!(self, p, REST);
                    set!(self, p + 1, BIND);
                    link!(self, p, p + 2);
                    p += 2;
                } else {
                    let colon;
                    if k == LBracket {
                        colon = self.computed_key(p);
                    } else if k!(self, p + 1) != Colon {
                        if !is_name(k, self.ctx) {
                            return self.fail(p);
                        }
                        set!(self, p, SHORT_BIND);
                        p += 1;
                        colon = 0;
                        self.covers = self.covers.wrapping_sub((literal && k!(self, p) == Eq) as u32);
                    } else {
                        if !is!(k, KEYISH) {
                            return self.fail(p);
                        }
                        set!(self, p, KEY);
                        colon = p + 1;
                    }
                    if colon != 0 {
                        if k!(self, colon) != Colon {
                            return self.fail(colon);
                        }
                        set!(self, colon, PROP_COLON);
                        p = self.binding(colon + 1);
                    }
                    p = self.default(p);
                    if colon != 0 {
                        link!(self, colon, p);
                    }
                }
                link!(self, sep, p);
                if k!(self, p) != Comma {
                    break;
                }
                set!(self, p, SEP);
                sep = p;
                p += 1;
            }
            link!(self, sep, p);
            self.close(open, p, c::RC)
        }
    }

    // ------------------------------------------------------------------------------------------ statements, the rest

    #[inline(always)]
    unsafe fn semicolon(&mut self, p: usize) -> usize {
        unsafe {
            let x = get!(self, p);
            if likely(x == c::SEMI) {
                return p + 1;
            }
            if x == c::RC || x == c::EOF || self.nl(p) {
                return p;
            }
            self.fail(p)
        }
    }

    #[inline(always)]
    unsafe fn block(&mut self, open: usize, role: u8) -> usize {
        unsafe {
            set!(self, open, role);
            self.statements(open + 1, L_BLOCK, open)
        }
    }

    /// Every statement that has no step of its own. What holds it is on `top`.
    #[inline(never)]
    unsafe fn stmt_rare(&mut self, p: usize, x: u8) -> usize {
        unsafe {
            let level = lv!(self.top);
            match x {
                c::SEMI => {
                    set!(self, p, EMPTY);
                    p + 1
                }
                c::LET => {
                    set!(self, p, c::ID);
                    self.ident_stmt(p)
                }
                c::DO => {
                    let q = self.statements(p + 1, STOP, self.n + 60);
                    if get!(self, q) != c::WHILE {
                        return self.fail(q);
                    }
                    set!(self, q, DO_WHILE);
                    let mut e = self.head(q + 1);
                    if get!(self, e) == c::SEMI {
                        e += 1;
                    }
                    link!(self, q, e);
                    link!(self, p, e);
                    e
                }
                c::BREAK | c::CONTINUE => {
                    let mut q = p + 1;
                    if is_name(k!(self, q), self.ctx) && !self.nl(q) {
                        set!(self, q, LABEL);
                        q += 1;
                    }
                    let q = self.semicolon(q);
                    link!(self, p, q);
                    q
                }
                c::TRY => self.try_stmt(p),
                c::SWITCH => self.switch_stmt(p),
                c::DEBUGGER => {
                    let q = self.semicolon(p + 1);
                    link!(self, p, q);
                    q
                }
                c::CLASS => {
                    if is_body(level) {
                        return self.fail(p);
                    }
                    self.class(p, CLASS_DECL)
                }
                c::ASYNC => {
                    if k!(self, p + 1) == KwFunction && !self.nl(p + 1) {
                        if is_body(level) {
                            return self.fail(p);
                        }
                        return self.function(p + 1, p, FN_DECL, AWAIT_CTX);
                    }
                    self.ident_stmt(p)
                }
                c::IMPORT => {
                    let k = k!(self, p + 1);
                    if k == LParen || k == Dot {
                        return EXPRESSION;
                    }
                    if level != L_PROGRAM || !self.module {
                        return self.fail(p);
                    }
                    self.import(p)
                }
                c::EXPORT => {
                    if level != L_PROGRAM || !self.module {
                        return self.fail(p);
                    }
                    self.export(p)
                }
                c::YIELD | c::AWAIT | c::STATIC => self.ident_stmt(p),
                _ => EXPRESSION,
            }
        }
    }

    /// A keyword used as a name starts a statement.
    unsafe fn ident_stmt(&mut self, p: usize) -> usize {
        unsafe {
            if k!(self, p + 1) == Colon {
                if !is_name(k!(self, p), self.ctx) {
                    return self.fail(p);
                }
                set!(self, p, c::ID);
                return LABELED;
            }
            EXPRESSION
        }
    }

    /// `( expression )`, returns the position after `)`.
    unsafe fn head(&mut self, p: usize) -> usize {
        unsafe {
            if unlikely(get!(self, p) != c::LP) {
                return self.fail(p);
            }
            set!(self, p, HEAD);
            self.group(p)
        }
    }

    /// `var a = 1, {b} = c` in the head of a `for`: everything up to the terminator, which the caller handles.
    #[inline(always)]
    unsafe fn var_decl(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            let mut sep = p;
            loop {
                let start = q;
                q = self.binding(q);
                if get!(self, q) == c::EQ {
                    set!(self, q, INIT);
                    let e = self.value(q + 1, true);
                    link!(self, q, e);
                    q = e;
                } else if q != start + 1 && (sep != p || !matches!(k!(self, q), KwOf | KwIn)) {
                    // A pattern without a value stands only in the head of a for-in or for-of loop.
                    return self.fail(q);
                }
                link!(self, sep, q);
                if get!(self, q) != c::COMMA {
                    return q;
                }
                set!(self, q, DSEP);
                sep = q;
                q += 1;
            }
        }
    }

    /// `for ( ... )`; returns the position after `)`.
    #[inline(never)]
    unsafe fn for_head(&mut self, p: usize) -> usize {
        unsafe {
            let mut open = p + 1;
            let wait = get!(self, open) == c::AWAIT;
            if wait {
                if self.ctx & AWAIT_CTX == 0 {
                    return self.fail(open);
                }
                set!(self, open, FOR_AWAIT);
                open += 1;
            }
            if get!(self, open) != c::LP {
                return self.fail(open);
            }
            set!(self, open, FOR_HEAD);
            let mut q = open + 1;
            let k = k!(self, q);
            let mut iter = false;
            if k == Semi {
            } else if k == KwVar || k == KwConst || (k == KwLet && {
                let n = k!(self, q + 1);
                (is!(n, IDENTISH) && n != KwOf) || n == LBrace || n == LBracket || (n == KwOf && k!(self, q + 2) != RParen)
            }) {
                let d = q;
                set!(self, d, VAR);
                q = self.var_decl(q);
                link!(self, d, q);
                iter = matches!(k!(self, q), KwOf | KwIn);
                if iter && !self.one_binding(d, q) {
                    return self.fail(q);
                }
            } else {
                let start = q;
                q = self.expression(q, tab!(T_SEQ_NO_IN));
                let k = k!(self, q);
                if k == KwOf || k == KwIn {
                    iter = true;
                    // `for (let.a of b)` and `for (async of b)` are excluded, they look too much like others.
                    let first = k!(self, start);
                    if k == KwOf && (first == KwLet || first == KwAsync && q == start + 1 && !wait) {
                        return self.fail(start);
                    }
                    self.for_target(start, q);
                }
            }
            if wait && k!(self, q) != KwOf {
                return self.fail(q);
            }
            if iter {
                let of = k!(self, q) == KwOf;
                set!(self, q, if of { FOR_OF } else { FOR_IN });
                let e = if of { self.one(q + 1) } else { self.seq(q + 1) };
                link!(self, q, e);
                q = e;
            } else {
                if get!(self, q) != c::SEMI {
                    return self.fail(q);
                }
                set!(self, q, FOR_SEMI);
                q += 1;
                if get!(self, q) != c::SEMI {
                    q = self.seq(q);
                }
                if get!(self, q) != c::SEMI {
                    return self.fail(q);
                }
                set!(self, q, FOR_SEMI);
                q += 1;
                if get!(self, q) != c::RP {
                    q = self.seq(q);
                }
            }
            self.close(open, q, c::RP)
        }
    }

    /// Whether the declaration at `d` in front of `of` or `in` at `q` is one binding without a value. Annex B adds `for (var a = 1 in b)`.
    unsafe fn one_binding(&self, d: usize, q: usize) -> bool {
        unsafe {
            if self.err != NO {
                return false;
            }
            let e = if matches!(k!(self, d + 1), LBracket | LBrace) { self.linked(d + 1) + 1 } else { d + 2 };
            e == q || e == d + 2 && k!(self, d) == KwVar && k!(self, q) == KwIn && k!(self, e) == Eq && self.linked(e) == q
        }
    }

    unsafe fn try_stmt(&mut self, p: usize) -> usize {
        unsafe {
            if get!(self, p + 1) != c::LC {
                return self.fail(p + 1);
            }
            let mut q = self.block(p + 1, BLOCK);
            let mut ok = false;
            if get!(self, q) == c::CATCH {
                let head = q;
                q += 1;
                if get!(self, q) == c::LP {
                    set!(self, q, CATCH_HEAD);
                    let e = self.binding(q + 1);
                    q = self.close(q, e, c::RP);
                }
                if get!(self, q) != c::LC {
                    return self.fail(q);
                }
                q = self.block(q, BLOCK);
                link!(self, head, q);
                ok = true;
            }
            if get!(self, q) == c::FINALLY {
                let f = q;
                if get!(self, q + 1) != c::LC {
                    return self.fail(q + 1);
                }
                q = self.block(q + 1, BLOCK);
                link!(self, f, q);
                ok = true;
            }
            if !ok {
                return self.fail(q);
            }
            link!(self, p, q);
            q
        }
    }

    unsafe fn switch_stmt(&mut self, p: usize) -> usize {
        unsafe {
            let open = self.head(p + 1);
            if get!(self, open) != c::LC {
                return self.fail(open);
            }
            set!(self, open, SWITCH_BODY);
            let mut default = false;
            let mut q = open + 1;
            loop {
                let clause = q;
                match get!(self, q) {
                    c::CASE => q = self.seq(q + 1),
                    c::DEFAULT if default => return self.fail(q),
                    c::DEFAULT => {
                        default = true;
                        q += 1;
                    }
                    _ => break,
                }
                if get!(self, q) != c::COLON {
                    return self.fail(q);
                }
                set!(self, q, CASE_COLON);
                q += 1;
                q = self.statements(q, L_CLAUSE, self.n + 60);
                link!(self, clause, q);
            }
            let q = self.close(open, q, c::RC);
            link!(self, p, q);
            q
        }
    }

    /// `p` is the `function` keyword, `anchor` the first token of the node.
    #[inline(never)]
    unsafe fn function(&mut self, p: usize, anchor: usize, role: u8, asy: u32) -> usize {
        unsafe {
            set!(self, p, role);
            let mut q = p + 1;
            let mut inner = RETURN_CTX | asy;
            if k!(self, q) == Star {
                set!(self, q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            // The name of a declaration belongs to the code around it, that of an expression to the function.
            if is_name(k!(self, q), if role == FN_DECL { self.ctx } else { inner }) {
                set!(self, q, BIND);
                q += 1;
            } else if role == FN_DECL && !self.is_default_export(anchor) {
                return self.fail(q);
            }
            let q = self.params_and_body(q, inner);
            link!(self, p, q);
            link!(self, anchor, q);
            q
        }
    }
    /// `export default` is in front of `p`: the declaration there needs no name.
    unsafe fn is_default_export(&self, p: usize) -> bool {
        unsafe { p > 0 && get!(self, p - 1) == EXPORT_DEFAULT }
    }

    /// Parameters and body of a method whose first modifier is `first`.
    #[inline(never)]
    unsafe fn method(&mut self, first: usize, open: usize, inner: u32) -> usize {
        unsafe {
            match get!(self, first) {
                GET if k!(self, open + 1) != RParen => self.fail(open + 1),
                SET if k!(self, open) == LParen => {
                    // Exactly one parameter and no rest. The comma behind it is not in the grammar, but V8, acorn and oxc take it.
                    set!(self, open, PARAMS);
                    let old = self.ctx;
                    self.ctx = inner;
                    let q = self.binding(open + 1);
                    let mut q = self.default(q);
                    if k!(self, q) == Comma {
                        set!(self, q, SEP);
                        q += 1;
                        link!(self, q - 1, q);
                    }
                    let q = self.close(open, q, c::RP);
                    if k!(self, q) != LBrace {
                        return self.fail(q);
                    }
                    let q = self.block(q, FNBODY);
                    self.ctx = old;
                    q
                }
                _ => self.params_and_body(open, inner),
            }
        }
    }

    #[inline(always)]
    unsafe fn params_and_body(&mut self, open: usize, inner: u32) -> usize {
        unsafe {
            if unlikely(get!(self, open) != c::LP) {
                return self.fail(open);
            }
            set!(self, open, PARAMS);
            let old = self.ctx;
            self.ctx = inner;
            let q = self.params(open);
            if unlikely(get!(self, q) != c::LC) {
                return self.fail(q);
            }
            let q = self.block(q, FNBODY);
            self.ctx = old;
            q
        }
    }

    #[inline(never)]
    unsafe fn class(&mut self, p: usize, role: u8) -> usize {
        unsafe {
            set!(self, p, role);
            let mut q = p + 1;
            let x = get!(self, q);
            if x != c::LC && x != c::EXTENDS {
                if !is_name(k!(self, q), self.ctx) {
                    return self.fail(q);
                }
                set!(self, q, BIND);
                q += 1;
            } else if role == CLASS_DECL && !self.is_default_export(p) {
                return self.fail(q);
            }
            if get!(self, q) == c::EXTENDS {
                let e = self.operand(q + 1);
                // Neither `-a`, `await a` nor `a++`: the grammar has a LeftHandSideExpression here.
                if matches!(get!(self, q + 1), UNARY | PREFIX | AWAIT) || get!(self, e - 1) == POSTFIX {
                    return self.fail(q + 1);
                }
                link!(self, q, e);
                q = e;
            }
            if get!(self, q) != c::LC {
                return self.fail(q);
            }
            let open = q;
            set!(self, open, CLASS_BODY);
            q += 1;
            loop {
                let x = get!(self, q);
                if x == c::RC {
                    break;
                }
                if x == c::SEMI {
                    set!(self, q, EMPTY);
                    q += 1;
                    continue;
                }
                if x == c::EOF {
                    return self.fail(q);
                }
                q = self.member(q);
            }
            let q = self.close(open, q, c::RC);
            link!(self, p, q);
            q
        }
    }

    /// Whether the token after a would-be modifier shows it is the member's own name instead.
    fn ends_name(k: u8) -> bool {
        matches!(k, LParen | Eq | Semi | RBrace | Comma | Colon | Eof)
    }

    unsafe fn member(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p;
            let mut inner = RETURN_CTX;
            if k!(self, q) == KwStatic && !Self::ends_name(k!(self, q + 1)) {
                if k!(self, q + 1) == LBrace {
                    let old = self.ctx;
                    // `await` is no name here, although nothing can be awaited either.
                    self.ctx = AWAIT_CTX;
                    let e = self.block(q + 1, STATIC_BLOCK);
                    self.ctx = old;
                    link!(self, q, e);
                    return e;
                }
                q += 1;
            }
            let first = q;
            if k!(self, q) == KwAsync && !Self::ends_name(k!(self, q + 1)) && !self.nl(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if k!(self, q) == Star {
                set!(self, q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if k!(self, q) == Ident && q == first && !Self::ends_name(k!(self, q + 1)) {
                if self.is_word(q, b"get") && k!(self, q + 1) != Star {
                    set!(self, q, GET);
                    q += 1;
                } else if self.is_word(q, b"set") && k!(self, q + 1) != Star {
                    set!(self, q, SET);
                    q += 1;
                }
            }
            let k = k!(self, q);
            let plain = q == first;
            if k == LBracket {
                q = self.computed_key(q);
            } else if is!(k, KEYISH) || k == PrivateIdent || k == PrivateIdentEscaped {
                set!(self, q, KEY);
                q += 1;
            } else {
                return self.fail(q);
            }
            if get!(self, q) == c::LP {
                return if plain { self.params_and_body(q, inner) } else { self.method(first, q, inner) };
            }
            // `get a;`, `async a = 1`, `*a;`: a field has no modifier but `static`.
            if !plain {
                return self.fail(q);
            }
            if get!(self, q) == c::EQ {
                set!(self, q, FIELD);
                let old = self.ctx;
                self.ctx = 0;
                let e = self.one(q + 1);
                self.ctx = old;
                link!(self, q, e);
                q = e;
            }
            self.semicolon(q)
        }
    }

    // ------------------------------------------------------------------------------------------ modules

    /// The name of an import or export as the other module knows it.
    fn is_module_name(k: u8) -> bool {
        IS[k as usize] & NAMEISH != 0 || k == String || k == StringCooked
    }

    unsafe fn specifiers(&mut self, open: usize, role: u8) -> usize {
        unsafe {
            set!(self, open, role);
            let import = role == IMPORT_SPECS;
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = k!(self, p);
                if k == RBrace {
                    break;
                }
                if !Self::is_module_name(k) {
                    return self.fail(p);
                }
                let k2 = k!(self, p + 2);
                // What an import makes known is a name, what an export makes known can be any word or a string.
                if k!(self, p + 1) == KwAs && k2 != Comma && k2 != RBrace {
                    if !(if import { is_name(k2, self.ctx) } else { Self::is_module_name(k2) }) {
                        return self.fail(p + 2);
                    }
                    set!(self, p, if import { IMPORTED } else { REF });
                    set!(self, p + 1, AS);
                    set!(self, p + 2, if import { BIND } else { EXPORTED });
                    p += 3;
                } else {
                    if import && !is_name(k, self.ctx) {
                        return self.fail(p);
                    }
                    set!(self, p, if import { SHORT_BIND } else { SHORT });
                    p += 1;
                }
                link!(self, sep, p);
                if k!(self, p) != Comma {
                    break;
                }
                sep = p;
                p += 1;
            }
            link!(self, sep, p);
            self.close(open, p, c::RC)
        }
    }

    /// `"module" with { type: "json" };` after `from` or a bare `import`.
    unsafe fn source(&mut self, p: usize) -> usize {
        unsafe {
            let k = k!(self, p);
            if k != String && k != StringCooked {
                return self.fail(p);
            }
            set!(self, p, SOURCE);
            let mut p = p + 1;
            if k!(self, p) == KwWith && k!(self, p + 1) == LBrace {
                let with = p;
                let open = p + 1;
                set!(self, open, ATTRS);
                let mut q = open + 1;
                let mut sep = open;
                loop {
                    if k!(self, q) == RBrace {
                        break;
                    }
                    if !Self::is_module_name(k!(self, q)) || k!(self, q + 1) != Colon || !matches!(k!(self, q + 2), String | StringCooked) {
                        return self.fail(q);
                    }
                    set!(self, q, KEY);
                    set!(self, q + 1, PROP_COLON);
                    set!(self, q + 2, LIT);
                    q += 3;
                    link!(self, q - 2, q);
                    link!(self, sep, q);
                    if k!(self, q) != Comma {
                        break;
                    }
                    sep = q;
                    q += 1;
                }
                link!(self, sep, q);
                p = self.close(open, q, c::RC);
                link!(self, with, p);
            }
            self.semicolon(p)
        }
    }

    unsafe fn import(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            let k = k!(self, q);
            if k != String && k != StringCooked {
                // Whether `*` or `{` comes next: at the start or behind the comma after the default import.
                let mut more = true;
                if is_name(k, self.ctx) && !(k == KwFrom && matches!(k!(self, q + 1), String | StringCooked)) {
                    set!(self, q, BIND);
                    q += 1;
                    more = k!(self, q) == Comma;
                    if more {
                        link!(self, q, q + 1);
                        q += 1;
                    }
                }
                if more {
                    match k!(self, q) {
                        Star => {
                            set!(self, q, STAR);
                            if k!(self, q + 1) != KwAs || !is_name(k!(self, q + 2), self.ctx) {
                                return self.fail(q + 1);
                            }
                            set!(self, q + 1, AS);
                            set!(self, q + 2, BIND);
                            q += 3;
                        }
                        LBrace => q = self.specifiers(q, IMPORT_SPECS),
                        _ => return self.fail(q),
                    }
                }
                if k!(self, q) != KwFrom {
                    return self.fail(q);
                }
                set!(self, q, FROM);
                q += 1;
            }
            let e = self.source(q);
            link!(self, p, e);
            e
        }
    }

    unsafe fn export(&mut self, p: usize) -> usize {
        unsafe {
            let q = p + 1;
            let next = k!(self, q + 1);
            let e = match k!(self, q) {
                KwDefault => {
                    set!(self, q, EXPORT_DEFAULT);
                    let d = q + 1;
                    match k!(self, d) {
                        KwFunction => self.function(d, d, FN_DECL, 0),
                        KwAsync if k!(self, d + 1) == KwFunction && !self.nl(d + 1) => self.function(d + 1, d, FN_DECL, AWAIT_CTX),
                        KwClass => self.class(d, CLASS_DECL),
                        _ => {
                            let e = self.one(d);
                            self.semicolon(e)
                        }
                    }
                }
                LBrace => {
                    let e = self.specifiers(q, EXPORT_SPECS);
                    if k!(self, e) == KwFrom {
                        set!(self, e, FROM);
                        self.source(e + 1)
                    } else {
                        // Without `from` the first names are variables of this module.
                        for i in q + 1..e {
                            if matches!(get!(self, i), REF | SHORT) && !is_name(k!(self, i), self.ctx) {
                                return self.fail(i);
                            }
                        }
                        self.semicolon(e)
                    }
                }
                Star => {
                    set!(self, q, STAR);
                    let mut e = q + 1;
                    if k!(self, e) == KwAs {
                        if !Self::is_module_name(k!(self, e + 1)) {
                            return self.fail(e + 1);
                        }
                        set!(self, e, AS);
                        set!(self, e + 1, EXPORTED);
                        e += 2;
                    }
                    if k!(self, e) != KwFrom {
                        return self.fail(e);
                    }
                    set!(self, e, FROM);
                    self.source(e + 1)
                }
                KwVar | KwConst | KwFunction | KwClass => self.statements(q, STOP_FREE, self.n + 60),
                // Declarations only, not the variables `let` and `async`.
                KwLet if is!(next, IDENTISH) || matches!(next, LBracket | LBrace) => self.statements(q, STOP_FREE, self.n + 60),
                KwAsync if next == KwFunction && !self.nl(q + 1) => self.statements(q, STOP_FREE, self.n + 60),
                _ => return self.fail(q),
            };
            link!(self, p, e);
            e
        }
    }
}
