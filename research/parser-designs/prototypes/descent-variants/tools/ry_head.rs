//! Recursive descent, second generation. Control still walks the tokens from left to right and decides by the token at
//! hand; blocks and functions recurse. Against `rx`:
//!
//! * Brackets inside expressions use an explicit stack in one function, `run`, which also holds the statement loop. All
//!   hot state stays in registers and nothing is saved and restored around a bracket.
//! * The first pass also notes, for every simple operand (`a`, `1`, `this`, `a.b`, `a.b.c`), its length and the class of the token
//!   behind it. So an operand costs one decision, "what follows?", instead of two or three.
//! * Whatever waits for its end - operators, commas, openers, `return`, `var`, `if` - waits on the same stack. Ends are written
//!   without asking how many wait: writing the link of something that still waits is harmless, it is written again.
use crate::kinds::*;
use crate::roles::*;
use crate::simd::{V, and, eq, ld, likely, lut_kind, min, or, sel, sub, sv, unlikely};
use crate::tape::{Out, Tape};
use core::arch::x86_64::*;
use oxc_span::Span;

pub const YIELD_CTX: u32 = 2;
pub const AWAIT_CTX: u32 = 4;

/// Token classes. `NORM` maps a class to the role it stands for. The order serves range checks: everything
/// from `CASE` to `TM` ends an expression, `OROR` to `MUL` are infix operators by ascending precedence, `TPL` to `THIS` are
/// complete operands.
pub mod c {
    macro_rules! consts { ($($n:ident = $v:expr),+ $(,)?) => { $(pub const $n: u8 = $v;)+ } }
    consts! {
        LP = 0, LB = 1, LC = 2, TH = 3, CASE = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, COLON = 10, SEMI = 11, TM = 12,
        EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, OROR = 19, ANDAND = 20, BOR = 21, XOR = 22, BAND = 23, EQL = 24, REL = 25,
        SHIFT = 26, ADD = 27, MUL = 28, POW = 31, UNOP = 32, AWAIT = 33, STATIC = 34, TPL = 35, ID = 36, STR = 37, NUM = 38,
        LIT = 40, THIS = 41, SUPER = 42, CLASS = 43, FN = 44, ASYNC = 46, NEW = 47, ELSE = 48, EXPORT = 49, DO = 50, VAR = 51,
        RETURN = 52, THROW = 53, BREAK = 54, CONTINUE = 55, DEBUGGER = 56, IF = 57, FOR = 58, WHILE = 59, YIELD = 60, IMPORT = 61,
        LET = 62, WITH = 63, TRY = 64, CATCH = 67, FINALLY = 68, SWITCH = 69, SPREAD = 71, PRIV = 72, EXTENDS = 74, INCDEC = 75,
        DOT = 76, QDOT = 77, ERR = 79, NAME = 80, COMMA = 88, DEFAULT = 122,
        // The comma in the `act` lane: right below the infix operators.
        CM = 18,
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

const NO: u32 = u32::MAX;
/// Set in a position: a complete assignment expression ends there, no operator can follow.
const WHOLE: usize = 1 << 63;
/// Set in a class of the `act` lane: the token is not a simple operand but this itself.
const SELF: u8 = 0x80;

/// Levels of waiting entries: `level << 32 | position`. Operators wait at their class; `LOW` are commas and everything
/// that ends where an assignment expression ends.
const PLAIN: u32 = 1;
const IF_THEN: u32 = 2;
const STOP: u32 = 3;
const LOW: u32 = c::CM as u32;
const INFIX: u32 = c::OROR as u32;
const UNARY_LV: u32 = 33;

/// Frames: expected closer, type, and the lowest class that is a plain binary operator in it.
const fn kind(closer: u8, ty: u32, lim: u8) -> u32 {
    closer as u32 | ty << 8 | (lim as u32) << 16
}
const LIST: u32 = 1;
const OBJ: u32 = 2;
const HEADED: u32 = 4;
const COND: u32 = 8;
const GROUPED: u32 = 16;
const TOP: u32 = 32;
const DECLS: u32 = 64;
const COMMA_ENDS: u32 = 128;
const K_ARGS: u32 = kind(c::RP, LIST, c::CM);
const K_ARRAY: u32 = kind(c::RB, LIST, c::CM);
const K_INDEX: u32 = kind(c::RB, 0, c::OROR);
const K_GROUP: u32 = kind(c::RP, GROUPED, c::OROR);
const K_HEAD: u32 = kind(c::RP, HEADED, c::OROR);
const K_OBJ: u32 = kind(c::RC, OBJ, c::OROR);
const K_COND: u32 = kind(c::COLON, COND | COMMA_ENDS, c::OROR);
const K_STMT: u32 = kind(c::SEMI, TOP, c::OROR);
const K_DECL: u32 = kind(c::SEMI, TOP | DECLS, c::OROR);
const K_SEQ: u32 = kind(0xFF, TOP, c::OROR);
const K_ONE: u32 = kind(0xFF, TOP | COMMA_ENDS, c::OROR);
/// No operator is plain here: `in` ends the expression.
const NOIN: u8 = 0xE0;
const K_SEQ_NOIN: u32 = kind(0xFF, TOP, NOIN);
const K_ONE_NOIN: u32 = kind(0xFF, TOP | COMMA_ENDS, NOIN);
/// Outside of a bracket that was read on its own.
const K_DONE: u32 = kind(0xFE, 0, 0);

#[derive(Clone, Copy)]
struct Frame {
    fp: *mut u64,
    kind: u32,
}

pub struct Ry {
    role: *mut u8,
    link: *mut u32,
    act: *const u8,
    skip: *const u8,
    k: *const u8,
    spans: *const Span,
    src: *const u8,
    n: usize,
    err: u32,
    /// Position of a `{ a = 1 }` that is only legal if a pattern claims it.
    cover: u32,
    ctx: u32,
    /// The stacks as they are outside of the function being called.
    top: *mut u64,
    fs: *mut Frame,
    pending: Vec<u64>,
    frames: Vec<Frame>,
    lanes: Vec<u8>,
}
impl Default for Ry {
    fn default() -> Self {
        use std::ptr::{null, null_mut};
        Self {
            role: null_mut(),
            link: null_mut(),
            act: null(),
            skip: null(),
            k: null(),
            spans: null(),
            src: null(),
            n: 0,
            err: NO,
            cover: NO,
            ctx: 0,
            top: null_mut(),
            fs: null_mut(),
            pending: Vec::new(),
            frames: Vec::new(),
            lanes: Vec::new(),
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

impl Ry {
    pub fn reserve(&mut self, n: usize) {
        if self.pending.len() < n + 64 {
            self.pending = vec![0; n + 64];
            self.frames = vec![Frame { fp: std::ptr::null_mut(), kind: 0 }; n + 16];
            self.lanes = vec![0; 2 * (n + 256)];
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        assert!(out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        self.reserve(t.n);
        let room = self.lanes.len() / 2;
        self.role = out.role.as_mut_ptr();
        self.link = out.link.as_mut_ptr();
        self.act = self.lanes.as_ptr();
        self.skip = self.lanes[room..].as_ptr();
        self.k = t.padded_kinds();
        self.spans = t.spans.as_ptr();
        self.src = t.src.as_ptr();
        self.n = t.n;
        self.err = NO;
        self.cover = NO;
        self.ctx = if t.module { AWAIT_CTX } else { 0 };
        self.fs = self.frames.as_mut_ptr();
        // Links written for nobody go to a slot behind the last token.
        self.pending[..8].fill(t.n as u64 + 60);
        // SAFETY: all lanes were checked to be long enough; the lanes end in `EOF`, which every loop stops at.
        unsafe {
            self.top = self.pending.as_mut_ptr().add(7);
            Self::lanes(self.k, self.role, self.lanes.as_mut_ptr(), room, self.n);
            self.run::<true>(0, PROGRAM);
            if self.cover != NO {
                let c = self.cover as usize;
                self.fail(c);
            }
        }
        if self.err != NO { Err(self.err as usize) } else { Ok(()) }
    }

    /// Classes of all tokens, names behind a dot recognised, and for every token what follows if it starts a simple operand.
    #[inline(never)]
    unsafe fn lanes(k: *const u8, role: *mut u8, act: *mut u8, room: usize, n: usize) {
        unsafe {
            let b = crate::simd::b;
            let mut x = Self::classes(k);
            let mut c0 = sel(x, b(c::CM), eq(x, b(c::COMMA)));
            let mut i = 0;
            while i < n + 8 {
                sv(role.add(i), x);
                x = Self::classes(k.add(i + 32));
                let c1 = sel(x, b(c::CM), eq(x, b(c::COMMA)));
                let far = _mm256_permute2x128_si256::<0x21>(c0, c1);
                let s1 = _mm256_alignr_epi8::<1>(far, c0);
                let s2 = _mm256_alignr_epi8::<2>(far, c0);
                let s3 = _mm256_alignr_epi8::<3>(far, c0);
                let s4 = _mm256_alignr_epi8::<4>(far, c0);
                let s5 = _mm256_alignr_epi8::<5>(far, c0);
                let one = eq(s2, b(c::NAME));
                let two = and(one, eq(s4, b(c::NAME)));
                let after = sel(sel(s1, s3, one), s5, two);
                let y = sub(c0, b(c::TPL));
                let leaf = eq(min(y, b(6)), y);
                let hops = _mm256_add_epi8(one, two);
                sv(act.add(i), sel(or(c0, b(SELF)), after, leaf));
                sv(act.add(room + i), and(leaf, sub(b(1), _mm256_add_epi8(hops, hops))));
                c0 = c1;
                i += 32;
            }
            for j in 0..32 {
                *role.add(n + j) = c::EOF;
            }
        }
    }
    #[inline(always)]
    unsafe fn classes(k: *const u8) -> V {
        unsafe {
            let x = ld(k);
            let before = ld(k.sub(1));
            let dot = or(eq(before, crate::simd::b(Dot)), eq(before, crate::simd::b(OptionalChain)));
            // Identifiers and private names, plain or escaped, and keywords
            let y = and(x, crate::simd::b(!16));
            let name = or(or(eq(y, crate::simd::b(Ident)), eq(y, crate::simd::b(PrivateIdent))), x);
            sel(lut_kind(&RC, x), crate::simd::b(c::NAME), and(dot, name))
        }
    }
    /// Classes again for tokens that are read a second time.
    #[inline(never)]
    unsafe fn again(&mut self, from: usize, to: usize) {
        unsafe {
            for i in from..to {
                let mut v = RC[k!(self, i) as usize];
                let before = *self.k.add(i).sub(1);
                if (before == Dot || before == OptionalChain) && (is!(k!(self, i), NAMEISH) || matches!(k!(self, i), PrivateIdent | PrivateIdentEscaped)) {
                    v = c::NAME;
                }
                set!(self, i, v);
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


//RUN//
