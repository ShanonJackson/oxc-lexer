//! Recursive descent, third generation with a condensed list of tokens: `rz`, but the first pass drops the tokens that nothing is
//! decided about. A simple operand (`a`, `1`, `this`, `a.b.c`) becomes a bit in the class of the token behind it, "an operand ends in front of me".
//! What is left are the *events*, about one for two tokens: their classes and positions lie next to each other, so the parser no longer has to
//! know the length of an operand before it can look at what follows.
//!
//! * Every place in the grammar has a table: what to do about the next event, by its class. The table of the current place is the
//!   "return address": a step ends with a jump through it (`become`, a guaranteed tail call), so no step asks where it is.
//! * All state lives in registers; whatever is rare is in a function of its own and costs the frequent steps nothing.
//! * Blocks and functions are entries on the explicit stack. Only rare constructs still call each other.
//!
//! Needs the unstable features `explicit_tail_calls` and `rust_preserve_none_cc`.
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

const NO: u32 = u32::MAX;
/// Set in a position: a complete assignment expression ends there, no operator can follow.
const WHOLE: usize = 1 << 63;
/// Set in the class of an event: a simple operand, or the name behind a dot, is directly in front of it.
const E: u8 = 0x80;

/// Answer of `stmt_rare`: it is an expression.
const EXPRESSION: usize = usize::MAX;

pub struct Rk {
    role: *mut u8,
    link: *mut u32,
    cls: *mut u8,
    pos: *const u32,
    /// By 32 tokens: a bit for each one that is an event, and the number of events before them.
    rank: *const u64,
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
    classes: Vec<u8>,
    positions: Vec<u32>,
    ranks: Vec<u64>,
    #[cfg(feature = "trace")]
    pub trace: Vec<(usize, usize, u32)>,
}
impl Default for Rk {
    fn default() -> Self {
        use std::ptr::{null, null_mut};
        Self {
            role: null_mut(),
            link: null_mut(),
            cls: null_mut(),
            pos: null(),
            rank: null(),
            k: null(),
            spans: null(),
            src: null(),
            n: 0,
            err: NO,
            cover: NO,
            ctx: 0,
            top: null_mut(),
            pending: Vec::new(),
            classes: Vec::new(),
            positions: Vec::new(),
            ranks: Vec::new(),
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
/// Whether a token of this class is an operand of its own.
macro_rules! leaf { ($x:expr) => { ($x & 0x7F).wrapping_sub(c::TPL) <= c::THIS - c::TPL }; }

impl Rk {
    pub fn reserve(&mut self, n: usize) {
        if self.pending.len() < 4 * n + 64 {
            // At most four entries per token
            self.pending = vec![0; 4 * n + 64];
            self.classes = vec![0; n + 128];
            self.positions = vec![0; n + 128];
            self.ranks = vec![0; n / 32 + 8];
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        assert!(out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        self.reserve(t.n);
        self.role = out.role.as_mut_ptr();
        self.link = out.link.as_mut_ptr();
        self.cls = self.classes.as_mut_ptr();
        self.pos = self.positions.as_ptr();
        self.rank = self.ranks.as_ptr();
        self.k = t.padded_kinds();
        self.spans = t.spans.as_ptr();
        self.src = t.src.as_ptr();
        self.n = t.n;
        self.err = NO;
        self.cover = NO;
        self.ctx = if t.module { AWAIT_CTX } else { 0 };
        // Links written for nobody go to a slot behind the last token.
        self.pending[..8].fill(t.n as u64 + 60);
        // SAFETY: all lanes were checked to be long enough; the lanes end in `EOF`, which every loop stops at.
        unsafe {
            self.top = self.pending.as_mut_ptr().add(7);
            if !Self::scan(self.k, self.role, self.cls, self.positions.as_mut_ptr(), self.ranks.as_mut_ptr(), self.n) {
                return Err(self.dot());
            }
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
        unsafe { Self::scan(t.padded_kinds(), out.role.as_mut_ptr(), self.classes.as_mut_ptr(), self.positions.as_mut_ptr(), self.ranks.as_mut_ptr(), t.n) };
    }

    /// Classes of all tokens, names behind a dot recognised, and the list of events. False if something else than a name follows a dot.
    #[inline(never)]
    unsafe fn scan(k: *const u8, role: *mut u8, cls: *mut u8, pos: *mut u32, rank: *mut u64, n: usize) -> bool {
        unsafe {
            use crate::simd::b;
            let mut before = _mm256_setzero_si256();
            let mut bad = _mm256_setzero_si256();
            let mut count = 0;
            let mut i = 0;
            while i < n + 8 {
                let x = ld(k.add(i));
                let last = ld(k.add(i).sub(1));
                // Identifiers and private names, plain or escaped, and keywords
                let y = and(x, b(!16));
                let word = or(or(eq(y, b(Ident)), eq(y, b(PrivateIdent))), _mm256_cmpgt_epi8(_mm256_setzero_si256(), x));
                let dot = eq(last, b(Dot));
                bad = or(bad, _mm256_andnot_si256(word, dot));
                let name = and(dot, word);
                let other_name = and(eq(last, b(OptionalChain)), word);
                let c = sel(sel(lut_kind(&RC, x), b(c::NAME), name), b(c::QNAME), other_name);
                sv(role.add(i), c);
                let y = sub(c, b(c::TPL));
                let leaf = eq(min(y, b(c::THIS - c::TPL)), y);
                let names = or(name, other_name);
                let ends = or(leaf, names);
                // An operand or name is directly in front.
                let e = _mm256_alignr_epi8::<15>(ends, _mm256_permute2x128_si256::<0x21>(before, ends));
                before = ends;
                // Nothing is decided about names, operands that do not follow another one, and the dots in between.
                let quiet = or(or(names, _mm256_andnot_si256(e, leaf)), and(e, eq(c, b(c::DOT))));
                let mut classes = [0u64; 4];
                let mut events = [0u64; 4];
                sv(classes.as_mut_ptr().cast(), or(c, and(e, b(E))));
                let event = eq(quiet, _mm256_setzero_si256());
                sv(events.as_mut_ptr().cast(), event);
                *rank.add(i / 32) = count as u64 | (_mm256_movemask_epi8(event) as u32 as u64) << 32;
                let base = _mm256_set1_epi32(i as i32);
                for g in 0..4 {
                    let m = events[g];
                    cls.add(count).cast::<u64>().write_unaligned(_pext_u64(classes[g], m));
                    let at = _pext_u64(0x0706_0504_0302_0100 + 0x0808_0808_0808_0808 * g as u64, m);
                    _mm256_storeu_si256(pos.add(count).cast(), _mm256_add_epi32(base, _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(at as i64))));
                    count += m.count_ones() as usize / 8;
                }
                i += 32;
            }
            for j in 0..32 {
                *role.add(n + j) = c::EOF;
            }
            _mm256_testz_si256(bad, bad) != 0
        }
    }
    /// Where a dot has no name behind it.
    #[cold]
    unsafe fn dot(&self) -> usize {
        unsafe { (1..self.n).find(|&i| get!(self, i) != c::NAME && k!(self, i - 1) == Dot).unwrap_or(self.n) }
    }
    /// Classes again for tokens that are read a second time.
    #[inline(never)]
    unsafe fn again(&mut self, from: usize, to: usize) {
        unsafe {
            for i in from..to {
                let mut v = RC[k!(self, i) as usize];
                let before = *self.k.add(i).sub(1);
                if (before == Dot || before == OptionalChain) && (is!(k!(self, i), NAMEISH) || matches!(k!(self, i), PrivateIdent | PrivateIdentEscaped)) {
                    v = if before == Dot { c::NAME } else { c::QNAME };
                }
                set!(self, i, v);
            }
            // The mark at the first token of a statement may be gone.
            for ev in self.seek(from.max(1))..self.seek(to) {
                let i = *self.pos.add(ev) as usize;
                let before = get!(self, i - 1);
                *self.cls.add(ev) = get!(self, i) | if leaf!(before) || matches!(before, c::NAME | c::QNAME) { E } else { 0 };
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
    s: *mut Rk,
    role: *mut u8,
    link: *mut u32,
    /// The events and which one is at hand.
    cls: *mut u8,
    pos: *const u32,
    ev: usize,
    /// The last waiting entry, and the entry that the current statement or bracket stands on.
    top: *mut u64,
    fp: *mut u64,
    /// What to do about the next event, by its class: the place in the grammar.
    tab: *const F,
    /// Position of the next statement for `unwind`, nothing otherwise.
    x: usize,
}
/// One step of the parser. Steps do not return, they jump to the next one.
type Step = unsafe extern "rust-preserve-none" fn(*mut Rk, *mut u8, *mut u32, *mut u8, *const u32, usize, *mut u64, *mut u64, *const F, usize) -> usize;
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct F(Step);

/// Parts of a table. An operand should start here and does not end in front of the event: the event itself starts it.
const B: usize = 0;
/// A simple operand was read, the event is behind it.
const A: usize = 128;
/// The event directly follows a closer, or another operand that took several steps.
const D: usize = 256;
/// The same, but there is an operand in between.
const C: usize = 384;
/// The event starts a statement, or follows a simple operand that starts one.
const R: usize = 512;
const S: usize = 640;
type T = [F; 768];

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
            s: *mut Rk, role: *mut u8, link: *mut u32, cls: *mut u8, pos: *const u32, ev: usize, top: *mut u64, fp: *mut u64, tab: *const F, x: usize,
        ) -> usize {
            #[allow(unused_mut)]
            let mut $z = St { s, role, link, cls, pos, ev, top, fp, tab, x };
            // Which step, in which place, and the event
            #[cfg(feature = "trace")]
            unsafe {
                (*s).trace.push(($name $(::<$($g),+>)? as Step as usize, tab as usize, ev as u32));
            }
            unsafe { $body }
        }
    };
}
/// For experiments: the second copy of this source (`rk2`) differs where this is asked.
const ALT: bool = module_path!().as_bytes()[module_path!().len() - 1] == b'2';
macro_rules! go { ($z:ident, $f:expr) => { become $f($z.s, $z.role, $z.link, $z.cls, $z.pos, $z.ev, $z.top, $z.fp, $z.tab, $z.x) }; }
/// Jumps by the class of the event at hand through one part of the table.
macro_rules! by_class { ($z:ident, $part:expr) => {{
    let a = *$z.cls.add($z.ev) as usize;
    $z.x = a;
    go!($z, (*$z.tab.add(a + $part)).0)
}}; }
/// On to the next event. An operand is due:
macro_rules! operand { ($z:ident) => {{ $z.ev += 1; by_class!($z, 0) }}; }
/// An operand has just ended:
macro_rules! after { ($z:ident) => {{ $z.ev += 1; by_class!($z, D) }}; }
/// A statement is due; `tab` is `T_STMT` and `fp` is `top`:
macro_rules! statement { ($z:ident) => {{ $z.ev += 1; by_class!($z, R) }}; }
/// The event does not continue the expression.
macro_rules! other { ($z:ident) => { go!($z, (*$z.tab.add(A)).0) }; }
macro_rules! event { ($z:ident, $i:expr) => { *$z.cls.add($z.ev + $i) }; }
/// Position of the event at hand.
macro_rules! here { ($z:ident) => { *$z.pos.add($z.ev) as usize }; }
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
macro_rules! pop { ($z:ident, $level:expr, $p:expr) => {
    while lv!($z.top) >= $level {
        put!($z, pos!($z.top), $p);
        $z.top = $z.top.sub(1);
    }
}; }
/// A bracket or `?` at `i`. Its entry has a double, so there are always two entries to write to.
macro_rules! open { ($z:ident, $tab:expr, $i:expr) => {{
    let t = $z.top;
    *t.add(1) = $z.fp as u64;
    *t.add(2) = $z.tab as u64;
    *t.add(3) = $i as u64;
    *t.add(4) = $i as u64;
    $z.fp = t.add(3);
    $z.top = t.add(4);
    $z.tab = $tab;
}}; }
macro_rules! shut { ($z:ident) => {{
    let t = $z.fp;
    $z.top = t.sub(3);
    $z.tab = *t.sub(1) as *const F;
    $z.fp = *t.sub(2) as *mut u64;
}}; }
/// Everything that waits in this bracket ends at `p`.
macro_rules! settle { ($z:ident, $p:expr) => {{
    put!($z, pos!($z.fp.add(1)), $p);
    put!($z, pos!($z.top), $p);
    let mut t = $z.fp.add(2);
    while unlikely(t < $z.top) {
        put!($z, pos!(t), $p);
        t = t.add(1);
    }
}}; }
/// Everything that waits in this statement ends at `p`. There are always two entries below `fp` that may be written to.
macro_rules! settle_all { ($z:ident, $p:expr) => {{
    put!($z, pos!($z.top), $p);
    put!($z, pos!($z.top.sub(1)), $p);
    put!($z, pos!($z.top.sub(2)), $p);
    let mut t = $z.top.sub(3);
    while unlikely(t > $z.fp) {
        put!($z, pos!(t), $p);
        t = t.sub(1);
    }
}}; }
/// Calls something that may use the stack.
macro_rules! call { ($z:ident, $($e:tt)+) => {{
    (*$z.s).top = $z.top;
    (*$z.s).$($e)+
}}; }
macro_rules! bad { ($z:ident, $i:expr) => { return (*$z.s).fail($i) }; }
/// A statement ended in front of the token at `q`; `top` is what it stood on.
macro_rules! next_statement { ($z:ident, $q:expr) => {{
    $z.fp = $z.top;
    $z.tab = T_STMT.as_ptr();
    if lv!($z.top) >= PLAIN {
        $z.x = $q;
        go!($z, unwind)
    }
    statement!($z)
}}; }
/// `a =` of a declaration behind the token at `p`.
macro_rules! declarator { ($z:ident, $p:expr) => {{
    let p = $p;
    let to = $z.role.add(p + 1).cast::<u16>();
    if likely(to.read_unaligned() == c::ID as u16 | (c::EQ as u16) << 8) {
        to.write_unaligned(BIND as u16 | (INIT as u16) << 8);
        wait!($z, LOW, p + 2);
        $z.ev += 1;
        operand!($z)
    }
    go!($z, declarator_rare)
}}; }
/// An object member starts behind the token at `p`, `fp[1]` is written.
macro_rules! member { ($z:ident, $p:expr) => {{
    let p = $p;
    let to = $z.role.add(p + 1);
    if likely(*to.add(1) == c::COLON && (*to).wrapping_sub(c::ID) <= c::NUM - c::ID) {
        *to = KEY;
        $z.top = $z.fp.add(2);
        at!($z.top, LOW, p + 2);
        $z.ev += 1;
        operand!($z)
    }
    go!($z, member_rare)
}}; }
/// A function read an operand up to `q`.
macro_rules! resume { ($z:ident, $q:expr) => {{
    let q = $q;
    $z.ev = (*$z.s).seek(q);
    let a = (event!($z, 0) & 0x7F) as usize;
    $z.x = a;
    // Between events: a member that goes on with the chain, or an operand where none should be
    let part = if here!($z) == q { D } else if class_at!($z, q) == c::DOT { A } else { C };
    go!($z, (*$z.tab.add(a + part)).0)
}}; }
/// The same behind something no operator can follow.
macro_rules! whole { ($z:ident, $q:expr) => {{
    let q = $q;
    $z.ev = (*$z.s).seek(q);
    let a = event!($z, 0) & 0x7F;
    $z.x = a as usize;
    if here!($z) != q {
        if matches!(class_at!($z, q), c::DOT | c::TPL) {
            bad!($z, q)
        }
        go!($z, (*$z.tab.add(a as usize + C)).0)
    }
    if matches!(a, c::CM | c::CASE | c::EOF | c::RP | c::RB | c::RC | c::TT | c::COLON | c::SEMI | c::TM) {
        go!($z, (*$z.tab.add(a as usize + D)).0)
    }
    other!($z)
}}; }

step!(infix<const LEVEL: u32>, z => {
    let p = here!(z);
    pop!(z, LEVEL, p);
    wait!(z, LEVEL, p);
    operand!(z)
});
/// `<`, `instanceof` or `in` where `in` ends the expression.
step!(relation_no_in, z => {
    if k!((*z.s), here!(z)) == KwIn {
        go!(z, leave)
    }
    go!(z, infix::<{ c::REL as u32 }>)
});
step!(power, z => {
    let p = here!(z);
    // Right associative, and nothing prefixed on its left
    if lv!(z.top) >= UNARY_LV {
        bad!(z, p)
    }
    wait!(z, c::POW as u32, p);
    operand!(z)
});
step!(question, z => {
    let p = here!(z);
    pop!(z, INFIX, p);
    open!(z, T_COND.as_ptr(), p);
    operand!(z)
});
step!(cond_colon, z => {
    let p = here!(z);
    settle!(z, p);
    put!(z, pos!(z.fp), p);
    *z.role.add(p) = COND_C;
    shut!(z);
    wait!(z, LOW, p);
    operand!(z)
});
/// `=` or `op=` behind `a` or `a.b`.
step!(assign, z => {
    let p = here!(z);
    if unlikely(class_at!(z, p - 1) | (c::ID ^ c::NAME) != c::NAME || lv!(z.top) >= INFIX) {
        go!(z, assign_rare)
    }
    wait!(z, LOW, p);
    operand!(z)
});
/// `=` or `op=` behind a closer or something else.
step!(assign_rare, z => {
    let p = here!(z);
    if lv!(z.top) >= INFIX {
        bad!(z, p)
    }
    let last = class_at!(z, p - 1);
    if !(last == c::RB && class_at!(z, *z.link.add(p - 1) as usize) == c::LB) && last != c::ID {
        call!(z, target_of(p, class_at!(z, p)));
    }
    wait!(z, LOW, p);
    operand!(z)
});
/// `(` of a call.
step!(call_open, z => {
    let p = here!(z);
    if event!(z, 1) & 0x7F == c::RP {
        // `f()`, `f(a)`, `f(a.b)`
        z.ev += 1;
        let q = here!(z);
        put!(z, p, q);
        put!(z, q, p);
        after!(z)
    }
    open!(z, T_ARGS.as_ptr(), p);
    operand!(z)
});
step!(index_open, z => {
    let p = here!(z);
    if event!(z, 1) == c::RB | E {
        z.ev += 1;
        let q = here!(z);
        put!(z, p, q);
        put!(z, q, p);
        after!(z)
    }
    open!(z, T_INDEX.as_ptr(), p);
    operand!(z)
});
/// `)` or `]`.
step!(close, z => {
    let p = here!(z);
    settle!(z, p);
    let open = pos!(z.fp);
    put!(z, open, p);
    put!(z, p, open);
    shut!(z);
    after!(z)
});
step!(comma_list, z => {
    let p = here!(z);
    settle!(z, p);
    z.top = z.fp.add(1);
    at!(z.top, LOW, p);
    operand!(z)
});
/// `f()`, `f(a, )`, `[a, ]`
step!(close_empty, z => {
    let p = here!(z);
    if unlikely(p - 1 != pos!(z.fp) && class_at!(z, p - 1) != SEP) {
        bad!(z, p)
    }
    go!(z, close)
});
/// `[, a]`
step!(hole, z => {
    let p = here!(z);
    if unlikely(p - 1 != pos!(z.fp) && class_at!(z, p - 1) != SEP) {
        bad!(z, p)
    }
    go!(z, comma_list)
});
step!(spread, z => {
    let p = here!(z);
    if unlikely(p - 1 != pos!(z.fp) && class_at!(z, p - 1) != SEP) {
        bad!(z, p)
    }
    wait!(z, LOW, p);
    operand!(z)
});
step!(comma_seq, z => {
    let p = here!(z);
    *z.role.add(p) = SEQ;
    settle!(z, p);
    z.top = z.fp.add(1);
    at!(z.top, LOW, p);
    operand!(z)
});
step!(comma_group, z => {
    if unlikely(matches!(event!(z, 1), c::RP | c::SPREAD)) {
        // Only legal in front of `=>`: the group is read again as parameters.
        let p = here!(z);
        let open = pos!(z.fp);
        shut!(z);
        if lv!(z.top) >= INFIX {
            bad!(z, p)
        }
        (*z.s).regroup(open, p);
        let q = call!(z, arrow_head(open));
        z.ev = (*z.s).seek(q);
        go!(z, arrow)
    }
    go!(z, comma_seq)
});
step!(comma_all, z => {
    let p = here!(z);
    *z.role.add(p) = SEQ;
    settle_all!(z, p);
    z.top = z.fp;
    wait!(z, LOW, p);
    operand!(z)
});
step!(group, z => {
    let p = here!(z);
    let next = event!(z, 1);
    if next & 0x7F == c::RP || next == c::CM | E || next == c::SPREAD {
        // `() =>`, `(...a) =>`, `(a, b) =>`
        let mut i = 1;
        while event!(z, i) == c::CM | E && *z.pos.add(z.ev + i) == *z.pos.add(z.ev + i - 1) + 2 && class_at!(z, *z.pos.add(z.ev + i) as usize - 1) == c::ID {
            i += 1;
        }
        let y = event!(z, i);
        if (y == c::RP | E
            && *z.pos.add(z.ev + i) == *z.pos.add(z.ev + i - 1) + 2
            && class_at!(z, *z.pos.add(z.ev + i) as usize - 1) == c::ID
            && event!(z, i + 1) == c::ARROW)
            || (i == 1 && (y == c::RP || y == c::SPREAD))
        {
            if lv!(z.top) >= INFIX {
                bad!(z, p)
            }
            let q = call!(z, arrow_head(p));
            z.ev = (*z.s).seek(q);
            go!(z, arrow)
        }
    }
    *z.role.add(p) = GROUP;
    open!(z, T_GROUP.as_ptr(), p);
    operand!(z)
});
step!(array, z => {
    let p = here!(z);
    *z.role.add(p) = ARRAY;
    open!(z, T_ARRAY.as_ptr(), p);
    operand!(z)
});
step!(object, z => {
    let p = here!(z);
    *z.role.add(p) = OBJECT;
    open!(z, T_OBJ.as_ptr(), p);
    member!(z, p)
});
step!(comma_object, z => {
    let p = here!(z);
    settle!(z, p);
    at!(z.fp.add(1), LOW, p);
    member!(z, p)
});
step!(member_rare, z => {
    z.top = z.fp.add(1);
    let q = call!(z, property(here!(z) + 1));
    if !matches!(class_at!(z, q), c::CM | c::RC) {
        bad!(z, q)
    }
    resume!(z, q)
});
step!(unary, z => {
    let p = here!(z);
    *z.role.add(p) = UNARY;
    wait!(z, UNARY_LV, p);
    operand!(z)
});
step!(primary, z => {
    let free = lv!(z.top) < INFIX;
    let q = call!(z, primary(here!(z), event!(z, 0) & 0x7F, free));
    if q & WHOLE != 0 {
        whole!(z, q & !WHOLE)
    }
    resume!(z, q)
});
/// `.a` behind a closer; elsewhere names are not events.
step!(dot, z => { operand!(z) });
step!(optional, z => {
    let p = here!(z);
    match class_at!(z, p + 1) {
        c::QNAME => operand!(z),
        c::LP | c::LB => after!(z),
        _ => bad!(z, p + 1),
    }
});
step!(tagged, z => {
    *z.role.add(here!(z)) = TAGGED;
    operand!(z)
});
step!(tagged_long, z => {
    let q = call!(z, template(here!(z), TAG_HEAD));
    resume!(z, q)
});
step!(postfix, z => {
    let p = here!(z);
    if (*z.s).nl(p) {
        other!(z)
    }
    if !matches!(class_at!(z, p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
        bad!(z, p)
    }
    match class_at!(z, p + 1) {
        c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC => {
            z.ev += 1;
            other!(z)
        }
        c::TPL => bad!(z, p + 1),
        _ => after!(z),
    }
});
step!(arrow_name, z => {
    let p = here!(z);
    if lv!(z.top) >= INFIX || class_at!(z, p - 1) != c::ID {
        bad!(z, p)
    }
    *z.role.add(p - 1) = BIND;
    go!(z, arrow)
});
step!(arrow_group, z => {
    let p = here!(z);
    let open = *z.link.add(p - 1) as usize;
    if lv!(z.top) >= INFIX || class_at!(z, p - 1) != c::RP || class_at!(z, open) != GROUP || !(*z.s).alone(open) {
        bad!(z, p)
    }
    (*z.s).regroup(open, p);
    let q = call!(z, arrow_head(open));
    z.ev = (*z.s).seek(q);
    go!(z, arrow)
});
/// Opens the braces of a function at `$open`: what comes after them needs `fp`, `tab`, the context, and the two tokens that link to the end.
macro_rules! body { ($z:ident, $level:expr, $fun:expr, $anchor:expr, $open:expr, $ctx:expr) => {{
    let (fun, anchor, open, t) = ($fun, $anchor, $open, $z.top);
    *$z.role.add(open) = FNBODY;
    *t.add(1) = $z.fp as u64;
    *t.add(2) = $z.tab as u64;
    at!(t.add(3), $ctx, anchor);
    at!(t.add(4), OPEN, fun);
    at!(t.add(5), $level, open);
    $z.top = t.add(5);
    $z.fp = $z.top;
    $z.tab = T_STMT.as_ptr();
}}; }
/// The event is `=>`.
step!(arrow, z => {
    let p = here!(z);
    if class_at!(z, p) != c::ARROW || (*z.s).nl(p) {
        bad!(z, p)
    }
    if class_at!(z, p + 1) == c::LC {
        let old = (*z.s).ctx;
        (*z.s).ctx = old & AWAIT_CTX;
        body!(z, L_ARROW, p, p, p + 1, old);
        z.ev += 1;
        statement!(z)
    }
    wait!(z, LOW, p);
    operand!(z)
});
step!(function<const DECL: bool>, z => {
    let p = here!(z);
    let old = (*z.s).ctx;
    let q = call!(z, function_head(p, if DECL { FN_DECL } else { FN_EXPR }));
    if unlikely(class_at!(z, q) != c::LC) {
        bad!(z, q)
    }
    body!(z, if DECL { L_DECL } else { L_EXPR }, p, p, q, old);
    z.ev = (*z.s).seek(q);
    statement!(z)
});
/// `}` of a function, or of a block that was read on its own.
step!(body_end, z => {
    let p = here!(z);
    let level = lv!(z.top);
    let open = pos!(z.top);
    if level == L_CLAUSE {
        return p;
    }
    if level > L_BLOCK {
        bad!(z, p)
    }
    put!(z, open, p);
    put!(z, p, open);
    if level == L_BLOCK {
        return p + 1;
    }
    let t = z.top;
    put!(z, pos!(t.sub(1)), p + 1);
    put!(z, pos!(t.sub(2)), p + 1);
    (*z.s).ctx = lv!(t.sub(2));
    z.top = t.sub(5);
    if level == L_DECL {
        next_statement!(z, p + 1)
    }
    z.tab = *t.sub(3) as *const F;
    z.fp = *t.sub(4) as *mut u64;
    if level == L_ARROW {
        whole!(z, p + 1)
    }
    after!(z)
});

step!(leave, z => {
    let p = here!(z);
    settle_all!(z, p);
    return p
});
step!(done, z => { return *z.pos.add(z.ev - 1) as usize + 1 });
step!(wrong, z => { bad!(z, here!(z)) });
/// An operand directly behind a closer: a template, or something that does not belong here.
macro_rules! behind { ($z:ident, $p:ident) => {
    let $p = *$z.pos.add($z.ev - 1) as usize + 1;
    if class_at!($z, $p) == c::TPL {
        *$z.role.add($p) = TAGGED;
        let a = (event!($z, 0) & 0x7F) as usize;
        $z.x = a;
        go!($z, (*$z.tab.add(a + A)).0)
    }
}; }
step!(wrong_behind, z => {
    behind!(z, p);
    bad!(z, p)
});
step!(leave_behind, z => {
    behind!(z, p);
    settle_all!(z, p);
    return p
});

/// `;`. `OWN`: `fp` is an entry of this statement, `return` or `var`.
step!(semicolon<const OWN: bool>, z => {
    let p = here!(z);
    settle_all!(z, p);
    if OWN {
        put!(z, pos!(z.fp), p + 1);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z, p + 1)
});
macro_rules! end { ($z:ident, $p:expr) => {{
    let p = $p;
    settle_all!($z, p);
    if OWN {
        put!($z, pos!($z.fp), p);
    }
    $z.top = $z.fp.sub(OWN as usize);
    next_statement!($z, p)
}}; }
/// The statement ends in front of the event without a semicolon. The operand in front of it, if any, is part of the statement.
step!(end_here<const OWN: bool>, z => {
    let p = here!(z);
    if leaf!(event!(z, 0)) {
        // The event is itself the operand that the next statement starts with.
        end!(z, p)
    }
    *z.cls.add(z.ev) &= !E;
    z.ev -= 1;
    end!(z, p)
});
step!(new_line<const OWN: bool>, z => {
    if !(*z.s).nl(here!(z)) {
        bad!(z, here!(z))
    }
    go!(z, end_here::<OWN>)
});
step!(new_line_behind<const OWN: bool>, z => {
    behind!(z, p);
    if !(*z.s).nl(p) {
        bad!(z, p)
    }
    z.ev -= 1;
    end!(z, p)
});
/// What waits for the end of a statement in front of `x`: `return`, `if`, `else`, loops.
step!(unwind, z => {
    loop {
        let level = lv!(z.top);
        if level < PLAIN {
            break;
        }
        if level == STOP {
            return z.x;
        }
        if level == IF_THEN && event!(z, 1) == c::ELSE {
            *z.top.cast::<u32>().add(1) = PLAIN;
            wait!(z, PLAIN, z.x);
            z.ev += 1;
            break;
        }
        put!(z, pos!(z.top), z.x);
        z.top = z.top.sub(1);
    }
    z.fp = z.top;
    statement!(z)
});
step!(block_open, z => {
    wait!(z, OPEN, here!(z));
    z.fp = z.top;
    statement!(z)
});
step!(block_end, z => {
    if unlikely(lv!(z.top) != OPEN) {
        go!(z, body_end)
    }
    let p = here!(z);
    let open = pos!(z.top);
    put!(z, open, p);
    put!(z, p, open);
    z.top = z.top.sub(1);
    next_statement!(z, p + 1)
});
step!(head<const LEVEL: u32>, z => {
    let p = here!(z);
    if unlikely(class_at!(z, p + 1) != c::LP) {
        bad!(z, p + 1)
    }
    *z.role.add(p + 1) = HEAD;
    let t = z.top;
    at!(t.add(1), LEVEL, p);
    *t.add(2) = p as u64 + 1;
    *t.add(3) = p as u64 + 1;
    z.fp = t.add(2);
    z.top = t.add(3);
    z.tab = T_HEAD.as_ptr();
    z.ev += 1;
    operand!(z)
});
step!(head_end, z => {
    let p = here!(z);
    settle!(z, p);
    let open = pos!(z.fp);
    put!(z, open, p);
    put!(z, p, open);
    z.top = z.fp.sub(1);
    z.fp = z.top;
    z.tab = T_STMT.as_ptr();
    statement!(z)
});
step!(var, z => {
    let p = here!(z);
    wait!(z, PLAIN, p);
    z.fp = z.top;
    z.tab = T_DECL.as_ptr();
    declarator!(z, p)
});
step!(let_, z => {
    let p = here!(z);
    if class_at!(z, p + 1) == c::ID || {
        let next = k!((*z.s), p + 1);
        is!(next, IDENTISH) || next == LBrace || next == LBracket
    } {
        *z.role.add(p) = VAR;
        go!(z, var)
    }
    go!(z, statement_rare)
});
step!(comma_declaration, z => {
    let p = here!(z);
    *z.role.add(p) = DSEP;
    settle_all!(z, p);
    z.top = z.fp;
    wait!(z, LOW, p);
    declarator!(z, p)
});
step!(declarator_rare, z => {
    let p = here!(z) + 1;
    let q = if class_at!(z, p) == c::ID {
        *z.role.add(p) = BIND;
        p + 1
    } else {
        call!(z, binding_rare(p))
    };
    if class_at!(z, q) == c::EQ {
        *z.role.add(q) = INIT;
        wait!(z, LOW, q);
        z.ev = (*z.s).seek(q);
        operand!(z)
    }
    whole!(z, q)
});
step!(return_, z => {
    let p = here!(z);
    let next = class_at!(z, p + 1);
    if unlikely(matches!(next, c::SEMI | c::RC | c::EOF) || (*z.s).new_line_behind(p)) {
        let q = p + 1 + (next == c::SEMI) as usize;
        put!(z, p, q);
        z.ev += (next == c::SEMI) as usize;
        next_statement!(z, q)
    }
    wait!(z, PLAIN, p);
    z.fp = z.top;
    z.tab = T_RETURN.as_ptr();
    operand!(z)
});
step!(throw, z => {
    let p = here!(z);
    if unlikely((*z.s).new_line_behind(p)) {
        bad!(z, p + 1)
    }
    wait!(z, PLAIN, p);
    z.fp = z.top;
    z.tab = T_RETURN.as_ptr();
    operand!(z)
});
step!(for_, z => {
    let p = here!(z);
    let q = call!(z, for_head(p));
    wait!(z, PLAIN, p);
    z.fp = z.top;
    z.ev = (*z.s).restart(q);
    statement!(z)
});
step!(jump_, z => {
    let p = here!(z);
    if unlikely(class_at!(z, p + 1) != c::SEMI) {
        go!(z, statement_rare)
    }
    put!(z, p, p + 2);
    z.ev += 1;
    next_statement!(z, p + 2)
});
step!(label, z => {
    let p = here!(z);
    if class_at!(z, p - 1) != c::ID {
        bad!(z, p)
    }
    *z.role.add(p - 1) = LABEL;
    *z.role.add(p) = LABEL_COLON;
    wait!(z, PLAIN, p);
    z.fp = z.top;
    statement!(z)
});
step!(statement_rare, z => {
    let x = event!(z, 0) & 0x7F;
    let q = call!(z, stmt_rare(here!(z), x));
    if q == EXPRESSION {
        go!(z, T_STMT[B + x as usize].0)
    }
    z.ev = (*z.s).restart(q);
    next_statement!(z, q)
});
step!(end_of_file, z => {
    if lv!(z.top) != L_PROGRAM {
        bad!(z, here!(z))
    }
    return here!(z)
});
step!(clause_end, z => {
    if lv!(z.top) != L_CLAUSE {
        bad!(z, here!(z))
    }
    return here!(z)
});
step!(enter_operand, z => { operand!(z) });
step!(enter_member, z => { member!(z, here!(z)) });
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
            OROR => infix::<{ c::OROR as u32 }>, ANDAND => infix::<{ c::ANDAND as u32 }>, BOR => infix::<{ c::BOR as u32 }>,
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
    let t = expression(F(new_line::<OWN>), F(new_line_behind::<OWN>));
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
const WRONG: T = expression(F(wrong), F(wrong_behind));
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
const LEAVE: T = expression(F(leave), F(leave_behind));
const LEAVE_SEQ: T = with(LEAVE, c::CM, F(comma_all));
static T_SEQ: T = LEAVE_SEQ;
static T_ONE: T = LEAVE;
static T_SEQ_NO_IN: T = with(LEAVE_SEQ, c::REL, F(relation_no_in));
static T_ONE_NO_IN: T = with(LEAVE, c::REL, F(relation_no_in));
/// Outside of a bracket that was read on its own.
static T_DONE: T = [F(done); 768];

#[cfg(feature = "trace")]
impl Rk {
    pub fn events(&self) -> &[u8] {
        &self.classes
    }
    /// The token of event `e`.
    pub fn at(&self, e: usize) -> u32 {
        self.positions[e]
    }
    pub fn places() -> Vec<(usize, &'static str)> {
        vec![(T_STMT.as_ptr() as usize, "STMT"), (T_DECL.as_ptr() as usize, "DECL"), (T_RETURN.as_ptr() as usize, "RETURN"),
            (T_ARGS.as_ptr() as usize, "ARGS"), (T_ARRAY.as_ptr() as usize, "ARRAY"), (T_INDEX.as_ptr() as usize, "INDEX"),
            (T_GROUP.as_ptr() as usize, "GROUP"), (T_PAREN.as_ptr() as usize, "PAREN"), (T_HEAD.as_ptr() as usize, "HEAD"),
            (T_OBJ.as_ptr() as usize, "OBJ"), (T_COND.as_ptr() as usize, "COND"), (T_SEQ.as_ptr() as usize, "SEQ"), (T_ONE.as_ptr() as usize, "ONE"),
            (T_SEQ_NO_IN.as_ptr() as usize, "SEQ_NO_IN"), (T_ONE_NO_IN.as_ptr() as usize, "ONE_NO_IN"), (T_DONE.as_ptr() as usize, "DONE")]
    }
}
impl Rk {
    /// Index of the first event at or behind token `q`.
    #[inline(always)]
    unsafe fn seek(&self, q: usize) -> usize {
        unsafe {
            let w = *self.rank.add(q >> 5);
            w as u32 as usize + _bzhi_u32((w >> 32) as u32, q as u32 & 31).count_ones() as usize
        }
    }
    /// Something new starts at token `q`: the event in front of the one that decides about it.
    #[inline(never)]
    unsafe fn restart(&mut self, q: usize) -> usize {
        unsafe {
            let ev = self.seek(q);
            if *self.pos.add(ev) as usize == q {
                if leaf!(*self.cls.add(ev)) {
                    return ev;
                }
                // Whatever is in front of it belongs to something else.
                *self.cls.add(ev) &= !E;
            }
            ev.wrapping_sub(1)
        }
    }
    /// Runs the engine from `first` on the entries up to `top`, returns the position where it stopped.
    unsafe fn engine(&mut self, first: Step, ev: usize, top: *mut u64, fp: *mut u64, tab: *const F) -> usize {
        unsafe {
            let outer = self.top;
            let q = first(self, self.role, self.link, self.cls, self.pos, ev, top, fp, tab, 0);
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
            let ev = self.restart(p);
            self.engine(enter_statement, ev, t.add(3), t.add(3), T_STMT.as_ptr())
        }
    }
    /// An expression, up to whatever ends it.
    unsafe fn expression(&mut self, p: usize, tab: &'static T) -> usize {
        unsafe {
            let t = self.top;
            let nobody = self.n as u64 + 60;
            *t.add(1) = nobody;
            *t.add(2) = nobody;
            *t.add(3) = nobody;
            let ev = self.restart(p);
            self.engine(enter_operand, ev, t.add(3), t.add(3), tab.as_ptr())
        }
    }
    /// A bracket at `open` on its own.
    unsafe fn bracket(&mut self, first: Step, open: usize, tab: &'static T) -> usize {
        unsafe {
            let t = self.top;
            *t.add(1) = 0;
            *t.add(2) = T_DONE.as_ptr() as u64;
            *t.add(3) = open as u64;
            *t.add(4) = open as u64;
            let ev = self.seek(open);
            self.engine(first, ev, t.add(4), t.add(3), tab.as_ptr())
        }
    }

    // ------------------------------------------------------------------------------------------ expressions, the rest

    /// An assignment expression, up to whatever ends it.
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &T_ONE) }
    }
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &T_SEQ) }
    }
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, &T_ARGS) }
    }
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, &T_ARRAY) }
    }
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, &T_INDEX) }
    }
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_member, open, &T_OBJ) }
    }
    /// `(a)` where no arrow function can be.
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, &T_PAREN) }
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
                    let e = self.expression(q + 1, if noin { &T_ONE_NO_IN } else { &T_ONE });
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
                q = self.expression(q, &T_SEQ_NO_IN);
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
