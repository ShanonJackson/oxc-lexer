//! Functions, arrow functions and classes. The keyword or the name of a method makes everything that belongs to them, with the parameters and the body, whose
//! statements the loops put into their list later.
use super::builder::*;
use super::lanes::*;
use super::lists::*;
use crate::nodes::*;
use ast_common::kinds as k;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, set_end, vector};
use joined::roles::*;
use joined::simd::likely;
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
/// A function with its parameters and its body.
const FUNCTION: usize = 96 + 48 + 64;

impl Builder<'_, '_, '_> {
    // ---- functions ----

    /// The parenthesis of the function at token `t`.
    #[inline(always)]
    pub unsafe fn parenthesis(&self, t: usize) -> usize {
        let name = t + 1 + self.is(t + 1, FN_STAR) as usize;
        name + self.is(name, BIND) as usize
    }
    /// `function a(b) { c }`
    #[inline(always)]
    pub unsafe fn function(&mut self, t: usize, declaration: bool) {
        let is_async = self.behind(t, ASYNC);
        let s = t - is_async as usize;
        let star = self.is(t + 1, FN_STAR);
        let name = t + 1 + star as usize;
        let named = self.is(name, BIND);
        let open = name + named as usize;
        let c = self.closer(open);
        let end = self.closer(c + 1);
        self.reserve_function(open, c);
        let node = self.node(FUNCTION);
        self.head(node, s, self.to(end), id(t, 2), NO_SCOPE);
        let from = if named { (*self.val.add(name)).node().cast_const() } else { self.m.blank.name.as_ptr().cast() };
        Self::copy::<4>(from, node.add(16));
        let kind = if declaration { FunctionType::FunctionDeclaration } else { FunctionType::FunctionExpression };
        let pife = !declaration && self.alone(s, end + 1);
        let flags = kind as u64 | (star as u64) << 8 | (is_async as u64) << 16 | (pife as u64) << 40;
        self.function_rest(node, flags, open, c, FormalParameterKind::FormalParameter);
        if declaration {
            self.declared(s, statement::FUNCTION, expression::DEFAULT_FUNCTION, node);
            if is_async {
                *self.role.add(s) = ASYNC_DECL;
            }
        } else {
            self.put(s, Val::new(expression::FUNCTION, node));
        }
    }
    /// Room for a function whose parameters stand between the tokens `open` and `c`: every other token at most is one of them.
    #[inline(always)]
    unsafe fn reserve_function(&mut self, open: usize, c: usize) {
        self.reserve(MOST + 36 * (c - open));
    }
    /// The fields of a function behind its name. The parameters and the body lie behind the node.
    #[inline(always)]
    unsafe fn function_rest(&mut self, node: *mut u8, flags: u64, open: usize, c: usize, kind: FormalParameterKind) {
        let w = node.cast::<u64>();
        w.add(6).write(0);
        w.add(7).write(0);
        w.add(8).write(node.add(96) as u64);
        w.add(9).write(0);
        w.add(10).write(node.add(96 + 48) as u64);
        w.add(11).write(flags);
        self.parameters(open, c, kind, node.add(96));
        self.body(c + 1, node.add(96 + 48));
    }
    /// Whether what stands between token `s` and token `e` has parentheses around it: that of functions says that it will be called at once.
    #[inline(always)]
    unsafe fn alone(&self, s: usize, e: usize) -> bool {
        self.behind(s, GROUP) && self.is(e, CLOSE)
    }
    /// The parameters between the parentheses at tokens `t` and `c`, whose node is `node`. Their list comes next in memory.
    #[inline(always)]
    unsafe fn parameters(&mut self, t: usize, c: usize, kind: FormalParameterKind, node: *mut u8) {
        self.head(node, t, self.to(c), id(t, 2), kind as u32);
        node.add(40).cast::<u64>().write(0);
        let list = self.bump;
        let mut j = t;
        while j + 1 < c {
            if self.is(j + 1, REST) {
                vector(node.add(16), list, (self.bump as usize - list as usize) / 72, self.arena);
                return self.rest_parameter(j + 1, node.add(40));
            }
            let cell = self.node(72);
            let mut e = self.bound_last(j + 1) + 1;
            let mut value = std::ptr::null_mut::<u8>();
            if self.is(e, DEFAULT) {
                value = self.space(16);
                self.take(e, value);
                e = self.end(e);
            }
            self.head(cell, j + 1, self.to(e - 1), id(j + 1, 3), PARAMETER);
            self.empty(cell.add(16));
            self.take_bound(j, cell.add(40));
            cell.add(56).cast::<u64>().write(0);
            cell.add(64).cast::<*mut u8>().write(value);
            if e != c {
                *self.role.add(e) = PATTERN_SEP;
            }
            j = e;
        }
        vector(node.add(16), list, (self.bump as usize - list as usize) / 72, self.arena);
    }
    /// `...a` at the end of parameters
    unsafe fn rest_parameter(&mut self, t: usize, to: *mut u8) {
        let end = self.end(t);
        let end = self.to(end - 1);
        let node = self.node(80);
        self.head(node, t, end, id(t, 3), 0);
        self.empty(node.add(16));
        self.head(node.add(40), t, end, id(t, 2), 0);
        node.add(72).cast::<u64>().write(0);
        to.cast::<*mut u8>().write(node);
        self.take_bound(t, node.add(56));
    }
    /// `{ a }` of a function
    #[inline(always)]
    unsafe fn body(&mut self, t: usize, node: *mut u8) {
        self.head(node, t, self.to(self.closer(t)), id(t, 2), 0);
        let s = self.directives(t + 1, node.add(16));
        if s != t + 1 {
            *self.role.add(t) = IGNORED;
            *self.role.add(s - 1) = BODY_START;
        }
        *self.place.add(s - 1) = node.add(40);
    }

    /// The parenthesis of `(a, b) => c`
    pub unsafe fn arrow_parameters(&mut self, t: usize) {
        let c = self.closer(t);
        self.reserve_function(t, c);
        let is_async = self.behind(t, ASYNC);
        if is_async {
            *self.role.add(t - 1) = ASYNC_ARROW;
        }
        let node = self.arrow_node(t - is_async as usize, t, c + 1);
        self.parameters(t, c, FormalParameterKind::ArrowFormalParameters, node.add(64));
    }
    /// The function that begins with token `s`, `async` in front of `t` or `t` itself, and has its arrow at `arrow`. The parameters lie behind the node.
    unsafe fn arrow_node(&mut self, s: usize, t: usize, arrow: usize) -> *mut u8 {
        let node = self.node(64 + 48 + 64);
        let e = self.end(arrow);
        self.head(node, s, self.to(e - 1), id(arrow, 2), NO_SCOPE);
        let w = node.cast::<u64>();
        w.add(2).write(0);
        w.add(3).write(node.add(64) as u64);
        w.add(4).write(0);
        w.add(7).write((s != t) as u64 | (self.alone(s, e) as u64) << 16);
        if self.is(arrow + 1, FNBODY) {
            let body = node.add(64 + 48);
            Val::new(expression::BODY, body).write(node.add(40));
            self.body(arrow + 1, body);
        } else {
            self.take(arrow, node.add(40));
        }
        self.put(s, Val::new(expression::ARROW, node));
        node
    }
    /// The arrow of `a => b`. Parentheses have done this already.
    pub unsafe fn arrow(&mut self, t: usize) {
        if !self.is(t - 1, BIND) {
            return;
        }
        let name = t - 1;
        let bound = (*self.val.add(name)).with_tag(target::BOUND_NAME);
        let is_async = self.behind(name, ASYNC);
        if is_async {
            *self.role.add(name - 1) = ASYNC_ARROW;
        }
        let node = self.arrow_node(name - is_async as usize, name, t);
        let (list, parameter) = (node.add(64), self.node(72));
        self.head(list, name, self.to(name), id(t, 3), FormalParameterKind::ArrowFormalParameters as u32);
        vector(list.add(16), parameter, 1, self.arena);
        list.add(40).cast::<u64>().write(0);
        self.head(parameter, name, self.to(name), id(name, 3), PARAMETER);
        self.empty(parameter.add(16));
        bound.write(parameter.add(40));
        parameter.add(56).cast::<[u64; 2]>().write([0; 2]);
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
    pub unsafe fn member_node(&mut self, t: usize, next: usize) -> *mut u8 {
        let m = self.modifiers(t);
        let s = m.first;
        let in_class = self.in_class(t);
        if self.is(next, PARAMS) {
            let c = self.closer(next);
            let end = self.closer(c + 1);
            self.reserve_function(next, c);
            let (node, key, value);
            if in_class {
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
            } else {
                let kind = if m.get { ObjectMethodKind::Get } else if m.set { ObjectMethodKind::Set } else { ObjectMethodKind::Method };
                node = self.node(40);
                self.head(node, s, self.to(end), id(t, 2), kind as u32);
                self.put(s, Val::new(member::METHOD, node));
                (key, value) = (node.add(16), node.add(32));
            }
            let function = self.node(FUNCTION);
            value.cast::<*mut u8>().write(function);
            self.head(function, next, self.to(end), id(next, 3), NO_SCOPE);
            Self::copy::<4>(self.m.blank.name.as_ptr().cast(), function.add(16));
            let flags = FunctionType::FunctionExpression as u64 | (m.generator as u64) << 8 | (m.is_async as u64) << 16;
            self.function_rest(function, flags, next, c, FormalParameterKind::UniqueFormalParameters);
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
            self.take(next, node.add(64));
        }
        node.add(40)
    }
    unsafe fn class_member(&mut self, t: usize, s: usize, end: u32, tag: u8, size: usize, small: u32) -> *mut u8 {
        let node = self.node(size);
        self.head(node, s, end, id(t, 2), small);
        self.empty(node.add(16));
        Val::new(tag, node).write(self.m.lists.cell::<MEMBERS>(self.around(t)));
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
    /// The name of a method or of a member of a class.
    pub unsafe fn member_name(&mut self, t: usize) {
        if likely(!self.is(t + 1, PROP_COLON)) {
            let name = self.key(t);
            let to = self.member_node(t, t + 1);
            name.write(to);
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
        let d = self.around(t) + 1;
        self.frame(d).class = node;
    }
    pub unsafe fn extends(&mut self, t: usize) {
        let d = self.around(t) + 1;
        let node = self.frame(d).class;
        self.take(t, node.add(80));
        node.add(96).cast::<u64>().write(0);
    }
    pub unsafe fn class_body(&mut self, t: usize) {
        let (c, d) = (self.closer(t), self.deep(t));
        let end = self.to(c);
        let f = self.frame(d);
        f.class_end = c as u32;
        let class = f.class;
        set_end(class, end);
        let node = class.add(144);
        self.head(node, t, end, id(t, 2), 0);
        self.m.lists.open::<MEMBERS>(d, node.add(16));
    }
    /// `static { a }`
    pub unsafe fn static_block(&mut self, t: usize) {
        let node = self.node(40);
        self.head(node, t - 1, self.to(self.closer(t)), id(t, 2), NO_SCOPE);
        Val::new(member::CLASS_BLOCK, node).write(self.m.lists.cell::<MEMBERS>(self.around(t)));
        *self.place.add(t) = node.add(16);
    }
}
