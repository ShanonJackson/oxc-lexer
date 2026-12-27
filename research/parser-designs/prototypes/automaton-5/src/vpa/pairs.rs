//! Pairs of tokens that take one step together: a name, a number or a string and what stands behind it.
//!
//! A step of the automaton costs the same whether its table entry was made for one token or for two, and more than a third of
//! the tokens stand in front of one that no other name could follow. So such pairs have columns of their own.
use super::classes as c;

/// Columns of the table: 128 classes, 128 pairs.
pub const CODES: usize = 256;

const fn set<const N: usize>(on: [u8; N]) -> [bool; 128] {
    let mut t = [false; 128];
    let mut i = 0;
    while i < N {
        t[on[i] as usize] = true;
        i += 1;
    }
    t
}
/// Behind a name of class `ID`.
pub const PLAIN: [bool; 128] = set([
    c::SEMI, c::RP, c::RB, c::RC, c::TT, c::JE, c::GTC, c::LB, c::LC, c::TH, c::QUES, c::ASOF, c::DOT, c::EQ, c::ANDAND, c::OROR, c::EQL, c::ADD, c::REL,
    c::GT, c::QDOT, c::NULLISH, c::INCDEC, c::ASOP, c::MUL, c::STAR, c::INSTOF, c::IN, c::SHIFT, c::BOR, c::XOR, c::BAND, c::POW, c::EXTENDS, c::IMPLS,
    c::BANG, c::COMMA, c::TM, c::OF, c::FROM,
]);
/// Behind a name whose class says already what follows.
pub const KNOWN: [bool; 128] = set([c::COLC, c::COLON, c::OPT, c::ARROW, c::LP, c::LPA, c::LT, c::LTP]);
/// Behind a number or a string. No two of them have the last four bits in common.
pub const LITERAL: [bool; 128] = set([c::SEMI, c::RP, c::RB, c::RC, c::COLC, c::COMMA, c::BOR, c::COLON, c::ADD]);
/// Codes of literals: these and the last four bits of the class behind.
pub const NUMBERS: u8 = 0x60;
pub const STRINGS: u8 = 0x50;

/// The name in front of a class of `KNOWN`.
pub const fn known(x: u8) -> u8 {
    match x {
        c::COLC | c::COLON | c::OPT => c::IDC,
        c::ARROW => c::IDA,
        _ => c::IDP,
    }
}
/// The code of class `h` in front of class `x`, if they go together.
pub const fn pair(h: u8, x: u8) -> Option<u8> {
    let i = x as usize;
    match h {
        c::ID if PLAIN[i] => Some(0x80 | x),
        c::IDC | c::IDA | c::IDP if KNOWN[i] && known(x) == h => Some(0x80 | x),
        c::NUM if LITERAL[i] => Some(0x80 | NUMBERS | x & 15),
        c::SN if LITERAL[i] => Some(0x80 | STRINGS | x & 15),
        _ => None,
    }
}
/// The two classes of a code.
pub const PAIRS: [Option<(u8, u8)>; 128] = {
    let mut t = [None; 128];
    let mut h = 0;
    while h < 128 {
        let mut x = 0;
        while x < 128 {
            if let Some(code) = pair(h, x) {
                let i = (code & 127) as usize;
                assert!(t[i].is_none(), "two pairs with the same code");
                t[i] = Some((h, x));
            }
            x += 1;
        }
        h += 1;
    }
    t
};
/// No token can be both the first and the second of a pair, so there is but one way to group them.
const _: () = {
    let mut x = 0;
    while x < 128 {
        let second = PLAIN[x] || KNOWN[x] || LITERAL[x];
        assert!(!(second && matches!(x as u8, c::ID | c::IDC | c::IDA | c::IDP | c::SN | c::NUM)));
        x += 1;
    }
};
/// Columns and rows of a set for `simd::rect`.
pub const fn rect(on: &[bool; 128]) -> ([u8; 16], [u8; 16]) {
    let (mut cols, mut rows) = ([0; 16], [0; 16]);
    let mut x = 0;
    while x < 128 {
        if on[x] {
            cols[x & 15] |= 1 << (x >> 4);
            rows[x >> 4] = 1 << (x >> 4);
        }
        x += 1;
    }
    (cols, rows)
}
