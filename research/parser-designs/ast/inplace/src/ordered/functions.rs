//! Functions, arrow functions and classes. The keyword or the parenthesis of the parameters knows where everything is, since the closers are known.
use super::builder::*;
use super::lanes::NO_RIGHT;
use super::lists::*;
use crate::nodes::*;
use super::statements::DIRECTIVE;
use ast_common::kinds as k;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, set_end, vector};
use joined::roles::*;
use oxc_ast::ast::*;

/// What stands in front of the name of a method or property.
#[derive(Default, Clone, Copy)]
struct Modifiers {
    /// The first of them, or the name.
    first: usize,
    is_static: bool,
    is_async: bool,
    generator: bool,
    get: bool,
    set: bool,
}

impl Builder<'_, '_, '_> {
    // ---- functions ----

    /// `function a(b) { c }`
    #[inline(always)]
    pub unsafe fn function(&mut self, t: usize, declaration: bool) {
        let is_async = self.is_front(t.wrapping_sub(1), ASYNC);
        let s = t - is_async as usize;
        let star = self.is(t + 1, FN_STAR);
        let name = t + 1 + star as usize;
        let named = self.is(name, BIND);
        let open = name + named as usize;
        let node = self.node(96 + 48);
        let body = self.closer(open) + 1;
        let end = self.closer(body);
        self.head(node, s, self.to(end), id(t, 2), NO_SCOPE);
        let from = if named { (*self.val.add(name)).node().cast_const() } else { self.m.blank.name.as_ptr().cast() };
        Self::copy::<4>(from, node.add(16));
        let kind = if declaration { FunctionType::FunctionDeclaration } else { FunctionType::FunctionExpression };
        let pife = !declaration && self.alone(s, end + 1);
        self.function_rest(node, kind as u64 | (star as u64) << 8 | (is_async as u64) << 16 | (pife as u64) << 40);
        if declaration {
            self.declared(s, statement::FUNCTION, expression::DEFAULT_FUNCTION, node);
        } else {
            self.put(s, Val::new(expression::FUNCTION, node));
        }
        self.parameters(open, FormalParameterKind::FormalParameter as u32, node.add(96));
        *self.place.add(body - 1) = node.add(72);
    }
    /// The fields of a function behind its name; the parameters lie behind the node.
    #[inline(always)]
    unsafe fn function_rest(&mut self, node: *mut u8, flags: u64) {
        let w = node.cast::<u64>();
        w.add(6).write(0);
        w.add(7).write(0);
        w.add(8).write(node.add(96) as u64);
        w.add(9).write(0);
        w.add(11).write(flags);
    }
    /// Whether what stands between token `s` and token `e` has parentheses around it: that of functions says that it will be called at once.
    #[inline(always)]
    unsafe fn alone(&self, s: usize, e: usize) -> bool {
        self.is_front(s.wrapping_sub(1), GROUP) && self.is(e, CLOSE)
    }
    /// The parameters in the parenthesis `t`, at `node`.
    #[inline(always)]
    unsafe fn parameters(&mut self, t: usize, kind: u32, node: *mut u8) {
        let d = self.deep(t);
        self.head(node, t, self.to(self.closer(t)), id(t, 2), kind);
        node.add(40).cast::<u64>().write(0);
        let f = self.frame(d);
        (f.role, f.owner) = (PARAMS, node);
        self.m.lists.open::<PARAMETERS>(d, node.add(16));
        self.parameter(t);
    }
    /// The parameter behind the parenthesis or comma `t`.
    #[inline(always)]
    pub unsafe fn parameter(&mut self, t: usize) {
        if matches!(*self.role.add(t + 1), CLOSE | REST) {
            return;
        }
        let cell = self.m.lists.cell::<PARAMETERS>(self.deep(t));
        self.head(cell, t + 1, self.bound_end(t + 1), id(t + 1, 3), PARAMETER);
        self.empty(cell.add(16));
        self.take_bound(t, cell.add(40));
        cell.add(56).cast::<[u64; 2]>().write([0; 2]);
    }
    /// `{ a }` of a function: the pointer to it belongs into the second half of the place in front of it.
    #[inline(always)]
    pub unsafe fn body(&mut self, t: usize) {
        let c = self.closer(t);
        let node = self.node(64);
        self.head(node, t, self.to(c), id(t, 2), 0);
        (*self.place.add(t - 1)).add(8).cast::<*mut u8>().write(node);
        self.enter(self.deep(t), FNBODY, node.add(40), c);
        if self.is(t + 1, DIRECTIVE) {
            self.directives(t + 1, node.add(16));
        } else {
            self.empty(node.add(16));
        }
    }

    /// The parenthesis of `(a, b) => c`
    pub unsafe fn arrow_parameters(&mut self, t: usize) {
        let s = t - self.is_front(t.wrapping_sub(1), ASYNC) as usize;
        let arrow = self.closer(t) + 1;
        let node = self.arrow_node(s, t, arrow);
        self.parameters(t, FormalParameterKind::ArrowFormalParameters as u32, node.add(64));
    }
    /// The function that begins with token `s`, `async` in front of `t` or `t` itself, and has its arrow at `arrow`.
    unsafe fn arrow_node(&mut self, s: usize, t: usize, arrow: usize) -> *mut u8 {
        let node = self.node(64 + 48);
        let e = self.end(arrow);
        self.head(node, s, self.to(e - 1), id(arrow, 2), NO_SCOPE);
        let w = node.cast::<u64>();
        w.add(2).write(0);
        w.add(3).write(node.add(64) as u64);
        w.add(4).write(0);
        w.add(7).write((s != t) as u64 | (self.alone(s, e) as u64) << 16);
        *self.place.add(arrow) = node.add(40);
        self.put(s, Val::new(expression::ARROW, node));
        node
    }
    /// `=>`
    pub unsafe fn arrow(&mut self, t: usize) {
        if self.is(t - 1, BIND) {
            // `a => b`
            let name = t - 1;
            let s = name - self.is_front(name.wrapping_sub(1), ASYNC) as usize;
            let bound = (*self.val.add(name)).with_tag(target::BOUND_NAME);
            let node = self.arrow_node(s, name, t);
            let (list, parameter) = (node.add(64), self.node(72));
            self.head(list, name, self.to(name), id(t, 3), FormalParameterKind::ArrowFormalParameters as u32);
            vector(list.add(16), parameter, 1, self.arena);
            list.add(40).cast::<u64>().write(0);
            self.head(parameter, name, self.to(name), id(name, 3), PARAMETER);
            self.empty(parameter.add(16));
            bound.write(parameter.add(40));
            parameter.add(56).cast::<[u64; 2]>().write([0; 2]);
        }
        if self.is(t + 1, FNBODY) {
            // The body adds the pointer.
            (*self.place.add(t)).cast::<u64>().write(expression::BODY as u64);
        } else {
            self.place_is_known(t);
        }
    }

    // ---- methods and members ----

    /// What stands in front of the name at token `t`.
    unsafe fn modifiers(&self, t: usize) -> Modifiers {
        let mut m = Modifiers { first: t, ..Modifiers::default() };
        while m.first > 0 {
            match *self.role.add(m.first - 1) {
                GET => m.get = true,
                SET => m.set = true,
                ASYNC => m.is_async = true,
                METHOD_STAR => m.generator = true,
                STATIC => m.is_static = true,
                _ => break,
            }
            m.first -= 1;
        }
        m
    }
    /// Makes a method of an object, or a member of a class, except for its key, for which it returns the place. The name stands at token `t`, and `next` is the
    /// token behind it.
    pub unsafe fn member_node(&mut self, t: usize, next: usize, role: u8) -> *mut u8 {
        let m = self.modifiers(t);
        let s = m.first;
        if self.is(next, PARAMS) {
            let body = self.closer(next) + 1;
            let end = self.closer(body);
            let (node, key, value);
            if role == OBJECT {
                let kind = if m.get { ObjectMethodKind::Get } else if m.set { ObjectMethodKind::Set } else { ObjectMethodKind::Method };
                node = self.node(40);
                self.head(node, s, self.to(end), id(t, 2), kind as u32);
                self.put(s, Val::new(member::METHOD, node));
                (key, value) = (node.add(16), node.add(32));
            } else {
                let kind = if m.get {
                    MethodDefinitionKind::Get
                } else if m.set {
                    MethodDefinitionKind::Set
                } else if self.is_constructor(t, &m) {
                    MethodDefinitionKind::Constructor
                } else {
                    MethodDefinitionKind::Method
                };
                let small = MethodDefinitionType::MethodDefinition as u32 | (kind as u32) << 8 | (m.is_static as u32) << 16;
                node = self.class_member(t, s, self.to(end), member::CLASS_METHOD, 72, small);
                node.add(64).cast::<u64>().write((NO_ACCESS as u64) << 8);
                (key, value) = (node.add(40), node.add(56));
            }
            let function = self.node(96 + 48);
            value.cast::<*mut u8>().write(function);
            self.head(function, next, self.to(end), id(next, 3), NO_SCOPE);
            Self::copy::<4>(self.m.blank.name.as_ptr().cast(), function.add(16));
            self.function_rest(function, FunctionType::FunctionExpression as u64 | (m.generator as u64) << 8 | (m.is_async as u64) << 16);
            self.parameters(next, FormalParameterKind::UniqueFormalParameters as u32, function.add(96));
            *self.place.add(body - 1) = function.add(72);
            return key;
        }
        let with_value = self.is(next, FIELD);
        let e = if with_value { self.end(next) } else { next };
        let small = PropertyDefinitionType::PropertyDefinition as u32 | (m.is_static as u32) << 8;
        let node = self.class_member(t, s, self.statement_end(e), member::CLASS_PROPERTY, 88, small);
        node.add(56).cast::<u64>().write(0);
        Val(NONE_EXPRESSION as u64).write(node.add(64));
        node.add(80).cast::<u64>().write((NO_ACCESS as u64) << 24);
        if with_value {
            *self.place.add(next) = node.add(64);
        }
        node.add(40)
    }
    unsafe fn class_member(&mut self, t: usize, s: usize, end: u32, tag: u8, size: usize, small: u32) -> *mut u8 {
        let node = self.node(size);
        self.head(node, s, end, id(t, 2), small);
        self.empty(node.add(16));
        let cell = self.m.lists.cell::<VALUES>(self.around(t));
        Val::new(tag, node).write(cell);
        node
    }
    unsafe fn is_constructor(&self, t: usize, m: &Modifiers) -> bool {
        if m.is_static || m.is_async || m.generator || !self.is(t, KEY) {
            return false;
        }
        let v = *self.val.add(t);
        match *self.kinds.add(t) {
            k::Ident | k::IdentEscaped => (*v.node().cast::<IdentifierName>()).name.as_str() == "constructor",
            k::String => (*v.node().cast::<StringLiteral>()).value.as_str() == Some("constructor"),
            _ => false,
        }
    }
    /// The parenthesis of a method. Functions have read theirs.
    pub unsafe fn method(&mut self, t: usize) {
        // Behind a name in brackets this has happened there.
        if self.is(t - 1, KEY) {
            let role = self.frame(self.around(t)).role;
            let name = self.key(t - 1);
            let key = self.member_node(t - 1, t, role);
            name.write(key);
        }
    }
    /// The name of a property in a class.
    pub unsafe fn field_name(&mut self, t: usize) {
        if self.frame(self.around(t)).role == CLASS_BODY && !self.is(t + 1, PARAMS) {
            let name = self.key(t);
            let key = self.member_node(t, t + 1, CLASS_BODY);
            name.write(key);
        }
    }

    // ---- classes ----

    pub unsafe fn class(&mut self, t: usize, declaration: bool) {
        let node = self.node(144 + 40);
        self.head(node, t, 0, id(t, 2), NO_SCOPE);
        let named = self.is(t + 1, BIND);
        let from = if named { (*self.val.add(t + 1)).node().cast_const() } else { self.m.blank.name.as_ptr().cast() };
        self.empty(node.add(16));
        Self::copy::<4>(from, node.add(40));
        node.add(72).cast::<u64>().write(0);
        Self::copy::<3>(self.m.blank.heritage.as_ptr().cast(), node.add(80));
        self.empty(node.add(104));
        node.add(128).cast::<*mut u8>().write(node.add(144));
        let kind = if declaration { ClassType::ClassDeclaration } else { ClassType::ClassExpression };
        node.add(136).cast::<u64>().write(kind as u64);
        if declaration {
            self.declared(t, statement::CLASS, expression::DEFAULT_CLASS, node);
        } else {
            self.put(t, Val::new(expression::CLASS, node));
        }
        self.frame(self.around(t) + 1).owner = node;
    }
    pub unsafe fn extends(&mut self, t: usize) {
        let node = self.frame(self.around(t) + 1).owner;
        self.take(t, node.add(80));
        node.add(96).cast::<u64>().write(0);
    }
    pub unsafe fn class_body(&mut self, t: usize) {
        let d = self.deep(t);
        let end = self.to(self.closer(t));
        let f = self.frame(d);
        f.role = CLASS_BODY;
        let class = f.owner;
        set_end(class, end);
        let node = class.add(144);
        self.head(node, t, end, id(t, 2), 0);
        self.m.lists.open::<VALUES>(d, node.add(16));
        if Val::read(class.add(80)).tag() != NONE_EXPRESSION {
            self.end_of_heritage(t);
        }
    }
    /// What follows a class does not belong to what it extends: with the body, at token `t`, everything ends that is open up to `extends`.
    unsafe fn end_of_heritage(&mut self, t: usize) {
        let d = self.around(t);
        for k in (0..t).rev() {
            if self.deep(k) == d {
                *self.limit.add(k) = ((16 * d) as u8).wrapping_add(NO_RIGHT);
                if self.is(k, EXTENDS) {
                    return;
                }
            }
        }
    }
    /// `static { a }`
    pub unsafe fn static_block(&mut self, t: usize) {
        let c = self.closer(t);
        let node = self.node(40);
        self.head(node, t - 1, self.to(c), id(t, 2), NO_SCOPE);
        let cell = self.m.lists.cell::<VALUES>(self.around(t));
        Val::new(member::CLASS_BLOCK, node).write(cell);
        self.enter(self.deep(t), STATIC_BLOCK, node.add(16), c);
    }
}
