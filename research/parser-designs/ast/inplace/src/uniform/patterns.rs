//! Patterns: `var [a, { b }] = c`, `({ a: b } = c)`. The bracket reads all of its elements; what lies in brackets inside of it has a turn of its own.
use super::builder::*;
use super::lanes::*;
use super::lists::*;
use crate::nodes::*;
use ast_common::leaves::id;
use ast_common::raw::{Val, set_end};
use joined::roles::*;

impl Builder<'_, '_, '_> {
    /// Calls `one` for every element of the bracket at token `t`, with the token in front of it and the pattern. It returns the token behind the element.
    #[inline(always)]
    unsafe fn elements(&mut self, t: usize, tag: u8, one: impl Fn(&mut Self, usize) -> usize) {
        let c = self.closer(t);
        let node = self.node(48);
        self.head(node, t, self.to(c), id(t, 2), 0);
        node.add(40).cast::<u64>().write(0);
        self.put(t, Val::new(tag, node));
        let in_place = tag == target::BOUND_OBJECT;
        if in_place {
            self.m.lists.open::<PROPERTIES>(0, node.add(16));
        } else {
            self.m.lists.open::<ELEMENTS>(0, node.add(16));
        }
        let mut j = t;
        while j + 1 < c {
            self.reserve(MOST);
            let e = if self.is(j + 1, REST) { self.rest(j + 1, tag, node.add(40)) } else { one(self, j) };
            if e < c {
                *self.role.add(e) = PATTERN_SEP;
            }
            j = e;
        }
    }
    /// `...a` at the end
    unsafe fn rest(&mut self, t: usize, tag: u8, to: *mut u8) -> usize {
        let e = self.end(t);
        let node = self.node(32);
        self.head(node, t, self.to(e - 1), id(t, 2), 0);
        to.cast::<*mut u8>().write(node);
        if matches!(tag, target::BOUND_ARRAY | target::BOUND_OBJECT) {
            self.take_bound(t, node.add(16));
        } else {
            self.take(t, node.add(16));
            self.assigned_to(node.add(16));
        }
        e
    }
    /// Nothing between two commas, or between the bracket and a comma
    unsafe fn hole(&mut self, t: usize) -> Val {
        let node = self.node(16);
        self.head(node, t, self.to(t), id(t, 2), 0);
        Val::new(expression::ELISION, node)
    }
    /// The same in an array that is no pattern, behind the bracket or comma `t`. The place is found like that of any element.
    pub unsafe fn missing_element(&mut self, t: usize) {
        if self.is(t + 1, SEP) {
            let hole = self.hole(t + 1);
            self.put(t + 1, hole);
        }
    }

    // ---- declared ----

    /// `[a, b]`
    pub unsafe fn bound_array(&mut self, t: usize) {
        self.elements(t, target::BOUND_ARRAY, |me, j| {
            let cell = me.m.lists.cell::<ELEMENTS>(0);
            if me.is(j + 1, SEP) {
                me.hole(j + 1).write(cell);
                return j + 1;
            }
            me.bound(j, cell)
        });
    }
    /// What is declared behind token `j`, with its default, for place `to`. Returns the token behind it.
    unsafe fn bound(&mut self, j: usize, to: *mut u8) -> usize {
        let x = self.bound_last(j + 1) + 1;
        if !self.is(x, DEFAULT) {
            self.take_bound(j, to);
            return x;
        }
        let node = self.node(48);
        self.take_bound(j, node.add(16));
        self.default(j + 1, x, target::BOUND_WITH_DEFAULT, node, to)
    }
    /// `= a` at token `x` behind something that begins with token `s`. `node` has its left side already, and goes to `to`.
    unsafe fn default(&mut self, s: usize, x: usize, tag: u8, node: *mut u8, to: *mut u8) -> usize {
        let e = self.end(x);
        self.head(node, s, self.to(e - 1), id(x, 2), 0);
        self.take(x, node.add(32));
        Val::new(tag, node).write(to);
        e
    }
    /// `{ a, b: c }`
    pub unsafe fn bound_object(&mut self, t: usize) {
        self.elements(t, target::BOUND_OBJECT, |me, j| {
            let cell = me.m.lists.cell::<PROPERTIES>(0);
            let s = j + 1;
            if !me.is(s, SHORT_BIND) {
                let colon = me.key_of_pattern(s, cell);
                let e = me.bound(colon, cell.add(32));
                set_end(cell, me.to(e - 1));
                return e;
            }
            let name = me.node(32);
            me.leaves_until(s + 1);
            me.copy_name(s, name);
            (*me.val.add(s)).with_tag(member::KEY_NAME).write(cell.add(16));
            let name = Val::new(target::BOUND_NAME, name);
            let mut e = s + 1;
            if me.is(e, DEFAULT) {
                let node = me.node(48);
                name.write(node.add(16));
                e = me.default(s, e, target::BOUND_WITH_DEFAULT, node, cell.add(32));
            } else {
                name.write(cell.add(32));
            }
            me.head(cell, s, me.to(e - 1), id(s, 2), 1);
            e
        });
    }
    /// `a:`, `[a]:`: writes the head of the property, except for its end, and the key. Returns the colon.
    unsafe fn key_of_pattern(&mut self, s: usize, node: *mut u8) -> usize {
        let colon;
        if self.is(s, COMPUTED) {
            colon = self.closer(s) + 1;
            self.head(node, s, 0, id(s, 2), 0);
            self.take(s, node.add(16));
            *self.role.add(s) = PATTERN_COMPUTED;
        } else {
            colon = s + 1;
            self.head(node, s, 0, id(colon, 2), 0);
            self.leaves_until(s + 1);
            self.key(s).write(node.add(16));
            *self.role.add(s) = IGNORED;
        }
        *self.role.add(colon) = PATTERN_COLON;
        colon
    }

    // ---- assigned to ----

    /// `[a, b] = ..`
    pub unsafe fn target_array(&mut self, t: usize) {
        self.elements(t, target::ARRAY, |me, j| {
            let cell = me.m.lists.cell::<ELEMENTS>(0);
            if me.is(j + 1, SEP) {
                me.hole(j + 1).write(cell);
                return j + 1;
            }
            me.assigned(j, cell)
        });
    }
    /// What is assigned to behind token `j`, with its default, for place `to`. Returns the token behind it.
    unsafe fn assigned(&mut self, j: usize, to: *mut u8) -> usize {
        let mut x = j + 1;
        while !matches!(*self.role.add(x), DEFAULT | SEP | CLOSE) {
            x = self.over(x);
        }
        if !self.is(x, DEFAULT) {
            self.take(j, to);
            self.assigned_to(to);
            return x;
        }
        let node = self.node(48);
        self.take(j, node.add(16));
        self.assigned_to(node.add(16));
        self.default(j + 1, x, target::WITH_DEFAULT, node, to)
    }
    /// `{ a, b: c } = ..`
    pub unsafe fn target_object(&mut self, t: usize) {
        self.elements(t, target::OBJECT, |me, j| {
            let cell = me.m.lists.cell::<ELEMENTS>(0);
            let s = j + 1;
            if !me.is(s, SHORT) {
                let node = me.node(48);
                Val::new(target::PROPERTY, node).write(cell);
                let colon = me.key_of_pattern(s, node);
                let e = me.assigned(colon, node.add(32));
                set_end(node, me.to(e - 1));
                return e;
            }
            let node = me.node(64);
            Val::new(target::SHORT, node).write(cell);
            me.leaves_until(s + 1);
            Self::copy::<4>((*me.val.add(s)).node(), node.add(16));
            *me.role.add(s) = IGNORED;
            let mut e = s + 1;
            if me.is(e, DEFAULT) {
                me.take(e, node.add(48));
                e = me.end(e);
            } else {
                Val(NONE_EXPRESSION as u64).write(node.add(48));
            }
            me.head(node, s, me.to(e - 1), id(s, 2), 0);
            e
        });
    }
}
