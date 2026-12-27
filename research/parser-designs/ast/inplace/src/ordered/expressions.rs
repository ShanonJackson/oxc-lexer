//! Expressions: what begins with a token of its own brings its value to the place in front of it, an operator behind an operand takes what stands in a place
//! and puts itself there.
use super::builder::*;
use super::lists::*;
use crate::nodes::*;
use ast_common::kinds as k;
use ast_common::leaves::id;
use ast_common::raw::{Val, head, set_end, vector};
use joined::lean::Nodes;
use joined::roles::*;
use joined::simd::{likely, unlikely};

/// Roles that only this crate has, for the brackets of frames.
pub const IMPORT_ARGUMENTS: u8 = 1;

impl Builder<'_, '_, '_> {
    // ---- in front of an operand ----

    /// A node of 32 bytes with one child, which begins with the token behind it.
    #[inline(always)]
    unsafe fn around_one(&mut self, t: usize, end: u32, tag: u8, small: u32) -> *mut u8 {
        let node = self.node(32);
        self.head(node, t, end, id(t, 2), small);
        self.put(t, Val::new(tag, node));
        self.take(t, node.add(16));
        node
    }
    /// `(a)`
    #[inline(always)]
    pub unsafe fn group(&mut self, t: usize) {
        let c = self.closer(t);
        self.around_one(t, self.to(c), expression::PAREN, 0);
    }
    /// `!a`, `await a`
    #[inline(always)]
    pub unsafe fn unary(&mut self, t: usize, tag: u8) {
        let e = self.end(t);
        self.around_one(t, self.to(e - 1), tag, PREFIXES[*self.kinds.add(t) as usize] as u32);
    }
    /// `++a`
    pub unsafe fn prefix(&mut self, t: usize) {
        let e = self.end(t);
        let node = self.around_one(t, self.to(e - 1), expression::UPDATE, PREFIXES[*self.kinds.add(t) as usize] as u32);
        self.later(Late::Target, node.add(16));
    }
    /// `...a` in a list
    pub unsafe fn spread(&mut self, t: usize) {
        let e = self.end(t);
        let tag = if self.frame(self.around(t)).role == OBJECT { member::SPREAD } else { expression::SPREAD };
        self.around_one(t, self.to(e - 1), tag, 0);
    }
    /// `yield`, `yield a`, `yield* a`
    pub unsafe fn yields(&mut self, t: usize) {
        let star = self.is(t + 1, YIELD_STAR);
        let from = t + star as usize;
        let e = self.end(from);
        let node = self.node(32);
        self.head(node, t, self.to(e - 1), id(t, 2), star as u32);
        self.put(t, Val::new(expression::YIELD, node));
        if e == t + 1 {
            Val(NONE_EXPRESSION as u64).write(node.add(16));
        } else {
            self.take(from, node.add(16));
        }
    }
    pub unsafe fn new_expression(&mut self, t: usize) {
        let e = self.end(t);
        let node = self.node(64);
        self.head(node, t, self.to(e - 1), id(t, 2), 0);
        node.add(32).cast::<u64>().write(0);
        self.empty(node.add(40));
        self.put(t, Val::new(expression::NEW, node));
        self.take(t, node.add(16));
    }
    /// The arguments behind `new a`. What follows them belongs to the whole.
    pub unsafe fn new_arguments(&mut self, t: usize) {
        let new = self.left(t);
        let node = (*self.place.add(new)).sub(16);
        set_end(node, self.to(self.closer(t)));
        self.arguments(t, NEWARGS, node.add(40));
        *self.place.add(new) = *self.place.offset(new as isize - 1);
    }
    /// `new.target`, `import.meta`: three tokens
    pub unsafe fn meta(&mut self, t: usize) {
        let node = self.node(16);
        self.head(node, t, self.to(t + 2), id(t, 2), 0);
        let tag = if *self.kinds.add(t) == k::KwNew { expression::NEW_TARGET } else { expression::IMPORT_META };
        self.put(t, Val::new(tag, node));
    }
    /// `import(a, b)`
    pub unsafe fn import_call(&mut self, t: usize) {
        let node = self.node(48);
        self.head(node, t, self.to(self.closer(t + 1)), id(t, 2), NO_PHASE as u32);
        Val(NONE_EXPRESSION as u64).write(node.add(32));
        self.put(t, Val::new(expression::IMPORT, node));
        self.take(t + 1, node.add(16));
        let f = self.frame(self.deep(t + 1));
        (f.role, f.owner) = (IMPORT_ARGUMENTS, node);
    }

    // ---- lists of values ----

    /// Begins the arguments of a call, whose vector lies at `to`.
    #[inline(always)]
    unsafe fn arguments(&mut self, t: usize, role: u8, to: *mut u8) {
        let d = self.deep(t);
        self.frame(d).role = role;
        self.m.lists.open::<VALUES>(d, to);
        if !self.is(t + 1, CLOSE) {
            self.item(t);
        }
    }
    /// The element behind token `t`, a bracket or comma.
    #[inline(always)]
    pub unsafe fn item(&mut self, t: usize) {
        let cell = self.m.lists.cell::<VALUES>(self.deep(t));
        self.take(t, cell);
    }
    /// The same in an array, where it may be missing.
    #[inline(always)]
    pub unsafe fn element(&mut self, t: usize) {
        match *self.role.add(t + 1) {
            CLOSE => {}
            SEP => {
                let cell = self.m.lists.cell::<VALUES>(self.deep(t));
                let node = self.node(16);
                self.head(node, t + 1, self.to(t + 1), id(t + 1, 2), 0);
                Val::new(expression::ELISION, node).write(cell);
            }
            _ => self.item(t),
        }
    }
    /// `[a, b]`, `{ a, b }`
    #[inline(always)]
    pub unsafe fn literal(&mut self, t: usize, role: u8, tag: u8) {
        let c = self.closer(t);
        let node = self.node(40);
        self.head(node, t, self.to(c), id(t, 2), 0);
        self.put(t, Val::new(tag, node));
        let d = self.deep(t);
        self.frame(d).role = role;
        self.m.lists.open::<VALUES>(d, node.add(16));
        if role == ARRAY {
            self.element(t);
        } else if c != t + 1 {
            self.item(t);
        }
    }
    /// The parts of a template, whose literal lies at `node`; `first` is the one in front.
    unsafe fn template(&mut self, t: usize, node: *mut u8, first: Val) {
        let c = self.closer(t);
        self.leaves_until(c + 1);
        let d = self.deep(t) as u8;
        let mut count = 1;
        let mut j = self.ast.find(t + 1, d, 1);
        while j != c {
            count += 1;
            j = self.end(j);
        }
        let quasis = self.space((48 + 16) * count + 48);
        let values = quasis.add(48 * (count + 1));
        vector(node.add(16), quasis, count + 1, self.arena);
        vector(node.add(40), values, count, self.arena);
        Self::copy::<6>(first.node(), quasis);
        *self.place.add(t) = values;
        let mut j = self.ast.find(t + 1, d, 1);
        for i in 1..count {
            Self::copy::<6>((*self.val.add(j)).node(), quasis.add(48 * i));
            *self.place.add(j) = values.add(16 * i);
            j = self.end(j);
        }
        Self::copy::<6>((*self.val.add(c)).node(), quasis.add(48 * count));
        self.place_is_known(t);
    }
    pub unsafe fn template_literal(&mut self, t: usize) {
        let node = self.node(64);
        self.head(node, t, self.to(self.closer(t)), id(t, 2), 0);
        let first = *self.val.add(t);
        self.put(t, Val::new(expression::TEMPLATE, node));
        self.template(t, node, first);
    }

    // ---- behind an operand ----

    /// `a + b`, `a && b`, `a = b`: moves what stands in the place on the left.
    #[inline(always)]
    pub unsafe fn binary(&mut self, t: usize) {
        if unlikely(*self.kinds.add(t) == k::KwIn && self.is(t - 1, NAME)) && self.private_in(t) {
            return;
        }
        let e = self.end(t);
        let operator = OPERATORS[*self.kinds.add(t) as usize] as u32;
        let place = self.left_place(t);
        let node = self.node(48);
        let left = place.cast::<[u64; 2]>().read();
        head(node, *(left[1] as *const u32), self.to(e - 1), id(t, 2), operator >> 8);
        node.add(16).cast::<[u64; 2]>().write(left);
        Val::new(operator as u8, node).write(place);
        self.take(t, node.add(32));
    }
    /// `#a in b`
    #[cold]
    unsafe fn private_in(&mut self, t: usize) -> bool {
        if t > 1 && matches!(*self.role.add(t - 2), DOT | QDOT) {
            return false;
        }
        let e = self.end(t);
        let place = self.left_place(t);
        let node = self.node(64);
        self.head(node, t - 1, self.to(e - 1), id(t, 2), 0);
        Self::copy::<4>((*self.val.add(t - 1)).node(), node.add(16));
        Val::new(expression::PRIVATE_IN, node).write(place);
        self.take(t, node.add(48));
        true
    }
    #[inline(always)]
    pub unsafe fn assignment(&mut self, t: usize) {
        let e = self.end(t);
        let operator = OPERATORS[*self.kinds.add(t) as usize] as u32;
        let place = self.left_place(t);
        let node = self.node(48);
        let left = Val::read(place);
        head(node, left.start(), self.to(e - 1), id(t, 2), operator >> 8);
        self.target(left).write(node.add(16));
        Val::new(expression::ASSIGNMENT, node).write(place);
        self.take(t, node.add(32));
    }
    /// `a++`
    pub unsafe fn postfix(&mut self, t: usize) {
        let place = self.left_place(t);
        let node = self.node(32);
        let left = Val::read(place);
        head(node, left.start(), self.to(t), id(t, 2), PREFIXES[*self.kinds.add(t) as usize] as u32 & 0xFF);
        self.target(left).write(node.add(16));
        Val::new(expression::UPDATE, node).write(place);
    }
    /// `a ? b : c`
    #[inline(always)]
    pub unsafe fn conditional(&mut self, t: usize) {
        let c = self.closer(t);
        let e = self.end(c);
        let place = self.left_place(t);
        let node = self.node(64);
        let left = Val::read(place);
        head(node, left.start(), self.to(e - 1), id(t, 2), 0);
        left.write(node.add(16));
        Val::new(expression::CONDITIONAL, node).write(place);
        self.take(t, node.add(32));
        *self.place.add(c) = node.add(48);
    }
    /// `a, b`
    #[inline(always)]
    pub unsafe fn sequence(&mut self, t: usize) {
        let end = self.end(t) - 1;
        let d = self.around(t);
        let place = self.left_place(t);
        let left = Val::read(place);
        let mut node = left.node();
        if left.tag() != expression::SEQUENCE {
            node = self.node(40);
            head(node, left.start(), 0, id(t, 2), 0);
            Val::new(expression::SEQUENCE, node).write(place);
            self.m.lists.open::<SEQUENCES>(d, node.add(16));
            left.write(self.m.lists.cell::<SEQUENCES>(d));
        }
        set_end(node, self.to(end));
        let cell = self.m.lists.cell::<SEQUENCES>(d);
        self.take(t, cell);
    }
    /// `a(b)`
    #[inline(always)]
    pub unsafe fn call(&mut self, t: usize) {
        if unlikely(self.is(t - 1, IMPORT_CALL)) {
            return;
        }
        let c = self.closer(t);
        let place = self.left_place(t);
        let node = self.node(64);
        let left = Val::read(place);
        head(node, left.start(), self.to(c), id(t, 2), self.is(t - 1, QDOT) as u32);
        left.write(node.add(16));
        node.add(32).cast::<u64>().write(0);
        Val::new(expression::CALL, node).write(place);
        self.arguments(t, CALL, node.add(40));
    }
    /// `a[b]`
    #[inline(always)]
    pub unsafe fn index(&mut self, t: usize) {
        let c = self.closer(t);
        let place = self.left_place(t);
        let node = self.node(48);
        let left = Val::read(place);
        head(node, left.start(), self.to(c), id(t, 2), self.is(t - 1, QDOT) as u32);
        left.write(node.add(16));
        Val::new(expression::COMPUTED, node).write(place);
        self.take(t, node.add(32));
    }
    /// `.b` behind something that is no leaf: the leaf pass has made the node but could not know the object.
    #[inline(always)]
    pub unsafe fn dot(&mut self, t: usize) {
        let place = self.left_place(t);
        self.member(t, place);
    }
    #[inline(always)]
    unsafe fn member(&mut self, t: usize, place: *mut u8) {
        let left = Val::read(place);
        let v = *self.val.add(t + 1);
        *v.node().cast::<u32>() = left.start();
        left.write(v.node().add(16));
        v.write(place);
    }
    /// `?.`: the first of a chain makes the node around it, in which the others go on.
    pub unsafe fn optional(&mut self, t: usize) {
        let p = self.left(t);
        let mut place = *self.place.offset(p as isize);
        if !self.is_front(p, QDOT) {
            let left = Val::read(place);
            let e = self.end(t);
            let node = self.node(32);
            head(node, left.start(), self.to(e - 1), id(t, 2), 0);
            Val::new(expression::CHAIN, node).write(place);
            place = node.add(16);
            left.write(place);
            self.later(Late::Chain, place);
        }
        *self.place.add(t) = place;
        if likely(self.is(t + 1, NAME)) {
            self.member(t, place);
        }
    }
    /// Whether token `p` has a role; there may be none, in front of the program.
    #[inline(always)]
    pub unsafe fn is_front(&self, p: usize, role: u8) -> bool {
        p != usize::MAX && self.is(p, role)
    }
    /// `` a`b` ``
    pub unsafe fn tagged(&mut self, t: usize) {
        let place = self.left_place(t);
        let node = self.node(104);
        let left = Val::read(place);
        head(node, left.start(), self.to(self.closer_of_template(t)), id(t, 2), 0);
        left.write(node.add(16));
        node.add(32).cast::<u64>().write(0);
        Val::new(expression::TAGGED, node).write(place);
        if self.is(t, TAGGED) {
            Self::copy::<8>((*self.val.add(t)).node(), node.add(40));
        } else {
            self.head(node.add(40), t, self.to(self.closer(t)), id(t, 1), 0);
            self.template(t, node.add(40), *self.val.add(t));
        }
    }
    unsafe fn closer_of_template(&self, t: usize) -> usize {
        if self.is(t, TAGGED) { t } else { self.closer(t) }
    }

    // ---- objects ----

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
    /// `a: b`
    #[inline(always)]
    pub unsafe fn property(&mut self, t: usize) {
        match self.frame(self.around(t)).role {
            OBJECT => {}
            OBJECT_BIND => return self.bound_property(t),
            OBJECT_TGT => return self.target_property(t),
            // `import .. with { a: "b" }`
            _ => return,
        }
        if self.is(t - 1, CLOSE) {
            // `[a]: b`: the bracket has made the node.
            return self.place_is_known(t);
        }
        let e = self.end(t);
        let key = self.key(t - 1);
        let node = self.node(48);
        self.head(node, t - 1, self.to(e - 1), id(t, 2), 0);
        key.write(node.add(16));
        self.put(t - 1, Val::new(member::PROPERTY, node));
        self.take(t, node.add(32));
    }
    /// `{ a }`
    #[inline(always)]
    pub unsafe fn short(&mut self, t: usize) {
        match self.frame(self.around(t)).role {
            OBJECT => {}
            OBJECT_TGT => return self.short_target(t),
            // `export { a }`
            _ => return,
        }
        let node = self.node(48 + 32);
        self.head(node, t, self.to(t), id(t, 2), 1);
        (*self.val.add(t)).with_tag(member::KEY_NAME).write(node.add(16));
        self.copy_name(t, node.add(48));
        Val::new(expression::NAME, node.add(48)).write(node.add(32));
        self.put(t, Val::new(member::PROPERTY, node));
    }
    /// `[a]` as the name of a property or member: makes the node around it.
    pub unsafe fn computed(&mut self, t: usize) {
        let c = self.closer(t);
        let role = self.frame(self.around(t)).role;
        match role {
            OBJECT_BIND => {
                // The bracket or comma in front has made a cell.
                let cell = *self.place.add(t - 1);
                self.head(cell, t, 0, id(t, 2), 0);
                self.take(t, cell.add(16));
                *self.place.add(c) = cell;
            }
            OBJECT_TGT => {
                let node = self.node(48);
                self.head(node, t, 0, id(t, 2), 0);
                self.put(t, Val::new(target::PROPERTY, node));
                self.take(t, node.add(16));
                *self.place.add(c) = node;
            }
            OBJECT if self.is(c + 1, PROP_COLON) => {
                let e = self.end(c + 1);
                let node = self.node(48);
                self.head(node, t, self.to(e - 1), id(t, 2), 0);
                self.put(t, Val::new(member::PROPERTY, node));
                self.take(t, node.add(16));
                *self.place.add(c + 1) = node.add(32);
            }
            _ => {
                let key = self.member_node(t, c + 1, role);
                self.take(t, key);
            }
        }
    }
}
