//! `/* @__PURE__ */` and `/* @__NO_SIDE_EFFECTS__ */`. What such a comment stands in front of follows from the lanes, before there are any nodes: a token of a
//! call, of `new` or of a function. When the block with that token has its nodes, the one that belongs to the token gets the mark.
use super::builder::*;
use ast_common::comments::{Marks, applied};
use ast_common::kinds::KwConst;
use joined::lean::Nodes;
use joined::read::RIGHT;
use joined::roles::*;
use oxc_ast::ast::*;

/// A node that will get a mark, by its token, and the field for it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Marked {
    pub token: u32,
    field: u32,
}
/// A function: the token whose turn makes its node, which is its keyword, the parenthesis of its parameters, or the arrow behind a single name; the token
/// behind the function; and whether it has an arrow.
struct Found {
    token: usize,
    end: usize,
    arrow: bool,
}

impl Builder<'_, '_, '_> {
    /// Finds all nodes that comments mean, and tells those comments.
    #[cold]
    #[inline(never)]
    pub unsafe fn find_marked(&mut self, marks: &Marks, comments: &mut [Comment]) {
        for m in &marks.list {
            let t = m.token as usize;
            // Behind `async` stands the rest of a function, nothing that begins there.
            if t >= self.n || self.behind(t, ASYNC) {
                continue;
            }
            if m.pure.1 != 0 {
                if let Some(call) = self.called(t) {
                    self.m.marked.push(Marked { token: call as u32, field: if self.is(call, CALL) { 13 } else { 12 } });
                    applied(comments, m.pure, CommentContent::Pure);
                }
            }
            if m.no_side_effects.1 != 0 {
                if let Some(f) = self.marked_function(t) {
                    self.m.marked.push(Marked { token: f.token as u32, field: if f.arrow { 57 } else { 92 } });
                    applied(comments, m.no_side_effects, CommentContent::NoSideEffects);
                }
            }
        }
        // The first one comes last.
        self.m.marked.sort_unstable_by(|a, b| b.cmp(a));
    }
    /// Marks the nodes of this block. At this time the place of their token still holds their address.
    #[inline(always)]
    pub unsafe fn mark_nodes(&mut self) {
        while let Some(&x) = self.m.marked.last() {
            if x.token as usize >= self.to {
                break;
            }
            self.m.marked.pop();
            *(*self.ends(x.token as usize)).add(x.field as usize) = 1;
        }
    }

    /// The last call in the operand that begins with token `t`, or its `new`. It may stand in parentheses, together with nothing else.
    unsafe fn called(&mut self, mut t: usize) -> Option<usize> {
        if self.behind(t, NEW) {
            return None;
        }
        // Where the parentheses close that everything has to fill
        let mut inside_of = None;
        loop {
            let mut found = None;
            // Behind the first part
            let mut j = match self.role(t) {
                REF | THIS | LIT | SUPER => t + 1,
                GROUP | ARRAY | OBJECT | TPL_HEAD => self.closer(t) + 1,
                META => t + 3,
                IMPORT_CALL => self.closer(t + 1) + 1,
                CLASS_EXPR => {
                    let body = self.class_body(t + 1);
                    self.closer(body) + 1
                }
                NEW => {
                    found = Some(t);
                    let e = self.end(t);
                    let mut p = t + 1;
                    while p < e && !self.is(p, NEWARGS) {
                        p = if self.ast.is_opener(p) { self.closer(p) + 1 } else { p + 1 };
                    }
                    if p < e { self.closer(p) + 1 } else { e }
                }
                ASYNC | FN_EXPR => match self.function_at(t) {
                    Some(f) if !f.arrow => f.end,
                    _ => return None,
                },
                _ => return None,
            };
            let mut group = self.is(t, GROUP);
            loop {
                match self.role(j) {
                    DOT => j += 2,
                    QDOT => j += 1 + self.is(j + 1, NAME) as usize,
                    INDEX => j = self.closer(j) + 1,
                    CALL => {
                        (found, group) = (Some(j), false);
                        j = self.closer(j) + 1;
                    }
                    TAGGED => {
                        (found, group) = (None, false);
                        j += 1;
                    }
                    TAG_HEAD => {
                        (found, group) = (None, false);
                        j = self.closer(j) + 1;
                    }
                    _ => break,
                }
            }
            if inside_of.is_some_and(|c| c != j) {
                return None;
            }
            if !group {
                return found;
            }
            inside_of = Some(self.closer(t));
            t += 1;
        }
    }

    /// The function expression that begins with token `s`.
    unsafe fn function_at(&mut self, s: usize) -> Option<Found> {
        let t = s + self.is(s, ASYNC) as usize;
        let (token, arrow) = match self.role(t) {
            FN_EXPR => return Some(self.function_of(t)),
            ARROW_PARAMS => (t, self.closer(t) + 1),
            BIND if self.is(t + 1, ARROW) => (t + 1, t + 1),
            _ => return None,
        };
        let end = if self.is(arrow + 1, FNBODY) { self.closer(arrow + 1) + 1 } else { self.end(arrow) };
        Some(Found { token, end, arrow: true })
    }
    /// The function whose keyword is token `t`
    unsafe fn function_of(&mut self, t: usize) -> Found {
        let name = t + 1 + self.is(t + 1, FN_STAR) as usize;
        let open = name + self.is(name, BIND) as usize;
        let body = self.closer(open) + 1;
        Found { token: t, end: self.closer(body) + 1, arrow: false }
    }
    /// The function that a mark at token `t` belongs to.
    unsafe fn marked_function(&mut self, t: usize) -> Option<Found> {
        match self.role(t) {
            // In parentheses, whatever follows them
            GROUP => {
                let c = self.closer(t);
                self.function_at(t + 1).filter(|f| f.end == c)
            }
            EXPORT => self.exported_function(t),
            EXPORT_DEFAULT => self.exported_function(t - 1),
            VAR if self.behind(t, FOR_HEAD) => None,
            VAR | FN_DECL => self.declared_function(t),
            ASYNC if self.is(t + 1, FN_DECL) => self.declared_function(t),
            ARROW_PARAMS | BIND | ASYNC | FN_EXPR => {
                // A function without an arrow has to be the whole expression, up to a comma.
                let front = t == 0 || self.ast.is_opener(t - 1) || RIGHT[self.role(t - 1) as usize] <= 2;
                self.function_at(t).filter(|f| f.arrow || front && self.level(f.end) <= 2)
            }
            _ => None,
        }
    }
    unsafe fn exported_function(&mut self, t: usize) -> Option<Found> {
        if !self.is(t + 1, EXPORT_DEFAULT) {
            return self.declared_function(t + 1);
        }
        let e = self.end(t + 1);
        match self.function_at(t + 2) {
            Some(f) => Some(f).filter(|f| f.end == e),
            None => self.declared_function(t + 2),
        }
    }
    /// Of the declaration that begins with token `t`: the function itself, or the value of the first constant.
    unsafe fn declared_function(&mut self, t: usize) -> Option<Found> {
        if self.is(t, VAR) {
            let mut e = t + 2;
            if !self.is(t + 1, BIND) {
                e = self.closer(t + 1) + 1;
            }
            if self.kind(t) != KwConst || !self.is(e, INIT) {
                return None;
            }
            let end = self.end(e);
            return self.function_at(e + 1).filter(|f| f.end == end);
        }
        let t = t + self.is(t, ASYNC) as usize;
        if self.is(t, FN_DECL) { Some(self.function_of(t)) } else { None }
    }
}
