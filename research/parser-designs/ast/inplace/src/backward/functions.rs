//! Functions, arrow functions, classes and what is in them. The first token of each finds all parts, since the ends of brackets are known; parameters and
//! statements come to it from their closers.
use super::builder::*;
use crate::nodes::*;
use ast_common::kinds as k;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val};
use joined::lean::Nodes;
use joined::roles::*;
use joined::simd::{_MM_HINT_T0, _mm_prefetch, unlikely};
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
    /// `function a(b) { c }`
    #[inline(always)]
    pub unsafe fn function(&mut self, t: usize, declaration: bool) {
        let is_async = self.behind(t, ASYNC);
        let s = t - is_async as usize;
        let star = self.is(t + 1, FN_STAR);
        let name = t + 1 + star as usize;
        let named = self.is(name, BIND);
        let open = name + named as usize;
        let body = self.closer(open) + 1;
        let end = self.closer(body);
        _mm_prefetch::<_MM_HINT_T0>(self.key.add(end + 1).cast());
        let node = self.node(96 + 48 + 64);
        self.head(node, s, self.to(end), id(t, 2), NO_SCOPE);
        let from = if named { self.value(name).node().cast_const() } else { self.m.blank.name.as_ptr().cast() };
        Self::copy::<4>(from, node.add(16));
        let kind = if declaration { FunctionType::FunctionDeclaration } else { FunctionType::FunctionExpression };
        let pife = !declaration && self.alone(s, end + 1);
        self.function_rest(node, kind as u64 | (star as u64) << 8 | (is_async as u64) << 16 | (pife as u64) << 40);
        self.parameters(open, FormalParameterKind::FormalParameter as u32, node.add(96));
        if declaration {
            self.body(body, node.add(96 + 48), ITEM, Val(Val::new(statement::FUNCTION, node).0 | STATEMENT));
        } else {
            self.body(body, node.add(96 + 48), 0, Val::new(expression::FUNCTION, node));
        }
        *self.ends(t) = node;
    }
    /// The fields of a function behind its name. The parameters lie behind the node, and the body behind them.
    #[inline(always)]
    unsafe fn function_rest(&mut self, node: *mut u8, flags: u64) {
        let w = node.cast::<u64>();
        w.add(6).write(0);
        w.add(7).write(0);
        w.add(8).write(node.add(96) as u64);
        w.add(9).write(0);
        w.add(10).write(node.add(96 + 48) as u64);
        w.add(11).write(flags);
    }
    /// Whether what stands between token `s` and token `e` has parentheses around it: that of functions says that it will be called at once.
    #[inline(always)]
    unsafe fn alone(&self, s: usize, e: usize) -> bool {
        self.behind(s, GROUP) && self.is(e, CLOSE)
    }
    /// The parameters in the parenthesis `t`, at `node`.
    #[inline(always)]
    unsafe fn parameters(&mut self, t: usize, kind: u32, node: *mut u8) {
        let c = self.closer(t);
        self.head(node, t, self.to(c), id(t, 2), kind);
        node.add(40).cast::<u64>().write(0);
        self.list(c, node.add(16), LIST | PARAMETERS, Val(0));
    }
    /// `{ a }` of a function, at `node`. `v` is what ends there.
    #[inline(always)]
    unsafe fn body(&mut self, t: usize, node: *mut u8, item: u8, v: Val) {
        let c = self.closer(t);
        self.head(node, t, self.to(c), id(t, 2), 0);
        if unlikely(self.kind(t + 1) == k::String) {
            self.directives(t + 1, node.add(16));
        } else {
            self.empty(node.add(16));
        }
        self.list(c, node.add(40), STATEMENTS | NO_SEMICOLON | item, v);
    }
    /// The strings from token `first` on, if they are no statements. From then on their roles say so.
    #[cold]
    #[inline(never)]
    pub unsafe fn directives(&mut self, first: usize, to: *mut u8) {
        let mut t = first;
        let mut count = 0;
        while self.kind(t) == k::String && self.is(t, LIT) && self.level(t + 1) <= 1 {
            *self.role.add(t) = DIRECTIVE;
            count += 1;
            t += 1;
            if self.is(t, SEMI) {
                *self.role.add(t) = IGNORED;
                t += 1;
            }
        }
        if count == 0 {
            return self.empty(to);
        }
        self.ahead(t);
        let list = self.space(80 * count);
        t = first;
        for i in 0..count {
            let x = list.add(80 * i);
            let last = t + self.is(t + 1, IGNORED) as usize;
            self.head(x, t, self.to(last), id(t, 1), 0);
            Self::copy::<6>(self.value(t).node(), x.add(16));
            let text = &self.input.text[self.from(t) as usize + 1..self.to(t) as usize - 1];
            x.add(64).cast::<oxc_str::Str>().write(oxc_str::Str::from(text));
            t = last + 1;
        }
        self.vector(to, list, count);
    }

    // ---- arrow functions ----

    /// `(a, b) => c` at its parenthesis
    #[inline(always)]
    pub unsafe fn arrow_parameters(&mut self, t: usize) {
        let s = t - self.behind(t, ASYNC) as usize;
        let node = self.node(64 + 48);
        self.parameters(t, FormalParameterKind::ArrowFormalParameters as u32, node.add(64));
        let arrow = self.closer(t) + 1;
        self.arrow(node, s, t, arrow);
        *self.ends(t) = node;
    }
    /// `a => b` at its arrow
    #[inline(always)]
    pub unsafe fn arrow_of_name(&mut self, t: usize) {
        let name = t - 1;
        let s = name - self.behind(name, ASYNC) as usize;
        let node = self.node(64 + 48 + 72);
        let (list, parameter) = (node.add(64), node.add(64 + 48));
        self.head(list, name, self.to(name), id(t, 3), FormalParameterKind::ArrowFormalParameters as u32);
        self.vector(list.add(16), parameter, 1);
        list.add(40).cast::<u64>().write(0);
        self.head(parameter, name, self.to(name), id(name, 3), PARAMETER);
        self.empty(parameter.add(16));
        self.value(name).with_tag(target::BOUND_NAME).write(parameter.add(40));
        parameter.add(56).cast::<[u64; 2]>().write([0; 2]);
        self.arrow(node, s, name, t);
        *self.ends(t) = node;
    }
    /// The function at `node` that begins with token `s`, `async` in front of `t` or `t` itself, and has its arrow at `arrow`. The parameters lie behind it.
    #[inline(always)]
    unsafe fn arrow(&mut self, node: *mut u8, s: usize, t: usize, arrow: usize) {
        let v = Val::new(expression::ARROW, node);
        let block = self.is(arrow + 1, FNBODY);
        let e = if block { self.closer(arrow + 1) + 1 } else { self.end(arrow) };
        self.head(node, s, self.to(e - 1), id(arrow, 2), NO_SCOPE);
        let w = node.cast::<u64>();
        w.add(2).write(0);
        w.add(3).write(node.add(64) as u64);
        w.add(4).write(0);
        w.add(7).write((s != t) as u64 | (self.alone(s, e) as u64) << 16);
        if block {
            let body = self.node(64);
            Val::new(expression::BODY, body).write(node.add(40));
            self.body(arrow + 1, body, 0, v);
        } else {
            self.want(e, node.add(40), How::Plain, v);
        }
    }

    // ---- methods and members ----

    /// What stands in front of the name at token `t`.
    unsafe fn modifiers(&self, t: usize) -> Modifiers {
        let mut m = Modifiers { first: t, ..Modifiers::default() };
        while m.first > 0 {
            match self.role(m.first - 1) {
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
    /// A method of an object, or a member of a class. Its name stands at token `t`, and `next` is the token behind the name.
    #[inline(never)]
    pub unsafe fn member(&mut self, t: usize, next: usize) {
        let m = self.modifiers(t);
        let s = m.first;
        if !self.is(next, PARAMS) {
            return self.field(t, next, &m);
        }
        let body = self.closer(next) + 1;
        let end = self.closer(body);
        let (node, key, value, v, item);
        if self.frame(t) == OBJECT {
            let kind = if m.get { ObjectMethodKind::Get } else if m.set { ObjectMethodKind::Set } else { ObjectMethodKind::Method };
            node = self.node(40);
            self.head(node, s, self.to(end), id(t, 2), kind as u32);
            (key, value, v, item) = (node.add(16), node.add(32), Val::new(member::METHOD, node), 0);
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
            node = self.node(72);
            let small = MethodDefinitionType::MethodDefinition as u32 | (kind as u32) << 8 | (m.is_static as u32) << 16;
            self.head(node, s, self.to(end), id(t, 2), small);
            self.empty(node.add(16));
            node.add(64).cast::<u64>().write((NO_ACCESS as u64) << 8);
            v = Val(Val::new(member::CLASS_METHOD, node).0 | STATEMENT);
            (key, value, item) = (node.add(40), node.add(56), ITEM);
        }
        let function = self.node(96 + 48 + 64);
        value.cast::<*mut u8>().write(function);
        self.head(function, next, self.to(end), id(next, 3), NO_SCOPE);
        Self::copy::<4>(self.m.blank.name.as_ptr().cast(), function.add(16));
        self.function_rest(function, FunctionType::FunctionExpression as u64 | (m.generator as u64) << 8 | (m.is_async as u64) << 16);
        self.name(t, next, key);
        self.parameters(next, FormalParameterKind::UniqueFormalParameters as u32, function.add(96));
        self.body(body, function.add(96 + 48), item, v);
    }
    /// A property of a class
    unsafe fn field(&mut self, t: usize, next: usize, m: &Modifiers) {
        let with_value = self.is(next, FIELD);
        let e = if with_value { self.end(next) } else { next };
        let node = self.node(88);
        let small = PropertyDefinitionType::PropertyDefinition as u32 | (m.is_static as u32) << 8;
        self.head(node, m.first, self.statement_end(e), id(t, 2), small);
        self.empty(node.add(16));
        node.add(56).cast::<u64>().write(0);
        self.none(node.add(64));
        node.add(80).cast::<u64>().write((NO_ACCESS as u64) << 24);
        self.name(t, next, node.add(40));
        let v = Val(Val::new(member::CLASS_PROPERTY, node).0 | STATEMENT);
        if with_value {
            self.want(e, node.add(64), How::Plain, v);
        } else {
            self.give(next - 1, v, 0);
        }
    }
    /// The name of a member, which may stand in brackets.
    #[inline(always)]
    unsafe fn name(&mut self, t: usize, next: usize, to: *mut u8) {
        if self.is(t, COMPUTED) { self.want(next - 1, to, How::Plain, Val(0)) } else { self.key(t).write(to) }
    }
    unsafe fn is_constructor(&self, t: usize, m: &Modifiers) -> bool {
        if m.is_static || m.is_async || m.generator || !self.is(t, KEY) {
            return false;
        }
        let v = self.value(t);
        match self.kind(t) {
            k::Ident | k::IdentEscaped => (*v.node().cast::<IdentifierName>()).name.as_str() == "constructor",
            k::String => (*v.node().cast::<StringLiteral>()).value.as_str() == Some("constructor"),
            _ => false,
        }
    }

    // ---- classes ----

    pub unsafe fn class(&mut self, t: usize, declaration: bool) {
        let named = self.is(t + 1, BIND);
        let front = t + 1 + named as usize;
        let body = self.class_body(front);
        let c = self.closer(body);
        let node = self.node(144 + 40);
        self.head(node, t, self.to(c), id(t, 2), NO_SCOPE);
        let from = if named { self.value(t + 1).node().cast_const() } else { self.m.blank.name.as_ptr().cast() };
        self.empty(node.add(16));
        Self::copy::<4>(from, node.add(40));
        node.add(72).cast::<u64>().write(0);
        if body == front {
            Self::copy::<3>(self.m.blank.heritage.as_ptr().cast(), node.add(80));
        } else {
            self.want(body, node.add(80), How::Plain, Val(0));
            node.add(96).cast::<u64>().write(0);
        }
        self.empty(node.add(104));
        node.add(128).cast::<*mut u8>().write(node.add(144));
        let kind = if declaration { ClassType::ClassDeclaration } else { ClassType::ClassExpression };
        node.add(136).cast::<u64>().write(kind as u64);
        self.head(node.add(144), body, self.to(c), id(body, 2), 0);
        let closes = STATEMENTS | NO_SEMICOLON;
        if declaration {
            self.list(c, node.add(144 + 16), closes | ITEM, Val(Val::new(statement::CLASS, node).0 | STATEMENT));
        } else {
            self.list(c, node.add(144 + 16), closes, Val::new(expression::CLASS, node));
        }
    }
    /// The brace of a class; `t` is the token behind the name.
    pub unsafe fn class_body(&mut self, mut t: usize) -> usize {
        while !self.is(t, CLASS_BODY) {
            t = if self.ast.is_opener(t) { self.closer(t) + 1 } else { t + 1 };
        }
        t
    }
    /// `static { a }`
    pub unsafe fn static_block(&mut self, t: usize) {
        let c = self.closer(t);
        let node = self.node(40);
        self.head(node, t - 1, self.to(c), id(t, 2), NO_SCOPE);
        self.list(c, node.add(16), STATEMENTS | NO_SEMICOLON | ITEM, Val(Val::new(member::CLASS_BLOCK, node).0 | STATEMENT));
    }
}
