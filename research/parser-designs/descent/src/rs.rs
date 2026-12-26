//! Conventional recursive descent on classes from a pass with SIMD, as strict as `rd`. The functions for what is rare are those of `ra`.
//!
//! One function per kind of bracket or statement, the call stack is the parse stack, every decision is made by control flow at the token in
//! hand. No lane of hints, no steps, no tail calls. What it does better than `rd`:
//!
//! * `lanes` turns kinds into classes 32 at a time and leaves them in the role lane: one load per decision, few roles are written later.
//! * A bracket is one loop. Binary operators wait on a small stack instead of calling the function for the right side.
//! * An arrow is noticed at `=>`, a label at `:`.
//! * Flat lists `()`, `(a)`, `(a, "b", 3)` are recognised with one comparison.
use crate::kinds::*;
use crate::roles::*;
use crate::simd::{V, and, eq, ld, likely, lut_kind, or, sel, sv, unlikely};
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
        DOT = 76, QDOT = 77, FN = 78, ERR = 79, CM = 88, COMMA = 88, COLON = 10, LP = 101, LB = 102, DEFAULT = 122,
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

/// Set in the position that a group returns if it is not closed there: `(a, ...b)`, `(a,)` or an error.
const OPEN: usize = 1 << 62;

/// A pending operator is `(frame + level) << 32 | position`. Levels are classes; these are not infix operators.
const L_SEQ: u64 = 13 << 32;
const L_ASSIGN: u64 = 14 << 32;
const L_INFIX: u64 = (c::QQ as u64) << 32;
const L_AND: u64 = (c::ANDAND as u64) << 32;
const L_POW: u64 = (c::POW as u64) << 32;
const L_UNARY: u64 = 33 << 32;
/// The `?.` of an operand: above all operators, so that nothing can be assigned to it.
const L_CHAIN: u64 = 41 << 32;
/// Distance between the levels of nested frames.
const FRAME: u64 = 64 << 32;
/// The levels that `primary` asks for.
const INFIX: u32 = c::QQ as u32;
const UNARY_LV: u32 = 33;
const COALESCE: u32 = c::QQ as u32;

/// Where a statement stands. Anywhere in a block, at the top of the program, or alone: behind a loop, where only statements may stand, or
/// behind `if`, `else` and labels, where a plain function may stand as well.
const FREE: u32 = 0;
const PROGRAM: u32 = 1;
const BODY: u32 = 2;
const LAX: u32 = 3;

/// Kinds of frame.
mod f {
    /// `f(a, b)`, `new F(a, b)`
    pub const ARGS: u8 = 0;
    /// `[a, b]`
    pub const ARRAY: u8 = 1;
    /// `a[b]`
    pub const INDEX: u8 = 2;
    /// `(a)`, also behind `if` and the like
    pub const GROUP: u8 = 3;
    /// An expression up to whatever ends it
    pub const SEQ: u8 = 4;
    /// An assignment expression: a comma ends it
    pub const ONE: u8 = 5;
    /// The same two in the head of a `for`, where `in` is not an operator
    pub const SEQ_NOIN: u8 = 6;
    pub const ONE_NOIN: u8 = 7;
    /// `{a: b}`
    pub const OBJECT: u8 = 8;
}

pub struct Rs {
    role: *mut u8,
    link: *mut u32,
    k: *const u8,
    spans: *const Span,
    src: *const u8,
    n: usize,
    err: u32,
    /// The number of `{ a = 1 }` that no pattern has claimed yet, and the place of the last one read.
    covers: u32,
    cover: u32,
    /// Every token in front of this one has been read, see `ra`.
    known: usize,
    module: bool,
    ctx: u32,
    /// Last operator pending outside of the statement being read, and the level its expressions start at.
    top: *mut u64,
    base: u64,
    pending: Vec<u64>,
}
impl Default for Rs {
    fn default() -> Self {
        use std::ptr::{null, null_mut};
        Self {
            role: null_mut(),
            link: null_mut(),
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
            base: 0,
            pending: Vec::new(),
        }
    }
}

macro_rules! k { ($s:expr, $i:expr) => { *$s.k.add($i) }; }
macro_rules! get { ($s:expr, $i:expr) => { *$s.role.add($i) }; }
macro_rules! set { ($s:expr, $i:expr, $r:expr) => { *$s.role.add($i) = $r }; }
macro_rules! link { ($s:expr, $i:expr, $e:expr) => { *$s.link.add($i) = $e as u32 }; }
macro_rules! is { ($k:expr, $w:expr) => { *IS.as_ptr().add($k as usize) & $w != 0 }; }

impl Rs {
    pub fn reserve(&mut self, n: usize) {
        if self.pending.len() < n + 16 {
            self.pending = vec![0; n + 16];
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        assert!(out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        self.reserve(t.n);
        self.role = out.role.as_mut_ptr();
        self.link = out.link.as_mut_ptr();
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
        self.pending[0] = 0; // less than every operator
        self.top = self.pending.as_mut_ptr();
        self.base = FRAME;
        // SAFETY: all lanes were checked to be long enough; the lanes end in `EOF`, which every loop stops at.
        unsafe {
            Self::lanes(self.k, self.role, self.n);
            let mut p = 0;
            if t.kinds[0] == Hashbang {
                set!(self, 0, HASHBANG);
                p = 1;
            }
            while p < self.n {
                p = self.stmt(p, PROGRAM);
            }
            if self.covers != 0 {
                let c = self.cover as usize;
                self.fail(c);
            }
        }
        if self.err != NO { Err(self.err as usize) } else { Ok(()) }
    }

    /// Classes of all tokens. Names behind a dot are recognised here.
    #[inline(never)]
    unsafe fn lanes(k: *const u8, role: *mut u8, n: usize) {
        unsafe {
            let mut i = 0;
            while i < n {
                sv(role.add(i), Self::classes(k.add(i)));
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
            // Identifiers and private names, plain or escaped, and keywords
            let y = and(x, crate::simd::b(!16));
            let name = or(or(eq(y, crate::simd::b(Ident)), eq(y, crate::simd::b(PrivateIdent))), _mm256_cmpgt_epi8(_mm256_setzero_si256(), x));
            let (a, b) = (and(eq(before, crate::simd::b(Dot)), name), and(eq(before, crate::simd::b(OptionalChain)), name));
            sel(sel(lut_kind(&RC, x), crate::simd::b(c::NAME), a), crate::simd::b(c::QNAME), b)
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

    // ------------------------------------------------------------------------------------------ expressions

    /// Reads operands and operators until something ends the frame `F`. Frames with a bracket start at `open + 1`,
    /// link the bracket and return the position behind it; the others return the position of the token that ends them.
    #[inline(always)]
    unsafe fn frame<const F: u8>(&mut self, open: usize, mut p: usize, mut top: *mut u64, base: u64) -> usize {
        unsafe {
            let role = self.role;
            let link = self.link;
            let bracket = matches!(F, f::ARGS | f::ARRAY | f::INDEX | f::GROUP | f::OBJECT);
            let list = matches!(F, f::ARGS | f::ARRAY);
            let one = matches!(F, f::ONE | f::ONE_NOIN);
            let noin = matches!(F, f::SEQ_NOIN | f::ONE_NOIN);
            let closer = match F {
                f::ARGS | f::GROUP => c::RP,
                f::OBJECT => c::RC,
                _ => c::RB,
            };
            // The comma (or opener) in front of the current element, and in objects the colon in front of the value.
            let mut sep = open;
            let mut colon = open;
            macro_rules! pop { ($level:expr) => {
                let level: u64 = $level;
                let mut t = *top;
                while t >= level {
                    *link.add(t as u32 as usize) = p as u32;
                    top = top.sub(1);
                    t = *top;
                }
            }; }
            macro_rules! push { ($level:expr) => {
                top = top.add(1);
                *top = ($level) | p as u64;
            }; }
            macro_rules! close { () => {{
                if F == f::OBJECT {
                    *link.add(colon) = p as u32;
                }
                if list || F == f::OBJECT {
                    *link.add(sep) = p as u32;
                }
                *link.add(open) = p as u32;
                *link.add(p) = open as u32;
                return p + 1;
            }}; }
            /// The expression is over in front of `p`, whatever stands there.
            macro_rules! leave { () => {{
                pop!(base + L_SEQ);
                return if F == f::GROUP { p | OPEN } else if bracket { self.fail(p) } else { p };
            }}; }
            /// Behind something that no operator can follow.
            macro_rules! whole { () => {{
                let after = *role.add(p);
                if !(after == c::COMMA || after.wrapping_sub(c::CASE) <= c::TM - c::CASE) {
                    leave!();
                }
            }}; }
            'k: loop {
                if F == f::OBJECT {
                    if likely(*role.add(p + 1) == c::COLON && is!(k!(self, p), KEYISH)) {
                        role.add(p).cast::<u16>().write_unaligned(KEY as u16 | (PROP_COLON as u16) << 8);
                        colon = p + 1;
                        p += 2;
                    } else {
                        colon = open;
                        if *role.add(p) == c::RC {
                            close!();
                        }
                        p = self.within(top, base, |s| s.property(p));
                        let after = *role.add(p);
                        if after == c::COMMA {
                            *link.add(sep) = p as u32;
                            sep = p;
                            p += 1;
                            continue 'k;
                        }
                        if after == c::RC {
                            close!();
                        }
                        return self.fail(p);
                    }
                }
                'operand: loop {
                    let x = *role.add(p);
                    if likely(x.wrapping_sub(c::TPL) < 7) {
                        p += 1;
                    } else if x == c::UNOP || x == c::ADD {
                        *role.add(p) = UNARY;
                        push!(base + L_UNARY);
                        p += 1;
                        continue 'operand;
                    } else {
                        if list && sep + 1 == p {
                            if x == closer {
                                // `f()`, `[a, ]`
                                close!();
                            }
                            if x == c::SPREAD {
                                push!(base + L_ASSIGN);
                                p += 1;
                                continue 'operand;
                            }
                            if F == f::ARRAY && x == c::COMMA {
                                *link.add(sep) = p as u32;
                                sep = p;
                                p += 1;
                                continue 'operand;
                            }
                        }
                        p = self.prim(p, x, top, base, noin);
                        if p & WHOLE != 0 {
                            p &= !WHOLE;
                            whole!();
                        }
                    }
                    'after: loop {
                        let x = *role.add(p);
                        if x.wrapping_sub(c::QQ) <= c::MUL - c::QQ {
                            if noin && x == c::REL && k!(self, p) == KwIn {
                                pop!(base + L_SEQ);
                                return p;
                            }
                            let level = base + ((x as u64) << 32);
                            if unlikely(x <= c::ANDAND) {
                                // `??` does not mix with `&&` and `||`.
                                let mut t = *top;
                                while t >= level {
                                    if x == c::QQ && t >= base + L_INFIX + (1 << 32) && t < base + L_AND + (1 << 32) {
                                        return self.fail(p);
                                    }
                                    *link.add(t as u32 as usize) = p as u32;
                                    top = top.sub(1);
                                    t = *top;
                                }
                                if x != c::QQ && t >= base + L_INFIX && t < base + L_INFIX + (1 << 32) {
                                    return self.fail(p);
                                }
                            } else {
                                pop!(level);
                            }
                            push!(level);
                            p += 1;
                            continue 'operand;
                        }
                        if x == c::COMMA {
                            pop!(base + L_SEQ);
                            if one {
                                return p;
                            }
                            if list || F == f::OBJECT {
                                if F == f::OBJECT {
                                    *link.add(colon) = p as u32;
                                }
                                *link.add(sep) = p as u32;
                                sep = p;
                                p += 1;
                                if F == f::OBJECT { continue 'k } else { continue 'operand }
                            }
                            // `(a, ...b) =>` and `(a,) =>`: the caller turns the group into parameters.
                            if F == f::GROUP && matches!(*role.add(p + 1), c::SPREAD | c::RP) {
                                return p | OPEN;
                            }
                            *role.add(p) = SEQ;
                            push!(base + L_SEQ);
                            p += 1;
                            continue 'operand;
                        }
                        if x.wrapping_sub(c::CASE) <= c::TM - c::CASE {
                            pop!(base + L_SEQ);
                            if !bracket {
                                return p;
                            }
                            if unlikely(x != closer) {
                                return if F == f::GROUP { p | OPEN } else { self.fail(p) };
                            }
                            close!();
                        }
                        if x == c::DOT {
                            if unlikely(*role.add(p + 1) != c::NAME) {
                                return self.fail(p + 1);
                            }
                            p += 2;
                            continue 'after;
                        }
                        if x == c::LP {
                            p = self.args_at(p, top, base + FRAME);
                            continue 'after;
                        }
                        if x == c::LB {
                            if *role.add(p + 2) == c::RB && (*role.add(p + 1)).wrapping_sub(c::TPL) < 7 {
                                *link.add(p) = p as u32 + 2;
                                *link.add(p + 2) = p as u32;
                                p += 3;
                            } else {
                                p = self.index_at(p, top, base + FRAME);
                            }
                            continue 'after;
                        }
                        if x == c::EQ || x == c::ASOP {
                            if *top >= base + L_INFIX {
                                return self.fail(p);
                            }
                            let last = *role.add(p - 1);
                            // `a =`, `a.b =`, `a[b] =`, anything else
                            if !(last == c::ID || last == c::NAME && *role.add(p - 3) != META || last == c::RB && *role.add(*link.add(p - 1) as usize) == c::LB) {
                                self.within(top, base, |s| {
                                    s.target_of(p, x);
                                    0
                                });
                            }
                            push!(base + L_ASSIGN);
                            p += 1;
                            continue 'operand;
                        }
                        if x == c::QUES {
                            pop!(base + L_INFIX);
                            let q = self.one_at(p + 1, top, base + FRAME);
                            if *role.add(q) != c::COLON {
                                return self.fail(q);
                            }
                            *link.add(p) = q as u32;
                            *role.add(q) = COND_C;
                            p = q;
                            push!(base + L_ASSIGN);
                            p += 1;
                            continue 'operand;
                        }
                        if x == c::ARROW {
                            // `a => b`: the parameter was read as a reference. `(a) => b`: `paren` has read the parameters.
                            if *top >= base + L_INFIX || self.nl(p) {
                                return self.fail(p);
                            }
                            let last = *role.add(p - 1);
                            if last == c::ID {
                                *role.add(p - 1) = BIND;
                            } else if last != c::RP || *role.add(*link.add(p - 1) as usize) != ARROW_PARAMS {
                                return self.fail(p);
                            }
                            let old = self.ctx;
                            let q;
                            if *role.add(p + 1) == c::LC {
                                self.ctx = RETURN_CTX;
                                q = self.within(top, base, |s| s.block(p + 1, FNBODY));
                            } else if likely(old & (YIELD_CTX | AWAIT_CTX) == 0) {
                                push!(base + L_ASSIGN);
                                p += 1;
                                continue 'operand;
                            } else {
                                // `yield` and `await` of the code around it end here.
                                self.ctx = 0;
                                q = self.within(top, base, |s| s.value(p + 1, noin));
                            }
                            self.ctx = old;
                            *link.add(p) = q as u32;
                            p = q;
                            whole!();
                            continue 'after;
                        }
                        // Rare operators
                        if x == c::QDOT {
                            push!(base + L_CHAIN);
                            p += 1;
                            match *role.add(p) {
                                c::QNAME => p += 1,
                                c::LP | c::LB => {}
                                _ => return self.fail(p),
                            }
                            continue 'after;
                        }
                        if x == c::TPL || x == c::TH {
                            // `a?.b` cannot be a tag.
                            if *top >= base + L_CHAIN {
                                return self.fail(p);
                            }
                            if x == c::TPL {
                                *role.add(p) = TAGGED;
                                p += 1;
                            } else {
                                p = self.within(top, base, |s| s.template(p, TAG_HEAD));
                            }
                            continue 'after;
                        }
                        if x == c::INCDEC && !self.nl(p) {
                            if *role.add(p - 1) != c::ID && (*top >= base + L_CHAIN || self.target_start(p) == NONE) {
                                return self.fail(p);
                            }
                            p += 1;
                            if matches!(*role.add(p), c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC | c::TPL) {
                                leave!();
                            }
                            continue 'after;
                        }
                        if x == c::POW {
                            while *top >= base + L_CHAIN {
                                top = top.sub(1);
                            }
                            // Right associative, and nothing prefixed on its left.
                            if *top >= base + L_UNARY {
                                return self.fail(p);
                            }
                            push!(base + L_POW);
                            p += 1;
                            continue 'operand;
                        }
                        // Anything else starts the next statement or is an error.
                        leave!();
                    }
                }
            }
        }
    }

    /// `( ... )` of a call or `new`, from the opener, whose role is set.
    #[inline(never)]
    unsafe fn args_at(&mut self, open: usize, top: *mut u64, base: u64) -> usize {
        unsafe {
            if let Some(q) = self.flat_list(open, c::RP) {
                return q;
            }
            self.frame::<{ f::ARGS }>(open, open + 1, top, base)
        }
    }
    #[inline(never)]
    unsafe fn array_at(&mut self, open: usize, top: *mut u64, base: u64) -> usize {
        unsafe {
            if let Some(q) = self.flat_list(open, c::RB) {
                return q;
            }
            self.frame::<{ f::ARRAY }>(open, open + 1, top, base)
        }
    }
    #[inline(never)]
    unsafe fn index_at(&mut self, open: usize, top: *mut u64, base: u64) -> usize {
        unsafe { self.frame::<{ f::INDEX }>(open, open + 1, top, base) }
    }
    /// Links its brackets, or returns the position of what does not fit and `OPEN`.
    #[inline(never)]
    unsafe fn group_at(&mut self, open: usize, top: *mut u64, base: u64) -> usize {
        unsafe { self.frame::<{ f::GROUP }>(open, open + 1, top, base) }
    }
    #[inline(never)]
    unsafe fn object_at(&mut self, open: usize, top: *mut u64, base: u64) -> usize {
        unsafe { self.frame::<{ f::OBJECT }>(open, open + 1, top, base) }
    }
    #[inline(never)]
    unsafe fn one_at(&mut self, p: usize, top: *mut u64, base: u64) -> usize {
        unsafe { self.frame::<{ f::ONE }>(0, p, top, base) }
    }
    #[inline(never)]
    unsafe fn seq_at(&mut self, p: usize, top: *mut u64, base: u64) -> usize {
        unsafe { self.frame::<{ f::SEQ }>(0, p, top, base) }
    }
    /// The same two in the head of a `for`, over at an `in`.
    #[cold]
    #[inline(never)]
    unsafe fn noin_at(&mut self, p: usize, one: bool) -> usize {
        unsafe {
            if one { self.frame::<{ f::ONE_NOIN }>(0, p, self.top, self.base) } else { self.frame::<{ f::SEQ_NOIN }>(0, p, self.top, self.base) }
        }
    }
    unsafe fn noin_seq(&mut self, p: usize) -> usize {
        unsafe { self.noin_at(p, false) }
    }
    /// An assignment expression in code that keeps no operators pending itself.
    #[inline(always)]
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.one_at(p, self.top, self.base) }
    }
    #[inline(always)]
    unsafe fn value(&mut self, p: usize, no_in: bool) -> usize {
        unsafe { if unlikely(no_in) { self.noin_at(p, true) } else { self.one(p) } }
    }
    #[inline(always)]
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.seq_at(p, self.top, self.base) }
    }
    #[inline(always)]
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.args_at(open, self.top, self.base) }
    }
    #[inline(always)]
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.array_at(open, self.top, self.base) }
    }
    #[inline(always)]
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe { self.index_at(open, self.top, self.base) }
    }
    #[inline(always)]
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe { self.object_at(open, self.top, self.base) }
    }
    /// `(a)` where no arrow function can be.
    #[inline(always)]
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe {
            let q = self.group_at(open, self.top, self.base);
            if unlikely(q & OPEN != 0) { self.fail(q & !OPEN) } else { q }
        }
    }

    /// Brackets around single operands with commas between them: links everything and returns the position behind
    /// the closer.
    #[inline(always)]
    unsafe fn flat_list(&mut self, open: usize, closer: u8) -> Option<usize> {
        unsafe {
            const LO: [u8; 16] = [c::TPL, c::COMMA, c::TPL, c::COMMA, c::TPL, c::COMMA, c::TPL, c::COMMA, c::TPL, c::COMMA, c::TPL, c::COMMA, c::TPL, c::COMMA, c::TPL, c::COMMA];
            const SPAN: [u8; 16] = [6, 0, 6, 0, 6, 0, 6, 0, 6, 0, 6, 0, 6, 0, 6, 0];
            let x = _mm_loadu_si128(self.role.add(open + 1).cast());
            let d = _mm_sub_epi8(x, _mm_loadu_si128(LO.as_ptr().cast()));
            let fits = _mm_movemask_epi8(_mm_cmpeq_epi8(_mm_min_epu8(d, _mm_loadu_si128(SPAN.as_ptr().cast())), d)) as u32;
            let ends = _mm_movemask_epi8(_mm_cmpeq_epi8(x, _mm_set1_epi8(closer as i8))) as u32;
            // The first token that breaks the pattern, if it is a closer not behind a comma.
            let first = !fits & fits.wrapping_add(1);
            if first & ends & 0xAAAB == 0 {
                return None;
            }
            let at = open + 1;
            let q = at + first.trailing_zeros() as usize;
            let step = _mm256_add_epi32(_mm256_set1_epi32(at as i32 + 2), _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7));
            _mm256_storeu_si256(self.link.add(at).cast(), step);
            _mm256_storeu_si256(self.link.add(at + 8).cast(), _mm256_add_epi32(step, _mm256_set1_epi32(8)));
            link!(self, open, q);
            link!(self, q, open);
            Some(q + 1)
        }
    }

    /// Runs `g` with the pending operators of the calling frame put away.
    #[inline(always)]
    unsafe fn within(&mut self, top: *mut u64, base: u64, g: impl FnOnce(&mut Self) -> usize) -> usize {
        let (old_top, old_base) = (self.top, self.base);
        self.top = top;
        self.base = base + FRAME;
        let q = g(self);
        self.top = old_top;
        self.base = old_base;
        q
    }

    /// Every operand that is not a single token. `x` is its class.
    #[inline(never)]
    unsafe fn prim(&mut self, p: usize, x: u8, top: *mut u64, base: u64, no_in: bool) -> usize {
        unsafe {
            match x {
                c::LP => self.paren(p, top, base),
                c::LC => {
                    set!(self, p, OBJECT);
                    self.object_at(p, top, base + FRAME)
                }
                c::LB => {
                    set!(self, p, ARRAY);
                    self.array_at(p, top, base + FRAME)
                }
                c::FN => self.within(top, base, |s| s.function(p, p, FN_EXPR, 0)),
                _ => self.within(top, base, |s| {
                    let last = *s.top;
                    let level = if last >= base { ((last - base) >> 32) as u32 } else { 0 };
                    s.primary(p, x, level, no_in)
                }),
            }
        }
    }

    /// `( ... )` where an operand is expected: a group, or the parameters of an arrow function, if the position returned is that of `=>`.
    #[inline(never)]
    unsafe fn paren(&mut self, p: usize, top: *mut u64, base: u64) -> usize {
        unsafe {
            let x = get!(self, p + 1);
            if x == c::RP || x == c::SPREAD {
                return self.arrow_head(p, top, base);
            }
            if x == c::ID {
                // `(a, b, c) =>` without parsing twice.
                let mut q = p + 2;
                while get!(self, q) == c::COMMA && get!(self, q + 1) == c::ID {
                    q += 2;
                }
                if get!(self, q) == c::RP && get!(self, q + 1) == c::ARROW {
                    return self.arrow_head(p, top, base);
                }
            }
            set!(self, p, GROUP);
            let q = self.group_at(p, top, base + FRAME);
            if unlikely(q & OPEN != 0) {
                // A trailing comma or a rest element is only legal before `=>`: the elements in front are parameters, the rest is read as such.
                let q = q & !OPEN;
                if get!(self, q) != c::COMMA {
                    return self.fail(q);
                }
                self.known = q;
                return self.arrow_head(p, top, base);
            }
            if get!(self, q) == c::ARROW {
                self.known = q;
                return self.arrow_head(p, top, base);
            }
            q
        }
    }
    /// The parameters of an arrow function; returns the position of `=>`.
    #[inline(never)]
    unsafe fn arrow_head(&mut self, p: usize, top: *mut u64, base: u64) -> usize {
        unsafe {
            if self.err != NO {
                return self.n;
            }
            // Nothing binds tighter than an arrow function.
            if *top >= base + L_INFIX {
                return self.fail(p);
            }
            set!(self, p, ARROW_PARAMS);
            let q = self.within(top, base, |s| s.params(p));
            if get!(self, q) != c::ARROW { self.fail(q) } else { q }
        }
    }

    /// Reads `( params ) => body` behind `async` from `(`; `anchor` is `async`. The parameters have been read as arguments before.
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

    // ------------------------------------------------------------------------------------------ statements

    #[inline(always)]
    unsafe fn block(&mut self, open: usize, role: u8) -> usize {
        unsafe {
            set!(self, open, role);
            self.block_rest(open)
        }
    }
    #[inline(never)]
    unsafe fn block_rest(&mut self, open: usize) -> usize {
        unsafe {
            let mut p = open + 1;
            loop {
                let x = get!(self, p);
                if x == c::RC {
                    link!(self, open, p);
                    link!(self, p, open);
                    return p + 1;
                }
                if x == c::EOF {
                    return self.fail(p);
                }
                p = self.stmt(p, FREE);
            }
        }
    }

    #[inline(never)]
    unsafe fn stmt(&mut self, p: usize, place: u32) -> usize {
        unsafe {
            let x = get!(self, p);
            if x == c::ID {
                if unlikely(get!(self, p + 1) == c::COLON) {
                    return self.labeled(p, place);
                }
                return self.expr_stmt(p);
            }
            if x == c::THIS {
                return self.expr_stmt(p);
            }
            match x {
                c::VAR => {
                    if unlikely(place >= BODY) && k!(self, p) == KwConst {
                        return self.fail(p);
                    }
                    let q = self.declarations(p);
                    let q = self.semicolon(q);
                    link!(self, p, q);
                    q
                }
                c::IF => {
                    let mut q = self.head(p + 1);
                    q = if likely(get!(self, q) == c::LC) { self.block_rest(q) } else { self.stmt(q, LAX) };
                    if get!(self, q) == c::ELSE {
                        let e = self.stmt(q + 1, LAX);
                        link!(self, q, e);
                        q = e;
                    }
                    link!(self, p, q);
                    q
                }
                c::RETURN => {
                    if unlikely(self.ctx & RETURN_CTX == 0) {
                        return self.fail(p);
                    }
                    let x = get!(self, p + 1);
                    let mut q = p + 1;
                    if x != c::SEMI && x != c::RC && x != c::EOF && !self.new_line_behind(p) {
                        q = self.seq(q);
                    }
                    let q = self.semicolon(q);
                    link!(self, p, q);
                    q
                }
                c::LC => self.block_rest(p),
                c::FN => {
                    if unlikely(place >= BODY) && (place == BODY || k!(self, p + 1) == Star) {
                        return self.fail(p);
                    }
                    self.function(p, p, FN_DECL, 0)
                }
                c::FOR => {
                    let q = self.for_head(p);
                    let q = self.stmt(q, BODY);
                    link!(self, p, q);
                    q
                }
                _ => self.stmt_rare(p, x, place),
            }
        }
    }

    /// `var a = 1, {b} = c`: everything up to the terminator, which the caller handles.
    #[inline(always)]
    unsafe fn declarations(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            let mut sep = p;
            loop {
                let start = q;
                q = self.binding(q);
                if likely(get!(self, q) == c::EQ) {
                    set!(self, q, INIT);
                    let e = self.one(q + 1);
                    link!(self, q, e);
                    q = e;
                } else if unlikely(q != start + 1) {
                    // A pattern without a value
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

    #[inline(always)]
    unsafe fn expr_stmt(&mut self, p: usize) -> usize {
        unsafe {
            let q = self.seq(p);
            let x = get!(self, q);
            if likely(x == c::SEMI) {
                return q + 1;
            }
            if x == c::RC || x == c::EOF {
                return q;
            }
            if self.nl(q) { q } else { self.fail(q) }
        }
    }

    #[inline(never)]
    unsafe fn labeled(&mut self, p: usize, place: u32) -> usize {
        unsafe {
            set!(self, p, LABEL);
            set!(self, p + 1, LABEL_COLON);
            // A label may name a function, but not where the labelled statement itself could not be one.
            let q = self.stmt(p + 2, if place == BODY { BODY } else { LAX });
            link!(self, p + 1, q);
            q
        }
    }

    #[inline(never)]
    unsafe fn stmt_rare(&mut self, p: usize, x: u8, place: u32) -> usize {
        unsafe {
            match x {
                c::SEMI => {
                    set!(self, p, EMPTY);
                    p + 1
                }
                c::LET => {
                    let n = k!(self, p + 1);
                    if place >= BODY {
                        // A name. `if (a) let` needs a line break or `;` behind it like any expression.
                        if n == LBracket {
                            return self.fail(p);
                        }
                    } else if is!(n, IDENTISH) || n == LBrace || n == LBracket {
                        set!(self, p, VAR);
                        let q = self.declarations(p);
                        let q = self.semicolon(q);
                        link!(self, p, q);
                        return q;
                    }
                    set!(self, p, c::ID);
                    self.ident_stmt(p, place)
                }
                c::WHILE | c::WITH => {
                    let q = self.head(p + 1);
                    let q = self.stmt(q, BODY);
                    link!(self, p, q);
                    q
                }
                c::DO => {
                    let q = self.stmt(p + 1, BODY);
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
                    if place >= BODY {
                        return self.fail(p);
                    }
                    self.class(p, CLASS_DECL)
                }
                c::ASYNC => {
                    if k!(self, p + 1) == KwFunction && !self.nl(p + 1) {
                        if place >= BODY {
                            return self.fail(p);
                        }
                        return self.function(p + 1, p, FN_DECL, AWAIT_CTX);
                    }
                    self.ident_stmt(p, place)
                }
                c::IMPORT => {
                    let k = k!(self, p + 1);
                    if k == LParen || k == Dot {
                        return self.expr_stmt(p);
                    }
                    if place != PROGRAM || !self.module {
                        return self.fail(p);
                    }
                    self.import(p)
                }
                c::EXPORT => {
                    if place != PROGRAM || !self.module {
                        return self.fail(p);
                    }
                    self.export(p)
                }
                c::YIELD | c::AWAIT | c::STATIC => self.ident_stmt(p, place),
                _ => self.expr_stmt(p),
            }
        }
    }

    /// A keyword used as a name starts a statement.
    unsafe fn ident_stmt(&mut self, p: usize, place: u32) -> usize {
        unsafe {
            if k!(self, p + 1) == Colon {
                if !is_name(k!(self, p), self.ctx) {
                    return self.fail(p);
                }
                return self.labeled(p, place);
            }
            self.expr_stmt(p)
        }
    }

    /// `( expression )`, returns the position after `)`.
    #[inline(always)]
    unsafe fn head(&mut self, p: usize) -> usize {
        unsafe {
            if unlikely(get!(self, p) != c::LP) {
                return self.fail(p);
            }
            set!(self, p, HEAD);
            self.group(p)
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
                loop {
                    let x = get!(self, q);
                    if x == c::CASE || x == c::DEFAULT || x == c::RC {
                        break;
                    }
                    if x == c::EOF {
                        return self.fail(q);
                    }
                    q = self.stmt(q, FREE);
                }
                link!(self, clause, q);
            }
            let q = self.close(open, q, c::RC);
            link!(self, p, q);
            q
        }
    }

    // ------------------------------------------------------------------------------------------ as in `ra`

    /// Line terminator behind token `i`; a space or nothing is the usual case.
    #[inline(always)]
    unsafe fn new_line_behind(&self, i: usize) -> bool {
        unsafe {
            let end = (*self.spans.add(i)).end;
            let gap = (*self.spans.add(i + 1)).start - end;
            unlikely(gap > 1 || *self.src.add(end as usize) <= b'\r') && self.nl(i + 1)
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
                KwVar | KwConst | KwFunction | KwClass => self.stmt(q, FREE),
                // Declarations only, not the variables `let` and `async`.
                KwLet if is!(next, IDENTISH) || matches!(next, LBracket | LBrace) => self.stmt(q, FREE),
                KwAsync if next == KwFunction && !self.nl(q + 1) => self.stmt(q, FREE),
                _ => return self.fail(q),
            };
            link!(self, p, e);
            e
        }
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
                q = self.noin_seq(q);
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
}
