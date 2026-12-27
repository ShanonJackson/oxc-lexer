//! Recursive descent as a chain of jumps, on stable Rust.
//!
//! In: the lexer's tape, that is the kind of every token, their spans and the source. Out: a flat tree, one byte per token for its role and one
//! number per token for its link: brackets link to each other, operators and keywords to the first token behind what they hold (`roles.rs`).
//!
//! # How it works
//!
//! * *Events.* Most tokens need no decision; in `a.b.c + 1;` only `+` and `;` do. A first pass gives every token its class and says what follows if
//!   an operand is due there: the class of the next event and how far it is (`Info`). The parser goes from event to event and never visits
//!   `a.b.c` or `1`. The pass is written once in terms of a dozen vector operations, which exist for AVX2, SSE4.1 and NEON; the first two are
//!   chosen when the program runs. `plain_first_pass` does without vectors.
//! * *Places.* What an event means depends on the place in the grammar. Each kind of place has a table from the class of the event to the step
//!   that takes care of it (`T_ARGS`, `T_DECL`, ...). The table of the current place does what a return address does in ordinary recursive
//!   descent.
//! * *Steps.* A step is a small function. It handles one event and goes on to the step for the next one with a jump, so no step returns before the
//!   end, and all state lives in registers (`State`). Position and class of the next event are found by the step in front of it: that way the
//!   processor learns earlier whether it guessed the next jump right, and wrong guesses are most of what parsing costs.
//! * *Waiting entries.* Whatever is not finished (an operator without its right side, an open bracket, a statement) waits on an explicit stack.
//!   When its end is known, its link is written and the entry is dropped.
//! * Whatever is rare (classes, templates, patterns, `switch`, `try`, modules, ...) is an ordinary function of `Tail`. These call each other and
//!   start the engine again for the statements and expressions inside of them; only they use the machine's stack.
//!
//! # How a step goes on to the next, and what of that is guaranteed
//!
//! Rust has no stable way to demand a jump (`become` is unstable). So the same steps can be compiled in three forms; `build.rs` picks one
//! by setting `cfg(steps = "...")`, and the environment variable `STEPS` overrides that.
//!
//! * `"jump"`: a step is an `extern "sysv64"` (elsewhere `extern "C"`) function whose last act is the call of the next step. LLVM turns such a
//!   call into a jump if nothing is left to do after it. It does so at every opt-level but 0, as long as all arguments fit into registers,
//!   caller and callee have the same calling convention, and the step has no local variable whose address escapes or that needs an alignment
//!   of more than 16 bytes. *This merely works*; Rust does not promise it. If it stopped working, results would stay right, but every event
//!   would cost a stack frame, and a file of some ten thousand events would overflow the stack. So a build must check it:
//!   `tests/small_stack.rs` parses long files on a small stack, and `tools/check_steps.py` reads the machine code and finds every step that
//!   calls a step.
//! * `"asm"` (x86-64 only): the jump is written down as an instruction, and in front of it the stack pointer is set back to where it was when the
//!   engine started. No optimisation is needed for that, so it works in every build. What it relies on are the rules for `asm!` blocks that do
//!   not return.
//! * `"return"`: a step returns the next one to a loop that calls it. Nothing about it is special. For builds without optimisation, Miri, and
//!   targets nobody has looked at. It takes about 30% more time than the other two.
//!
//! Known traps for `"jump"`, which `build.rs` avoids: at opt-level 0 the calls stay calls; thread and memory sanitizer put code behind them; and with
//! `-C control-flow-guard` on Windows LLVM (as of 23.1.5) loses the target of every call through a pointer to an `extern "sysv64"` function.
//!
//! # For whoever changes a step
//!
//! A step that calls a function has to save the registers of the state around the call, and it does so on every way through it. So whatever needs
//! a call and is not needed every time belongs in a step of its own: compare `arrow`, `arrow_apart` and `arrow_here`. For the same reason steps are
//! `#[inline(never)]`.
#![allow(non_upper_case_globals, reason = "kinds and steps have the names they have elsewhere")]
use crate::kinds::*;
use crate::roles::*;
use crate::tape::{INFO_AT, LINK_AT, Out, ROLE_AT, Tape};
use oxc_span::Span;
use std::hint::{cold_path, select_unpredictable};

#[inline(always)]
fn likely(c: bool) -> bool {
    if !c {
        cold_path();
    }
    c
}
#[inline(always)]
fn unlikely(c: bool) -> bool {
    if c {
        cold_path();
    }
    c
}

// ------------------------------------------------------------------------------------------------------------------------- classes of tokens

/// The class of a token is what the grammar knows it by. Most classes are at the same time the role that the token has if nobody says
/// otherwise (`roles::NORM` folds the rest). The order serves range checks: everything from `CASE` to `TM` ends an expression, `OROR` to `MUL` are
/// infix operators by ascending precedence, `TPL` to `THIS` are complete operands.
mod c {
    macro_rules! classes { ($($n:ident = $v:expr),+ $(,)?) => { $(pub const $n: u8 = $v;)+ } }
    classes! {
        LC = 2, TH = 3, CASE = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, SEMI = 11, TM = 12,
        EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, QQ = 18, OROR = 19, ANDAND = 20, BOR = 21, XOR = 22, BAND = 23, EQL = 24, REL = 25,
        SHIFT = 26, ADD = 27, MUL = 28, POW = 31, UNOP = 32, AWAIT = 33, STATIC = 34, TPL = 35, ID = 36, STR = 37, NUM = 38,
        LIT = 40, THIS = 41, SUPER = 42, CLASS = 43, ASYNC = 46, NEW = 47, ELSE = 48, EXPORT = 49, DO = 50, VAR = 51,
        RETURN = 52, THROW = 53, BREAK = 54, CONTINUE = 55, DEBUGGER = 56, IF = 57, FOR = 58, WHILE = 59, YIELD = 60, IMPORT = 61,
        LET = 62, WITH = 63, TRY = 64, CATCH = 67, FINALLY = 68, SWITCH = 69, SPREAD = 71, PRIV = 72, EXTENDS = 74, INCDEC = 75,
        DOT = 76, QDOT = 77, FN = 78, ERR = 79, COMMA = 88, COLON = 93, LP = 101, LB = 102, DEFAULT = 122,
        // Names behind `.` and `?.`. `NAME` differs from `ID` in a single bit; what `QNAME` ends cannot be assigned to.
        NAME = 44, QNAME = 103,
    }
}
/// Classes by the kind that the lexer gives.
static CLASS: [u8; 256] = {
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

/// What a token of some kind may be used as: a variable, a property name behind a dot, the key of an object member.
const IDENTISH: u8 = 1;
const NAMEISH: u8 = 2;
const KEYISH: u8 = 4;
static USE: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let k = i as u8;
        let ident = k == Ident || k == IdentEscaped;
        if ident || matches!(k, KwLet | KwStatic | KwAsync | KwAwait | KwOf | KwFrom | KwAs | KwYield | KwAccessor | KwUsing) {
            t[i] |= IDENTISH;
        }
        if ident || (k >= KwBreak && k != Invalid) {
            t[i] |= NAMEISH | KEYISH;
        }
        if matches!(k, String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex) {
            t[i] |= KEYISH;
        }
        i += 1;
    }
    t
};
#[inline(always)]
fn is(kind: u8, what: u8) -> bool {
    USE[kind as usize] & what != 0
}

/// What the code around a token is: in a generator `yield` is an operator, in async code and at the top of a module `await` is one, and `return`
/// belongs in functions.
const YIELD_CTX: u32 = 2;
const AWAIT_CTX: u32 = 4;
const RETURN_CTX: u32 = 8;
const ANY: u32 = 128;
/// The contexts in which a kind cannot be a name; whatever is no identifier is none in `ANY` of them.
static RESERVED: [u8; 256] = {
    let mut t = [ANY as u8; 256];
    let mut i = 0;
    while i < 256 {
        if USE[i] & IDENTISH != 0 {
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
#[inline(always)]
fn is_name(kind: u8, ctx: u32) -> bool {
    RESERVED[kind as usize] as u32 & (ctx | ANY) == 0
}

// ------------------------------------------------------------------------------------------------------------------------- the first pass

/// What the first pass knows about token `i`, if an operand is due there. Low byte: the class of the next event. If a simple operand starts at `i`
/// (a name, a literal, `this`, each with up to two `.name` behind it), that is the token behind the operand. Otherwise it is `i` itself, and
/// the class has the bit `ITSELF`. High byte: the way from token `i - 1` to the event: 2, 4, 6, or 1 for `i` itself.
type Info = u16;
/// Set in the class of an event: it stands where an operand was due.
const ITSELF: u8 = 0x80;

/// Writes the classes of all tokens to `role` and what follows them to `info`. `widest` limits the size of the vectors, for tests.
///
/// # Safety
/// `k` has 32 readable bytes in front, all lanes have room for 64 tokens more than `n`, and the 128 kinds from `n` on are `Eof`.
unsafe fn first_pass(k: *const u8, role: *mut u8, info: *mut Info, n: usize, widest: usize) {
    unsafe {
        #[cfg(target_arch = "x86_64")]
        {
            if widest >= 32 && std::arch::is_x86_feature_detected!("avx2") {
                return avx2::first_pass(k, role, info, n);
            }
            if widest >= 16 && std::arch::is_x86_feature_detected!("sse4.1") {
                return sse41::first_pass(k, role, info, n);
            }
        }
        #[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
        if widest >= 16 {
            return neon::first_pass(k, role, info, n);
        }
        let _ = widest;
        plain_first_pass(k, role, info, n);
    }
}

/// `CLASS`, then the same behind a `.` and behind a `?.`, where names are properties. Identifiers and private names, plain or escaped, are names, and
/// so are keywords, which are the kinds from 128 on.
static CLASS_BEHIND: [[u8; 256]; 3] = {
    let mut t = [CLASS; 3];
    let mut i = 0;
    while i < 256 {
        if matches!(i as u8, Ident | IdentEscaped | PrivateIdent | PrivateIdentEscaped) || i >= 128 {
            t[1][i] = c::NAME;
            t[2][i] = c::QNAME;
        }
        i += 1;
    }
    t
};

/// Token by token, for processors without a vector form. It also says best what those do. No branches: they would be mispredicted all the time.
unsafe fn plain_first_pass(k: *const u8, role: *mut u8, info: *mut Info, n: usize) {
    unsafe {
        for i in 0..n {
            let before = *k.add(i).sub(1);
            let row = (before == Dot) as usize + 2 * (before == OptionalChain) as usize;
            *role.add(i) = CLASS_BEHIND[row][*k.add(i) as usize];
        }
        role.add(n).write_bytes(c::EOF, 32);
        for i in 0..n + 8 {
            // The classes of eight tokens, that of token `i` lowest
            let classes = u64::from_le(role.add(i).cast::<u64>().read_unaligned());
            let class = classes as u8;
            let one = (classes >> 16) as u8 == c::NAME;
            let two = one & ((classes >> 32) as u8 == c::NAME);
            // The operand's length without its first token
            let more = 2 * (one as u16 + two as u16);
            let behind = (classes >> (8 + 8 * more)) as u8;
            // A name behind a dot counts as an operand too: the engine looks behind a dot only if the operand in front was not simple.
            let operand = (class.wrapping_sub(c::TPL) <= c::THIS - c::TPL) | (class == c::NAME) | (class == c::QNAME);
            *info.add(i) = select_unpredictable(operand, behind as u16 | (2 + more) << 8, (class | ITSELF) as u16 | 1 << 8);
        }
    }
}

/// The same in vectors of `WIDTH` tokens. What it is made of differs from processor to processor; `pick(m, a, b)` is `a` where `m` is set, and
/// `further::<I>(v, w)` are the tokens `I` further on if `w` follows `v`.
#[cfg(any(target_arch = "x86_64", all(target_arch = "aarch64", target_feature = "neon")))]
macro_rules! vector_first_pass { ($feature:literal) => {
    use super::{CLASS, Dot, ITSELF, Ident, Info, OptionalChain, PrivateIdent, c};

    /// Classes, and which of them are names behind a dot.
    #[target_feature(enable = $feature)]
    #[inline]
    unsafe fn classes(k: *const u8) -> (V, V) {
        unsafe {
            let (kind, before) = (load(k), load(k.sub(1)));
            // Escaped identifiers and private names differ from plain ones in one bit
            let plain = and(kind, all(!16));
            let name = or(or(eq(plain, all(Ident)), eq(plain, all(PrivateIdent))), from_128(kind));
            let dot = and(eq(before, all(Dot)), name);
            let chain = and(eq(before, all(OptionalChain)), name);
            (pick(chain, all(c::QNAME), pick(dot, all(c::NAME), class_of(kind))), or(dot, chain))
        }
    }

    #[target_feature(enable = $feature)]
    pub unsafe fn first_pass(k: *const u8, role: *mut u8, info: *mut Info, n: usize) {
        unsafe {
            let (mut class, mut name) = classes(k);
            let mut i = 0;
            while i < n + 8 {
                store(role.add(i), class);
                let (this, this_name) = (class, name);
                (class, name) = classes(k.add(i + WIDTH));
                let one = eq(further::<2>(this, class), all(c::NAME));
                let two = and(one, eq(further::<4>(this, class), all(c::NAME)));
                let behind = pick(two, further::<5>(this, class), pick(one, further::<3>(this, class), further::<1>(this, class)));
                let x = sub(this, all(c::TPL));
                let leaf = eq(min(x, all(c::THIS - c::TPL)), x);
                let operand = or(leaf, this_name);
                // 1, or 2, 4 or 6 with an operand; `one` and `two` count as -1 each
                let hops = add(one, two);
                let way = add(all(1), and(operand, sub(all(1), add(hops, hops))));
                store_pairs(info.add(i), pick(operand, behind, or(this, all(ITSELF))), way);
                i += WIDTH;
            }
            role.add(n).write_bytes(c::EOF, 32);
        }
    }
}; }
/// The functions it is made of: `name(arguments) -> result { ... }`
#[cfg(any(target_arch = "x86_64", all(target_arch = "aarch64", target_feature = "neon")))]
macro_rules! operations { ($feature:literal; $($name:ident $(<const $i:ident>)? ($($x:ident: $t:ty),*) $(-> $r:ty)? $body:block)+) => { $(
    #[target_feature(enable = $feature)]
    #[inline]
    #[allow(unused_unsafe)] // Only what reads or writes memory is unsafe in here
    unsafe fn $name $(<const $i: i32>)? ($($x: $t),*) $(-> $r)? {
        unsafe { $body }
    }
)+ }; }

#[cfg(target_arch = "x86_64")]
mod avx2 {
    use core::arch::x86_64::*;
    type V = __m256i;
    const WIDTH: usize = 32;
    vector_first_pass!("avx2");
    operations! { "avx2";
        load(p: *const u8) -> V { _mm256_loadu_si256(p.cast()) }
        store(p: *mut u8, v: V) { _mm256_storeu_si256(p.cast(), v) }
        all(x: u8) -> V { _mm256_set1_epi8(x as i8) }
        and(a: V, b: V) -> V { _mm256_and_si256(a, b) }
        or(a: V, b: V) -> V { _mm256_or_si256(a, b) }
        add(a: V, b: V) -> V { _mm256_add_epi8(a, b) }
        sub(a: V, b: V) -> V { _mm256_sub_epi8(a, b) }
        min(a: V, b: V) -> V { _mm256_min_epu8(a, b) }
        eq(a: V, b: V) -> V { _mm256_cmpeq_epi8(a, b) }
        from_128(a: V) -> V { _mm256_cmpgt_epi8(_mm256_setzero_si256(), a) }
        pick(m: V, a: V, b: V) -> V { select(b, a, m) }
        // `m ? c : a` by the top bit of each byte of `m`. That is `vpblendvb`, but a loop full of it takes the clock of a Xeon (Cascade Lake) from 3.4 to
        // 2.9 GHz, until 0.7 ms behind it. Four plain instructions do not. Zen keeps its clock: there the feature `blend` may be a little faster.
        select(a: V, c: V, m: V) -> V {
            if cfg!(feature = "blend") {
                return _mm256_blendv_epi8(a, c, m);
            }
            let mut m = _mm256_cmpgt_epi8(_mm256_setzero_si256(), m);
            // Without this LLVM makes a blend of it again.
            core::arch::asm!("/* {0} */", inout(ymm_reg) m, options(pure, nomem, nostack, preserves_flags));
            _mm256_or_si256(_mm256_and_si256(m, c), _mm256_andnot_si256(m, a))
        }
        further<const I>(v: V, w: V) -> V { _mm256_alignr_epi8::<I>(_mm256_permute2x128_si256::<0x21>(v, w), v) }
        // `CLASS[kind]`: one row of 16 entries for each upper half of a kind, picked by its bits. Kinds are below 96 or in 128..208; `Invalid`,
        // which is 255, gets the class of 207, which is no kind and thus `ERR`, too.
        class_of(kind: V) -> V {
            let low = and(kind, all(15));
            let row = |i: usize| _mm256_shuffle_epi8(_mm256_broadcastsi128_si256(_mm_loadu_si128(CLASS.as_ptr().add(16 * i).cast())), low);
            let (bit4, bit5, bit6) = (_mm256_slli_epi16::<3>(kind), _mm256_slli_epi16::<2>(kind), _mm256_slli_epi16::<1>(kind));
            let two = |i: usize| select(row(i), row(i + 1), bit4);
            let lower = select(select(two(0), two(2), bit5), two(4), bit6);
            let upper = select(select(two(8), two(10), bit5), row(12), bit6);
            select(lower, upper, kind)
        }
        // `a[0] | b[0] << 8` and so on
        store_pairs(p: *mut u16, a: V, b: V) {
            let (lo, hi) = (_mm256_unpacklo_epi8(a, b), _mm256_unpackhi_epi8(a, b));
            _mm256_storeu_si256(p.cast(), _mm256_permute2x128_si256::<0x20>(lo, hi));
            _mm256_storeu_si256(p.add(16).cast(), _mm256_permute2x128_si256::<0x31>(lo, hi));
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod sse41 {
    use core::arch::x86_64::*;
    type V = __m128i;
    const WIDTH: usize = 16;
    vector_first_pass!("sse4.1");
    operations! { "sse4.1";
        load(p: *const u8) -> V { _mm_loadu_si128(p.cast()) }
        store(p: *mut u8, v: V) { _mm_storeu_si128(p.cast(), v) }
        all(x: u8) -> V { _mm_set1_epi8(x as i8) }
        and(a: V, b: V) -> V { _mm_and_si128(a, b) }
        or(a: V, b: V) -> V { _mm_or_si128(a, b) }
        add(a: V, b: V) -> V { _mm_add_epi8(a, b) }
        sub(a: V, b: V) -> V { _mm_sub_epi8(a, b) }
        min(a: V, b: V) -> V { _mm_min_epu8(a, b) }
        eq(a: V, b: V) -> V { _mm_cmpeq_epi8(a, b) }
        from_128(a: V) -> V { _mm_cmpgt_epi8(_mm_setzero_si128(), a) }
        pick(m: V, a: V, b: V) -> V { _mm_blendv_epi8(b, a, m) }
        further<const I>(v: V, w: V) -> V { _mm_alignr_epi8::<I>(w, v) }
        // See `avx2`
        class_of(kind: V) -> V {
            let low = and(kind, all(15));
            let row = |i: usize| _mm_shuffle_epi8(_mm_loadu_si128(CLASS.as_ptr().add(16 * i).cast()), low);
            let (bit4, bit5, bit6) = (_mm_slli_epi16::<3>(kind), _mm_slli_epi16::<2>(kind), _mm_slli_epi16::<1>(kind));
            let two = |i: usize| _mm_blendv_epi8(row(i), row(i + 1), bit4);
            let lower = _mm_blendv_epi8(_mm_blendv_epi8(two(0), two(2), bit5), two(4), bit6);
            let upper = _mm_blendv_epi8(_mm_blendv_epi8(two(8), two(10), bit5), row(12), bit6);
            _mm_blendv_epi8(lower, upper, kind)
        }
        store_pairs(p: *mut u16, a: V, b: V) {
            _mm_storeu_si128(p.cast(), _mm_unpacklo_epi8(a, b));
            _mm_storeu_si128(p.add(8).cast(), _mm_unpackhi_epi8(a, b));
        }
    }
}

#[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
mod neon {
    use core::arch::aarch64::*;
    type V = uint8x16_t;
    const WIDTH: usize = 16;
    vector_first_pass!("neon");
    operations! { "neon";
        load(p: *const u8) -> V { vld1q_u8(p) }
        store(p: *mut u8, v: V) { vst1q_u8(p, v) }
        all(x: u8) -> V { vdupq_n_u8(x) }
        and(a: V, b: V) -> V { vandq_u8(a, b) }
        or(a: V, b: V) -> V { vorrq_u8(a, b) }
        add(a: V, b: V) -> V { vaddq_u8(a, b) }
        sub(a: V, b: V) -> V { vsubq_u8(a, b) }
        min(a: V, b: V) -> V { vminq_u8(a, b) }
        eq(a: V, b: V) -> V { vceqq_u8(a, b) }
        from_128(a: V) -> V { vcgeq_u8(a, vdupq_n_u8(128)) }
        pick(m: V, a: V, b: V) -> V { vbslq_u8(m, a, b) }
        further<const I>(v: V, w: V) -> V { vextq_u8::<I>(v, w) }
        // `CLASS[kind]`. An index behind the end of a table leaves what is there already, so that `Invalid` stays `ERR`; the other kinds are
        // below 96 or in 128..208.
        class_of(kind: V) -> V {
            let t = CLASS.as_ptr();
            let class = vqtbx4q_u8(all(c::ERR), vld1q_u8_x4(t), kind);
            let class = vqtbx2q_u8(class, vld1q_u8_x2(t.add(64)), sub(kind, all(64)));
            let class = vqtbx4q_u8(class, vld1q_u8_x4(t.add(128)), sub(kind, all(128)));
            vqtbx1q_u8(class, vld1q_u8(t.add(192)), sub(kind, all(192)))
        }
        store_pairs(p: *mut u16, a: V, b: V) { vst2q_u8(p.cast(), uint8x16x2_t(a, b)) }
    }
}

// ------------------------------------------------------------------------------------------------------------------------- the parser

/// No position.
const NONE_AT: u32 = u32::MAX;
const NOWHERE: usize = usize::MAX;
/// Set in a position: a complete assignment expression ends there, no operator can follow.
const WHOLE: usize = 1 << (usize::BITS - 1);
/// Answers of `statement_rare`: it is an expression, or a keyword that is the name of a label.
const EXPRESSION: usize = usize::MAX;
const LABELED: usize = usize::MAX - 1;

/// Everything about one parse that the steps do not carry with them.
pub struct Tail {
    roles: *mut u8,
    links: *mut u32,
    info: *const Info,
    kinds: *const u8,
    spans: *const Span,
    src: *const u8,
    n: usize,
    /// The first error.
    err: u32,
    /// The number of `{ a = 1 }` that no pattern has claimed yet, which they need to be legal, and the place of the last one.
    covers: u32,
    cover: u32,
    /// Every token in front of this one has been read. A literal or a group that turns out to be a pattern or a parameter list takes its default
    /// values and computed keys from there: reading them again would double the work with every level of `(a = (b = (c = 1) => 1) => 1) => 1`.
    known: usize,
    module: bool,
    /// See `YIELD_CTX`.
    ctx: u32,
    /// The last waiting entry, for functions that start the engine again.
    top: *mut u64,
    waiting: Vec<u64>,
    /// The first pass uses vectors of at most this many bytes. For tests; 0 means none at all.
    pub widest: usize,
}
impl Default for Tail {
    fn default() -> Self {
        use std::ptr::{null, null_mut};
        Self {
            roles: null_mut(),
            links: null_mut(),
            info: null(),
            kinds: null(),
            spans: null(),
            src: null(),
            n: 0,
            err: NONE_AT,
            covers: 0,
            cover: 0,
            known: 0,
            module: false,
            ctx: 0,
            top: null_mut(),
            waiting: Vec::new(),
            widest: 32,
        }
    }
}

impl Tail {
    /// Makes room for files of `n` tokens.
    pub fn reserve(&mut self, n: usize) {
        // At most four entries per token: a bracket.
        if self.waiting.len() < 4 * n + 64 {
            self.waiting = vec![0; 4 * n + 64];
        }
    }

    /// Writes the tree to `out`. Fails with the token at which the program stops being legal.
    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        assert!(t.spans.len() >= t.n);
        if t.n > out.room() {
            return Err(out.room());
        }
        self.reserve(t.n);
        let base = out.base();
        // SAFETY: that is where the lanes of the arena are; each has room for 64 tokens more than `room()`.
        let info = unsafe {
            self.roles = base.add(ROLE_AT);
            self.links = base.add(LINK_AT).cast();
            base.add(INFO_AT).cast::<Info>()
        };
        self.info = info;
        self.kinds = t.padded_kinds();
        self.spans = t.spans.as_ptr();
        self.src = t.src.as_ptr();
        self.n = t.n;
        self.err = NONE_AT;
        self.covers = 0;
        self.cover = 0;
        self.known = 0;
        self.module = t.module;
        // The tape does not tell a script from a CommonJS module, whose top level is the body of a function: `return` passes there.
        self.ctx = if t.module { AWAIT_CTX } else { RETURN_CTX };
        // Several steps write the links of three entries without asking whether that many wait. These are for nobody.
        self.waiting[..8].fill(t.n as u64 + 60);
        // SAFETY: all lanes are long enough, as checked, and end in `Eof`, at which every loop stops.
        unsafe {
            self.top = self.waiting.as_mut_ptr().add(7);
            first_pass(self.kinds, self.roles, info, self.n, self.widest);
            let hashbang = self.kind(0) == Hashbang;
            if hashbang {
                self.set(0, HASHBANG);
            }
            self.statements(hashbang as usize, L_PROGRAM, self.n + 60);
        }
        if self.covers != 0 {
            self.fail(self.cover as usize);
        }
        if self.err != NONE_AT { Err(self.err as usize) } else { Ok(()) }
    }
}

// ------------------------------------------------------------------------------------------------------------------------- waiting entries

// An entry is `level << 32 | position`. A bracket takes four: the entry that its surroundings stand on, their table, and twice the bracket itself,
// so that behind `fp` there is always an entry whose link may be written.

/// Levels up to here belong to entries that hold statements or an expression.
const OPEN: u32 = 0;
/// Bodies of function declarations, function expressions and arrow functions
const L_DECL: u32 = 1;
const L_EXPR: u32 = 2;
const L_ARROW: u32 = 3;
/// A block, a `case` and a program that were read on their own: the engine stops at their end.
const L_BLOCK: u32 = 4;
const L_CLAUSE: u32 = 5;
const L_PROGRAM: u32 = 6;
/// What ends with the statement in it: a loop, `return`, ... That has to be a statement, no declaration. In a `LAX` place (behind `else` and most
/// labels) a plain function may stand all the same, and behind an `if`, which may have an `else`.
const PLAIN: u32 = 8;
const LAX: u32 = 9;
const IF_THEN: u32 = 10;
/// A single statement that was read on its own: the body of `do`, or anything (behind `export`).
const STOP: u32 = 11;
const STOP_FREE: u32 = 12;
/// Whether what an entry of this level holds has to be a statement, no declaration.
#[inline(always)]
fn is_body(level: u32) -> bool {
    level.wrapping_sub(PLAIN) <= STOP - PLAIN
}
/// What ends where an assignment expression ends: `=`, `=>`, `,`, `...`
const LOW: u32 = 18;
/// Infix operators wait with their class as the level, prefix operators with this.
const INFIX: u32 = c::OROR as u32;
const PREFIXED: u32 = 33;
/// Above all operators, so that whatever comes next takes the way of rare things: a `??`, which does not mix with `&&` and `||`, and the `?.` of an
/// operand, which cannot be assigned to.
const COALESCE: u32 = 40;
const CHAIN: u32 = 41;

#[inline(always)]
unsafe fn level(entry: *const u64) -> u32 {
    unsafe { *entry.cast::<u32>().add(1) }
}
#[inline(always)]
unsafe fn position(entry: *const u64) -> usize {
    unsafe { *entry.cast::<u32>() as usize }
}
#[inline(always)]
unsafe fn put(entry: *mut u64, level: u32, position: usize) {
    unsafe {
        entry.cast::<u32>().write(position as u32);
        entry.cast::<u32>().add(1).write(level);
    }
}

// ------------------------------------------------------------------------------------------------------------------------- what steps carry

/// The state between two steps.
struct State {
    /// The lane of the first pass. The other lanes lie at constant distances from it, and the pointer to the parser is in front of it, so this one
    /// register reaches everything.
    info: *const Info,
    /// The event at hand.
    p: usize,
    /// The next one, and its class (with `ITSELF` if there is no operand in front of it). Always what `info` says about token `p + 1`.
    q: usize,
    c: usize,
    /// The step for the next event, if an operand is due in front of it and the place stays the same. Looked up first thing in every step.
    h: F,
    /// The last waiting entry, and the one that the current bracket or statement stands on.
    top: *mut u64,
    fp: *mut u64,
    /// The table of the current place.
    table: *const F,
}
impl State {
    #[inline(always)]
    fn roles(&self) -> *mut u8 {
        self.info.cast_mut().cast::<u8>().wrapping_add(ROLE_AT - INFO_AT)
    }
    /// Class of token `i`, or its role once that is decided.
    #[inline(always)]
    unsafe fn at(&self, i: usize) -> u8 {
        unsafe { *self.roles().add(i) }
    }
    #[inline(always)]
    unsafe fn set(&self, i: usize, role: u8) {
        unsafe { *self.roles().add(i) = role }
    }
    #[inline(always)]
    fn links(&self) -> *mut u32 {
        self.info.cast_mut().cast::<u8>().wrapping_add(LINK_AT - INFO_AT).cast()
    }
    #[inline(always)]
    unsafe fn link(&self, i: usize, to: usize) {
        unsafe { *self.links().add(i) = to as u32 }
    }
    /// Links both brackets to each other.
    #[inline(always)]
    unsafe fn pair(&self, open: usize, close: usize) {
        unsafe {
            self.link(open, close);
            self.link(close, open);
        }
    }
    /// Everything else about this parse.
    #[inline(always)]
    unsafe fn cx(&self) -> *mut Tail {
        unsafe { *self.info.cast::<u8>().sub(8).cast::<*mut Tail>() }
    }
    /// The parser, for a function that may start the engine again: that needs to know which entries are taken.
    #[inline(always)]
    unsafe fn call(&self) -> *mut Tail {
        unsafe {
            let cx = self.cx();
            (*cx).top = self.top;
            cx
        }
    }

    /// The next event is the one at or behind token `i`.
    #[inline(always)]
    unsafe fn look(&mut self, i: usize) {
        unsafe {
            let info = self.info.add(i).cast::<u8>();
            self.q = i.wrapping_sub(1).wrapping_add(*info.add(1) as usize);
            self.c = *info as usize;
        }
    }
    /// Token `i` is the event at hand.
    #[inline(always)]
    unsafe fn go_to(&mut self, i: usize) {
        unsafe {
            self.p = i;
            self.look(i.wrapping_add(1));
        }
    }

    #[inline(always)]
    unsafe fn wait(&mut self, level: u32, i: usize) {
        unsafe {
            self.top = self.top.add(1);
            put(self.top, level, i);
        }
    }
    /// Operators that hold at least as tightly as `least` end at `p`.
    #[inline(always)]
    unsafe fn pop(&mut self, least: u32) {
        unsafe {
            while level(self.top) >= least {
                self.link(position(self.top), self.p);
                self.top = self.top.sub(1);
            }
        }
    }
    /// A bracket or `?` at `i` opens a place with this table.
    #[inline(always)]
    unsafe fn open(&mut self, table: &'static Table, i: usize) {
        unsafe {
            let t = self.top;
            *t.add(1) = self.fp as u64;
            *t.add(2) = self.table as u64;
            *t.add(3) = i as u64;
            *t.add(4) = i as u64;
            self.fp = t.add(3);
            self.top = t.add(4);
            self.table = table.as_ptr();
        }
    }
    /// Back to the place around the bracket.
    #[inline(always)]
    unsafe fn shut(&mut self) {
        unsafe {
            let t = self.fp;
            self.top = t.sub(3);
            self.table = *t.sub(1) as *const F;
            self.fp = *t.sub(2) as *mut u64;
        }
    }
    /// The first two entries in this bracket end at `p`; if there is one, it is written twice. See `settle!`.
    #[inline(always)]
    unsafe fn settle_two(&self) {
        unsafe {
            self.link(position(self.fp.add(1)), self.p);
            self.link(position(self.top), self.p);
        }
    }
    /// Everything that waits in this statement ends in front of token `i`. Usually that is up to three entries, and further down there are
    /// always some whose link may be written.
    #[inline(always)]
    unsafe fn settle_statement(&self, i: usize) {
        unsafe {
            self.link(position(self.top), i);
            self.link(position(self.top.sub(1)), i);
            self.link(position(self.top.sub(2)), i);
            let mut t = self.top.sub(3);
            while unlikely(t > self.fp) {
                self.link(position(t), i);
                t = t.sub(1);
            }
        }
    }
    /// The braces of a function open at `open`. `held` is the token whose link is the end of the function along with that of `fun`.
    #[inline(always)]
    unsafe fn open_body(&mut self, level: u32, fun: usize, held: usize, open: usize, ctx: u32) {
        unsafe {
            let t = self.top;
            self.set(open, FNBODY);
            *t.add(1) = self.fp as u64;
            *t.add(2) = self.table as u64;
            put(t.add(3), ctx, held);
            put(t.add(4), OPEN, fun);
            put(t.add(5), level, open);
            self.top = t.add(5);
            self.fp = self.top;
            self.look(open + 1);
        }
    }

    /// Whether this is the head of a `for`, where an `in` ends the expression.
    #[inline(always)]
    fn no_in(&self) -> bool {
        self.table == ONE_NO_IN.as_ptr() || self.table == SEQ_NO_IN.as_ptr()
    }
    /// Whether the line certainly does not end between tokens `i` and `i + 1`: they touch, or there is one space.
    #[inline(always)]
    unsafe fn same_line(&self, i: usize) -> bool {
        unsafe {
            let cx = self.cx();
            let end = (*(*cx).spans.add(i)).end;
            let gap = (*(*cx).spans.add(i + 1)).start - end;
            gap == 0 || gap == 1 && *(*cx).src.add(end as usize) > b'\r'
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------------- what a step is

/// A step. Tables hold these.
#[derive(Clone, Copy)]
#[repr(transparent)]
struct F(Step);

/// Entries of a table are in three parts of 256: what to do about the next event if an operand is due, directly behind something that ended with a
/// closer, and at the start of a statement. The class of the event picks from a part, and with `ITSELF` it picks from its second half.
const DUE: usize = 0;
const CLOSED: usize = 256;
const START: usize = 512;
type Table = [F; 512];

/// Functions that end with the call of the next one.
#[cfg(steps = "jump")]
mod form {
    use super::*;
    /// Six integers fit into registers on x86-64, so `fp`, which few jumps wait for, goes into a vector register.
    #[cfg(target_arch = "x86_64")]
    pub type Fp = f64;
    #[cfg(target_arch = "x86_64")]
    pub type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, usize, *mut u64, *const F, Fp) -> usize;
    #[cfg(target_arch = "x86_64")]
    macro_rules! step_fn { ($($t:tt)*) => { step_as_jump! { "sysv64" $($t)* } }; }

    #[cfg(not(target_arch = "x86_64"))]
    pub type Fp = *mut u64;
    #[cfg(not(target_arch = "x86_64"))]
    pub type Step = unsafe extern "C" fn(*const Info, usize, usize, usize, *mut u64, *const F, Fp) -> usize;
    #[cfg(not(target_arch = "x86_64"))]
    macro_rules! step_fn { ($($t:tt)*) => { step_as_jump! { "C" $($t)* } }; }

    #[inline(always)]
    pub fn pack(fp: *mut u64) -> Fp {
        #[cfg(target_arch = "x86_64")]
        return f64::from_bits(fp as u64);
        #[cfg(not(target_arch = "x86_64"))]
        fp
    }
    #[inline(always)]
    pub fn unpack(fp: Fp) -> *mut u64 {
        #[cfg(target_arch = "x86_64")]
        return fp.to_bits() as *mut u64;
        #[cfg(not(target_arch = "x86_64"))]
        fp
    }

    macro_rules! step_as_jump { ($abi:literal $name:ident, $z:ident, { $($before:tt)* }, $body:block) => {
        #[inline(never)]
        unsafe extern $abi fn $name(info: *const Info, p: usize, q: usize, c: usize, top: *mut u64, table: *const F, fp: form::Fp) -> usize {
            $($before)*
            unsafe {
                #[allow(unused_mut)]
                let mut $z = State { info, p, q, c, h: *table.add(c), top, table, fp: form::unpack(fp) };
                $body
            }
        }
    }; }
    /// On to step `f`. Nothing may come after this call, not even a conversion of its result.
    macro_rules! go { ($z:ident, $f:expr) => {
        return ($f.0)($z.info, $z.p, $z.q, $z.c, $z.top, $z.table, form::pack($z.fp))
    }; }
    /// Out of the engine, which stopped at token `i`.
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    pub(super) use {go, leave, step_as_jump, step_fn};

    /// Runs the engine from step `f` on; returns where it stopped.
    pub unsafe fn run(z: State, f: F) -> usize {
        unsafe { (f.0)(z.info, z.p, z.q, z.c, z.top, z.table, pack(z.fp)) }
    }
}

/// Functions that never return and end with a jump instruction.
#[cfg(steps = "asm")]
mod form {
    use super::*;
    use std::arch::asm;
    pub type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, usize, *mut u64, *const F, f64) -> !;

    macro_rules! step_fn { ($name:ident, $z:ident, { $($before:tt)* }, $body:block) => {
        #[inline(never)]
        unsafe extern "sysv64" fn $name(info: *const Info, p: usize, q: usize, c: usize, top: *mut u64, table: *const F, fp: f64) -> ! {
            $($before)*
            unsafe {
                #[allow(unused_mut)]
                let mut $z = State { info, p, q, c, h: *table.add(c), top, table, fp: fp.to_bits() as *mut u64 };
                $body
            }
        }
    }; }
    /// On to step `f`, as if `run` had just called it: the arguments are where a called function finds them, and the stack pointer is where
    /// `run` left it, whatever this step has put on the stack. None of it is needed any more, and nothing in it has a destructor.
    macro_rules! go {
        ($z:ident, F::$name:ident) => { go!(@ $z, sym $name) };
        ($z:ident, $f:expr) => { go!(@ $z, in(reg) $f.0) };
        (@ $z:ident, $($next:tt)*) => { std::arch::asm!(
            "mov rsp, [rdi - 16]",
            "jmp {next}",
            next = $($next)*,
            in("rdi") $z.info, in("rsi") $z.p, in("rdx") $z.q, in("rcx") $z.c, in("r8") $z.top, in("r9") $z.table,
            in("xmm0") f64::from_bits($z.fp as u64),
            options(noreturn, nostack)
        ) };
    }
    /// Back to `run`, whose return address is where the stack pointer was when the first step started.
    macro_rules! leave { ($z:ident, $i:expr) => {{
        let i: usize = $i;
        std::arch::asm!("mov rsp, [rdi - 16]", "ret", in("rdi") $z.info, in("rax") i, options(noreturn, nostack))
    }}; }
    pub(super) use {go, leave, step_fn};

    /// Runs the engine from step `f` on; returns where it stopped. The engine may be running already, further out: its stack pointer is put
    /// back afterwards.
    pub unsafe fn run(z: State, f: F) -> usize {
        unsafe {
            let rsp = z.info.cast::<u8>().sub(16).cast::<u64>().cast_mut();
            let outer = *rsp;
            let end;
            asm!(
                // Steps never return, so they do not put back the registers that a function has to. These two cannot be named below.
                "push rbx",
                "push rbp",
                // Where the stack pointer will be when the first step starts
                "lea rax, [rsp - 8]",
                "mov [rdi - 16], rax",
                "call r10",
                "pop rbp",
                "pop rbx",
                in("r10") f.0,
                in("rdi") z.info, in("rsi") z.p, in("rdx") z.q, in("rcx") z.c, in("r8") z.top, in("r9") z.table,
                in("xmm0") f64::from_bits(z.fp as u64),
                lateout("rax") end,
                out("r12") _, out("r13") _, out("r14") _, out("r15") _,
                clobber_abi("sysv64"),
            );
            *rsp = outer;
            end
        }
    }
}

/// Functions that a loop calls and that return the next one.
#[cfg(not(any(steps = "jump", steps = "asm")))]
mod form {
    use super::*;
    pub type Step = unsafe fn(&mut State) -> Option<F>;

    macro_rules! step_fn { ($name:ident, $z:ident, { $($before:tt)* }, $body:block) => {
        unsafe fn $name($z: &mut State) -> Option<F> {
            $($before)*
            unsafe {
                $z.h = *$z.table.add($z.c);
                $body
            }
        }
    }; }
    /// On to step `f`.
    macro_rules! go { ($z:ident, $f:expr) => { return Some($f) }; }
    /// Out of the engine, which stopped at token `i`.
    macro_rules! leave { ($z:ident, $i:expr) => {{
        $z.p = $i;
        return None
    }}; }
    pub(super) use {go, leave, step_fn};

    /// Runs the engine from step `f` on; returns where it stopped.
    pub unsafe fn run(mut z: State, f: F) -> usize {
        let mut next = Some(f);
        while let Some(f) = next {
            next = unsafe { (f.0)(&mut z) };
        }
        z.p
    }
}
use form::*;

/// Steps: `name => { what it does }`. Every way through a step ends in `go!`, `leave!`, or one of the macros below, which end in these.
macro_rules! steps { ($z:ident; $($name:ident => $body:block)+) => {
    #[allow(dead_code, reason = "one form jumps to some steps without their entry")]
    impl F {
        $( const $name: F = F($name); )+
    }
    $( step_fn! { $name, $z, {}, $body } )+
}; }
/// Steps that differ in a constant only.
macro_rules! family { ($z:ident; $by:ident: $t:ty [$($name:ident = $v:expr),+ $(,)?] => $body:block) => {
    #[allow(dead_code, reason = "one form jumps to some steps without their entry")]
    impl F {
        $( const $name: F = F($name); )+
    }
    $( step_fn! { $name, $z, { const $by: $t = $v; }, $body } )+
}; }

// ------------------------------------------------------------------------------------------------------------------------- ways out of a step

/// On to the next event, which `$f` takes care of, after finding the one behind it.
macro_rules! next { ($z:ident, $f:expr) => {{
    let f: F = $f;
    $z.go_to($z.q);
    go!($z, f)
}}; }
/// An operand is due behind `p`, and the place is still the same.
macro_rules! same { ($z:ident) => { next!($z, $z.h) }; }
/// An operand is due behind `p`; the place is new.
macro_rules! operand { ($z:ident) => { next!($z, *$z.table.add(DUE + $z.c)) }; }
/// An operand ended with `p`, and with a closer.
macro_rules! after { ($z:ident) => { next!($z, *$z.table.add(CLOSED + $z.c)) }; }
/// A statement starts behind `p`; `fp` is `top`.
macro_rules! statement { ($z:ident) => {{
    $z.table = STATEMENT.as_ptr();
    next!($z, *$z.table.add(START + $z.c))
}}; }
/// `p` does not continue the expression. All places have their step for that at class 0, which no token has.
macro_rules! other { ($z:ident) => { go!($z, *$z.table) }; }
macro_rules! bad { ($z:ident, $i:expr) => {{
    let i = (*$z.cx()).fail($i);
    leave!($z, i)
}}; }
/// Everything that waits in this bracket ends at `p`. Usually that is one or two entries, and both are written without asking which. Has to come
/// first in a step, because `settle_many` starts the step again.
macro_rules! settle { ($z:ident) => {{
    if unlikely($z.fp.add(2) < $z.top) {
        go!($z, F::settle_many)
    }
    $z.settle_two();
}}; }
/// A statement ended with token `$i`, and `top` is what it stood on. `q` and `c` already belong to the token behind it.
macro_rules! next_statement { ($z:ident, $i:expr) => {{
    $z.fp = $z.top;
    if unlikely(level($z.top) >= PLAIN) {
        $z.p = $i;
        go!($z, F::unwind)
    }
    statement!($z)
}}; }
/// The statement ends in front of token `$i` without a semicolon. `$own`: `fp` is an entry of this statement, `return` or `var`.
macro_rules! end { ($z:ident, $own:expr, $i:expr) => {{
    let i = $i;
    $z.settle_statement(i);
    if $own {
        $z.link(position($z.fp), i);
    }
    $z.top = $z.fp.sub($own as usize);
    $z.look(i);
    next_statement!($z, i - 1)
}}; }
/// A variable of a declaration behind `p`. Usually `a =`.
macro_rules! declarator { ($z:ident) => {{
    let two = $z.roles().add($z.p + 1).cast::<[u8; 2]>();
    if likely(*two == [c::ID, c::EQ]) {
        *two = [BIND, INIT];
        $z.wait(LOW, $z.p + 2);
        $z.look($z.p + 3);
        operand!($z)
    }
    go!($z, F::declarator_rare)
}}; }
/// A member of an object behind `p`; the first entry of the object is written. Usually `name: value`.
macro_rules! member { ($z:ident) => {{
    let key = $z.at($z.p + 1);
    if likely($z.c == c::COLON as usize && $z.q == $z.p + 2 && key.wrapping_sub(c::ID) <= c::NUM - c::ID) {
        $z.set($z.p + 1, KEY);
        $z.top = $z.fp.add(2);
        put($z.top, LOW, $z.p + 2);
        $z.look($z.p + 3);
        operand!($z)
    }
    go!($z, F::member_rare)
}}; }
/// Behind something that ends in front of token `$i` and that no operator can follow, an arrow function for example.
macro_rules! whole { ($z:ident, $i:expr) => {{
    let i = $i;
    $z.look(i);
    if matches!($z.c as u8 ^ ITSELF, c::COMMA | c::CASE | c::EOF | c::RP | c::RB | c::RC | c::TT | c::COLON | c::SEMI | c::TM) {
        after!($z)
    }
    $z.go_to(i);
    other!($z)
}}; }
/// An operand directly behind an operand that ended with a closer: a template, or something that does not belong here. Finds its first token.
macro_rules! behind { ($z:ident) => {{
    let i = (*$z.cx()).before($z.p);
    if $z.at(i) == c::TPL {
        if level($z.top) == CHAIN {
            bad!($z, i)
        }
        $z.set(i, TAGGED);
        $z.look(i + 1);
        after!($z)
    }
    i
}}; }

// ------------------------------------------------------------------------------------------------------------------------- expressions

steps! { z;
    // `<`, `instanceof` or `in` where `in` ends the expression.
    relation_no_in => {
        if (*z.cx()).kind(z.p) == KwIn {
            go!(z, F::leave)
        }
        go!(z, F::infix_rel)
    }
    // `**`: right associative, and nothing prefixed on its left.
    power => {
        while level(z.top) == CHAIN {
            z.top = z.top.sub(1);
        }
        if level(z.top) == PREFIXED {
            bad!(z, z.p)
        }
        z.wait(c::POW as u32, z.p);
        same!(z)
    }
    // `??`: neither side may be an `&&` or `||` without parentheses.
    coalesce => {
        loop {
            let level = level(z.top);
            if level < INFIX {
                break;
            }
            if level <= c::ANDAND as u32 {
                bad!(z, z.p)
            }
            z.link(position(z.top), z.p);
            z.top = z.top.sub(1);
        }
        z.wait(COALESCE, z.p);
        same!(z)
    }
    unary => {
        z.set(z.p, UNARY);
        z.wait(PREFIXED, z.p);
        same!(z)
    }
    question => {
        z.pop(INFIX);
        z.open(&COND, z.p);
        operand!(z)
    }
    cond_colon => {
        settle!(z);
        z.link(position(z.fp), z.p);
        z.set(z.p, COND_C);
        z.shut();
        z.wait(LOW, z.p);
        operand!(z)
    }
    // `=` or `op=` behind a simple operand: `a`, `a.b`.
    assign => {
        if unlikely(z.at(z.p - 1) | (c::ID ^ c::NAME) != c::NAME || level(z.top) >= INFIX) {
            go!(z, F::assign_rare)
        }
        z.wait(LOW, z.p);
        same!(z)
    }
    // `=` or `op=` behind anything.
    assign_rare => {
        if level(z.top) >= INFIX {
            bad!(z, z.p)
        }
        let last = z.at(z.p - 1);
        let indexed = last == c::RB && z.at(*z.links().add(z.p - 1) as usize) == c::LB;
        if unlikely(!indexed && last != c::ID) {
            go!(z, F::assign_to)
        }
        z.wait(LOW, z.p);
        same!(z)
    }
    // The left side has to be looked at.
    assign_to => {
        (*z.call()).target_of(z.p, z.at(z.p));
        z.wait(LOW, z.p);
        same!(z)
    }
    // `(` of a call.
    call_open => {
        if z.c as u8 & !ITSELF == c::RP {
            // `f()`, `f(a)`, `f(a.b)`
            z.pair(z.p, z.q);
            z.look(z.q + 1);
            after!(z)
        }
        z.open(&ARGS, z.p);
        operand!(z)
    }
    index_open => {
        if likely(z.c == c::RB as usize) {
            z.pair(z.p, z.q);
            z.look(z.q + 1);
            after!(z)
        }
        z.open(&INDEXED, z.p);
        operand!(z)
    }
    array => {
        z.set(z.p, ARRAY);
        z.open(&ELEMENTS, z.p);
        operand!(z)
    }
    object => {
        z.set(z.p, OBJECT);
        z.open(&MEMBERS, z.p);
        member!(z)
    }
    // More than two entries wait in this bracket: all but the first are done here, then the step for `p` starts again.
    settle_many => {
        while z.top > z.fp.add(1) {
            z.link(position(z.top), z.p);
            z.top = z.top.sub(1);
        }
        go!(z, *z.table.add(DUE + z.at(z.p) as usize))
    }
    // The end of a bracket.
    close => {
        settle!(z);
        z.pair(position(z.fp), z.p);
        z.shut();
        after!(z)
    }
    // `f()`, `f(a, )`, `[a, ]`
    close_empty => {
        if unlikely(z.p - 1 != position(z.fp) && z.at(z.p - 1) != SEP) {
            bad!(z, z.p)
        }
        go!(z, F::close)
    }
    comma_list => {
        settle!(z);
        z.top = z.fp.add(1);
        put(z.top, LOW, z.p);
        same!(z)
    }
    // `[, a]`
    hole => {
        if unlikely(z.p - 1 != position(z.fp) && z.at(z.p - 1) != SEP) {
            bad!(z, z.p)
        }
        go!(z, F::comma_list)
    }
    spread => {
        if unlikely(z.p - 1 != position(z.fp) && z.at(z.p - 1) != SEP) {
            bad!(z, z.p)
        }
        z.wait(LOW, z.p);
        same!(z)
    }
    comma_object => {
        settle!(z);
        put(z.fp.add(1), LOW, z.p);
        member!(z)
    }
    member_rare => {
        z.top = z.fp.add(1);
        let i = (*z.call()).property(z.p + 1);
        if !matches!(z.at(i), c::COMMA | c::RC) {
            bad!(z, i)
        }
        z.look(i);
        after!(z)
    }
    // `a, b` in a bracket that holds one expression.
    comma_seq => {
        settle!(z);
        z.set(z.p, SEQ);
        z.top = z.fp.add(1);
        put(z.top, LOW, z.p);
        same!(z)
    }
    // The same where no bracket is open.
    comma_all => {
        z.set(z.p, SEQ);
        z.settle_statement(z.p);
        z.top = z.fp;
        z.wait(LOW, z.p);
        same!(z)
    }
    group => {
        let next = z.c as u8;
        if next & !ITSELF == c::RP || next == c::COMMA || next == c::SPREAD | ITSELF {
            go!(z, F::group_or_params)
        }
        z.set(z.p, GROUP);
        z.open(&PARENS, z.p);
        operand!(z)
    }
    // `() =>`, `(...a) =>`, `(a, b) =>`, or a group after all.
    group_or_params => {
        let mut i = z.p + 1;
        while z.at(i) == c::ID && z.at(i + 1) == c::COMMA {
            i += 2;
        }
        if z.at(i) == c::ID && z.at(i + 1) == c::RP && z.at(i + 2) == c::ARROW || i == z.p + 1 && matches!(z.at(i), c::RP | c::SPREAD) {
            if level(z.top) >= INFIX {
                bad!(z, z.p)
            }
            let i = (*z.call()).arrow_head(z.p);
            if z.at(i) != c::ARROW {
                bad!(z, i)
            }
            z.go_to(i);
            go!(z, F::arrow)
        }
        z.set(z.p, GROUP);
        z.open(&PARENS, z.p);
        operand!(z)
    }
    comma_group => {
        if unlikely(matches!(z.c as u8 ^ ITSELF, c::RP | c::SPREAD)) {
            go!(z, F::group_is_params)
        }
        go!(z, F::comma_seq)
    }
    // `(a, )` and `(a, ...b)` are only legal in front of `=>`: the elements in front are parameters, and the rest is read as such.
    group_is_params => {
        settle!(z);
        let open = position(z.fp);
        z.shut();
        if level(z.top) >= INFIX {
            bad!(z, z.p)
        }
        (*z.cx()).known = z.p;
        let i = (*z.call()).arrow_head(open);
        if z.at(i) != c::ARROW {
            bad!(z, i)
        }
        z.go_to(i);
        go!(z, F::arrow)
    }
    // `=>` behind `a`.
    arrow_name => {
        if level(z.top) >= INFIX || z.at(z.p - 1) != c::ID {
            bad!(z, z.p)
        }
        z.set(z.p - 1, BIND);
        go!(z, F::arrow)
    }
    // `=>` behind something that took a step: `(a = 1, {b}) =>`, which was read as a group, or `let =>`.
    arrow_group => {
        if z.at(z.p - 1) == c::ID {
            go!(z, F::arrow_name)
        }
        if level(z.top) >= INFIX || z.at(z.p - 1) != c::RP {
            bad!(z, z.p)
        }
        let open = *z.links().add(z.p - 1) as usize;
        if z.at(open) != GROUP {
            bad!(z, z.p)
        }
        (*z.cx()).known = z.p;
        let i = (*z.call()).arrow_head(open);
        if z.at(i) != c::ARROW {
            bad!(z, i)
        }
        z.go_to(i);
        go!(z, F::arrow)
    }
    // `p` is `=>`, the parameters are done.
    arrow => {
        if unlikely(!z.same_line(z.p - 1)) {
            go!(z, F::arrow_apart)
        }
        go!(z, F::arrow_here)
    }
    arrow_apart => {
        if (*z.cx()).new_line(z.p) {
            bad!(z, z.p)
        }
        go!(z, F::arrow_here)
    }
    arrow_here => {
        let outer = (*z.cx()).ctx;
        if z.c as u8 == c::LC | ITSELF {
            (*z.cx()).ctx = RETURN_CTX;
            z.open_body(L_ARROW, z.p, z.p, z.p + 1, outer);
            statement!(z)
        }
        if unlikely(outer & (YIELD_CTX | AWAIT_CTX) != 0) {
            go!(z, F::arrow_value)
        }
        z.wait(LOW, z.p);
        same!(z)
    }
    // The expression behind `=>`, where the code around it is async or a generator: `yield` and `await` end here.
    arrow_value => {
        let i = (*z.call()).arrow_body(z.p, 0, z.no_in());
        whole!(z, i)
    }
    // Every operand that is not a single token or a bracket: `new`, `await`, templates, classes, ...
    primary => {
        // The class that the first pass saw: `statement_rare` has given some of these tokens a role already.
        let class = *z.info.add(z.p) as u8 & !ITSELF;
        let i = (*z.call()).primary(z.p, class, level(z.top), z.no_in());
        if unlikely(i & WHOLE != 0) {
            whole!(z, i & !WHOLE)
        }
        z.look(i);
        after!(z)
    }
    // `.a` behind a closer. `NAME` counts as an operand for the first pass, so an operand is what is due now.
    dot => {
        if unlikely(z.at(z.p + 1) != c::NAME) {
            bad!(z, z.p + 1)
        }
        same!(z)
    }
    // `?.a`, `?.(`, `?.[`
    optional => {
        if unlikely(!matches!(z.at(z.p + 1), c::QNAME | c::LP | c::LB)) {
            bad!(z, z.p + 1)
        }
        // Whatever follows, it cannot be assigned to. (`?.` has no link: what is written there matters to nobody.)
        z.wait(CHAIN, z.p);
        next!(z, *z.table.add(CLOSED + ITSELF as usize + (z.c as u8 & !ITSELF) as usize))
    }
    tagged => {
        if unlikely(level(z.top) == CHAIN) {
            bad!(z, z.p)
        }
        z.set(z.p, TAGGED);
        after!(z)
    }
    tagged_long => {
        if unlikely(level(z.top) == CHAIN) {
            bad!(z, z.p)
        }
        let i = (*z.call()).template(z.p, TAG_HEAD);
        z.look(i);
        after!(z)
    }
    // `++` and `--` behind an operand, unless they are on a line of their own.
    postfix => {
        if unlikely(!z.same_line(z.p - 1)) {
            go!(z, F::postfix_apart)
        }
        go!(z, F::postfix_here)
    }
    postfix_apart => {
        if (*z.cx()).new_line(z.p) {
            other!(z)
        }
        go!(z, F::postfix_here)
    }
    postfix_here => {
        let last = z.at(z.p - 1);
        if unlikely(last != c::ID && (last != c::NAME || level(z.top) == CHAIN)) {
            go!(z, F::postfix_checked)
        }
        go!(z, F::postfix_done)
    }
    // Behind anything but `a` and `a.b`
    postfix_checked => {
        let indexed = z.at(z.p - 1) == c::RB && z.at(*z.links().add(z.p - 1) as usize) == c::LB;
        if level(z.top) == CHAIN || !indexed && (*z.cx()).target_start(z.p) == NOWHERE {
            bad!(z, z.p)
        }
        go!(z, F::postfix_done)
    }
    postfix_done => {
        if unlikely(matches!(z.at(z.p + 1), c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC | c::TPL)) {
            z.go_to(z.p + 1);
            other!(z)
        }
        after!(z)
    }
    function_expression => {
        let outer = (*z.cx()).ctx;
        let i = (*z.call()).function_head(z.p, FN_EXPR);
        if unlikely(z.at(i) != c::LC) {
            bad!(z, i)
        }
        z.open_body(L_EXPR, z.p, z.p, i, outer);
        statement!(z)
    }
    wrong => {
        bad!(z, z.p)
    }
    wrong_or_tagged => {
        let i = behind!(z);
        bad!(z, i)
    }
}
// Infix operators, by their class.
family! { z; LEVEL: u32 [
    infix_oror = 19, infix_andand = 20, infix_bor = 21, infix_xor = 22, infix_band = 23, infix_eql = 24, infix_rel = 25, infix_shift = 26,
    infix_add = 27, infix_mul = 28,
] => {
    if unlikely(level(z.top) >= LEVEL) {
        go!(z, const { F::infix_after(LEVEL) })
    }
    z.wait(LEVEL, z.p);
    same!(z)
}}
// The same behind an operator that holds at least as tightly.
family! { z; LEVEL: u32 [
    after_oror = 19, after_andand = 20, after_bor = 21, after_xor = 22, after_band = 23, after_eql = 24, after_rel = 25, after_shift = 26,
    after_add = 27, after_mul = 28,
] => {
    loop {
        let level = level(z.top);
        if level < LEVEL {
            break;
        }
        if unlikely(level == COALESCE) {
            if LEVEL <= c::ANDAND as u32 {
                bad!(z, z.p)
            }
            break;
        }
        z.link(position(z.top), z.p);
        z.top = z.top.sub(1);
    }
    z.wait(LEVEL, z.p);
    same!(z)
}}
impl F {
    const fn infix_after(level: u32) -> F {
        match level as u8 {
            c::OROR => F::after_oror,
            c::ANDAND => F::after_andand,
            c::BOR => F::after_bor,
            c::XOR => F::after_xor,
            c::BAND => F::after_band,
            c::EQL => F::after_eql,
            c::REL => F::after_rel,
            c::SHIFT => F::after_shift,
            c::ADD => F::after_add,
            _ => F::after_mul,
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------------- statements

// `;` and `OWN`: `fp` is an entry of this statement, `return` or `var`.
family! { z; OWN: bool [semicolon = false, semicolon_own = true] => {
    z.settle_statement(z.p);
    if OWN {
        z.link(position(z.fp), z.p + 1);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z, z.p)
}}
// `}` and the end of the file.
family! { z; OWN: bool [end_here = false, end_here_own = true] => {
    end!(z, OWN, z.p)
}}
// Something that does not continue the expression: legal on a new line. Usually the operand in front ends its line.
family! { z; OWN: bool [new_line = false, new_line_own = true] => {
    let cx = z.cx();
    let end = (*(*cx).spans.add(z.p - 1)).end;
    if unlikely(*(*cx).src.add(end as usize) != b'\n') {
        go!(z, if OWN { F::new_line_apart_own } else { F::new_line_apart })
    }
    end!(z, OWN, z.p)
}}
family! { z; OWN: bool [new_line_apart = false, new_line_apart_own = true] => {
    if !(*z.cx()).new_line(z.p) {
        bad!(z, z.p)
    }
    end!(z, OWN, z.p)
}}
family! { z; OWN: bool [new_line_or_tagged = false, new_line_or_tagged_own = true] => {
    let i = behind!(z);
    if !(*z.cx()).new_line(i) {
        bad!(z, i)
    }
    end!(z, OWN, i)
}}
// The parenthesis behind `if`, `while` and `with`.
family! { z; LEVEL: u32 [head_if = IF_THEN, head_loop = PLAIN] => {
    let open = z.p + 1;
    if unlikely(z.at(open) != c::LP) {
        bad!(z, open)
    }
    z.set(open, HEAD);
    let t = z.top;
    put(t.add(1), LEVEL, z.p);
    *t.add(2) = open as u64;
    *t.add(3) = open as u64;
    z.fp = t.add(2);
    z.top = t.add(3);
    z.table = CONDITION.as_ptr();
    z.look(open + 1);
    operand!(z)
}}
steps! { z;
    head_end => {
        settle!(z);
        z.pair(position(z.fp), z.p);
        z.top = z.fp.sub(1);
        z.fp = z.top;
        statement!(z)
    }
    // What ends with the statement that ended with token `p`: `return`, `if`, `else`, loops.
    unwind => {
        let i = z.p + 1;
        loop {
            let level = level(z.top);
            if level < PLAIN {
                break;
            }
            if level >= STOP {
                leave!(z, i)
            }
            if level == IF_THEN && z.c as u8 == c::ELSE | ITSELF {
                // The `if` goes on to the end of its `else`
                put(z.top, PLAIN, position(z.top));
                z.wait(LAX, i);
                z.look(i + 1);
                break;
            }
            z.link(position(z.top), i);
            z.top = z.top.sub(1);
        }
        z.fp = z.top;
        statement!(z)
    }
    block_open => {
        z.wait(OPEN, z.p);
        z.fp = z.top;
        statement!(z)
    }
    block_end => {
        if unlikely(level(z.top) != OPEN) {
            go!(z, F::body_end)
        }
        z.pair(position(z.top), z.p);
        z.top = z.top.sub(1);
        next_statement!(z, z.p)
    }
    function_declaration => {
        let level = level(z.top);
        if unlikely(is_body(level)) && (matches!(level, PLAIN | STOP) || (*z.cx()).kind(z.p + 1) == Star) {
            bad!(z, z.p)
        }
        let outer = (*z.cx()).ctx;
        let i = (*z.call()).function_head(z.p, FN_DECL);
        if unlikely(z.at(i) != c::LC) {
            bad!(z, i)
        }
        z.open_body(L_DECL, z.p, z.p, i, outer);
        statement!(z)
    }
    // `}` of a function, or of a block that was read on its own. See `open_body` for what is on the stack.
    body_end => {
        let t = z.top;
        let level = level(t);
        if level == L_CLAUSE {
            leave!(z, z.p)
        }
        if level > L_BLOCK {
            bad!(z, z.p)
        }
        z.pair(position(t), z.p);
        let i = z.p + 1;
        if level == L_BLOCK {
            leave!(z, i)
        }
        z.link(position(t.sub(1)), i);
        z.link(position(t.sub(2)), i);
        (*z.cx()).ctx = self::level(t.sub(2));
        z.top = t.sub(5);
        if level == L_DECL {
            next_statement!(z, z.p)
        }
        z.table = *t.sub(3) as *const F;
        z.fp = *t.sub(4) as *mut u64;
        if level == L_ARROW {
            whole!(z, i)
        }
        after!(z)
    }
    var => {
        if unlikely(is_body(level(z.top))) && (*z.cx()).kind(z.p) == KwConst {
            bad!(z, z.p)
        }
        z.wait(PLAIN, z.p);
        z.fp = z.top;
        z.table = DECLARATION.as_ptr();
        declarator!(z)
    }
    let_ => {
        if unlikely(is_body(level(z.top))) {
            // A name. `if (a) let` needs a line break or `;` behind it like any expression.
            if z.at(z.p + 1) == c::LB {
                bad!(z, z.p)
            }
            go!(z, F::statement_rare)
        }
        let next = (*z.cx()).kind(z.p + 1);
        if is(next, IDENTISH) || next == LBrace || next == LBracket {
            z.set(z.p, VAR);
            go!(z, F::var)
        }
        go!(z, F::statement_rare)
    }
    comma_declaration => {
        z.set(z.p, DSEP);
        z.settle_statement(z.p);
        z.top = z.fp;
        z.wait(LOW, z.p);
        declarator!(z)
    }
    // `var a;`, `var {a} = b`
    declarator_rare => {
        let i = (*z.call()).binding(z.p + 1);
        if z.at(i) == c::EQ {
            z.set(i, INIT);
            z.wait(LOW, i);
            z.look(i + 1);
            operand!(z)
        }
        if i != z.p + 2 {
            // A pattern without a value
            bad!(z, i)
        }
        whole!(z, i)
    }
    return_ => {
        if unlikely((*z.cx()).ctx & RETURN_CTX == 0) {
            bad!(z, z.p)
        }
        if unlikely(matches!(z.c as u8 ^ ITSELF, c::SEMI | c::RC | c::EOF) || !z.same_line(z.p)) {
            go!(z, F::return_rare)
        }
        z.wait(PLAIN, z.p);
        z.fp = z.top;
        z.table = RETURNED.as_ptr();
        operand!(z)
    }
    return_rare => {
        if matches!(z.c as u8 ^ ITSELF, c::SEMI | c::RC | c::EOF) || (*z.cx()).new_line(z.p + 1) {
            let i = (*z.cx()).semicolon(z.p + 1);
            z.link(z.p, i);
            z.look(i);
            next_statement!(z, i - 1)
        }
        z.wait(PLAIN, z.p);
        z.fp = z.top;
        z.table = RETURNED.as_ptr();
        operand!(z)
    }
    throw => {
        if unlikely(!z.same_line(z.p)) && (*z.cx()).new_line(z.p + 1) {
            bad!(z, z.p + 1)
        }
        z.wait(PLAIN, z.p);
        z.fp = z.top;
        z.table = RETURNED.as_ptr();
        operand!(z)
    }
    for_ => {
        let i = (*z.call()).for_head(z.p);
        z.wait(PLAIN, z.p);
        z.fp = z.top;
        z.look(i);
        statement!(z)
    }
    // `break;` and `continue;`
    break_ => {
        if unlikely(z.c as u8 != c::SEMI | ITSELF) {
            go!(z, F::statement_rare)
        }
        let i = z.p + 2;
        z.link(z.p, i);
        z.look(i);
        next_statement!(z, i - 1)
    }
    label => {
        if z.at(z.p - 1) != c::ID {
            bad!(z, z.p)
        }
        z.set(z.p - 1, LABEL);
        z.set(z.p, LABEL_COLON);
        // A label may name a function, but not where the statement with the label could not be one itself.
        z.wait(if matches!(level(z.top), PLAIN | STOP) { PLAIN } else { LAX }, z.p);
        z.fp = z.top;
        statement!(z)
    }
    statement_rare => {
        let class = z.at(z.p);
        let i = (*z.call()).statement_rare(z.p, class);
        if i == EXPRESSION {
            go!(z, STATEMENT[DUE + (class | ITSELF) as usize])
        }
        if i == LABELED {
            z.go_to(z.p + 1);
            go!(z, F::label)
        }
        z.look(i);
        next_statement!(z, i - 1)
    }
    end_of_file => {
        if level(z.top) != L_PROGRAM {
            bad!(z, z.p)
        }
        leave!(z, z.p)
    }
    clause_end => {
        if level(z.top) != L_CLAUSE {
            bad!(z, z.p)
        }
        leave!(z, z.p)
    }
}

// ----------------------------------------------------------------------------------------------------------------- into the engine and out of it

steps! { z;
    enter_operand => {
        operand!(z)
    }
    enter_member => {
        member!(z)
    }
    enter_statement => {
        statement!(z)
    }
    // An expression that was read on its own ends.
    leave => {
        z.settle_statement(z.p);
        leave!(z, z.p)
    }
    leave_or_tagged => {
        let i = behind!(z);
        z.settle_statement(i);
        leave!(z, i)
    }
    // A bracket that was read on its own has ended.
    done => {
        leave!(z, z.p)
    }
    done_behind => {
        let i = (*z.cx()).before(z.p);
        leave!(z, i)
    }
}

// ------------------------------------------------------------------------------------------------------------------------- places

/// What all places in an expression have in common. `other` is for events that do not continue it, `behind` for an operand directly behind a
/// closer.
const fn expression(other: F, behind: F) -> Table {
    let mut t = [other; 512];
    let mut i = 0;
    while i < 128 {
        t[DUE + ITSELF as usize + i] = F::primary;
        t[CLOSED + i] = behind;
        i += 1;
    }
    macro_rules! m { ($from:expr; $($x:ident => $f:ident),+ $(,)?) => { $(t[$from + c::$x as usize] = F::$f;)+ } }
    m! { DUE + ITSELF as usize; LP => group, LB => array, LC => object, UNOP => unary, ADD => unary, FN => function_expression }
    // Behind an operand it makes little difference whether that was simple
    macro_rules! operators { ($from:expr) => { m! { $from;
        QQ => coalesce, OROR => infix_oror, ANDAND => infix_andand, BOR => infix_bor, XOR => infix_xor, BAND => infix_band, EQL => infix_eql,
        REL => infix_rel,
        SHIFT => infix_shift, ADD => infix_add, MUL => infix_mul, POW => power, QUES => question, LP => call_open, LB => index_open, DOT => dot,
        QDOT => optional, TPL => tagged, TH => tagged_long, INCDEC => postfix,
    } }; }
    operators!(DUE);
    operators!(CLOSED + ITSELF as usize);
    m! { DUE; EQ => assign, ASOP => assign, ARROW => arrow_name }
    m! { CLOSED + ITSELF as usize; EQ => assign_rare, ASOP => assign_rare, ARROW => arrow_group }
    t
}
/// `t` with step `f` for one class behind an operand, simple or not.
const fn with(mut t: Table, class: u8, f: F) -> Table {
    t[DUE + class as usize] = f;
    t[CLOSED + (class | ITSELF) as usize] = f;
    t
}
/// `t` with step `f` for one class where an operand is due.
const fn starting(mut t: Table, class: u8, f: F) -> Table {
    t[DUE + (class | ITSELF) as usize] = f;
    t
}
/// A place in brackets: whatever does not continue the expression is an error.
const fn bracket(close: u8, end: F, comma: F) -> Table {
    with(with(expression(F::wrong, F::wrong_or_tagged), c::COMMA, comma), close, end)
}
static ARGS: Table = starting(starting(bracket(c::RP, F::close, F::comma_list), c::RP, F::close_empty), c::SPREAD, F::spread);
static ELEMENTS: Table =
    starting(starting(starting(bracket(c::RB, F::close, F::comma_list), c::RB, F::close_empty), c::SPREAD, F::spread), c::COMMA, F::hole);
static MEMBERS: Table = bracket(c::RC, F::close, F::comma_object);
static INDEXED: Table = bracket(c::RB, F::close, F::comma_seq);
static PARENS: Table = bracket(c::RP, F::close, F::comma_group);
/// `(a)` where no arrow function can be.
static GROUPED: Table = bracket(c::RP, F::close, F::comma_seq);
static CONDITION: Table = bracket(c::RP, F::head_end, F::comma_seq);
static COND: Table = with(expression(F::wrong, F::wrong_or_tagged), c::COLON, F::cond_colon);

/// An expression that ends its statement.
const fn last(own: bool, comma: F) -> Table {
    let (t, semicolon, end) = if own {
        (expression(F::new_line_own, F::new_line_or_tagged_own), F::semicolon_own, F::end_here_own)
    } else {
        (expression(F::new_line, F::new_line_or_tagged), F::semicolon, F::end_here)
    };
    with(with(with(with(t, c::SEMI, semicolon), c::RC, end), c::EOF, end), c::COMMA, comma)
}
static DECLARATION: Table = last(true, F::comma_declaration);
static RETURNED: Table = last(true, F::comma_all);
/// The only place that uses the third part.
static STATEMENT: [F; 768] = {
    let usual = last(false, F::comma_all);
    let mut t = [F::statement_rare; 768];
    let mut i = 0;
    while i < 512 {
        t[i] = usual[i];
        i += 1;
    }
    let mut i = 0;
    while i < 128 {
        t[START + i] = usual[DUE + i];
        i += 1;
    }
    t[START + c::COLON as usize] = F::label;
    macro_rules! m { ($($x:ident => $f:ident),+ $(,)?) => { $(t[START + (c::$x | ITSELF) as usize] = F::$f;)+ } }
    m! {
        LP => group, LB => array, UNOP => unary, ADD => unary, TH => primary, INCDEC => primary, NEW => primary, SUPER => primary,
        LC => block_open, RC => block_end, VAR => var, LET => let_, IF => head_if, WHILE => head_loop, WITH => head_loop, RETURN => return_,
        THROW => throw, FN => function_declaration, FOR => for_, BREAK => break_, CONTINUE => break_, EOF => end_of_file, CASE => clause_end,
        DEFAULT => clause_end,
    }
    t
};

/// Expressions that were read on their own, up to whatever ends them.
const ONE: Table = expression(F::leave, F::leave_or_tagged);
static ONE_ALONE: Table = ONE;
static SEQ_ALONE: Table = with(ONE, c::COMMA, F::comma_all);
static ONE_NO_IN: Table = with(ONE, c::REL, F::relation_no_in);
static SEQ_NO_IN: Table = with(with(ONE, c::COMMA, F::comma_all), c::REL, F::relation_no_in);
/// Around a bracket that was read on its own.
static DONE: Table = {
    let mut t = [F::done; 512];
    let mut i = 0;
    while i < 128 {
        t[CLOSED + i] = F::done_behind;
        i += 1;
    }
    t
};

// ------------------------------------------------------------------------------------------------------------------------- the engine for functions

impl Tail {
    /// Runs the engine from step `first` in front of token `i` on; returns where it stopped.
    unsafe fn engine(&mut self, first: F, i: usize, top: *mut u64, fp: *mut u64, table: *const F) -> usize {
        unsafe {
            let outer = self.top;
            // Every start of the engine writes the pointer that `State::cx` reads: the compiler may otherwise assume that nobody but `self` touches
            // what `self` refers to.
            let me: *mut Tail = self;
            let info = (*me).info;
            info.cast_mut().cast::<u8>().sub(8).cast::<*mut Tail>().write(me);
            let mut z = State { info, p: 0, q: 0, c: 0, h: F::wrong, top, fp, table };
            z.go_to(i.wrapping_sub(1));
            let end = run(z, first);
            (*me).top = outer;
            end
        }
    }
    /// Three entries whose links are for nobody. Returns the last.
    unsafe fn nobody(&self) -> *mut u64 {
        unsafe {
            for i in 1..=3 {
                *self.top.add(i) = self.n as u64 + 60;
            }
            self.top.add(3)
        }
    }
    /// Statements from token `p` on, up to what ends them. `i` is the opening brace, if there is one.
    unsafe fn statements(&mut self, p: usize, level: u32, i: usize) -> usize {
        unsafe {
            let t = self.nobody();
            put(t, level, i);
            self.engine(F::enter_statement, p, t, t, STATEMENT.as_ptr())
        }
    }
    /// An expression from token `p` on, up to whatever ends it.
    unsafe fn expression(&mut self, p: usize, table: &'static Table) -> usize {
        unsafe {
            let t = self.nobody();
            self.engine(F::enter_operand, p, t, t, table.as_ptr())
        }
    }
    /// The bracket at `open`; returns the position behind it.
    unsafe fn bracket(&mut self, first: F, open: usize, table: &'static Table) -> usize {
        unsafe {
            let t = self.top;
            *t.add(1) = 0;
            *t.add(2) = DONE.as_ptr() as u64;
            *t.add(3) = open as u64;
            *t.add(4) = open as u64;
            self.engine(first, open + 1, t.add(4), t.add(3), table.as_ptr())
        }
    }
    /// An assignment expression.
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &ONE_ALONE) }
    }
    /// Expressions with commas between them.
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &SEQ_ALONE) }
    }
    /// An assignment expression that an `in` ends if `no_in`.
    unsafe fn value(&mut self, p: usize, no_in: bool) -> usize {
        unsafe { self.expression(p, if no_in { &ONE_NO_IN } else { &ONE_ALONE }) }
    }
    unsafe fn seq_no_in(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &SEQ_NO_IN) }
    }
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &ARGS) }
    }
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &ELEMENTS) }
    }
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &INDEXED) }
    }
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_member, open, &MEMBERS) }
    }
    /// `(a)` where no arrow function can be.
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &GROUPED) }
    }
    /// Where the simple operand in front of event `p` starts.
    #[cold]
    unsafe fn before(&self, p: usize) -> usize {
        unsafe {
            for way in [6, 4, 2] {
                // The operand starts at `p - way + 1`, and its entry leads from the token in front of it to `p`
                if p + 1 >= way && *self.info.add(p + 1 - way) == self.at(p) as u16 | (way as u16) << 8 {
                    return p + 1 - way;
                }
            }
            p
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------------- everything that is rare

impl Tail {
    /// Class of token `i`, or its role once that is decided.
    #[inline(always)]
    unsafe fn at(&self, i: usize) -> u8 {
        unsafe { *self.roles.add(i) }
    }
    #[inline(always)]
    unsafe fn set(&mut self, i: usize, role: u8) {
        unsafe { *self.roles.add(i) = role }
    }
    #[inline(always)]
    unsafe fn link(&mut self, i: usize, to: usize) {
        unsafe { *self.links.add(i) = to as u32 }
    }
    /// Links both brackets to each other.
    #[inline(always)]
    unsafe fn pair(&mut self, open: usize, close: usize) {
        unsafe {
            self.link(open, close);
            self.link(close, open);
        }
    }
    /// The kind that the lexer gave token `i`.
    #[inline(always)]
    unsafe fn kind(&self, i: usize) -> u8 {
        unsafe { *self.kinds.add(i) }
    }

    #[cold]
    #[inline(never)]
    fn fail(&mut self, i: usize) -> usize {
        if self.err == NONE_AT {
            self.err = i.min(self.n) as u32;
        }
        self.n
    }

    /// Line terminator between tokens `i - 1` and `i`.
    #[inline(never)]
    unsafe fn new_line(&self, i: usize) -> bool {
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

    /// Whether token `i` is the plain identifier `word`.
    unsafe fn is_word(&self, i: usize, word: &[u8]) -> bool {
        unsafe {
            let s = &*self.spans.add(i);
            self.kind(i) == Ident && std::slice::from_raw_parts(self.src.add(s.start as usize), (s.end - s.start) as usize) == word
        }
    }
    /// The link written for token `i`.
    #[inline(always)]
    unsafe fn linked(&self, i: usize) -> usize {
        unsafe { *self.links.add(i) as usize }
    }
    /// The role of a token that has been read.
    #[inline(always)]
    unsafe fn norm(&self, i: usize) -> u8 {
        unsafe { NORM[self.at(i) as usize] }
    }

    /// `function name(params)`; returns the position of the brace.
    #[inline(never)]
    unsafe fn function_head(&mut self, p: usize, role: u8) -> usize {
        unsafe {
            self.set(p, role);
            let mut q = p + 1;
            let mut inner = RETURN_CTX;
            if self.kind(q) == Star {
                self.set(q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            // The name of a declaration belongs to the code around it, that of an expression to the function.
            if self.at(q) == c::ID || is_name(self.kind(q), if role == FN_DECL { self.ctx } else { inner }) {
                self.set(q, BIND);
                q += 1;
            } else if role == FN_DECL {
                return self.fail(q);
            }
            if unlikely(self.at(q) != c::LP) {
                return self.fail(q);
            }
            self.set(q, PARAMS);
            self.ctx = inner;
            self.params(q)
        }
    }

    /// Parameters of an arrow function; returns the position of `=>`.
    #[inline(never)]
    unsafe fn arrow_head(&mut self, open: usize) -> usize {
        unsafe {
            if self.err != NONE_AT {
                return self.n;
            }
            self.set(open, ARROW_PARAMS);
            self.params(open)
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
                    self.set(p, PREFIX);
                    let q = self.operand(p + 1);
                    self.check_target(p + 1, q);
                    self.link(p, q);
                    self.no_target(q)
                }
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => {
                    let q = self.operand(p + 1);
                    if self.at(q) == c::POW {
                        return self.fail(q);
                    }
                    self.link(p, q);
                    // Behind `await a++` the operand cannot go on.
                    if self.at(q - 1) == c::INCDEC && matches!(self.at(q), c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC | c::TPL) {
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
                    if self.kind(p + 1) != LParen && !self.is_super_property(p) {
                        return self.fail(p + 1);
                    }
                    p + 1
                }
                c::IMPORT => {
                    if self.kind(p + 1) == LParen {
                        self.set(p, IMPORT_CALL);
                        self.import_args(p + 1)
                    } else {
                        self.meta(p, b"meta")
                    }
                }
                c::PRIV => {
                    self.set(p, NAME);
                    // `#a in b` stands where a comparison may start, so not behind a tighter operator.
                    if level >= c::REL as u32 && level != COALESCE || self.kind(p + 1) != KwIn {
                        return self.fail(p + 1);
                    }
                    p + 1
                }
                c::LET | c::STATIC | c::YIELD | c::AWAIT => {
                    self.set(p, c::ID);
                    p + 1
                }
                _ => self.fail(p),
            }
        }
    }
    /// Behind an operand that is no target and no parameter, whatever its last token looks like: `new a`, `await a`, `++a`.
    #[inline(always)]
    unsafe fn no_target(&mut self, q: usize) -> usize {
        unsafe { if matches!(self.at(q), c::EQ | c::ASOP | c::ARROW) { self.fail(q) } else { q } }
    }

    /// `super.a` or `super[a]`, but not `super.#a`.
    unsafe fn is_super_property(&self, p: usize) -> bool {
        unsafe { self.kind(p + 1) == LBracket || self.kind(p + 1) == Dot && !matches!(self.kind(p + 2), PrivateIdent | PrivateIdentEscaped) }
    }

    /// `new.target` or `import.meta`.
    unsafe fn meta(&mut self, p: usize, name: &[u8]) -> usize {
        unsafe {
            if self.kind(p + 1) != Dot || !self.is_word(p + 2, name) {
                return self.fail(p + 1);
            }
            self.set(p, META);
            self.set(p + 1, DOT);
            self.set(p + 2, NAME);
            p + 3
        }
    }

    /// The arguments of `import(..)`: one or two, without spread.
    unsafe fn import_args(&mut self, open: usize) -> usize {
        unsafe {
            self.set(open, CALL);
            let mut q = self.one(open + 1);
            if self.kind(q) == Comma && self.kind(q + 1) != RParen {
                let c = q;
                self.set(c, SEP);
                q = self.one(c + 1);
                self.link(c, q);
            }
            if self.kind(q) == Comma {
                self.set(q, SEP);
                q += 1;
                self.link(q - 1, q);
            }
            self.close(open, q, c::RP)
        }
    }

    /// Reads `( params ) => body` from `(`; `anchor` is `async`. The parameters have been read as arguments before.
    #[inline(never)]
    unsafe fn arrow_params(&mut self, p: usize, asy: u32, anchor: usize, no_in: bool) -> usize {
        unsafe {
            if self.err != NONE_AT {
                return self.n | WHOLE;
            }
            self.set(p, ARROW_PARAMS);
            let old = self.ctx;
            self.ctx = (old & (YIELD_CTX | AWAIT_CTX)) | asy;
            let q = self.params(p);
            self.ctx = old;
            if self.at(q) != c::ARROW {
                return self.fail(q);
            }
            let q = self.arrow_body(q, asy, no_in);
            self.link(anchor, q);
            q | WHOLE
        }
    }

    /// `p` is `=>`.
    unsafe fn arrow_body(&mut self, p: usize, asy: u32, no_in: bool) -> usize {
        unsafe {
            if self.new_line(p) {
                return self.fail(p);
            }
            let old = self.ctx;
            // `yield` and, unless the arrow is async, `await` of the code around it end here.
            let q = if self.at(p + 1) == c::LC {
                self.ctx = RETURN_CTX | asy;
                self.block(p + 1, FNBODY)
            } else {
                self.ctx = asy;
                self.value(p + 1, no_in)
            };
            self.ctx = old;
            self.link(p, q);
            q
        }
    }

    /// Whether the arguments from `open` to `end` use `await` as a name, leaving out the places where it is one in any case: functions,
    /// the bodies of arrow functions, class fields.
    #[cold]
    unsafe fn has_await(&self, open: usize, end: usize) -> bool {
        unsafe {
            let mut i = if self.err == NONE_AT { open + 1 } else { end };
            while i < end {
                let role = self.norm(i);
                if self.kind(i) == KwAwait && role != NAME && role != KEY {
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
            let x = self.at(p);
            let k = self.kind(p);
            let next = self.kind(p + 1);
            if x == c::RC {
                return p;
            }
            if x == c::SPREAD {
                let q = self.one(p + 1);
                self.link(p, q);
                return q;
            }
            if is_name(k, self.ctx) {
                if next == Comma || next == RBrace {
                    self.set(p, SHORT);
                    return p + 1;
                }
                if next == Eq {
                    self.set(p, SHORT);
                    self.set(p + 1, DEFAULT);
                    self.covers += 1;
                    self.cover = p as u32 + 1;
                    let q = self.one(p + 2);
                    self.link(p + 1, q);
                    return q;
                }
            }
            let mut q = p;
            let mut inner = RETURN_CTX;
            if k == KwAsync && !Self::ends_name(next) && !self.new_line(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if self.kind(q) == Star {
                self.set(q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if self.kind(q) == Ident && q == p && !Self::ends_name(self.kind(q + 1)) {
                if self.is_word(q, b"get") {
                    self.set(q, GET);
                    q += 1;
                } else if self.is_word(q, b"set") {
                    self.set(q, SET);
                    q += 1;
                }
            }
            let k = self.kind(q);
            let plain = q == p;
            if k == LBracket {
                q = self.computed_key(q);
            } else if is(k, KEYISH) {
                self.set(q, KEY);
                q += 1;
            } else {
                return self.fail(q);
            }
            if self.kind(q) == Colon {
                if !plain {
                    return self.fail(q); // `{ get a: 1 }`
                }
                self.set(q, PROP_COLON);
                let e = self.one(q + 1);
                self.link(q, e);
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
            self.set(p, COMPUTED);
            let q = self.one(p + 1);
            self.close(p, q, c::RB)
        }
    }

    #[inline(always)]
    unsafe fn close(&mut self, open: usize, p: usize, class: u8) -> usize {
        unsafe {
            if unlikely(self.at(p) != class) {
                return self.fail(p);
            }
            self.pair(open, p);
            p + 1
        }
    }

    unsafe fn yield_expr(&mut self, p: usize, no_in: bool) -> usize {
        unsafe {
            let mut q = p + 1;
            if !self.new_line(q) {
                let k = self.kind(q);
                if k == Star {
                    self.set(q, YIELD_STAR);
                    q = self.value(q + 1, no_in);
                } else if !matches!(
                    k,
                    RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | TemplateMiddle | TemplateTail | TemplateMiddleCooked | TemplateTailCooked
                ) {
                    q = self.value(q, no_in);
                }
            }
            self.link(p, q);
            q
        }
    }

    unsafe fn async_expr(&mut self, p: usize, no_in: bool) -> usize {
        unsafe {
            let k1 = self.kind(p + 1);
            if k1 == Arrow {
                self.set(p, BIND);
                return self.arrow_body(p + 1, 0, no_in) | WHOLE;
            }
            if !self.new_line(p + 1) {
                if k1 == KwFunction {
                    return self.function(p + 1, p, FN_EXPR, AWAIT_CTX);
                }
                if is_name(k1, self.ctx | AWAIT_CTX) && self.kind(p + 2) == Arrow {
                    self.set(p + 1, BIND);
                    let q = self.arrow_body(p + 2, AWAIT_CTX, no_in);
                    self.link(p, q);
                    return q | WHOLE;
                }
                if k1 == LParen {
                    self.set(p, c::ID);
                    self.set(p + 1, CALL);
                    let q = self.args(p + 1);
                    if self.at(q) == c::ARROW {
                        // `await` can be a name in arguments, but not in these parameters.
                        if self.ctx & AWAIT_CTX == 0 && self.has_await(p + 1, q) {
                            return self.fail(p);
                        }
                        self.known = q;
                        self.set(p, ASYNC);
                        return self.arrow_params(p + 1, AWAIT_CTX, p, no_in);
                    }
                    return q;
                }
            }
            self.set(p, c::ID);
            p + 1
        }
    }

    #[inline(never)]
    unsafe fn template(&mut self, head: usize, role: u8) -> usize {
        unsafe {
            self.set(head, role);
            let mut part = head;
            let mut p = head;
            loop {
                p = self.seq(p + 1);
                if part != head {
                    self.link(part, p);
                }
                match self.at(p) {
                    c::TM => part = p,
                    c::TT => {
                        self.link(p, head);
                        self.link(head, p);
                        return p + 1;
                    }
                    _ => return self.fail(p),
                }
            }
        }
    }

    unsafe fn new_expr(&mut self, p: usize) -> usize {
        unsafe {
            if self.at(p + 1) == c::DOT {
                return self.meta(p, b"target");
            }
            let c = p + 1;
            let x = self.at(c);
            let mut q = match x {
                c::TPL | c::ID | c::STR | c::NUM | c::LIT | c::THIS => c + 1,
                c::ASYNC if self.kind(c + 1) == KwFunction && !self.new_line(c + 1) => self.function(c + 1, c, FN_EXPR, AWAIT_CTX),
                c::LET | c::STATIC | c::ASYNC | c::AWAIT | c::YIELD if is_name(self.kind(c), self.ctx) => {
                    self.set(c, c::ID);
                    c + 1
                }
                c::NEW => self.new_expr(c),
                c::LP => {
                    self.set(c, GROUP);
                    self.group(c)
                }
                c::FN => self.function(c, c, FN_EXPR, 0),
                c::CLASS => self.class(c, CLASS_EXPR),
                c::LB => {
                    self.set(c, ARRAY);
                    self.array(c)
                }
                c::LC => {
                    self.set(c, OBJECT);
                    self.object(c)
                }
                c::SUPER if self.is_super_property(c) => c + 1,
                c::IMPORT => self.meta(c, b"meta"),
                c::TH => self.template(c, TPL_HEAD),
                _ => return self.fail(c),
            };
            loop {
                match self.at(q) {
                    c::DOT => {
                        if self.at(q + 1) != c::NAME {
                            return self.fail(q + 1);
                        }
                        q += 2;
                    }
                    c::LB => q = self.index(q),
                    c::TPL => {
                        self.set(q, TAGGED);
                        q += 1;
                    }
                    c::TH => q = self.template(q, TAG_HEAD),
                    c::LP => {
                        self.set(q, NEWARGS);
                        q = self.args(q);
                        break;
                    }
                    c::QDOT => return self.fail(q),
                    // `new a` is nothing to assign to.
                    c::INCDEC if !self.new_line(q) => return self.fail(q),
                    _ => {
                        self.no_target(q);
                        break;
                    }
                }
            }
            self.link(p, q);
            q
        }
    }

    /// A unary expression for code that needs one alone: prefix operators, a primary expression, its postfix chain.
    #[inline(never)]
    unsafe fn operand(&mut self, p: usize) -> usize {
        unsafe {
            let x = self.at(p);
            let q = match x {
                c::TPL..=c::THIS => p + 1,
                c::UNOP | c::ADD => {
                    self.set(p, UNARY);
                    let q = self.operand(p + 1);
                    if self.at(q) == c::POW {
                        return self.fail(q);
                    }
                    self.link(p, q);
                    return q;
                }
                c::INCDEC | c::PRIV => return self.primary(p, x, PREFIXED, false),
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => return self.primary(p, x, PREFIXED, false) & !WHOLE,
                c::LP => {
                    self.set(p, GROUP);
                    self.group(p)
                }
                c::LB => {
                    self.set(p, ARRAY);
                    self.array(p)
                }
                c::LC => {
                    self.set(p, OBJECT);
                    self.object(p)
                }
                c::FN => self.function(p, p, FN_EXPR, 0),
                _ => {
                    let q = self.primary(p, x, PREFIXED, false);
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
                match self.at(p) {
                    c::DOT => {
                        if self.at(p + 1) != c::NAME {
                            return self.fail(p + 1);
                        }
                        p += 2;
                    }
                    c::LP => {
                        self.set(p, CALL);
                        p = self.args(p);
                    }
                    c::LB => p = self.index(p),
                    c::QDOT => {
                        chain = true;
                        match self.at(p + 1) {
                            c::QNAME => p += 2,
                            c::LP | c::LB => p += 1,
                            _ => return self.fail(p + 1),
                        }
                    }
                    c::INCDEC => {
                        if self.new_line(p) {
                            return p;
                        }
                        if self.at(p - 1) != c::ID && self.target_start(p) == NOWHERE {
                            return self.fail(p);
                        }
                        return p + 1;
                    }
                    // `a?.b` cannot be a tag
                    c::TPL | c::TH if chain => return self.fail(p),
                    c::TPL => {
                        self.set(p, TAGGED);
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
            if self.err != NONE_AT {
                return;
            }
            if x == c::EQ && matches!(self.at(p - 1), c::RB | c::RC) {
                let open = self.linked(p - 1);
                if matches!(self.at(open), ARRAY | OBJECT) {
                    self.known = p;
                    self.target_pattern(open);
                    return;
                }
            }
            if self.target_start(p) == NOWHERE {
                self.fail(p);
            }
        }
    }

    /// Any target behind `for (`, where all kinds of expressions can reach from `start` to `end`.
    unsafe fn for_target(&mut self, start: usize, end: usize) {
        unsafe {
            if self.err != NONE_AT {
                return;
            }
            let k = self.kind(start);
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
            if !(end == start + 1 && self.at(start) == c::ID) && self.target_start(end) != start {
                self.fail(start);
            }
        }
    }

    /// Where the target in front of `end` starts: an identifier, a member expression, or either in parentheses. `NOWHERE` if there is no such
    /// thing.
    #[inline(never)]
    unsafe fn target_start(&self, mut end: usize) -> usize {
        unsafe {
            if self.err != NONE_AT {
                return NOWHERE; // behind an error the tape has links that were never written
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
            let mut start = if member { self.chain_start(end) } else { NOWHERE };
            while end != whole && start != NOWHERE {
                let open = self.linked(end);
                start = if open + 1 == start && !(open > 0 && self.norm(open - 1) == NEW) { open } else { NOWHERE };
                end += 1;
            }
            start
        }
    }

    /// Where the operand starts whose chain of `.a`, `[b]`, `(c)` and templates ends in front of `end`. `NOWHERE` if there is a `?.` in it, or a
    /// `new` that is not over yet. Reads the tree backwards.
    unsafe fn chain_start(&self, end: usize) -> usize {
        unsafe {
            let mut i = end - 1;
            let mut args = 0;
            loop {
                match self.norm(i) {
                    NAME if i > 1 && self.norm(i - 1) == DOT => i -= 2,
                    NAME => return NOWHERE,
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
                            return NOWHERE;
                        }
                    }
                    _ => break,
                }
            }
            while i > 0 && self.norm(i - 1) == NEW {
                if args == 0 {
                    return NOWHERE;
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
            let k = self.kind(p);
            if (k == LBracket || k == LBrace) && self.linked(p) == q - 1 {
                // A pattern itself. With a default value it has been one before.
                return if matches!(self.at(p), ARRAY_TGT | OBJECT_TGT) { q } else { self.target_pattern(p) };
            }
            if self.target_start(q) != p { self.fail(p) } else { q }
        }
    }

    /// Where the element of a literal that starts at `p` ends, or where its `=` is.
    unsafe fn element_end(&self, mut p: usize) -> usize {
        unsafe {
            loop {
                p = match self.kind(p) {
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
            if self.err != NONE_AT {
                return self.n;
            }
            let array = self.kind(open) == LBracket;
            let closer = if array { RBracket } else { RBrace };
            let literal = self.at(open) == OBJECT;
            self.set(open, if array { ARRAY_TGT } else { OBJECT_TGT });
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = self.kind(p);
                if k == closer {
                    break;
                }
                if k == Ellipsis {
                    self.set(p, REST);
                    let q = self.target(p + 1);
                    self.link(p, q);
                    // Nothing may follow, and an object's rest is no pattern.
                    if self.kind(q) != closer || !array && matches!(self.at(p + 1), ARRAY_TGT | OBJECT_TGT) {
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
                    } else if self.kind(p + 1) == Colon {
                        if !is(k, KEYISH) {
                            return self.fail(p);
                        }
                        self.set(p, KEY);
                        colon = p + 1;
                    } else {
                        if !is_name(k, self.ctx) {
                            return self.fail(p);
                        }
                        self.set(p, SHORT);
                        p += 1;
                        colon = 0;
                        self.covers = self.covers.wrapping_sub((literal && self.kind(p) == Eq) as u32);
                    }
                    if colon != 0 {
                        if self.kind(colon) != Colon {
                            return self.fail(colon);
                        }
                        self.set(colon, PROP_COLON);
                        p = self.target(colon + 1);
                    }
                    p = self.default(p);
                    if colon != 0 {
                        self.link(colon, p);
                    }
                }
                self.link(sep, p);
                if self.kind(p) != Comma {
                    break;
                }
                self.set(p, SEP);
                sep = p;
                p += 1;
            }
            self.link(sep, p);
            self.close(open, p, if array { c::RB } else { c::RC })
        }
    }

    /// The `= value` that may follow an element of a pattern.
    #[inline(always)]
    unsafe fn default(&mut self, p: usize) -> usize {
        unsafe { if self.kind(p) == Eq { self.default_value(p) } else { p } }
    }
    #[inline(never)]
    unsafe fn default_value(&mut self, p: usize) -> usize {
        unsafe {
            self.set(p, DEFAULT);
            if p < self.known {
                return self.linked(p);
            }
            let q = self.one(p + 1);
            self.link(p, q);
            q
        }
    }

    // ------------------------------------------------------------------------------------------ bindings

    #[inline(always)]
    unsafe fn binding(&mut self, p: usize) -> usize {
        unsafe {
            if likely(self.at(p) == c::ID) {
                self.set(p, BIND);
                return p + 1;
            }
            self.binding_rare(p)
        }
    }

    #[inline(never)]
    unsafe fn binding_rare(&mut self, p: usize) -> usize {
        unsafe {
            let k = self.kind(p);
            if is_name(k, self.ctx) {
                self.set(p, BIND);
                return p + 1;
            }
            match k {
                LBracket => {
                    self.set(p, ARRAY_BIND);
                    self.binding_list(p, RBracket)
                }
                LBrace => self.object_binding(p),
                _ => self.fail(p),
            }
        }
    }

    /// `( a, b )` of a function; returns the position behind it. Almost always up to four plain names, which are read at once.
    #[inline(always)]
    unsafe fn params(&mut self, open: usize) -> usize {
        unsafe {
            // Eight tokens as bytes, the first one lowest
            const NAMES: u64 = u64::from_le_bytes([c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA]);
            const ROLES: u64 = u64::from_le_bytes([BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP]);
            let first = open + 1;
            let to = self.roles.add(first).cast::<u64>();
            let x = u64::from_le(to.read_unaligned());
            // How many tokens fit `a, b, c, ...`; a closer behind a name or behind nothing ends the list
            let differ = x ^ NAMES;
            let bits = differ.trailing_zeros() & !7;
            let len = bits as usize / 8;
            if likely(differ != 0 && (x >> bits) as u8 == c::RP && (len == 0 || len % 2 == 1)) {
                let inside = (1 << bits) - 1;
                to.write_unaligned((x ^ (NAMES ^ ROLES) & inside).to_le());
                // A comma links to the next one. What is written behind the list is written again later.
                for i in first..first + 8 {
                    self.link(i, i + 2);
                }
                let close = first + len;
                self.pair(open, close);
                return close + 1;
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
                let k = self.kind(p);
                if k == closer {
                    break;
                }
                if k == Comma {
                    if closer != RBracket {
                        return self.fail(p);
                    }
                } else if k == Ellipsis {
                    self.set(p, REST);
                    let q = self.binding(p + 1);
                    self.link(p, q);
                    p = q;
                    // It is the last one: no default, no comma.
                    if self.kind(p) != closer {
                        return self.fail(p);
                    }
                } else {
                    p = self.binding(p);
                    p = self.default(p);
                }
                self.link(sep, p);
                if self.kind(p) != Comma {
                    break;
                }
                self.set(p, SEP);
                sep = p;
                p += 1;
            }
            self.link(sep, p);
            self.close(open, p, if closer == RParen { c::RP } else { c::RB })
        }
    }

    #[inline(never)]
    unsafe fn object_binding(&mut self, open: usize) -> usize {
        unsafe {
            let literal = open < self.known && self.at(open) == OBJECT;
            self.set(open, OBJECT_BIND);
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = self.kind(p);
                if k == RBrace {
                    break;
                }
                if k == Ellipsis {
                    // A name, and the last one.
                    if !is_name(self.kind(p + 1), self.ctx) || self.kind(p + 2) != RBrace {
                        return self.fail(p + 1);
                    }
                    self.set(p, REST);
                    self.set(p + 1, BIND);
                    self.link(p, p + 2);
                    p += 2;
                } else {
                    let colon;
                    if k == LBracket {
                        colon = self.computed_key(p);
                    } else if self.kind(p + 1) != Colon {
                        if !is_name(k, self.ctx) {
                            return self.fail(p);
                        }
                        self.set(p, SHORT_BIND);
                        p += 1;
                        colon = 0;
                        self.covers = self.covers.wrapping_sub((literal && self.kind(p) == Eq) as u32);
                    } else {
                        if !is(k, KEYISH) {
                            return self.fail(p);
                        }
                        self.set(p, KEY);
                        colon = p + 1;
                    }
                    if colon != 0 {
                        if self.kind(colon) != Colon {
                            return self.fail(colon);
                        }
                        self.set(colon, PROP_COLON);
                        p = self.binding(colon + 1);
                    }
                    p = self.default(p);
                    if colon != 0 {
                        self.link(colon, p);
                    }
                }
                self.link(sep, p);
                if self.kind(p) != Comma {
                    break;
                }
                self.set(p, SEP);
                sep = p;
                p += 1;
            }
            self.link(sep, p);
            self.close(open, p, c::RC)
        }
    }

    // ------------------------------------------------------------------------------------------ statements, the rest

    #[inline(always)]
    unsafe fn semicolon(&mut self, p: usize) -> usize {
        unsafe {
            let x = self.at(p);
            if likely(x == c::SEMI) {
                return p + 1;
            }
            if x == c::RC || x == c::EOF || self.new_line(p) {
                return p;
            }
            self.fail(p)
        }
    }

    #[inline(always)]
    unsafe fn block(&mut self, open: usize, role: u8) -> usize {
        unsafe {
            self.set(open, role);
            self.statements(open + 1, L_BLOCK, open)
        }
    }

    /// Every statement that has no step of its own. What holds it is on `top`.
    #[inline(never)]
    unsafe fn statement_rare(&mut self, p: usize, x: u8) -> usize {
        unsafe {
            let level = level(self.top);
            match x {
                c::SEMI => {
                    self.set(p, EMPTY);
                    p + 1
                }
                c::LET => {
                    self.set(p, c::ID);
                    self.ident_stmt(p)
                }
                c::DO => {
                    let q = self.statements(p + 1, STOP, self.n + 60);
                    if self.at(q) != c::WHILE {
                        return self.fail(q);
                    }
                    self.set(q, DO_WHILE);
                    let mut e = self.head(q + 1);
                    if self.at(e) == c::SEMI {
                        e += 1;
                    }
                    self.link(q, e);
                    self.link(p, e);
                    e
                }
                c::BREAK | c::CONTINUE => {
                    let mut q = p + 1;
                    if is_name(self.kind(q), self.ctx) && !self.new_line(q) {
                        self.set(q, LABEL);
                        q += 1;
                    }
                    let q = self.semicolon(q);
                    self.link(p, q);
                    q
                }
                c::TRY => self.try_stmt(p),
                c::SWITCH => self.switch_stmt(p),
                c::DEBUGGER => {
                    let q = self.semicolon(p + 1);
                    self.link(p, q);
                    q
                }
                c::CLASS => {
                    if is_body(level) {
                        return self.fail(p);
                    }
                    self.class(p, CLASS_DECL)
                }
                c::ASYNC => {
                    if self.kind(p + 1) == KwFunction && !self.new_line(p + 1) {
                        if is_body(level) {
                            return self.fail(p);
                        }
                        return self.function(p + 1, p, FN_DECL, AWAIT_CTX);
                    }
                    self.ident_stmt(p)
                }
                c::IMPORT => {
                    let k = self.kind(p + 1);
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
            if self.kind(p + 1) == Colon {
                if !is_name(self.kind(p), self.ctx) {
                    return self.fail(p);
                }
                self.set(p, c::ID);
                return LABELED;
            }
            EXPRESSION
        }
    }

    /// `( expression )`, returns the position after `)`.
    unsafe fn head(&mut self, p: usize) -> usize {
        unsafe {
            if unlikely(self.at(p) != c::LP) {
                return self.fail(p);
            }
            self.set(p, HEAD);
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
                if self.at(q) == c::EQ {
                    self.set(q, INIT);
                    let e = self.value(q + 1, true);
                    self.link(q, e);
                    q = e;
                } else if q != start + 1 && (sep != p || !matches!(self.kind(q), KwOf | KwIn)) {
                    // A pattern without a value stands only in the head of a for-in or for-of loop.
                    return self.fail(q);
                }
                self.link(sep, q);
                if self.at(q) != c::COMMA {
                    return q;
                }
                self.set(q, DSEP);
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
            let wait = self.at(open) == c::AWAIT;
            if wait {
                if self.ctx & AWAIT_CTX == 0 {
                    return self.fail(open);
                }
                self.set(open, FOR_AWAIT);
                open += 1;
            }
            if self.at(open) != c::LP {
                return self.fail(open);
            }
            self.set(open, FOR_HEAD);
            let mut q = open + 1;
            let k = self.kind(q);
            let mut iter = false;
            if k == Semi {
            } else if k == KwVar || k == KwConst || (k == KwLet && {
                let n = self.kind(q + 1);
                (is(n, IDENTISH) && n != KwOf) || n == LBrace || n == LBracket || (n == KwOf && self.kind(q + 2) != RParen)
            }) {
                let d = q;
                self.set(d, VAR);
                q = self.var_decl(q);
                self.link(d, q);
                iter = matches!(self.kind(q), KwOf | KwIn);
                if iter && !self.one_binding(d, q) {
                    return self.fail(q);
                }
            } else {
                let start = q;
                q = self.seq_no_in(q);
                let k = self.kind(q);
                if k == KwOf || k == KwIn {
                    iter = true;
                    // `for (let.a of b)` and `for (async of b)` are excluded, they look too much like others.
                    let first = self.kind(start);
                    if k == KwOf && (first == KwLet || first == KwAsync && q == start + 1 && !wait) {
                        return self.fail(start);
                    }
                    self.for_target(start, q);
                }
            }
            if wait && self.kind(q) != KwOf {
                return self.fail(q);
            }
            if iter {
                let of = self.kind(q) == KwOf;
                self.set(q, if of { FOR_OF } else { FOR_IN });
                let e = if of { self.one(q + 1) } else { self.seq(q + 1) };
                self.link(q, e);
                q = e;
            } else {
                if self.at(q) != c::SEMI {
                    return self.fail(q);
                }
                self.set(q, FOR_SEMI);
                q += 1;
                if self.at(q) != c::SEMI {
                    q = self.seq(q);
                }
                if self.at(q) != c::SEMI {
                    return self.fail(q);
                }
                self.set(q, FOR_SEMI);
                q += 1;
                if self.at(q) != c::RP {
                    q = self.seq(q);
                }
            }
            self.close(open, q, c::RP)
        }
    }

    /// Whether the declaration at `d` in front of `of` or `in` at `q` is one binding without a value. Annex B adds `for (var a = 1 in b)`.
    unsafe fn one_binding(&self, d: usize, q: usize) -> bool {
        unsafe {
            if self.err != NONE_AT {
                return false;
            }
            let e = if matches!(self.kind(d + 1), LBracket | LBrace) { self.linked(d + 1) + 1 } else { d + 2 };
            e == q || e == d + 2 && self.kind(d) == KwVar && self.kind(q) == KwIn && self.kind(e) == Eq && self.linked(e) == q
        }
    }

    unsafe fn try_stmt(&mut self, p: usize) -> usize {
        unsafe {
            if self.at(p + 1) != c::LC {
                return self.fail(p + 1);
            }
            let mut q = self.block(p + 1, BLOCK);
            let mut ok = false;
            if self.at(q) == c::CATCH {
                let head = q;
                q += 1;
                if self.at(q) == c::LP {
                    self.set(q, CATCH_HEAD);
                    let e = self.binding(q + 1);
                    q = self.close(q, e, c::RP);
                }
                if self.at(q) != c::LC {
                    return self.fail(q);
                }
                q = self.block(q, BLOCK);
                self.link(head, q);
                ok = true;
            }
            if self.at(q) == c::FINALLY {
                let f = q;
                if self.at(q + 1) != c::LC {
                    return self.fail(q + 1);
                }
                q = self.block(q + 1, BLOCK);
                self.link(f, q);
                ok = true;
            }
            if !ok {
                return self.fail(q);
            }
            self.link(p, q);
            q
        }
    }

    unsafe fn switch_stmt(&mut self, p: usize) -> usize {
        unsafe {
            let open = self.head(p + 1);
            if self.at(open) != c::LC {
                return self.fail(open);
            }
            self.set(open, SWITCH_BODY);
            let mut default = false;
            let mut q = open + 1;
            loop {
                let clause = q;
                match self.at(q) {
                    c::CASE => q = self.seq(q + 1),
                    c::DEFAULT if default => return self.fail(q),
                    c::DEFAULT => {
                        default = true;
                        q += 1;
                    }
                    _ => break,
                }
                if self.at(q) != c::COLON {
                    return self.fail(q);
                }
                self.set(q, CASE_COLON);
                q += 1;
                q = self.statements(q, L_CLAUSE, self.n + 60);
                self.link(clause, q);
            }
            let q = self.close(open, q, c::RC);
            self.link(p, q);
            q
        }
    }

    /// `p` is the `function` keyword, `anchor` the first token of the node.
    #[inline(never)]
    unsafe fn function(&mut self, p: usize, anchor: usize, role: u8, asy: u32) -> usize {
        unsafe {
            self.set(p, role);
            let mut q = p + 1;
            let mut inner = RETURN_CTX | asy;
            if self.kind(q) == Star {
                self.set(q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            // The name of a declaration belongs to the code around it, that of an expression to the function.
            if is_name(self.kind(q), if role == FN_DECL { self.ctx } else { inner }) {
                self.set(q, BIND);
                q += 1;
            } else if role == FN_DECL && !self.is_default_export(anchor) {
                return self.fail(q);
            }
            let q = self.params_and_body(q, inner);
            self.link(p, q);
            self.link(anchor, q);
            q
        }
    }
    /// `export default` is in front of `p`: the declaration there needs no name.
    unsafe fn is_default_export(&self, p: usize) -> bool {
        unsafe { p > 0 && self.at(p - 1) == EXPORT_DEFAULT }
    }

    /// Parameters and body of a method whose first modifier is `first`.
    #[inline(never)]
    unsafe fn method(&mut self, first: usize, open: usize, inner: u32) -> usize {
        unsafe {
            match self.at(first) {
                GET if self.kind(open + 1) != RParen => self.fail(open + 1),
                SET if self.kind(open) == LParen => {
                    // Exactly one parameter and no rest. The comma behind it is not in the grammar, but V8, acorn and oxc take it.
                    self.set(open, PARAMS);
                    let old = self.ctx;
                    self.ctx = inner;
                    let q = self.binding(open + 1);
                    let mut q = self.default(q);
                    if self.kind(q) == Comma {
                        self.set(q, SEP);
                        q += 1;
                        self.link(q - 1, q);
                    }
                    let q = self.close(open, q, c::RP);
                    if self.kind(q) != LBrace {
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
            if unlikely(self.at(open) != c::LP) {
                return self.fail(open);
            }
            self.set(open, PARAMS);
            let old = self.ctx;
            self.ctx = inner;
            let q = self.params(open);
            if unlikely(self.at(q) != c::LC) {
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
            self.set(p, role);
            let mut q = p + 1;
            let x = self.at(q);
            if x != c::LC && x != c::EXTENDS {
                if !is_name(self.kind(q), self.ctx) {
                    return self.fail(q);
                }
                self.set(q, BIND);
                q += 1;
            } else if role == CLASS_DECL && !self.is_default_export(p) {
                return self.fail(q);
            }
            if self.at(q) == c::EXTENDS {
                let e = self.operand(q + 1);
                // Neither `-a`, `await a` nor `a++`: the grammar has a LeftHandSideExpression here.
                if matches!(self.at(q + 1), UNARY | PREFIX | AWAIT) || self.at(e - 1) == POSTFIX {
                    return self.fail(q + 1);
                }
                self.link(q, e);
                q = e;
            }
            if self.at(q) != c::LC {
                return self.fail(q);
            }
            let open = q;
            self.set(open, CLASS_BODY);
            q += 1;
            loop {
                let x = self.at(q);
                if x == c::RC {
                    break;
                }
                if x == c::SEMI {
                    self.set(q, EMPTY);
                    q += 1;
                    continue;
                }
                if x == c::EOF {
                    return self.fail(q);
                }
                q = self.member(q);
            }
            let q = self.close(open, q, c::RC);
            self.link(p, q);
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
            if self.kind(q) == KwStatic && !Self::ends_name(self.kind(q + 1)) {
                if self.kind(q + 1) == LBrace {
                    let old = self.ctx;
                    // `await` is no name here, although nothing can be awaited either.
                    self.ctx = AWAIT_CTX;
                    let e = self.block(q + 1, STATIC_BLOCK);
                    self.ctx = old;
                    self.link(q, e);
                    return e;
                }
                q += 1;
            }
            let first = q;
            if self.kind(q) == KwAsync && !Self::ends_name(self.kind(q + 1)) && !self.new_line(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if self.kind(q) == Star {
                self.set(q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if self.kind(q) == Ident && q == first && !Self::ends_name(self.kind(q + 1)) {
                if self.is_word(q, b"get") && self.kind(q + 1) != Star {
                    self.set(q, GET);
                    q += 1;
                } else if self.is_word(q, b"set") && self.kind(q + 1) != Star {
                    self.set(q, SET);
                    q += 1;
                }
            }
            let k = self.kind(q);
            let plain = q == first;
            if k == LBracket {
                q = self.computed_key(q);
            } else if is(k, KEYISH) || k == PrivateIdent || k == PrivateIdentEscaped {
                self.set(q, KEY);
                q += 1;
            } else {
                return self.fail(q);
            }
            if self.at(q) == c::LP {
                return if plain { self.params_and_body(q, inner) } else { self.method(first, q, inner) };
            }
            // `get a;`, `async a = 1`, `*a;`: a field has no modifier but `static`.
            if !plain {
                return self.fail(q);
            }
            if self.at(q) == c::EQ {
                self.set(q, FIELD);
                let old = self.ctx;
                self.ctx = 0;
                let e = self.one(q + 1);
                self.ctx = old;
                self.link(q, e);
                q = e;
            }
            self.semicolon(q)
        }
    }

    // ------------------------------------------------------------------------------------------ modules

    /// The name of an import or export as the other module knows it.
    fn is_module_name(k: u8) -> bool {
        is(k, NAMEISH) || k == String || k == StringCooked
    }

    unsafe fn specifiers(&mut self, open: usize, role: u8) -> usize {
        unsafe {
            self.set(open, role);
            let import = role == IMPORT_SPECS;
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = self.kind(p);
                if k == RBrace {
                    break;
                }
                if !Self::is_module_name(k) {
                    return self.fail(p);
                }
                let k2 = self.kind(p + 2);
                // What an import makes known is a name, what an export makes known can be any word or a string.
                if self.kind(p + 1) == KwAs && k2 != Comma && k2 != RBrace {
                    if !(if import { is_name(k2, self.ctx) } else { Self::is_module_name(k2) }) {
                        return self.fail(p + 2);
                    }
                    self.set(p, if import { IMPORTED } else { REF });
                    self.set(p + 1, AS);
                    self.set(p + 2, if import { BIND } else { EXPORTED });
                    p += 3;
                } else {
                    if import && !is_name(k, self.ctx) {
                        return self.fail(p);
                    }
                    self.set(p, if import { SHORT_BIND } else { SHORT });
                    p += 1;
                }
                self.link(sep, p);
                if self.kind(p) != Comma {
                    break;
                }
                sep = p;
                p += 1;
            }
            self.link(sep, p);
            self.close(open, p, c::RC)
        }
    }

    /// `"module" with { type: "json" };` after `from` or a bare `import`.
    unsafe fn source(&mut self, p: usize) -> usize {
        unsafe {
            let k = self.kind(p);
            if k != String && k != StringCooked {
                return self.fail(p);
            }
            self.set(p, SOURCE);
            let mut p = p + 1;
            if self.kind(p) == KwWith && self.kind(p + 1) == LBrace {
                let with = p;
                let open = p + 1;
                self.set(open, ATTRS);
                let mut q = open + 1;
                let mut sep = open;
                loop {
                    if self.kind(q) == RBrace {
                        break;
                    }
                    if !Self::is_module_name(self.kind(q)) || self.kind(q + 1) != Colon || !matches!(self.kind(q + 2), String | StringCooked) {
                        return self.fail(q);
                    }
                    self.set(q, KEY);
                    self.set(q + 1, PROP_COLON);
                    self.set(q + 2, LIT);
                    q += 3;
                    self.link(q - 2, q);
                    self.link(sep, q);
                    if self.kind(q) != Comma {
                        break;
                    }
                    sep = q;
                    q += 1;
                }
                self.link(sep, q);
                p = self.close(open, q, c::RC);
                self.link(with, p);
            }
            self.semicolon(p)
        }
    }

    unsafe fn import(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            let k = self.kind(q);
            if k != String && k != StringCooked {
                // Whether `*` or `{` comes next: at the start or behind the comma after the default import.
                let mut more = true;
                if is_name(k, self.ctx) && !(k == KwFrom && matches!(self.kind(q + 1), String | StringCooked)) {
                    self.set(q, BIND);
                    q += 1;
                    more = self.kind(q) == Comma;
                    if more {
                        self.link(q, q + 1);
                        q += 1;
                    }
                }
                if more {
                    match self.kind(q) {
                        Star => {
                            self.set(q, STAR);
                            if self.kind(q + 1) != KwAs || !is_name(self.kind(q + 2), self.ctx) {
                                return self.fail(q + 1);
                            }
                            self.set(q + 1, AS);
                            self.set(q + 2, BIND);
                            q += 3;
                        }
                        LBrace => q = self.specifiers(q, IMPORT_SPECS),
                        _ => return self.fail(q),
                    }
                }
                if self.kind(q) != KwFrom {
                    return self.fail(q);
                }
                self.set(q, FROM);
                q += 1;
            }
            let e = self.source(q);
            self.link(p, e);
            e
        }
    }

    unsafe fn export(&mut self, p: usize) -> usize {
        unsafe {
            let q = p + 1;
            let next = self.kind(q + 1);
            let e = match self.kind(q) {
                KwDefault => {
                    self.set(q, EXPORT_DEFAULT);
                    let d = q + 1;
                    match self.kind(d) {
                        KwFunction => self.function(d, d, FN_DECL, 0),
                        KwAsync if self.kind(d + 1) == KwFunction && !self.new_line(d + 1) => self.function(d + 1, d, FN_DECL, AWAIT_CTX),
                        KwClass => self.class(d, CLASS_DECL),
                        _ => {
                            let e = self.one(d);
                            self.semicolon(e)
                        }
                    }
                }
                LBrace => {
                    let e = self.specifiers(q, EXPORT_SPECS);
                    if self.kind(e) == KwFrom {
                        self.set(e, FROM);
                        self.source(e + 1)
                    } else {
                        // Without `from` the first names are variables of this module.
                        for i in q + 1..e {
                            if matches!(self.at(i), REF | SHORT) && !is_name(self.kind(i), self.ctx) {
                                return self.fail(i);
                            }
                        }
                        self.semicolon(e)
                    }
                }
                Star => {
                    self.set(q, STAR);
                    let mut e = q + 1;
                    if self.kind(e) == KwAs {
                        if !Self::is_module_name(self.kind(e + 1)) {
                            return self.fail(e + 1);
                        }
                        self.set(e, AS);
                        self.set(e + 1, EXPORTED);
                        e += 2;
                    }
                    if self.kind(e) != KwFrom {
                        return self.fail(e);
                    }
                    self.set(e, FROM);
                    self.source(e + 1)
                }
                KwVar | KwConst | KwFunction | KwClass => self.statements(q, STOP_FREE, self.n + 60),
                // Declarations only, not the variables `let` and `async`.
                KwLet if is(next, IDENTISH) || matches!(next, LBracket | LBrace) => self.statements(q, STOP_FREE, self.n + 60),
                KwAsync if next == KwFunction && !self.new_line(q + 1) => self.statements(q, STOP_FREE, self.n + 60),
                _ => return self.fail(q),
            };
            self.link(p, e);
            e
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first pass gives the same with vectors of any size and without, for any kinds in any order.
    #[test]
    fn first_pass_at_every_width() {
        let mut seed = 1u64;
        let mut random = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 20) as usize % n
        };
        // Half of the tokens are those that operands consist of, next to which it matters what the others are.
        let operands =
            [Ident, Dot, Dot, Dot, OptionalChain, PrivateIdent, IdentEscaped, PrivateIdentEscaped, KwThis, KwOf, String, TemplateNoSub, Number];
        for n in (0..200).chain((200..5000).step_by(97)).cycle().take(20_000) {
            let mut kinds = vec![Eof; 32 + n + 128];
            for k in &mut kinds[32..32 + n] {
                *k = if random(2) == 0 {
                    operands[random(operands.len())]
                } else {
                    // `KwUsing` is the last keyword; there are no kinds between `At` and `KwBreak`.
                    match random((At + 1) as usize + (KwUsing - KwBreak + 1) as usize + 1) as u8 {
                        i if i <= At => i,
                        i if i - At - 1 <= KwUsing - KwBreak => i - At - 1 + KwBreak,
                        _ => Invalid,
                    }
                };
            }
            let [widest, narrow, none] = [32, 16, 0].map(|widest| {
                let (mut role, mut info) = (vec![0; n + 64], vec![0; n + 64]);
                // SAFETY: all lanes are as long as they have to be, and `kinds` has 32 bytes in front and `Eof` behind.
                unsafe { first_pass(kinds.as_ptr().add(32), role.as_mut_ptr(), info.as_mut_ptr(), n, widest) };
                // The engine reads no further than this.
                role.truncate(n + 32);
                info.truncate(n + 8);
                (role, info)
            });
            assert!(widest == none, "{n} tokens, widest vectors");
            assert!(narrow == none, "{n} tokens, vectors of at most 16 bytes");
        }
    }
}
