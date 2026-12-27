//! The loops over the tokens of a block. Each does the same for all of its tokens, whatever they are, so that there is nothing to guess but where it ends:
//! what differs between roles stands in a table.
//!
//! 1. `nodes`: whatever has a bracket or an operator gets its node, takes the value on its left if there is one, and stands in for it from now on.
//! 2. `fill`: the values on the right of these tokens are complete now and go to their places.
//! 3. `items`: elements of lists and statements get the next place in the stream of their depth.
//! 4. `opens`: the brackets among them begin a new list, which ends the one before it at the same depth.
//! 5. `expressions`: a statement that is an expression puts its node between the place and the value.
use super::builder::*;
use super::lanes::*;
use super::lists::*;
use crate::nodes::*;
use ast_common::kinds as k;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, head, set_end};
use joined::roles::*;
use joined::simd::{likely, unlikely};

/// How the node of a role looks.
#[derive(Clone, Copy)]
#[repr(C)]
struct Shape {
    size: u8,
    /// Where the value on its right goes, or its vector.
    field: u8,
    /// 1 if it ends in front of the token that ends its right side, 0 if it ends with it.
    back: u8,
    /// Has an action of its own.
    rare: bool,
    tag: u8,
    small: u8,
    /// The table with the number of the operator: none, `OPERATORS` or `PREFIXES`.
    operator: u8,
    /// What becomes of the number of its left side: nothing, `TARGETS` or `KEYS`.
    left: u8,
}
static SHAPES: [Shape; 160] = {
    let mut t = [Shape { size: 0, field: 0, back: 0, rare: true, tag: 0, small: 0, operator: 0, left: 0 }; 160];
    macro_rules! all { ($($r:ident $size:literal $field:literal $back:literal $tag:expr, $small:literal $operator:literal $left:literal;)+) => {
        $(t[$r as usize] = Shape { size: $size, field: $field, back: $back, rare: false, tag: $tag, small: $small, operator: $operator, left: $left };)+
    }; }
    all! {
        BIN 48 32 1 0, 0 1 0;
        ASSIGN 48 32 1 0, 0 1 1;
        PROP_COLON 48 32 1 member::PROPERTY, 0 0 2;
        INDEX 48 32 0 expression::COMPUTED, 0 0 0;
        CALL 64 40 0 expression::CALL, 0 0 0;
        GROUP 32 16 0 expression::PAREN, 0 0 0;
        ARRAY 40 16 0 expression::ARRAY, 0 0 0;
        OBJECT 40 16 0 expression::OBJECT, 0 0 0;
        BLOCK 40 16 0 statement::BLOCK, 0 0 0;
        UNARY 32 16 1 expression::UNARY, 0 2 0;
        AWAIT 32 16 1 expression::AWAIT, 0 0 0;
    }
    t
};
const _: () = assert!(NO_SCOPE == 0);
/// By `Shape::operator` and kind
static NUMBERS: [[u16; 256]; 3] = {
    let mut prefixes = [0; 256];
    let mut i = 0;
    while i < 256 {
        prefixes[i] = PREFIXES[i] << 8;
        i += 1;
    }
    [[0; 256], OPERATORS, prefixes]
};
/// Marks a left side that needs more than another number.
const ODD: u8 = 0x80;
/// By `Shape::left` and number of the variant
static LEFT: [[u8; 256]; 3] = {
    let (mut same, mut targets, mut keys) = ([0; 256], TARGETS, KEYS);
    let mut i = 0;
    while i < 256 {
        same[i] = i as u8 & !ODD;
        targets[i] &= !ODD;
        if keys[i] == 0 {
            keys[i] = ODD;
        }
        i += 1;
    }
    targets[expression::PAREN as usize] = ODD | expression::PAREN;
    [same, targets, keys]
};

/// The most that a node of `nodes` takes.
pub const MOST_OF_NODE: usize = 104;

impl Builder<'_, '_, '_> {
    /// Returns whether some left sides are still wrong.
    #[inline(never)]
    pub unsafe fn nodes(&mut self, list: &[i32]) -> bool {
        let mut bump = self.bump;
        let mut odd = 0;
        for &t in list {
            let t = t as usize;
            let shape = *SHAPES.get_unchecked(*self.role.add(t) as usize);
            if unlikely(shape.rare) {
                self.bump = bump;
                self.operator(t);
                bump = self.bump;
                continue;
            }
            let p = self.left(t);
            let near = *self.span.add(t) as usize;
            let e = if likely(near != 0) { t + near } else { self.far(t, shape.back != 0) };
            let number = *NUMBERS.as_ptr().cast::<u16>().add(256 * shape.operator as usize + *self.kinds.add(t) as usize);
            let left = *self.val.offset(p + 1);
            let tag = *LEFT.as_ptr().cast::<u8>().add(256 * shape.left as usize + left.tag() as usize);
            odd |= tag;
            let start = *self.spans.offset(2 * (p + 1));
            head(bump, start, self.to(e - shape.back as usize), id(t, 2), shape.small as u32 | (number >> 8) as u32);
            left.with_tag(tag).write(bump.add(16));
            // The type arguments of a call. In other nodes something else comes there later, or it lies behind them.
            bump.add(32).cast::<u64>().write(0);
            *self.place.add(t) = bump.add(shape.field as usize);
            self.turn(p, Val::new(shape.tag | number as u8, bump));
            bump = bump.add(shape.size as usize);
        }
        debug_assert!(bump <= self.room);
        self.bump = bump;
        odd & ODD != 0
    }
    #[cold]
    #[inline(never)]
    unsafe fn far(&mut self, t: usize, right_side: bool) -> usize {
        if right_side { self.far_end(t) } else { self.ast.far.closer(t) }
    }
    /// `(a) = b`, `{ default: a }`; needs what `fill` does.
    #[cold]
    #[inline(never)]
    pub unsafe fn odd_left_sides(&mut self, list: &[i32]) {
        for &t in list {
            let t = t as usize;
            let role = *self.role.add(t);
            if role != ASSIGN && role != PROP_COLON {
                continue;
            }
            let to = (*self.place.add(t)).sub(16);
            let left = Val::read(to);
            if left.tag() & ODD != 0 {
                let left = if role == ASSIGN { self.target(left.with_tag(expression::PAREN)) } else { Val::new(member::KEY_NAME, self.word(t - 1)) };
                left.write(to);
            }
        }
    }
    #[inline(never)]
    pub unsafe fn fill(&mut self, list: &[i32]) {
        for &t in list {
            let t = t as usize;
            (*self.val.add(t + 1)).write(*self.place.add(t));
        }
    }
    /// The same for the places that handlers have given away, as far as their tokens have been reached.
    #[inline(never)]
    pub unsafe fn fill_taken(&mut self, until: usize) {
        let takes = self.m.takes.as_mut_ptr();
        let mut left = 0;
        for i in 0..self.m.takes.len() {
            let (t, to) = *takes.add(i);
            if (t as usize) < until {
                *self.place.add(t as usize) = to;
                (*self.val.add(t as usize + 1)).write(to);
            } else {
                *takes.add(left) = (t, to);
                left += 1;
            }
        }
        self.m.takes.truncate(left);
    }
    #[inline(never)]
    pub unsafe fn empties(&mut self, list: &[i32]) {
        for &t in list {
            self.empty(*self.place.add(t as usize));
        }
    }

    /// In both lists -1 stands for what is in front of the first token.
    #[inline(never)]
    pub unsafe fn items(&mut self, items: &[i32], opens: &[i32]) {
        let vectors = self.m.vectors.as_mut_ptr();
        for (i, &t) in opens.iter().enumerate() {
            *vectors.add(i) = *self.place.offset(t as isize);
        }
        let cells = self.m.lists.cells.as_mut_ptr();
        for &t in items {
            let t = t as isize;
            let s = cells.add(*self.depth.offset(t) as usize);
            let cell = (*s).next;
            (*s).next = cell.add(16);
            (*self.val.offset(t + 1)).write(cell);
            *self.place.offset(t) = cell;
        }
        for (i, &t) in opens.iter().enumerate() {
            let t = t as isize;
            self.m.lists.begin(*self.depth.offset(t) as usize & (DEPTHS - 1), *self.place.offset(t), *vectors.add(i));
        }
    }
    #[inline(never)]
    pub unsafe fn expressions(&mut self, list: &[i32]) {
        for &t in list {
            let t = t as isize;
            let s = (t + 1) as usize;
            let e = self.stop(s);
            let node = self.node(32);
            self.head(node, s, self.statement_end(e), id(s, 1), 0);
            let place = self.place.offset(t);
            Val::new(statement::EXPRESSION, node).write(*place);
            *place = node.add(16);
            (*self.val.add(s)).write(node.add(16));
        }
    }

    // ---- operators that are rare or need more ----

    #[inline(never)]
    unsafe fn operator(&mut self, t: usize) {
        let role = *self.role.add(t);
        if matches!(role, IGNORED | CHAINED_CALL | CHAINED_INDEX) {
            return;
        }
        *self.place.add(t) = self.scratch();
        match role {
            DOT => self.dot(t),
            COND_Q => self.conditional(t),
            SEQ => self.sequence(t),
            POSTFIX => self.postfix(t),
            NEWARGS => self.new_arguments(t),
            QDOT => self.optional(t),
            TAGGED | TAG_HEAD => self.tagged(t),
            CLASS_BODY => self.end_of_heritage(t),
            _ => self.private_in(t),
        }
    }
    /// `.b` behind something that is no leaf: the leaf pass has made the node but could not know the object.
    unsafe fn dot(&mut self, t: usize) {
        let p = self.left(t);
        let left = *self.val.offset(p + 1);
        let v = *self.val.add(t + 1);
        *v.node().cast::<u32>() = left.start();
        left.write(v.node().add(16));
        self.turn(p, v);
    }
    /// `a ? b : c`
    unsafe fn conditional(&mut self, t: usize) {
        let c = self.closer(t);
        let e = self.end(c);
        let p = self.left(t);
        let left = *self.val.offset(p + 1);
        let node = self.node(64);
        head(node, left.start(), self.to(e - 1), id(t, 2), 0);
        left.write(node.add(16));
        *self.place.add(t) = node.add(32);
        self.take(c, node.add(48));
        self.turn(p, Val::new(expression::CONDITIONAL, node));
    }
    /// `a, b`
    unsafe fn sequence(&mut self, t: usize) {
        let end = self.end(t) - 1;
        let d = self.around(t);
        let p = self.left(t);
        let left = *self.val.offset(p + 1);
        let mut node = left.node();
        if left.tag() != expression::SEQUENCE {
            node = self.node(40);
            head(node, left.start(), 0, id(t, 2), 0);
            self.m.lists.open::<SEQUENCES>(d, node.add(16));
            left.write(self.m.lists.cell::<SEQUENCES>(d));
            self.turn(p, Val::new(expression::SEQUENCE, node));
        }
        set_end(node, self.to(end));
        *self.place.add(t) = self.m.lists.cell::<SEQUENCES>(d);
    }
    /// `a++`
    unsafe fn postfix(&mut self, t: usize) {
        let p = self.left(t);
        let left = *self.val.offset(p + 1);
        let node = self.node(32);
        head(node, left.start(), self.to(t), id(t, 2), PREFIXES[*self.kinds.add(t) as usize] as u32 & 0xFF);
        left.with_tag(TARGETS[left.tag() as usize]).write(node.add(16));
        if unlikely(left.tag() == expression::PAREN) {
            left.write(node.add(16));
            self.assigned_to(node.add(16));
        }
        self.turn(p, Val::new(expression::UPDATE, node));
    }
    /// The arguments behind `new a`. What follows them belongs to the whole.
    unsafe fn new_arguments(&mut self, t: usize) {
        let new = self.left(t) as usize;
        let node = (*self.val.add(new)).node();
        set_end(node, self.to(self.closer(t)));
        *self.place.add(t) = node.add(40);
        *self.limit.add(new) = ((16 * self.deep(new)) as u8).wrapping_add(NO_RIGHT);
    }
    /// What follows a class does not belong to what it extends: with the body, at token `t`, everything ends that is open up to `extends`.
    unsafe fn end_of_heritage(&mut self, t: usize) {
        let class = |k: usize| matches!(*self.role.add(k), CLASS_EXPR | CLASS_DECL);
        if class(t - 1) || self.is(t - 1, BIND) && class(t - 2) {
            return;
        }
        let d = self.around(t);
        for k in (0..t).rev() {
            if self.deep(k) == d {
                *self.limit.add(k) = ((16 * d) as u8).wrapping_add(NO_RIGHT);
                if self.is(k, EXTENDS) {
                    return;
                }
            }
        }
    }
    /// `a?.b(c)?.[d]`: all of the chain at once, because its nodes begin where `a` does and not behind the token that has a place for them.
    unsafe fn optional(&mut self, t: usize) {
        let p = self.left(t);
        let e = self.end(t);
        let mut v = *self.val.offset(p + 1);
        let start = v.start();
        let chain = self.node(32);
        head(chain, start, self.to(e - 1), id(t, 2), 0);
        let mut j = t;
        while j < e {
            let optional = self.is(j, QDOT);
            if optional || self.is(j, DOT) {
                *self.role.add(j) = IGNORED;
                *self.place.add(j) = self.scratch();
                j += 1;
            }
            let c = self.over(j) - 1;
            let (tag, node);
            match *self.role.add(j) {
                CALL => {
                    (tag, node) = (expression::CALL, self.space(64));
                    node.add(32).cast::<u64>().write(0);
                    *self.role.add(j) = CHAINED_CALL;
                    *self.place.add(j) = node.add(40);
                }
                INDEX => {
                    (tag, node) = (expression::COMPUTED, self.space(48));
                    *self.role.add(j) = CHAINED_INDEX;
                    *self.place.add(j) = node.add(32);
                    self.take(j, node.add(32));
                }
                _ => {
                    self.leaves_until(j + 1);
                    let member = *self.val.add(j);
                    *member.node().cast::<u32>() = start;
                    v.write(member.node().add(16));
                    v = member;
                    j += 1;
                    continue;
                }
            }
            head(node, start, self.to(c), id(j, 2), optional as u32);
            v.write(node.add(16));
            v = Val::new(tag, node);
            j = c + 1;
        }
        let tag = if v.tag() == expression::CALL { expression::CHAIN_CALL } else { v.tag() };
        v.with_tag(tag).write(chain.add(16));
        self.turn(p, Val::new(expression::CHAIN, chain));
    }
    /// `` a`b` ``
    unsafe fn tagged(&mut self, t: usize) {
        let p = self.left(t);
        let left = *self.val.offset(p + 1);
        let node = self.node(104);
        let simple = self.is(t, TAGGED);
        head(node, left.start(), self.to(if simple { t } else { self.closer(t) }), id(t, 2), 0);
        left.write(node.add(16));
        node.add(32).cast::<u64>().write(0);
        if simple {
            Self::copy::<8>((*self.val.add(t)).node(), node.add(40));
        } else {
            self.head(node.add(40), t, self.to(self.closer(t)), id(t, 1), 0);
            self.template(t, node.add(40), *self.val.add(t));
        }
        self.turn(p, Val::new(expression::TAGGED, node));
    }
    /// `#a in b`
    unsafe fn private_in(&mut self, t: usize) {
        let e = self.end(t);
        let p = self.left(t);
        let node = self.node(64);
        self.head(node, t - 1, self.to(e - 1), id(t, 2), 0);
        Self::copy::<4>((*self.val.add(t - 1)).node(), node.add(16));
        *self.place.add(t) = node.add(48);
        self.turn(p, Val::new(expression::PRIVATE_IN, node));
    }

    // ---- keys ----

    /// The key of a property or member at token `t`.
    #[inline(always)]
    pub unsafe fn key(&mut self, t: usize) -> Val {
        let v = *self.val.add(t);
        let tag = KEYS[v.tag() as usize];
        // One comparison for both kinds of private names.
        if likely(tag != 0 && *self.kinds.add(t) | 16 != k::PrivateIdentEscaped) { v.with_tag(tag) } else { self.odd_key(t) }
    }
    /// A reserved word or a private name.
    #[cold]
    #[inline(never)]
    unsafe fn odd_key(&mut self, t: usize) -> Val {
        if matches!(*self.kinds.add(t), k::PrivateIdent | k::PrivateIdentEscaped) {
            return (*self.val.add(t)).with_tag(member::KEY_PRIVATE);
        }
        let node = self.word(t);
        Val::new(member::KEY_NAME, node)
    }
    /// The node for a reserved word as a name.
    pub unsafe fn word(&mut self, t: usize) -> *mut u8 {
        let node = self.space(32);
        self.head(node, t, self.to(t), id(t, 0), 0);
        let text = &self.input.text[self.from(t) as usize..self.to(t) as usize];
        node.add(16).cast::<oxc_str::Ident>().write(oxc_str::Ident::from(text));
        node
    }
}
