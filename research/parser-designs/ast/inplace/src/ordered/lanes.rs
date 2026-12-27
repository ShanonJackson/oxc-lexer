//! What the builder wants to know about every token and the automaton does not say: which tokens have a handler, where statements begin that are expressions,
//! and how far to the right an open place reaches.
//!
//! All of it follows from the roles by tables of 160 entries that ten shuffles look up for 32 tokens at a time.
use super::builder::{BEFORE, Builder};
use super::statements::mark_directives;
use ast_common::kinds as k;
use joined::read::RIGHT;
use joined::roles::*;
use joined::simd::*;

/// `t[x]` for `x` less than 160.
#[inline(always)]
unsafe fn look(t: &[u8; 160], x: V) -> V {
    let p = t.as_ptr();
    let lo = and(x, b(15));
    let (b4, b5, b6) = (up::<3>(x), up::<2>(x), up::<1>(x));
    macro_rules! r { ($i:expr) => { shuf(row(p.add($i * 16)), lo) }; }
    let a = sel(sel(r!(0), r!(1), b4), sel(r!(2), r!(3), b4), b5);
    let c = sel(sel(r!(4), r!(5), b4), sel(r!(6), r!(7), b4), b5);
    sel(sel(a, c, b6), sel(r!(8), r!(9), b4), x)
}

// Bits of a role. The lowest five are its bound, 15 if nothing on its right belongs to it.
/// Can be the first token of a statement that is an expression.
const STARTS: u8 = 0x20;
/// A statement may follow.
const FRONT: u8 = 0x40;
/// Has a handler.
const HANDLED: u8 = 0x80;
/// The limit of a token at depth 0 that has nothing open on its right.
pub const NO_RIGHT: u8 = 16;

static ABOUT: [u8; 160] = {
    let mut t = [15; 160];
    // Brackets
    let mut i = CALL as usize;
    while i <= ATTRS as usize {
        t[i] = 0;
        i += 1;
    }
    macro_rules! all { ($($r:ident)+ => $f:expr) => { $(t[$r as usize] = $f(t[$r as usize]);)+ }; }
    macro_rules! right { ($($r:ident)+) => { $(t[$r as usize] = RIGHT[$r as usize];)+ }; }
    t[COND_Q as usize] = 0;
    t[CASE as usize] = 0;
    right!(ASSIGN INIT DEFAULT FIELD ARROW COND_C YIELD YIELD_STAR SPREAD REST SEP DSEP SEQ PROP_COLON SEMI EMPTY FOR_SEMI TPL_MID VAR RETURN THROW
        EXPORT_DEFAULT FOR_IN FOR_OF LABEL_COLON CASE_COLON UNARY AWAIT PREFIX NEW EXTENDS QDOT);
    const fn starts(x: u8) -> u8 { x | STARTS }
    const fn front(x: u8) -> u8 { x | FRONT }
    const fn handled(x: u8) -> u8 { x | HANDLED }
    all!(REF LIT THIS SUPER TPL_HEAD GROUP ARRAY ARRAY_TGT UNARY PREFIX AWAIT YIELD NEW META IMPORT_CALL ARROW_PARAMS BIND ASYNC NAME => starts);
    all!(SEMI EMPTY BLOCK FNBODY STATIC_BLOCK CASE_COLON LABEL_COLON ELSE DO CLOSE HASHBANG => front);
    all!(CASE TPL_MID ASSIGN ARROW COND_Q BIN UNARY AWAIT NEW ELSE EXPORT DO VAR RETURN THROW BREAK CONTINUE DEBUGGER IF FOR WHILE YIELD IMPORT WITH TRY CATCH
        FINALLY SWITCH SPREAD EXTENDS POSTFIX QDOT LABEL KEY SHORT SHORT_BIND TAGGED PREFIX SEP DSEP SEQ FOR_SEMI EMPTY PROP_COLON COND_C REST INIT DEFAULT
        FIELD META IMPORT_CALL FOR_IN FOR_OF DO_WHILE DEFAULT_CASE CALL NEWARGS INDEX GROUP ARRAY OBJECT ARRAY_BIND OBJECT_BIND ARRAY_TGT OBJECT_TGT TPL_HEAD
        TAG_HEAD COMPUTED PARAMS ARROW_PARAMS BLOCK FNBODY CLASS_BODY SWITCH_BODY STATIC_BLOCK FN_DECL FN_EXPR CLASS_DECL CLASS_EXPR => handled);
    t
};
const _: () = assert!(CLASS_EXPR < 160);

/// Masks of 64 tokens.
#[derive(Clone, Copy, Default)]
pub struct Masks {
    /// Tokens with a handler, without the dots of chains that the leaf pass has built.
    pub handled: u64,
    /// The tokens in front of statements that are expressions.
    pub starts: u64,
}
/// What one block leaves for the next one: whether its last token is a root, a dot or a part of a chain.
#[derive(Clone, Copy, Default)]
pub struct Carry {
    root: bool,
    dot: bool,
    run: bool,
}
/// Whether the program begins with a statement that is an expression.
pub unsafe fn starts_at_once(role: *const u8) -> bool {
    let r = *role;
    r < 160 && ABOUT[r as usize] & STARTS != 0 && (r != ASYNC || matches!(*role.add(1), ARROW_PARAMS | BIND))
}

/// The masks and limits of 64 tokens from `i` on. The chains of members that begin among them give their value to their first token.
///
/// # Safety
/// The lanes are readable up to 64 tokens around these, and the leaf pass has been here.
#[inline(always)]
pub unsafe fn block(w: &mut Builder, i: usize, s: &mut Carry) -> Masks {
    let (kinds, role, depth, key, limit, val) = (w.kinds, w.role, w.depth, w.key, w.limit, w.val);
    // Strings at the start of a body
    let first = |at: usize| mask(and(eq(ld(role.add(at)), b(FNBODY)), eq(ld(kinds.add(at + 1)), b(k::String)))) as u64;
    let mut bodies = first(i) | first(i + 32) << 32;
    while unlikely(bodies != 0) {
        mark_directives(kinds, key, role, i + bodies.trailing_zeros() as usize + 1);
        bodies &= bodies - 1;
    }

    let mut m = Masks::default();
    let (mut roots, mut dots, mut names, mut metas) = (0u64, 0u64, 0u64, 0u64);
    for j in 0..2 {
        let at = i + 32 * j;
        let r = ld(role.add(at));
        let about = look(&ABOUT, r);
        let level = and(ld(key.add(at)), b(15));
        // For an operator between two operands it is its own level, except for `**`, which goes on to the right.
        let bound = sel(and(about, b(15)), min(level, b(13)), eq(r, b(BIN)));
        // Whether the next token begins a statement that is an expression: this one ends another, or a line does. Only the highest bits count.
        let next = ld(role.add(at + 1));
        let next_level = and(ld(key.add(at + 1)), b(15));
        let fresh = or(up::<1>(about), eq(next_level, b(1)));
        // `async` in front of a function or method
        let behind = ld(role.add(at + 2));
        let other = andnot(or(eq(behind, b(ARROW_PARAMS)), eq(behind, b(BIND))), eq(next, b(ASYNC)));
        let starts = gt(zero(), andnot(other, and(up::<2>(look(&ABOUT, next)), fresh)));
        let bound = sel(bound, b(1), starts);
        sv(limit.add(at), add(and(up::<4>(ld(depth.add(at))), b(0xF0)), add(bound, b(1))));
        let shift = 32 * j;
        m.starts |= (mask(starts) as u64) << shift;
        m.handled |= (mask(about) as u64) << shift;
        let is = |x: u8| (mask(eq(r, b(x))) as u64) << shift;
        roots |= is(REF) | is(LIT) | is(THIS) | is(SUPER);
        dots |= is(DOT);
        names |= is(NAME);
        metas |= is(META);
    }

    // Chains: dots and names in turn behind a root. An addition runs through all ones behind the first.
    let links = dots | names & (dots << 1 | s.dot as u64);
    let first = (roots << 1 | s.root as u64) & dots;
    let (x, c1) = links.overflowing_add(first);
    let (x, c2) = x.overflowing_add(s.run as u64);
    let run = (x ^ links) & links;
    *s = Carry { root: roots >> 63 != 0, dot: dots >> 63 != 0, run: c1 | c2 };
    // The dot in `new.target` and `import.meta` has no handler either.
    let special = metas << 1 | (i > 0 && *role.add(i.wrapping_sub(1)) == META) as u64;
    m.handled |= dots & !run & !special;
    let mut f = first;
    while f != 0 {
        let from = f.trailing_zeros() as usize;
        f &= f - 1;
        let len = (!(run >> from)).trailing_zeros() as usize;
        let mut last = i + from + len - 1;
        if unlikely(from + len == 64) {
            last += (*role.add(last) == DOT) as usize;
            while *role.add(last + 1) == DOT {
                last += 2;
            }
            w.leaves_until(last + 1);
        }
        *val.offset((i + from) as isize - 1) = *val.add(last);
    }
    m
}
const _: () = assert!(BEFORE >= 64);
