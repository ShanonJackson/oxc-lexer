//! Functions: their parameters, the patterns in there and in declarations, and their bodies.
use crate::ahead::{OWN, class};
use crate::expressions::Accessor;
use crate::nodes::*;
use crate::parser::*;
use crate::targets::token;
use crate::types::CONST_ALLOWED;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, set_end, vector};
use ast_common::tag;
use oxc_ast::ast::*;
use std::ptr::null;

/// How many words a `FormalParameter` has. While the list is not complete they lie on the stack.
const PARAMETER: usize = 9;
/// How many a `BindingProperty` has.
const PROPERTY_WORDS: usize = 6;
/// How many a `Directive` has.
const DIRECTIVE: usize = 10;

/// What a function is a part of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Expression,
    Declaration,
    Method,
}

/// What comes of a list of parameters.
pub struct Parameters {
    /// A `FormalParameters`.
    pub node: *mut u8,
    /// The `TSThisParameter`, if there is one.
    pub this: *const u8,
    /// The token behind the parenthesis.
    pub end: usize,
}

impl Parser<'_, '_> {
    // ---- patterns

    /// A name or a pattern, without a default value: a `BindingPattern`.
    #[inline(always)]
    pub unsafe fn binding(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.k(p) == Ident { (self.leaf(p).with_tag(BOUND), p + 1) } else { self.other_binding(p, ctx) }
    }
    #[inline(never)]
    unsafe fn other_binding(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.is_name(p, ctx) {
            return (self.name(p).with_tag(BOUND), p + 1);
        }
        if self.full(p) {
            return self.refuse(p);
        }
        match self.k(p) {
            LBracket => self.array_binding(p, ctx),
            LBrace => self.object_binding(p, ctx),
            _ => self.refuse(p),
        }
    }
    /// A binding and the default value that it may have.
    unsafe fn binding_element(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.binding(p, ctx);
        if self.k(q) == Eq { self.with_default(p, v, q, ctx) } else { (v, q) }
    }
    /// `v = a`
    unsafe fn with_default(&mut self, p: usize, v: Val, equals: usize, ctx: u32) -> (Val, usize) {
        let (value, q) = self.binary(equals + 1, fresh(ctx));
        (self.two(DEFAULT_PATTERN, p, q, id(equals, 2), 0, v, value), q)
    }

    /// The token behind a rest element that ends in front of `q`: only where nothing is run, as in `declare function a([...b,])`, a comma can follow it.
    unsafe fn ambient_comma(&self, q: usize, ctx: u32) -> usize {
        q + (ctx & AMBIENT != 0 && self.k(q) == Comma) as usize
    }

    unsafe fn array_binding(&mut self, open: usize, ctx: u32) -> (Val, usize) {
        let base = self.top;
        let mut q = open + 1;
        let mut rest = null();
        loop {
            match self.k(q) {
                RBracket => break,
                Comma => {
                    let hole = self.bare(HOLE, q, q + 1, id(q, 2));
                    self.push(hole);
                    q += 1;
                    continue;
                }
                Ellipsis => {
                    // It is the last one: no default value, no comma.
                    let (v, e) = self.binding(q + 1, ctx);
                    rest = self.one(0, q, e, id(q, 2), 0, v).node();
                    q = self.ambient_comma(e, ctx);
                    break;
                }
                _ => {}
            }
            let (v, e) = self.binding_element(q, ctx);
            self.push(v);
            q = e;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        let q = self.expect(q, RBracket);
        let node = self.node(48, open, q, id(open, 2), 0);
        self.list(base, node.add(16));
        *node.cast::<*const u8>().add(5) = rest;
        (Val::new(ARRAY_PATTERN, node), q)
    }

    unsafe fn object_binding(&mut self, open: usize, ctx: u32) -> (Val, usize) {
        let base = self.top;
        let mut q = open + 1;
        let mut rest = null();
        loop {
            let k = self.k(q);
            if k == RBrace {
                break;
            }
            if k == Ellipsis {
                // A name, and the last one.
                if !self.is_name(q + 1, ctx) {
                    q = self.fail(q + 1);
                    break;
                }
                let v = self.name(q + 1).with_tag(BOUND);
                rest = self.one(0, q, q + 2, id(q, 2), 0, v).node();
                q = self.ambient_comma(q + 2, ctx);
                break;
            }
            let entry = self.top.cast::<u8>();
            self.top = self.top.add(PROPERTY_WORDS);
            let p = q;
            let colon = if k == LBracket {
                let (key, e) = self.computed_key(p, ctx);
                key.write(entry.add(16));
                e
            } else if self.k(p + 1) == Colon && self.is(p, KEY) {
                self.key(p).write(entry.add(16));
                p + 1
            } else {
                0
            };
            if colon != 0 {
                if self.k(colon) != Colon {
                    q = self.fail(colon);
                    break;
                }
                let (v, e) = self.binding_element(colon + 1, ctx);
                v.write(entry.add(32));
                self.head(entry, p, e, id(colon, 2), 0);
                q = e;
            } else {
                if !self.is_name(p, ctx) {
                    q = self.fail(p);
                    break;
                }
                let key = self.name(p);
                key.with_tag(KEY_NAME).write(entry.add(16));
                // Two nodes for one name
                let name = self.take(32);
                copy(key.node(), name, 4);
                *name.cast::<u32>().add(2) = id(p, 1);
                let mut v = Val::new(BOUND, name);
                q = p + 1;
                if self.k(q) == Eq {
                    (v, q) = self.with_default(p, v, q, ctx);
                }
                v.write(entry.add(32));
                self.head(entry, p, q, id(p, 3), 1);
            }
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        let q = self.expect(q, RBrace);
        let node = self.node(48, open, q, id(open, 2), 0);
        self.structs::<PROPERTY_WORDS>(base, node.add(16));
        *node.cast::<*const u8>().add(5) = rest;
        (Val::new(OBJECT_PATTERN, node), q)
    }

    // ---- parameters

    /// A `FormalParameter` that is only a name or pattern `v`.
    #[inline(always)]
    pub(crate) unsafe fn plain_parameter(&mut self, to: *mut u64, v: Val) {
        let from = v.node().cast::<u64>();
        *to = *from;
        *to.add(1) = (*from.add(1) as u32 | 3) as u64 | (NO_ACCESS as u64) << 40;
        vector(to.add(2).cast(), 8 as *const u8, 0, self.arena);
        v.write(to.add(5).cast());
        *to.add(7) = 0;
        *to.add(8) = 0;
    }
    /// The same for `v` as an expression, perhaps `a = b`.
    #[inline(always)]
    unsafe fn parameter_of(&mut self, to: *mut u64, v: Val) {
        if v.tag() == NAME { self.plain_parameter(to, v.with_tag(BOUND)) } else { self.odd_parameter(to, v) }
    }
    #[inline(never)]
    unsafe fn odd_parameter(&mut self, to: *mut u64, v: Val) {
        let v = self.binding_of(v);
        if v.tag() != DEFAULT_PATTERN {
            return self.plain_parameter(to, v);
        }
        // Not a pattern with a default value but a parameter with one, which lies in the node already.
        let from = v.node();
        self.plain_parameter(to, Val::read(from.add(16)));
        *to = *from.cast::<u64>();
        *to.add(8) = from.add(32) as u64;
    }

    /// The values on the stack from `base` on, read as expressions, as the parameters between the parenthesis at `open` and the one in front of `q`.
    #[inline(always)]
    pub(crate) unsafe fn plain_parameters(&mut self, open: usize, base: *mut u64, q: usize, rest: *const u8, kind: FormalParameterKind) -> *mut u8 {
        let mut len = self.top.offset_from_unsigned(base);
        let mut rest = rest;
        if len > 0 && *base.add(len - 1) as u8 == SPREAD {
            len -= 1;
            rest = self.rest_of_spread(Val(*base.add(len)));
        }
        let node = self.take(48 + 8 * PARAMETER * len);
        let items = node.add(48).cast::<u64>();
        for i in 0..len {
            self.parameter_of(items.add(PARAMETER * i), Val(*base.add(i)));
        }
        self.top = base;
        self.head(node, open, q, id(open, 2), kind as u32);
        vector(node.add(16), items.cast(), len, self.arena);
        *node.cast::<*const u8>().add(5) = rest;
        node
    }

    /// The parameters of a function or method.
    pub unsafe fn parameters(&mut self, open: usize, kind: FormalParameterKind, ctx: u32) -> Parameters {
        if self.k(open) != LParen {
            let end = self.fail(open);
            return Parameters { node: self.nothing().node(), this: null(), end };
        }
        // Most have only names, with a comma or the parenthesis behind each of them. With very many names the first ones would not be there any more.
        let mut q = open + 1;
        while self.entry(q) == (class::COMMA as u16) << 8 | 1 && q < open + BACK - 2 {
            q += 2;
        }
        let entry = self.entry(q);
        if (entry >> 8) as u8 & !OWN == class::CLOSE_PAREN && entry & 0xFF <= 1 {
            let last = (entry & 0xFF) as usize;
            let (len, close) = ((q - open) / 2 + last, q + last);
            let node = self.take(48 + 8 * PARAMETER * len);
            let items = node.add(48).cast::<u64>();
            let mut fine = true;
            for i in 0..len {
                let v = self.made_leaf(open + 1 + 2 * i);
                fine &= v.tag() == NAME;
                self.plain_parameter(items.add(PARAMETER * i), v.with_tag(BOUND));
            }
            if fine {
                self.head(node, open, close + 1, id(open, 2), kind as u32);
                vector(node.add(16), items.cast(), len, self.arena);
                *node.cast::<u64>().add(5) = 0;
                return Parameters { node, this: null(), end: close + 1 };
            }
        }
        self.more_parameters(open, self.top, open + 1, kind, ctx)
    }
    /// The same for `(a, b: T, ..`, of which everything up to `q` has been read as expressions that lie on the stack.
    pub(crate) unsafe fn typed_parameters(&mut self, open: usize, base: *mut u64, mut q: usize, kind: FormalParameterKind, ctx: u32) -> Parameters {
        let len = self.top.offset_from_unsigned(base);
        if len > 0 && *base.add(len - 1) as u8 == SPREAD {
            // `async (...a: T) =>`
            let v = Val(*base.add(len - 1));
            self.top = self.top.sub(1);
            self.unfold(base);
            let rest = self.rest_of_spread(v);
            let (annotation, e) = self.annotation(q, ctx);
            *rest.cast::<*const u8>().add(9) = annotation;
            *rest.cast::<u32>().add(1) = self.end(e - 1);
            return self.finish_parameters(open, base, e, rest, null(), kind);
        }
        self.unfold(base);
        let last = self.top.sub(PARAMETER);
        if len == 0 || *last.add(8) != 0 {
            // `(a = 1: T)`
            q = self.fail(q);
        } else {
            q = self.parameter_tail(last, q, ctx);
        }
        if self.k(q) == Comma {
            return self.more_parameters(open, base, q + 1, kind, ctx);
        }
        self.finish_parameters(open, base, q, null(), null(), kind)
    }
    /// Makes the expressions on the stack from `base` on into parameters on the stack.
    unsafe fn unfold(&mut self, base: *mut u64) {
        let len = self.top.offset_from_unsigned(base);
        // The last one first, since every one needs more room than before.
        for i in (0..len).rev() {
            let v = Val(*base.add(i));
            self.parameter_of(base.add(PARAMETER * i), v);
        }
        self.top = base.add(PARAMETER * len);
    }
    /// Parameters from `q` on, which come behind those on the stack.
    unsafe fn more_parameters(&mut self, open: usize, base: *mut u64, mut q: usize, kind: FormalParameterKind, ctx: u32) -> Parameters {
        let (mut rest, mut this) = (null(), null());
        loop {
            match self.k(q) {
                RParen => break,
                Ellipsis => {
                    (rest, q) = self.rest_parameter(q, q, ctx);
                    q = self.ambient_comma(q, ctx);
                    break;
                }
                At if self.ts => {
                    let mut decorators = [8, 0, self.arena];
                    let e = self.decorators(q, ctx, decorators.as_mut_ptr().cast());
                    if self.k(e) == Ellipsis {
                        let (node, end) = self.rest_parameter(q, e, ctx);
                        node.add(16).cast::<[u64; 3]>().write(decorators);
                        (rest, q) = (node, self.ambient_comma(end, ctx));
                        break;
                    }
                    q = self.parameter(q, e, decorators, ctx);
                }
                KwThis if self.ts && q == open + 1 && kind as u32 != FormalParameterKind::ArrowFormalParameters as u32 => {
                    (this, q) = self.this_parameter(q, ctx);
                }
                _ => q = self.parameter(q, q, [8, 0, self.arena], ctx),
            }
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        self.finish_parameters(open, base, q, rest, this, kind)
    }
    unsafe fn finish_parameters(&mut self, open: usize, base: *mut u64, q: usize, rest: *const u8, this: *const u8, kind: FormalParameterKind) -> Parameters {
        let q = self.expect(q, RParen);
        let node = self.node(48, open, q, id(open, 2), kind as u32);
        self.structs::<PARAMETER>(base, node.add(16));
        *node.cast::<*const u8>().add(5) = rest;
        Parameters { node, this, end: q }
    }

    /// One parameter with everything that can stand in front of it and behind it. `q` is the token behind its decorators, which start at `p`.
    unsafe fn parameter(&mut self, p: usize, mut q: usize, decorators: [u64; 3], ctx: u32) -> usize {
        let entry = self.top;
        self.top = entry.add(PARAMETER);
        let (mut access, mut readonly, mut overrides) = (NO_ACCESS, false, false);
        while self.ts && !self.nl(q + 1) && (matches!(self.k(q + 1), LBrace | LBracket) || self.is(q + 1, IDENTISH)) {
            match self.k(q) {
                KwPublic => access = TSAccessibility::Public as u8,
                KwPrivate => access = TSAccessibility::Private as u8,
                KwProtected => access = TSAccessibility::Protected as u8,
                KwReadonly => readonly = true,
                KwOverride => overrides = true,
                _ => break,
            }
            q += 1;
        }
        let (v, q) = self.binding(q, ctx);
        *entry.add(1) = id(p, 3) as u64 | (access as u64) << 40 | (readonly as u64) << 48 | (overrides as u64) << 56;
        entry.add(2).cast::<[u64; 3]>().write(decorators);
        v.write(entry.add(5).cast());
        *entry.add(7) = 0;
        *entry.add(8) = 0;
        *entry.cast::<u32>() = self.start(p);
        self.parameter_tail(entry, q, ctx)
    }
    /// `?`, `: T` and `= a` behind the parameter whose words lie at `entry`. Sets its end.
    unsafe fn parameter_tail(&mut self, entry: *mut u64, mut q: usize, ctx: u32) -> usize {
        if self.ts {
            let optional = self.k(q) == Question;
            if optional {
                *entry.cast::<u8>().add(12) = 1;
                q += 1;
            }
            if self.k(q) == Colon {
                let (annotation, e) = self.annotation(q, ctx);
                *entry.add(7) = annotation as u64;
                q = e;
            } else if optional && self.k(q) == Eq {
                return self.fail(q);
            }
        }
        if self.k(q) == Eq {
            let (v, e) = self.binary(q + 1, fresh(ctx));
            let place = self.take(16);
            v.write(place);
            *entry.add(8) = place as u64;
            q = e;
        }
        *entry.cast::<u32>().add(1) = self.end(q - 1);
        q
    }
    /// `...a`, `...a: T`: a `FormalParameterRest`.
    pub(crate) unsafe fn rest_parameter(&mut self, first: usize, p: usize, ctx: u32) -> (*mut u8, usize) {
        let (v, mut q) = self.binding(p + 1, ctx);
        let node = self.take(80);
        self.head(node.add(40), p, q, id(p, 2), 0);
        v.write(node.add(56));
        let mut annotation = null();
        if self.ts && self.k(q) == Colon {
            (annotation, q) = self.annotation(q, ctx);
        }
        self.head(node, first, q, id(p, 3), 0);
        self.empty(node.add(16));
        *node.cast::<*const u8>().add(9) = annotation;
        (node, q)
    }
    /// The same from a `SpreadElement`.
    unsafe fn rest_of_spread(&mut self, v: Val) -> *mut u8 {
        let node = self.take(80);
        let from = v.node();
        copy(from, node, 2);
        *node.cast::<u32>().add(2) |= 3;
        self.empty(node.add(16));
        copy(from, node.add(40), 2);
        let argument = Val::read(from.add(16));
        if argument.tag() == ASSIGNMENT {
            self.fail(token(argument));
        }
        self.binding_of(argument).write(node.add(56));
        *node.cast::<u64>().add(9) = 0;
        node
    }

    // ---- functions

    /// A function expression from `first`, which is the `async` in front of `function` at `p` or `p` itself.
    pub unsafe fn function_expression(&mut self, first: usize, p: usize, asynchronous: u32, ctx: u32) -> (Val, usize) {
        let mut q = p + 1;
        let mut inner = BODY | ctx & AMBIENT | asynchronous;
        if self.k(q) == Star {
            inner |= YIELD;
            q += 1;
        }
        // Its name belongs to the function.
        let name = self.is_name(q, inner) as usize * q;
        let open = q + (name != 0) as usize;
        let (node, q) = self.function_from(first, id(p, 2), name, Role::Expression, open, inner, ctx, false);
        (Val::new(FUNCTION, node), q)
    }
    /// The same as a statement. `nameless`: behind `export default`, where it needs no name.
    pub unsafe fn function_declaration(&mut self, first: usize, p: usize, asynchronous: u32, ctx: u32, nameless: bool) -> (Val, usize) {
        let mut q = p + 1;
        let mut inner = BODY | ctx & AMBIENT | asynchronous;
        if self.k(q) == Star {
            inner |= YIELD;
            q += 1;
        }
        // Its name belongs to the code around it.
        let name = self.is_name(q, ctx) as usize * q;
        if name == 0 && !nameless {
            return self.refuse(q);
        }
        let open = q + (name != 0) as usize;
        let (node, q) = self.function_from(first, id(p, 2), name, Role::Declaration, open, inner, ctx, true);
        let v = Val::new(FUNCTION_DECLARATION, node);
        if self.is_marked(first) {
            self.apply_no_side_effects(first, v.with_tag(FUNCTION));
        }
        (v, q)
    }
    /// What a method has as its value: everything from the parameters on.
    pub(crate) unsafe fn method(&mut self, open: usize, accessor: Accessor, inner: u32, ctx: u32, bodyless: bool) -> (*mut u8, usize) {
        let (node, q) = self.function_from(open, id(open, 3), 0, Role::Method, open, inner, ctx, bodyless);
        if accessor != Accessor::None && !self.failed() {
            let parts = node.cast::<*const u8>();
            if !Self::fits_accessor(accessor, *parts.add(6), *parts.add(8), *parts.add(9)) {
                return (node, self.fail(open));
            }
        }
        (node, q)
    }
    /// Whether an accessor can have these type parameters, parameters and return type: a getter has no parameters, a setter exactly one, which is not optional
    /// and has no modifiers, and no return type. Neither of them has type parameters.
    pub(crate) unsafe fn fits_accessor(accessor: Accessor, types: *const u8, params: *const u8, returns: *const u8) -> bool {
        let setter = accessor == Accessor::Set;
        let (parameter, len) = items(params.add(16));
        let rest = *params.cast::<*const u8>().add(5);
        let plain = || parameter.add(12).cast::<[u8; 4]>().read() == [0, NO_ACCESS, 0, 0];
        types.is_null() && rest.is_null() && len == setter as usize && (!setter || returns.is_null() && plain())
    }

    /// A `Function` from its parameters on. `name` is the token of its name, or 0. `bodyless`: an overload, a declaration or an abstract method may end behind
    /// the parameters.
    #[allow(clippy::too_many_arguments)]
    unsafe fn function_from(&mut self, first: usize, id: u32, name: usize, role: Role, open: usize, inner: u32, ctx: u32, bodyless: bool) -> (*mut u8, usize) {
        let node = self.take(96);
        if name != 0 {
            self.name_at(node.add(16), name, 0)
        } else {
            copy(self.blank.name.as_ptr().cast(), node.add(16), 4)
        }
        let awaited = self.awaited;
        let (mut types, mut returns, mut q) = (null(), null(), open);
        if self.ts && self.k(q) == Lt {
            (types, q) = self.type_parameters(q, ctx, CONST_ALLOWED);
        }
        let kind = if role == Role::Method { FormalParameterKind::UniqueFormalParameters } else { FormalParameterKind::FormalParameter };
        let params = self.parameters(q, kind, inner);
        q = params.end;
        if self.ts && self.k(q) == Colon {
            (returns, q) = self.return_annotation(q, ctx);
        }
        let mut kind = if role == Role::Declaration { FunctionType::FunctionDeclaration } else { FunctionType::FunctionExpression };
        let mut body = std::ptr::null_mut();
        if self.k(q) == LBrace {
            (body, q) = self.function_body(q, inner);
        } else if self.ts && bodyless {
            kind = if role == Role::Declaration { FunctionType::TSDeclareFunction } else { FunctionType::TSEmptyBodyFunctionExpression };
            q = self.semicolon(q);
        } else {
            q = self.fail(q);
        }
        self.awaited = awaited;
        self.head(node, first, q, id, NO_SCOPE);
        let words = node.cast::<u64>();
        *words.add(6) = types as u64;
        *words.add(7) = params.this as u64;
        *words.add(8) = params.node as u64;
        *words.add(9) = returns as u64;
        *words.add(10) = body as u64;
        *words.add(11) = kind as u64 | ((inner & YIELD != 0) as u64) << 8 | ((inner & AWAIT != 0) as u64) << 16;
        (node, q)
    }

    /// `{ .. }` of a function: a `FunctionBody`.
    pub(crate) unsafe fn function_body(&mut self, open: usize, ctx: u32) -> (*mut u8, usize) {
        let node = self.open_node(64, self.start(open), id(open, 2), 0);
        let base = self.top;
        let mut q = open + 1;
        self.empty(node.add(16));
        if self.k(q) == String {
            q = self.directives(q, ctx, node.add(16));
        }
        let q = self.statements(q, ctx);
        let q = self.expect(q, RBrace);
        set_end(node, self.end(q - 1));
        self.list(base, node.add(40));
        (node, q)
    }

    /// The directives at the start of a program, function or namespace, as a vector at `to`: statements that are only a string. If another statement starts
    /// with a string, it is left on the stack.
    pub(crate) unsafe fn directives(&mut self, mut q: usize, ctx: u32, to: *mut u8) -> usize {
        let base = self.top;
        while self.k(q) == String {
            let (statement, e) = self.statement(q, ctx);
            let p = q;
            q = e;
            if self.failed() {
                break;
            }
            let v = Val::read(statement.node().add(16));
            if statement.tag() != tag!(Statement::ExpressionStatement) || v.tag() != STRING {
                self.structs::<DIRECTIVE>(base, to);
                self.push(statement);
                return q;
            }
            let entry = self.top.cast::<u8>();
            self.top = self.top.add(DIRECTIVE);
            copy(statement.node(), entry, 2);
            copy(v.node(), entry.add(16), 6);
            // The text between the quotes, as it was written
            let (start, end) = (self.start(p) as usize, self.end(p) as usize);
            *entry.cast::<u64>().add(8) = self.src.add(start + 1) as u64;
            *entry.cast::<u64>().add(9) = (end - start - 2) as u64;
        }
        self.structs::<DIRECTIVE>(base, to);
        q
    }
}
