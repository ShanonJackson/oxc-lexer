//! One recursive descent, many forms. The grammar is written once, as steps (`steps.rs`); the modules below say what a step is in the
//! machine: a function that ends with a jump, an arm of one `match`, a function that a trampoline calls.
use crate::kinds::*;
use crate::roles::*;
use crate::simd::{V, and, eq, ld, lut_kind, min, or, sel, sub, sv};
use crate::tape::{INFO_AT, LINK_AT, ROLE_AT};
use core::arch::x86_64::*;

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

pub const fn is_ident_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || matches!(k, KwLet | KwStatic | KwAsync | KwAwait | KwOf | KwFrom | KwAs | KwYield | KwAccessor | KwUsing)
}
pub const fn is_name_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || (k >= KwBreak && k != Invalid)
}
pub const IDENTISH: u8 = 1;
pub const NAMEISH: u8 = 2;
pub const KEYISH: u8 = 4;
pub static IS: [u8; 256] = {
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

pub const NO: u32 = u32::MAX;
/// Set in a position: a complete assignment expression ends there, no operator can follow.
pub const WHOLE: usize = 1 << 63;
/// Set in a class of the `act` lane: the token is not a simple operand but this itself.
pub const SELF: u8 = 0x80;

/// Answer of `stmt_rare`: it is an expression.
pub const EXPRESSION: usize = usize::MAX;


/// Parts of a table, chosen by the way an event is reached.
/// The class behind a simple operand
pub const A: usize = 0;
/// A token where an operand should start
pub const B: usize = 128;
/// Directly behind a closer or another operand that took several steps: a simple operand (the event is behind it), or the event itself
pub const C: usize = 256;
pub const D: usize = 384;
/// The class behind a simple operand that starts a statement, or a token that starts one
pub const S: usize = 512;
pub const R: usize = 640;

/// Levels of waiting entries, `level << 32 | position`. Below `PLAIN`: what holds statements or an expression.
pub const OPEN: u32 = 0;
pub const L_DECL: u32 = 1;
pub const L_EXPR: u32 = 2;
pub const L_ARROW: u32 = 3;
pub const L_BLOCK: u32 = 4;
pub const L_CLAUSE: u32 = 5;
pub const L_PROGRAM: u32 = 6;
/// What ends with the statement in it. An `if` may have an `else`.
pub const PLAIN: u32 = 8;
pub const IF_THEN: u32 = 9;
pub const STOP: u32 = 10;
/// Whatever ends where an assignment expression ends, then the infix operators at their class.
pub const LOW: u32 = 18;
pub const INFIX: u32 = c::OROR as u32;
pub const UNARY_LV: u32 = 33;


/// How far the lanes of the tree lie from the lane `info`.
pub const ROLE_FROM_INFO: usize = ROLE_AT - INFO_AT;
pub const LINK_FROM_INFO: usize = LINK_AT - INFO_AT;

/// Classes of 32 tokens, names behind a dot recognised, and which of them those are.
#[inline(always)]
unsafe fn classes(k: *const u8) -> (V, V) {
    unsafe {
        let b = crate::simd::b;
        let x = ld(k);
        let before = ld(k.sub(1));
        // Identifiers and private names, plain or escaped, and keywords
        let y = and(x, b(!16));
        let name = or(or(eq(y, b(Ident)), eq(y, b(PrivateIdent))), _mm256_cmpgt_epi8(_mm256_setzero_si256(), x));
        let (a, q) = (and(eq(before, b(Dot)), name), and(eq(before, b(OptionalChain)), name));
        (sel(sel(lut_kind(&RC, x), b(c::NAME), a), b(c::QNAME), q), or(a, q))
    }
}
/// The first pass: writes the classes to `role` and calls `store(i, class of the event behind an operand at i.., steps to it from the token in
/// front)` for every 32 tokens. With `EVERY` no token counts as a simple operand.
#[inline(always)]
unsafe fn first_pass<const EVERY: bool>(k: *const u8, role: *mut u8, n: usize, mut store: impl FnMut(usize, V, V)) {
    unsafe {
        let b = crate::simd::b;
        let (mut x, mut names) = classes(k);
        let mut i = 0;
        while i < n + 8 {
            sv(role.add(i), x);
            let (c0, name) = (x, names);
            (x, names) = classes(k.add(i + 32));
            if EVERY {
                store(i, or(c0, b(SELF)), b(1));
                i += 32;
                continue;
            }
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
            store(i, act, len);
            i += 32;
        }
        for j in 0..32 {
            *role.add(n + j) = c::EOF;
        }
    }
}
/// What follows a token, as position << 8 | class.
pub mod absolute {
    use super::*;
    pub type Info = u32;
    pub struct Lane;
    impl Lane {
        #[inline(always)]
        pub unsafe fn next(info: *const Info, i: usize) -> (usize, usize) {
            let e = unsafe { *info.add(i) } as usize;
            (e >> 8, e & 0xFF)
        }
        #[inline(never)]
        pub unsafe fn fill<const EVERY: bool>(k: *const u8, role: *mut u8, info: *mut Info, n: usize) {
            unsafe {
                // Position of the token in front, in the upper three bytes
                let mut at = _mm256_slli_epi32::<8>(_mm256_setr_epi32(-1, 0, 1, 2, 3, 4, 5, 6));
                let eight = _mm256_set1_epi32(8 << 8);
                let zero = _mm256_setzero_si256();
                first_pass::<EVERY>(k, role, n, |i, act, len| {
                    let (lo, hi) = (_mm256_unpacklo_epi8(act, len), _mm256_unpackhi_epi8(act, len));
                    let (a, b) = (_mm256_unpacklo_epi16(lo, zero), _mm256_unpackhi_epi16(lo, zero));
                    let (c, d) = (_mm256_unpacklo_epi16(hi, zero), _mm256_unpackhi_epi16(hi, zero));
                    let to = info.add(i).cast::<__m256i>();
                    for (j, v) in [
                        _mm256_permute2x128_si256::<0x20>(a, b), _mm256_permute2x128_si256::<0x20>(c, d),
                        _mm256_permute2x128_si256::<0x31>(a, b), _mm256_permute2x128_si256::<0x31>(c, d),
                    ].into_iter().enumerate() {
                        _mm256_storeu_si256(to.add(j), _mm256_add_epi32(at, v));
                        at = _mm256_add_epi32(at, eight);
                    }
                });
            }
        }
    }
}
/// What follows a token, as the way there << 8 | class.
pub mod relative {
    use super::*;
    pub type Info = u16;
    pub struct Lane;
    impl Lane {
        #[inline(always)]
        pub unsafe fn next(info: *const Info, i: usize) -> (usize, usize) {
            // Two loads, so that the way from one position to the next is a load and an addition
            let w = unsafe { info.add(i) }.cast::<u8>();
            unsafe { (i.wrapping_sub(1).wrapping_add(*w.add(1) as usize), *w as usize) }
        }
        #[inline(never)]
        pub unsafe fn fill<const EVERY: bool>(k: *const u8, role: *mut u8, info: *mut Info, n: usize) {
            unsafe {
                first_pass::<EVERY>(k, role, n, |i, act, len| {
                    let (lo, hi) = (_mm256_unpacklo_epi8(act, len), _mm256_unpackhi_epi8(act, len));
                    sv(info.add(i).cast(), _mm256_permute2x128_si256::<0x20>(lo, hi));
                    sv(info.add(i + 16).cast(), _mm256_permute2x128_si256::<0x31>(lo, hi));
                });
            }
        }
    }
}

// ------------------------------------------------------------------------------------------ forms of a step

/// Every step is a function; `step_fn!` says of which kind.
macro_rules! steps_as_functions { ($z:ident; plain { $( $name:ident => $body:block )+ } families { $( $g:ident: $t:ty [$($inst:ident = $v:expr),+ $(,)?] => $fbody:block )+ }) => {
    #[derive(Clone, Copy)]
    #[repr(transparent)]
    pub struct F(Step);
    impl F {
        $( pub const $name: F = F($name); )+
        $( $( pub const $inst: F = F($inst); )+ )+
    }
    $( step_fn! { $name, $z, {}, $body } )+
    $( family_fn! { $z, $g: $t, [$($inst = $v),+], $fbody } )+
}; }
macro_rules! family_fn { ($z:ident, $g:ident: $t:ty, [$($inst:ident = $v:expr),+], $body:block) => {
    $( step_fn! { $inst, $z, { const $g: $t = $v; }, $body } )+
}; }
/// Steps as functions that are found by their number.
macro_rules! steps_as_numbers { ($z:ident; plain { $( $name:ident => $body:block )+ } families { $( $g:ident: $t:ty [$($inst:ident = $v:expr),+ $(,)?] => $fbody:block )+ }) => {
    #[allow(non_camel_case_types)]
    #[derive(Clone, Copy)]
    #[repr(u8)]
    pub enum F { $($name,)+ $($($inst,)+)+ }
    static STEPS: [Step; [$(F::$name,)+ $($(F::$inst,)+)+].len()] = [$($name,)+ $($($inst,)+)+];
    $( step_fn! { $name, $z, {}, $body } )+
    $( family_fn! { $z, $g: $t, [$($inst = $v),+], $fbody } )+
}; }
macro_rules! numbered { () => { numbered!(@ $); }; (@ $d:tt) => {
    macro_rules! steps { ($d($d t:tt)*) => { steps_as_numbers! { $d($d t)* } }; }
}; }
/// Every step is an arm of one `match` in a loop.
macro_rules! steps_as_loop { ($z:ident; plain { $( $name:ident => $body:block )+ } families { $( $g:ident: $t:ty [$($inst:ident = $v:expr),+ $(,)?] => $fbody:block )+ }) => {
    #[allow(non_camel_case_types)]
    #[derive(Clone, Copy)]
    #[repr(u8)]
    pub enum F { $($name,)+ $($($inst,)+)+ }
    #[allow(unreachable_code, clippy::never_loop)]
    #[inline(never)]
    unsafe fn run(from: &St) -> usize {
        // A copy that the compiler can keep in registers
        let mut $z = St { ..*from };
        unsafe {
            loop {
                match $z.f {
                    $( F::$name => { recall!($z); $body } )+
                    $( $( F::$inst => { const $g: $t = $v; recall!($z); $fbody } )+ )+
                }
            }
        }
    }
}; }
/// In a loop, too, the other lanes are found from `info`, so that their pointers need no registers.
macro_rules! one_base { ($z:ident) => {
    $z.role = role_of!($z.info);
    $z.link = link_of!($z.info);
}; }
/// The base pointers of the other lanes, from the one the steps are given.
macro_rules! role_of { ($info:expr) => { $info.cast_mut().cast::<u8>().wrapping_add(ROLE_FROM_INFO) }; }
macro_rules! link_of { ($info:expr) => { $info.cast_mut().cast::<u8>().wrapping_add(LINK_FROM_INFO).cast::<u32>() }; }
/// A pointer as an argument in a vector register.
macro_rules! to_x { ($p:expr) => { f64::from_bits($p as u64) }; }
macro_rules! from_x { ($x:expr) => { $x.to_bits() as *mut _ }; }
/// What is found before the jump. Whatever is missing, `recall!` finds after it.
macro_rules! ahead_all { ($z:ident) => { refresh!($z); }; }
macro_rules! ahead_event { ($z:ident) => { from_token!($z, $z.p.wrapping_add(1)); }; }

/// `rust-preserve-none` and `become`, with the next event and what to do about it as arguments. The last argument is only for a shared jump.
/// (Twelve arguments are one too many: LLVM 23 loses the last one, in rax, in some of the jumps.)
macro_rules! steps_nine { () => { steps_nine!(@ $); }; (@ $d:tt) => {
    type Step = unsafe extern "rust-preserve-none" fn(*const Info, usize, usize, usize, F, *mut u64, *mut u64, *const F, *const F, F) -> usize;
    macro_rules! step_fn { ($d name:ident, $d z:ident, { $d($d pre:tt)* }, $d body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "rust-preserve-none" fn $d name(info: *const Info, p: usize, q: usize, c: usize, h: F, top: *mut u64, fp: *mut u64, tab: *const F, up: *const F, f: F) -> usize {
            $d($d pre)*
            let mut $d z = St { role: role_of!(info), link: link_of!(info), info, p, q, c, h, top, fp, tab, up, f };
            unsafe { $d body }
        }
    }; }
    macro_rules! enter { ($d z:ident, $d f:expr) => { ($d f.0)($d z.info, $d z.p, $d z.q, $d z.c, $d z.h, $d z.top, $d z.fp, $d z.tab, $d z.up, $d z.f) }; }
    macro_rules! go { ($d z:ident, $d f:expr) => { become enter!($d z, $d f) }; }
    macro_rules! leave { ($d z:ident, $d i:expr) => { return $d i }; }
    macro_rules! steps { ($d($d t:tt)*) => { steps_as_functions! { $d($d t)* } }; }
}; }
/// The same with nothing prepared.
macro_rules! steps_five { () => { steps_five!(@ $); }; (@ $d:tt) => {
    type Step = unsafe extern "rust-preserve-none" fn(*const Info, usize, *mut u64, *mut u64, *const F, *const F, F) -> usize;
    macro_rules! step_fn { ($d name:ident, $d z:ident, { $d($d pre:tt)* }, $d body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "rust-preserve-none" fn $d name(info: *const Info, p: usize, top: *mut u64, fp: *mut u64, tab: *const F, up: *const F, f: F) -> usize {
            $d($d pre)*
            unsafe {
                let mut $d z = St { role: role_of!(info), link: link_of!(info), info, p, q: 0, c: 0, h: F::wrong, top, fp, tab, up, f };
                refresh!($d z);
                $d body
            }
        }
    }; }
    macro_rules! enter { ($d z:ident, $d f:expr) => { ($d f.0)($d z.info, $d z.p, $d z.top, $d z.fp, $d z.tab, $d z.up, $d z.f) }; }
    macro_rules! go { ($d z:ident, $d f:expr) => { become enter!($d z, $d f) }; }
    macro_rules! leave { ($d z:ident, $d i:expr) => { return $d i }; }
    macro_rules! steps { ($d($d t:tt)*) => { steps_as_functions! { $d($d t)* } }; }
}; }

/// Functions on stable Rust that end with a call, which the optimiser turns into a jump. Position and class of the next event and what to do
/// about it are arguments: three lanes in one register, `q` and `c` in one register, `fp` and `up` in vector registers.
pub mod a2 {
    use super::absolute::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, F, *mut u64, *const F, f64, f64) -> usize;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(info: *const Info, p: usize, e: usize, h: F, top: *mut u64, tab: *const F, fp: f64, up: f64) -> usize {
            $($pre)*
            let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q: e >> 8, c: e & 0xFF, h, top, fp: from_x!(fp), tab, up: from_x!(up), f: h };
            unsafe { $body }
        }
    }; }
    macro_rules! enter { ($z:ident, $f:expr) => { ($f.0)($z.info, $z.p, $z.q << 8 | $z.c, $z.h, $z.top, $z.tab, to_x!($z.fp), to_x!($z.up)) }; }
    macro_rules! go { ($z:ident, $f:expr) => { return enter!($z, $f) }; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}
/// `ra`'s form with the same source: a calling convention without registers to save, and guaranteed jumps.
pub mod b2 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    steps_nine!();
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    include!("common.rs");
    include!("steps.rs");
}
/// The same with nothing prepared.
pub mod b0 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => {}; }
    steps_five!();
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    include!("common.rs");
    include!("steps.rs");
}

/// One function: `loop { match f { ... } }`, everything prepared before the next round.
pub mod l2 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    macro_rules! recall { ($z:ident) => { one_base!($z); }; }
    macro_rules! enter { ($z:ident, $f:expr) => { run(&$z) }; }
    macro_rules! go { ($z:ident, $f:expr) => {{ $z.f = $f; continue; }}; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_loop! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}
/// The same with nothing prepared.
pub mod l0 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => {}; }
    macro_rules! recall { ($z:ident) => { one_base!($z); refresh!($z); }; }
    macro_rules! enter { ($z:ident, $f:expr) => { run(&$z) }; }
    macro_rules! go { ($z:ident, $f:expr) => {{ $z.f = $f; continue; }}; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_loop! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}

/// `b2`, but all steps that look the next one up leave through one shared jump.
pub mod d2 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    steps_nine!();
    macro_rules! jump { ($z:ident, $f:expr) => {{ let f = $f; become dispatch($z.info, $z.p, $z.q, $z.c, $z.h, $z.top, $z.fp, $z.tab, $z.up, f) }}; }
    #[inline(never)]
    unsafe extern "rust-preserve-none" fn dispatch(info: *const Info, p: usize, q: usize, c: usize, h: F, top: *mut u64, fp: *mut u64, tab: *const F, up: *const F, f: F) -> usize {
        unsafe { become (f.0)(info, p, q, c, h, top, fp, tab, up, f) }
    }
    include!("common.rs");
    include!("steps.rs");
}
/// `b0` with one shared jump.
pub mod d0 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => {}; }
    steps_five!();
    macro_rules! jump { ($z:ident, $f:expr) => {{ let f = $f; become dispatch($z.info, $z.p, $z.top, $z.fp, $z.tab, $z.up, f) }}; }
    #[inline(never)]
    unsafe extern "rust-preserve-none" fn dispatch(info: *const Info, p: usize, top: *mut u64, fp: *mut u64, tab: *const F, up: *const F, f: F) -> usize {
        unsafe { become (f.0)(info, p, top, fp, tab, up, f) }
    }
    include!("common.rs");
    include!("steps.rs");
}
/// `b2`, but every token is an event.
pub mod e2 {
    use super::relative::{Info, Lane};
    const EVERY: bool = true;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    steps_nine!();
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    include!("common.rs");
    include!("steps.rs");
}
/// `b0`, but every token is an event.
pub mod e0 {
    use super::relative::{Info, Lane};
    const EVERY: bool = true;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => {}; }
    steps_five!();
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    include!("common.rs");
    include!("steps.rs");
}

/// `b0`, but the tables hold numbers of steps instead of their addresses, and the jump looks the address up: what a `match` has to do.
pub mod n0 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => {}; }
    numbered!();
    type Step = unsafe extern "rust-preserve-none" fn(*const Info, usize, *mut u64, *mut u64, *const F, *const F) -> usize;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "rust-preserve-none" fn $name(info: *const Info, p: usize, top: *mut u64, fp: *mut u64, tab: *const F, up: *const F) -> usize {
            $($pre)*
            unsafe {
                let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q: 0, c: 0, h: F::wrong, top, fp, tab, up, f: F::wrong };
                refresh!($z);
                $body
            }
        }
    }; }
    macro_rules! enter { ($z:ident, $f:expr) => { (*STEPS.as_ptr().add($f as usize))($z.info, $z.p, $z.top, $z.fp, $z.tab, $z.up) }; }
    macro_rules! go { ($z:ident, $f:expr) => { become enter!($z, $f) }; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    include!("common.rs");
    include!("steps.rs");
}
/// The same with everything prepared, apart from the address.
pub mod n2 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    numbered!();
    type Step = unsafe extern "rust-preserve-none" fn(*const Info, usize, usize, usize, F, *mut u64, *mut u64, *const F, *const F) -> usize;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "rust-preserve-none" fn $name(info: *const Info, p: usize, q: usize, c: usize, h: F, top: *mut u64, fp: *mut u64, tab: *const F, up: *const F) -> usize {
            $($pre)*
            let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q, c, h, top, fp, tab, up, f: h };
            unsafe { $body }
        }
    }; }
    macro_rules! enter { ($z:ident, $f:expr) => { (*STEPS.as_ptr().add($f as usize))($z.info, $z.p, $z.q, $z.c, $z.h, $z.top, $z.fp, $z.tab, $z.up) }; }
    macro_rules! go { ($z:ident, $f:expr) => { become enter!($z, $f) }; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    include!("common.rs");
    include!("steps.rs");
}

/// A trampoline: a step returns the next one and, in the second register, the positions of its event and of the one behind that.
/// The rest of the state is in memory.
pub mod t1 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_event!($z) }; }
    /// The next step and `p << 32 | q`; without a step the engine is done and the second value is the result.
    #[repr(C)]
    pub struct To {
        f: Option<Step>,
        e: u64,
    }
    type Step = unsafe extern "sysv64" fn(&mut St, *const Info, u64) -> To;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(s: &mut St, info: *const Info, e: u64) -> To {
            $($pre)*
            let mut keep = Keep { z: St { role: role_of!(info), link: link_of!(info), info, p: (e >> 32) as usize, q: e as u32 as usize, c: 0, ..*s }, s };
            let $z = &mut keep;
            unsafe {
                $z.z.c = *info.add(((e >> 32) as u32).wrapping_add(1) as usize).cast::<u8>() as usize;
                $z.z.h = *$z.z.tab.add($z.z.c);
                $body
            }
        }
    }; }
    /// Fields that a step has changed are written back when it returns.
    struct Keep<'a> {
        z: St,
        s: &'a mut St,
    }
    impl core::ops::Deref for Keep<'_> {
        type Target = St;
        #[inline(always)]
        fn deref(&self) -> &St {
            &self.z
        }
    }
    impl core::ops::DerefMut for Keep<'_> {
        #[inline(always)]
        fn deref_mut(&mut self) -> &mut St {
            &mut self.z
        }
    }
    #[inline(never)]
    unsafe fn run(z: &St, f: F) -> usize {
        unsafe {
            let mut s = St { ..*z };
            let mut to = To { f: Some(f.0), e: (z.p as u64) << 32 | z.q as u64 };
            while let Some(f) = to.f {
                to = f(&mut s, z.info, to.e);
            }
            to.e as usize
        }
    }
    macro_rules! enter { ($z:ident, $f:expr) => { run(&$z, $f) }; }
    macro_rules! go { ($z:ident, $f:expr) => {{
        let f = $f;
        $z.s.top = $z.z.top;
        $z.s.fp = $z.z.fp;
        $z.s.tab = $z.z.tab;
        $z.s.up = $z.z.up;
        return To { f: Some(f.0), e: ($z.z.p as u64) << 32 | $z.z.q as u64 }
    }}; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return To { f: None, e: $i as u64 } }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}

/// `s2`, but the jump is written down as an instruction, so that it does not depend on the optimiser. The stack pointer goes back to where
/// it was when the engine started, in case that the step has moved it.
pub mod j2 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, F, *mut u64, *const F, f64, f64) -> !;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(info: *const Info, p: usize, q: usize, h: F, top: *mut u64, tab: *const F, fp: f64, up: f64) -> ! {
            $($pre)*
            let c = unsafe { *info.add(p.wrapping_add(1)).cast::<u8>() } as usize;
            let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q, c, h, top, fp: from_x!(fp), tab, up: from_x!(up), f: h };
            unsafe { $body }
        }
    }; }
    /// Starts the engine: the steps never return, `leave!` does it for them. The word below the pointer to the parser keeps the stack
    /// pointer that every step starts with.
    #[inline(never)]
    unsafe fn run(z: &St, f: F) -> usize {
        let result: usize;
        // SAFETY: the called code follows the convention, apart from rbx and rbp, which it may change and which are saved here; it returns
        // with the stack as it was.
        unsafe {
            let outer = *z.info.cast::<usize>().sub(2);
            core::arch::asm!(
                "push rbx",
                "push rbp",
                "lea rax, [rsp - 8]",
                "mov [rdi - 16], rax",
                "call r10",
                "pop rbp",
                "pop rbx",
                in("r10") f.0,
                in("rdi") z.info,
                in("rsi") z.p,
                in("rdx") z.q,
                in("rcx") z.h.0,
                in("r8") z.top,
                in("r9") z.tab,
                in("xmm0") to_x!(z.fp),
                in("xmm1") to_x!(z.up),
                lateout("rax") result,
                out("r12") _, out("r13") _, out("r14") _, out("r15") _,
                clobber_abi("sysv64"),
            );
            *z.info.cast::<usize>().cast_mut().sub(2) = outer;
        }
        result
    }
    macro_rules! enter { ($z:ident, $f:expr) => { run(&$z, $f) }; }
    macro_rules! asm_jump { ($z:ident, $($to:tt)*) => {
        core::arch::asm!(
            "mov rsp, [rdi - 16]",
            "jmp {to}",
            to = $($to)*,
            in("rdi") $z.info, in("rsi") $z.p, in("rdx") $z.q, in("rcx") $z.h.0, in("r8") $z.top, in("r9") $z.tab,
            in("xmm0") to_x!($z.fp), in("xmm1") to_x!($z.up),
            options(noreturn, nostack),
        )
    }; }
    macro_rules! go {
        ($z:ident, F::$name:ident) => { asm_jump!($z, sym $name) };
        ($z:ident, $f:expr) => {{ let f = $f; asm_jump!($z, in(reg) f.0) }};
    }
    macro_rules! jump { ($z:ident, $f:expr) => {{ let f = $f; asm_jump!($z, in(reg) f.0) }}; }
    macro_rules! leave { ($z:ident, $i:expr) => {{
        let i: usize = $i;
        core::arch::asm!("mov rsp, [rdi - 16]", "ret", in("rdi") $z.info, in("rax") i, options(noreturn, nostack))
    }}; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}

/// `s5`, but the jump is written down as an instruction, so that it does not depend on the optimiser. The stack pointer goes back to where
/// it was when the engine started, in case that the step has moved it.
pub mod j5 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = false;
    macro_rules! ahead { ($z:ident) => { from_token!($z, $z.p.wrapping_add(1)); }; }
    type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, usize, *mut u64, *const F, f64) -> !;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(info: *const Info, p: usize, q: usize, c: usize, top: *mut u64, tab: *const F, fp: f64) -> ! {
            $($pre)*
            let h = unsafe { *tab.add(c) };
            let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q, c, h, top, fp: from_x!(fp), tab, up: tab, f: h };
            unsafe { $body }
        }
    }; }
    /// Starts the engine: the steps never return, `leave!` does it for them. The word below the pointer to the parser keeps the stack
    /// pointer that every step starts with.
    #[inline(never)]
    unsafe fn run(z: &St, f: F) -> usize {
        let result: usize;
        // SAFETY: the called code follows the convention, apart from rbx and rbp, which it may change and which are saved here; it returns
        // with the stack as it was.
        unsafe {
            let outer = *z.info.cast::<usize>().sub(2);
            core::arch::asm!(
                "push rbx",
                "push rbp",
                "lea rax, [rsp - 8]",
                "mov [rdi - 16], rax",
                "call r10",
                "pop rbp",
                "pop rbx",
                in("r10") f.0,
                in("rdi") z.info,
                in("rsi") z.p,
                in("rdx") z.q,
                in("rcx") z.c,
                in("r8") z.top,
                in("r9") z.tab,
                in("xmm0") to_x!(z.fp),
                lateout("rax") result,
                out("r12") _, out("r13") _, out("r14") _, out("r15") _,
                clobber_abi("sysv64"),
            );
            *z.info.cast::<usize>().cast_mut().sub(2) = outer;
        }
        result
    }
    macro_rules! enter { ($z:ident, $f:expr) => { run(&$z, $f) }; }
    macro_rules! asm_jump { ($z:ident, $($to:tt)*) => {
        core::arch::asm!(
            "mov rsp, [rdi - 16]",
            "jmp {to}",
            to = $($to)*,
            in("rdi") $z.info, in("rsi") $z.p, in("rdx") $z.q, in("rcx") $z.c, in("r8") $z.top, in("r9") $z.tab,
            in("xmm0") to_x!($z.fp),
            options(noreturn, nostack),
        )
    }; }
    macro_rules! go {
        ($z:ident, F::$name:ident) => { asm_jump!($z, sym $name) };
        ($z:ident, $f:expr) => {{ let f = $f; asm_jump!($z, in(reg) f.0) }};
    }
    macro_rules! jump { ($z:ident, $f:expr) => {{ let f = $f; asm_jump!($z, in(reg) f.0) }}; }
    macro_rules! leave { ($z:ident, $i:expr) => {{
        let i: usize = $i;
        core::arch::asm!("mov rsp, [rdi - 16]", "ret", in("rdi") $z.info, in("rax") i, options(noreturn, nostack))
    }}; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}

/// `b2` with the larger lane.
pub mod ab {
    use super::absolute::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    steps_nine!();
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    include!("common.rs");
    include!("steps.rs");
}
/// `a2` with the smaller lane. The class of the next event is read again from the lane by the steps that need it.
pub mod s2 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, F, *mut u64, *const F, f64, f64) -> usize;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(info: *const Info, p: usize, q: usize, h: F, top: *mut u64, tab: *const F, fp: f64, up: f64) -> usize {
            $($pre)*
            let c = unsafe { *info.add(p.wrapping_add(1)).cast::<u8>() } as usize;
            let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q, c, h, top, fp: from_x!(fp), tab, up: from_x!(up), f: h };
            unsafe { $body }
        }
    }; }
    macro_rules! enter { ($z:ident, $f:expr) => { ($f.0)($z.info, $z.p, $z.q, $z.h, $z.top, $z.tab, to_x!($z.fp), to_x!($z.up)) }; }
    macro_rules! go { ($z:ident, $f:expr) => { return enter!($z, $f) }; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}
/// `s2`, but the place around the bracket stays on the explicit stack.
pub mod s3 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = false;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, F, *mut u64, *const F, f64) -> usize;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(info: *const Info, p: usize, q: usize, h: F, top: *mut u64, tab: *const F, fp: f64) -> usize {
            $($pre)*
            let c = unsafe { *info.add(p.wrapping_add(1)).cast::<u8>() } as usize;
            let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q, c, h, top, fp: from_x!(fp), tab, up: tab, f: h };
            unsafe { $body }
        }
    }; }
    macro_rules! enter { ($z:ident, $f:expr) => { ($f.0)($z.info, $z.p, $z.q, $z.h, $z.top, $z.tab, to_x!($z.fp)) }; }
    macro_rules! go { ($z:ident, $f:expr) => { return enter!($z, $f) }; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}
/// `s3`, but the class of the next event is an argument and what to do about it is not.
pub mod s5 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = false;
    macro_rules! ahead { ($z:ident) => { from_token!($z, $z.p.wrapping_add(1)); }; }
    type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, usize, *mut u64, *const F, f64) -> usize;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(info: *const Info, p: usize, q: usize, c: usize, top: *mut u64, tab: *const F, fp: f64) -> usize {
            $($pre)*
            let h = unsafe { *tab.add(c) };
            let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q, c, h, top, fp: from_x!(fp), tab, up: tab, f: h };
            unsafe { $body }
        }
    }; }
    macro_rules! enter { ($z:ident, $f:expr) => { ($f.0)($z.info, $z.p, $z.q, $z.c, $z.top, $z.tab, to_x!($z.fp)) }; }
    macro_rules! go { ($z:ident, $f:expr) => { return enter!($z, $f) }; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}
/// Everything that a jump may wait for is in integer registers; `p`, which is mostly written to memory, and `fp` are in vector registers.
pub mod s7 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = false;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, F, *mut u64, *const F, f32, f64) -> usize;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(info: *const Info, q: usize, c: usize, h: F, top: *mut u64, tab: *const F, p: f32, fp: f64) -> usize {
            $($pre)*
            let p = p.to_bits() as usize;
            let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q, c, h, top, fp: from_x!(fp), tab, up: tab, f: h };
            unsafe { $body }
        }
    }; }
    macro_rules! enter { ($z:ident, $f:expr) => { ($f.0)($z.info, $z.q, $z.c, $z.h, $z.top, $z.tab, f32::from_bits($z.p as u32), to_x!($z.fp)) }; }
    macro_rules! go { ($z:ident, $f:expr) => { return enter!($z, $f) }; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}
/// `s1` with the place around the bracket on the explicit stack: the state fits into the six registers for integers.
pub mod s4 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = false;
    macro_rules! ahead { ($z:ident) => { ahead_event!($z) }; }
    type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, *mut u64, *const F, *mut u64) -> usize;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(info: *const Info, p: usize, q: usize, top: *mut u64, tab: *const F, fp: *mut u64) -> usize {
            $($pre)*
            let c = unsafe { *info.add(p.wrapping_add(1)).cast::<u8>() } as usize;
            let h = unsafe { *tab.add(c) };
            let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q, c, h, top, fp, tab, up: tab, f: h };
            unsafe { $body }
        }
    }; }
    macro_rules! enter { ($z:ident, $f:expr) => { ($f.0)($z.info, $z.p, $z.q, $z.top, $z.tab, $z.fp) }; }
    macro_rules! go { ($z:ident, $f:expr) => { return enter!($z, $f) }; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}
/// `s2`, but what will probably be done about the next event is not looked up before the jump.
pub mod s1 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_event!($z) }; }
    type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, *mut u64, *const F, *mut u64, f64) -> usize;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(info: *const Info, p: usize, q: usize, top: *mut u64, tab: *const F, fp: *mut u64, up: f64) -> usize {
            $($pre)*
            let c = unsafe { *info.add(p.wrapping_add(1)).cast::<u8>() } as usize;
            let h = unsafe { *tab.add(c) };
            let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q, c, h, top, fp, tab, up: from_x!(up), f: h };
            unsafe { $body }
        }
    }; }
    macro_rules! enter { ($z:ident, $f:expr) => { ($f.0)($z.info, $z.p, $z.q, $z.top, $z.tab, $z.fp, to_x!($z.up)) }; }
    macro_rules! go { ($z:ident, $f:expr) => { return enter!($z, $f) }; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}
/// `s2` with nothing prepared: a step is given the event at hand and looks for the next one itself. The rest fits into six registers.
pub mod s0 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => {}; }
    type Step = unsafe extern "sysv64" fn(*const Info, usize, *mut u64, *const F, *mut u64, *const F) -> usize;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(info: *const Info, p: usize, top: *mut u64, tab: *const F, fp: *mut u64, up: *const F) -> usize {
            $($pre)*
            unsafe {
                let mut $z = St { role: role_of!(info), link: link_of!(info), info, p, q: 0, c: 0, h: F::wrong, top, fp, tab, up, f: F::wrong };
                refresh!($z);
                $body
            }
        }
    }; }
    macro_rules! enter { ($z:ident, $f:expr) => { ($f.0)($z.info, $z.p, $z.top, $z.tab, $z.fp, $z.up) }; }
    macro_rules! go { ($z:ident, $f:expr) => { return enter!($z, $f) }; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}

/// The same, but the class of the next event shares a register with the position of the one at hand.
pub mod r3 {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    const UP: bool = true;
    macro_rules! ahead { ($z:ident) => { ahead_all!($z) }; }
    type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, F, *mut u64, *const F, f64, f64) -> usize;
    macro_rules! step_fn { ($name:ident, $z:ident, { $($pre:tt)* }, $body:block) => {
        #[allow(unused_mut, unreachable_code)]
        unsafe extern "sysv64" fn $name(info: *const Info, pc: usize, q: usize, h: F, top: *mut u64, tab: *const F, fp: f64, up: f64) -> usize {
            $($pre)*
            let mut $z = St { role: role_of!(info), link: link_of!(info), info, p: pc as u32 as usize, q, c: pc >> 32, h, top, fp: from_x!(fp), tab, up: from_x!(up), f: h };
            unsafe { $body }
        }
    }; }
    macro_rules! enter { ($z:ident, $f:expr) => { ($f.0)($z.info, $z.c << 32 | $z.p as u32 as usize, $z.q, $z.h, $z.top, $z.tab, to_x!($z.fp), to_x!($z.up)) }; }
    macro_rules! go { ($z:ident, $f:expr) => { return enter!($z, $f) }; }
    macro_rules! jump { ($z:ident, $f:expr) => { go!($z, $f) }; }
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    macro_rules! steps { ($($t:tt)*) => { steps_as_functions! { $($t)* } }; }
    include!("common.rs");
    include!("steps.rs");
}

/// Only the first pass, to see what it costs.
macro_rules! first_only { ($($name:ident: $lane:ident),+) => { $(
    #[derive(Default)]
    pub struct $name;
    impl $name {
        pub fn reserve(&mut self, _: usize) {}
        pub fn parse(&mut self, t: &crate::tape::Tape, out: &mut crate::tape::Out) -> Result<(), usize> {
            // SAFETY: the lanes of the arena are long enough for the tape.
            unsafe { $lane::Lane::fill::<false>(t.padded_kinds(), out.role.as_mut_ptr(), out.base.add(INFO_AT).cast(), t.n) };
            Ok(())
        }
    }
)+ }; }
first_only! { FirstAbsolute: absolute, FirstRelative: relative }

pub mod re {
    use super::relative::{Info, Lane};
    const EVERY: bool = false;
    include!("re_body.rs");
}
/// The same, but every token is visited: only the classes come from the first pass.
pub mod rv {
    use super::relative::{Info, Lane};
    const EVERY: bool = true;
    include!("re_body.rs");
}
