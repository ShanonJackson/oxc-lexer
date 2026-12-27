//! From right to left: every token that opens something makes its node and takes the value on its right.
//!
//! `val[k]` is the value whose last token is `k`. The automaton says where the right side of a token ends, so the value is that of the token in front of this
//! end, and the new node becomes the value of its own last token. Going from right to left, everything inside of the right side is done by then, and of all
//! nodes with the same last token the outermost one comes last, which is the one that whatever stands behind it wants. So no token has to look for its
//! operands: there is no stack, no precedence, and the frequent roles differ only in a few numbers, which a table holds.
//!
//! Only operators need this order. The value of a bracket ends with its closer, and nothing else does that; and nobody asks for the values of statements
//! before the last pass. So those have loops of their own in front of the operators and behind them, and what the processor has to guess is not what kind of
//! node comes next, but only where such a loop ends.
//!
//! A right side that ends behind the block waits, and is settled when the block with its end comes.
use super::builder::*;
use crate::nodes::*;
use crate::uniform::lanes::{list, short_list};
use ast_common::leaves::id;
use ast_common::raw::Val;
use joined::roles::*;
use joined::simd::{_MM_HINT_T0, _mm_prefetch, likely, unlikely};

/// How the node of a role looks.
#[derive(Clone, Copy)]
#[repr(C)]
struct Shape {
    /// The value without the address: the tag of the node, and whether it is a statement.
    value: u64,
    /// 0: the role has a handler of its own.
    size: u8,
    /// Where the value on the right goes, or the list in the brackets.
    field: u8,
    /// 1 if the node ends in front of the token that ends its right side, 0 for brackets, which end with their closer.
    back: u8,
    /// What the closer has to do.
    closes: u8,
    /// Where the `NUMBERS` that say what the operator is begin.
    numbers: u16,
}
static SHAPES: [Shape; 256] = {
    let mut t = [Shape { value: 0, size: 0, field: 0, back: 0, closes: 0, numbers: 0 }; 256];
    macro_rules! all { ($($r:ident $size:literal $field:literal $back:literal $closes:expr, $value:expr, $numbers:literal;)+) => {
        $(t[$r as usize] = Shape { value: $value as u64, size: $size, field: $field, back: $back, closes: $closes, numbers: 256 * $numbers };)+
    }; }
    all! {
        BIN 48 32 1 0, 0, 1;
        ASSIGN 48 32 1 0, 0, 1;
        DEFAULT 48 32 1 0, target::BOUND_WITH_DEFAULT, 0;
        PROP_COLON 48 32 1 0, member::PROPERTY, 0;
        INDEX 48 32 0 0, expression::COMPUTED, 0;
        // Nothing stands on its right. What it takes from there goes to the place of the left side, which is written later.
        POSTFIX 32 16 1 0, expression::UPDATE, 3;
        GROUP 32 16 0 0, expression::PAREN, 0;
        UNARY 32 16 1 0, expression::UNARY, 2;
        AWAIT 32 16 1 0, expression::AWAIT, 0;
        REST 32 16 1 0, REST_ELEMENT, 0;
        RETURN 32 16 1 0, statement::RETURN as u64 | STATEMENT, 0;
        THROW 32 16 1 0, statement::THROW as u64 | STATEMENT, 0;

        CALL 64 40 0 LIST, expression::CALL, 0;
        ARRAY 40 16 0 LIST, expression::ARRAY, 0;
        OBJECT 40 16 0 LIST, expression::OBJECT, 0;
        ARRAY_BIND 48 16 0 LIST | BOUND_ARRAY, target::BOUND_ARRAY, 0;
        OBJECT_BIND 48 16 0 LIST | BOUND_OBJECT, target::BOUND_OBJECT, 0;
        ARRAY_TGT 48 16 0 LIST | TARGET_ARRAY, target::ARRAY, 0;
        OBJECT_TGT 48 16 0 LIST | TARGET_OBJECT, target::OBJECT, 0;
        BLOCK 40 16 0 STATEMENTS | NO_SEMICOLON | ITEM, statement::BLOCK as u64 | STATEMENT, 0;
    }
    t
};
/// By the kind of a token, the tag of its node, and 1,024 bytes behind it the small field for its operator: none, between two operands, in front of one,
/// behind one.
static NUMBERS: [u8; 2048] = {
    let mut t = [0; 2048];
    let mut i = 0;
    while i < 256 {
        t[256 + i] = OPERATORS[i] as u8;
        t[1024 + 256 + i] = (OPERATORS[i] >> 8) as u8;
        t[1024 + 512 + i] = PREFIXES[i] as u8;
        t[1024 + 768 + i] = PREFIXES[i] as u8;
        i += 1;
    }
    t
};

const FUNCTIONS: usize = 0;
const DOTS: usize = 1;
const VARIABLES: usize = 2;
const CONDITIONS: usize = 3;
const REST_OF_THEM: usize = 4;
/// The loop for a role that is no operator.
static LOOP: [u8; 256] = {
    let mut t = [REST_OF_THEM as u8; 256];
    t[FN_DECL as usize] = FUNCTIONS as u8;
    t[FN_EXPR as usize] = FUNCTIONS as u8;
    t[DOT as usize] = DOTS as u8;
    t[VAR as usize] = VARIABLES as u8;
    t[IF as usize] = CONDITIONS as u8;
    t
};
/// The tokens for one loop.
type Events = (*const i32, *const i32);

impl Builder<'_, '_, '_> {
    pub unsafe fn right_sides(&mut self) {
        let (from, words) = (self.from, (self.to - self.from).div_ceil(64));
        let masks = &*std::ptr::slice_from_raw_parts(self.m.masks.as_ptr(), words);
        let events = self.m.events.as_mut_ptr();
        let end = list(masks, |m| m.lists, from, events);
        self.brackets((events, end));
        let end = short_list(masks, |m| m.others, from, events);
        let others = self.sorted((events, end));
        self.dots(others[DOTS]);
        self.functions(others[FUNCTIONS]);
        let end = list(masks, |m| m.operators, from, events);
        self.operators((events, end));
        self.all_variables(others[VARIABLES]);
        self.conditions(others[CONDITIONS]);
        self.rest(others[REST_OF_THEM]);
        self.settle_waits();
    }
    /// The events by loop.
    #[inline(always)]
    unsafe fn sorted(&mut self, (mut p, end): Events) -> [Events; OTHERS] {
        let first: [*mut i32; OTHERS] = std::array::from_fn(|i| self.m.others[i].as_mut_ptr());
        let mut ends = first;
        while p < end {
            let t = *p;
            p = p.add(1);
            let to = &mut *ends.as_mut_ptr().add(LOOP[self.role(t as usize) as usize] as usize);
            **to = t;
            *to = to.add(1);
        }
        std::array::from_fn(|i| (first[i].cast_const(), ends[i].cast_const()))
    }

    /// Brackets with a list in them, which their closers will fill.
    #[inline(never)]
    unsafe fn brackets(&mut self, (mut p, end): Events) {
        let (spans, role, span, val, to) = (self.spans, self.role, self.span, self.val, self.to);
        let mut bump = self.bump;
        while p < end {
            let t = *p as usize;
            p = p.add(1);
            let shape = &*SHAPES.as_ptr().add(*role.add(t) as usize);
            let near = *span.add(t) as usize;
            // The other lookup is cheaper than to guess.
            let c = std::hint::select_unpredictable(near != 0, t + near, self.far_closer(t));
            // What stands around the bracket often ends behind it, too.
            _mm_prefetch::<_MM_HINT_T0>(self.key.add(c + 1).cast());
            let node = bump;
            soon(node);
            bump = node.add(shape.size as usize);
            let field = node.add(shape.field as usize);
            node.cast::<u64>().write(*spans.add(2 * t) as u64 | (*spans.add(2 * c + 1) as u64) << 32);
            node.cast::<u64>().add(1).write(id(t, 2) as u64);
            // No type arguments
            node.cast::<u64>().add(4).write(0);
            *self.ends(t) = node;
            let v = Val(Val::new(0, node).0 | shape.value);
            if unlikely(c > to) {
                self.m.fresh.push(Wait { e: c as u32, how: How::Ignore, back: 0, closes: shape.closes, marks: 0, to: field, v });
                continue;
            }
            *val.wrapping_add(c) = v;
            *self.ends(c) = field;
            *self.closes.wrapping_add(c) = shape.closes;
        }
        debug_assert!(bump <= self.room);
        self.bump = bump;
    }
    /// Members whose object is no name: the leaf pass has made them.
    #[inline(always)]
    unsafe fn dots(&mut self, (mut p, end): Events) {
        while p < end {
            let t = *p as usize;
            p = p.add(1);
            *self.ends(t) = self.value(t + 1).node();
        }
    }
    #[inline(never)]
    unsafe fn functions(&mut self, (first, mut p): Events) {
        while p > first {
            p = p.sub(1);
            self.function(*p as usize, self.is(*p as usize, FN_DECL));
        }
    }

    #[inline(never)]
    unsafe fn operators(&mut self, (first, mut p): Events) {
        let (kinds, spans, role, span, to) = (self.kinds, self.spans, self.role, self.span, self.to);
        let (mut bump, mut val) = (self.bump, self.val);
        while p > first {
            p = p.sub(1);
            let t = *p as usize;
            let shape = &*SHAPES.as_ptr().add(*role.add(t) as usize);
            let size = shape.size as usize;
            if unlikely(size == 0) {
                self.bump = bump;
                self.handle(t, *role.add(t));
                (bump, val) = (self.bump, self.val);
                continue;
            }
            let near = *span.add(t) as usize;
            let e = if likely(near != 0) { t + near } else { self.far(t) };
            let last = e - shape.back as usize;
            let node = bump;
            soon(node);
            bump = node.add(size);
            let field = node.add(shape.field as usize);
            let number = NUMBERS.as_ptr().add(shape.numbers as usize + *kinds.add(t) as usize);
            // The start is that of the left side, if there is one.
            node.cast::<u64>().write(*spans.add(2 * t) as u64 | (*spans.add(2 * last + 1) as u64) << 32);
            node.cast::<u64>().add(1).write(id(t, 2) as u64 | (*number.add(1024) as u64) << 32);
            *self.ends(t) = node;
            let v = Val(Val::new(0, node).0 | shape.value | *number as u64);
            if unlikely(e > to) {
                self.m.fresh.push(Wait { e: e as u32, how: How::Plain, back: shape.back, closes: 0, marks: 0, to: field, v });
                continue;
            }
            (*val.wrapping_add(e - 1)).write(field);
            *val.wrapping_add(last) = v;
        }
        debug_assert!(bump <= self.room);
        self.bump = bump;
    }
    #[cold]
    #[inline(never)]
    unsafe fn far(&mut self, t: usize) -> usize {
        if self.role(t) >= CALL { self.ast.far.closer(t) } else { self.far_end(t) }
    }

    #[inline(never)]
    unsafe fn all_variables(&mut self, (first, mut p): Events) {
        while p > first {
            p = p.sub(1);
            self.variables(*p as usize);
        }
    }
    #[inline(never)]
    unsafe fn conditions(&mut self, (first, mut p): Events) {
        while p > first {
            p = p.sub(1);
            self.conditional_statement(*p as usize);
        }
    }
    #[inline(never)]
    unsafe fn rest(&mut self, (first, mut p): Events) {
        while p > first {
            p = p.sub(1);
            self.handle_other(*p as usize, self.role(*p as usize));
        }
    }

    /// What ends in this block and began in an earlier one, and what waits for a later one now. The last one that waits ends first; if several end together,
    /// the outer ones do so later.
    unsafe fn settle_waits(&mut self) {
        while let Some(&w) = self.m.waits.last() {
            if w.e as usize > self.to {
                break;
            }
            self.m.waits.pop();
            self.settle(w);
        }
        // The loops go from right to left, but one after the other.
        self.m.fresh.sort_by_key(|w| w.e);
        while let Some(w) = self.m.fresh.pop() {
            self.m.waits.push(w);
        }
    }

    /// From left to right: what stands in front of an operator is its left side, and where the node begins.
    #[inline(never)]
    pub unsafe fn left_sides(&mut self) {
        let (from, words) = (self.from, (self.to - self.from).div_ceil(64));
        let masks = &*std::ptr::slice_from_raw_parts(self.m.masks.as_ptr(), words);
        let events = self.m.events.as_mut_ptr();
        let end = list(masks, |m| m.lefts, from, events);
        let mut p = events;
        if unlikely(self.behind(from, QDOT)) {
            self.optional_operator(from);
        }
        let (role, val) = (self.role, self.val);
        while p < end {
            let t = *p as usize;
            p = p.add(1);
            let node = *self.ends(t);
            let v = *val.wrapping_add(t - 1);
            *node.cast::<u32>() = v.start();
            let tag = *LEFT.as_ptr().cast::<u8>().add(TABLES[*role.add(t) as usize] as usize + v.tag() as usize);
            if unlikely(tag == SPECIAL) {
                self.special_left(t, node, v);
                continue;
            }
            v.with_tag(tag).write(node.add(16));
        }
    }
    #[inline(never)]
    unsafe fn special_left(&mut self, t: usize, node: *mut u8, v: Val) {
        match self.role(t) {
            PROP_COLON if v.tag() == COMPUTED_KEY => Self::copy::<2>(v.node().add(16), node.add(16)),
            PROP_COLON => {
                *node.cast::<u32>() = self.from(t - 1);
                self.odd_key(t - 1).write(node.add(16));
            }
            QDOT if self.is(t + 1, NAME) => {
                // The member; the node around the chain takes only the start.
                let member = *self.ends(t + 1);
                *member.cast::<u32>() = v.start();
                v.write(member.add(16));
            }
            QDOT => {
                // What follows takes the value in front of it from here.
                self.set(t, v);
                if t + 1 < self.to {
                    self.optional_operator(t + 1);
                }
            }
            _ => self.target(v).write(node.add(16)),
        }
    }
    /// Token `t` stands behind `?.`
    unsafe fn optional_operator(&mut self, t: usize) {
        if matches!(self.role(t), CALL | INDEX) {
            *(*self.ends(t)).add(12) = 1;
        }
    }
}
/// Where the table for the tag of the left side begins in `LEFT`.
static TABLES: [u16; 256] = {
    let mut t = [0; 256];
    t[ASSIGN as usize] = 256 * TARGET as u16;
    t[DEFAULT as usize] = 256 * TARGET as u16;
    t[POSTFIX as usize] = 256 * TARGET as u16;
    t[PROP_COLON as usize] = 256 * KEY_NAME as u16;
    t[QDOT as usize] = 256 * CHAIN as u16;
    t
};
