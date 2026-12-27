//! Recursive descent as a chain of jumps, on stable Rust.
//!
//! In: the lexer's tape, that is the kind of every token, their spans and the source. Out: a flat tree, one byte per token for its role and one
//! number per token for its link: brackets link to each other, operators and keywords to the first token behind what they hold (`roles.rs`).
//!
//! # How it works
//!
//! * *Events.* Most tokens need no decision; in `a.b.c + 1;` only `+` and `;` do. A first pass in SIMD gives every token its class and says what
//!   follows if an operand is due there: the class of the next event and how far it is (`Info`). The parser goes from event to event and never
//!   visits `a.b.c` or `1`.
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
//!   call into a jump if nothing is left to do after it. It does so at opt-level 2, 3, s and z, as long as all arguments fit into registers,
//!   caller and callee have the same calling convention, and the step has no local variable whose address escapes or that needs an alignment
//!   of more than 16 bytes. *This merely works*; Rust does not promise it. If it stopped working, results would stay right, but every event
//!   would cost a stack frame. So a build must check it: `tools/check_steps.py` reads the machine code and finds every step that calls a step,
//!   and `stack.rs` parses long files on a small stack.
//! * `"asm"` (x86-64 only): the jump is written down as an instruction, and in front of it the stack pointer is set back to where it was when the
//!   engine started. No optimisation is needed for that, so it works in every build. What it relies on are the rules for `asm!` blocks that do
//!   not return.
//! * `"return"`: a step returns the next one to a loop that calls it. Nothing about it is special. For builds without optimisation, Miri, and
//!   targets nobody has looked at.
//!
//! Do not use `"jump"` at opt-level 0 or 1: there the calls stay calls, and a file of some ten thousand events overflows the stack.
use crate::kinds::*;
use crate::roles::*;
use crate::tape::{INFO_AT, LINK_AT, Out, ROLE_AT, Tape};
use oxc_span::Span;
use std::hint::cold_path;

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
        EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, OROR = 19, ANDAND = 20, BOR = 21, XOR = 22, BAND = 23, EQL = 24, REL = 25,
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

// ------------------------------------------------------------------------------------------------------------------------- the first pass

/// What the first pass knows about token `i`, if an operand is due there. Low byte: the class of the next event. If a simple operand starts at `i`
/// (a name, a literal, `this`, each with up to two `.name` behind it), that is the token behind the operand. Otherwise it is `i` itself, and
/// the class has the bit `ITSELF`. High byte: the way from token `i - 1` to the event: 2, 4, 6, or 1 for `i` itself.
type Info = u16;
/// Set in the class of an event: it stands where an operand was due.
const ITSELF: u8 = 0x80;

/// Writes the classes of all tokens to `role` and what follows them to `info`.
///
/// # Safety
/// `k` has 32 readable bytes in front, all lanes have room for 64 tokens more than `n`, and the kinds from `n` on are `Eof`.
unsafe fn first_pass(k: *const u8, role: *mut u8, info: *mut Info, n: usize) {
    unsafe {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") {
            return avx2::first_pass(k, role, info, n);
        }
        plain_first_pass(k, role, info, n);
    }
}

/// The same token by token, for processors without AVX2. It also says best what the vector form does.
unsafe fn plain_first_pass(k: *const u8, role: *mut u8, info: *mut Info, n: usize) {
    unsafe {
        for i in 0..n {
            let (kind, before) = (*k.add(i), *k.add(i).sub(1));
            *role.add(i) = match before {
                Dot if names_a_property(kind) => c::NAME,
                OptionalChain if names_a_property(kind) => c::QNAME,
                _ => CLASS[kind as usize],
            };
        }
        role.add(n).write_bytes(c::EOF, 32);
        for i in 0..n + 8 {
            let class = *role.add(i);
            let one = *role.add(i + 2) == c::NAME;
            let two = one & (*role.add(i + 4) == c::NAME);
            // The operand's length without its first token
            let more = 2 * (one as usize + two as usize);
            // A name behind a dot counts as an operand too: the engine looks behind a dot only if the operand in front was not simple.
            let operand = class.wrapping_sub(c::TPL) <= c::THIS - c::TPL || class == c::NAME || class == c::QNAME;
            *info.add(i) = if operand {
                *role.add(i + 1 + more) as u16 | (2 + more as u16) << 8
            } else {
                (class | ITSELF) as u16 | 1 << 8
            };
        }
    }
}
#[inline(always)]
fn names_a_property(kind: u8) -> bool {
    is(kind, NAMEISH) || matches!(kind, PrivateIdent | PrivateIdentEscaped)
}

#[cfg(target_arch = "x86_64")]
mod avx2 {
    use super::{CLASS, Dot, ITSELF, Ident, Info, OptionalChain, PrivateIdent, c};
    use core::arch::x86_64::*;

    /// Classes of 32 tokens, and which of them are names behind a dot.
    #[target_feature(enable = "avx2")]
    #[inline]
    unsafe fn classes(k: *const u8) -> (__m256i, __m256i) {
        unsafe {
            let b = |x: u8| _mm256_set1_epi8(x as i8);
            let kind = _mm256_loadu_si256(k.cast());
            let before = _mm256_loadu_si256(k.sub(1).cast());
            // `CLASS[kind]`: one row of 16 entries for each upper half of a kind, picked by its bits. Kinds use 0..96 and 128..208.
            let low = _mm256_and_si256(kind, b(15));
            let row = |i: usize| _mm256_shuffle_epi8(_mm256_broadcastsi128_si256(_mm_loadu_si128(CLASS.as_ptr().add(16 * i).cast())), low);
            let bit4 = _mm256_slli_epi16::<3>(kind);
            let bit5 = _mm256_slli_epi16::<2>(kind);
            let bit6 = _mm256_slli_epi16::<1>(kind);
            let two = |i: usize| _mm256_blendv_epi8(row(i), row(i + 1), bit4);
            let lower = _mm256_blendv_epi8(_mm256_blendv_epi8(two(0), two(2), bit5), two(4), bit6);
            let upper = _mm256_blendv_epi8(_mm256_blendv_epi8(two(8), two(10), bit5), row(12), bit6);
            let class = _mm256_blendv_epi8(lower, upper, kind);
            // Identifiers and private names, plain or escaped, and keywords, which are the kinds from 128 on
            let ident = _mm256_and_si256(kind, b(!16));
            let ident = _mm256_or_si256(_mm256_cmpeq_epi8(ident, b(Ident)), _mm256_cmpeq_epi8(ident, b(PrivateIdent)));
            let name = _mm256_or_si256(ident, _mm256_cmpgt_epi8(_mm256_setzero_si256(), kind));
            let dot = _mm256_and_si256(_mm256_cmpeq_epi8(before, b(Dot)), name);
            let chain = _mm256_and_si256(_mm256_cmpeq_epi8(before, b(OptionalChain)), name);
            (_mm256_blendv_epi8(_mm256_blendv_epi8(class, b(c::NAME), dot), b(c::QNAME), chain), _mm256_or_si256(dot, chain))
        }
    }

    #[target_feature(enable = "avx2")]
    pub unsafe fn first_pass(k: *const u8, role: *mut u8, info: *mut Info, n: usize) {
        unsafe {
            let b = |x: u8| _mm256_set1_epi8(x as i8);
            let (mut class, mut name) = classes(k);
            let mut i = 0;
            while i < n + 8 {
                _mm256_storeu_si256(role.add(i).cast(), class);
                let (this, this_name) = (class, name);
                (class, name) = classes(k.add(i + 32));
                // The classes one to five tokens further on
                let far = _mm256_permute2x128_si256::<0x21>(this, class);
                let s1 = _mm256_alignr_epi8::<1>(far, this);
                let s2 = _mm256_alignr_epi8::<2>(far, this);
                let s3 = _mm256_alignr_epi8::<3>(far, this);
                let s4 = _mm256_alignr_epi8::<4>(far, this);
                let s5 = _mm256_alignr_epi8::<5>(far, this);
                let one = _mm256_cmpeq_epi8(s2, b(c::NAME));
                let two = _mm256_and_si256(one, _mm256_cmpeq_epi8(s4, b(c::NAME)));
                let behind = _mm256_blendv_epi8(_mm256_blendv_epi8(s1, s3, one), s5, two);
                let x = _mm256_sub_epi8(this, b(c::TPL));
                let leaf = _mm256_cmpeq_epi8(_mm256_min_epu8(x, b(c::THIS - c::TPL)), x);
                let operand = _mm256_or_si256(leaf, this_name);
                let event = _mm256_blendv_epi8(_mm256_or_si256(this, b(ITSELF)), behind, operand);
                // 1, or 2, 4 or 6 with an operand; `one` and `two` count as -1 each
                let hops = _mm256_add_epi8(one, two);
                let way = _mm256_and_si256(operand, _mm256_sub_epi8(b(1), _mm256_add_epi8(hops, hops)));
                let way = _mm256_add_epi8(way, b(1));
                let (lo, hi) = (_mm256_unpacklo_epi8(event, way), _mm256_unpackhi_epi8(event, way));
                _mm256_storeu_si256(info.add(i).cast(), _mm256_permute2x128_si256::<0x20>(lo, hi));
                _mm256_storeu_si256(info.add(i + 16).cast(), _mm256_permute2x128_si256::<0x31>(lo, hi));
                i += 32;
            }
            role.add(n).write_bytes(c::EOF, 32);
        }
    }
}
