//! Statements with a keyword, and what declares variables.
//!
//! These handlers run ahead of the loops, in the order of the tokens. All closers are known, so that a keyword knows where everything is: it makes its node,
//! gives away the places for whatever stands behind its tokens, and leaves its value at its first token. The loops put it into the list or the place in front
//! of it.
use super::builder::*;
use super::lanes::*;
use super::lists::*;
use crate::nodes::*;
use ast_common::kinds as k;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, set_end, vector};
use joined::lean::Nodes;
use joined::roles::*;
use joined::simd::{likely, unlikely};
use oxc_ast::ast::*;

/// How many statements may stand inside of each other without a bracket. More are left to another parser.
const NESTED: usize = 256;

impl Builder<'_, '_, '_> {
    // ---- where statements end ----

    /// The last token of the statement that begins with token `s`.
    #[inline(always)]
    pub unsafe fn last(&mut self, s: usize) -> usize {
        // Nearly all of those that somebody asks for
        if likely(self.is(s, BLOCK)) { self.closer(s) } else { self.last_of_any(s, NESTED) }
    }
    #[inline(never)]
    unsafe fn last_of_any(&mut self, mut s: usize, nested: usize) -> usize {
        loop {
            self.patience -= 1;
            if self.patience < 0 || nested == 0 {
                self.patience = -1;
                return s;
            }
            match *self.role.add(s) {
                BLOCK => return self.closer(s),
                EMPTY => return s,
                IF => {
                    let x = self.closer(s + 1) + 1;
                    let x = self.last_of_any(x, nested - 1);
                    if !self.is(x + 1, ELSE) {
                        return x;
                    }
                    s = x + 2;
                }
                FOR => s = self.closer(s + 1 + self.is(s + 1, FOR_AWAIT) as usize) + 1,
                WHILE | WITH => s = self.closer(s + 1) + 1,
                LABEL => s += 2,
                DO => {
                    let x = self.last_of_any(s + 1, nested - 1);
                    if self.patience < 0 {
                        return x;
                    }
                    return self.end_of_do(x + 1);
                }
                TRY => return self.end_of_try(s),
                SWITCH => {
                    let head = self.closer(s + 1);
                    return self.closer(head + 1);
                }
                ASYNC | ASYNC_DECL if self.is(s + 1, FN_DECL) => s += 1,
                FN_DECL => {
                    let parameters = self.closer(self.parenthesis(s));
                    return self.closer(parameters + 1);
                }
                CLASS_DECL => {
                    let mut x = s + 1;
                    while !self.is(x, CLASS_BODY) {
                        x = self.over(x);
                    }
                    return self.closer(x);
                }
                _ => {
                    let e = self.stop(s);
                    return e - !self.is(e, SEMI) as usize;
                }
            }
        }
    }
    /// The token behind `x`, or behind its bracket.
    #[inline(always)]
    pub unsafe fn over(&self, x: usize) -> usize {
        if *self.depth.add(x) > *self.depth.add(x).sub(1) { self.closer(x) + 1 } else { x + 1 }
    }
    /// The last token of a `do` whose `while` is token `x`.
    unsafe fn end_of_do(&self, x: usize) -> usize {
        let c = self.closer(x + 1);
        c + self.is(c + 1, SEMI) as usize
    }
    unsafe fn end_of_try(&self, t: usize) -> usize {
        let mut c = self.closer(t + 1);
        if self.is(c + 1, CATCH) {
            let mut body = c + 2;
            if self.is(body, CATCH_HEAD) {
                body = self.closer(body) + 1;
            }
            c = self.closer(body);
        }
        if self.is(c + 1, FINALLY) { self.closer(c + 2) } else { c }
    }
    /// The last token of the statement at token `t`, which ends with the one that begins with token `s`. A chain of them is walked through only once.
    #[inline(always)]
    unsafe fn last_with(&mut self, t: usize, s: usize) -> usize {
        let d = self.around(t);
        let known = self.frame(d).known;
        let last = if known.0 as usize == t { known.1 as usize } else { self.last(s) };
        self.frame(d).known = (s as u32, last as u32);
        last
    }

    // ---- with others inside ----

    /// The parenthesis at token `t` behind a keyword: what stands in it goes to `test`, the statement behind it to `body`, whose first token this returns.
    #[inline(always)]
    unsafe fn headed(&mut self, t: usize, test: *mut u8, body: *mut u8) -> usize {
        let c = self.closer(t);
        *self.role.add(c) = HEAD_END;
        self.take(t, test);
        self.take(c, body);
        c + 1
    }
    #[inline(always)]
    pub unsafe fn conditional_statement(&mut self, t: usize) {
        let node = self.node(64);
        let s = self.headed(t + 1, node.add(16), node.add(32));
        Val(NONE_STATEMENT as u64).write(node.add(48));
        let mut last = self.last(s);
        if self.is(last + 1, ELSE) {
            self.take(last + 1, node.add(48));
            last = self.last_with(t, last + 2);
        }
        self.head(node, t, self.to(last), id(t, 2), 0);
        self.put(t, Val::new(statement::IF, node));
    }
    /// `while (a) b`, `with (a) b`
    pub unsafe fn while_or_with(&mut self, t: usize, tag: u8, small: u32) {
        let node = self.node(48);
        let s = self.headed(t + 1, node.add(16), node.add(32));
        let last = self.last_with(t, s);
        self.head(node, t, self.to(last), id(t, 2), small);
        self.put(t, Val::new(tag, node));
    }
    /// `do a while (b)`
    pub unsafe fn do_statement(&mut self, t: usize) {
        let node = self.node(48);
        let x = self.last(t + 1) + 1;
        if self.patience < 0 {
            return;
        }
        self.head(node, t, self.to(self.end_of_do(x)), id(t, 2), 0);
        self.put(t, Val::new(statement::DO_WHILE, node));
        self.take(t, node.add(16));
        self.take(x + 1, node.add(32));
    }
    pub unsafe fn for_statement(&mut self, t: usize) {
        let head = t + 1 + self.is(t + 1, FOR_AWAIT) as usize;
        let e = self.ast.find(head + 1, self.deep(head) as u8, 1);
        let (tag, body, size) = match *self.role.add(e) {
            FOR_SEMI => (statement::FOR, 64, 80),
            FOR_OF => (statement::FOR_OF, 48, 72),
            _ => (statement::FOR_IN, 48, 64),
        };
        let node = self.node(size);
        let first = node.add(16);
        self.take_if_any(head, first);
        self.take_if_any(e, node.add(32));
        if tag == statement::FOR {
            let second = self.end(e);
            self.take_if_any(second, node.add(48));
        } else {
            if !self.is(head + 1, VAR) {
                self.assigned_to(first);
            }
            if tag == statement::FOR_OF {
                node.add(64).cast::<u64>().write((head != t + 1) as u64);
            }
        }
        let c = self.closer(head);
        *self.role.add(c) = HEAD_END;
        self.take(c, node.add(body));
        let last = self.last_with(t, c + 1);
        self.head(node, t, self.to(last), id(t, 2), NO_SCOPE);
        self.put(t, Val::new(tag, node));
    }
    /// An expression that may be missing, so that a semicolon or closer follows.
    unsafe fn take_if_any(&mut self, t: usize, to: *mut u8) {
        if self.level(t + 1) > 1 {
            self.take(t, to);
        } else {
            Val(NONE_EXPRESSION as u64).write(to);
        }
    }
    /// `a: b`
    pub unsafe fn label(&mut self, t: usize) {
        let node = self.node(64);
        let last = self.last_with(t, t + 2);
        self.head(node, t, self.to(last), id(t, 2), 0);
        Self::copy::<4>((*self.val.add(t)).node(), node.add(16));
        self.put(t, Val::new(statement::LABELED, node));
        self.take(t + 1, node.add(48));
    }
    pub unsafe fn switch(&mut self, t: usize) {
        let body = self.closer(t + 1) + 1;
        let c = self.closer(body);
        let node = self.node(56);
        self.head(node, t, self.to(c), id(t, 2), NO_SCOPE);
        self.put(t, Val::new(statement::SWITCH, node));
        self.take(t + 1, node.add(16));
        let (d, end, nowhere) = (self.deep(body), self.to(c - 1), self.scratch());
        self.m.lists.open::<CASES>(d, node.add(32));
        let f = self.frame(d);
        (f.case, f.last) = (nowhere, end);
    }
    /// `case a:`, `default:`
    pub unsafe fn case(&mut self, t: usize) {
        let d = self.around(t);
        let cell = self.m.lists.cell::<CASES>(d);
        let before = self.to(t - 1);
        let f = self.frame(d);
        let last = f.last;
        set_end(f.case, before);
        f.case = cell;
        self.head(cell, t, last, id(t, 2), 0);
        self.empty(cell.add(32));
        let colon = if self.is(t, CASE) {
            self.take(t, cell.add(16));
            self.closer(t)
        } else {
            Val(NONE_EXPRESSION as u64).write(cell.add(16));
            t + 1
        };
        *self.place.add(colon) = cell.add(32);
    }

    // ---- try ----

    /// The braces at token `t`, whose node is no statement: the pointer to it goes to `to`. Returns the closer.
    unsafe fn part_of_try(&mut self, t: usize, to: *mut u8) -> usize {
        let c = self.closer(t);
        let node = self.node(40);
        self.head(node, t, self.to(c), id(t, 2), NO_SCOPE);
        to.cast::<*mut u8>().write(node);
        *self.role.add(t) = TRY_BLOCK;
        *self.place.add(t) = node.add(16);
        c
    }
    pub unsafe fn attempt(&mut self, t: usize) {
        let node = self.node(40);
        self.head(node, t, self.to(self.end_of_try(t)), id(t, 2), 0);
        node.add(24).cast::<[u64; 2]>().write([0; 2]);
        self.put(t, Val::new(statement::TRY, node));
        self.part_of_try(t + 1, node.add(16));
        let d = self.around(t);
        self.frame(d).attempt = node;
    }
    pub unsafe fn catch(&mut self, t: usize) {
        let node = self.node(64);
        let mut body = t + 1;
        if self.is(body, CATCH_HEAD) {
            let c = self.closer(body);
            self.head(node.add(16), t + 2, self.to(c - 1), id(t + 2, 3), 0);
            node.add(48).cast::<u64>().write(0);
            self.take_bound(body, node.add(32));
            body = c + 1;
        } else {
            Self::copy::<5>(self.m.blank.catch.as_ptr().cast(), node.add(16));
        }
        let c = self.part_of_try(body, node.add(56));
        self.head(node, t, self.to(c), id(t, 2), NO_SCOPE);
        let d = self.around(t);
        self.frame(d).attempt.add(24).cast::<*mut u8>().write(node);
    }
    pub unsafe fn finally(&mut self, t: usize) {
        let d = self.around(t);
        let to = self.frame(d).attempt.add(32);
        self.part_of_try(t + 1, to);
    }

    // ---- simple ones ----

    #[inline(always)]
    unsafe fn leaf_statement(&mut self, t: usize, tag: u8, end: u32) {
        let node = self.node(16);
        self.head(node, t, end, id(t, 2), 0);
        self.put(t, Val::new(tag, node));
    }
    pub unsafe fn empty_statement(&mut self, t: usize) {
        if self.in_class(t) {
            *self.role.add(t) = IGNORED;
        } else {
            self.leaf_statement(t, statement::EMPTY, self.to(t));
        }
    }
    pub unsafe fn debugger(&mut self, t: usize) {
        self.leaf_statement(t, statement::DEBUGGER, self.statement_end(t + 1));
    }
    /// `return a`, `throw a`
    #[inline(always)]
    pub unsafe fn return_or_throw(&mut self, t: usize, tag: u8) {
        let e = self.end(t);
        let node = self.node(32);
        self.head(node, t, self.statement_end(e), id(t, 2), 0);
        self.put(t, Val::new(tag, node));
        if e == t + 1 {
            Val(NONE_EXPRESSION as u64).write(node.add(16));
        } else {
            self.take(t, node.add(16));
        }
    }
    /// `break`, `continue`
    pub unsafe fn jump(&mut self, t: usize, tag: u8) {
        // Behind the end of a line a name is another statement.
        let to = self.is(t + 1, LABEL) && self.level(t + 1) != 1;
        let node = self.node(48);
        self.head(node, t, self.statement_end(t + 1 + to as usize), id(t, 2), 0);
        let mut label = self.m.blank.label.as_ptr().cast::<u8>();
        if to {
            label = (*self.val.add(t + 1)).node();
            *self.role.add(t + 1) = IGNORED;
        }
        Self::copy::<4>(label, node.add(16));
        self.put(t, Val::new(tag, node));
    }

    // ---- declarations ----

    #[inline(always)]
    pub unsafe fn variables(&mut self, t: usize) {
        let e = self.end(t);
        let node = self.node(40);
        self.head(node, t, self.statement_end(e), id(t, 2), variable_kind(*self.kinds.add(t)));
        let tag = match self.behind(t, FOR_HEAD) {
            false => statement::VARIABLES,
            _ if self.is(e, FOR_SEMI) => expression::INIT_VARIABLES,
            _ => target::VARIABLES,
        };
        self.put(t, Val::new(tag, node));
        self.m.lists.open::<DECLARATORS>(self.around(t), node.add(16));
        self.declarator(t);
    }
    /// The variable or pattern behind token `t`, a comma or `var`.
    #[inline(always)]
    pub unsafe fn declarator(&mut self, t: usize) {
        let cell = self.m.lists.cell::<DECLARATORS>(self.around(t));
        let equals = self.bound_last(t + 1) + 1;
        Val(NONE_EXPRESSION as u64).write(cell.add(40));
        let mut e = equals;
        if likely(self.is(equals, INIT)) {
            self.take(equals, cell.add(40));
            e = self.end(equals);
        }
        self.head(cell, t + 1, self.to(e - 1), id(t + 1, 3), 0);
        self.take_bound(t, cell.add(16));
        cell.add(32).cast::<u64>().write(0);
    }
    /// The last token of the name or pattern at token `t`.
    #[inline(always)]
    pub unsafe fn bound_last(&self, t: usize) -> usize {
        if likely(self.is(t, BIND)) { t } else { self.closer(t) }
    }
    /// Behind `export default` declarations have other numbers.
    #[inline(always)]
    pub unsafe fn declared(&mut self, s: usize, tag: u8, by_default: u8, node: *mut u8) {
        let tag = if self.behind(s, EXPORT_DEFAULT) { by_default } else { tag };
        self.put(s, Val::new(tag, node));
    }
    /// `export default ..`, `export` in front of a declaration. The other forms stand in `modules.rs`.
    pub unsafe fn export(&mut self, t: usize) {
        let by_default = self.is(t + 1, EXPORT_DEFAULT);
        let s = t + 1 + by_default as usize;
        let node = self.node(32);
        let declares = !by_default || matches!(*self.role.add(s), FN_DECL | CLASS_DECL) || self.is(s, ASYNC) && self.is(s + 1, FN_DECL);
        let end = if declares {
            let last = self.last(s);
            self.to(last)
        } else {
            let e = self.end(t + 1);
            self.statement_end(e)
        };
        self.head(node, t, end, id(t, 2), 0);
        self.put(t, Val::new(if by_default { statement::EXPORT_DEFAULT } else { statement::EXPORT }, node));
        self.take(s - 1, node.add(16));
    }

    /// The strings from token `s` on, the first of a function or program, that are no statements. Their vector goes to `to`. Returns the token behind them.
    #[inline(always)]
    pub unsafe fn directives(&mut self, s: usize, to: *mut u8) -> usize {
        if unlikely(*self.kinds.add(s) == k::String) {
            return self.some_directives(s, to);
        }
        self.empty(to);
        s
    }
    #[cold]
    #[inline(never)]
    unsafe fn some_directives(&mut self, first: usize, to: *mut u8) -> usize {
        let (mut e, mut count) = (first, 0);
        while *self.kinds.add(e) == k::String && self.is(e, LIT) && self.level(e + 1) <= 1 {
            e += 1 + self.is(e + 1, SEMI) as usize;
            count += 1;
        }
        self.leaves_until(e);
        let list = self.space(80 * count);
        let mut s = first;
        for i in 0..count {
            let x = list.add(80 * i);
            self.head(x, s, self.statement_end(s + 1), id(s, 1), 0);
            Self::copy::<6>((*self.val.add(s)).node(), x.add(16));
            let text = &self.input.text[self.from(s) as usize + 1..self.to(s) as usize - 1];
            x.add(64).cast::<oxc_str::Str>().write(oxc_str::Str::from(text));
            s += 1 + self.is(s + 1, SEMI) as usize;
        }
        vector(to, list, count, self.arena);
        for s in first..e {
            *self.role.add(s) = IGNORED;
        }
        e
    }
}

const _: () = assert!(size_of::<CatchParameter>() == 40);
