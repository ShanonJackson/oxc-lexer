//! Lists that are no plain ones: parameters, and patterns that are declared or assigned to. Their elements come as they would in an array or object; the closer
//! makes of them what they are here.
use super::builder::*;
use crate::nodes::*;
use ast_common::raw::{Val, head, set_end};

impl Builder<'_, '_, '_> {
    /// The elements from `first` to `end` belong to the closer `c`.
    #[inline(always)]
    pub unsafe fn changed(&mut self, c: usize, kind: u8, first: *mut u8, end: *mut u8) {
        if kind == NO_LIST {
            return;
        }
        let mut count = (end as usize - first as usize) / 16;
        // The vector, with the rest element behind it
        let to = *self.ends(c);
        let mut rest = std::ptr::null_mut();
        if count != 0 {
            let last = Val::read(first.add(16 * (count - 1)));
            if last.tag() == REST_ELEMENT {
                count -= 1;
                rest = last.node();
                self.target(Val::read(rest.add(16))).write(rest.add(16));
                if kind == PARAMETERS {
                    rest = self.rest_parameter(rest);
                }
            }
        }
        to.add(24).cast::<*mut u8>().write(rest);
        match kind {
            PARAMETERS => self.formal_parameters(first, count, to),
            BOUND_OBJECT => self.bound_properties(first, count, to),
            TARGET_OBJECT => self.target_properties(first, count, to),
            _ => {
                let with_default = if kind == TARGET_ARRAY { target::WITH_DEFAULT } else { target::BOUND_WITH_DEFAULT };
                for i in 0..count {
                    let cell = first.add(16 * i);
                    self.assigned(Val::read(cell), with_default).write(cell);
                }
                self.vector(to, first, count);
            }
        }
    }
    /// The target of an assignment that may have a default value, whose left side has been changed already.
    #[inline(always)]
    unsafe fn assigned(&self, v: Val, with_default: u8) -> Val {
        if v.tag() == target::BOUND_WITH_DEFAULT { v.with_tag(with_default) } else { self.target(v) }
    }
    #[inline(always)]
    unsafe fn formal_parameters(&mut self, first: *mut u8, count: usize, to: *mut u8) {
        self.room_for(72 * count);
        let list = self.node(72 * count);
        for i in 0..count {
            let v = Val::read(first.add(16 * i));
            let x = list.add(72 * i);
            // The node for the default value holds everything: its right side is the initializer.
            let with_default = v.tag() == target::BOUND_WITH_DEFAULT;
            let pattern = if with_default { Val::read(v.node().add(16)) } else { v };
            let span = v.node().cast::<[u32; 2]>().read();
            // The third id of the token that the pattern begins with
            let id = pattern.node().add(8).cast::<u32>().read() | 3;
            head(x, span[0], span[1], id, PARAMETER);
            self.empty(x.add(16));
            pattern.with_tag(TARGETS[pattern.tag() as usize]).write(x.add(40));
            let value = if with_default { v.node() as u64 + 32 } else { 0 };
            x.add(56).cast::<[u64; 2]>().write([0, value]);
        }
        self.vector(to, list, count);
    }
    /// `...a` has another node around it as a parameter.
    #[cold]
    unsafe fn rest_parameter(&mut self, rest: *mut u8) -> *mut u8 {
        let node = self.space(80);
        Self::copy::<4>(rest, node.add(40));
        node.add(72).cast::<u64>().write(0);
        Self::copy::<2>(rest, node);
        *node.add(8).cast::<u32>() |= 1;
        self.empty(node.add(16));
        node
    }
    /// `{ a, b = 1, c: d }`: the properties lie in the list.
    unsafe fn bound_properties(&mut self, first: *mut u8, count: usize, to: *mut u8) {
        self.room_for(48 * count);
        let list = self.node(48 * count);
        for i in 0..count {
            let v = Val::read(first.add(16 * i));
            let mut node = v.node();
            if v.tag() == target::BOUND_WITH_DEFAULT {
                // `b = 1`: the default value stands around the name, not around the property.
                let whole = node;
                node = Val::read(whole.add(16)).node();
                self.target(Val::read(node.add(32))).write(whole.add(16));
                Val::new(target::BOUND_WITH_DEFAULT, whole).write(node.add(32));
                set_end(node, *whole.add(4).cast::<u32>());
            }
            let value = node.add(32);
            self.assigned(Val::read(value), target::BOUND_WITH_DEFAULT).write(value);
            Self::copy::<6>(node, list.add(48 * i));
        }
        self.vector(to, list, count);
    }
    /// `({ a, b = 1, c: d } = e)`
    unsafe fn target_properties(&mut self, first: *mut u8, count: usize, to: *mut u8) {
        for i in 0..count {
            let cell = first.add(16 * i);
            let v = Val::read(cell);
            let with_default = v.tag() == target::BOUND_WITH_DEFAULT;
            let node = if with_default { Val::read(v.node().add(16)).node() } else { v.node() };
            let short = node.add(12).cast::<u32>();
            let mut tag = target::PROPERTY;
            if *short == 0 {
                let value = node.add(32);
                self.assigned(Val::read(value), target::WITH_DEFAULT).write(value);
            } else {
                // The name lies in the node, and the default value behind it.
                tag = target::SHORT;
                *short = 0;
                Self::copy::<4>(Val::read(node.add(16)).node(), node.add(16));
                if with_default {
                    set_end(node, *v.node().add(4).cast::<u32>());
                    Self::copy::<2>(v.node().add(32), node.add(48));
                } else {
                    self.none(node.add(48));
                }
            }
            Val::new(tag, node).write(cell);
        }
        self.vector(to, first, count);
    }
}
