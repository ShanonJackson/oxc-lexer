//! `/* @__PURE__ */` and `/* @__NO_SIDE_EFFECTS__ */`. Few programs have them, and what they stand in front of is still easy to find when the tree is complete:
//! the places remember where the value behind every token has gone.
use super::builder::*;
use crate::nodes::*;
use ast_common::comments::{Marks, applied};
use ast_common::raw::Val;
use joined::lean::Nodes;
use joined::roles::*;
use oxc_ast::ast::*;

impl Builder<'_, '_, '_> {
    #[cold]
    #[inline(never)]
    pub unsafe fn marks(&mut self, marks: &Marks, comments: &mut [Comment]) {
        for m in &marks.list {
            let t = m.token as usize;
            // Behind `async` stands the rest of a function, nothing that begins there and has a place.
            if t >= self.n || self.is_front(t.wrapping_sub(1), ASYNC) {
                continue;
            }
            if m.pure.1 != 0 && self.begins_operand(t) && self.pure(t) {
                applied(comments, m.pure, CommentContent::Pure);
            }
            if m.no_side_effects.1 != 0 {
                if let Some(v) = self.marked_function(t) {
                    *v.node().add(if v.tag() == expression::ARROW { 57 } else { 92 }) = 1;
                    applied(comments, m.no_side_effects, CommentContent::NoSideEffects);
                }
            }
        }
    }
    /// Whether an expression begins with token `t`, so that the token in front of it has a place.
    unsafe fn begins_operand(&self, t: usize) -> bool {
        let next = *self.role.add(t + 1);
        match *self.role.add(t) {
            // Not a name in braces behind `export`, nor a value behind `with`
            REF => next != AS,
            LIT if self.is_front(t.wrapping_sub(1), PROP_COLON) => !self.ast.enclosing(t).is_some_and(|o| self.ast.role(o) == ATTRS),
            LIT => true,
            BIND => next == ARROW,
            ASYNC => matches!(next, ARROW_PARAMS | FN_EXPR) || next == BIND && self.is(t + 2, ARROW),
            THIS | SUPER | TPL_HEAD | GROUP | ARRAY | OBJECT | UNARY | PREFIX | AWAIT | YIELD | NEW | META | IMPORT_CALL => true,
            ARROW_PARAMS | FN_EXPR | CLASS_EXPR => true,
            _ => false,
        }
    }
    /// The whole expression that begins with token `t` in its place, or only its first part, up to a comma.
    unsafe fn first_part(&self, t: usize) -> Val {
        let v = Val::read(*self.place.offset(t as isize - 1));
        // The first element of the list
        if v.tag() == expression::SEQUENCE { Val::read(*v.node().add(16).cast::<*const u8>()) } else { v }
    }
    /// Marks the first call in the operand that begins with token `t`.
    unsafe fn pure(&self, t: usize) -> bool {
        // `new a()`: the place has moved on to the whole.
        if self.is_front(t.wrapping_sub(1), NEW) {
            return false;
        }
        let mut v = self.first_part(t);
        // From the operators around the operand
        loop {
            let node = v.node();
            let behind = v.tag() == expression::UPDATE && *node.add(13) == 0;
            // In a pattern that is assigned to, `a = b` has the number that a class has elsewhere.
            let with_default = v.tag() == target::WITH_DEFAULT && node != (*self.val.add(t)).node();
            if !behind && !with_default && !matches!(v.tag(), expression::BINARY | expression::LOGICAL | expression::ASSIGNMENT | expression::CONDITIONAL) {
                break;
            }
            v = Val::read(node.add(16));
        }
        // to what is called in it
        loop {
            let node = v.node();
            v = match v.tag() {
                expression::CALL => {
                    *node.add(13) = 1;
                    return true;
                }
                expression::NEW => {
                    *node.add(12) = 1;
                    return true;
                }
                expression::PAREN | expression::COMPUTED | expression::STATIC | expression::PRIVATE => Val::read(node.add(16)),
                expression::CHAIN => {
                    let element = Val::read(node.add(16));
                    if element.tag() == expression::CHAIN_CALL { element.with_tag(expression::CALL) } else { element }
                }
                _ => return false,
            };
        }
    }

    /// The function that a mark at token `t` belongs to.
    unsafe fn marked_function(&self, t: usize) -> Option<Val> {
        let is_function = |v: &Val| matches!(v.tag(), expression::FUNCTION | expression::ARROW);
        let own = *self.val.add(t);
        match *self.role.add(t) {
            // In parentheses, whatever follows them
            GROUP => Some(Val::read(own.node().add(16))).filter(is_function),
            ARROW_PARAMS | BIND | ASYNC | FN_EXPR if self.begins_operand(t) => {
                // A function has to be the whole expression, up to a comma.
                let whole = self.first_part(t) == own && self.level_in_front(t) <= 2;
                Some(own).filter(|v| v.tag() == expression::ARROW || v.tag() == expression::FUNCTION && whole)
            }
            EXPORT => self.exported_function(t),
            EXPORT_DEFAULT => self.exported_function(t - 1),
            VAR if self.is_front(t.wrapping_sub(1), FOR_HEAD) => None,
            VAR | FN_DECL | ASYNC => self.declared_function(t),
            _ => None,
        }
    }
    /// The highest level that ends the right side of the token in front of token `t`.
    unsafe fn level_in_front(&self, t: usize) -> u8 {
        (*self.limit.offset(t as isize - 1)).wrapping_sub(1).wrapping_sub((self.around(t) << 4) as u8)
    }
    unsafe fn exported_function(&self, t: usize) -> Option<Val> {
        if self.is(t + 1, EXPORT_DEFAULT) && self.begins_operand(t + 2) {
            let v = Val::read(*self.place.add(t + 1));
            return Some(v).filter(|v| matches!(v.tag(), expression::FUNCTION | expression::ARROW));
        }
        self.declared_function(t + 1 + self.is(t + 1, EXPORT_DEFAULT) as usize)
    }
    /// Of the declaration that begins with token `t`: the function itself, or the value of the first constant.
    unsafe fn declared_function(&self, t: usize) -> Option<Val> {
        if self.is(t, VAR) {
            let value = Val::read((*self.place.add(t)).add(24));
            let constant = *self.kinds.add(t) == ast_common::kinds::KwConst;
            return Some(value).filter(|v| constant && matches!(v.tag(), expression::FUNCTION | expression::ARROW));
        }
        let t = t + self.is(t, ASYNC) as usize;
        if !self.is(t, FN_DECL) {
            return None;
        }
        let name = t + 1 + self.is(t + 1, FN_STAR) as usize;
        let open = name + self.is(name, BIND) as usize;
        // What the body has been written to
        Some(Val::new(expression::FUNCTION, (*self.place.add(self.closer(open))).sub(72)))
    }
}
