//! Expressions that begin with a token of their own and are rare, and properties without a colon. Their handlers run ahead of the loops; what stands between
//! operands is in `loops.rs`.
use super::builder::*;
use super::lanes::*;
use crate::nodes::*;
use ast_common::kinds as k;
use ast_common::leaves::id;
use ast_common::raw::{Val, vector};
use joined::lean::Nodes;
use joined::read::opener;
use joined::roles::*;
use joined::simd::unlikely;

impl Builder<'_, '_, '_> {
    /// A node of 32 bytes with one child, which begins with the token behind it.
    #[inline(always)]
    unsafe fn around_one(&mut self, t: usize, tag: u8, small: u32) -> *mut u8 {
        let e = self.end(t);
        let node = self.node(32);
        self.head(node, t, self.to(e - 1), id(t, 2), small);
        self.put(t, Val::new(tag, node));
        self.take(t, node.add(16));
        node
    }
    /// `++a`
    pub unsafe fn prefix(&mut self, t: usize) {
        let node = self.around_one(t, expression::UPDATE, PREFIXES[*self.kinds.add(t) as usize] as u32);
        self.assigned_to(node.add(16));
    }
    /// `...a` in a list or object
    pub unsafe fn spread(&mut self, t: usize) {
        let tag = if self.bracket_around(t) == OBJECT { member::SPREAD } else { expression::SPREAD };
        self.around_one(t, tag, 0);
    }
    /// The role of the bracket that token `t` stands in. It is searched for only once.
    unsafe fn bracket_around(&mut self, t: usize) -> u8 {
        let d = self.around(t);
        let (closer, role) = self.frame(d).bracket;
        if t < closer as usize {
            return role;
        }
        let o = opener(self.depth, t, d.saturating_sub(1) as u8).unwrap_or(0);
        let found = (self.closer(o) as u32, *self.role.add(o));
        self.frame(d).bracket = found;
        found.1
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
    /// `new a`, maybe without arguments
    pub unsafe fn new_expression(&mut self, t: usize) {
        let node = self.node(64);
        let e = self.end(t);
        self.head(node, t, self.to(e - 1), id(t, 2), 0);
        node.add(32).cast::<u64>().write(0);
        self.empty(node.add(40));
        self.put(t, Val::new(expression::NEW, node));
        self.take(t, node.add(16));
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
        let c = self.closer(t + 1);
        let node = self.node(48);
        self.head(node, t, self.to(c), id(t, 2), NO_PHASE as u32);
        self.put(t, Val::new(expression::IMPORT, node));
        *self.role.add(t + 1) = IMPORT_ARGUMENTS;
        self.take(t + 1, node.add(16));
        Val(NONE_EXPRESSION as u64).write(node.add(32));
        let mut e = self.over(t + 2);
        while e < c {
            if self.is(e, SEP) {
                *self.role.add(e) = PATTERN_SEP;
                if e + 1 < c {
                    self.take(e, node.add(32));
                }
            }
            e = self.over(e);
        }
    }
    /// `in`: the left side of `#a in b` is no expression.
    pub unsafe fn inside(&mut self, t: usize) {
        if t > 0 && self.is(t - 1, NAME) && !self.behind(t - 1, DOT) && !self.behind(t - 1, QDOT) {
            *self.role.add(t) = PRIVATE_IN;
        }
    }

    // ---- templates ----

    /// The parts of a template, whose literal lies at `node`; `first` is the one in front.
    pub unsafe fn template(&mut self, t: usize, node: *mut u8, first: Val) {
        let c = self.closer(t);
        self.leaves_until(c + 1);
        let d = self.deep(t) as u8;
        let second = self.ast.find(t + 1, d, 1);
        let mut count = 1;
        let mut j = second;
        while j != c {
            count += 1;
            j = self.end(j);
        }
        let quasis = self.space((48 + 16) * count + 48);
        let values = quasis.add(48 * (count + 1));
        vector(node.add(16), quasis, count + 1, self.arena);
        vector(node.add(40), values, count, self.arena);
        Self::copy::<6>(first.node(), quasis);
        self.take(t, values);
        let mut j = second;
        for i in 1..count {
            Self::copy::<6>((*self.val.add(j)).node(), quasis.add(48 * i));
            self.take(j, values.add(16 * i));
            j = self.end(j);
        }
        Self::copy::<6>((*self.val.add(c)).node(), quasis.add(48 * count));
    }
    pub unsafe fn template_literal(&mut self, t: usize) {
        let node = self.node(64);
        self.head(node, t, self.to(self.closer(t)), id(t, 2), 0);
        let first = *self.val.add(t);
        self.put(t, Val::new(expression::TEMPLATE, node));
        self.template(t, node, first);
    }

    // ---- objects ----

    /// `{ a }`
    pub unsafe fn short(&mut self, t: usize) {
        let node = self.node(48 + 32);
        self.head(node, t, self.to(t), id(t, 2), 1);
        (*self.val.add(t)).with_tag(member::KEY_NAME).write(node.add(16));
        self.copy_name(t, node.add(48));
        Val::new(expression::NAME, node.add(48)).write(node.add(32));
        self.put(t, Val::new(member::PROPERTY, node));
    }
    /// `[a]` as the name of a property or member
    pub unsafe fn computed(&mut self, t: usize) {
        let c = self.closer(t);
        if unlikely(!self.is(c + 1, PROP_COLON)) {
            let key = self.member_node(t, c + 1);
            return self.take(t, key);
        }
        let e = self.end(c + 1);
        let node = self.node(48);
        self.head(node, t, self.to(e - 1), id(t, 2), 0);
        self.put(t, Val::new(member::PROPERTY, node));
        self.take(t, node.add(16));
        self.take(c + 1, node.add(32));
        *self.role.add(c + 1) = PATTERN_COLON;
    }
}
