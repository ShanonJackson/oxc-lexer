/// How far the pass looks for the end of an operator.
const K: usize = 8;
/// Tokens handled at a time: small enough for the first cache, large enough that the keys have left the store buffer when the
/// shifted loads want them.
const CHUNK: usize = 1024;
const TEMP: usize = CHUNK + 128;

/// Level of what a class ends, for classes below 32, as 15 minus it: 0 the frame, 1 everything in the frame, 2 to 12 operators.
const ENDS: [u8; 32] = {
    let mut t = [0; 32];
    let on = [
        (c::EOF, 0), (c::RP, 0), (c::RB, 0), (c::RC, 0), (c::TT, 0), (c::COLON, 1), (c::SEMI, 1), (c::TM, 0), (c::EQ, 1), (c::ASOP, 1),
        (c::ARROW, 1), (c::QUES, 1), (c::CM, 1), (c::OROR, 2), (c::ANDAND, 3), (c::BOR, 4), (c::XOR, 5), (c::BAND, 6), (c::EQL, 7), (c::REL, 8),
        (c::IN, 8), (c::SHIFT, 9), (c::ADD, 10), (c::MUL, 11), (c::POW, 12),
    ];
    let mut i = 0;
    while i < on.len() {
        t[on[i].0 as usize] = 15 - on[i].1;
        i += 1;
    }
    t
};
/// The highest level that ends the right side of a class, less 14. Prefix operators have 12, openers 0. Added to what `ENDS`
/// has for the token that ends it the sum is positive.
const UNTIL: [u8; 32] = {
    let mut t = [0; 32];
    let mut i = 0;
    while i < 32 {
        let level = 15 - ENDS[i];
        let last = if i <= c::TH as usize {
            1
        } else if i == c::UNOP as usize {
            13
        } else if level < 2 {
            2
        } else if level < 12 {
            level + 1
        } else {
            12
        };
        t[i] = last.wrapping_sub(15);
        i += 1;
    }
    t
};

/// Which pairs of bytes of eight are kept, by a mask of eight bits.
#[repr(C, align(16))]
struct Pack([[u8; 16]; 256]);
static PACK: Pack = {
    let mut t = [[0x80u8; 16]; 256];
    let mut i = 0;
    while i < 256 {
        let (mut m, mut j) = (i, 0);
        while m != 0 {
            let p = (m as u32).trailing_zeros() as u8;
            t[i][2 * j] = 2 * p;
            t[i][2 * j + 1] = 2 * p + 1;
            m &= m - 1;
            j += 1;
        }
        i += 1;
    }
    Pack(t)
};

/// Constants of `scan`, read through a pointer the compiler cannot see through: so they become memory operands instead of
/// competing for the 16 registers.
#[repr(C, align(32))]
struct Consts([[u8; 32]; 48]);
mod k32 {
    macro_rules! index { ($($n:ident)+) => { index!(@ 0usize; $($n)+); };
        (@ $i:expr; $n:ident $($r:ident)*) => { pub const $n: usize = $i; index!(@ $i + 1usize; $($r)*); };
        (@ $i:expr;) => {}; }
    index! { DOT QDOT NOT16 IDENT PRIVATE NAME LOW4 TOP LOW7 PLUS TO_UNOP SAT16 SAT32 INC LAST8 LAST16 START STARTS LEVEL1 RAMP0 RAMP1
        LEAF LEAFS INFIX INFIXES UNOP DOTTED BIT0 CLOSER COMMA ZERO }
}
static CONSTS: Consts = {
    let mut t = [[0u8; 32]; 48];
    macro_rules! splat { ($($n:ident = $v:expr),+ $(,)?) => { $(t[k32::$n] = [$v; 32];)+ } }
    splat! {
        DOT = Dot, QDOT = OptionalChain, NOT16 = !16, IDENT = Ident, PRIVATE = PrivateIdent, NAME = c::NAME | E, LOW4 = 15, TOP = 0x80, LOW7 = 0x7F,
        PLUS = c::ADD, TO_UNOP = c::UNOP.wrapping_sub(c::ADD), SAT16 = 0x70, SAT32 = 0x60, INC = c::INCDEC, LAST8 = 7, LAST16 = 15,
        START = 0u8.wrapping_sub(E | c::ID), STARTS = c::EXTENDS - c::ID, LEVEL1 = 14,
        LEAF = c::TPL, LEAFS = c::THIS - c::TPL, INFIX = E | c::OROR, INFIXES = c::MUL - c::OROR, UNOP = c::UNOP, DOTTED = E | c::DOT,
        BIT0 = 0x7E, CLOSER = c::RP, COMMA = E | c::CM, ZERO = 0,
    }
    let mut i = 0;
    while i < 32 {
        t[k32::RAMP0][i] = i as u8;
        t[k32::RAMP1][i] = i as u8 + 32;
        i += 1;
    }
    Consts(t)
};

