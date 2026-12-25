//! The alphabet of the joined tape if the lexer numbers its kinds for the parser.
//!
//! A number is the column of the token if it stands alone. Which number a kind has costs the lexer nothing, and with these
//!
//! - operands are 0 to 15, so that one shuffle says what is joined to the token behind it,
//! - what may have an operand in front is 128 to 155 and stays below that as signed numbers, `+ 32` with a name in front,
//!   `+ 64` with a literal,
//! - the sign says whether a colon behind the token can belong to a key or a label, two compares whether a name behind the
//!   token can be one,
//! - operators of one class differ from the first of them by a shuffle,
//! - all kinds with a rule about line breaks are neighbours.
use crate::kinds as k;
use crate::pda::classes as c;
use crate::pda::classes::CLASS_OF;

/// Sorts of operands.
pub const NAME: u8 = 1;
/// A string, a number, `null`, `true`, `false`.
pub const LITERAL: u8 = 2;

/// Mains.
pub mod main {
    pub const RC: u8 = 128;
    pub const RP: u8 = 129;
    pub const RB: u8 = 130;
    pub const LP: u8 = 131;
    pub const LB: u8 = 132;
    pub const SEMI: u8 = 133;
    pub const COMMA: u8 = 134;
    /// The colon of `? :` and `case`.
    pub const COLC: u8 = 135;
    pub const QUES: u8 = 136;
    pub const DOT: u8 = 137;
    pub const EQ: u8 = 138;
    pub const QDOT: u8 = 139;
    pub const NULLISH: u8 = 140;
    pub const ADD: u8 = 141;
    pub const EQL: u8 = 142;
    /// Every other colon.
    pub const COLON: u8 = 143;
    pub const ANDAND: u8 = 144;
    pub const OROR: u8 = 145;
    pub const REL: u8 = 146;
    pub const ASOP: u8 = 147;
    pub const MUL: u8 = 148;
    pub const STAR: u8 = 149;
    pub const SHIFT: u8 = 150;
    pub const BAND: u8 = 151;
    pub const BOR: u8 = 152;
    pub const XOR: u8 = 153;
    pub const POW: u8 = 154;
    pub const ARROW: u8 = 155;
    /// Never joined from here on.
    pub const JOINED: u8 = 156;
}
pub const FIRST: u8 = 128;
pub const IDENT: u8 = 0;
/// The last of the operands and words behind which a statement can end, so that a label or a key can follow.
pub const ENDS: u8 = 23;
pub const BREAK: u8 = 16;
pub const CONTINUE: u8 = 17;
pub const INC: u8 = 156;
pub const DEC: u8 = 157;
pub const CASE: u8 = 32;
pub const EOF: u8 = 60;
/// Regular expressions, templates without a head and tails: from here on.
pub const REGEXP: u8 = 158;
/// Cannot stand anywhere.
pub const BAD: u8 = 77;
/// A name in front of `:`, `=>`, `(` that is not joined, because it is a contextual word.
pub const IDC: u8 = 80;
pub const IDA: u8 = 81;
pub const IDP: u8 = 82;
/// The `(` of an arrow function's parameters.
pub const LPA: u8 = 83;
/// `return`, `yield` and `throw` at the end of a line, `++` and `=>` at the start of one.
pub const RET0: u8 = 84;
pub const YIELD0: u8 = 85;
pub const THROW0: u8 = 86;
pub const INC0: u8 = 87;
pub const ARROW0: u8 = 88;
/// `break` and `continue` with a label behind them.
pub const BREAKL: u8 = 89;
/// `from`, `of`, `as` .. in front of `:`.
pub const CWC: u8 = 90;
/// What stands in front of `as`.
pub const IDAS: u8 = 91;
pub const CONTINUEL: u8 = 92;
/// `case` as the name of a member: it opens nothing.
pub const CASEN: u8 = 93;
/// Operators that are read like another one: 16 kinds from here on.
pub const LIKE: u8 = 112;
/// Columns per state: 29 cache lines of 8 entries, an odd number, so that the rows spread over all sets of the cache.
pub const COLUMNS: usize = 232;

/// Kinds in the order of their numbers, from the number on.
const ORDER: [(u8, &[u8]); 8] = {
    use k::*;
    [
        (0, &[Ident, LBrace, PrivateIdent, String, StringCooked, Number, BigInt, Decimal, Float, Binary, Octal, Hex, KwNull, KwTrue, KwFalse, KwThis]),
        (16, &[KwBreak, KwContinue, KwReturn, KwDo, KwElse, KwDebugger, IdentEscaped, PrivateIdentEscaped, KwThrow, KwYield, KwAsync, KwOf, KwFrom, KwAs, KwAccessor, KwDefault]),
        (32, &[KwCase, KwCatch, KwClass, KwConst, KwDelete, KwEnum, KwExport, KwExtends, KwFinally, KwFor, KwFunction, KwIf, KwImport, KwIn, KwInstanceof, KwNew, KwSuper, KwSwitch, KwTry, KwTypeof, KwVar, KwVoid, KwWhile, KwWith, KwLet, KwStatic, KwAwait, KwUsing, Eof, Bang, Tilde, Ellipsis]),
        (64, &[TemplateHead, TemplateHeadCooked, TemplateMiddle, TemplateMiddleCooked, PercentEq, StarStarEq, LShiftEq, RShiftEq, URShiftEq, AmpAmpEq, PipePipeEq, NullishEq, Hashbang, Invalid]),
        (112, &[Minus, BangEq, EqEqEq, BangEqEq, Gt, Le, Ge, Percent, RShift, URShift, MinusEq, StarEq, SlashEq, PipeEq, AmpEq, CaretEq]),
        (128, &[RBrace, RParen, RBracket, LParen, LBracket, Semi, Comma, Colon, Question, Dot, Eq, OptionalChain, Nullish, Plus, EqEq]),
        (144, &[AmpAmp, PipePipe, Lt, PlusEq, Slash, Star, LShift, Amp, Pipe, Caret, StarStar, Arrow, PlusPlus, MinusMinus, RegExp, TemplateNoSub]),
        (188, &[TemplateNoSubCooked, TemplateTail, TemplateTailCooked, At]),
    ]
};
/// Number by kind.
pub static NUMBER: [u8; 256] = {
    let mut t = [BAD; 256];
    let mut r = 0;
    while r < ORDER.len() {
        let mut i = 0;
        while i < ORDER[r].1.len() {
            let kind = ORDER[r].1[i] as usize;
            assert!(t[kind] == BAD);
            t[kind] = ORDER[r].0 + i as u8;
            i += 1;
        }
        r += 1;
    }
    t
};
/// Kind by number, 255 for none.
pub static KIND: [u8; 256] = {
    let mut t = [255; 256];
    let mut r = 0;
    while r < ORDER.len() {
        let mut i = 0;
        while i < ORDER[r].1.len() {
            assert!(t[ORDER[r].0 as usize + i] == 255);
            t[ORDER[r].0 as usize + i] = ORDER[r].1[i];
            i += 1;
        }
        r += 1;
    }
    t
};
/// The main a kind is read as.
const fn like(kind: u8) -> u8 {
    use k::*;
    match kind {
        Minus => main::ADD,
        BangEq | EqEqEq | BangEqEq => main::EQL,
        Gt | Le | Ge => main::REL,
        Percent => main::MUL,
        RShift | URShift => main::SHIFT,
        MinusEq | StarEq | SlashEq | PipeEq | AmpEq | CaretEq => main::ASOP,
        _ => panic!(),
    }
}
/// What to flip in the numbers from `LIKE` on.
pub static SAME: [u8; 16] = {
    let mut t = [0; 16];
    let mut i = 0;
    while i < 16 {
        t[i] = (LIKE + i as u8) ^ like(ORDER[4].1[i]);
        i += 1;
    }
    t
};
/// 32 times the sort of an operand, by its number.
pub static SORTS: [u8; 16] = {
    let mut t = [32 * LITERAL; 16];
    t[0] = 32 * NAME;
    t[1] = 0;
    t[2] = 0;
    t[15] = 0;
    t
};
/// Column of a token by its number, before its neighbours are looked at.
pub const fn alone(number: u8) -> u8 {
    if number >= LIKE && number < LIKE + 16 { number ^ SAME[(number - LIKE) as usize] } else { number }
}
pub const fn sort_of(number: u8) -> u8 {
    if number < 16 { SORTS[number as usize] / 32 } else { 0 }
}
pub const fn joins(column: u8) -> bool {
    column >= FIRST && column < main::JOINED
}

fn main_class(m: u8) -> u8 {
    [
        c::RC, c::RP, c::RB, c::LP, c::LB, c::SEMI, c::COMMA, c::COLC, c::QUES, c::DOT, c::EQ, c::QDOT, c::NULLISH, c::ADD, c::EQL, c::COLON, c::ANDAND,
        c::OROR, c::REL, c::ASOP, c::MUL, c::STAR, c::SHIFT, c::BAND, c::BOR, c::XOR, c::POW, c::ARROW,
    ][(m - FIRST) as usize]
}
/// The classes of the grammar an entry stands for: those its operand may have (none if there is none), and the main token's.
pub fn classes(column: u8) -> (Vec<u8>, u8) {
    match column {
        FIRST..main::JOINED => (vec![], main_class(column)),
        160..188 | 192..220 => {
            let y = main_class((column - FIRST) % 32 + FIRST);
            let x = if column < 188 {
                vec![match y {
                    c::COLON => c::IDC,
                    c::ARROW => c::IDA,
                    c::LP => c::IDP,
                    _ => c::ID,
                }]
            } else {
                vec![c::STR, c::NUM, c::LIT]
            };
            (x, y)
        }
        IDC => (vec![], c::IDC),
        IDA => (vec![], c::IDA),
        IDP => (vec![], c::IDP),
        LPA => (vec![], c::LPA),
        RET0 => (vec![], c::RET0),
        YIELD0 => (vec![], c::YIELD0),
        THROW0 => (vec![], c::THROW0),
        INC0 => (vec![], c::INC0),
        BREAKL => (vec![], c::BREAK),
        CONTINUEL => (vec![], c::CONTINUE),
        CASEN => (vec![], c::CASE),
        CWC => (vec![], c::CWC),
        IDAS => (vec![], c::IDAS),
        LIKE..FIRST => (vec![], c::BAD),
        _ => match KIND[column as usize] {
            255 => (vec![], c::BAD),
            kind => (vec![], CLASS_OF[kind as usize]),
        },
    }
}
/// Whether the token behind `=>`, `++` and so on is of interest: bit 7 for words whose meaning a line break behind them
/// changes, bit 6 for words to be looked at in any case. By number from 16 on.
pub static RULES: [u8; 16] = {
    let mut t = [0; 16];
    let first = [NUMBER[k::KwReturn as usize], NUMBER[k::KwThrow as usize], NUMBER[k::KwYield as usize]];
    let always = [BREAK, CONTINUE, NUMBER[k::IdentEscaped as usize], NUMBER[k::KwAsync as usize], NUMBER[k::KwOf as usize], NUMBER[k::KwFrom as usize], NUMBER[k::KwAs as usize], NUMBER[k::KwAccessor as usize]];
    let mut i = 0;
    while i < first.len() {
        t[first[i] as usize - 16] = 128;
        i += 1;
    }
    i = 0;
    while i < always.len() {
        t[always[i] as usize - 16] = 64;
        i += 1;
    }
    t
};
/// Whether a kind may be a name although it is none, by number from 16 on.
pub const fn is_word(number: u8) -> bool {
    number >= 16 && number < 32 && RULES[number as usize - 16] == 64 && number > CONTINUE
}
const _: () = {
    assert!(NUMBER[k::Semi as usize] == main::SEMI && NUMBER[k::Comma as usize] == main::COMMA && NUMBER[k::Arrow as usize] == main::ARROW);
    assert!(NUMBER[k::PlusPlus as usize] == INC && NUMBER[k::MinusMinus as usize] == DEC && NUMBER[k::KwCase as usize] == CASE);
    assert!(NUMBER[k::RegExp as usize] == REGEXP && NUMBER[k::MinusMinus as usize] == DEC);
    assert!(NUMBER[k::Eof as usize] == EOF && NUMBER[k::Invalid as usize] == BAD && NUMBER[k::KwBreak as usize] == BREAK);
    assert!(NUMBER[k::PrivateIdentEscaped as usize] == ENDS && NUMBER[k::StarStar as usize] == main::POW && NUMBER[k::EqEq as usize] == main::EQL);
    assert!(main::COLON - main::COLC == 8);
};
