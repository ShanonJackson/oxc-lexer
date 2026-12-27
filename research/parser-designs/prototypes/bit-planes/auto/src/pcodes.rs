//! The columns of the automaton in an order that is cheap to compute on bit planes: a kind below 128 keeps its number,
//! keywords go to 96 and up and, from `var` on, to 16 and up; `case` and `break` change places so that the low four bits
//! tell openers from closers (see `planek`). Refined tokens differ from their kind in few bits.
use crate::kinds as k;
use crate::vpa::classes as c;

pub const COLS: usize = 128;
pub const COLON: u8 = 11;
pub const IDC: u8 = 12;
pub const LPA: u8 = 13;
pub const IDP: u8 = 14;
pub const IDA: u8 = 15;
pub const YIELD0: u8 = 28;
pub const LBL: u8 = 29;
pub const RET0: u8 = 90;
/// `++` and `--` behind a line break.
pub const INC0: u8 = 91;
pub const DEC0: u8 = 94;

pub const fn code(kind: u8) -> u8 {
    match kind {
        k::StringCooked => k::String,
        k::IdentEscaped => k::Ident,
        k::PrivateIdentEscaped => k::PrivateIdent,
        k::TemplateNoSubCooked..=k::TemplateTailCooked => kind - k::TemplateNoSubCooked + k::TemplateNoSub,
        k::Decimal..=k::Hex => k::Number,
        k::Hashbang => k::Semi,
        k::KwBreak => 97,
        k::KwCase => 96,
        130..=159 => kind - 32,
        160..=171 => kind - 144,
        _ => kind,
    }
}

/// The class whose column a code gets.
pub static CLASS_OF: [u8; 128] = {
    let mut t = [c::BAD; 128];
    let mut x = 0;
    while x <= k::KwAs {
        let rare = x > 10 && x < 16 || x > 27 && x < 32 || x > 88 && x < 128;
        if !rare {
            let old = t[code(x) as usize];
            assert!(old == c::BAD || old == c::KC[x as usize]);
            t[code(x) as usize] = c::KC[x as usize];
        }
        x += 1;
    }
    t[COLON as usize] = c::COLON;
    t[IDC as usize] = c::IDC;
    t[LPA as usize] = c::LPA;
    t[IDP as usize] = c::IDP;
    t[IDA as usize] = c::IDA;
    t[YIELD0 as usize] = c::YIELD0;
    t[LBL as usize] = c::LBL;
    t[RET0 as usize] = c::RET0;
    t[INC0 as usize] = c::INC0;
    t[DEC0 as usize] = c::INC0;
    t
};

/// What is added to a name for the kind behind it minus `LBrace`.
pub static NEXT: [u8; 16] = {
    let mut t = [0; 16];
    t[(k::Colon - k::LBrace) as usize] = IDC - k::Ident;
    t[(k::Arrow - k::LBrace) as usize] = IDA - k::Ident;
    t[(k::LParen - k::LBrace) as usize] = IDP - k::Ident;
    t
};
