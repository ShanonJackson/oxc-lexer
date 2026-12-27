//! Which tokens take part in which pass, 64 of them at a time.
//!
//! A role says nearly everything; tables of 160 entries, which ten shuffles look up, turn 32 of them into flags at once. What closers have to do is known only
//! when the right sides are done, so there are two such looks at a block, one in front of them and one behind.
use super::builder::*;
use crate::nodes::{NONE_EXPRESSION, expression};
use crate::uniform::lanes::look;
use ast_common::kinds as k;
use ast_common::leaves::id;
use ast_common::raw::Val;
use joined::roles::*;
use joined::simd::*;

/// 64 tokens.
#[derive(Clone, Copy, Default)]
pub struct Masks {
    /// Brackets with a list in them.
    pub lists: u64,
    /// Operators and all others that have to wait for their turn from right to left.
    pub operators: u64,
    /// Those that do not.
    pub others: u64,
    /// Have a left side.
    pub lefts: u64,
    /// Commas and closers behind the elements of a list.
    pub elements: u64,
    pub closers: u64,
    /// Commas of sequences.
    pub sequences: u64,
    /// The last token of a statement or member.
    pub items: u64,
    /// Those and all others that say something about statements.
    pub statements: u64,
}

// Flags for the first look.
const LISTS: u8 = 0x80;
const OPERATORS: u8 = 0x40;
const OTHERS: u8 = 0x20;
const LEFT: u8 = 0x10;
/// Behind it the leaf pass has built the members `.a.b`.
const ROOT: u8 = 0x08;

// Flags for the second one, which later passes read.
/// Behind it there is no element: a comma or the opener of a list.
pub const NO_ELEMENT: u8 = 0x80;
const COMMA: u8 = 0x40;
/// The next statement belongs to this one.
pub const CONTAINS: u8 = 0x20;
pub const SEMICOLON: u8 = 0x10;
/// No statement ends with it, though a closer may follow.
const NO_END: u8 = 0x08;
/// It has the level of a semicolon, and no semicolon is missing in front of it.
const NOT_FIRST: u8 = 0x04;
const SEQUENCE: u8 = 0x02;
const EMPTY_STATEMENT: u8 = 0x01;

static FIRST: [u8; 160] = {
    let mut t = [0; 160];
    macro_rules! all { ($flags:expr => $($r:ident)+) => { $(t[$r as usize] |= $flags;)+ }; }
    all!(LISTS => CALL ARRAY OBJECT BLOCK ARRAY_BIND OBJECT_BIND ARRAY_TGT OBJECT_TGT);
    all!(OPERATORS => BIN ASSIGN PROP_COLON INDEX GROUP UNARY AWAIT RETURN THROW POSTFIX DEFAULT REST COND_Q SEQ YIELD PREFIX NEW META IMPORT_CALL SPREAD
        TPL_HEAD TAGGED TAG_HEAD QDOT ARROW_PARAMS ARROW CLASS_EXPR);
    all!(OTHERS => FN_DECL FN_EXPR VAR IF SHORT SHORT_BIND COMPUTED FOR WHILE WITH DO DO_WHILE SWITCH CASE DEFAULT_CASE LABEL_COLON BREAK CONTINUE DEBUGGER
        EMPTY TRY IMPORT EXPORT CLASS_DECL STATIC_BLOCK);
    all!(LEFT => BIN ASSIGN PROP_COLON INDEX POSTFIX DEFAULT CALL COND_Q TAGGED TAG_HEAD QDOT);
    all!(ROOT => REF LIT THIS SUPER);
    t
};
static SECOND: [u8; 160] = {
    let mut t = [0; 160];
    macro_rules! all { ($flags:expr => $($r:ident)+) => { $(t[$r as usize] |= $flags;)+ }; }
    all!(NO_ELEMENT => SEP CALL NEWARGS ARRAY OBJECT ARRAY_BIND OBJECT_BIND ARRAY_TGT OBJECT_TGT PARAMS ARROW_PARAMS IMPORT_SPECS EXPORT_SPECS ATTRS);
    all!(COMMA => SEP);
    all!(CONTAINS => IF ELSE FOR WHILE WITH DO LABEL_COLON CASE DEFAULT_CASE);
    all!(SEMICOLON => SEMI);
    all!(NO_END => BLOCK FNBODY STATIC_BLOCK CLASS_BODY SWITCH_BODY CASE_COLON HASHBANG DIRECTIVE IGNORED);
    all!(NOT_FIRST => SEMI EMPTY FOR_SEMI FOR_IN FOR_OF TPL_MID HASHBANG IGNORED);
    all!(SEQUENCE => SEQ);
    all!(EMPTY_STATEMENT => EMPTY);
    t
};

/// What the first look at one word leaves for the next one: whether its last token is a root, a dot, a part of a chain or `new` in `new.target`.
#[derive(Clone, Copy, Default)]
pub struct Chain {
    root: bool,
    dot: bool,
    run: bool,
    meta: bool,
}

impl Builder<'_, '_, '_> {
    /// The tokens of the block that make a node or wait for something.
    #[inline(never)]
    pub unsafe fn look_ahead(&mut self) {
        let from = self.from;
        let words = (self.to - from).div_ceil(64);
        let masks = self.m.masks.as_mut_ptr();
        let mut s = self.chain;
        for w in 0..words {
            let (mut lists, mut operators, mut others, mut lefts) = (0, 0, 0, 0);
            let (mut roots, mut dots, mut names, mut metas, mut keys, mut odd) = (0, 0, 0, 0, 0, 0);
            for j in 0..2 {
                let at = from + 64 * w + 32 * j;
                let r = ld(self.role.add(at));
                let flags = look(&FIRST, r);
                let is = |x: u8| eq(r, b(x));
                let bits = |v: V| (mask(v) as u64) << (32 * j);
                lists |= bits(flags);
                operators |= bits(up::<1>(flags));
                others |= bits(up::<2>(flags));
                lefts |= bits(up::<3>(flags));
                roots |= bits(up::<4>(flags));
                dots |= bits(is(DOT));
                names |= bits(is(NAME));
                metas |= bits(is(META));
                // The name of a property gets its node from the colon behind it; those of methods and fields have none.
                keys |= bits(andnot(eq(ld(self.role.add(at + 1)), b(PROP_COLON)), is(KEY)));
                // `return;`, `#a in b`
                let bare = and(is(RETURN), eq(ld(self.span.add(at)), b(1)));
                odd |= bits(or(bare, and(is(BIN), eq(ld(self.kinds.add(at)), b(k::KwIn)))));
            }
            // Chains: dots and names in turn behind a root. An addition runs through all ones behind the first.
            let links = dots | names & (dots << 1 | s.dot as u64);
            let first = (roots << 1 | s.root as u64) & dots;
            let (x, c1) = links.overflowing_add(first);
            let (x, c2) = x.overflowing_add(s.run as u64);
            let run = (x ^ links) & links;
            // The dot in `new.target` and `import.meta` has no member behind it.
            let special = metas << 1 | s.meta as u64;
            s = Chain { root: roots >> 63 != 0, dot: dots >> 63 != 0, run: c1 | c2, meta: metas >> 63 != 0 };
            // The leaf pass did not know the objects of the other dots.
            let dots = dots & !run & !special;
            (*masks.add(w)).lists = lists;
            (*masks.add(w)).operators = operators;
            (*masks.add(w)).others = others | keys | dots;
            (*masks.add(w)).lefts = lefts | dots;
            while unlikely(odd != 0) {
                self.odd(from + 64 * w + odd.trailing_zeros() as usize);
                odd &= odd - 1;
            }
        }
        self.chain = s;
    }
    #[inline(always)]
    unsafe fn odd(&mut self, t: usize) {
        if self.is(t, RETURN) {
            self.set(t, Val(NONE_EXPRESSION as u64));
        } else if self.is(t - 1, NAME) && (t < 2 || !matches!(self.role(t - 2), DOT | QDOT)) {
            *self.role.add(t) = PRIVATE_IN;
            (*self.m.masks.as_mut_ptr().add((t - self.from) / 64)).lefts &= !(1 << ((t - self.from) % 64));
        }
    }

    /// What ends in this block, once all closers know their nodes: elements, lists, statements.
    #[inline(never)]
    pub unsafe fn look_back(&mut self) {
        let from = self.from;
        let words = (self.to - from).div_ceil(64);
        let masks = self.m.masks.as_mut_ptr();
        // In front of a closer, and where a semicolon is missing, a statement ends with the token before. So each word waits for the next one.
        let (mut fronts, mut others) = (0, 0);
        let mut empty = (*self.flags.wrapping_add(from).sub(1) & NO_ELEMENT != 0) as u64;
        let mut deepest = zero();
        for w in 0..words {
            let (mut commas, mut contains, mut semicolons, mut no_end, mut sequences, mut no_element) = (0, 0, 0, 0, 0, 0);
            let (mut lists, mut blocks, mut items, mut taken, mut front) = (0, 0, 0, 0, 0);
            for j in 0..2 {
                let at = from + 64 * w + 32 * j;
                let bits = |v: V| (mask(v) as u64) << (32 * j);
                let f = look(&SECOND, ld(self.role.add(at)));
                sv(self.flags.wrapping_add(at), f);
                no_element |= bits(f);
                commas |= bits(up::<1>(f));
                contains |= bits(up::<2>(f));
                semicolons |= bits(or(up::<3>(f), up::<7>(f)));
                no_end |= bits(up::<4>(f));
                sequences |= bits(up::<6>(f));
                let c = ld(self.closes.wrapping_add(at));
                lists |= bits(up::<7>(c));
                blocks |= bits(up::<6>(c));
                items |= bits(up::<4>(c));
                taken |= bits(up::<3>(c));
                let ends_statement = eq(and(ld(self.key.add(at)), b(15)), b(1));
                front |= bits(or(up::<5>(c), andnot(up::<5>(f), ends_statement)));
                deepest = max(deepest, ld(self.depth.add(at)));
            }
            if w != 0 {
                (*masks.add(w - 1)).ends(fronts >> 1 | front << 63, others);
            }
            (fronts, others) = (front, no_end | taken);
            let statements = contains | blocks | items;
            let m = &mut *masks.add(w);
            (m.elements, m.closers, m.sequences) = (commas | lists, lists, sequences);
            (m.items, m.statements) = (semicolons | items, statements);
            let mut holes = commas & (no_element << 1 | empty);
            empty = no_element >> 63;
            while unlikely(holes != 0) {
                self.hole(from + 64 * w + holes.trailing_zeros() as usize);
                holes &= holes - 1;
            }
        }
        let next = from + 64 * words;
        let front = *self.closes.wrapping_add(next) & NO_SEMICOLON != 0 || self.level(next) == 1 && SECOND[self.role(next) as usize] & NOT_FIRST == 0;
        (*masks.add(words - 1)).ends(fronts >> 1 | (front as u64) << 63, others);
        let mut depths = [0; 32];
        sv(depths.as_mut_ptr(), deepest);
        self.deepest = self.deepest.max(depths.into_iter().max().unwrap_or(0) as usize);
    }
    /// Nothing in front of the comma `t` of an array.
    #[cold]
    unsafe fn hole(&mut self, t: usize) {
        let node = self.node(16);
        self.head(node, t, self.to(t), id(t, 2), 0);
        self.set(t.wrapping_sub(1), Val::new(expression::ELISION, node));
        *self.flags.wrapping_add(t).sub(1) &= !NO_ELEMENT;
    }
}
impl Masks {
    /// Adds the tokens in front of which something ends, except for `others`, with which no statement does.
    #[inline(always)]
    fn ends(&mut self, last: u64, others: u64) {
        self.items = (self.items | last) & !others;
        self.statements |= self.items;
    }
}
