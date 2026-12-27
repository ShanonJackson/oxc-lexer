//! Statements.
//!
//! The pass from right to left makes the nodes of all statements but the ones that are expressions, and gives them what they have in parentheses. Where they
//! belong is the matter of the last pass, from left to right: a statement is an element of the list at its depth, unless `if (..)`, `else`, a loop or a label
//! in front of it has asked for it. Those end with what they contain. They wait, by depth, until the next element of the list comes, or the closer.
use super::builder::*;
use super::lanes::{CONTAINS, SEMICOLON};
use super::lists::BODIES;
use crate::nodes::*;
use crate::uniform::lanes::list;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, head, set_end};
use joined::lean::Nodes;
use joined::roles::*;
use joined::simd::{likely, unlikely};

const NOTHING: Val = Val(0);

/// What is open at one depth.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Frame {
    /// The field that takes the next statement, if this is no element of a list: the body of a loop, say.
    field: *mut u8,
    /// The `case` whose statements are being read.
    case: *mut u8,
    /// Where the last statement ends.
    last: u32,
    /// So many of the last `opens` end with it.
    open: u32,
    /// So many of the last `cases` belong to this `switch`.
    cases: u32,
}
impl Default for Frame {
    fn default() -> Self {
        Self { field: std::ptr::null_mut(), case: std::ptr::null_mut(), last: 0, open: 0, cases: 0 }
    }
}
/// A statement that contains others and ends with the last one.
#[derive(Clone, Copy)]
pub struct Open {
    node: *mut u8,
    /// The tag of a statement; `else` makes an `if` something else.
    tag: u8,
}

/// Where the statement lies that ends another one, by the tag of this one.
static BODY: [u8; 256] = {
    let mut t = [0; 256];
    t[statement::IF as usize] = 32;
    t[statement::FOR as usize] = 64;
    t[statement::FOR_IN as usize] = 48;
    t[statement::FOR_OF as usize] = 48;
    t[statement::WHILE as usize] = 32;
    t[statement::WITH as usize] = 32;
    t[statement::DO_WHILE as usize] = 16;
    t[statement::LABELED as usize] = 48;
    t
};
fn finished(tag: u8, node: *mut u8) -> Val {
    Val(Val::new(tag, node).0 | STATEMENT)
}

/// From right to left: the nodes.
impl Builder<'_, '_, '_> {
    // ---- declarations ----

    /// `var a = b, c`: with all of its declarators, which lie behind it.
    #[inline(always)]
    pub unsafe fn variables(&mut self, t: usize) {
        let waiting = self.m.fresh.len();
        let mut counted = false;
        'again: loop {
            let node = self.bump;
            let v = finished(statement::VARIABLES, node);
            let mut x = node.add(40);
            // The keyword or a comma
            let mut j = t;
            let end = loop {
                if unlikely(j >= self.to) && !counted {
                    // The tokens of this block pay for the others.
                    counted = true;
                    let more = 56 * self.declarators(j);
                    if (self.room as usize - x as usize) < more + (t - self.from) * MOST_OF_NODES + 1024 {
                        self.m.fresh.truncate(waiting);
                        self.grow(more);
                        continue 'again;
                    }
                }
                let s = j + 1;
                x.add(32).cast::<u64>().write(0);
                self.none(x.add(40));
                let mut e = s + 1;
                if likely(self.is(s, BIND) && s < self.to) {
                    self.value(s).with_tag(target::BOUND_NAME).write(x.add(16));
                } else {
                    e = if self.is(s, BIND) { e } else { self.closer(s) + 1 };
                    self.want(e, x.add(16), How::Bound, NOTHING);
                }
                let with_value = self.is(e, INIT);
                let front = e;
                if with_value {
                    e = self.end(front);
                }
                self.head(x, s, self.to(e - 1), id(s, 3), 0);
                let more = self.is(e, DSEP);
                if with_value {
                    self.want(e, x.add(40), How::Plain, if more { NOTHING } else { v });
                } else if !more {
                    self.give(e - 1, v, 0);
                }
                x = x.add(56);
                if !more {
                    break e;
                }
                j = e;
            };
            self.head(node, t, self.statement_end(end), id(t, 2), variable_kind(self.kind(t)));
            self.vector(node.add(16), node.add(40), (x as usize - node as usize - 40) / 56);
            debug_assert!(x <= self.room);
            self.bump = x;
            return;
        }
    }
    /// How many declarators follow from the comma `j` on.
    #[cold]
    unsafe fn declarators(&mut self, mut j: usize) -> usize {
        let mut count = 1;
        loop {
            let mut e = if self.is(j + 1, BIND) { j + 2 } else { self.closer(j + 1) + 1 };
            if self.is(e, INIT) {
                e = self.end(e);
            }
            if !self.is(e, DSEP) {
                return count;
            }
            count += 1;
            j = e;
        }
    }

    /// `export default ..`, `export` in front of a declaration. The other forms stand in `modules.rs`.
    pub unsafe fn export(&mut self, t: usize) {
        let next = self.role(t + 1);
        match next {
            EXPORT_SPECS => return self.export_list(t),
            STAR => return self.export_all(t),
            _ => {}
        }
        let by_default = next == EXPORT_DEFAULT;
        let s = t + 1 + by_default as usize;
        let f = s + self.is(s, ASYNC) as usize;
        let e = if self.is(f, FN_DECL) {
            let name = f + 1 + self.is(f + 1, FN_STAR) as usize;
            let open = name + self.is(name, BIND) as usize;
            let body = self.closer(open) + 1;
            self.closer(body) + 1
        } else if self.is(s, CLASS_DECL) {
            let body = self.class_body(s + 1);
            self.closer(body) + 1
        } else {
            // Of `var` or `default`
            self.end(t + 1)
        };
        let node = self.node(32);
        let declared = matches!(self.role(f), FN_DECL | CLASS_DECL);
        self.head(node, t, if declared { self.to(e - 1) } else { self.statement_end(e) }, id(t, 2), 0);
        let (tag, how) = if by_default { (statement::EXPORT_DEFAULT, How::Default) } else { (statement::EXPORT, How::Declaration) };
        self.want(e, node.add(16), how, finished(tag, node));
    }

    // ---- statements that contain others: only the parts in parentheses ----

    #[inline(always)]
    pub unsafe fn conditional_statement(&mut self, t: usize) {
        let c = self.closer(t + 1);
        let node = self.node(64);
        self.head(node, t, 0, id(t, 2), 0);
        Val(NONE_STATEMENT as u64).write(node.add(48));
        self.set(t, Val::new(statement::IF, node));
        self.want(c, node.add(16), How::Plain, NOTHING);
    }
    /// `while (a) b`, `with (a) b`
    pub unsafe fn while_or_with(&mut self, t: usize, tag: u8) {
        let c = self.closer(t + 1);
        let node = self.node(48);
        self.head(node, t, 0, id(t, 2), NO_SCOPE);
        self.set(t, Val::new(tag, node));
        self.want(c, node.add(16), How::Plain, NOTHING);
    }
    pub unsafe fn do_statement(&mut self, t: usize) {
        let node = self.node(48);
        self.head(node, t, 0, id(t, 2), 0);
        self.set(t, Val::new(statement::DO_WHILE, node));
    }
    /// The `while` of a `do`, which ends with the parenthesis or a semicolon behind it.
    pub unsafe fn do_while(&mut self, t: usize) {
        let c = self.closer(t + 1);
        if self.is(c + 1, SEMI) {
            *self.role.add(c + 1) = IGNORED;
        }
        self.list(c, std::ptr::null_mut(), ITEM | TAKEN, NOTHING);
    }
    pub unsafe fn label(&mut self, t: usize) {
        let node = self.node(64);
        self.head(node, t - 1, 0, id(t, 2), 0);
        Self::copy::<4>(self.value(t - 1).node(), node.add(16));
        self.set(t, Val::new(statement::LABELED, node));
    }
    pub unsafe fn for_statement(&mut self, t: usize) {
        let open = t + 1 + self.is(t + 1, FOR_AWAIT) as usize;
        let c = self.closer(open);
        // The first `;`, or `in`, or `of`
        let e = self.ast.find(open + 1, *self.depth.add(open), 1);
        let of = self.is(e, FOR_OF);
        if self.is(e, FOR_SEMI) {
            let node = self.node(80);
            self.head(node, t, 0, id(t, 2), NO_SCOPE);
            self.set(t, Val::new(statement::FOR, node));
            let second = self.end(e);
            for (from, to, field) in [(open, e, 16), (e, second, 32), (second, c, 48)] {
                if to == from + 1 {
                    self.none(node.add(field));
                } else {
                    self.want(to, node.add(field), How::Init, NOTHING);
                }
            }
        } else {
            let node = self.node(72);
            self.head(node, t, 0, id(t, 2), NO_SCOPE);
            node.add(64).cast::<u64>().write((open != t + 1) as u64);
            self.set(t, Val::new(if of { statement::FOR_OF } else { statement::FOR_IN }, node));
            self.want(e, node.add(16), How::Each, NOTHING);
            self.want(c, node.add(32), How::Plain, NOTHING);
        }
    }
    /// `case a:`, `default:`. The node moves when the `switch` ends.
    #[inline(always)]
    pub unsafe fn case(&mut self, t: usize) {
        let node = self.node(56);
        self.head(node, t, 0, id(t, 2), 0);
        self.set(t, Val::new(0, node));
        if self.is(t, CASE) {
            let c = self.closer(t);
            self.want(c, node.add(16), How::Plain, NOTHING);
        } else {
            self.none(node.add(16));
        }
    }

    // ---- others ----

    pub unsafe fn switch(&mut self, t: usize) {
        let c = self.closer(t + 1);
        let end = self.closer(c + 1);
        let node = self.node(56);
        self.head(node, t, self.to(end), id(t, 2), NO_SCOPE);
        self.want(c, node.add(16), How::Plain, NOTHING);
        self.list(end, node.add(32), STATEMENTS | NO_SEMICOLON | ITEM | CASES, finished(statement::SWITCH, node));
    }
    pub unsafe fn empty_statement(&mut self, t: usize) {
        if self.frame(t) == CLASS_BODY {
            *self.closes.wrapping_add(t) |= TAKEN;
            return;
        }
        self.leaf(t, statement::EMPTY);
    }
    pub unsafe fn debugger(&mut self, t: usize) {
        self.leaf(t, statement::DEBUGGER);
    }
    unsafe fn leaf(&mut self, t: usize, tag: u8) {
        let node = self.node(16);
        self.head(node, t, self.to(t), id(t, 2), 0);
        self.set(t, finished(tag, node));
    }
    /// `break`, `continue`
    #[inline(always)]
    pub unsafe fn jump(&mut self, t: usize, tag: u8) {
        // Behind the end of a line a name is another statement.
        let to = self.is(t + 1, LABEL) && self.level(t + 1) != 1;
        let node = self.node(48);
        self.head(node, t, 0, id(t, 2), 0);
        let from = if to { self.value(t + 1).node().cast_const() } else { self.m.blank.label.as_ptr().cast() };
        Self::copy::<4>(from, node.add(16));
        self.give(t + to as usize, finished(tag, node), 0);
    }
    /// `try { a } catch (b) { c } finally { d }`
    pub unsafe fn attempt(&mut self, t: usize) {
        let node = self.node(40);
        node.add(24).cast::<[u64; 2]>().write([0; 2]);
        let mut c = self.closer(t + 1);
        // The block that ends last takes the whole along.
        let mut field = node.add(16);
        let next = c + 1;
        if self.is(next, CATCH) {
            self.want(next, field, How::Block, NOTHING);
            let clause = self.node(64);
            node.add(24).cast::<*mut u8>().write(clause);
            let mut open = next + 1;
            if self.is(open, CATCH_HEAD) {
                let end = self.closer(open);
                self.head(clause.add(16), open + 1, self.to(end - 1), id(open + 1, 3), 0);
                clause.add(48).cast::<u64>().write(0);
                self.want(end, clause.add(32), How::Bound, NOTHING);
                open = end + 1;
            } else {
                Self::copy::<5>(self.m.blank.catch.as_ptr().cast(), clause.add(16));
            }
            c = self.closer(open);
            self.head(clause, next, self.to(c), id(next, 2), NO_SCOPE);
            field = clause.add(56);
        }
        if self.is(c + 1, FINALLY) {
            self.want(c + 1, field, How::Block, NOTHING);
            field = node.add(32);
            c = self.closer(c + 2);
        }
        self.head(node, t, self.to(c), id(t, 2), 0);
        self.want(c + 1, field, How::LastBlock, finished(statement::TRY, node));
    }
}

/// From left to right: where they belong.
impl Builder<'_, '_, '_> {
    #[inline(always)]
    unsafe fn at(&mut self, d: usize) -> *mut Frame {
        (&raw mut *self.m.frames).cast::<Frame>().add(d)
    }
    #[inline(never)]
    pub unsafe fn statements(&mut self) {
        let from = self.from;
        let words = (self.to - from).div_ceil(64);
        let masks = &*std::ptr::slice_from_raw_parts(self.m.masks.as_ptr(), words);
        let events = self.m.events.as_mut_ptr();
        let end = list(masks, |m| m.statements, from, events);
        let mut p = events.cast_const();
        let (val, spans, depth, closes, flags) = (self.val, self.spans, self.depth, self.closes, self.flags);
        let (frames, streams) = (self.at(0), self.m.lists.stream(0, BODIES));
        let mut bump = self.bump;
        while p < end {
            let x = *p as usize;
            p = p.add(1);
            let (c, f) = (*closes.wrapping_add(x), *flags.wrapping_add(x));
            if unlikely(c & (STATEMENTS | TAKEN) | f & CONTAINS != 0) {
                let ends = masks.get_unchecked((x - from) / 64).items >> (x % 64) & 1 != 0;
                self.around(x, c, f);
                if !ends {
                    continue;
                }
            }
            // Its value ends in front of the semicolon.
            let semicolon = (f & SEMICOLON != 0) as usize;
            let v = *val.wrapping_add(x - semicolon);
            let end = *spans.add(2 * x + 1);
            // Around an expression there is another node. Its id is that of the semicolon, or of a token behind the program.
            let node = bump;
            soon(node);
            let (inner, is_statement) = (plain(v), v.0 >> 63);
            head(node, inner.start(), end, id(x + (self.n + 1) * (1 - semicolon), 1), 0);
            v.write(node.add(16));
            bump = node.add(32 - 32 * is_statement as usize);
            let v = std::hint::select_unpredictable(is_statement != 0, inner, Val::new(statement::EXPRESSION, node));
            set_end(v.node(), end);
            let d = *depth.add(x) as usize;
            let frame = &mut *frames.add(d);
            if unlikely(frame.field as usize | frame.open as usize != 0) {
                self.put(d, v);
            } else {
                let s = &mut *streams.add(3 * d);
                if unlikely(s.next == s.end) {
                    self.m.lists.grow(s, 1);
                }
                v.write(s.next);
                s.next = s.next.add(16);
            }
            frame.last = end;
        }
        debug_assert!(bump <= self.room);
        self.bump = bump;
    }
    /// Token `x` ends a list of statements, or begins one that contains the next ones, or ends a `do`.
    #[inline(never)]
    unsafe fn around(&mut self, x: usize, closes: u8, flags: u8) {
        if closes & STATEMENTS != 0 {
            self.leave(self.deep(x) + 1, x, closes);
        } else if flags & CONTAINS != 0 {
            self.container(x);
        } else if closes & ITEM != 0 {
            self.end_of_do(x, self.deep(x));
        }
    }
    /// Puts a statement at depth `d` where it belongs.
    unsafe fn put(&mut self, d: usize, v: Val) {
        let f = self.at(d);
        let field = (*f).field;
        if likely(field.is_null()) {
            self.close(f);
            let cell = self.m.lists.cell(d, BODIES);
            v.write(cell);
        } else {
            (*f).field = std::ptr::null_mut();
            v.write(field);
        }
    }
    /// Ends the statements around the last one.
    #[inline(always)]
    unsafe fn close(&mut self, f: *mut Frame) {
        while (*f).open != 0 {
            let Some(x) = self.m.opens.pop() else { return };
            set_end(x.node, (*f).last);
            (*f).open -= 1;
        }
    }
    /// Ends the list at depth `d`, whose closer is `x`.
    #[inline(always)]
    unsafe fn leave(&mut self, d: usize, x: usize, closes: u8) {
        let f = self.at(d);
        self.close(f);
        let to = *self.ends(x);
        if unlikely(closes & KIND == CASES) {
            return self.end_of_switch(d, x, to);
        }
        self.m.lists.close(d, BODIES, to);
    }
    /// Token `t` begins a statement whose last part comes next.
    #[inline(always)]
    unsafe fn container(&mut self, t: usize) {
        match self.role(t) {
            ELSE => self.alternative(t),
            CASE | DEFAULT_CASE => self.next_case(t),
            _ => {
                let v = self.value(t);
                let d = self.deep(t);
                self.put(d, v);
                self.m.opens.push(Open { node: v.node(), tag: v.tag() });
                let f = self.at(d);
                (*f).open += 1;
                (*f).field = v.node().add(BODY[v.tag() as usize] as usize);
            }
        }
    }
    unsafe fn alternative(&mut self, t: usize) {
        let f = self.at(self.deep(t));
        while (*f).open != 0 {
            let Some(x) = self.m.opens.last_mut() else { return };
            if x.tag == statement::IF {
                x.tag = 0;
                (*f).field = x.node.add(48);
                return;
            }
            set_end(x.node, (*f).last);
            self.m.opens.pop();
            (*f).open -= 1;
        }
    }
    /// The closer `x` of `do .. while (a)`
    unsafe fn end_of_do(&mut self, x: usize, d: usize) {
        let f = self.at(d);
        while (*f).open != 0 {
            let Some(o) = self.m.opens.pop() else { return };
            (*f).open -= 1;
            if o.tag == statement::DO_WHILE {
                self.value(x - 1).write(o.node.add(32));
                (*f).last = self.to(x + self.is(x + 1, IGNORED) as usize);
                return set_end(o.node, (*f).last);
            }
            set_end(o.node, (*f).last);
        }
    }

    // ---- switch ----

    unsafe fn next_case(&mut self, t: usize) {
        let d = *self.depth.add(t).sub(1) as usize;
        let f = self.at(d);
        self.close(f);
        self.end_of_case(d, t);
        let node = self.value(t).node();
        (*f).case = node;
        (*f).cases += 1;
        self.m.cases.push(node);
    }
    /// The statements of the last `case` end in front of token `x`.
    unsafe fn end_of_case(&mut self, d: usize, x: usize) {
        let node = (*self.at(d)).case;
        if !node.is_null() {
            self.m.lists.close(d, BODIES, node.add(32));
            set_end(node, self.to(x - 1));
        }
    }
    unsafe fn end_of_switch(&mut self, d: usize, x: usize, to: *mut u8) {
        self.end_of_case(d, x);
        let f = self.at(d);
        let count = (*f).cases as usize;
        let list = self.space(56 * count.max(1));
        let first = self.m.cases.len() - count;
        for (i, node) in self.m.cases.drain(first..).enumerate() {
            Self::copy::<7>(node, list.add(56 * i));
        }
        self.vector(to, list, count);
        (*f).case = std::ptr::null_mut();
        (*f).cases = 0;
    }

    /// The end of the program, whose statements belong to `to`.
    pub unsafe fn end_of_program(&mut self, to: *mut u8) {
        let f = self.at(0);
        self.close(f);
        self.m.lists.close(0, BODIES, to);
        for i in 0..self.m.copies.len() {
            let (from, to) = self.m.copies[i];
            Self::copy::<2>(from, to);
        }
        self.m.deepest = self.deepest.min(DEPTHS - 1);
    }
}
