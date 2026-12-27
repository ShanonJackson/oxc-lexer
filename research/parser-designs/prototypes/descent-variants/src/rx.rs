//! Recursive descent, rebuilt around where the cycles go: `rd` spends more than half of its time on mispredicted
//! branches, and most of the rest on taken ones.
//!
//! It is still recursive descent: one function per kind of bracket or statement, the call stack is the parse stack,
//! and control walks the tokens from left to right, deciding by the token at hand. What differs from `rd`:
//!
//! * `lanes` turns kinds into classes 32 tokens at a time and leaves them in the role lane. A class is the role a
//!   token usually has, so only exceptions are stored later, and every decision needs one load instead of two.
//! * A bracket is one loop (`frame`). Binary operators do not recurse: their positions wait on a small stack until a
//!   token arrives that binds no tighter. `a + b`, `a, b` and `a = b` all continue the same loop.
//! * An arrow is noticed at `=>`, a label at `:`. Nothing is looked up ahead for them.
//! * Bracket groups that are flat lists of single tokens, `()`, `(a)`, `[0]`, `(a, "b", 3)`, are recognised as a whole
//!   with one SIMD compare against the pattern `operand , operand , ...`.
//!
//! Everything rare is as in `rd`.
use crate::kinds::*;
use crate::roles::*;
use crate::simd::{V, and, eq, ld, likely, lut_kind, or, sel, sv, unlikely};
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
        EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, OROR = 18, ANDAND = 20, BOR = 21, XOR = 22, BAND = 23, EQL = 24, REL = 25,
        SHIFT = 27, ADD = 28, MUL = 30, POW = 31, UNOP = 32, AWAIT = 33, STATIC = 34, TPL = 35, ID = 36, STR = 37, NUM = 38,
        LIT = 40, THIS = 41, SUPER = 42, CLASS = 43, FN = 44, ASYNC = 46, NEW = 47, ELSE = 48, EXPORT = 49, DO = 50, VAR = 51,
        RETURN = 52, THROW = 53, BREAK = 54, CONTINUE = 55, DEBUGGER = 56, IF = 57, FOR = 58, WHILE = 59, YIELD = 60, IMPORT = 61,
        LET = 62, WITH = 63, TRY = 64, CATCH = 67, FINALLY = 68, SWITCH = 69, SPREAD = 71, PRIV = 72, EXTENDS = 74, INCDEC = 75,
        DOT = 76, QDOT = 77, ERR = 79, NAME = 80, COMMA = 88, DEFAULT = 122,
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

/// A pending operator is `(frame + level) << 32 | position`. Levels are classes; these are not infix operators.
const L_SEQ: u64 = 13 << 32;
const L_ASSIGN: u64 = 14 << 32;
const L_INFIX: u64 = 18 << 32;
const L_UNARY: u64 = 33 << 32;
/// Distance between the levels of nested frames.
const FRAME: u64 = 64 << 32;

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

pub struct Rx {
    role: *mut u8,
    link: *mut u32,
    k: *const u8,
    spans: *const Span,
    src: *const u8,
    n: usize,
    err: u32,
    /// Position of a `{ a = 1 }` that is only legal if a pattern claims it.
    cover: u32,
    ctx: u32,
    /// Last operator pending outside of the statement being read, and the level its expressions start at.
    top: *mut u64,
    base: u64,
    pending: Vec<u64>,
}
impl Default for Rx {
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
            cover: NO,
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

impl Rx {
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
        self.cover = NO;
        self.ctx = if t.module { AWAIT_CTX } else { 0 };
        self.top = self.pending.as_mut_ptr();
        self.base = FRAME;
        // SAFETY: all lanes were checked to be long enough; the lanes end in `EOF`, which every loop stops at.
        unsafe {
            Self::lanes(self.k, self.role, self.n);
            let mut p = 0;
            while p < self.n {
                p = self.stmt(p);
                if self.cover != NO {
                    let c = self.cover as usize;
                    self.fail(c);
                }
                if self.err != NO {
                    return Err(self.err as usize);
                }
            }
        }
        Ok(())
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
                        let (old_top, old_base) = (self.top, self.base);
                        self.top = top;
                        self.base = base + FRAME;
                        p = self.property(p);
                        self.top = old_top;
                        self.base = old_base;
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
                        if list {
                            if x == closer {
                                // `f()`, `[a, ]`
                                close!();
                            }
                            if x == c::SPREAD && sep + 1 == p {
                                push!(base + L_ASSIGN);
                                p += 1;
                                continue 'operand;
                            }
                            if F == f::ARRAY && x == c::COMMA && sep + 1 == p {
                                *link.add(sep) = p as u32;
                                sep = p;
                                p += 1;
                                continue 'operand;
                            }
                        }
                        // An arrow function and `yield` cannot be the operand of an operator.
                        p = self.primary(p, x, top, base, *top < base + L_INFIX);
                        if p & WHOLE != 0 {
                            p &= !WHOLE;
                            let after = *role.add(p);
                            if !(after == c::COMMA || after.wrapping_sub(c::CASE) <= c::TM - c::CASE) {
                                // Whatever comes next does not belong to this expression.
                                pop!(base + L_SEQ);
                                if bracket {
                                    return self.fail(p);
                                }
                                return p;
                            }
                        }
                    }
                    'after: loop {
                        let x = *role.add(p);
                        if x.wrapping_sub(c::OROR) <= c::MUL - c::OROR {
                            if noin && x == c::REL && k!(self, p) == KwIn {
                                pop!(base + L_SEQ);
                                return p;
                            }
                            let level = base + ((x as u64) << 32);
                            pop!(level);
                            push!(level);
                            p += 1;
                            continue 'operand;
                        }
                        if x == c::COMMA {
                            if one {
                                pop!(base + L_SEQ);
                                return p;
                            }
                            if list || F == f::OBJECT {
                                pop!(base + L_SEQ);
                                if F == f::OBJECT {
                                    *link.add(colon) = p as u32;
                                }
                                *link.add(sep) = p as u32;
                                sep = p;
                                p += 1;
                                if F == f::OBJECT { continue 'k } else { continue 'operand }
                            }
                            pop!(base + L_SEQ);
                            // `(a, ...b) =>` and `(a,) =>`: the caller turns the group into parameters.
                            if matches!(*role.add(p + 1), c::SPREAD | c::RP) {
                                return p;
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
                                return if F == f::GROUP { p } else { self.fail(p) };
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
                            *role.add(p) = CALL;
                            p = self.args(p, top, base + FRAME);
                            continue 'after;
                        }
                        if x == c::LB {
                            *role.add(p) = INDEX;
                            if *role.add(p + 2) == c::RB && (*role.add(p + 1)).wrapping_sub(c::TPL) < 7 {
                                *link.add(p) = p as u32 + 2;
                                *link.add(p + 2) = p as u32;
                                p += 3;
                            } else {
                                p = self.index(p, top, base + FRAME);
                            }
                            continue 'after;
                        }
                        if x == c::EQ || x == c::ASOP {
                            if *top >= base + L_INFIX {
                                return self.fail(p);
                            }
                            let last = *role.add(p - 1);
                            if !(last == c::ID || (last == c::NAME && x == c::EQ)) {
                                self.target_of(p, x, top, base);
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
                            // `a => b`: the parameter was read as a reference.
                            if *role.add(p - 1) != c::ID || *top >= base + L_INFIX || !self.lone(p - 1) {
                                return self.fail(p);
                            }
                            *role.add(p - 1) = BIND;
                            if self.nl(p) {
                                return self.fail(p);
                            }
                            if *role.add(p + 1) != c::LC {
                                push!(base + L_ASSIGN);
                                p += 1;
                                continue 'operand;
                            }
                            let q = self.body_in(p + 1, self.ctx & AWAIT_CTX, top, base);
                            *link.add(p) = q as u32;
                            p = q;
                            let after = *role.add(p);
                            if after == c::COMMA || after.wrapping_sub(c::CASE) <= c::TM - c::CASE {
                                continue 'after;
                            }
                            pop!(base + L_SEQ);
                            return if bracket { self.fail(p) } else { p };
                        }
                        // Rare operators
                        if x == c::QDOT {
                            let y = *role.add(p + 1);
                            if y == c::NAME {
                                p += 2;
                                continue 'after;
                            }
                            if y == c::LP || y == c::LB {
                                p += 1;
                                continue 'after;
                            }
                            return self.fail(p + 1);
                        }
                        if x == c::TPL {
                            *role.add(p) = TAGGED;
                            p += 1;
                            continue 'after;
                        }
                        if x == c::TH {
                            p = self.template_in(p, TAG_HEAD, top, base);
                            continue 'after;
                        }
                        if x == c::INCDEC && !self.nl(p) {
                            if !matches!(*role.add(p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
                                return self.fail(p);
                            }
                            p += 1;
                            let after = *role.add(p);
                            if !matches!(after, c::LP | c::LB | c::TH | c::TPL | c::DOT | c::QDOT | c::INCDEC) {
                                continue 'after;
                            }
                        }
                        if x == c::POW {
                            // Right associative, and nothing prefixed on its left.
                            if *top >= base + L_UNARY {
                                return self.fail(p);
                            }
                            push!(base + ((c::POW as u64) << 32));
                            p += 1;
                            continue 'operand;
                        }
                        // Anything else starts the next statement or is an error.
                        pop!(base + L_SEQ);
                        return if bracket && F != f::GROUP { self.fail(p) } else { p };
                    }
                }
            }
        }
    }

    /// `( ... )` of a call or `new`, from the opener, whose role is set.
    #[inline(never)]
    unsafe fn args(&mut self, open: usize, top: *mut u64, base: u64) -> usize {
        unsafe {
            if let Some(q) = self.flat_list(open, c::RP) {
                return q;
            }
            self.frame::<{ f::ARGS }>(open, open + 1, top, base)
        }
    }
    #[inline(never)]
    unsafe fn array(&mut self, open: usize, top: *mut u64, base: u64) -> usize {
        unsafe {
            if let Some(q) = self.flat_list(open, c::RB) {
                return q;
            }
            self.frame::<{ f::ARRAY }>(open, open + 1, top, base)
        }
    }
    #[inline(never)]
    unsafe fn index(&mut self, open: usize, top: *mut u64, base: u64) -> usize {
        unsafe { self.frame::<{ f::INDEX }>(open, open + 1, top, base) }
    }
    /// Links its brackets, or returns the position of what does not fit.
    #[inline(never)]
    unsafe fn group(&mut self, open: usize, top: *mut u64, base: u64) -> usize {
        unsafe { self.frame::<{ f::GROUP }>(open, open + 1, top, base) }
    }
    #[inline(never)]
    unsafe fn object(&mut self, open: usize, top: *mut u64, base: u64) -> usize {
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
    #[cold]
    #[inline(never)]
    unsafe fn noin_at(&mut self, p: usize, one: bool, top: *mut u64, base: u64) -> usize {
        unsafe {
            if one { self.frame::<{ f::ONE_NOIN }>(0, p, top, base) } else { self.frame::<{ f::SEQ_NOIN }>(0, p, top, base) }
        }
    }
    /// An assignment expression in code that keeps no operators pending itself.
    #[inline(always)]
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.one_at(p, self.top, self.base) }
    }
    #[inline(always)]
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.seq_at(p, self.top, self.base) }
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

    /// Whether the identifier at `i` is an operand of its own (`new a => b` has another).
    unsafe fn lone(&self, i: usize) -> bool {
        unsafe { is!(k!(self, i), IDENTISH) && (i == 0 || get!(self, i - 1) != NEW) }
    }

    /// Every operand that is not a single token. `x` is its class; `free` tells that no operator is waiting for it.
    #[inline(never)]
    unsafe fn primary(&mut self, p: usize, x: u8, top: *mut u64, base: u64, free: bool) -> usize {
        unsafe {
            match x {
                c::LP => self.paren(p, top, base + FRAME, free),
                c::LC => {
                    set!(self, p, OBJECT);
                    self.object(p, top, base + FRAME)
                }
                c::LB => {
                    set!(self, p, ARRAY);
                    self.array(p, top, base + FRAME)
                }
                c::FN => self.within(top, base, |s| s.function(p, p, FN_EXPR, 0)),
                c::TH => self.template_in(p, TPL_HEAD, top, base),
                _ => self.within(top, base, |s| s.primary_rare(p, x, free)),
            }
        }
    }

    #[inline(never)]
    unsafe fn primary_rare(&mut self, p: usize, x: u8, free: bool) -> usize {
        unsafe {
            match x {
                c::NEW => self.new_expr(p),
                c::CLASS => self.class(p, CLASS_EXPR),
                c::INCDEC => {
                    set!(self, p, PREFIX);
                    let q = self.operand(p + 1);
                    self.check_simple_target(p + 1, q);
                    link!(self, p, q);
                    q | self.no_postfix(q)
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
                    q | self.no_postfix(q)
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

    /// A finished `++a` or `await a` takes operators but nothing postfix; `operand` has consumed all of that.
    #[inline(always)]
    unsafe fn no_postfix(&self, _q: usize) -> usize {
        0
    }

    /// `( ... )` where an operand is expected: a group or an arrow function.
    #[inline(never)]
    unsafe fn paren(&mut self, p: usize, top: *mut u64, base: u64, free: bool) -> usize {
        unsafe {
            let outer = base - FRAME;
            let arrow = |s: &mut Self, reached: usize| {
                if !free {
                    return s.fail(p);
                }
                s.again(p + 1, reached);
                s.within(top, outer, |s| s.arrow_params(p, 0, p))
            };
            let x = get!(self, p + 1);
            if x == c::RP || x == c::SPREAD {
                return arrow(self, p + 1);
            }
            if x == c::ID {
                // `(a, b, c) =>` without parsing twice.
                let mut q = p + 2;
                while get!(self, q) == c::COMMA && get!(self, q + 1) == c::ID {
                    q += 2;
                }
                if get!(self, q) == c::RP && get!(self, q + 1) == c::ARROW {
                    return arrow(self, p + 1);
                }
            }
            set!(self, p, GROUP);
            let cover = self.cover;
            self.cover = NO;
            let q = self.group(p, top, base);
            if get!(self, q - 1) != c::RP || *self.link.add(p) as usize != q - 1 {
                // A trailing comma or a rest element is only legal before `=>`.
                if matches!(get!(self, q), c::COMMA | c::SPREAD) {
                    self.cover = cover;
                    self.err = NO;
                    return arrow(self, q);
                }
                return self.fail(q);
            }
            if get!(self, q) == c::ARROW {
                self.cover = cover;
                return arrow(self, q);
            }
            if cover != NO {
                self.cover = cover;
            }
            q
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

    /// The braces of an arrow function met in an expression.
    #[inline(never)]
    unsafe fn body_in(&mut self, open: usize, inner: u32, top: *mut u64, base: u64) -> usize {
        unsafe {
            let old = self.ctx;
            self.ctx = inner;
            let q = self.within(top, base, |s| s.block(open, FNBODY));
            self.ctx = old;
            q
        }
    }

    /// An object member that is not `key: value`.
    unsafe fn property(&mut self, p: usize) -> usize {
        unsafe {
            let x = get!(self, p);
            let k = k!(self, p);
            let next = k!(self, p + 1);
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
                    let q = self.args(p + 1, self.top, self.base);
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

    unsafe fn template_in(&mut self, head: usize, role: u8, top: *mut u64, base: u64) -> usize {
        unsafe {
            set!(self, head, role);
            let mut part = head;
            let mut p = head;
            loop {
                p = self.seq_at(p + 1, top, base + FRAME);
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
    unsafe fn template(&mut self, head: usize, role: u8) -> usize {
        unsafe { self.template_in(head, role, self.top, self.base) }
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
                    let e = self.seq(c + 1);
                    self.close(c, e, c::RP)
                }
                c::FN => self.function(c, c, FN_EXPR, 0),
                c::CLASS => self.class(c, CLASS_EXPR),
                c::LB => {
                    set!(self, c, ARRAY);
                    self.array(c, self.top, self.base)
                }
                c::LC => {
                    set!(self, c, OBJECT);
                    self.object(c, self.top, self.base)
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
                    c::LB => {
                        set!(self, q, INDEX);
                        q = self.index(q, self.top, self.base);
                    }
                    c::TPL => {
                        set!(self, q, TAGGED);
                        q += 1;
                    }
                    c::TH => q = self.template(q, TAG_HEAD),
                    c::LP => {
                        set!(self, q, NEWARGS);
                        q = self.args(q, self.top, self.base);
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
                c::INCDEC | c::PRIV => return self.primary_rare(p, x, false),
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => return self.primary_rare(p, x, false),
                _ => {
                    let q = self.primary(p, x, self.top, self.base - FRAME, false);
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
                        p = self.args(p, self.top, self.base);
                    }
                    c::LB => {
                        set!(self, p, INDEX);
                        p = self.index(p, self.top, self.base);
                    }
                    c::QDOT => match get!(self, p + 1) {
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
    unsafe fn target_of(&mut self, p: usize, x: u8, top: *mut u64, base: u64) {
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
                    let q = self.within(top, base, |s| s.target_pattern(open));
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

    // ------------------------------------------------------------------------------------------ statements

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
                p = self.stmt(p);
            }
        }
    }

    #[inline(never)]
    unsafe fn stmt(&mut self, p: usize) -> usize {
        unsafe {
            let x = get!(self, p);
            if x == c::ID || x == c::THIS {
                return self.expr_stmt(p);
            }
            match x {
                c::VAR => {
                    let q = self.var_decl(p, false);
                    let q = self.semicolon(q);
                    link!(self, p, q);
                    q
                }
                c::IF => {
                    let mut q = self.head(p + 1);
                    q = if likely(get!(self, q) == c::LC) { self.block(q, BLOCK) } else { self.stmt(q) };
                    if get!(self, q) == c::ELSE {
                        let e = self.stmt(q + 1);
                        link!(self, q, e);
                        q = e;
                    }
                    link!(self, p, q);
                    q
                }
                c::RETURN => {
                    let x = get!(self, p + 1);
                    let mut q = p + 1;
                    if x != c::SEMI && x != c::RC && x != c::EOF && !self.nl(q) {
                        q = self.seq(q);
                    }
                    let q = self.semicolon(q);
                    link!(self, p, q);
                    q
                }
                c::LC => self.block(p, BLOCK),
                c::FN => self.function(p, p, FN_DECL, 0),
                c::FOR => self.for_stmt(p),
                _ => self.stmt_rare(p, x),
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
            if x == c::COLON && q == p + 1 && is!(k!(self, p), IDENTISH) {
                return self.labeled(p);
            }
            if self.nl(q) { q } else { self.fail(q) }
        }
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
                    let n = k!(self, p + 1);
                    if is!(n, IDENTISH) || n == LBrace || n == LBracket {
                        set!(self, p, VAR);
                        let q = self.var_decl(p, false);
                        let q = self.semicolon(q);
                        link!(self, p, q);
                        return q;
                    }
                    set!(self, p, c::ID);
                    self.expr_stmt(p)
                }
                c::WHILE | c::WITH => {
                    let q = self.head(p + 1);
                    let q = self.stmt(q);
                    link!(self, p, q);
                    q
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
                        return self.expr_stmt(p);
                    }
                    self.import(p)
                }
                c::EXPORT => self.export(p),
                c::YIELD | c::AWAIT | c::STATIC => self.ident_stmt(p),
                _ => self.expr_stmt(p),
            }
        }
    }

    unsafe fn ident_stmt(&mut self, p: usize) -> usize {
        unsafe {
            if k!(self, p + 1) == Colon {
                return self.labeled(p);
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
            let q = self.group(p, self.top, self.base);
            // The frame also returns where a parenthesis is missing.
            if unlikely(*self.link.add(p) as usize != q - 1 || get!(self, q - 1) != c::RP) {
                return self.fail(q);
            }
            q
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
                    let e = if noin { self.noin_at(q + 1, true, self.top, self.base) } else { self.one(q + 1) };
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

    #[inline(never)]
    unsafe fn for_stmt(&mut self, p: usize) -> usize {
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
                q = self.noin_at(q, false, self.top, self.base);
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
            let q = self.close(open, q, c::RP);
            let q = self.stmt(q);
            link!(self, p, q);
            q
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
                loop {
                    let x = get!(self, q);
                    if x == c::CASE || x == c::DEFAULT || x == c::RC {
                        break;
                    }
                    if x == c::EOF {
                        return self.fail(q);
                    }
                    q = self.stmt(q);
                }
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
