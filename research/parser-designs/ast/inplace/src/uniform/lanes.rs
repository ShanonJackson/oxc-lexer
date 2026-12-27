//! Which tokens take part in which loop, 32 tokens at a time, and how far to the right an open place reaches.
//!
//! All of it follows from the roles by tables of 160 entries, which ten shuffles look up. A few roles say too little: what they mean depends on the brackets
//! around them. The handlers of rare tokens, which run ahead, give those tokens one of the roles that only this crate has.
use super::builder::Builder;
use ast_common::kinds as k;
use joined::roles::*;
use joined::simd::*;

/// The parenthesis of `import()`
pub const IMPORT_ARGUMENTS: u8 = 1;
/// Somebody has dealt with it.
pub const IGNORED: u8 = 2;
/// `async` in front of `function` in a declaration, and in front of an arrow function
pub const ASYNC_DECL: u8 = 7;
pub const ASYNC_ARROW: u8 = 8;
/// The parenthesis behind the head of `if`, `while`, `for` or `with`
pub const HEAD_END: u8 = 101;
/// `,` and `:` that have been dealt with but wait for what follows them
pub const PATTERN_SEP: u8 = 102;
pub const PATTERN_COLON: u8 = 103;
/// The braces of `try`, `catch` and `finally`
pub const TRY_BLOCK: u8 = 124;
/// The last token in front of the first statement of a body, if that is not its brace
pub const BODY_START: u8 = 125;
/// `in` behind a private name
pub const PRIVATE_IN: u8 = 126;
pub const PATTERN_COMPUTED: u8 = 127;
/// Brackets somewhere behind `?.`, whose nodes have been made
pub const CHAINED_CALL: u8 = 158;
pub const CHAINED_INDEX: u8 = 159;

/// `t[x]` for `x` less than 160.
#[inline(always)]
pub unsafe fn look(t: &[u8; 160], x: V) -> V {
    let p = t.as_ptr();
    let lo = and(x, b(15));
    let (b4, b5, b6) = (up::<3>(x), up::<2>(x), up::<1>(x));
    macro_rules! r { ($i:expr) => { shuf(row(p.add($i * 16)), lo) }; }
    let a = sel(sel(r!(0), r!(1), b4), sel(r!(2), r!(3), b4), b5);
    let c = sel(sel(r!(4), r!(5), b4), sel(r!(6), r!(7), b4), b5);
    sel(sel(a, c, b6), sel(r!(8), r!(9), b4), x)
}

// Bits of a role
/// Has an expression node: a bracket, an operator, a block, which is made in the same way.
const NODE: u8 = 0x80;
/// An element of 16 bytes follows, unless the closer does.
const ITEM: u8 = 0x40;
/// A list of such elements begins here.
const OPENS: u8 = 0x20;
/// A statement may follow.
const FRONT: u8 = 0x10;
/// A statement or declaration behind it is not an element of a list.
const ASKS: u8 = 0x08;
/// Can be the first token of a statement that is an expression.
const STARTS: u8 = 0x04;
/// Begins any other statement.
const KEYWORD: u8 = 0x02;
const CLOSES: u8 = 0x01;

macro_rules! mark { ($t:ident $bit:expr => $($r:ident)+) => { $($t[$r as usize] |= $bit;)+ }; }

static FLAGS: [u8; 160] = {
    let mut t = [0; 160];
    mark!(t NODE => BIN ASSIGN CALL INDEX PROP_COLON GROUP UNARY AWAIT ARRAY OBJECT BLOCK QDOT SEQ COND_Q POSTFIX TAGGED TAG_HEAD
        NEWARGS PRIVATE_IN CLASS_BODY);
    mark!(t ITEM => CALL CHAINED_CALL NEWARGS ARRAY OBJECT SEP);
    mark!(t OPENS => CALL CHAINED_CALL NEWARGS ARRAY OBJECT BLOCK FNBODY STATIC_BLOCK TRY_BLOCK CASE_COLON BODY_START);
    mark!(t FRONT => SEMI EMPTY BLOCK FNBODY STATIC_BLOCK CASE_COLON CLOSE TRY_BLOCK BODY_START HEAD_END ELSE DO LABEL_COLON);
    mark!(t ASKS => HEAD_END ELSE DO LABEL_COLON EXPORT EXPORT_DEFAULT ASYNC_DECL FOR_HEAD);
    mark!(t STARTS => REF LIT THIS SUPER TPL_HEAD GROUP ARRAY ARRAY_TGT UNARY PREFIX AWAIT YIELD NEW META IMPORT_CALL ARROW_PARAMS BIND ASYNC_ARROW NAME);
    mark!(t KEYWORD => IF FOR WHILE WITH DO SWITCH TRY RETURN THROW BREAK CONTINUE DEBUGGER VAR FN_DECL CLASS_DECL BLOCK EMPTY LABEL IMPORT EXPORT ASYNC_DECL);
    mark!(t CLOSES => CLOSE);
    t
};
const _: () = assert!(CLASS_EXPR < 160);

/// One more than the highest level that ends the right side of a token, 16 if it has none; 0 for operators between two operands, which it is their own level
/// for.
pub static BOUNDS: [u8; 160] = {
    let mut t = [16; 160];
    macro_rules! all { ($($r:ident)+ => $x:expr) => { $(t[$r as usize] = $x;)+ }; }
    all!(BIN PRIVATE_IN => 0);
    all!(CALL CHAINED_CALL NEWARGS INDEX CHAINED_INDEX GROUP ARRAY OBJECT ARRAY_TGT OBJECT_TGT TPL_HEAD TAG_HEAD COMPUTED PATTERN_COMPUTED HEAD FOR_HEAD
        IMPORT_ARGUMENTS CASE COND_Q => 1);
    all!(SEMI EMPTY BLOCK FNBODY STATIC_BLOCK TRY_BLOCK CASE_COLON BODY_START HEAD_END ELSE DO LABEL_COLON FOR_SEMI TPL_MID RETURN THROW EXPORT_DEFAULT FOR_IN
        FOR_OF => 2);
    all!(ASSIGN INIT DEFAULT FIELD ARROW COND_C YIELD YIELD_STAR SPREAD REST SEP SEQ PROP_COLON PATTERN_SEP PATTERN_COLON => 3);
    all!(UNARY AWAIT PREFIX NEW EXTENDS => 15);
    t
};
/// The same without a special case for operators that end at their own level.
pub const NO_RIGHT: u8 = 16;

/// Roles with a handler of their own, as a set of up to eight rows of 16: two shuffles say whether a token is in it. A few others get caught, which are rare.
struct Set {
    columns: [u8; 16],
    rows: [u8; 16],
}
static RARE: Set = {
    // Rows that share a bit have few members.
    let bit = [0, 0, 1, 2, 3, 4, 5, 0, 6, 7];
    let mut s = Set { columns: [0; 16], rows: [0; 16] };
    macro_rules! all { ($($r:ident)+) => { $(s.columns[$r as usize & 15] |= 1 << bit[$r as usize >> 4];)+ }; }
    all!(NEW EXPORT DO VAR RETURN THROW BREAK CONTINUE DEBUGGER IF FOR WHILE YIELD IMPORT WITH TRY SWITCH SPREAD EXTENDS CASE DEFAULT_CASE LABEL SHORT
        PREFIX DSEP EMPTY META IMPORT_CALL CATCH FINALLY TPL_HEAD COMPUTED ARROW_PARAMS STATIC_BLOCK CLASS_BODY FN_DECL FN_EXPR CLASS_DECL CLASS_EXPR
        ARRAY_BIND OBJECT_BIND ARRAY_TGT OBJECT_TGT ARROW);
    let mut i = 0;
    while i < bit.len() {
        s.rows[i] = 1 << bit[i];
        i += 1;
    }
    s
};

/// Tokens with a handler of their own among the 64 from `i` on.
///
/// # Safety
/// The lanes are readable up to 64 tokens behind these.
#[inline(always)]
pub unsafe fn rare(role: *const u8, kinds: *const u8, i: usize) -> u64 {
    let half = |at: usize| {
        let r = ld(role.add(at));
        let row_of = and(_mm256_srli_epi16::<4>(r), b(15));
        let outside = eq(and(lut16(&RARE.columns, and(r, b(15))), lut16(&RARE.rows, row_of)), zero());
        // The name of a method or member
        let name = andnot(eq(ld(role.add(at + 1)), b(PROP_COLON)), eq(r, b(KEY)));
        // `in`, maybe behind a private name
        let inside = eq(ld(kinds.add(at)), b(k::KwIn));
        // A missing element of an array
        let hole = and(eq(ld(role.add(at + 1)), b(SEP)), or(eq(r, b(SEP)), eq(r, b(ARRAY))));
        !mask(andnot(or(or(name, inside), hole), outside)) as u64
    };
    half(i) | half(i + 32) << 32
}

/// The tokens of a block that take part in each of the loops, as bits.
#[derive(Clone, Copy, Default)]
pub struct Masks {
    pub nodes: u64,
    pub items: u64,
    pub opens: u64,
    pub empties: u64,
    pub expressions: u64,
}
/// What one block leaves for the next one: whether its last token is a root, a dot or a part of a chain, or the first word of `new.target`.
#[derive(Clone, Copy, Default)]
pub struct Carry {
    root: bool,
    dot: bool,
    run: bool,
    meta: bool,
}
/// The most tokens in a block.
pub const MOST_TOKENS: usize = 4096;

impl Builder<'_, '_, '_> {
    /// Fills `masks`, `limit` and `seek` for the tokens of the block, and returns the greatest depth in it. The chains of members that begin in it give their
    /// value to their first token.
    ///
    /// # Safety
    /// The leaf pass and the handlers of rare tokens have been here and 64 tokens further.
    #[inline(never)]
    pub unsafe fn lanes(&mut self, from: usize, to: usize) -> usize {
        self.from = from as isize;
        let len = to - from;
        let flags = self.m.flags.as_mut_ptr();
        let words = len.div_ceil(64);
        for i in (0..=64 * words).step_by(32) {
            sv(flags.add(i), look(&FLAGS, ld(self.role.add(from + i))));
        }
        let mut carry = self.carry;
        let mut deepest = zero();
        for w in 0..words {
            let mut m = Masks::default();
            let (mut roots, mut dots, mut names, mut metas) = (0u64, 0u64, 0u64, 0u64);
            for j in 0..2 {
                let shift = 32 * j;
                let t = from + 64 * w + shift;
                let r = ld(self.role.add(t));
                let (flags, next) = (ld(flags.add(t - from)), ld(flags.add(t - from + 1)));
                let key = ld(self.key.add(t));
                let level = and(key, b(15));
                // Behind the end of a line without a semicolon
                let fresh = eq(level, b(1));
                let next_fresh = eq(and(ld(self.key.add(t + 1)), b(15)), b(1));
                sv(self.seek.add(t), or(key, and(fresh, b(15))));

                // The highest bit of every byte says yes.
                let expression = and(up::<5>(next), or(up::<3>(flags), next_fresh));
                let statement = andnot(up::<4>(flags), or(up::<6>(next), expression));
                let closes = up::<7>(next);
                let item = or(statement, andnot(closes, up::<1>(flags)));
                let opens = up::<2>(flags);

                let bound = look(&BOUNDS, r);
                let bound = sel(bound, add(min(level, b(13)), b(1)), eq(bound, zero()));
                let bound = sel(bound, b(2), or(statement, expression));
                let depth = ld(self.depth.add(t));
                deepest = max(deepest, depth);
                sv(self.limit.add(t), add(and(up::<4>(depth), b(0xF0)), bound));

                m.nodes |= (mask(flags) as u64) << shift;
                m.items |= (mask(item) as u64) << shift;
                m.opens |= (mask(and(item, opens)) as u64) << shift;
                m.empties |= (mask(and(opens, closes)) as u64) << shift;
                m.expressions |= (mask(expression) as u64) << shift;
                let is = |x: u8| (mask(eq(r, b(x))) as u64) << shift;
                roots |= is(REF) | is(LIT) | is(THIS) | is(SUPER);
                dots |= is(DOT);
                names |= is(NAME);
                metas |= is(META);
            }

            // Chains: dots and names in turn behind a root. An addition runs through all ones behind the first.
            let links = dots | names & (dots << 1 | carry.dot as u64);
            let first = (roots << 1 | carry.root as u64) & dots;
            let (x, c1) = links.overflowing_add(first);
            let (x, c2) = x.overflowing_add(carry.run as u64);
            let run = (x ^ links) & links;
            // Neither has the dot in `new.target` and `import.meta` a node.
            m.nodes |= dots & !run & !(metas << 1 | carry.meta as u64);
            carry = Carry { root: roots >> 63 != 0, dot: dots >> 63 != 0, run: c1 | c2, meta: metas >> 63 != 0 };
            let mut f = first;
            while f != 0 {
                let bit = f.trailing_zeros() as usize;
                f &= f - 1;
                let len = (!(run >> bit)).trailing_zeros() as usize;
                let dot = from + 64 * w + bit;
                let mut last = dot + len - 1;
                if unlikely(bit + len == 64) {
                    last += (*self.role.add(last) == DOT) as usize;
                    while *self.role.add(last + 1) == DOT {
                        last += 2;
                    }
                    self.leaves_until(last + 1);
                }
                self.turn(dot as isize - 2, *self.val.add(last));
            }
            *self.m.masks.get_unchecked_mut(w) = m;
        }
        self.carry = carry;
        let mut depths = [0; 32];
        sv(depths.as_mut_ptr(), deepest);
        depths.into_iter().max().unwrap_or(0) as usize
    }
}

impl Builder<'_, '_, '_> {
    /// Whether token `t` begins a statement if one can stand there.
    pub unsafe fn begins_statement(&self, t: usize) -> bool {
        FLAGS.get(*self.role.add(t) as usize).is_some_and(|f| f & (STARTS | KEYWORD) != 0)
    }
    /// Whether that is no expression.
    pub unsafe fn has_keyword(&self, t: usize) -> bool {
        FLAGS[*self.role.add(t) as usize] & KEYWORD != 0
    }
}

/// Positions of the set bits of a byte, and their number.
static BITS: [[u8; 8]; 256] = {
    let mut t = [[0u8; 8]; 256];
    let mut i = 0;
    while i < 256 {
        let (mut m, mut j) = (i, 0);
        while m != 0 {
            t[i][j] = (m as u32).trailing_zeros() as u8;
            m &= m - 1;
            j += 1;
        }
        i += 1;
    }
    t
};

/// Writes the tokens whose bits `of` picks from `masks`; the first bit stands for token `from`. Returns one past the last entry. May write eight entries more.
#[inline(always)]
pub unsafe fn list<M>(masks: &[M], of: impl Fn(&M) -> u64, from: usize, out: *mut i32) -> *mut i32 {
    let mut p = out;
    let mut base = _mm256_set1_epi32(from as i32);
    let eight = _mm256_set1_epi32(8);
    for m in masks {
        let mut m = of(m);
        for _ in 0..8 {
            let byte = m as u8;
            m >>= 8;
            let at = _mm256_cvtepu8_epi32(_mm_loadl_epi64(BITS.as_ptr().add(byte as usize).cast()));
            _mm256_storeu_si256(p.cast(), _mm256_add_epi32(at, base));
            base = _mm256_add_epi32(base, eight);
            p = p.add(byte.count_ones() as usize);
        }
    }
    p
}
/// The same for bits that are rare.
#[inline(always)]
pub unsafe fn short_list<M>(masks: &[M], of: impl Fn(&M) -> u64, from: usize, out: *mut i32) -> *mut i32 {
    let mut p = out;
    let mut base = from;
    for m in masks {
        let mut m = of(m);
        let end = p.add(m.count_ones() as usize);
        loop {
            for j in 0..4 {
                // Volatile keeps the four stores scalar.
                p.add(j).write_volatile((base + m.trailing_zeros() as usize) as i32);
                m &= m.wrapping_sub(1);
            }
            p = p.add(4);
            if likely(p >= end) {
                break;
            }
        }
        p = end;
        base += 64;
    }
    p
}
