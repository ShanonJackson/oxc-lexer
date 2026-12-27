//! What is declared, and patterns on the left of an assignment. Their elements stand in lists like those of literals, except that properties of declared
//! patterns lie in the list itself.
use super::builder::*;
use super::lists::*;
use crate::nodes::*;
use ast_common::leaves::id;
use ast_common::raw::{Val, head, set_end};
use joined::roles::*;

impl Builder<'_, '_, '_> {
    /// Where the name or pattern at token `t` ends.
    #[inline(always)]
    pub unsafe fn bound_end(&self, t: usize) -> u32 {
        let e = if self.is(t, BIND) { t } else { self.closer(t) };
        self.to(e)
    }

    // ---- declared ----

    /// `[a, b]`
    pub unsafe fn bound_array(&mut self, t: usize) {
        let node = self.pattern(t, target::BOUND_ARRAY);
        self.m.lists.open::<VALUES>(self.deep(t), node.add(16));
        self.bound_element(t);
    }
    /// `{ a, b }`
    pub unsafe fn bound_object(&mut self, t: usize) {
        let node = self.pattern(t, target::BOUND_OBJECT);
        self.m.lists.open::<PROPERTIES>(self.deep(t), node.add(16));
        self.bound_item(t);
    }
    unsafe fn pattern(&mut self, t: usize, tag: u8) -> *mut u8 {
        let node = self.node(48);
        self.head(node, t, self.to(self.closer(t)), id(t, 2), 0);
        node.add(40).cast::<u64>().write(0);
        self.put(t, Val::new(tag, node));
        let role = *self.role.add(t);
        let f = self.frame(self.deep(t));
        (f.role, f.owner) = (role, node);
        node
    }
    /// The element behind the bracket or comma `t`. A rest element is none of the list.
    pub unsafe fn bound_element(&mut self, t: usize) {
        match *self.role.add(t + 1) {
            CLOSE | REST => {}
            SEP => self.element(t),
            _ => {
                let cell = self.m.lists.cell::<VALUES>(self.deep(t));
                self.take_bound(t, cell);
            }
        }
    }
    /// The property behind the bracket or comma `t`: its cell, which its name fills.
    pub unsafe fn bound_item(&mut self, t: usize) {
        if !matches!(*self.role.add(t + 1), CLOSE | REST) {
            *self.place.add(t) = self.m.lists.cell::<PROPERTIES>(self.deep(t));
        }
    }
    /// `{ a: b }`, `{ [a]: b }`
    pub unsafe fn bound_property(&mut self, t: usize) {
        let e = self.end(t);
        let cell;
        if self.is(t - 1, CLOSE) {
            cell = *self.place.add(t - 1);
            set_end(cell, self.to(e - 1));
        } else {
            cell = *self.place.add(t - 2);
            self.head(cell, t - 1, self.to(e - 1), id(t, 2), 0);
            self.key(t - 1).write(cell.add(16));
        }
        self.take_bound(t, cell.add(32));
    }
    /// `{ a }`, `{ a = b }`
    pub unsafe fn short_bound(&mut self, t: usize) {
        if self.frame(self.around(t)).role != OBJECT_BIND {
            return;
        }
        let cell = *self.place.add(t - 1);
        self.head(cell, t, self.to(t), id(t, 2), 1);
        (*self.val.add(t)).with_tag(member::KEY_NAME).write(cell.add(16));
        let name = self.node(32);
        self.copy_name(t, name);
        Val::new(target::BOUND_NAME, name).write(cell.add(32));
    }

    // ---- assigned to ----

    /// `[a, b] = ..`
    pub unsafe fn target_array(&mut self, t: usize) {
        let node = self.pattern(t, target::ARRAY);
        self.m.lists.open::<VALUES>(self.deep(t), node.add(16));
        self.target_element(t);
    }
    /// `{ a, b } = ..`
    pub unsafe fn target_object(&mut self, t: usize) {
        let node = self.pattern(t, target::OBJECT);
        self.m.lists.open::<VALUES>(self.deep(t), node.add(16));
        self.target_item(t);
    }
    pub unsafe fn target_element(&mut self, t: usize) {
        match *self.role.add(t + 1) {
            CLOSE | REST => {}
            SEP => self.element(t),
            _ => {
                self.item(t);
                self.later(Late::Target, *self.place.add(t));
            }
        }
    }
    pub unsafe fn target_item(&mut self, t: usize) {
        if !matches!(*self.role.add(t + 1), CLOSE | REST) {
            self.item(t);
        }
    }
    /// `{ a: b } = ..`, `{ [a]: b } = ..`
    pub unsafe fn target_property(&mut self, t: usize) {
        let e = self.end(t);
        let node;
        if self.is(t - 1, CLOSE) {
            node = *self.place.add(t - 1);
            set_end(node, self.to(e - 1));
        } else {
            let key = self.key(t - 1);
            node = self.node(48);
            self.head(node, t - 1, self.to(e - 1), id(t, 2), 0);
            key.write(node.add(16));
            self.put(t - 1, Val::new(target::PROPERTY, node));
        }
        self.take(t, node.add(32));
        self.later(Late::Target, node.add(32));
    }
    /// `{ a } = ..`, `{ a = b } = ..`
    pub unsafe fn short_target(&mut self, t: usize) {
        let node = self.node(64);
        self.head(node, t, self.to(t), id(t, 2), 0);
        Self::copy::<4>((*self.val.add(t)).node(), node.add(16));
        Val(NONE_EXPRESSION as u64).write(node.add(48));
        self.put(t, Val::new(target::SHORT, node));
        *self.place.add(t) = node;
    }

    // ---- both ----

    /// `= a` behind a name or pattern that is no variable
    pub unsafe fn default(&mut self, t: usize) {
        let end = self.end(t) - 1;
        let end = self.to(end);
        let role = self.frame(self.around(t)).role;
        let (tag, place) = match role {
            PARAMS => {
                let cell = self.m.lists.last::<PARAMETERS>(self.around(t));
                set_end(cell, end);
                let value = self.node(16);
                cell.add(64).cast::<*mut u8>().write(value);
                return self.take(t, value);
            }
            OBJECT_TGT if self.is(t - 1, SHORT) => {
                let node = *self.place.add(t - 1);
                set_end(node, end);
                return self.take(t, node.add(48));
            }
            OBJECT_BIND if self.is(t - 1, SHORT_BIND) => {
                let cell = *self.place.add(t - 2);
                set_end(cell, end);
                (target::BOUND_WITH_DEFAULT, cell.add(32))
            }
            ARRAY_TGT | OBJECT_TGT => (target::WITH_DEFAULT, self.left_place(t)),
            _ => (target::BOUND_WITH_DEFAULT, self.left_place(t)),
        };
        let node = self.node(48);
        let left = Val::read(place);
        head(node, left.start(), end, id(t, 2), 0);
        left.write(node.add(16));
        if tag == target::WITH_DEFAULT {
            self.later(Late::Target, node.add(16));
        }
        Val::new(tag, node).write(place);
        self.take(t, node.add(32));
    }
    /// `...a` at the end of a pattern or of parameters
    pub unsafe fn rest(&mut self, t: usize) {
        let e = self.end(t);
        let end = self.to(e - 1);
        let f = self.frame(self.around(t));
        let field = f.owner.add(40).cast::<*mut u8>();
        let role = f.role;
        if role == PARAMS {
            let node = self.node(80);
            self.head(node, t, end, id(t, 3), 0);
            self.empty(node.add(16));
            self.head(node.add(40), t, end, id(t, 2), 0);
            node.add(72).cast::<u64>().write(0);
            field.write(node);
            return self.take_bound(t, node.add(56));
        }
        let node = self.node(32);
        self.head(node, t, end, id(t, 2), 0);
        field.write(node);
        if matches!(role, ARRAY_TGT | OBJECT_TGT) {
            self.take(t, node.add(16));
            self.later(Late::Target, node.add(16));
        } else {
            self.take_bound(t, node.add(16));
        }
    }
}
