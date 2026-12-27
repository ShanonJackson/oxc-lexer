//! Recursive descent over what SIMD leaves open (beyond the line of plain recursive descent, see REPORT.md, variant C).
//!
//! `scan` gives every token its class and a bit "an operand ends in front of it". It finds the ends of all operators whose
//! right side is at most `K` tokens long, and brackets behind an operand that hold only operands and such operators. What
//! it settles completely - role, link, and that neighbours fit together - the descent never sees. Everything else
//! is an event. The descent, `run`, walks the list of events; it decides by the class of the event, as a descent does by the token.
use crate::kinds::*;
use crate::roles::*;
use crate::simd::{V, add, adds, and, andnot, b, eq, ld, likely, lut_kind, mask, min, or, prev1, row, sel, shuf, sub, sum, sv, unlikely, up, zero};
use crate::tape::{Out, Tape};
use core::arch::x86_64::*;
use oxc_span::Span;

pub const YIELD_CTX: u32 = 2;
pub const AWAIT_CTX: u32 = 4;

/// Token classes. Where the value of a class is also a role, the class is the role of the token as long as nothing else is
/// decided. `NORM` folds the others.
pub mod c {
    macro_rules! consts { ($($n:ident = $v:expr),+ $(,)?) => { $(pub const $n: u8 = $v;)+ } }
    consts! {
        LP = 0, LB = 1, LC = 2, TH = 3, CASE = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, COLON = 10, SEMI = 11, TM = 12,
        EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, CM = 18, OROR = 19, ANDAND = 20, BOR = 21, XOR = 22, BAND = 23, EQL = 24, REL = 25,
        SHIFT = 26, ADD = 27, MUL = 28, IN = 29, POW = 31, UNOP = 32, AWAIT = 33, STATIC = 34, TPL = 35, ID = 36, STR = 37, NUM = 38,
        LIT = 40, THIS = 41, SUPER = 42, CLASS = 43, FN = 44, ASYNC = 46, NEW = 47, ELSE = 48, EXPORT = 49, DO = 50, VAR = 51,
        RETURN = 52, THROW = 53, BREAK = 54, CONTINUE = 55, DEBUGGER = 56, IF = 57, FOR = 58, WHILE = 59, YIELD = 60, IMPORT = 61,
        LET = 62, WITH = 63, TRY = 64, CATCH = 67, FINALLY = 68, SWITCH = 69, SPREAD = 71, PRIV = 72, DEFAULT = 73, EXTENDS = 74, INCDEC = 75,
        DOT = 76, QDOT = 77, ERR = 79, NAME = 80,
    }
}

/// In a class: an operand may end with this token. In the lane of classes: one ends in front of it.
const E: u8 = 0x80;

/// Classes by kind, with `E`.
pub static RC: [u8; 256] = {
    let mut t = [c::ERR; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = c::$c;)+)+ } }
    m! {
        Eof => EOF, Ident | IdentEscaped | KwOf | KwFrom | KwAs | KwAccessor | KwUsing => ID, String | StringCooked => STR,
        Number | BigInt | Decimal | Float | Binary | Octal | Hex => NUM, PrivateIdent | PrivateIdentEscaped => PRIV,
        RegExp | KwNull | KwTrue | KwFalse => LIT, TemplateNoSub | TemplateNoSubCooked => TPL,
        TemplateHead | TemplateHeadCooked => TH, TemplateMiddle | TemplateMiddleCooked => TM,
        TemplateTail | TemplateTailCooked => TT, LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB,
        RBracket => RB, Dot => DOT, Ellipsis => SPREAD, Semi => SEMI, Comma => CM, Colon => COLON, Question => QUES,
        OptionalChain => QDOT, Nullish | PipePipe => OROR, Arrow => ARROW, Lt | Le | Gt | Ge | KwInstanceof => REL, KwIn => IN,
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
    let mut i = 0;
    while i < 256 {
        use c::*;
        if matches!(t[i], RP | RB | self::c::RC | TT | TPL | ID | STR | NUM | LIT | THIS | SUPER | ASYNC | IMPORT | QDOT) {
            t[i] |= E;
        }
        i += 1;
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

/// How far the pass looks for the end of an operator.
const K: usize = 8;
/// Tokens handled at a time: small enough for the first cache, large enough that the keys have left the store buffer when the
/// shifted loads want them.
const CHUNK: usize = 1024;
const TEMP: usize = CHUNK + 128;

/// Level of what a class ends, for classes below 32, as 15 minus it: 0 the frame, 1 everything in the frame, 2 to 12 operators.
static ENDS: [u8; 32] = {
    let mut t = [0; 32];
    let on = [
        (c::CASE, 1), (c::EOF, 0), (c::RP, 0), (c::RB, 0), (c::RC, 0), (c::TT, 0), (c::COLON, 1), (c::SEMI, 1), (c::TM, 0), (c::EQ, 1), (c::ASOP, 1),
        (c::ARROW, 1), (c::QUES, 1), (c::CM, 1), (c::OROR, 2), (c::ANDAND, 3), (c::BOR, 4), (c::XOR, 5), (c::BAND, 6), (c::EQL, 7), (c::REL, 8),
        (c::IN, 8), (c::SHIFT, 9), (c::ADD, 10), (c::MUL, 11), (c::POW, 12),
    ];
    let mut i = 0;
    while i < on.len() {
        t[on[i].0 as usize] = 15 - on[i].1;
        i += 1;
    }
    t
};
/// The highest level that ends the right side of a class, plus one, as 13 minus it. Prefix operators have 12.
static UNTIL: [u8; 32] = {
    let mut t = [0; 32];
    let mut i = 0;
    while i < 32 {
        let level = 15 - ENDS[i];
        t[i] = if i <= c::TH as usize { 12 } else if level < 2 { 11 } else if level < 12 { 12 - level } else { 1 };
        i += 1;
    }
    t
};
/// What the role of an opener has over its class; the second four are behind an operand.
static OPENS: [u8; 16] =
    [GROUP, ARRAY - 1, OBJECT - 2, TPL_HEAD - 3, CALL, INDEX - 1, BLOCK - 2, TAG_HEAD - 3, 0, 0, 0, 0, 0, 0, 0, 0];

/// Positions of the set bits of a byte, and their number.
static BITS: [u64; 256] = {
    let mut t = [0u64; 256];
    let mut i = 0;
    while i < 256 {
        let (mut m, mut j) = (i, 0);
        while m != 0 {
            t[i] |= ((m as u32).trailing_zeros() as u64) << (8 * j);
            m &= m - 1;
            j += 1;
        }
        i += 1;
    }
    t
};
