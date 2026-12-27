//! The columns of the automaton as an offset per 16 kinds: `code = kind - OFF[kind >> 4]`, one shuffle and one
//! subtraction instead of a table by kind. Tokens refined by their neighbours or by a line break take the places that
//! stay free; kinds that would sit on a wrong place are rare and are corrected one at a time.
use crate::kinds as k;
use crate::vpa::classes as c;

pub const COLS: usize = 120;
/// Behind the last kind a JavaScript file can have.
pub const KINDS: u8 = k::KwAs + 1;
/// Kinds 16 to 31 are variants of those before them, in the same order from the fourth on.
pub static OFF: [u8; 16] = [0, 12, 16, 16, 16, 16, 16, 16, 54, 54, 54, 54, 54, 54, 54, 54];
pub const fn code(kind: u8) -> u8 {
    kind - OFF[(kind >> 4) as usize]
}

/// A colon that closes nothing.
pub const COLON: u8 = 11;
/// A name by the token behind it: `:`, `(` or `=>`.
pub const IDC: u8 = 12;
pub const IDP: u8 = 14;
pub const IDA: u8 = 15;
/// The parenthesis in front of the parameters of an arrow function.
pub const LPA: u8 = 13;
/// By a line break behind or in front: `return`, `yield`, `++`.
pub const RET0: u8 = code(k::At);
pub const YIELD0: u8 = 117;
pub const INC0: u8 = 118;
/// The name behind `break` and `continue`.
pub const LBL: u8 = 119;
/// No column: the scan refuses a file with one of these.
pub const BAD: u8 = 0x80;

/// The class whose column a code gets.
pub static CLASS_OF: [u8; 128] = {
    let mut t = [c::BAD; 128];
    macro_rules! m { ($($($n:ident)+;)+) => { $($(t[code(k::$n) as usize] = c::KC[k::$n as usize];)+)+ } }
    m! {
        Eof Ident PrivateIdent Number BigInt String RegExp TemplateNoSub TemplateHead TemplateMiddle TemplateTail;
        LBrace RBrace LParen RParen LBracket RBracket Dot Ellipsis Semi Comma Colon Question OptionalChain Nullish NullishEq Arrow;
        Lt Le Gt Ge Eq EqEq EqEqEq Bang BangEq BangEqEq Plus PlusPlus PlusEq Minus MinusMinus MinusEq Star StarStar StarEq StarStarEq;
        Slash SlashEq Percent PercentEq Amp AmpAmp AmpEq AmpAmpEq Pipe PipePipe PipeEq PipePipeEq Caret CaretEq Tilde LShift;
        LShiftEq RShift RShiftEq URShift URShiftEq KwBreak KwCase KwCatch KwClass KwConst KwContinue KwDebugger KwDefault;
        KwDelete KwDo KwElse KwEnum KwExport KwExtends KwFalse KwFinally KwFor KwFunction KwIf KwImport KwIn KwInstanceof;
        KwNew KwNull KwReturn KwSuper KwSwitch KwThis KwThrow KwTrue KwTry KwTypeof KwVar KwVoid KwWhile KwWith KwYield;
        KwLet KwStatic KwAsync KwAwait KwOf KwFrom;
    }
    t[IDC as usize] = c::IDC;
    t[IDA as usize] = c::IDA;
    t[IDP as usize] = c::IDP;
    t[COLON as usize] = c::COLON;
    t[LPA as usize] = c::LPA;
    t[RET0 as usize] = c::RET0;
    t[YIELD0 as usize] = c::YIELD0;
    t[INC0 as usize] = c::INC0;
    t[LBL as usize] = c::LBL;
    t
};
// Every kind that is not corrected later sits on a column of its own class.
const _: () = {
    let mut x = 0;
    while x < KINDS as usize {
        let rare = EVENT.0[x & 15] & EVENT.1[x >> 4] & RARE != 0;
        if !(rare || x >= 96 && x < 128 || x == k::KwAs as usize) {
            assert!(CLASS_OF[code(x as u8) as usize] == c::KC[x]);
        }
        x += 1;
    }
};

/// Two tables for sets of kinds: `cols[x & 15] & rows[x >> 4]` has bit `j` if `x` is in set `j`. A set lies in one row,
/// or in several with the same columns.
pub type Sets = ([u8; 16], [u8; 16]);
pub const fn sets(list: &[&[u8]]) -> Sets {
    let (mut cols, mut rows) = ([0u8; 16], [0u8; 16]);
    let mut j = 0;
    while j < list.len() {
        let mut i = 0;
        while i < list[j].len() {
            cols[(list[j][i] & 15) as usize] |= 1 << j;
            rows[(list[j][i] >> 4) as usize] |= 1 << j;
            i += 1;
        }
        j += 1;
    }
    let mut x = 0;
    while x < 256 {
        let m = cols[x & 15] & rows[x >> 4];
        let mut j = 0;
        while j < list.len() {
            let (mut i, mut found) = (0, false);
            while i < list[j].len() {
                found |= list[j][i] as usize == x;
                i += 1;
            }
            assert!(found == (m >> j & 1 != 0), "a set that is no rectangle");
            j += 1;
        }
        x += 1;
    }
    (cols, rows)
}
const fn range<const N: usize>(from: u8) -> [u8; N] {
    let mut t = [0; N];
    let mut i = 0;
    while i < N {
        t[i] = from + i as u8;
        i += 1;
    }
    t
}

/// Around colons. A name or literal key (`KEY`) with something before it that ends an operand, a statement or a member,
/// or begins a list (`LEAD`), is a key or a label. Everything below 32 counts as `LEAD`; that is wrong for the head and the
/// middle of a template only, where no key can follow.
pub static AROUND: Sets = sets(&[
    &[k::Ident, k::Number, k::BigInt, k::String],
    &[k::StringCooked, k::IdentEscaped, k::Decimal, k::Float, k::Binary, k::Octal, k::Hex],
    &range::<32>(0),
    &[k::LBrace, k::RBrace, k::RParen, k::RBracket, k::Semi, k::Comma],
    &[k::KwDo, k::KwElse, k::KwFalse],
    &[k::KwNull, k::KwThis, k::KwTrue],
    &[k::KwOf, k::KwFrom],
    &[k::KwDefault],
]);
pub const KEY: u8 = 0x03;
pub const LEAD: u8 = 0x7C;
pub const DEFAULT: u8 = 0x80;
/// What `AROUND` says about a `;`.
pub const SEMI: u8 = 0x08;

/// Openers in bits 0 to 3, closers in bits 4 to 6.
pub static NEST: Sets = sets(&[
    &[k::TemplateHead],
    &[k::TemplateHeadCooked],
    &[k::LBrace, k::LParen, k::LBracket, k::Question],
    &[k::KwCase],
    &[k::TemplateTail],
    &[k::TemplateTailCooked],
    &[k::RBrace, k::RParen, k::RBracket, k::Colon],
]);
/// 1 for one of bits 0 to 3.
pub static ONE: [u8; 16] = [0, 1, 1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0];

/// Tokens that are looked at one at a time: line breaks matter to them, they are names in most places, or their code is
/// not `code(kind)`.
pub static EVENT: Sets = sets(&[
    &[k::Arrow],
    &[k::PlusPlus, k::MinusMinus],
    &[k::KwBreak, k::KwContinue],
    &[k::KwReturn, k::KwThrow],
    &[k::KwYield, k::KwAsync, k::KwOf, k::KwFrom],
    &[k::IdentEscaped, k::PrivateIdentEscaped, 23, 24, 25, 26, 27, 28, 29, 30, 31],
    &range::<7>(k::At),
    &range::<5>(11),
]);
const RARE: u8 = 0xE0;

/// What is added to a name for the kind behind it minus `LBrace`.
pub static NEXT: [u8; 16] = {
    let mut t = [0; 16];
    t[(k::Colon - k::LBrace) as usize] = IDC - k::Ident;
    t[(k::Arrow - k::LBrace) as usize] = IDA - k::Ident;
    t[(k::LParen - k::LBrace) as usize] = IDP - k::Ident;
    t
};

/// Of the kinds in `EVENT`: the code without and with a line break behind them, or in front of `=>`, `++` and `--`;
/// whether they need a further look, always or in front of a name.
pub static LOOK: [[u8; 4]; KINDS as usize] = {
    let mut t = [[BAD, BAD, 0, 0]; KINDS as usize];
    macro_rules! m { ($($($n:ident)+ => $a:expr, $b:expr, $c:literal, $d:literal;)+) => { $($(t[k::$n as usize] = [$a, $b, $c, $d];)+)+ } }
    m! {
        Arrow => code(k::Arrow), BAD, 0, 0;
        PlusPlus => code(k::PlusPlus), INC0, 0, 0;
        MinusMinus => code(k::MinusMinus), INC0, 0, 0;
        KwReturn => code(k::KwReturn), RET0, 0, 0;
        KwThrow => code(k::KwThrow), BAD, 0, 0;
        KwYield => code(k::KwYield), YIELD0, 0, 0;
        KwBreak => code(k::KwBreak), code(k::KwBreak), 0, 1;
        KwContinue => code(k::KwContinue), code(k::KwContinue), 0, 1;
        KwAsync => code(k::KwAsync), code(k::KwAsync), 1, 0;
        KwOf => code(k::KwOf), code(k::KwOf), 1, 0;
        KwFrom => code(k::KwFrom), code(k::KwFrom), 1, 0;
        IdentEscaped => k::Ident, k::Ident, 1, 0;
        PrivateIdentEscaped => k::PrivateIdent, k::PrivateIdent, 0, 0;
        Decimal Float Binary Octal Hex => k::Number, k::Number, 0, 0;
        Hashbang => code(k::Semi), code(k::Semi), 0, 0;
    }
    t
};
