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

/// Not a class: an object member starts behind the token.
const MEMBER: u8 = 0x7E;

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

/// Classes with the bit `E`.
mod e {
    use super::{E, c};
    macro_rules! consts { ($($n:ident)+) => { $(pub const $n: u8 = c::$n | E;)+ } }
    consts!(LP LB LC TH CASE EOF RP RB RC TT COLON SEMI TM EQ ASOP ARROW QUES CM OROR MUL IN POW UNOP TPL ID STR NUM LIT THIS FN VAR RETURN IF FOR WHILE WITH EXTENDS INCDEC DOT QDOT);
}

/// What cannot start a statement although `scan` may have taken it for the next piece of the one before: by class with `E`.
static GOES_ON: [bool; 256] = {
    let mut t = [false; 256];
    let mut i = 0;
    while i < 128 {
        let x = i as u8;
        t[i | E as usize] = matches!(x, c::LP | c::LB | c::ADD | c::TPL | c::TH | c::INCDEC | c::OROR..=c::POW | c::DOT | c::QDOT | c::EQ | c::ASOP | c::ARROW | c::QUES | c::CM);
        i += 1;
    }
    t
};
/// What may stand in front of an operand that is assigned to or becomes a parameter.
static FRONT: [bool; 128] = {
    let mut t = [true; 128];
    let mut i = 0;
    while i < 128 {
        t[i] = !matches!(i as u8, c::OROR..=c::AWAIT | c::NEW | c::INCDEC | c::DOT | c::QDOT | c::EXTENDS);
        i += 1;
    }
    t
};

const NO: u32 = u32::MAX;
/// Set in a position: a complete assignment expression ends there, no operator can follow.
const WHOLE: usize = 1 << 63;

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
const K_PAREN: u32 = kind(c::RP, 0, c::OROR);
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

/// What `run::<true>` reads: a block from its brace, the statements of a `case`, the file, one statement.
const BLOCK_BODY: u32 = 0;
const CLAUSE: u32 = 1;
const PROGRAM: u32 = 2;
const SINGLE: u32 = 3;
/// Answer of `stmt_rare`: it is an expression.
const EXPRESSION: usize = usize::MAX;

#[derive(Clone, Copy)]
struct Frame {
    fp: *mut u64,
    kind: u32,
}


pub struct Rh {
    role: *mut u8,
    link: *mut u32,
    /// Class of each token, with `E` where an operand ends in front of it.
    code: *mut u8,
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
    /// Tokens the descent has to look at: `position << 8 | class`.
    events: Vec<u32>,
    /// Which tokens are events, 64 to a word, and the number of events before the word.
    masks: Vec<u64>,
    ranks: Vec<u32>,
    /// Events `run` jumped on, for experiments: position in the list and the event.
    #[cfg(feature = "trace")]
    pub trace: Vec<(u32, u32)>,
}
impl Default for Rh {
    fn default() -> Self {
        use std::ptr::{null, null_mut};
        Self {
            role: null_mut(),
            link: null_mut(),
            code: null_mut(),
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
            events: Vec::new(),
            masks: Vec::new(),
            ranks: Vec::new(),
            #[cfg(feature = "trace")]
            trace: Vec::new(),
        }
    }
}

macro_rules! k { ($s:expr, $i:expr) => { *$s.k.add($i) }; }
/// Class of a token.
macro_rules! cls { ($s:expr, $i:expr) => { *$s.code.add($i) & !E }; }
macro_rules! get { ($s:expr, $i:expr) => { *$s.role.add($i) }; }
macro_rules! set { ($s:expr, $i:expr, $r:expr) => { *$s.role.add($i) = $r }; }
macro_rules! link { ($s:expr, $i:expr, $e:expr) => { *$s.link.add($i) = $e as u32 }; }
macro_rules! is { ($k:expr, $w:expr) => { *IS.as_ptr().add($k as usize) & $w != 0 }; }
/// Position and level of a waiting entry.
macro_rules! pos { ($t:expr) => { *($t).cast::<u32>() as usize }; }
macro_rules! lv { ($t:expr) => { *($t).cast::<u32>().add(1) }; }

/// Events keep positions in 24 bits.
const MOST: usize = 1 << 24;

#[inline(always)]
unsafe fn shl4(v: V) -> V {
    unsafe { and(_mm256_slli_epi16::<4>(v), b(0xF0)) }
}

impl Rh {
    pub fn reserve(&mut self, n: usize) {
        if self.pending.len() < n + 64 {
            self.pending = vec![0; n + 64];
            self.frames = vec![Frame { fp: std::ptr::null_mut(), kind: 0 }; n + 16];
            self.lanes = vec![c::SEMI; n + 320];
            self.events = vec![0; n + 256];
            self.masks = vec![0; n / 64 + 4];
            self.ranks = vec![0; n / 64 + 4];
        }
    }

    fn set_up(&mut self, t: &Tape, out: &mut Out) {
        assert!(out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64 && t.n < MOST - 64);
        self.reserve(t.n);
        self.role = out.role.as_mut_ptr();
        self.link = out.link.as_mut_ptr();
        self.code = self.lanes[64..].as_mut_ptr();
        self.k = t.padded_kinds();
        self.spans = t.spans.as_ptr();
        self.src = t.src.as_ptr();
        self.n = t.n;
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        self.set_up(t, out);
        self.err = NO;
        self.cover = NO;
        self.ctx = if t.module { AWAIT_CTX } else { 0 };
        self.fs = self.frames.as_mut_ptr();
        // Links written for nobody go to a slot behind the last token.
        self.pending[..8].fill(t.n as u64 + 60);
        // SAFETY: all lanes were checked to be long enough; the lanes end in `EOF`, which every loop stops at.
        unsafe {
            self.top = self.pending.as_mut_ptr().add(7);
            self.scan();
            self.run::<true>(0, PROGRAM);
            if self.cover != NO {
                let c = self.cover as usize;
                self.fail(c);
            }
        }
        if self.err != NO { Err(self.err as usize) } else { Ok(()) }
    }

    /// The first pass alone, for measuring.
    pub fn first_pass(&mut self, t: &Tape, out: &mut Out) {
        self.set_up(t, out);
        unsafe { self.scan() }
    }
    pub fn code_at(&self, i: usize) -> u8 {
        self.lanes[64 + i]
    }
    pub fn is_event(&self, i: usize) -> bool {
        self.masks[i / 64] >> (i % 64) & 1 != 0
    }

    /// Classes, near ends, flat brackets, events.
    #[inline(never)]
    unsafe fn scan(&mut self) {
        unsafe {
            let (k, n, role, link) = (self.k, self.n, self.role, self.link);
            let code = self.code;
            let mask_out = self.masks.as_mut_ptr();
            let rank_out = self.ranks.as_mut_ptr();
            let mut out = self.events.as_mut_ptr();
            let first_out = out;
            let mut key = [0u8; TEMP];
            let mut lim = [0u8; TEMP];
            let (key, lim) = (key.as_mut_ptr(), lim.as_mut_ptr());
            let hi = b(0x80);
            let (e0, e1) = (row(ENDS.as_ptr()), row(ENDS.as_ptr().add(16)));
            let (u0, u1) = (row(UNTIL.as_ptr()), row(UNTIL.as_ptr().add(16)));
            let opens = row(OPENS.as_ptr());
            let mut before = b(c::SEMI);
            let mut depth = zero();
            let mut run = zero();
            let (mut a, mut i) = (0, 0);
            let mut dist = [0u8; 64];
            let dist = dist.as_mut_ptr();
            let ramp = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
            let eight = _mm256_set1_epi32(8);
            let mut at = ramp;
            // Position and class of an event: `position << 8 | class`.
            let mut word = zero();
            while i <= n {
                let from = i;
                let to = (i + CHUNK).min((n + 64) & !63);
                while a < to + 32 {
                    let r = Self::classes(k.add(a));
                    // `++` ends an operand if one ends in front of it.
                    let r = or(r, and(and(eq(r, b(c::INCDEC)), prev1(r, before)), hi));
                    let ended = and(prev1(r, before), hi);
                    before = r;
                    let code0 = or(andnot(hi, r), ended);
                    // Without an operand in front, `+` and `-` are prefix operators.
                    let v = add(code0, and(eq(code0, b(c::ADD)), b(c::UNOP - c::ADD)));
                    sv(code.add(a), v);
                    let x = andnot(hi, v);
                    let open = eq(min(x, b(3)), x);
                    let y = sub(x, b(c::RP));
                    let close = eq(min(y, b(3)), y);
                    let d = sum(sub(close, open), &mut run);
                    let front = prev1(d, depth);
                    depth = d;
                    // What starts a statement or an operand right behind an operand ends everything. A brace does not: it may
                    // be the body of a function.
                    let y = sub(v, b(E | c::UNOP));
                    let starts = andnot(eq(v, b(E | c::TPL)), eq(min(y, b(c::EXTENDS - c::UNOP)), y));
                    let at = adds(x, b(96));
                    let half = up::<3>(at);
                    let level = sel(shuf(e0, at), shuf(e1, at), half);
                    let level = sel(level, b(14), starts);
                    let bound = sel(shuf(u0, at), shuf(u1, at), half);
                    sv(key.add(a - from), sub(or(shl4(front), b(15)), level));
                    sv(lim.add(a - from), sub(or(shl4(d), b(13)), bound));
                    let r = add(x, and(eq(x, b(c::CM)), b(SEP - c::CM)));
                    let pick = or(x, and(_mm256_srli_epi16::<5>(v), b(4)));
                    // Behind the last token there is less room in the caller's lane.
                    sv(role.add(a.min(n + 32)), add(r, and(open, shuf(opens, pick))));
                    a += 32;
                }
                while i < to {
                    let (mut seen, mut opened, mut closed, mut kinds, mut ended) = (0u64, 0u64, 0u64, 0u64, 0u64);
                    for half in 0..2 {
                        let i = i + half * 32;
                        let v = ld(code.add(i));
                        let l = ld(lim.add(i - from));
                        let mut best = zero();
                        let mut j = K;
                        while j > 0 {
                            // Positive where the token at distance `j` ends it
                            let t = sub(l, ld(key.add(i - from + j)));
                            best = _mm256_max_epi8(best, _mm256_sign_epi8(b((K + 1 - j) as u8), t));
                            j -= 1;
                        }
                        let far = eq(best, zero());
                        sv(dist.add(half * 32), andnot(far, sub(b((K + 1) as u8), best)));
                        let y = sub(v, b(c::TPL));
                        let leaf = eq(min(y, b(c::THIS - c::TPL)), y);
                        let y = sub(v, b(E | c::OROR));
                        let op = or(eq(min(y, b(c::MUL - c::OROR)), y), eq(v, b(c::UNOP)));
                        let name = and(ld(code.add(i + 1)), b(0x7F));
                        let dot = and(eq(and(v, b(0xFE)), b(E | c::DOT)), eq(name, b(c::NAME)));
                        let name = eq(andnot(hi, v), b(c::NAME));
                        let done = or(or(leaf, andnot(far, op)), or(dot, name));
                        let sh = half * 32;
                        seen |= (mask(done) as u64) << sh;
                        opened |= (mask(eq(and(v, b(0xFE)), hi)) as u64) << sh;
                        closed |= (mask(eq(and(v, b(0x7E)), b(c::RP))) as u64) << sh;
                        kinds |= (mask(up::<7>(v)) as u64) << sh;
                        ended |= (mask(v) as u64) << sh;
                    }
                    // Brackets behind an operand with nothing but settled tokens inside: a carry from behind the opener runs
                    // to the first event, which has to be the closer.
                    let start = opened << 1;
                    let stop = start.wrapping_add(seen) & !seen;
                    let good = closed & (ended | start & !kinds);
                    let fits = _pext_u64(good, stop) & !(_pext_u64(kinds, stop) ^ _pext_u64(kinds << 1, start));
                    let flat_open = _pdep_u64(fits, start) >> 1;
                    let flat_close = _pdep_u64(fits, stop);
                    let events = !seen & !(flat_open | flat_close);
                    let w = i / 64;
                    *mask_out.add(w) = events;
                    *rank_out.add(w) = out.offset_from(first_out) as u32;
                    for g in 0..8 {
                        let to = _mm256_cvtepu8_epi32(_mm_loadl_epi64(dist.add(g * 8).cast()));
                        _mm256_storeu_si256(link.add(i + g * 8).cast(), _mm256_add_epi32(to, at));
                        at = _mm256_add_epi32(at, eight);
                    }
                    let (mut o, mut e) = (flat_open, flat_close);
                    // Without a pair left this writes behind the 64, where the next round writes again.
                    if likely(i + 64 <= n) {
                        for _ in 0..4 {
                            let (x, y) = (i + _tzcnt_u64(o) as usize, i + _tzcnt_u64(e) as usize);
                            *link.add(x) = y as u32;
                            *link.add(y) = x as u32;
                            o = _blsr_u64(o);
                            e = _blsr_u64(e);
                        }
                    }
                    while unlikely(e != 0) {
                        let (x, y) = (i + _tzcnt_u64(o) as usize, i + _tzcnt_u64(e) as usize);
                            *link.add(x) = y as u32;
                            *link.add(y) = x as u32;
                        o = _blsr_u64(o);
                        e = _blsr_u64(e);
                    }
                    let mut m = events;
                    for g in 0..8 {
                        let bits = m as u8 as usize;
                        m >>= 8;
                        let pick = _mm_loadl_epi64(BITS.as_ptr().add(bits).cast());
                        let class = _mm256_cvtepu8_epi32(_mm_shuffle_epi8(_mm_loadl_epi64(code.add(i + g * 8).cast()), pick));
                        let place = _mm256_slli_epi32::<8>(_mm256_cvtepu8_epi32(pick));
                        _mm256_storeu_si256(out.cast(), _mm256_or_si256(class, _mm256_add_epi32(place, word)));
                        word = _mm256_add_epi32(word, _mm256_set1_epi32(8 << 8));
                        out = out.add(bits.count_ones() as usize);
                    }
                    i += 64;
                }
                sv(key, ld(key.add(to - from)));
                sv(lim, ld(lim.add(to - from)));
            }
        }
    }
    #[inline(always)]
    unsafe fn classes(k: *const u8) -> V {
        unsafe {
            let x = ld(k);
            let before = ld(k.sub(1));
            let dot = or(eq(before, b(Dot)), eq(before, b(OptionalChain)));
            // Identifiers and private names, plain or escaped, and keywords
            let y = and(x, b(!16));
            let name = or(or(eq(y, b(Ident)), eq(y, b(PrivateIdent))), x);
            sel(lut_kind(&RC, x), b(E | c::NAME), and(dot, name))
        }
    }

    /// The roles `scan` gave, again, for tokens that are read a second time.
    #[inline(never)]
    unsafe fn again(&mut self, from: usize, to: usize) {
        unsafe {
            for i in from..to {
                let v = *self.code.add(i);
                let x = v & !E;
                let r = if x <= c::TH { x + OPENS[(x | (v >> 5 & 4)) as usize] } else if x == c::CM { SEP } else { x };
                set!(self, i, r);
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

    // ------------------------------------------------------------------------------------------ the loop

    /// The first event at or behind token `p`.
    #[inline(always)]
    unsafe fn seek(&self, p: usize) -> *mut u32 {
        unsafe {
            let w = p / 64;
            let below = _bzhi_u64(*self.masks.as_ptr().add(w), (p % 64) as u32);
            self.events.as_ptr().cast_mut().add(*self.ranks.as_ptr().add(w) as usize + below.count_ones() as usize)
        }
    }

    /// With `STMTS`: statements, as `mode` says. Without: one expression, or one bracket group from its opener; `mode` is
    /// the kind of frame. Returns the position behind what was read.
    #[inline(never)]
    unsafe fn run<const STMTS: bool>(&mut self, at: usize, mode: u32) -> usize {
        unsafe {
            let role = self.role;
            let link = self.link;
            let code = self.code;
            let nobody = self.n as u64 + 60;
            let mut ev = self.seek(at);
            let mut fs = self.fs;
            // The last waiting entry, the entry below the current expression, its frame.
            let (outer, outer_fs) = (self.top, self.fs);
            let mut top = outer.add(1);
            let mut fp = top;
            let mut kind = mode;
            // Where the current statement starts.
            let mut first = at;
            let mut w = *ev;
            if STMTS {
                *top = match mode {
                    BLOCK_BODY => at as u64,
                    SINGLE => (STOP as u64) << 32 | nobody,
                    _ => nobody,
                };
                kind = K_STMT;
                if mode == BLOCK_BODY {
                    first += 1;
                    ev = ev.add(1);
                }
            } else {
                first = usize::MAX;
                if kind as u8 != 0xFF {
                    if (w >> 8) as usize != at {
                        // Settled by `scan`
                        return *link.add(at) as usize + 1;
                    }
                    *top = at as u64;
                    ev = ev.add(1);
                    *fs = Frame { fp, kind: K_DONE };
                    fs = fs.add(1);
                } else {
                    *top = nobody;
                    let x = *code.add(at);
                    if unlikely(x >= E) {
                        // Behind `of`, which is a name to `scan`
                        if x.wrapping_sub(e::ID) <= e::THIS - e::ID {
                            ev = ev.add(1);
                        } else if GOES_ON[x as usize] {
                            if !self.starts(at, ev) {
                                return self.fail(at);
                            }
                        } else {
                            *ev &= !(E as u32);
                        }
                    }
                }
            }

            macro_rules! leave { ($q:expr) => {{
                let q = $q;
                self.top = outer;
                self.fs = outer_fs;
                return q;
            }}; }
            macro_rules! put { ($i:expr, $e:expr) => { *link.add($i) = $e as u32 }; }
            macro_rules! wait { ($level:expr, $i:expr) => {{
                top = top.add(1);
                *top = ($level as u64) << 32 | ($i) as u64;
            }}; }
            // Operators that hold at least as tightly as `level` end at `at`.
            macro_rules! pop { ($level:expr, $at:expr) => {
                while lv!(top) >= $level as u32 {
                    put!(pos!(top), $at);
                    top = top.sub(1);
                }
            }; }
            // Everything that waits in this frame, its opener included, ends at `at`.
            macro_rules! resolve { ($at:expr) => {{
                let at = $at;
                put!(pos!(top), at);
                put!(pos!(top.sub(1)), at);
                put!(pos!(top.sub(2)), at);
                if unlikely(top > fp.add(2)) {
                    let mut t = top.sub(3);
                    while t >= fp {
                        put!(pos!(t), at);
                        t = t.sub(1);
                    }
                }
            }}; }
            macro_rules! open { ($kind:expr, $i:expr) => {{
                *fs = Frame { fp, kind };
                fs = fs.add(1);
                top = top.add(1);
                *top = ($i) as u64;
                fp = top;
                kind = $kind;
            }}; }
            macro_rules! shut { () => {{
                top = fp.sub(1);
                fs = fs.sub(1);
                fp = (*fs).fp;
                kind = (*fs).kind;
            }}; }
            // Calls something that may use the stacks.
            macro_rules! call { ($($e:tt)+) => {{
                self.top = top;
                self.fs = fs;
                self.$($e)+
            }}; }
            macro_rules! event { ($i:expr, $class:expr) => { *ev == (($i) << 8) as u32 | $class as u32 }; }

            if !STMTS && kind == K_OBJ {
                w = (at << 8) as u32 | MEMBER as u32;
            } else {
                w = *ev;
                ev = ev.add(1);
            }
            'next: loop {
                macro_rules! next { () => {{
                    w = *ev;
                    ev = ev.add(1);
                    continue 'next;
                }}; }
                // Operators that wait may end at one that `scan` settled, between `q` and the next event.
                macro_rules! settle { ($q:expr) => {
                    if unlikely(lv!(top) >= INFIX) {
                        top = self.settle($q, (*ev >> 8) as usize, top);
                    }
                }; }
                // An operand that was read elsewhere ends before `q`.
                macro_rules! done { ($q:expr) => {{
                    let q = $q;
                    ev = self.seek(q);
                    settle!(q);
                    next!()
                }}; }
                // A statement starts at `q`, `ev` is the event at `q` or the one behind.
                macro_rules! start { ($q:expr) => {{
                    let q = $q;
                    let x = *code.add(q);
                    first = q;
                    // Behind a bracket a plain operand is an event, but needs nothing.
                    ev = ev.add((x.wrapping_sub(e::ID) <= e::THIS - e::ID) as usize);
                    if unlikely(GOES_ON[x as usize]) && !self.starts(q, ev) {
                        leave!(self.fail(q));
                    }
                    next!()
                }}; }
                // A statement ends before `q`. What waits for that: `return`, `var`, `else`, a loop.
                macro_rules! end { ($q:expr) => {{
                    let q = $q;
                    put!(pos!(top), q);
                    top = top.sub((lv!(top) == PLAIN) as usize);
                    if unlikely(lv!(top) != 0) {
                        loop {
                            let level = lv!(top);
                            if level == 0 {
                                break;
                            }
                            if level == STOP {
                                leave!(q);
                            }
                            if level == IF_THEN && *code.add(q) & !E == c::ELSE {
                                *top.cast::<u32>().add(1) = PLAIN;
                                wait!(PLAIN, q);
                                ev = ev.add(1);
                                first = q + 1;
                                fp = top;
                                kind = K_STMT;
                                next!();
                            }
                            put!(pos!(top), q);
                            top = top.sub(1);
                        }
                    }
                    fp = top;
                    kind = K_STMT;
                }}; }
                macro_rules! end_block { ($q:expr) => {{
                    let q = $q;
                    ev = self.seek(q);
                    end!(q);
                    start!(q)
                }}; }
                // The token at `q` does not continue the expression, a line break has to end the statement. `ev` is the event
                // at `q` or the one behind.
                macro_rules! other { ($q:expr) => {{
                    let q = $q;
                    resolve!(q);
                    if kind & TOP << 8 == 0 {
                        leave!(self.fail(q));
                    }
                    if !STMTS {
                        leave!(q);
                    }
                    top = fp;
                    if !self.nl(q) {
                        leave!(self.fail(q));
                    }
                    end!(q);
                    start!(q)
                }}; }
                // Behind an arrow function with braces, `yield` or `a++`: a comma or an end.
                macro_rules! whole { ($q:expr) => {{
                    let q = $q;
                    ev = self.seek(q);
                    let x = *code.add(q) & !E;
                    if x == c::CM || x.wrapping_sub(c::CASE) <= c::TM - c::CASE {
                        next!()
                    }
                    self.cut(q);
                    other!(q)
                }}; }
                macro_rules! arrow { ($p:expr) => {{
                    let p = $p;
                    if self.nl(p) {
                        leave!(self.fail(p));
                    }
                    if *code.add(p + 1) != c::LC {
                        wait!(LOW, p);
                        ev = self.seek(p + 1);
                        next!()
                    }
                    let q = call!(body(p + 1, self.ctx & AWAIT_CTX));
                    put!(p, q);
                    whole!(q)
                }}; }
                // An object member starts at `q`.
                macro_rules! key { ($q:expr) => {{
                    let q = $q;
                    if likely(event!(q + 1, e::COLON) && is!(k!(self, q), KEYISH)) {
                        role.add(q).cast::<u16>().write_unaligned(KEY as u16 | (PROP_COLON as u16) << 8);
                        wait!(LOW, q + 1);
                        ev = ev.add(1);
                        next!()
                    }
                    let q = call!(property(q));
                    if !matches!(*code.add(q) & !E, c::CM | c::RC) {
                        leave!(self.fail(q));
                    }
                    ev = self.seek(q);
                    next!()
                }}; }
                // A declarator starts at `q`: `a =`, `a,`, `a;` or a pattern.
                macro_rules! declarator { ($q:expr) => {{
                    let mut q = $q;
                    if likely(*role.add(q) == c::ID) {
                        *role.add(q) = BIND;
                        q += 1;
                    } else {
                        q = call!(binding_rare(q));
                        ev = self.seek(q);
                    }
                    if likely(event!(q, e::EQ)) {
                        *role.add(q) = INIT;
                        wait!(LOW, q);
                        ev = ev.add(1);
                        next!()
                    }
                    let x = *code.add(q) & !E;
                    if x == c::CM || x.wrapping_sub(c::CASE) <= c::TM - c::CASE {
                        next!()
                    }
                    ev = self.seek(q);
                    self.cut(q);
                    other!(q)
                }}; }
                // A closer that fits its frame.
                macro_rules! close { ($p:expr) => {{
                    let p = $p;
                    resolve!(p);
                    if unlikely(kind as u8 != w as u8 & !E) {
                        if !STMTS && kind & TOP << 8 != 0 {
                            leave!(p);
                        }
                        leave!(self.fail(p));
                    }
                    put!(p, pos!(fp));
                    let was = kind;
                    shut!();
                    if STMTS && was & HEADED << 8 != 0 {
                        if *code.add(p + 1) & !E == c::LC {
                            end_block!(call!(block(p + 1, BLOCK)))
                        }
                        start!(p + 1)
                    }
                    if !STMTS && kind == K_DONE {
                        leave!(p + 1);
                    }
                    settle!(p + 1);
                    next!()
                }}; }

                let p = (w >> 8) as usize;
                #[cfg(feature = "trace")]
                self.trace.push((ev.offset_from(self.events.as_ptr()) as u32 - 1, w));
                // Statements start here, nowhere else.
                macro_rules! statement { () => {
                    if unlikely(p != first) {
                        if w as u8 >= E {
                            ev = ev.sub(1);
                            other!(p)
                        }
                        leave!(self.fail(p));
                    }
                }; }
                match w as u8 {
                    e::CM => {
                        resolve!(p);
                        top = fp.add(1);
                        *top = (LOW as u64) << 32 | p as u64;
                        if likely(kind & LIST << 8 != 0) {
                            next!()
                        }
                        if kind & OBJ << 8 != 0 {
                            key!(p + 1)
                        }
                        if STMTS && kind == K_DECL {
                            *role.add(p) = DSEP;
                            declarator!(p + 1)
                        }
                        if kind & COMMA_ENDS << 8 != 0 {
                            leave!(if kind & TOP << 8 != 0 { p } else { self.fail(p) });
                        }
                        if kind == K_GROUP && matches!(*code.add(p + 1), c::RP | c::SPREAD) {
                            // Only legal in front of `=>`: the group is read again as parameters.
                            let open = pos!(fp);
                            shut!();
                            if lv!(top) >= INFIX || !self.front(open) {
                                leave!(self.fail(p));
                            }
                            self.regroup(open, p);
                            let q = call!(arrow_head(open));
                            arrow!(q)
                        }
                        *role.add(p) = SEQ;
                        next!()
                    }
                    c::CM => {
                        // `[a, , b]`
                        if kind != K_ARRAY || !(p - 1 == pos!(fp) || *role.add(p - 1) == SEP) {
                            leave!(self.fail(p));
                        }
                        resolve!(p);
                        top = fp.add(1);
                        *top = (LOW as u64) << 32 | p as u64;
                        next!()
                    }
                    e::SEMI => {
                        resolve!(p);
                        if unlikely(kind & TOP << 8 == 0) {
                            leave!(self.fail(p));
                        }
                        if !STMTS {
                            leave!(p);
                        }
                        top = fp;
                        if unlikely(p == first) {
                            *role.add(p) = EMPTY;
                        }
                        end!(p + 1);
                        first = p + 1;
                        next!()
                    }
                    c::SEMI => {
                        if p != first {
                            leave!(self.fail(p));
                        }
                        *role.add(p) = EMPTY;
                        end!(p + 1);
                        first = p + 1;
                        next!()
                    }
                    e::RP | e::RB => close!(p),
                    c::RP | c::RB => {
                        // `f(a, )`, `[]`
                        if kind & LIST << 8 == 0 || !(p - 1 == pos!(fp) || *role.add(p - 1) == SEP) {
                            leave!(self.fail(p));
                        }
                        close!(p)
                    }
                    e::LP => {
                        open!(K_ARGS, p);
                        next!()
                    }
                    e::LB => {
                        open!(K_INDEX, p);
                        next!()
                    }
                    c::LB => {
                        open!(K_ARRAY, p);
                        next!()
                    }
                    c::LP => {
                        let q = *link.add(p) as usize;
                        if q > p && *code.add(q + 1) & !E == c::ARROW || *code.add(p + 1) == c::SPREAD {
                            if lv!(top) >= INFIX || !self.front(p) {
                                leave!(self.fail(p));
                            }
                            let q = call!(arrow_head(p));
                            arrow!(q)
                        }
                        open!(K_GROUP, p);
                        next!()
                    }
                    x @ (e::EQ | e::ASOP) => {
                        if lv!(top) >= INFIX {
                            leave!(self.fail(p));
                        }
                        let last = *role.add(p - 1);
                        // The target is alone: `a`, `a.b`, or a longer one
                        let start = p - if last == c::NAME { 3 } else { 1 };
                        let plain = (*code.add(start) & !E).wrapping_sub(c::ID) <= c::SUPER - c::ID;
                        if unlikely(!(plain && FRONT[*code.add(start).sub(1) as usize & 0x7F])) && !self.lone(p) {
                            leave!(self.fail(p));
                        }
                        if !(last == c::ID || last == c::NAME && x == e::EQ)
                            && !(last == c::RB && *role.add(*link.add(p - 1) as usize) == INDEX)
                        {
                            call!(target_of(p, x & !E));
                        }
                        wait!(LOW, p);
                        next!()
                    }
                    c::VAR | e::VAR => {
                        statement!();
                        wait!(PLAIN, p);
                        fp = top;
                        kind = K_DECL;
                        declarator!(p + 1)
                    }
                    x @ (c::IF | c::WHILE | c::WITH | e::IF | e::WHILE | e::WITH) => {
                        statement!();
                        if *code.add(p + 1) != c::LP {
                            leave!(self.fail(p + 1));
                        }
                        wait!(if x & !E == c::IF { IF_THEN } else { PLAIN }, p);
                        fp = top;
                        *role.add(p + 1) = HEAD;
                        open!(K_HEAD, p + 1);
                        ev = ev.add(1);
                        next!()
                    }
                    c::RETURN | e::RETURN => {
                        statement!();
                        let y = *code.add(p + 1);
                        if matches!(y, c::SEMI | c::RC | c::EOF) || self.nl(p + 1) {
                            let q = self.semicolon(p + 1);
                            put!(p, q);
                            end_block!(q)
                        }
                        wait!(PLAIN, p);
                        fp = top;
                        next!()
                    }
                    c::LC | e::LC => {
                        if p == first {
                            end_block!(call!(block(p, BLOCK)))
                        }
                        if w as u8 >= E {
                            self.cut(p);
                            ev = ev.sub(1);
                            other!(p)
                        }
                        *role.add(p) = OBJECT;
                        open!(K_OBJ, p);
                        key!(p + 1)
                    }
                    MEMBER => key!(p + 1),
                    c::FN | e::FN => {
                        if p == first {
                            end_block!(call!(function(p, p, FN_DECL, 0)))
                        }
                        if w as u8 >= E {
                            ev = ev.sub(1);
                            other!(p)
                        }
                        done!(call!(function(p, p, FN_EXPR, 0)))
                    }
                    x @ (c::RC | e::RC) => {
                        if kind & OBJ << 8 != 0 {
                            if x < E && !(p - 1 == pos!(fp) || *role.add(p - 1) == SEP) {
                                leave!(self.fail(p));
                            }
                            close!(p)
                        }
                        if p != first {
                            // The last statement has no semicolon.
                            resolve!(p);
                            if x < E || kind & TOP << 8 == 0 {
                                leave!(self.fail(p));
                            }
                            if !STMTS {
                                leave!(p);
                            }
                            top = fp;
                            end!(p);
                        }
                        if lv!(top) != 0 || mode > CLAUSE {
                            leave!(self.fail(p));
                        }
                        if mode == CLAUSE {
                            leave!(p);
                        }
                        let open = pos!(top);
                        put!(open, p);
                        put!(p, open);
                        leave!(p + 1);
                    }
                    c::EOF | e::EOF => {
                        if p != first {
                            resolve!(p);
                            if (w as u8) < E || kind & TOP << 8 == 0 {
                                leave!(self.fail(p));
                            }
                            if !STMTS {
                                leave!(p);
                            }
                            top = fp;
                            end!(p);
                        }
                        leave!(if mode == PROGRAM && lv!(top) == 0 { p } else { self.fail(p) });
                    }
                    e::COLON => {
                        resolve!(p);
                        if kind & COND << 8 != 0 {
                            *role.add(p) = COND_C;
                            shut!();
                            wait!(LOW, p);
                            next!()
                        }
                        if !STMTS && kind & TOP << 8 != 0 {
                            leave!(p);
                        }
                        if STMTS && kind == K_STMT && p == first + 1 && is!(k!(self, first), IDENTISH) {
                            *role.add(first) = LABEL;
                            *role.add(p) = LABEL_COLON;
                            top = fp;
                            wait!(PLAIN, p);
                            fp = top;
                            first = p + 1;
                            next!()
                        }
                        leave!(self.fail(p));
                    }
                    e::QUES => {
                        pop!(INFIX, p);
                        open!(K_COND, p);
                        next!()
                    }
                    e::ID | e::STR | e::NUM | e::LIT | e::THIS => {
                        if p == first {
                            next!()
                        }
                        ev = ev.sub(1);
                        other!(p)
                    }
                    c::FOR | e::FOR => {
                        statement!();
                        let q = call!(for_head(p));
                        wait!(PLAIN, p);
                        fp = top;
                        if *code.add(q) & !E == c::LC {
                            end_block!(call!(block(q, BLOCK)))
                        }
                        ev = self.seek(q);
                        start!(q)
                    }
                    x @ (e::OROR..=e::IN) => {
                        let x = x & !E;
                        if !STMTS && x == c::IN && (kind >> 16) as u8 == NOIN {
                            resolve!(p);
                            leave!(p);
                        }
                        let level = if x == c::IN { c::REL } else { x };
                        pop!(level, p);
                        if *link.add(p) as usize == p {
                            wait!(level, p);
                            settle!(p + 1);
                        }
                        next!()
                    }
                    c::UNOP => {
                        wait!(UNARY_LV, p);
                        settle!(p + 1);
                        next!()
                    }
                    e::UNOP => {
                        if p != first {
                            ev = ev.sub(1);
                            other!(p)
                        }
                        if *link.add(p) as usize == p {
                            wait!(UNARY_LV, p);
                            settle!(p + 1);
                        }
                        next!()
                    }
                    e::ARROW => {
                        if lv!(top) >= INFIX {
                            leave!(self.fail(p));
                        }
                        if *role.add(p - 1) == c::RP {
                            let open = *link.add(p - 1) as usize;
                            if *role.add(open) != GROUP || !self.front(open) {
                                leave!(self.fail(p));
                            }
                            self.regroup(open, p);
                            let q = call!(arrow_head(open));
                            arrow!(q)
                        }
                        if *role.add(p - 1) != c::ID || !is!(k!(self, p - 1), IDENTISH) || !self.front(p - 1) {
                            leave!(self.fail(p));
                        }
                        *role.add(p - 1) = BIND;
                        arrow!(p)
                    }
                    c::SPREAD => {
                        if kind & LIST << 8 == 0 || !(p - 1 == pos!(fp) || *role.add(p - 1) == SEP) {
                            leave!(self.fail(p));
                        }
                        wait!(LOW, p);
                        next!()
                    }
                    e::TPL => {
                        *role.add(p) = TAGGED;
                        settle!(p + 1);
                        next!()
                    }
                    c::TPL => next!(),
                    e::TH => done!(call!(template(p, TAG_HEAD))),
                    e::DOT => {
                        if *code.add(p + 1) & !E != c::NAME {
                            leave!(self.fail(p + 1));
                        }
                        settle!(p + 1);
                        next!()
                    }
                    e::QDOT => {
                        if !matches!(*code.add(p + 1) & !E, c::NAME | c::LP | c::LB) {
                            leave!(self.fail(p + 1));
                        }
                        settle!(p + 1);
                        next!()
                    }
                    e::INCDEC => {
                        if self.nl(p) {
                            self.cut(p);
                            ev = ev.sub(1);
                            other!(p)
                        }
                        if !matches!(*role.add(p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
                            leave!(self.fail(p));
                        }
                        let x = *code.add(p + 1);
                        if matches!(x, e::LP | e::LB | e::TH | e::DOT | e::QDOT | e::INCDEC | e::TPL) {
                            ev = self.seek(p + 1);
                            self.cut(p + 1);
                            other!(p + 1)
                        }
                        settle!(p + 1);
                        next!()
                    }
                    e::POW => {
                        // Right associative, and nothing prefixed on its left
                        if lv!(top) >= UNARY_LV || *code.add(self.operand_start(p - 1)).sub(1) & !E == c::UNOP {
                            leave!(self.fail(p));
                        }
                        if *link.add(p) as usize == p {
                            wait!(c::POW, p);
                            settle!(p + 1);
                        }
                        next!()
                    }
                    e::TT | e::TM => {
                        resolve!(p);
                        if !STMTS && kind & TOP << 8 != 0 {
                            leave!(p);
                        }
                        leave!(self.fail(p));
                    }
                    x => {
                        let had = x >= E;
                        let x = x & !E;
                        if matches!(x, c::CASE | c::DEFAULT) {
                            statement!();
                            leave!(if mode == CLAUSE && lv!(top) == 0 { p } else { self.fail(p) });
                        }
                        if x == c::IN && *code.add(p).sub(1) & !E == c::PRIV {
                            w |= E as u32;
                            continue 'next;
                        }
                        if x < c::AWAIT && x != c::TH || x >= c::INCDEC && had || x == c::ERR {
                            leave!(self.fail(p));
                        }
                        if p == first {
                            if x == c::LET && {
                                let n = k!(self, p + 1);
                                is!(n, IDENTISH) || n == LBrace || n == LBracket
                            } {
                                *role.add(p) = VAR;
                                wait!(PLAIN, p);
                                fp = top;
                                kind = K_DECL;
                                declarator!(p + 1)
                            }
                            let q = call!(stmt_rare(p, x));
                            if q != EXPRESSION {
                                end_block!(q)
                            }
                        } else if had {
                            ev = ev.sub(1);
                            other!(p)
                        }
                        let free = lv!(top) < INFIX && self.front(p);
                        let q = call!(primary(p, x, free));
                        if q & WHOLE != 0 {
                            whole!(q & !WHOLE)
                        }
                        if q == p + 1 && matches!(x, c::LET | c::STATIC | c::YIELD | c::AWAIT) {
                            // A name after all: what `scan` thought of the next token is wrong.
                            let y = *code.add(q);
                            ev = self.seek(q);
                            if y == c::UNOP && matches!(k!(self, q), Plus | Minus) {
                                self.cut_at(q, c::ADD);
                                *role.add(q) = c::ADD;
                                ev = self.seek(q + 1);
                                pop!(c::ADD, q);
                                wait!(c::ADD, q);
                                settle!(q + 1);
                                next!()
                            }
                            if (*ev >> 8) as usize == q {
                                if y <= c::LB {
                                    *role.add(q) = if y == c::LP { CALL } else { INDEX };
                                }
                                w = *ev | E as u32;
                                ev = ev.add(1);
                                continue 'next;
                            }
                            other!(q)
                        }
                        done!(q)
                    }
                }
            }
        }
    }

    /// Operators that wait on the stack end at settled ones between `from` and `to`. Returns the top of the stack.
    #[cold]
    #[inline(never)]
    unsafe fn settle(&mut self, from: usize, to: usize, mut top: *mut u64) -> *mut u64 {
        unsafe {
            let mut i = from;
            while i < to && lv!(top) >= INFIX {
                let x = *self.code.add(i);
                if x & !E <= c::LB {
                    i = *self.link.add(i) as usize + 1;
                    continue;
                }
                if (e::OROR..=e::MUL).contains(&x) {
                    while lv!(top) >= (x & !E) as u32 {
                        link!(self, pos!(top), i);
                        top = top.sub(1);
                    }
                }
                i += 1;
            }
            top
        }
    }

    /// Whether an operand that starts at `i` may be all there is in front of `=` or `=>`.
    #[inline(always)]
    unsafe fn front(&self, i: usize) -> bool {
        unsafe {
            let x = *self.code.add(i).sub(1) & !E;
            let r = *self.role.add(i).sub(1);
            // `++` in front may be the end of the statement before, `await` a name, `in` part of a loop.
            FRONT[x as usize] || x == c::INCDEC && r != PREFIX || x == c::AWAIT && r == c::ID || x == c::IN && r == FOR_IN
        }
    }

    /// The first token of the operand that ends with token `i`, without prefix operators.
    #[inline(never)]
    unsafe fn operand_start(&self, mut i: usize) -> usize {
        unsafe {
            loop {
                match get!(self, i) {
                    NAME if i >= 2 && matches!(cls!(self, i - 1), c::DOT | c::QDOT) => i -= 2,
                    TAGGED => i -= 1,
                    c::INCDEC => i -= 1,
                    c::RP | c::RB | c::RC | c::TT => {
                        let open = *self.link.add(i) as usize;
                        match get!(self, open) {
                            CALL | INDEX | TAG_HEAD | NEWARGS => {
                                i = open - 1;
                                if cls!(self, i) == c::QDOT {
                                    i -= 1;
                                }
                            }
                            _ => return open,
                        }
                    }
                    _ => return i,
                }
            }
        }
    }
    /// Whether what stands before the `=` at `p` is not itself the right side of an operator.
    #[cold]
    #[inline(never)]
    unsafe fn lone(&self, p: usize) -> bool {
        unsafe {
            let start = self.operand_start(p - 1);
            self.front(start) || cls!(self, start - 1) == c::NEW
        }
    }

    /// A statement ends before `q` although nothing at `q` shows it: settled operators must not reach over it.
    #[cold]
    #[inline(never)]
    unsafe fn cut(&mut self, q: usize) {
        unsafe { self.cut_at(q, 0) }
    }
    /// The same for an operator at `q` that was not taken for one: all that hold at least as tightly as `level` end there.
    #[cold]
    #[inline(never)]
    unsafe fn cut_at(&mut self, q: usize, level: u8) {
        unsafe {
            let mut i = q;
            while i > 0 {
                i -= 1;
                let x = cls!(self, i);
                if (c::RP..=c::TT).contains(&x) {
                    i = (*self.link.add(i) as usize).min(i);
                    continue;
                }
                if x < c::OROR {
                    break;
                }
                if x <= c::UNOP && x >= level && *self.link.add(i) as usize > q {
                    link!(self, i, q);
                }
            }
        }
    }

    /// Token `q` starts a statement although an operand ends in front of it, and `scan` took it for the operand's
    /// continuation. `ev` is its event, if it has one.
    #[cold]
    #[inline(never)]
    unsafe fn starts(&mut self, q: usize, ev: *mut u32) -> bool {
        unsafe {
            let x = cls!(self, q);
            let own = (*ev >> 8) as usize == q;
            match x {
                c::LP | c::LB => {
                    set!(self, q, if x == c::LP { GROUP } else { ARRAY });
                    if !own && x == c::LP && *self.link.add(q) as usize == q + 1 && cls!(self, q + 2) != c::ARROW {
                        return false;
                    }
                }
                c::ADD => {
                    set!(self, q, UNARY);
                    *self.code.add(q) = c::UNOP;
                    if own {
                        *ev = (q << 8) as u32 | c::UNOP as u32;
                    } else {
                        let (mut i, mut depth) = (q + 1, 0);
                        loop {
                            let y = *self.code.add(i);
                            let z = y & !E;
                            if depth == 0 && i > q + 1 && ((c::CASE..=c::POW).contains(&z) || y >= e::UNOP && y <= e::EXTENDS && y != e::TPL) {
                                break;
                            }
                            depth += (z <= c::TH) as i32 - (c::RP..=c::TT).contains(&z) as i32;
                            i += 1;
                        }
                        link!(self, q, i);
                    }
                    return true;
                }
                c::TPL | c::TH | c::INCDEC => {}
                _ => return false,
            }
            if own {
                *ev = (q << 8) as u32 | x as u32;
            }
            true
        }
    }

    // ------------------------------------------------------------------------------------------ expressions, the rest

    /// An assignment expression, up to whatever ends it.
    #[inline(always)]
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.run::<false>(p, K_ONE) }
    }
    #[inline(always)]
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.run::<false>(p, K_SEQ) }
    }
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_ARGS) }
    }
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_ARRAY) }
    }
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_INDEX) }
    }
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_OBJ) }
    }
    /// `(a)` where no arrow function can be.
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_PAREN) }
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
                    if cls!(self, q) == c::POW {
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
                    if !matches!(cls!(self, p + 1), c::DOT | c::LP | c::LB) {
                        return self.fail(p + 1);
                    }
                    p + 1
                }
                c::IMPORT => {
                    if cls!(self, p + 1) == c::LP {
                        set!(self, p, IMPORT_CALL);
                        p + 1
                    } else if cls!(self, p + 1) == c::DOT {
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
            if cls!(self, q) != c::ARROW {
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
            let q = if cls!(self, p + 1) == c::LC {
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
            let x = cls!(self, p);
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
            if *self.masks.as_ptr().add(p / 64) >> (p % 64) & 1 == 0 {
                // Behind an operand for `scan`, and settled
                return *self.link.add(p) as usize + 1;
            }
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
                    if cls!(self, q) == c::ARROW {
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
                match cls!(self, p) {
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
            if cls!(self, p + 1) == c::DOT {
                set!(self, p, META);
                set!(self, p + 2, NAME);
                return p + 3;
            }
            let c = p + 1;
            let x = cls!(self, c);
            let mut q = match x {
                c::TPL | c::ID | c::STR | c::NUM | c::LIT | c::THIS => c + 1,
                c::LET | c::STATIC | c::ASYNC | c::AWAIT => {
                    set!(self, c, c::ID);
                    c + 1
                }
                c::NEW => self.new_expr(c),
                c::LP => {
                    set!(self, c, GROUP);
                    let e = self.seq(c + 1);
                    self.close(c, e, c::RP)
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
                c::IMPORT if cls!(self, c + 1) == c::DOT => {
                    set!(self, c, META);
                    set!(self, c + 2, NAME);
                    c + 3
                }
                c::TH => self.template(c, TPL_HEAD),
                _ => return self.fail(c),
            };
            loop {
                match cls!(self, q) {
                    c::DOT => {
                        if cls!(self, q + 1) != c::NAME {
                            return self.fail(q + 1);
                        }
                        q += 2;
                    }
                    c::LB => {
                        set!(self, q, INDEX);
                        q = self.index(q);
                    }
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
            let x = cls!(self, p);
            let q = match x {
                c::TPL..=c::THIS => p + 1,
                c::UNOP | c::ADD => {
                    set!(self, p, UNARY);
                    let q = self.operand(p + 1);
                    if cls!(self, q) == c::POW {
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
                match cls!(self, p) {
                    c::DOT => {
                        if cls!(self, p + 1) != c::NAME {
                            return self.fail(p + 1);
                        }
                        p += 2;
                    }
                    c::LP => {
                        set!(self, p, CALL);
                        p = self.args(p);
                    }
                    c::LB => {
                        set!(self, p, INDEX);
                        p = self.index(p);
                    }
                    c::QDOT => match cls!(self, p + 1) {
                        c::NAME => p += 2,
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
                // `a?.b += 1`, `new.target += 1`
                if p >= 2 && get!(self, p - 2) == QDOT || p >= 3 && get!(self, p - 3) == META {
                    self.fail(p);
                }
                return;
            }
            if matches!(last, c::RP | c::RB | c::RC) {
                let open = *self.link.add(p - 1) as usize;
                let what = get!(self, open);
                if what == INDEX {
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
            if last == NAME {
                if get!(self, end - 2) == QDOT || get!(self, start) == META && end == start + 3 {
                    self.fail(start);
                }
                return;
            }
            if matches!(last, c::RP | c::RB | c::RC) {
                let open = *self.link.add(end - 1) as usize;
                if get!(self, open) == INDEX {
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
                let x = cls!(self, p);
                if x == closer {
                    break;
                }
                if x == c::SPREAD {
                    set!(self, p, REST);
                    let q = self.target(p + 1);
                    link!(self, p, q);
                    p = q;
                } else if array {
                    if x != c::CM {
                        p = self.target(p);
                    }
                    if cls!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                } else {
                    let colon;
                    if x == c::LB {
                        colon = self.computed_key(p);
                    } else if cls!(self, p + 1) == c::COLON {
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
                        if cls!(self, colon) != c::COLON {
                            return self.fail(colon);
                        }
                        set!(self, colon, PROP_COLON);
                        p = self.target(colon + 1);
                    }
                    if cls!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                    if colon != 0 {
                        link!(self, colon, p);
                    }
                }
                link!(self, sep, p);
                if cls!(self, p) != c::CM {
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
            if likely(cls!(self, p) == c::ID) {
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
            match cls!(self, p) {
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
            const NAMES: [u8; 16] = [c::ID, SEP, c::ID, SEP, c::ID, SEP, c::ID, SEP, c::ID, SEP, c::ID, SEP, c::ID, SEP, c::ID, SEP];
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
                let x = cls!(self, p);
                if x == closer {
                    break;
                }
                if x == c::CM {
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
                    if cls!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                }
                link!(self, sep, p);
                if cls!(self, p) != c::CM {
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
                let x = cls!(self, p);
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
                    } else if cls!(self, p + 1) != c::COLON {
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
                        if cls!(self, colon) != c::COLON {
                            return self.fail(colon);
                        }
                        set!(self, colon, PROP_COLON);
                        p = self.binding(colon + 1);
                    }
                    if cls!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                    if colon != 0 {
                        link!(self, colon, p);
                    }
                }
                link!(self, sep, p);
                if cls!(self, p) != c::CM {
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
            let x = cls!(self, p);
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
            self.run::<true>(open, BLOCK_BODY)
        }
    }
    #[inline(always)]
    unsafe fn stmt(&mut self, p: usize) -> usize {
        unsafe { self.run::<true>(p, SINGLE) }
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
                    if cls!(self, q) != c::WHILE {
                        return self.fail(q);
                    }
                    set!(self, q, DO_WHILE);
                    let mut e = self.head(q + 1);
                    if cls!(self, e) == c::SEMI {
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
            if unlikely(cls!(self, p) != c::LP) {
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
                if cls!(self, q) == c::EQ {
                    set!(self, q, INIT);
                    let e = if noin { self.run::<false>(q + 1, K_ONE_NOIN) } else { self.one(q + 1) };
                    link!(self, q, e);
                    q = e;
                }
                link!(self, sep, q);
                if cls!(self, q) != c::CM {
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
            if cls!(self, open) == c::AWAIT {
                set!(self, open, FOR_AWAIT);
                open += 1;
            }
            if cls!(self, open) != c::LP {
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
                q = self.run::<false>(q, K_SEQ_NOIN);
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
                if cls!(self, q) != c::SEMI {
                    return self.fail(q);
                }
                set!(self, q, FOR_SEMI);
                q += 1;
                if cls!(self, q) != c::SEMI {
                    q = self.seq(q);
                }
                if cls!(self, q) != c::SEMI {
                    return self.fail(q);
                }
                set!(self, q, FOR_SEMI);
                q += 1;
                if cls!(self, q) != c::RP {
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
            if last == NAME || (last == c::ID && end == start + 1) {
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
            if cls!(self, p + 1) != c::LC {
                return self.fail(p + 1);
            }
            let mut q = self.block(p + 1, BLOCK);
            let mut ok = false;
            if cls!(self, q) == c::CATCH {
                let head = q;
                q += 1;
                if cls!(self, q) == c::LP {
                    set!(self, q, CATCH_HEAD);
                    let e = self.binding(q + 1);
                    q = self.close(q, e, c::RP);
                }
                if cls!(self, q) != c::LC {
                    return self.fail(q);
                }
                q = self.block(q, BLOCK);
                link!(self, head, q);
                ok = true;
            }
            if cls!(self, q) == c::FINALLY {
                let f = q;
                if cls!(self, q + 1) != c::LC {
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
            if cls!(self, open) != c::LC {
                return self.fail(open);
            }
            set!(self, open, SWITCH_BODY);
            let mut q = open + 1;
            loop {
                let clause = q;
                match cls!(self, q) {
                    c::CASE => q = self.seq(q + 1),
                    c::DEFAULT => {
                        set!(self, q, DEFAULT_CASE);
                        q += 1;
                    }
                    _ => break,
                }
                if cls!(self, q) != c::COLON {
                    return self.fail(q);
                }
                set!(self, q, CASE_COLON);
                q += 1;
                q = self.run::<true>(q, CLAUSE);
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
            if unlikely(cls!(self, open) != c::LP) {
                return self.fail(open);
            }
            set!(self, open, PARAMS);
            let old = self.ctx;
            self.ctx = inner;
            let q = self.params(open);
            if unlikely(cls!(self, q) != c::LC) {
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
            let x = cls!(self, q);
            if x != c::LC && x != c::EXTENDS {
                if !is!(k!(self, q), IDENTISH) {
                    return self.fail(q);
                }
                set!(self, q, BIND);
                q += 1;
            }
            if cls!(self, q) == c::EXTENDS {
                let e = self.operand(q + 1);
                link!(self, q, e);
                q = e;
            }
            if cls!(self, q) != c::LC {
                return self.fail(q);
            }
            let open = q;
            set!(self, open, CLASS_BODY);
            q += 1;
            loop {
                let x = cls!(self, q);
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
            if cls!(self, q) == c::LP {
                return self.params_and_body(q, inner);
            }
            if cls!(self, q) == c::EQ {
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
