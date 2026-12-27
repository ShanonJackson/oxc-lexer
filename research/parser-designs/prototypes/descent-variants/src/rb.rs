//! Recursive descent, fourth generation: `ra`, but a jump may decide about two events at once.
//!
//! * One first pass in SIMD says for each token which event follows if it starts a simple operand (`a`, `1`, `this`, `a.b.c`) and how far
//!   that is. Operands are never visited, only the tokens around them, the *events*. Token kinds are used as they come from the lexer.
//! * The code of a frequent event (`{ ( ) ] ; , =`) also says what the next one is, if no more than one token lies between them.
//! * Every place in the grammar has a table: what to do about the next event, by its code. The table of the current place is the
//!   "return address": a step ends with a jump through it (`become`, a guaranteed tail call), so no step asks where it is. For frequent
//!   pairs the table names a copy of the step that goes on to the second one directly: one decision instead of two.
//! * Every step knows the positions of the next two events when it starts, and what will be done about them if the place stays the same, so
//!   a jump that the processor guessed wrong is found out early.
//! * All state lives in registers; whatever is rare is in a function of its own and costs the frequent steps nothing.
//! * Blocks and functions are entries on the explicit stack. Only rare constructs still call each other.
//!
//! Needs the unstable features `explicit_tail_calls` and `rust_preserve_none_cc`.
use crate::kinds::*;
use crate::roles::*;
use crate::simd::{V, add, and, andnot, eq, gt, ld, or, sel, sub, sv, zero};
use crate::tape::{Out, Tape};
use core::arch::x86_64::*;
use oxc_span::Span;

pub const YIELD_CTX: u32 = 2;
pub const AWAIT_CTX: u32 = 4;

/// Token classes, as the rare functions see them (`get!`). The order serves range checks: everything
/// from `CASE` to `TM` ends an expression, `OROR` to `MUL` are infix operators by ascending precedence, `TPL` to `THIS` are
/// complete operands.
pub mod c {
    macro_rules! consts { ($($n:ident = $v:expr),+ $(,)?) => { $(pub const $n: u8 = $v;)+ } }
    consts! {
        LC = 2, TH = 3, CASE = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, SEMI = 11, TM = 12,
        EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, OROR = 19, ANDAND = 20, BOR = 21, XOR = 22, BAND = 23, EQL = 24, REL = 25,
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
        OptionalChain => QDOT, Nullish | PipePipe => OROR, Arrow => ARROW, Lt | Le | Gt | Ge | KwInstanceof | KwIn => REL,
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

/// Role bytes: a token keeps its kind unless the parser gave it another meaning; those have numbers that no kind has.
const fn is_kind(b: u8) -> bool {
    b < 90 || (b >= KwBreak && b <= 173) || b == KwUsing
}
/// A name behind `.`, and one behind `?.`, which cannot be assigned to
const DOT_NAME: u8 = 255;
const QDOT_NAME: u8 = 254;
/// The byte for a class or role, and the class or role for a byte.
const CODES: ([u8; 256], [u8; 256]) = {
    let (mut enc, mut old) = ([0u8; 256], RC);
    let mut k = 255;
    while k > 0 {
        k -= 1;
        if is_kind(k) && RC[k as usize] != c::ERR {
            enc[RC[k as usize] as usize] = k;
        }
    }
    enc[c::NAME as usize] = DOT_NAME;
    enc[NAME as usize] = DOT_NAME;
    enc[c::QNAME as usize] = QDOT_NAME;
    old[DOT_NAME as usize] = c::NAME;
    old[QDOT_NAME as usize] = c::QNAME;
    let mut next = 90;
    let mut r = LABEL;
    while r <= CLASS_EXPR {
        if !matches!(r, c::CM | c::COLON | c::LP | c::LB | c::QNAME | c::DEFAULT) {
            while is_kind(next) {
                next += 1;
            }
            enc[r as usize] = next;
            old[next as usize] = r;
            next += 1;
        }
        r += 1;
    }
    assert!(next < QDOT_NAME);
    (enc, old)
};
static ENC: [u8; 256] = CODES.0;
static OLD: [u8; 256] = CODES.1;
/// What a role byte of this parser means.
pub static ROLE: [u8; 256] = {
    let mut t = OLD;
    let mut i = 0;
    while i < 256 {
        t[i] = NORM[OLD[i] as usize];
        i += 1;
    }
    t
};
const fn e(role: u8) -> u8 {
    CODES.0[role as usize]
}

const NO: u32 = u32::MAX;
/// Set in a position: a complete assignment expression ends there, no operator can follow.
const WHOLE: usize = 1 << 63;

/// Answer of `stmt_rare`: it is an expression.
const EXPRESSION: usize = usize::MAX;

pub struct Rb {
    role: *mut u8,
    link: *mut u32,
    /// For each token the code of the event behind the simple operand that it starts, or its own and `SELF`; and the length of the operand
    /// above that.
    info: *const u16,
    k: *const u8,
    spans: *const Span,
    src: *const u8,
    n: usize,
    err: u32,
    /// Position of a `{ a = 1 }` that is only legal if a pattern claims it.
    cover: u32,
    ctx: u32,
    /// The last waiting entry, for functions that start the engine again.
    top: *mut u64,
    pending: Vec<u64>,
    lanes: Vec<u16>,
    #[cfg(feature = "trace")]
    pub trace: Vec<usize>,
}
impl Default for Rb {
    fn default() -> Self {
        use std::ptr::{null, null_mut};
        tables();
        Self {
            role: null_mut(),
            link: null_mut(),
            info: null(),
            k: null(),
            spans: null(),
            src: null(),
            n: 0,
            err: NO,
            cover: NO,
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
macro_rules! get { ($s:expr, $i:expr) => { *OLD.as_ptr().add(*$s.role.add($i) as usize) }; }
macro_rules! set { ($s:expr, $i:expr, $r:expr) => { *$s.role.add($i) = *ENC.as_ptr().add($r as usize) }; }
macro_rules! link { ($s:expr, $i:expr, $e:expr) => { *$s.link.add($i) = $e as u32 }; }
macro_rules! is { ($k:expr, $w:expr) => { *IS.as_ptr().add($k as usize) & $w != 0 }; }
/// Position and level of a waiting entry.
macro_rules! pos { ($t:expr) => { *($t).cast::<u32>() as usize }; }
macro_rules! lv { ($t:expr) => { *($t).cast::<u32>().add(1) }; }

impl Rb {
    pub fn reserve(&mut self, n: usize) {
        if self.pending.len() < 4 * n + 64 {
            // At most four entries per token
            self.pending = vec![0; 4 * n + 64];
            self.lanes = vec![0; n + 270];
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        assert!(out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        self.reserve(t.n);
        self.role = out.role.as_mut_ptr();
        self.link = out.link.as_mut_ptr();
        self.info = self.lanes[12..].as_ptr();
        self.k = t.padded_kinds();
        self.spans = t.spans.as_ptr();
        self.src = t.src.as_ptr();
        self.n = t.n;
        new_salt();
        self.err = NO;
        self.cover = NO;
        self.ctx = if t.module { AWAIT_CTX } else { 0 };
        // Links written for nobody go to a slot behind the last token.
        self.pending[..8].fill(t.n as u64 + 60);
        // SAFETY: all lanes were checked to be long enough; the lanes end in `EOF`, which every loop stops at.
        unsafe {
            self.top = self.pending.as_mut_ptr().add(7);
            Self::lanes(self.k, self.role, self.lanes.as_mut_ptr().add(12), self.n);
            self.statements(0, L_PROGRAM, self.n + 60);
            if self.cover != NO {
                let c = self.cover as usize;
                self.fail(c);
            }
        }
        if self.err != NO { Err(self.err as usize) } else { Ok(()) }
    }

    /// The first pass alone, for measuring.
    pub fn first_pass(&mut self, t: &Tape, out: &mut Out) {
        self.reserve(t.n);
        unsafe { Self::lanes(t.padded_kinds(), out.role.as_mut_ptr(), self.lanes.as_mut_ptr().add(12), t.n) };
    }

    /// Role bytes, names behind a dot recognised, and for every token which event follows if it starts a simple operand.
    #[inline(never)]
    unsafe fn lanes(k: *const u8, role: *mut u8, info: *mut u16, n: usize) {
        unsafe {
            let b = crate::simd::b;
            // The first `n` tokens of the next block in front of those of this one
            let join = |x: V, y: V| _mm256_permute2x128_si256::<0x21>(x, y);
            // What the next event is, for a token that an operand is due behind
            let next = |x: &Raw, y: &Raw| or(x.here, and(x.leaf, _mm256_alignr_epi8::<1>(join(x.behind, y.behind), x.behind)));
            // The code of each token as an event
            let code = |x: &Raw, next0: V, next1: V| {
                let y = _mm256_alignr_epi8::<1>(join(next0, next1), next0);
                _mm256_max_epu8(x.role, and(x.row, or(y, b(0xF0))))
            };
            let read = |i: usize| Self::raw(k.add(if i < n + 96 { i } else { n + 96 }));
            let (mut r0, mut r1, mut r2) = (read(0), read(32), read(64));
            let mut n1 = next(&r1, &r2);
            let mut c0 = code(&r0, next(&r0, &r1), n1);
            let mut i = 0;
            while i < n + 8 {
                let r3 = read(i + 96);
                let n2 = next(&r2, &r3);
                let c1 = code(&r1, n1, n2);
                sv(role.add(i), r0.role);

                let far = join(r0.role, r1.role);
                let one = eq(_mm256_alignr_epi8::<2>(far, r0.role), b(DOT_NAME));
                let two = and(one, eq(_mm256_alignr_epi8::<4>(far, r0.role), b(DOT_NAME)));
                let far = join(c0, c1);
                let after = sel(sel(_mm256_alignr_epi8::<1>(far, c0), _mm256_alignr_epi8::<3>(far, c0), one), _mm256_alignr_epi8::<5>(far, c0), two);
                let act = sel(c0, after, r0.leaf);
                // From the token in front of the operand to the event behind it: 2, 4 or 6; or 1 without an operand, the bit for `SELF`
                let hops = add(one, two);
                let len = sub(b(2), add(hops, hops));
                let high = sub(and(r0.leaf, len), eq(r0.leaf, zero()));
                let (lo, hi) = (_mm256_unpacklo_epi8(act, high), _mm256_unpackhi_epi8(act, high));
                sv(info.add(i).cast(), _mm256_permute2x128_si256::<0x20>(lo, hi));
                sv(info.add(i + 16).cast(), _mm256_permute2x128_si256::<0x31>(lo, hi));

                (r0, r1, r2, n1, c0) = (r1, r2, r3, n2, c1);
                i += 32;
            }
            for j in 0..32 {
                *role.add(n + j) = Eof;
            }
        }
    }
    #[inline(always)]
    unsafe fn raw(k: *const u8) -> Raw {
        use crate::simd::{b, shuf};
        unsafe {
            let row = |t: &'static [u8; 16]| _mm256_broadcastsi128_si256(_mm_loadu_si128(t.as_ptr().cast()));
            let x = ld(k);
            let before = ld(k.sub(1));
            let lo = and(x, b(15));
            // Two sets of kinds, by nibbles
            let sets = and(shuf(row(&SETS_LO), lo), shuf(row(&SETS_HI), and(_mm256_srli_epi16::<4>(x), b(15))));
            let name = gt(and(sets, b(IS_NAME)), zero());
            let (dot, qdot) = (eq(before, b(Dot)), eq(before, b(OptionalChain)));
            let named = and(or(dot, qdot), name);
            // 255 behind `.`, 254 behind `?.`
            let role = add(or(x, named), and(qdot, name));
            let leaf = or(gt(and(sets, b(IS_LEAF)), zero()), named);
            // Kinds 32..48 have a place in the tables, `=` is mixed in
            let at = _mm256_adds_epu8(sub(x, b(LBrace)), b(0x70));
            let is = eq(x, b(Eq));
            let keyword = and(eq(shuf(row(&KEYWORDS), lo), x), shuf(row(&KEYWORD_CODES), lo));
            Raw {
                role,
                leaf,
                row: or(shuf(row(&ROWS), at), and(is, b(0xFF))),
                behind: or(shuf(row(&BEHIND), at), and(is, b(X_EQ))),
                here: or(or(shuf(row(&HERE), at), and(is, b(RETURN_))), keyword),
            }
        }
    }
    /// Classes again for tokens that are read a second time.
    #[inline(never)]
    unsafe fn again(&mut self, from: usize, to: usize) {
        unsafe {
            for i in from..to {
                let mut v = k!(self, i);
                let before = *self.k.add(i).sub(1);
                if (before == Dot || before == OptionalChain) && (is!(k!(self, i), NAMEISH) || matches!(k!(self, i), PrivateIdent | PrivateIdentEscaped)) {
                    v = if before == Dot { DOT_NAME } else { QDOT_NAME };
                }
                *self.role.add(i) = v;
            }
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

    unsafe fn is_text(&self, i: usize, t: &[u8; 3]) -> bool {
        unsafe {
            let s = &*self.spans.add(i);
            let p = self.src.add(s.start as usize);
            s.end - s.start == 3 && *p == t[0] && *p.add(1) == t[1] && *p.add(2) == t[2]
        }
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
    tab: *const E,
    up: *const E,
    /// The event behind `q`, and what to do about it in this place
    q2: usize,
    h2: F,
}
impl St {
    /// Everything else, for the rare steps: the pointer lies in front of `info`, together with `role` and `link`. The ABI has twelve
    /// registers for arguments, and the jump needs one of them.
    #[inline(always)]
    unsafe fn s(&self) -> *mut Rb {
        unsafe { *self.info.cast::<*mut Rb>().sub(1) }
    }
}
/// One step of the parser. Steps do not return, they jump to the next one.
type Step = unsafe extern "rust-preserve-none" fn(*const u16, usize, usize, usize, F, usize, F, *mut u64, *mut u64, *const E, *const E) -> usize;
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct F(Step);

/// Parts of a table, chosen by the way an event is reached: an operand is due (`A`), directly behind a closer or another operand that took
/// several steps (`C`), at the start of a statement (`S`).
const A: usize = 0;
const C: usize = 512;
const S: usize = 1024;
/// Added to the code of an event: there is no simple operand in front of it.
const SELF: usize = 256;
type T = [F; 1536];
/// The tables as they are used: addresses of steps in four bytes (the program is linked to a fixed address below 4 GB), and each table begins
/// in another set of the cache than the one before.
#[derive(Clone, Copy)]
struct E(u32);
#[derive(Clone, Copy)]
#[repr(C, align(64))]
struct Small([E; 1536], [u32; 80]);
static mut SMALL: [Small; PLACES.len()] = [Small([E(0); 1536], [0; 80]); PLACES.len()];
#[derive(Clone, Copy)]
struct Place(usize);
impl Place {
    #[inline(always)]
    const fn as_ptr(self) -> *const E {
        (&raw const SMALL).cast::<Small>().wrapping_add(self.0).cast()
    }
}
macro_rules! entry { ($p:expr) => { core::mem::transmute::<usize, F>((*$p).0 as usize) }; }
/// Writes `SMALL`.
fn tables() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        for (i, t) in PLACES.iter().enumerate() {
            for (j, f) in t.iter().enumerate() {
                let at = f.0 as usize;
                assert!(at >> 32 == 0, "link with -C relocation-model=static");
                unsafe { (*(&raw mut SMALL))[i].0[j] = E(at as u32) }
            }
        }
    });
}

/// Codes. Most events have their kind; the frequent ones have sixteen codes that tell what comes next: another event right behind it
/// (`..._`), or one operand of one token and then the event (`X_...`), or something else (0).
const X_COMMA: u8 = 1;
const X_RPAREN: u8 = 2;
const X_SEMI: u8 = 3;
const X_EQ: u8 = 4;
const X_LPAREN: u8 = 5;
const X_LBRACKET: u8 = 6;
/// `a ]`, or `var` or `const`
const X_RBRACKET: u8 = 7;
const VAR_: u8 = 7;
/// `a :`, or `if`
const X_COLON: u8 = 8;
const IF_: u8 = 8;
const RBRACE_: u8 = 9;
/// Also `=`
const RETURN_: u8 = 10;
const LBRACE_: u8 = 11;
const SEMI_: u8 = 12;
const LPAREN_: u8 = 13;
const RPAREN_: u8 = 14;
const LBRACKET_: u8 = 15;
/// The first of the sixteen codes of a kind, or 0. No kind that is an event has a number like these codes.
const fn base(kind: u8) -> usize {
    match kind {
        LBrace => 0x60,
        LParen => 0x70,
        RParen => 0xB0,
        RBracket => 0xC0,
        Semi => 0xD0,
        Comma => 0xE0,
        Eq => 0xF0,
        _ => 0,
    }
}
/// The same for the first pass, by `kind - 32`.
const fn by_kind(list: &[(u8, u8)]) -> [u8; 16] {
    let mut t = [0; 16];
    let mut i = 0;
    while i < list.len() {
        t[(list[i].0 - LBrace) as usize] = list[i].1;
        i += 1;
    }
    t
}
static ROWS: [u8; 16] = by_kind(&[(LBrace, 0x6F), (LParen, 0x7F), (RParen, 0xBF), (RBracket, 0xCF), (Semi, 0xDF), (Comma, 0xEF)]);
static BEHIND: [u8; 16] = by_kind(&[
    (Comma, X_COMMA), (RParen, X_RPAREN), (Semi, X_SEMI), (LParen, X_LPAREN), (LBracket, X_LBRACKET), (RBracket, X_RBRACKET), (Colon, X_COLON),
]);
static HERE: [u8; 16] = by_kind(&[
    (RBrace, RBRACE_), (LBrace, LBRACE_), (Semi, SEMI_), (LParen, LPAREN_), (RParen, RPAREN_), (LBracket, LBRACKET_),
]);
/// By the low half of the kind; the low halves are all different.
static KEYWORDS: [u8; 16] = [KwVar, 0, KwIf, 0, KwConst, 0, 0, 0, KwReturn, 0, 0, 0, 0, 0, 0, 0];
static KEYWORD_CODES: [u8; 16] = [VAR_, 0, IF_, 0, VAR_, 0, 0, 0, RETURN_, 0, 0, 0, 0, 0, 0, 0];
const _: () = assert!(KwVar & 15 == 0 && KwIf & 15 == 2 && KwConst & 15 == 4 && KwReturn & 15 == 8);

/// Simple operands and names (of members), as sets of kinds: `SETS_LO[kind & 15] & SETS_HI[kind >> 4]` has a bit of one of these.
const IS_LEAF: u8 = 0x1F;
const IS_NAME: u8 = 0x60;
const fn is_leaf(k: u8) -> bool {
    is_kind(k) && matches!(RC[k as usize], c::TPL..=c::THIS)
}
const fn is_name(k: u8) -> bool {
    is_kind(k) && (k >= KwBreak || matches!(k, Ident | IdentEscaped | PrivateIdent | PrivateIdentEscaped))
}
static SETS_HI: [u8; 16] = [0x21, 0x22, 0, 0, 0, 0, 0, 0, 0x44, 0x48, 0x50, 0, 0x44, 0, 0, 0];
static SETS_LO: [u8; 16] = {
    let mut t = [0x40; 16];
    let mut k = 0;
    while k < 255 {
        if is_leaf(k) {
            t[(k & 15) as usize] |= SETS_HI[(k >> 4) as usize] & IS_LEAF;
        }
        if is_name(k) {
            t[(k & 15) as usize] |= SETS_HI[(k >> 4) as usize] & IS_NAME;
        }
        k += 1;
    }
    // Nothing else may look like one
    let mut k = 0;
    while k < 255 {
        let x = t[(k & 15) as usize] & SETS_HI[(k >> 4) as usize];
        assert!(!is_kind(k) || (x & IS_LEAF != 0) == is_leaf(k) && (x & IS_NAME != 0) == is_name(k));
        k += 1;
    }
    t
};
/// What the first pass knows about a block of tokens by their kinds.
#[derive(Clone, Copy)]
struct Raw {
    role: V,
    /// Mask of simple operands
    leaf: V,
    /// `base | 15` for the frequent events
    row: V,
    /// Code of an event with an operand in front, and without one
    behind: V,
    here: V,
}

/// Levels of waiting entries, `level << 32 | position`. Below `PLAIN`: what holds statements or an expression.
const OPEN: u32 = 0;
const L_DECL: u32 = 1;
const L_EXPR: u32 = 2;
const L_ARROW: u32 = 3;
const L_BLOCK: u32 = 4;
const L_CLAUSE: u32 = 5;
const L_PROGRAM: u32 = 6;
/// What ends with the statement in it. An `if` may have an `else`.
const PLAIN: u32 = 8;
const IF_THEN: u32 = 9;
const STOP: u32 = 10;
/// Whatever ends where an assignment expression ends, then the infix operators at their class.
const LOW: u32 = 18;
const INFIX: u32 = c::OROR as u32;
const UNARY_LV: u32 = 33;

macro_rules! step {
    ($(#[$m:meta])* $name:ident $(<$(const $g:ident: $t:ty),+>)?, $z:ident => $body:block) => {
        $(#[$m])*
        unsafe extern "rust-preserve-none" fn $name $(<$(const $g: $t),+>)? (
            info: *const u16, p: usize, q: usize, c: usize, h: F, q2: usize, h2: F, top: *mut u64, fp: *mut u64,
            tab: *const E, up: *const E,
        ) -> usize {
            let (role, link) = unsafe { (*info.cast::<*mut u8>().sub(2), *info.cast::<*mut u32>().sub(3)) };
            #[allow(unused_mut)]
            let mut $z = St { role, link, info, p, q, c, h, top, fp, tab, up, q2, h2 };
            #[cfg(feature = "trace")]
            unsafe {
                (*$z.s()).trace.push($name $(::<$($g),+>)? as Step as usize)
            }
            unsafe { $body }
        }
    };
}
/// For experiments: copies of this source (`ra2` and so on) differ where this is asked. Variant 3 holds back every jump, and nothing
/// else, by 12 cycles; variant 4 does the same work without holding anything back.
/// Variant 8 holds back the conditions of (most) conditional jumps by 12 cycles, variant 9 does the same work without holding them back.
#[inline(always)]
fn slow_condition(b: bool) -> bool {
    if VARIANT != 8 && VARIANT != 9 {
        return b;
    }
    let mut x = b as usize;
    unsafe {
        core::arch::asm!("imul {0}, {0}, 1", "imul {0}, {0}, 1", "imul {0}, {0}, 1", "imul {0}, {0}, 1", inout(reg) x, options(nomem, nostack));
        let mut y = b as usize;
        core::arch::asm!("/* {0} */", inout(reg) y, options(nomem, nostack));
        if VARIANT == 8 { x != 0 } else { y != 0 }
    }
}
#[inline(always)]
fn likely(b: bool) -> bool {
    crate::simd::likely(slow_condition(b))
}
#[inline(always)]
fn unlikely(b: bool) -> bool {
    crate::simd::unlikely(slow_condition(b))
}
const VARIANT: u8 = module_path!().as_bytes()[module_path!().len() - 1] - b'0';
macro_rules! hold_back { ($f:ident) => { {
    macro_rules! four { ($r:expr) => { core::arch::asm!("imul {0}, {0}, 1", "imul {0}, {0}, 1", "imul {0}, {0}, 1", "imul {0}, {0}, 1", inout(reg) $r => $r, options(nomem, nostack)); } }
    #[allow(unused_mut, unused_variables, unused_assignments)]
    let mut f: usize = core::mem::transmute($f);
    if VARIANT == 3 {
        four!(f);
    }
    if VARIANT == 4 {
        let mut t = f;
        four!(t);
        let _ = t;
    }
    core::mem::transmute::<usize, F>(f)
} }; }
/// Variant 5 delays what is known about the next event by 3 cycles, variant 6 its position alone, variant 7 does the same work without
/// delaying anything.
macro_rules! chain { ($r:expr, $v:expr) => {{
    let mut r: usize = $r;
    if VARIANT == $v {
        core::arch::asm!("imul {0}, {0}, 1", inout(reg) r, options(nomem, nostack));
    }
    if VARIANT == 7 && $v == 5 {
        let mut t = r;
        core::arch::asm!("imul {0}, {0}, 1", inout(reg) t, options(nomem, nostack));
        let _ = t;
    }
    r
}}; }
/// Variants `f` and `h` add a branch on random data to every step, which goes wrong one time in eight or four; `g` has the same work and a
/// branch that never does.
pub static mut RANDOM: [u8; 1 << 16] = [0; 1 << 16];
pub static mut SALT: usize = 0;
const FLUSH: Option<u8> = match VARIANT + b'0' {
    b'f' => Some(32),
    b'g' => Some(0),
    b'h' => Some(64),
    _ => None,
};
const LIMIT: u8 = match FLUSH {
    Some(x) => x,
    None => 0,
};
fn new_salt() {
    if FLUSH.is_some() {
        unsafe {
            if SALT == 0 {
                let mut x = 0x1234_5678_9ABC_DEF1u64;
                for i in 0..1 << 16 {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    RANDOM[i] = (x >> 32) as u8;
                }
            }
            SALT = SALT.wrapping_mul(0x9E37_79B9).wrapping_add(7919);
        }
    }
}
macro_rules! flush { ($q:expr) => {
    if let Some(_) = FLUSH {
        let r = *(&raw const RANDOM).cast::<u8>().add($q.wrapping_add(SALT) & 0xFFFF);
        core::arch::asm!("cmp {0}, {1}", "jb 2f", "2:", in(reg_byte) r, const LIMIT, options(nomem, nostack));
    }
}; }
macro_rules! go { ($z:ident, $f:expr) => { become $f($z.info, $z.p, $z.q, $z.c, $z.h, $z.q2, $z.h2, $z.top, $z.fp, $z.tab, $z.up) }; }
/// What the first pass wrote for a token that an operand is due at: the code of the event behind that, and how far it is from the token before.
macro_rules! code { ($z:ident, $i:expr) => { chain!(*$z.info.add($i) as usize & 0x1FF, 5) }; }
macro_rules! len { ($z:ident, $i:expr) => { chain!(chain!(*$z.info.add($i).cast::<u8>().add(1) as usize, 5), 6) }; }
/// On to the next event, which `$f` takes care of. Finds the third one from here and prepares what will probably be done about it.
/// `$h`: what will be done about the second one.
macro_rules! next { ($z:ident, $f:expr, $h:expr) => {{
    let f = $f;
    let (q, q2) = ($z.q, $z.q2);
    $z.p = q;
    $z.q = q2;
    $z.c = code!($z, q + 1);
    $z.h = $h;
    $z.q2 = q2 + len!($z, q2 + 1);
    $z.h2 = entry!($z.tab.add(code!($z, q2 + 1)));
    let f = hold_back!(f);
    flush!($z.p);
    go!($z, f.0)
}}; }
/// On to the next event; `$then` tells what to do about it if that is known, `$f` if not.
macro_rules! then { ($z:ident, $then:expr, $f:expr, $h:expr) => {{
    if $then != 0 {
        next!($z, const { THEN[$then] }, $h)
    }
    next!($z, $f, $h)
}}; }
/// An operand is due behind `p`, and the place is still the same.
macro_rules! same {
    ($z:ident) => { next!($z, $z.h, $z.h2) };
    ($z:ident, $then:expr) => { then!($z, $then, $z.h, $z.h2) };
}
/// An operand is due behind `p`; the place is new.
macro_rules! operand {
    ($z:ident) => { next!($z, entry!($z.tab.add($z.c)), entry!($z.tab.add($z.c))) };
    ($z:ident, $then:expr) => { then!($z, $then, entry!($z.tab.add($z.c)), entry!($z.tab.add($z.c))) };
}
/// An operand ended with `p`.
macro_rules! after {
    ($z:ident) => { next!($z, entry!($z.tab.add($z.c + C)), entry!($z.tab.add($z.c))) };
    ($z:ident, $then:expr) => { then!($z, $then, entry!($z.tab.add($z.c + C)), entry!($z.tab.add($z.c))) };
}
/// A statement starts behind `p`; `fp` is `top`.
macro_rules! statement {
    ($z:ident) => { statement!($z, 0) };
    ($z:ident, $then:expr) => {{
        $z.tab = T_STMT.as_ptr();
        then!($z, $then, entry!($z.tab.add($z.c + S)), entry!($z.tab.add($z.c)))
    }};
}
/// The next event is not the one behind `p` but at or behind token `$i`.
macro_rules! from_token { ($z:ident, $i:expr) => {{
    let i = $i;
    $z.q = i - 1 + len!($z, i);
    $z.c = code!($z, i);
    $z.q2 = $z.q + len!($z, $z.q + 1);
}}; }
/// The next event is dealt with already.
macro_rules! pass { ($z:ident) => {{
    let (q, q2) = ($z.q, $z.q2);
    $z.q = q2;
    $z.c = code!($z, q + 1);
    $z.q2 = q2 + len!($z, q2 + 1);
}}; }
/// Token `$i` is the event at hand.
macro_rules! event_at { ($z:ident, $i:expr) => {{
    $z.p = $i;
    from_token!($z, $z.p + 1);
    $z.h = entry!($z.tab.add($z.c));
    $z.h2 = entry!($z.tab.add(code!($z, $z.q + 1)));
}}; }
/// `p` does not continue the expression.
macro_rules! other { ($z:ident) => { go!($z, entry!($z.tab).0) }; }
/// The role byte of a token, and what it means for the rare steps.
macro_rules! byte { ($z:ident, $i:expr) => { *$z.role.add($i) }; }
macro_rules! class_at { ($z:ident, $i:expr) => { *OLD.as_ptr().add(*$z.role.add($i) as usize) }; }
macro_rules! role { ($z:ident, $i:expr, $r:expr) => { *$z.role.add($i) = const { e($r) } }; }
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
    $z.up = *t.sub(1) as *const E;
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
macro_rules! next_statement {
    ($z:ident, $i:expr) => { next_statement!($z, $i, 0) };
    ($z:ident, $i:expr, $then:expr) => {{
        $z.fp = $z.top;
        if unlikely(lv!($z.top) >= PLAIN) {
            $z.p = $i;
            go!($z, unwind)
        }
        statement!($z, $then)
    }};
}
/// `a =` of a declaration behind `p`.
macro_rules! declarator { ($z:ident) => {{
    let to = $z.role.add($z.p + 1).cast::<u16>();
    if likely(to.read_unaligned() == const { u16::from_le_bytes([Ident, Eq]) }) {
        to.write_unaligned(const { u16::from_le_bytes([e(BIND), e(INIT)]) });
        wait!($z, LOW, $z.p + 2);
        pass!($z);
        operand!($z)
    }
    go!($z, declarator_rare)
}}; }
/// An object member starts behind `p`, `fp[1]` is written.
macro_rules! member { ($z:ident) => {{
    let to = $z.role.add($z.p + 1);
    if likely(*to.add(1) == Colon && $z.q == $z.p + 2 && is!(*to, KEYISH)) {
        *to = const { e(KEY) };
        $z.top = $z.fp.add(2);
        at!($z.top, LOW, $z.p + 2);
        pass!($z);
        operand!($z)
    }
    go!($z, member_rare)
}}; }
/// Behind something that ends in front of token `$i` and that no operator can follow.
macro_rules! whole { ($z:ident, $i:expr) => {{
    let i = $i;
    from_token!($z, i);
    if matches!(class_at!($z, i), c::CM | c::CASE | c::EOF | c::RP | c::RB | c::RC | c::TT | c::COLON | c::SEMI | c::TM) {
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
    pop!(z, LEVEL);
    wait!(z, LEVEL, z.p);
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
    // Right associative, and nothing prefixed on its left
    if lv!(z.top) >= UNARY_LV {
        bad!(z, z.p)
    }
    wait!(z, c::POW as u32, z.p);
    same!(z)
});
step!(question, z => {
    pop!(z, INFIX);
    open!(z, T_COND.as_ptr(), z.p);
    operand!(z)
});
step!(cond_colon, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    role!(z, z.p, COND_C);
    shut!(z);
    wait!(z, LOW, z.p);
    operand!(z)
});
/// `=` or `op=` behind `a` or `a.b`.
step!(assign<const THEN_: usize>, z => {
    // The byte in front is `Ident` or `DOT_NAME`
    if unlikely(byte!(z, z.p - 1).wrapping_add(1) & !2 != 0 || lv!(z.top) >= INFIX) {
        go!(z, assign_rare)
    }
    wait!(z, LOW, z.p);
    same!(z, THEN_)
});
/// `=` or `op=` behind a closer or something else.
step!(assign_rare, z => {
    if lv!(z.top) >= INFIX {
        bad!(z, z.p)
    }
    let last = class_at!(z, z.p - 1);
    if unlikely(!(last == c::RB && class_at!(z, *z.link.add(z.p - 1) as usize) == c::LB) && last != c::ID) {
        call!(z, target_of(z.p, class_at!(z, z.p)));
    }
    wait!(z, LOW, z.p);
    same!(z)
});
/// `(` of a call.
step!(call_open<const THEN_: usize>, z => {
    open!(z, T_ARGS.as_ptr(), z.p);
    operand!(z, THEN_)
});
/// `f()`, `f(a)`
step!(call_flat, z => {
    put!(z, z.p, z.q);
    put!(z, z.q, z.p);
    pass!(z);
    after!(z)
});
/// Either of the two.
step!(call_any, z => {
    if byte!(z, z.q) == RParen {
        go!(z, call_flat)
    }
    go!(z, call_open::<0>)
});
step!(index_open, z => {
    if likely(byte!(z, z.q) == RBracket && z.c < SELF) {
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        pass!(z);
        after!(z)
    }
    open!(z, T_INDEX.as_ptr(), z.p);
    operand!(z)
});
/// `)` or `]`.
step!(close<const THEN_: usize>, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    after!(z, THEN_)
});
/// `) ;` or `] ;`, usually the end of a statement.
step!(close_semicolon, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    let place = (z.tab as usize).wrapping_sub(T_STMT.as_ptr() as usize);
    if unlikely(place >= 3 * size_of::<Small>()) {
        after!(z)
    }
    // As in `semicolon`
    let own = (place != 0) as usize;
    z.p = z.q;
    settle_all!(z, z.p);
    let i = z.p + 1;
    // Without an entry of its own the statement stands on one whose link is written again when that ends.
    put!(z, pos!(z.fp), i);
    z.top = z.fp.sub(own);
    pass!(z);
    next_statement!(z, i)
});
/// `) =` or `] =`; the code may also stand for `] return`.
step!(close_assign, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    if unlikely(byte!(z, z.q) != Eq) {
        after!(z)
    }
    after!(z, ASSIGN_)
});
step!(comma_list<const THEN_: usize>, z => {
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same!(z, THEN_)
});
/// `f()`, `f(a, )`, `[a, ]`
step!(close_empty, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && byte!(z, z.p - 1) != Comma) {
        bad!(z, z.p)
    }
    go!(z, close::<0>)
});
/// `[, a]`
step!(hole, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && byte!(z, z.p - 1) != Comma) {
        bad!(z, z.p)
    }
    go!(z, comma_list::<0>)
});
step!(spread, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && byte!(z, z.p - 1) != Comma) {
        bad!(z, z.p)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
step!(comma_seq, z => {
    role!(z, z.p, SEQ);
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same!(z)
});
step!(comma_group, z => {
    if unlikely(matches!(byte!(z, z.p + 1), RParen | Ellipsis)) {
        // Only legal in front of `=>`: the group is read again as parameters.
        let open = pos!(z.fp);
        shut!(z);
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        (*z.s()).regroup(open, z.p);
        let i = call!(z, arrow_head(open));
        event_at!(z, i);
        go!(z, arrow)
    }
    go!(z, comma_seq)
});
step!(comma_all, z => {
    role!(z, z.p, SEQ);
    settle_all!(z, z.p);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    same!(z)
});
/// `(` where an operand is due, of an arrow function perhaps.
step!(group_any, z => {
    if matches!(byte!(z, z.q), RParen | Comma | Ellipsis) {
        // `() =>`, `(...a) =>`, `(a, b) =>`
        let mut i = z.p + 1;
        while z.role.add(i).cast::<u16>().read_unaligned() == const { u16::from_le_bytes([Ident, Comma]) } {
            i += 2;
        }
        if (byte!(z, i) == Ident && byte!(z, i + 1) == RParen && byte!(z, i + 2) == Arrow)
            || (i == z.p + 1 && matches!(byte!(z, i), RParen | Ellipsis))
        {
            if lv!(z.top) >= INFIX {
                bad!(z, z.p)
            }
            let i = call!(z, arrow_head(z.p));
            event_at!(z, i);
            go!(z, arrow)
        }
    }
    go!(z, group::<0>)
});
step!(group<const THEN_: usize>, z => {
    role!(z, z.p, GROUP);
    open!(z, T_GROUP.as_ptr(), z.p);
    operand!(z, THEN_)
});
step!(array, z => {
    role!(z, z.p, ARRAY);
    open!(z, T_ARRAY.as_ptr(), z.p);
    operand!(z)
});
/// `{}`
step!(object_empty, z => {
    role!(z, z.p, OBJECT);
    put!(z, z.p, z.q);
    put!(z, z.q, z.p);
    pass!(z);
    after!(z)
});
step!(object, z => {
    role!(z, z.p, OBJECT);
    open!(z, T_OBJ.as_ptr(), z.p);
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
    if !matches!(byte!(z, i), Comma | RBrace) {
        bad!(z, i)
    }
    from_token!(z, i);
    after!(z)
});
step!(unary, z => {
    role!(z, z.p, UNARY);
    wait!(z, UNARY_LV, z.p);
    same!(z)
});
step!(primary, z => {
    let free = lv!(z.top) < INFIX;
    let x = RC[k!((*z.s()), z.p) as usize];
    let i = call!(z, primary(z.p, x, free));
    if unlikely(i & WHOLE != 0) {
        whole!(z, i & !WHOLE)
    }
    from_token!(z, i);
    after!(z)
});
/// `.a`, the operand in front took several steps.
step!(dot, z => {
    if unlikely(byte!(z, z.p + 1) != DOT_NAME) {
        bad!(z, z.p + 1)
    }
    same!(z)
});
step!(optional, z => {
    if unlikely(!matches!(byte!(z, z.p + 1), QDOT_NAME | LParen | LBracket)) {
        bad!(z, z.p + 1)
    }
    // Whatever follows, it is not assignable
    next!(z, entry!(z.tab.add(C + (z.c | SELF))), z.h2)
});
step!(tagged, z => {
    role!(z, z.p, TAGGED);
    after!(z)
});
step!(tagged_long, z => {
    let i = call!(z, template(z.p, TAG_HEAD));
    from_token!(z, i);
    after!(z)
});
step!(postfix, z => {
    if (*z.s()).nl(z.p) {
        other!(z)
    }
    if !matches!(class_at!(z, z.p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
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
    role!(z, z.p - 1, BIND);
    go!(z, arrow)
});
step!(arrow_group, z => {
    let open = *z.link.add(z.p - 1) as usize;
    if lv!(z.top) >= INFIX || class_at!(z, z.p - 1) != c::RP || class_at!(z, open) != GROUP || !(*z.s()).alone(open) {
        bad!(z, z.p)
    }
    (*z.s()).regroup(open, z.p);
    let i = call!(z, arrow_head(open));
    event_at!(z, i);
    go!(z, arrow)
});
/// Opens the braces of a function at `$open`: what comes after them needs `fp`, `tab`, `up`, the context, and the two tokens that link to the end.
macro_rules! body { ($z:ident, $level:expr, $fun:expr, $anchor:expr, $open:expr, $ctx:expr) => {{
    let (fun, anchor, open, t) = ($fun, $anchor, $open, $z.top);
    role!($z, open, FNBODY);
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
    if byte!(z, z.p + 1) == LBrace {
        let old = (*z.s()).ctx;
        (*z.s()).ctx = old & AWAIT_CTX;
        body!(z, L_ARROW, z.p, z.p, z.p + 1, old);
        statement!(z)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
step!(function<const DECL: bool>, z => {
    let old = (*z.s()).ctx;
    let i = call!(z, function_head(z.p, if DECL { FN_DECL } else { FN_EXPR }));
    if unlikely(byte!(z, i) != LBrace) {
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
    z.tab = *t.sub(3) as *const E;
    z.fp = *t.sub(4) as *mut u64;
    z.up = *t.sub(5) as *const E;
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
        role!($z, i, TAGGED);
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
step!(semicolon<const OWN: bool, const THEN_: usize>, z => {
    settle_all!(z, z.p);
    let i = z.p + 1;
    if OWN {
        put!(z, pos!(z.fp), i);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z, i, THEN_)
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
        if level == STOP {
            return z.p;
        }
        if level == IF_THEN && z.c == KwElse as usize | SELF {
            *z.top.cast::<u32>().add(1) = PLAIN;
            wait!(z, PLAIN, z.p);
            pass!(z);
            break;
        }
        put!(z, pos!(z.top), z.p);
        z.top = z.top.sub(1);
    }
    z.fp = z.top;
    statement!(z)
});
step!(block_open<const THEN_: usize>, z => {
    wait!(z, OPEN, z.p);
    z.fp = z.top;
    statement!(z, THEN_)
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
    if unlikely(byte!(z, i) != LParen) {
        bad!(z, i)
    }
    role!(z, i, HEAD);
    let t = z.top;
    at!(t.add(1), LEVEL, z.p);
    *t.add(2) = i as u64;
    *t.add(3) = i as u64;
    z.fp = t.add(2);
    z.top = t.add(3);
    z.tab = T_HEAD.as_ptr();
    pass!(z);
    operand!(z)
});
step!(head_end<const THEN_: usize>, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    z.top = z.fp.sub(1);
    z.fp = z.top;
    statement!(z, THEN_)
});
step!(var, z => {
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = T_DECL.as_ptr();
    declarator!(z)
});
step!(let_, z => {
    if class_at!(z, z.p + 1) == c::ID || {
        let next = k!((*z.s()), z.p + 1);
        is!(next, IDENTISH) || next == LBrace || next == LBracket
    } {
        role!(z, z.p, VAR);
        go!(z, var)
    }
    go!(z, statement_rare)
});
step!(comma_declaration, z => {
    role!(z, z.p, DSEP);
    settle_all!(z, z.p);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    declarator!(z)
});
step!(declarator_rare, z => {
    let mut i = z.p + 1;
    if class_at!(z, i) == c::ID {
        role!(z, i, BIND);
        i += 1;
    } else {
        i = call!(z, binding_rare(i));
    }
    if class_at!(z, i) == c::EQ {
        role!(z, i, INIT);
        wait!(z, LOW, i);
        from_token!(z, i + 1);
        operand!(z)
    }
    whole!(z, i)
});
step!(return_, z => {
    if unlikely(matches!(byte!(z, z.p + 1), Semi | RBrace | Eof) || (*z.s()).new_line_behind(z.p)) {
        let i = (*z.s()).semicolon(z.p + 1);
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
    if unlikely((*z.s()).new_line_behind(z.p)) {
        bad!(z, z.p + 1)
    }
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = T_RETURN.as_ptr();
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
    if unlikely(byte!(z, z.p + 1) != Semi) {
        go!(z, statement_rare)
    }
    let i = z.p + 2;
    put!(z, z.p, i);
    pass!(z);
    next_statement!(z, i)
});
step!(label, z => {
    if class_at!(z, z.p - 1) != c::ID {
        bad!(z, z.p)
    }
    role!(z, z.p - 1, LABEL);
    role!(z, z.p, LABEL_COLON);
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    statement!(z)
});
step!(statement_rare, z => {
    let x = RC[k!((*z.s()), z.p) as usize];
    let i = call!(z, stmt_rare(z.p, x));
    if i == EXPRESSION {
        // As where an operand is due
        go!(z, entry!(T_STMT.as_ptr().add(*z.info.add(z.p) as usize & 0x1FF)).0)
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
/// Second events whose codes have two meanings.
step!(var_known, z => {
    if unlikely(!matches!(byte!(z, z.p), KwVar | KwConst)) {
        bad!(z, z.p)
    }
    go!(z, var)
});
step!(return_known, z => {
    if unlikely(byte!(z, z.p) != KwReturn) {
        bad!(z, z.p)
    }
    go!(z, return_)
});
step!(if_or_label, z => {
    if unlikely(byte!(z, z.p) != KwIf) {
        go!(z, label)
    }
    go!(z, head::<IF_THEN>)
});
step!(close_bracket_known, z => {
    if unlikely(byte!(z, z.p) != RBracket) {
        bad!(z, z.p)
    }
    go!(z, close::<0>)
});
/// What a step may go on to without asking.
const COMMA_: usize = 1;
const CLOSE_: usize = 2;
const END_: usize = 3;
const BLOCK_: usize = 4;
const VAR__: usize = 5;
const BLOCK_END_: usize = 6;
const CALL_: usize = 7;
const IF__: usize = 8;
const OBJECT_: usize = 9;
const LET_BE_: usize = 10;
const RETURN__: usize = 11;
const INDEX_: usize = 12;
const ARRAY_: usize = 13;
const GROUP_: usize = 14;
const ASSIGN_: usize = 15;
const CLOSE_BRACKET_: usize = 16;
const THEN: [F; 17] = [
    F(wrong), F(comma_list::<0>), F(close::<0>), F(semicolon::<false, 0>), F(block_open::<0>), F(var_known), F(block_end), F(call_any),
    F(if_or_label), F(object), F(assign::<0>), F(return_known), F(index_open), F(array), F(group_any), F(assign_rare), F(close_bracket_known),
];
step!(enter_operand, z => { operand!(z) });
step!(enter_member, z => { member!(z) });
step!(enter_statement, z => { statement!(z) });

/// Tables by token class first: a simple operand in front (`A`), a token where an operand is due (`B`), an operand or the event directly behind
/// a closer (`C`, `D`), an operand or a token that starts a statement (`S`, `R`).
mod by {
    pub const A: usize = 0;
    pub const B: usize = 128;
    pub const C: usize = 256;
    pub const D: usize = 384;
    pub const S: usize = 512;
    pub const R: usize = 640;
}
type ByClass = [F; 768];
/// What all places in an expression have in common; `other` is for events that do not continue it.
const fn expression(other: F, other_behind: F) -> ByClass {
    let mut t = [other; 768];
    let mut i = 0;
    while i < 128 {
        t[by::B + i] = F(primary);
        t[by::C + i] = other_behind;
        i += 1;
    }
    t[by::B + c::LP as usize] = F(group_any);
    t[by::B + c::LB as usize] = F(array);
    t[by::B + c::LC as usize] = F(object);
    t[by::B + c::UNOP as usize] = F(unary);
    t[by::B + c::ADD as usize] = F(unary);
    t[by::B + c::FN as usize] = F(function::<false>);
    let mut from = by::A;
    loop {
        macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[from + c::$x as usize] = F($f);)+ } }
        m! {
            OROR => infix::<{ c::OROR as u32 }>, ANDAND => infix::<{ c::ANDAND as u32 }>, BOR => infix::<{ c::BOR as u32 }>,
            XOR => infix::<{ c::XOR as u32 }>, BAND => infix::<{ c::BAND as u32 }>, EQL => infix::<{ c::EQL as u32 }>,
            REL => infix::<{ c::REL as u32 }>, SHIFT => infix::<{ c::SHIFT as u32 }>, ADD => infix::<{ c::ADD as u32 }>,
            MUL => infix::<{ c::MUL as u32 }>, POW => power, QUES => question, LP => call_open::<0>, LB => index_open, DOT => dot,
            QDOT => optional, TPL => tagged, TH => tagged_long, INCDEC => postfix,
        }
        t[from + c::EQ as usize] = if from == by::A { F(assign::<0>) } else { F(assign_rare) };
        t[from + c::ASOP as usize] = t[from + c::EQ as usize];
        t[from + c::ARROW as usize] = if from == by::A { F(arrow_name) } else { F(arrow_group) };
        if from == by::D {
            break;
        }
        from = by::D;
    }
    t
}
/// The same with an entry for one class behind an operand of either sort.
const fn with(mut t: ByClass, x: u8, f: F) -> ByClass {
    t[by::A + x as usize] = f;
    t[by::D + x as usize] = f;
    t
}
const fn starting(mut t: ByClass, x: u8, f: F) -> ByClass {
    t[by::B + x as usize] = f;
    t
}
const fn statements<const OWN: bool>(comma: F) -> ByClass {
    let t = expression(F(new_line::<OWN>), F(new_line_or_tagged::<OWN>));
    let t = with(t, c::SEMI, F(semicolon::<OWN, 0>));
    let t = with(t, c::RC, F(end_here::<OWN>));
    let t = with(t, c::EOF, F(end_here::<OWN>));
    with(t, c::CM, comma)
}
const STATEMENT: ByClass = {
    let mut t = statements::<false>(F(comma_all));
    let mut i = 0;
    while i < 128 {
        t[by::S + i] = t[by::A + i];
        t[by::R + i] = F(statement_rare);
        i += 1;
    }
    t[by::S + c::COLON as usize] = F(label);
    macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[by::R + c::$x as usize] = $f;)+ } }
    m! {
        LP => t[by::B + c::LP as usize], LB => t[by::B + c::LB as usize], UNOP => t[by::B + c::UNOP as usize],
        ADD => t[by::B + c::ADD as usize],
        TH => F(primary), INCDEC => F(primary), NEW => F(primary), SUPER => F(primary),
        LC => F(block_open::<0>), RC => F(block_end), VAR => F(var), LET => F(let_), IF => F(head::<IF_THEN>), WHILE => F(head::<PLAIN>),
        WITH => F(head::<PLAIN>), RETURN => F(return_), THROW => F(throw), FN => F(function::<true>), FOR => F(for_), BREAK => F(jump_),
        CONTINUE => F(jump_), EOF => F(end_of_file), CASE => F(clause_end), DEFAULT => F(clause_end),
    }
    t
};
const WRONG: ByClass = expression(F(wrong), F(wrong_or_tagged));
const LEAVE: ByClass = expression(F(leave), F(leave_or_tagged));
const LEAVE_SEQ: ByClass = with(LEAVE, c::CM, F(comma_all));

/// By the codes of events, all sixteen of a frequent one the same.
const fn by_code(o: ByClass) -> T {
    let mut t = [o[0]; 1536];
    let mut part = 0;
    while part < 6 {
        let mut k = 0;
        while k < 256 {
            let at = part * 256;
            let f = o[part * 128 + CODES.1[k] as usize % 128];
            if is_kind(k as u8) && k != KwUsing as usize {
                t[at + k] = f;
                let first = base(k as u8);
                let mut i = 0;
                while first != 0 && i < 16 {
                    t[at + first + i] = f;
                    i += 1;
                }
            }
            k += 1;
        }
        part += 1;
    }
    t
}
/// Steps for two events at once, `$row` and what comes next, in the parts `$at`.
macro_rules! pairs { ($t:ident, [$($at:expr),+], $row:ident: $($next:ident => $f:expr),+ $(,)?) => {
    if PAIRS { for_each!($t, [$($at),+], $row, {$($next => $f),+}) }
}; }
macro_rules! for_each {
    ($t:ident, [$at:expr $(, $more:expr)*], $row:ident, {$($next:ident => $f:expr),+}) => {{
        $($t[$at + base($row) + $next as usize] = F($f);)+
        for_each!($t, [$($more),*], $row, {$($next => $f),+})
    }};
    ($t:ident, [], $row:ident, {$($next:ident => $f:expr),+}) => {{}};
}
/// For experiments: without pairs.
const PAIRS: bool = VARIANT != 2;
/// Any place where an operand can start.
const fn place(o: ByClass) -> T {
    let mut t = by_code(o);
    for_each!(t, [A, C | SELF, S], LParen, { X_RPAREN => call_flat, RPAREN_ => call_flat });
    for_each!(t, [A | SELF], LBrace, { RBRACE_ => object_empty });
    // Only `(` in front of `)`, `,` or something unusual can start an arrow function.
    for_each!(t, [A | SELF], LParen, { X_SEMI => group::<0>, X_EQ => group::<0>, X_LPAREN => group::<0>, X_LBRACKET => group::<0>, LPAREN_ => group::<0> });
    pairs!(t, [A, C | SELF, S], LParen: X_COMMA => call_open::<COMMA_>, X_LPAREN => call_open::<CALL_>, X_LBRACKET => call_open::<INDEX_>,
        LBRACE_ => call_open::<OBJECT_>, LPAREN_ => call_open::<GROUP_>, LBRACKET_ => call_open::<ARRAY_>);
    pairs!(t, [A | SELF], LParen: X_EQ => group::<LET_BE_>, X_LPAREN => group::<CALL_>, X_LBRACKET => group::<INDEX_>, LPAREN_ => group::<GROUP_>);
    t
}
/// Lists of expressions.
const fn list(o: ByClass) -> T {
    let mut t = place(o);
    pairs!(t, [A, C | SELF], Comma: X_COMMA => comma_list::<COMMA_>, X_LPAREN => comma_list::<CALL_>, X_LBRACKET => comma_list::<INDEX_>,
        LBRACE_ => comma_list::<OBJECT_>, LPAREN_ => comma_list::<GROUP_>, LBRACKET_ => comma_list::<ARRAY_>);
    t
}
/// A bracket that `$row` closes. What comes behind it belongs to the place around, so only steps that are the same everywhere can be aimed at.
macro_rules! closed { ($t:ident, $row:ident) => {
    pairs!($t, [A, C | SELF], $row: SEMI_ => close_semicolon, LPAREN_ => close::<CALL_>, RETURN_ => close_assign)
}; }
const fn statement_place<const OWN: bool>(o: ByClass) -> T {
    let mut t = place(o);
    pairs!(t, [A, C | SELF], Semi: RBRACE_ => semicolon::<OWN, BLOCK_END_>, VAR_ => semicolon::<OWN, VAR__>, IF_ => semicolon::<OWN, IF__>,
        RETURN_ => semicolon::<OWN, RETURN__>, X_EQ => semicolon::<OWN, LET_BE_>, X_LPAREN => semicolon::<OWN, CALL_>,
        X_LBRACKET => semicolon::<OWN, INDEX_>);
    t
}
/// The places in which a statement can end are next to each other: `close_semicolon` counts on it.
const STATEMENTS: [T; 3] = [
    {
        let mut t = statement_place::<false>(STATEMENT);
        // `(` starts a statement as it starts an operand
        let mut i = 0;
        while i < 16 {
            t[S + SELF + base(LParen) + i] = t[A + SELF + base(LParen) + i];
            i += 1;
        }
        pairs!(t, [A, S], Eq: X_SEMI => assign::<END_>, X_LPAREN => assign::<CALL_>, X_LBRACKET => assign::<INDEX_>, LPAREN_ => assign::<GROUP_>,
            LBRACE_ => assign::<OBJECT_>, LBRACKET_ => assign::<ARRAY_>);
        pairs!(t, [S | SELF], LBrace: RBRACE_ => block_open::<BLOCK_END_>, VAR_ => block_open::<VAR__>, IF_ => block_open::<IF__>,
            RETURN_ => block_open::<RETURN__>, X_EQ => block_open::<LET_BE_>, X_LPAREN => block_open::<CALL_>, X_LBRACKET => block_open::<INDEX_>);
        t
    },
    statement_place::<true>(statements::<true>(F(comma_declaration))),
    statement_place::<true>(statements::<true>(F(comma_all))),
];
const ARGS: T = {
    let mut t = list(starting(starting(with(with(WRONG, c::CM, F(comma_list::<0>)), c::RP, F(close::<0>)), c::RP, F(close_empty)), c::SPREAD, F(spread)));
    pairs!(t, [A, C | SELF], Comma: X_RPAREN => comma_list::<CLOSE_>);
    t
};
const ARRAY_PLACE: T = {
    let mut t = list(starting(
        starting(starting(with(with(WRONG, c::CM, F(comma_list::<0>)), c::RB, F(close::<0>)), c::RB, F(close_empty)), c::SPREAD, F(spread)),
        c::CM,
        F(hole),
    ));
    pairs!(t, [A, C | SELF], Comma: X_RBRACKET => comma_list::<CLOSE_BRACKET_>);
    t
};
const INDEX_PLACE: T = place(with(with(WRONG, c::CM, F(comma_seq)), c::RB, F(close::<0>)));
const ARGS_TABLE: T = {
    let mut t = ARGS;
    closed!(t, RParen);
    t
};
const ARRAY_TABLE: T = {
    let mut t = ARRAY_PLACE;
    closed!(t, RBracket);
    t
};
const INDEX_TABLE: T = {
    let mut t = INDEX_PLACE;
    closed!(t, RBracket);
    t
};
/// Brackets that are read on their own: nothing goes on behind them.
const ARGS_ALONE_TABLE: T = ARGS;
const ARRAY_ALONE_TABLE: T = ARRAY_PLACE;
const INDEX_ALONE_TABLE: T = INDEX_PLACE;
const GROUP_TABLE: T = {
    let mut t = place(with(with(WRONG, c::CM, F(comma_group)), c::RP, F(close::<0>)));
    closed!(t, RParen);
    pairs!(t, [A], Eq: X_RPAREN => assign::<CLOSE_>);
    t
};
/// `(a)` where no arrow function can be.
const PAREN_TABLE: T = place(with(with(WRONG, c::CM, F(comma_seq)), c::RP, F(close::<0>)));
const HEAD_TABLE: T = {
    let mut t = place(with(with(WRONG, c::CM, F(comma_seq)), c::RP, F(head_end::<0>)));
    pairs!(t, [A, C | SELF], RParen: LBRACE_ => head_end::<BLOCK_>, RETURN_ => head_end::<RETURN__>, X_EQ => head_end::<LET_BE_>,
        X_LPAREN => head_end::<CALL_>);
    t
};
const OBJ_TABLE: T = place(with(with(WRONG, c::CM, F(comma_object)), c::RC, F(close::<0>)));
const COND_TABLE: T = place(with(WRONG, c::COLON, F(cond_colon)));
const SEQ_TABLE: T = place(LEAVE_SEQ);
const ONE_TABLE: T = place(LEAVE);
const SEQ_NO_IN_TABLE: T = place(with(LEAVE_SEQ, c::REL, F(relation_no_in)));
const ONE_NO_IN_TABLE: T = place(with(LEAVE, c::REL, F(relation_no_in)));
/// Outside of a bracket that was read on its own.
const DONE_TABLE: T = {
    let mut t = [F(done); 1536];
    let mut i = 0;
    while i < SELF {
        t[C + i] = F(done_behind);
        i += 1;
    }
    t
};

static PLACES: [T; 19] = [
    STATEMENTS[0], STATEMENTS[1], STATEMENTS[2],
    ARGS_TABLE, ARRAY_TABLE, INDEX_TABLE, GROUP_TABLE, HEAD_TABLE, OBJ_TABLE, COND_TABLE, ARGS_ALONE_TABLE, ARRAY_ALONE_TABLE, INDEX_ALONE_TABLE, PAREN_TABLE, SEQ_TABLE, ONE_TABLE, SEQ_NO_IN_TABLE, ONE_NO_IN_TABLE, DONE_TABLE,
];
const T_STMT: Place = Place(0);
const T_DECL: Place = Place(1);
const T_RETURN: Place = Place(2);
const T_ARGS: Place = Place(3);
const T_ARRAY: Place = Place(4);
const T_INDEX: Place = Place(5);
const T_GROUP: Place = Place(6);
const T_HEAD: Place = Place(7);
const T_OBJ: Place = Place(8);
const T_COND: Place = Place(9);
const T_ARGS_ALONE: Place = Place(10);
const T_ARRAY_ALONE: Place = Place(11);
const T_INDEX_ALONE: Place = Place(12);
const T_PAREN: Place = Place(13);
const T_SEQ: Place = Place(14);
const T_ONE: Place = Place(15);
const T_SEQ_NO_IN: Place = Place(16);
const T_ONE_NO_IN: Place = Place(17);
const T_DONE: Place = Place(18);

impl Rb {
    /// Where the simple operand in front of event `p` starts.
    #[cold]
    unsafe fn before(&self, p: usize) -> usize {
        unsafe {
            for hop in [5, 3, 1] {
                if p >= hop && *self.info.add(p - hop) as usize >> 8 == hop + 1 {
                    return p - hop;
                }
            }
            p
        }
    }
    /// Runs the engine from `first` at token `i` on the entries up to `top`, returns where it stopped.
    unsafe fn engine(&mut self, first: Step, i: usize, top: *mut u64, fp: *mut u64, tab: *const E, up: *const E) -> usize {
        unsafe {
            let outer = self.top;
            // The first twelve elements hold `link`, `role` and a pointer to this parser. Every start of the engine writes its own: the
            // compiler may otherwise assume that the steps leave alone what `&mut self` refers to.
            let me: *mut Rb = self;
            let front = (*me).lanes.as_mut_ptr().cast::<usize>();
            front.write_unaligned(self.link as usize);
            front.add(1).write_unaligned(self.role as usize);
            front.add(2).write_unaligned(me as usize);
            let len = |i: usize| *self.info.add(i) as usize >> 8;
            let p = i.wrapping_sub(1);
            let q = p.wrapping_add(len(i));
            let q = first(self.info, p, q, *self.info.add(i) as usize & 0x1FF, F(wrong), q + len(q + 1), F(wrong), top, fp, tab, up);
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
            self.engine(enter_statement, p, t.add(3), t.add(3), T_STMT.as_ptr(), T_DONE.as_ptr())
        }
    }
    /// An expression, up to whatever ends it.
    unsafe fn expression(&mut self, p: usize, tab: Place) -> usize {
        unsafe {
            let t = self.top;
            let nobody = self.n as u64 + 60;
            *t.add(1) = nobody;
            *t.add(2) = nobody;
            *t.add(3) = nobody;
            self.engine(enter_operand, p, t.add(3), t.add(3), tab.as_ptr(), T_DONE.as_ptr())
        }
    }
    /// A bracket at `open` on its own.
    unsafe fn bracket(&mut self, first: Step, open: usize, tab: Place) -> usize {
        unsafe {
            let t = self.top;
            *t.add(1) = 0;
            *t.add(2) = 0;
            *t.add(3) = open as u64;
            *t.add(4) = open as u64;
            self.engine(first, open + 1, t.add(4), t.add(3), tab.as_ptr(), T_DONE.as_ptr())
        }
    }


    /// An assignment expression, up to whatever ends it.
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, T_ONE) }
    }
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, T_SEQ) }
    }
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, T_ARGS_ALONE) }
    }
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, T_ARRAY_ALONE) }
    }
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, T_INDEX_ALONE) }
    }
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_member, open, T_OBJ) }
    }
    /// `(a)` where no arrow function can be.
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, T_PAREN) }
    }

    /// `function name(params)`; returns the position of the brace.
    #[inline(never)]
    unsafe fn function_head(&mut self, p: usize, role: u8) -> usize {
        unsafe {
            set!(self, p, role);
            let mut q = p + 1;
            let mut inner = 0;
            if k!(self, q) == Star {
                set!(self, q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            if is!(k!(self, q), IDENTISH) {
                set!(self, q, BIND);
                q += 1;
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

    /// Whether the operand that starts at `i` stands alone: `new a => b` has a longer one.
    unsafe fn alone(&self, i: usize) -> bool {
        unsafe { i == 0 || !matches!(get!(self, i - 1), NEW | PREFIX | AWAIT) }
    }

    /// The group from `open` to `end` turned out to be parameters.
    #[inline(never)]
    unsafe fn regroup(&mut self, open: usize, end: usize) {
        unsafe {
            self.again(open + 1, end);
            if self.cover != NO && self.cover as usize > open {
                self.cover = NO;
            }
        }
    }

    /// Parameters of an arrow function; returns the position of `=>`.
    #[inline(never)]
    unsafe fn arrow_head(&mut self, open: usize) -> usize {
        unsafe {
            set!(self, open, ARROW_PARAMS);
            self.params(open)
        }
    }

    /// Every operand that is not a single token or a bracket. `free` tells that no operator is waiting for it.
    #[inline(never)]
    unsafe fn primary(&mut self, p: usize, x: u8, free: bool) -> usize {
        unsafe {
            match x {
                c::NEW => self.new_expr(p),
                c::TH => self.template(p, TPL_HEAD),
                c::CLASS => self.class(p, CLASS_EXPR),
                c::INCDEC => {
                    set!(self, p, PREFIX);
                    let q = self.operand(p + 1);
                    self.check_simple_target(p + 1, q);
                    link!(self, p, q);
                    q
                }
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => {
                    if free && k!(self, p + 1) == Arrow {
                        set!(self, p, c::ID);
                        return p + 1;
                    }
                    let q = self.operand(p + 1);
                    if get!(self, q) == c::POW {
                        return self.fail(q);
                    }
                    link!(self, p, q);
                    q
                }
                c::YIELD if self.ctx & YIELD_CTX != 0 => {
                    if !free {
                        return self.fail(p);
                    }
                    self.yield_expr(p) | WHOLE
                }
                c::ASYNC => {
                    let e = self.async_expr(p);
                    if e & WHOLE != 0 && !free {
                        return self.fail(p);
                    }
                    e
                }
                c::SUPER => {
                    if !matches!(get!(self, p + 1), c::DOT | c::LP | c::LB) {
                        return self.fail(p + 1);
                    }
                    p + 1
                }
                c::IMPORT => {
                    if get!(self, p + 1) == c::LP {
                        set!(self, p, IMPORT_CALL);
                        p + 1
                    } else if get!(self, p + 1) == c::DOT {
                        set!(self, p, META);
                        set!(self, p + 2, NAME);
                        p + 3
                    } else {
                        self.fail(p)
                    }
                }
                c::PRIV => {
                    set!(self, p, NAME);
                    if k!(self, p + 1) != KwIn {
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

    /// Reads `( params ) => body` from `(`; `anchor` is `async` or the parenthesis.
    #[inline(never)]
    unsafe fn arrow_params(&mut self, p: usize, asy: u32, anchor: usize) -> usize {
        unsafe {
            set!(self, p, ARROW_PARAMS);
            let old = self.ctx;
            self.ctx = (old & (YIELD_CTX | AWAIT_CTX)) | asy;
            let q = self.params(p);
            self.ctx = old;
            if get!(self, q) != c::ARROW {
                return self.fail(q);
            }
            let q = self.arrow_body(q, asy);
            if anchor != p {
                link!(self, anchor, q);
            }
            q | WHOLE
        }
    }

    /// `p` is `=>`.
    unsafe fn arrow_body(&mut self, p: usize, asy: u32) -> usize {
        unsafe {
            if self.nl(p) {
                return self.fail(p);
            }
            let old = self.ctx;
            self.ctx = (old & YIELD_CTX) | asy | if asy == 0 { old & AWAIT_CTX } else { 0 };
            let q = if get!(self, p + 1) == c::LC {
                self.ctx &= !YIELD_CTX;
                self.block(p + 1, FNBODY)
            } else {
                self.one(p + 1)
            };
            self.ctx = old;
            link!(self, p, q);
            q
        }
    }

    /// The braces of an arrow function.
    #[inline(never)]
    unsafe fn body(&mut self, open: usize, inner: u32) -> usize {
        unsafe {
            let old = self.ctx;
            self.ctx = inner;
            let q = self.block(open, FNBODY);
            self.ctx = old;
            q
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
            if is!(k, IDENTISH) {
                if next == Comma || next == RBrace {
                    set!(self, p, SHORT);
                    return p + 1;
                }
                if next == Eq {
                    set!(self, p, SHORT);
                    set!(self, p + 1, DEFAULT);
                    self.cover = self.cover.min(p as u32 + 1);
                    let q = self.one(p + 2);
                    link!(self, p + 1, q);
                    return q;
                }
            }
            let mut q = p;
            let mut inner = 0;
            if k == KwAsync && !Self::ends_name(next) && !self.nl(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if k!(self, q) == Star {
                set!(self, q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if k!(self, q) == Ident && !Self::ends_name(k!(self, q + 1)) {
                if self.is_text(q, b"get") {
                    set!(self, q, GET);
                    q += 1;
                } else if self.is_text(q, b"set") {
                    set!(self, q, SET);
                    q += 1;
                }
            }
            let k = k!(self, q);
            if k == LBracket {
                q = self.computed_key(q);
            } else if is!(k, KEYISH) {
                set!(self, q, KEY);
                q += 1;
            } else {
                return self.fail(q);
            }
            if k!(self, q) == Colon {
                set!(self, q, PROP_COLON);
                let e = self.one(q + 1);
                link!(self, q, e);
                return e;
            }
            self.params_and_body(q, inner)
        }
    }

    /// `[ expression ]` as a key, returns the position after `]`.
    unsafe fn computed_key(&mut self, p: usize) -> usize {
        unsafe {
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

    unsafe fn yield_expr(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            if !self.nl(q) {
                let k = k!(self, q);
                if k == Star {
                    set!(self, q, YIELD_STAR);
                    q = self.one(q + 1);
                } else if !matches!(k, RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | KwOf | TemplateMiddle | TemplateTail | TemplateMiddleCooked | TemplateTailCooked) {
                    q = self.one(q);
                }
            }
            link!(self, p, q);
            q
        }
    }

    unsafe fn async_expr(&mut self, p: usize) -> usize {
        unsafe {
            let k1 = k!(self, p + 1);
            if k1 == Arrow {
                set!(self, p, BIND);
                return self.arrow_body(p + 1, 0) | WHOLE;
            }
            if !self.nl(p + 1) {
                if k1 == KwFunction {
                    return self.function(p + 1, p, FN_EXPR, AWAIT_CTX);
                }
                if is!(k1, IDENTISH) && k!(self, p + 2) == Arrow {
                    set!(self, p + 1, BIND);
                    let q = self.arrow_body(p + 2, AWAIT_CTX);
                    link!(self, p, q);
                    return q | WHOLE;
                }
                if k1 == LParen {
                    set!(self, p, c::ID);
                    set!(self, p + 1, CALL);
                    let cover = self.cover;
                    self.cover = NO;
                    let q = self.args(p + 1);
                    if get!(self, q) == c::ARROW {
                        self.cover = cover;
                        self.again(p + 2, q);
                        set!(self, p, ASYNC);
                        return self.arrow_params(p + 1, AWAIT_CTX, p);
                    }
                    if cover != NO {
                        self.cover = cover;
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
                set!(self, p, META);
                set!(self, p + 2, NAME);
                return p + 3;
            }
            let c = p + 1;
            let x = get!(self, c);
            let mut q = match x {
                c::TPL | c::ID | c::STR | c::NUM | c::LIT | c::THIS => c + 1,
                c::LET | c::STATIC | c::ASYNC | c::AWAIT => {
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
                c::SUPER => c + 1,
                c::IMPORT if get!(self, c + 1) == c::DOT => {
                    set!(self, c, META);
                    set!(self, c + 2, NAME);
                    c + 3
                }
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
                    c::EQ | c::ASOP if q == c + 1 => return self.fail(q),
                    _ => break,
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
                c::INCDEC | c::PRIV => return self.primary(p, x, false),
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => return self.primary(p, x, false),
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
                    let q = self.primary(p, x, false);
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
                    c::QDOT => match get!(self, p + 1) {
                        c::QNAME => p += 2,
                        c::LP | c::LB => p += 1,
                        _ => return self.fail(p + 1),
                    },
                    c::INCDEC => {
                        if self.nl(p) {
                            return p;
                        }
                        if !matches!(get!(self, p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
                            return self.fail(p);
                        }
                        return p + 1;
                    }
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

    /// The left side of the `=` or `op=` at `p` that is not just a name.
    #[inline(never)]
    unsafe fn target_of(&mut self, p: usize, x: u8) {
        unsafe {
            let last = get!(self, p - 1);
            if last == c::NAME {
                return;
            }
            if matches!(last, c::RP | c::RB | c::RC) {
                let open = *self.link.add(p - 1) as usize;
                let what = get!(self, open);
                if what == c::LB {
                    return;
                }
                let alone = open == 0 || get!(self, open - 1) != NEW;
                if x == c::EQ && alone && matches!(what, ARRAY | OBJECT) {
                    let old = self.cover;
                    self.cover = NO;
                    self.again(open, p);
                    let q = self.target_pattern(open);
                    self.cover = if old != NO && (old as usize) < open { old } else { NO };
                    if q != p {
                        self.fail(p);
                    }
                    return;
                }
                if alone && what == GROUP {
                    self.check_simple_target(open + 1, p - 1);
                    return;
                }
            }
            self.fail(p);
        }
    }

    /// An identifier, a member expression, or either in parentheses.
    unsafe fn check_simple_target(&mut self, start: usize, end: usize) {
        unsafe {
            let last = get!(self, end - 1);
            if end == start + 1 {
                if last != c::ID {
                    self.fail(start);
                }
                return;
            }
            if matches!(get!(self, start), UNARY | PREFIX | AWAIT) {
                self.fail(start);
                return;
            }
            if last == c::NAME {
                return;
            }
            if matches!(last, c::RP | c::RB | c::RC) {
                let open = *self.link.add(end - 1) as usize;
                if get!(self, open) == c::LB {
                    return;
                }
                if open == start && k!(self, start) == LParen {
                    self.check_simple_target(start + 1, end - 1);
                    return;
                }
            }
            self.fail(start);
        }
    }

    unsafe fn target(&mut self, p: usize) -> usize {
        unsafe {
            let k = k!(self, p);
            let q = self.operand(p);
            if (k == LBracket || k == LBrace) && *self.link.add(p) as usize == q - 1 {
                self.again(p, q);
                return self.target_pattern(p);
            }
            self.check_simple_target(p, q);
            q
        }
    }

    unsafe fn target_pattern(&mut self, open: usize) -> usize {
        unsafe {
            let array = k!(self, open) == LBracket;
            let closer = if array { c::RB } else { c::RC };
            set!(self, open, if array { ARRAY_TGT } else { OBJECT_TGT });
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let x = get!(self, p);
                if x == closer {
                    break;
                }
                if x == c::SPREAD {
                    set!(self, p, REST);
                    let q = self.target(p + 1);
                    link!(self, p, q);
                    p = q;
                } else if array {
                    if x != c::COMMA {
                        p = self.target(p);
                    }
                    if get!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                } else {
                    let colon;
                    if x == c::LB {
                        colon = self.computed_key(p);
                    } else if get!(self, p + 1) == c::COLON {
                        set!(self, p, KEY);
                        colon = p + 1;
                    } else {
                        if !is!(k!(self, p), IDENTISH) {
                            return self.fail(p);
                        }
                        set!(self, p, SHORT);
                        p += 1;
                        colon = 0;
                    }
                    if colon != 0 {
                        if get!(self, colon) != c::COLON {
                            return self.fail(colon);
                        }
                        set!(self, colon, PROP_COLON);
                        p = self.target(colon + 1);
                    }
                    if get!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                    if colon != 0 {
                        link!(self, colon, p);
                    }
                }
                link!(self, sep, p);
                if get!(self, p) != c::COMMA {
                    break;
                }
                sep = p;
                p += 1;
            }
            link!(self, sep, p);
            self.close(open, p, closer)
        }
    }

    /// `= value` of a binding or target.
    #[inline(never)]
    unsafe fn default_value(&mut self, p: usize) -> usize {
        unsafe {
            set!(self, p, DEFAULT);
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
            if is!(k!(self, p), IDENTISH) {
                set!(self, p, BIND);
                return p + 1;
            }
            match get!(self, p) {
                c::LB => {
                    set!(self, p, ARRAY_BIND);
                    self.binding_list(p, c::RB)
                }
                c::LC => self.object_binding(p),
                _ => self.fail(p),
            }
        }
    }

    /// `( a, b )` of a function: almost always plain names.
    #[inline(always)]
    unsafe fn params(&mut self, open: usize) -> usize {
        unsafe {
            const NAMES: [u8; 16] = [Ident, Comma, Ident, Comma, Ident, Comma, Ident, Comma, Ident, Comma, Ident, Comma, Ident, Comma, Ident, Comma];
            const B: u8 = e(BIND);
            const OUT: [u8; 16] = [B, Comma, B, Comma, B, Comma, B, Comma, B, Comma, B, Comma, B, Comma, B, Comma];
            const AT: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
            let to = self.role.add(open + 1);
            let x = _mm_loadu_si128(to.cast());
            let fits = _mm_movemask_epi8(_mm_cmpeq_epi8(x, _mm_loadu_si128(NAMES.as_ptr().cast()))) as u32;
            let ends = _mm_movemask_epi8(_mm_cmpeq_epi8(x, _mm_set1_epi8(RParen as i8))) as u32;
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
            self.binding_list(open, c::RP)
        }
    }

    /// Elements of an array pattern or a parameter list, holes allowed in the former.
    #[inline(never)]
    unsafe fn binding_list(&mut self, open: usize, closer: u8) -> usize {
        unsafe {
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let x = get!(self, p);
                if x == closer {
                    break;
                }
                if x == c::COMMA {
                    if closer != c::RB {
                        return self.fail(p);
                    }
                } else {
                    if x == c::SPREAD {
                        set!(self, p, REST);
                        let q = self.binding(p + 1);
                        link!(self, p, q);
                        p = q;
                    } else {
                        p = self.binding(p);
                    }
                    if get!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                }
                link!(self, sep, p);
                if get!(self, p) != c::COMMA {
                    break;
                }
                sep = p;
                p += 1;
            }
            link!(self, sep, p);
            self.close(open, p, closer)
        }
    }

    #[inline(never)]
    unsafe fn object_binding(&mut self, open: usize) -> usize {
        unsafe {
            set!(self, open, OBJECT_BIND);
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let x = get!(self, p);
                if x == c::RC {
                    break;
                }
                if x == c::SPREAD {
                    set!(self, p, REST);
                    let q = self.binding(p + 1);
                    link!(self, p, q);
                    p = q;
                } else {
                    let k = k!(self, p);
                    let colon;
                    if x == c::LB {
                        colon = self.computed_key(p);
                    } else if get!(self, p + 1) != c::COLON {
                        if !is!(k, IDENTISH) {
                            return self.fail(p);
                        }
                        set!(self, p, SHORT_BIND);
                        p += 1;
                        colon = 0;
                    } else {
                        if !is!(k, KEYISH) {
                            return self.fail(p);
                        }
                        set!(self, p, KEY);
                        colon = p + 1;
                    }
                    if colon != 0 {
                        if get!(self, colon) != c::COLON {
                            return self.fail(colon);
                        }
                        set!(self, colon, PROP_COLON);
                        p = self.binding(colon + 1);
                    }
                    if get!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                    if colon != 0 {
                        link!(self, colon, p);
                    }
                }
                link!(self, sep, p);
                if get!(self, p) != c::COMMA {
                    break;
                }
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
    #[inline(always)]
    unsafe fn stmt(&mut self, p: usize) -> usize {
        unsafe { self.statements(p, STOP, self.n + 60) }
    }

    #[inline(never)]
    unsafe fn labeled(&mut self, p: usize) -> usize {
        unsafe {
            set!(self, p, LABEL);
            set!(self, p + 1, LABEL_COLON);
            let q = self.stmt(p + 2);
            link!(self, p + 1, q);
            q
        }
    }

    #[inline(never)]
    unsafe fn stmt_rare(&mut self, p: usize, x: u8) -> usize {
        unsafe {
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
                    let q = self.stmt(p + 1);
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
                c::THROW => {
                    if self.nl(p + 1) {
                        return self.fail(p + 1);
                    }
                    let q = self.seq(p + 1);
                    let q = self.semicolon(q);
                    link!(self, p, q);
                    q
                }
                c::BREAK | c::CONTINUE => {
                    let mut q = p + 1;
                    if is!(k!(self, q), IDENTISH) && !self.nl(q) {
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
                c::CLASS => self.class(p, CLASS_DECL),
                c::ASYNC => {
                    if k!(self, p + 1) == KwFunction && !self.nl(p + 1) {
                        return self.function(p + 1, p, FN_DECL, AWAIT_CTX);
                    }
                    self.ident_stmt(p)
                }
                c::IMPORT => {
                    let k = k!(self, p + 1);
                    if k == LParen || k == Dot {
                        return EXPRESSION;
                    }
                    self.import(p)
                }
                c::EXPORT => self.export(p),
                c::YIELD | c::AWAIT | c::STATIC => self.ident_stmt(p),
                _ => EXPRESSION,
            }
        }
    }

    /// A keyword used as a name starts a statement.
    unsafe fn ident_stmt(&mut self, p: usize) -> usize {
        unsafe {
            if k!(self, p + 1) == Colon {
                return self.labeled(p);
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

    /// `var a = 1, {b} = c`: everything up to the terminator, which the caller handles.
    #[inline(always)]
    unsafe fn var_decl(&mut self, p: usize, noin: bool) -> usize {
        unsafe {
            let mut q = p + 1;
            let mut sep = p;
            loop {
                q = self.binding(q);
                if get!(self, q) == c::EQ {
                    set!(self, q, INIT);
                    let e = self.expression(q + 1, if noin { T_ONE_NO_IN } else { T_ONE });
                    link!(self, q, e);
                    q = e;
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
            if get!(self, open) == c::AWAIT {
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
                q = self.var_decl(q, true);
                link!(self, d, q);
                iter = matches!(k!(self, q), KwOf | KwIn);
            } else {
                let start = q;
                q = self.expression(q, T_SEQ_NO_IN);
                let k = k!(self, q);
                if k == KwOf || k == KwIn {
                    iter = true;
                    self.for_target(start, q);
                }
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

    /// The left side of a for-in or for-of head: patterns are read again as targets.
    unsafe fn for_target(&mut self, start: usize, end: usize) {
        unsafe {
            let last = get!(self, end - 1);
            if last == c::NAME || (last == c::ID && end == start + 1) {
                return;
            }
            let k = k!(self, start);
            if (k == LBracket || k == LBrace) && *self.link.add(start) as usize == end - 1 {
                let cover = self.cover;
                self.cover = NO;
                self.again(start, end);
                let q = self.target_pattern(start);
                self.cover = if cover != NO && (cover as usize) < start { cover } else { NO };
                if q != end {
                    self.fail(end);
                }
                return;
            }
            self.check_simple_target(start, end);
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
            let mut q = open + 1;
            loop {
                let clause = q;
                match get!(self, q) {
                    c::CASE => q = self.seq(q + 1),
                    c::DEFAULT => q += 1,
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
            let mut inner = asy;
            if k!(self, q) == Star {
                set!(self, q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            if is!(k!(self, q), IDENTISH) {
                set!(self, q, BIND);
                q += 1;
            }
            let q = self.params_and_body(q, inner);
            link!(self, p, q);
            link!(self, anchor, q);
            q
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
                if !is!(k!(self, q), IDENTISH) {
                    return self.fail(q);
                }
                set!(self, q, BIND);
                q += 1;
            }
            if get!(self, q) == c::EXTENDS {
                let e = self.operand(q + 1);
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
            let mut inner = 0;
            if k!(self, q) == KwStatic && !Self::ends_name(k!(self, q + 1)) {
                if k!(self, q + 1) == LBrace {
                    let old = self.ctx;
                    self.ctx = 0;
                    let e = self.block(q + 1, STATIC_BLOCK);
                    self.ctx = old;
                    link!(self, q, e);
                    return e;
                }
                q += 1;
            }
            if k!(self, q) == KwAsync && !Self::ends_name(k!(self, q + 1)) && !self.nl(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if k!(self, q) == Star {
                set!(self, q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if k!(self, q) == Ident && !Self::ends_name(k!(self, q + 1)) {
                if self.is_text(q, b"get") && k!(self, q + 1) != Star {
                    set!(self, q, GET);
                    q += 1;
                } else if self.is_text(q, b"set") && k!(self, q + 1) != Star {
                    set!(self, q, SET);
                    q += 1;
                }
            }
            let k = k!(self, q);
            if k == LBracket {
                q = self.computed_key(q);
            } else if is!(k, KEYISH) || k == PrivateIdent || k == PrivateIdentEscaped {
                set!(self, q, KEY);
                q += 1;
            } else {
                return self.fail(q);
            }
            if get!(self, q) == c::LP {
                return self.params_and_body(q, inner);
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
                if !(is!(k, NAMEISH) || k == String || k == StringCooked) {
                    return self.fail(p);
                }
                if k!(self, p + 1) == KwAs && k!(self, p + 2) != Comma && k!(self, p + 2) != RBrace {
                    set!(self, p, if import { IMPORTED } else { REF });
                    set!(self, p + 1, AS);
                    set!(self, p + 2, if import { BIND } else { EXPORTED });
                    p += 3;
                } else {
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
                let open = p + 1;
                set!(self, open, ATTRS);
                let mut q = open + 1;
                let mut sep = open;
                loop {
                    if k!(self, q) == RBrace {
                        break;
                    }
                    if !is!(k!(self, q), KEYISH) || k!(self, q + 1) != Colon {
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
            }
            self.semicolon(p)
        }
    }

    unsafe fn import(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            let k = k!(self, q);
            if k != String && k != StringCooked {
                if is!(k, IDENTISH) && !(k == KwFrom && matches!(k!(self, q + 1), String | StringCooked)) {
                    set!(self, q, BIND);
                    q += 1;
                    if k!(self, q) == Comma {
                        link!(self, q, q + 1);
                        q += 1;
                    }
                }
                if k!(self, q) == Star {
                    set!(self, q, STAR);
                    if k!(self, q + 1) != KwAs {
                        return self.fail(q + 1);
                    }
                    set!(self, q + 1, AS);
                    set!(self, q + 2, BIND);
                    q += 3;
                } else if k!(self, q) == LBrace {
                    q = self.specifiers(q, IMPORT_SPECS);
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
                        self.semicolon(e)
                    }
                }
                Star => {
                    set!(self, q, STAR);
                    let mut e = q + 1;
                    if k!(self, e) == KwAs {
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
                KwVar | KwLet | KwConst | KwFunction | KwClass | KwAsync => self.stmt(q),
                _ => return self.fail(q),
            };
            link!(self, p, e);
            e
        }
    }
}
