//! Statements.
//!
//! A statement is an element of the list at its depth, unless something in front of it has asked for it: `if (..)`, `else`, a label. A statement that contains
//! others without a bracket of its own does not know where it ends. It waits in a chain, by depth, and ends with the next element of the list or with the
//! closer of the frame.
use super::builder::*;
use super::lists::*;
use crate::nodes::*;
use ast_common::kinds as k;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, set_end};
use joined::lean::Nodes;
use joined::roles::*;
use joined::simd::likely;
use oxc_ast::ast::*;

impl Builder<'_, '_, '_> {
    /// Begins a list of statements at depth `d`, which `closer` ends and whose vector lies at `to`.
    #[inline(always)]
    pub unsafe fn enter(&mut self, d: usize, role: u8, to: *mut u8, closer: usize) {
        self.leave(d);
        // An empty program has no last token.
        let last = if closer == 0 { 0 } else { self.to(closer - 1) };
        let case = self.scratch();
        let f = self.frame(d);
        (f.field, f.case, f.last, f.role) = (std::ptr::null_mut(), case, last, role);
        self.m.lists.open::<STATEMENTS>(d, to);
    }
    /// Puts the statement that begins with token `s` where it belongs.
    #[inline(always)]
    pub unsafe fn statement(&mut self, s: usize, tag: u8, node: *mut u8) {
        let d = self.around(s);
        let field = self.frame(d).field;
        let to = if likely(field.is_null()) {
            if self.frame(d).open != 0 {
                self.close(d, self.to(s - 1));
            }
            self.m.lists.cell::<STATEMENTS>(d)
        } else {
            self.frame(d).field = std::ptr::null_mut();
            field
        };
        Val::new(tag, node).write(to);
    }
    /// The statement at token `t`, which may be the last part of others, contains the next one in `field` and ends with it.
    #[inline(always)]
    unsafe fn contains(&mut self, t: usize, node: *mut u8, field: *mut u8) {
        *self.val.add(t) = Val::new(0, node);
        let f = self.frame(self.around(t));
        node.add(4).cast::<u32>().write(f.open);
        f.open = 2 * t as u32 + 2;
        f.field = field;
    }

    /// A statement that is an expression, from its first token on.
    #[inline(always)]
    pub unsafe fn expression_statement(&mut self, s: usize) {
        let e = self.stop(s);
        let node = self.node(32);
        self.head(node, s, self.statement_end(e), id(s, 1), 0);
        self.statement(s, statement::EXPRESSION, node);
        self.take(s.wrapping_sub(1), node.add(16));
    }
    #[inline(always)]
    pub unsafe fn block(&mut self, t: usize) {
        let (c, d) = (self.closer(t), self.around(t));
        let node = self.node(40);
        self.head(node, t, self.to(c), id(t, 2), NO_SCOPE);
        let part = self.frame(d).part;
        if likely(part.is_null()) {
            self.statement(t, statement::BLOCK, node);
        } else {
            // Of a `try`, which ends here if nothing follows, and maybe of its `catch`
            part.cast::<*mut u8>().write(node);
            let end = self.to(c);
            let f = self.frame(d);
            f.part = std::ptr::null_mut();
            set_end(f.attempt, end);
            set_end(f.clause, end);
        }
        self.enter(self.deep(t), BLOCK, node.add(16), c);
    }
    pub unsafe fn empty_statement(&mut self, t: usize) {
        if self.frame(self.around(t)).role == CLASS_BODY {
            return;
        }
        self.leaf_statement(t, statement::EMPTY, self.to(t));
    }
    pub unsafe fn debugger(&mut self, t: usize) {
        self.leaf_statement(t, statement::DEBUGGER, self.statement_end(t + 1));
    }
    #[inline(always)]
    unsafe fn leaf_statement(&mut self, t: usize, tag: u8, end: u32) {
        let node = self.node(16);
        self.head(node, t, end, id(t, 2), 0);
        self.statement(t, tag, node);
    }
    /// `return a`, `throw a`
    #[inline(always)]
    pub unsafe fn return_or_throw(&mut self, t: usize, tag: u8) {
        let e = self.end(t);
        let node = self.node(32);
        self.head(node, t, self.statement_end(e), id(t, 2), 0);
        self.statement(t, tag, node);
        if e == t + 1 {
            Val(NONE_EXPRESSION as u64).write(node.add(16));
        } else {
            self.take(t, node.add(16));
        }
    }
    #[inline(always)]
    pub unsafe fn conditional_statement(&mut self, t: usize) {
        let node = self.node(64);
        self.head(node, t, 0, id(t, 2), 0);
        self.statement(t, statement::IF, node);
        self.take(t + 1, node.add(16));
        Val(NONE_STATEMENT as u64).write(node.add(48));
        self.contains(t, node, node.add(32));
    }
    pub unsafe fn alternative(&mut self, t: usize) {
        let d = self.around(t);
        let end = self.to(t - 1);
        loop {
            let open = self.frame(d).open;
            if open == 0 {
                return;
            }
            let i = (open / 2 - 1) as usize;
            let node = (*self.val.add(i)).node();
            if open & 1 == 0 && self.is(i, IF) {
                let f = self.frame(d);
                f.open |= 1;
                f.field = node.add(48);
                return;
            }
            self.frame(d).open = node.add(4).cast::<u32>().read();
            set_end(node, end);
        }
    }
    /// `while (a) b`, `with (a) b`
    pub unsafe fn while_or_with(&mut self, t: usize, tag: u8, small: u32) {
        let node = self.node(48);
        self.head(node, t, 0, id(t, 2), small);
        self.statement(t, tag, node);
        self.take(t + 1, node.add(16));
        self.contains(t, node, node.add(32));
    }
    pub unsafe fn do_statement(&mut self, t: usize) {
        let node = self.node(48);
        self.head(node, t, 0, id(t, 2), 0);
        self.statement(t, statement::DO_WHILE, node);
        self.contains(t, node, node.add(16));
    }
    /// The `while` of a `do`
    pub unsafe fn do_while(&mut self, t: usize) {
        let d = self.around(t);
        let mut end = self.to(t - 1);
        loop {
            let open = self.frame(d).open;
            if open == 0 {
                return;
            }
            let i = (open / 2 - 1) as usize;
            let node = (*self.val.add(i)).node();
            self.frame(d).open = node.add(4).cast::<u32>().read();
            let found = self.is(i, DO);
            if found {
                let c = self.closer(t + 1);
                end = self.to(c + self.is(c + 1, SEMI) as usize);
                self.take(t + 1, node.add(32));
            }
            set_end(node, end);
            if found {
                return;
            }
        }
    }
    pub unsafe fn for_statement(&mut self, t: usize) {
        let head = t + 1 + self.is(t + 1, FOR_AWAIT) as usize;
        let e = self.ast.find(head + 1, self.deep(head) as u8, 1);
        let variables = self.is(head + 1, VAR);
        let each = !self.is(e, FOR_SEMI);
        let of = self.is(e, FOR_OF);
        let (tag, body, size) = match (each, of) {
            (false, _) => (statement::FOR, 64, 80),
            (_, true) => (statement::FOR_OF, 48, 72),
            _ => (statement::FOR_IN, 48, 64),
        };
        let node = self.node(size);
        self.head(node, t, 0, id(t, 2), NO_SCOPE);
        self.statement(t, tag, node);
        let first = node.add(16);
        *self.place.add(head) = first;
        // The declaration finds its tag there and adds the pointer.
        let tag = if each { target::VARIABLES } else { expression::INIT_VARIABLES };
        if variables {
            Val(tag as u64).write(first);
        } else if e == head + 1 {
            Val(NONE_EXPRESSION as u64).write(first);
        } else {
            self.take(head, first);
        }
        *self.place.add(e) = node.add(32);
        if each {
            if !variables {
                self.later(Late::Target, first);
            }
            if of {
                node.add(64).cast::<u64>().write((head != t + 1) as u64);
            }
        } else {
            let second = self.end(e);
            *self.place.add(second) = node.add(48);
            Val(NONE_EXPRESSION as u64).write(node.add(32));
            Val(NONE_EXPRESSION as u64).write(node.add(48));
        }
        self.contains(t, node, node.add(body));
    }
    /// A token whose place somebody else has made: `:` of a conditional, `;`, `in` and `of` in the head of a `for`, the middle of a template.
    #[inline(always)]
    pub unsafe fn place_is_known(&mut self, t: usize) {
        self.take(t, *self.place.add(t));
    }
    pub unsafe fn for_semicolon(&mut self, t: usize) {
        if self.level(t + 1) > 1 {
            self.place_is_known(t);
        }
    }
    pub unsafe fn switch(&mut self, t: usize) {
        let c = self.closer(t + 1);
        let node = self.node(56);
        self.head(node, t, self.to(self.closer(c + 1)), id(t, 2), NO_SCOPE);
        self.statement(t, statement::SWITCH, node);
        self.take(t + 1, node.add(16));
        *self.place.add(c) = node.add(32);
    }
    pub unsafe fn switch_body(&mut self, t: usize) {
        let d = self.deep(t);
        // The statements belong to the cases, but the first one gets its list only when it comes.
        let nowhere = self.scratch().add(64);
        self.enter(d, SWITCH_BODY, nowhere, self.closer(t));
        self.m.lists.open::<CASES>(d, *self.place.add(t - 1));
    }
    /// `case a:`, `default:`
    #[inline(always)]
    pub unsafe fn case(&mut self, t: usize) {
        let d = self.around(t);
        let before = self.to(t - 1);
        self.close(d, before);
        set_end(self.frame(d).case, before);
        let cell = self.m.lists.cell::<CASES>(d);
        self.head(cell, t, 0, id(t, 2), 0);
        self.frame(d).case = cell;
        self.m.lists.open::<STATEMENTS>(d, cell.add(32));
        if self.is(t, CASE) {
            self.take(t, cell.add(16));
        } else {
            Val(NONE_EXPRESSION as u64).write(cell.add(16));
        }
    }
    pub unsafe fn label(&mut self, t: usize) {
        if !self.is(t + 1, LABEL_COLON) {
            return;
        }
        let node = self.node(64);
        self.head(node, t, 0, id(t, 2), 0);
        Self::copy::<4>((*self.val.add(t)).node(), node.add(16));
        self.statement(t, statement::LABELED, node);
        self.contains(t, node, node.add(48));
    }
    /// `break`, `continue`
    pub unsafe fn jump(&mut self, t: usize, tag: u8) {
        // Behind the end of a line a name is another statement.
        let to = self.is(t + 1, LABEL) && self.level(t + 1) != 1;
        let node = self.node(48);
        self.head(node, t, self.statement_end(t + 1 + to as usize), id(t, 2), 0);
        let from = if to { (*self.val.add(t + 1)).node().cast_const() } else { self.m.blank.label.as_ptr().cast() };
        Self::copy::<4>(from, node.add(16));
        self.statement(t, tag, node);
    }
    pub unsafe fn attempt(&mut self, t: usize) {
        let node = self.node(40);
        self.head(node, t, 0, id(t, 2), 0);
        node.add(24).cast::<[u64; 2]>().write([0; 2]);
        self.statement(t, statement::TRY, node);
        let clause = self.scratch();
        let f = self.frame(self.around(t));
        (f.attempt, f.clause, f.part) = (node, clause, node.add(16));
    }
    pub unsafe fn catch(&mut self, t: usize) {
        let node = self.node(64);
        self.head(node, t, 0, id(t, 2), NO_SCOPE);
        if self.is(t + 1, CATCH_HEAD) {
            let c = self.closer(t + 1);
            self.head(node.add(16), t + 2, self.to(c - 1), id(t + 2, 3), 0);
            node.add(48).cast::<u64>().write(0);
            self.take_bound(t + 1, node.add(32));
        } else {
            Self::copy::<5>(self.m.blank.catch.as_ptr().cast(), node.add(16));
        }
        let f = self.frame(self.around(t));
        f.attempt.add(24).cast::<*mut u8>().write(node);
        (f.clause, f.part) = (node, node.add(56));
    }
    pub unsafe fn finally(&mut self, t: usize) {
        let clause = self.scratch();
        let f = self.frame(self.around(t));
        (f.clause, f.part) = (clause, f.attempt.add(32));
    }

    // ---- declarations ----

    #[inline(always)]
    pub unsafe fn variables(&mut self, t: usize) {
        let e = self.end(t);
        let node = self.node(40);
        self.head(node, t, self.statement_end(e), id(t, 2), variable_kind(*self.kinds.add(t)));
        if self.is_front(t.wrapping_sub(1), FOR_HEAD) {
            (*self.place.add(t - 1)).add(8).cast::<*mut u8>().write(node);
        } else {
            self.statement(t, statement::VARIABLES, node);
        }
        let d = self.around(t);
        self.m.lists.open::<DECLARATORS>(d, node.add(16));
        self.declarator(t);
    }
    /// The variable or pattern behind token `t`, a comma or `var`.
    #[inline(always)]
    pub unsafe fn declarator(&mut self, t: usize) {
        let cell = self.m.lists.cell::<DECLARATORS>(self.around(t));
        self.head(cell, t + 1, self.bound_end(t + 1), id(t + 1, 3), 0);
        self.take_bound(t, cell.add(16));
        cell.add(32).cast::<u64>().write(0);
        Val(NONE_EXPRESSION as u64).write(cell.add(40));
    }
    #[inline(always)]
    pub unsafe fn initializer(&mut self, t: usize) {
        let end = self.end(t) - 1;
        let cell = self.m.lists.last::<DECLARATORS>(self.around(t));
        set_end(cell, self.to(end));
        self.take(t, cell.add(40));
    }

    /// Behind `export default` declarations have other numbers.
    #[inline(always)]
    pub unsafe fn declared(&mut self, s: usize, tag: u8, by_default: u8, node: *mut u8) {
        let tag = if self.is_front(s.wrapping_sub(1), EXPORT_DEFAULT) { by_default } else { tag };
        self.statement(s, tag, node);
    }

    /// `export default ..`, `export` in front of a declaration. The other forms stand in `modules.rs`.
    pub unsafe fn export(&mut self, t: usize) {
        let node = self.node(32);
        let next = *self.role.add(t + 1);
        self.head(node, t, 0, id(t, 2), 0);
        if next != EXPORT_DEFAULT {
            self.statement(t, statement::EXPORT, node);
            return self.contains(t, node, node.add(16));
        }
        self.statement(t, statement::EXPORT_DEFAULT, node);
        if matches!(*self.role.add(t + 2), FN_DECL | CLASS_DECL) || self.is(t + 2, ASYNC) && self.is(t + 3, FN_DECL) {
            return self.contains(t, node, node.add(16));
        }
        let e = self.end(t + 1);
        set_end(node, self.statement_end(e));
        self.take(t + 1, node.add(16));
    }

    /// The bytes of strings at the start of a function or program, which are no statements. Their roles say so.
    #[cold]
    #[inline(never)]
    pub unsafe fn directives(&mut self, first: usize, to: *mut u8) {
        let mut t = first;
        let mut count = 0;
        while self.is(t, DIRECTIVE) {
            count += 1;
            t += 1 + self.is(t + 1, SEMI) as usize;
        }
        self.leaves_until(t);
        let list = self.space(80 * count);
        t = first;
        for i in 0..count {
            let x = list.add(80 * i);
            self.head(x, t, self.statement_end(t + 1), id(t, 1), 0);
            Self::copy::<6>((*self.val.add(t)).node(), x.add(16));
            let text = &self.input.text[self.from(t) as usize + 1..self.to(t) as usize - 1];
            x.add(64).cast::<oxc_str::Str>().write(oxc_str::Str::from(text));
            t += 1 + self.is(t + 1, SEMI) as usize;
        }
        ast_common::raw::vector(to, list, count, self.arena);
    }
}

/// The role of a string that is a directive, a number that the automaton does not use.
pub const DIRECTIVE: u8 = 3;
/// Gives the strings from token `t` on, the first one of a body, their role.
#[cold]
#[inline(never)]
pub unsafe fn mark_directives(kinds: *const u8, key: *const u8, role: *mut u8, mut t: usize) {
    while *kinds.add(t) == k::String && *role.add(t) == LIT && *key.add(t + 1) & 15 <= 1 {
        *role.add(t) = DIRECTIVE;
        t += 1 + (*role.add(t + 1) == SEMI) as usize;
    }
}

const _: () = assert!(size_of::<CatchParameter>() == 40);
