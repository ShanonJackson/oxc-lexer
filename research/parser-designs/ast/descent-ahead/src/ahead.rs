//! What comes next: a pass over the kinds of the tokens, 32 at a time, that finds out for every token what a rule wants to know if an expression starts there.
//!
//! Most operands are simple: a name or a literal, or a name with members like `a.b.c`. Their nodes exist already (`ast_common::leaves`), so that the only
//! question is what follows them. The entry of a token is the length of the simple operand that starts with it, in the lower byte, and above that the class of
//! the token behind that operand. If the token starts none, the entry has its own class and `OWN`, and the length is 0.
//!
//! Classes are numbers in the order in which operators bind. So one comparison with the context says whether the operand in front of a token ends there, and
//! one jump finds the rule for everything else.
use ast_common::kinds::*;
use core::arch::x86_64::*;

/// The classes of tokens. Up to `COMMA` they never go on with an expression.
pub(crate) mod class {
    macro_rules! classes { ($($name:ident = $number:literal)+) => { $(pub const $name: u8 = $number;)+ } }
    classes! {
        CLOSE_PAREN = 1 SEMICOLON = 2 COLON = 3 CLOSE_BRACE = 4 CLOSE_BRACKET = 5 END = 6
        BRACE = 8 PREFIX = 9 FUNCTION = 10 NEW = 11 SPREAD = 12 RARE = 13
        VAR = 16 CONST = 17 LET = 18 IF = 19 RETURN = 20 FOR = 21 THROW = 22 JUMP = 23 TRY = 24 SWITCH = 25 EXPORT = 26
        COMMA = 31
        ARROW = 32 ASSIGN = 33 COMPUTE = 34 QUESTION = 35 COALESCE = 36 OR = 37 AND = 38 BIT_OR = 39 BIT_XOR = 40 BIT_AND = 41 EQUALITY = 42
        ODD_RELATION = 43 RELATION = 44 SHIFT = 45 SUM = 46 PRODUCT = 47 POWER = 48
        POSTFIX = 49 BANG = 50 PAREN = 51 DOT = 52 BRACKET = 53 TEMPLATE = 54 CHAIN = 55 ANGLE = 56
        // Above everything that can follow an operand
        MARKED = 126 LATER = 127
    }
}
use class as c;
/// Set in the class of a token that does not start a simple operand.
pub(crate) const OWN: u8 = 0x80;
/// The classes of such tokens.
pub(crate) mod start {
    use super::{OWN, class};
    macro_rules! starts { ($($name:ident)+) => { $(pub const $name: u8 = OWN | class::$name;)+ } }
    starts! {
        CLOSE_BRACE END BRACE PREFIX FUNCTION NEW VAR CONST LET IF RETURN FOR THROW JUMP TRY SWITCH EXPORT SUM BANG PAREN BRACKET TEMPLATE MARKED LATER
    }
}
/// The same in an entry.
pub(crate) const OWN_ENTRY: u16 = (OWN as u16) << 8;
/// The entry of a token with a comment in front of it that says something about the code, and of one that nobody has looked at yet. The rules that get to the
/// second kind find out whether there has been an error: then they stand at the end of the file, where the leaves may not be made yet.
pub(crate) const MARKED_ENTRY: u16 = ((OWN | class::MARKED) as u16) << 8;
pub(crate) const LATER_ENTRY: u16 = ((OWN | class::LATER) as u16) << 8;
/// The entry of the end of the file.
pub(crate) const END_ENTRY: u16 = ((OWN | class::END) as u16) << 8;

/// In the tables below: a name or literal, and a name behind a dot.
const LEAF: u8 = 0x80;
const MEMBER: u8 = 0x81;

const fn classes(ts: bool) -> [u8; 256] {
    let mut t = [c::RARE; 256];
    macro_rules! all { ($($class:ident: $($k:ident)+;)+) => { $($(t[$k as usize] = c::$class;)+)+ }; }
    all! {
        CLOSE_PAREN: RParen; SEMICOLON: Semi; COLON: Colon; CLOSE_BRACE: RBrace; CLOSE_BRACKET: RBracket; END: Eof; COMMA: Comma;
        BRACE: LBrace; PREFIX: Bang Tilde KwTypeof KwVoid KwDelete; FUNCTION: KwFunction; NEW: KwNew; SPREAD: Ellipsis;
        VAR: KwVar; CONST: KwConst; LET: KwLet; IF: KwIf; RETURN: KwReturn; FOR: KwFor; THROW: KwThrow; JUMP: KwBreak KwContinue; TRY: KwTry;
        SWITCH: KwSwitch; EXPORT: KwExport;
        ARROW: Arrow; ASSIGN: Eq; QUESTION: Question; COALESCE: Nullish; OR: PipePipe; AND: AmpAmp; BIT_OR: Pipe; BIT_XOR: Caret; BIT_AND: Amp;
        COMPUTE: PlusEq MinusEq StarEq StarStarEq SlashEq PercentEq AmpEq AmpAmpEq PipeEq PipePipeEq CaretEq LShiftEq RShiftEq URShiftEq NullishEq;
        EQUALITY: EqEq EqEqEq BangEq BangEqEq; ODD_RELATION: KwIn; RELATION: Lt Le Gt Ge KwInstanceof; SHIFT: LShift RShift URShift; SUM: Plus Minus;
        PRODUCT: Star Slash Percent; POWER: StarStar; POSTFIX: PlusPlus MinusMinus; PAREN: LParen; DOT: Dot; BRACKET: LBracket;
        TEMPLATE: TemplateNoSub TemplateHead; CHAIN: OptionalChain;
    }
    macro_rules! leaves { ($($k:ident)+) => { $(t[$k as usize] = LEAF;)+ }; }
    leaves!(Ident IdentEscaped KwOf KwFrom KwAs KwStatic KwUsing Number Decimal Float Binary Octal Hex String BigInt RegExp KwThis KwNull KwTrue KwFalse);
    if ts {
        let mut k = KwAbstract;
        while k <= KwUnknown {
            t[k as usize] = LEAF;
            k += 1;
        }
        all! { ANGLE: Lt; BANG: Bang; ODD_RELATION: KwAs KwSatisfies; }
    }
    t
}
/// For JavaScript and for TypeScript, where `<` may start type arguments, which are a part of the operand.
pub(crate) static CLASSES: [[u8; 256]; 2] = [classes(false), classes(true)];

type V = __m256i;
#[inline(always)]
unsafe fn load(p: *const u8) -> V {
    _mm256_loadu_si256(p.cast())
}
#[inline(always)]
unsafe fn all(x: u8) -> V {
    _mm256_set1_epi8(x as i8)
}
/// `b` where the highest bit of `mask` is set, else `a`.
#[inline(always)]
unsafe fn choose(a: V, b: V, mask: V) -> V {
    _mm256_blendv_epi8(a, b, mask)
}
/// `table[x]` for kinds, which are 0 to 95 and 128 to 207. JavaScript has none from 176 on but 255.
#[inline(always)]
unsafe fn look_up<const TS: bool>(table: &[u8; 256], x: V) -> V {
    let low = _mm256_and_si256(x, all(15));
    let row = |i: usize| _mm256_shuffle_epi8(_mm256_broadcastsi128_si256(_mm_loadu_si128(table.as_ptr().add(16 * i).cast())), low);
    // The bits 4, 5 and 6 where `choose` looks for them
    let (b4, b5, b6) = (_mm256_slli_epi16::<3>(x), _mm256_slli_epi16::<2>(x), _mm256_slli_epi16::<1>(x));
    let lower = choose(choose(choose(row(0), row(1), b4), choose(row(2), row(3), b4), b5), choose(row(4), row(5), b4), b6);
    let upper = choose(row(8), row(9), b4);
    let upper = if TS { choose(choose(upper, choose(row(10), row(11), b4), b5), row(12), b6) } else { choose(upper, row(10), b5) };
    choose(lower, upper, x)
}
/// The classes of 32 tokens, with those of `LEAF` and `MEMBER` for simple operands.
#[inline(always)]
unsafe fn classes_at<const TS: bool>(kinds: *const u8) -> V {
    let x = load(kinds);
    let before = load(kinds.sub(1));
    // Names and private names, plain or with escapes, and keywords
    let y = _mm256_and_si256(x, all(!16));
    let name = _mm256_or_si256(_mm256_or_si256(_mm256_cmpeq_epi8(y, all(Ident)), _mm256_cmpeq_epi8(y, all(PrivateIdent))), x);
    let own = look_up::<TS>(&CLASSES[TS as usize], x);
    let optional = _mm256_and_si256(_mm256_cmpeq_epi8(before, all(OptionalChain)), name);
    // Behind a dot nothing else than a name can stand.
    choose(choose(own, all(LEAF), optional), choose(all(c::RARE), all(MEMBER), name), _mm256_cmpeq_epi8(before, all(Dot)))
}
const _: () = assert!(IdentEscaped & !16 == Ident && PrivateIdentEscaped & !16 == PrivateIdent && KwBreak >= 128 && Invalid == 255);

/// The entries of the tokens from `from` up to `to`, and of up to 31 more behind them.
#[inline(never)]
pub(crate) unsafe fn look_ahead<const TS: bool>(kinds: *const u8, entries: *mut u16, from: usize, to: usize) {
    let mut next = classes_at::<TS>(kinds.add(from));
    let mut i = from;
    while i < to {
        let own = next;
        next = classes_at::<TS>(kinds.add(i + 32));
        let middle = _mm256_permute2x128_si256::<0x21>(own, next);
        macro_rules! behind { ($n:literal) => { _mm256_alignr_epi8::<$n>(middle, own) }; }
        // A name behind a dot counts as an operand as well: what follows it is what follows the member.
        let one = _mm256_cmpeq_epi8(behind!(2), all(MEMBER));
        let two = _mm256_and_si256(one, _mm256_cmpeq_epi8(behind!(4), all(MEMBER)));
        let behind = choose(choose(behind!(1), behind!(3), one), behind!(5), two);
        // Another operand behind this one is nothing that belongs to it.
        let behind = _mm256_max_epi8(behind, _mm256_setzero_si256());
        let class = choose(_mm256_or_si256(own, all(OWN)), behind, own);
        let members = _mm256_add_epi8(one, two);
        let len = choose(_mm256_setzero_si256(), _mm256_sub_epi8(all(1), _mm256_add_epi8(members, members)), own);
        let (a, b) = (_mm256_unpacklo_epi8(len, class), _mm256_unpackhi_epi8(len, class));
        _mm256_storeu_si256(entries.add(i).cast(), _mm256_permute2x128_si256::<0x20>(a, b));
        _mm256_storeu_si256(entries.add(i + 16).cast(), _mm256_permute2x128_si256::<0x31>(a, b));
        i += 32;
    }
}
