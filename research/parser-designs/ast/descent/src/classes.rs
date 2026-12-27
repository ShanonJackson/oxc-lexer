//! Classes, their members, and decorators.
use crate::expressions::Accessor;
use crate::nodes::*;
use crate::parser::*;
use crate::types::{CONST_ALLOWED, VARIANCE_ALLOWED};
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val};
use ast_common::tag;
use oxc_ast::ast::*;
use std::ptr::null;

/// How many words a `TSClassImplements` or `TSInterfaceHeritage` has.
const HERITAGE: usize = 5;
/// How many a `Decorator` has.
const DECORATOR_WORDS: usize = 4;

/// What stands in front of `class`.
#[derive(Clone, Copy)]
struct Front {
    /// The first token of the node.
    first: usize,
    decorators: [u64; 3],
    /// The bytes of `Class` from `type` on: the type, `abstract`, `declare`.
    flags: u32,
    /// Whether it needs no name. That is so for expressions and behind `export default`. With a modifier or a decorator a missing one is left to the checker as
    /// well, like in `oxc_parser`.
    nameless: bool,
}
const EXPRESSION: u32 = 1;
const ABSTRACT: u32 = 1 << 8;
const DECLARE: u32 = 1 << 16;

/// What stands in front of the name of a member.
#[derive(Default)]
struct Modifiers {
    is_static: bool,
    is_abstract: bool,
    is_override: bool,
    is_readonly: bool,
    is_declare: bool,
    /// `accessor`
    is_accessor: bool,
    access: u8,
}

impl<const LEAVES: bool> Parser<'_, '_, LEAVES> {
    /// A class expression, from the keyword or from its first decorator.
    pub unsafe fn class_expression(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let mut front = Front { first: p, decorators: [8, 0, self.arena], flags: EXPRESSION, nameless: true };
        let q = if self.k(p) == At { self.decorators(p, ctx, front.decorators.as_mut_ptr().cast()) } else { p };
        let (node, q) = self.class(q, front, ctx);
        (Val::new(tag!(Expression::ClassExpression), node), q)
    }
    /// A class as a statement, with its decorators, from which an `export` can follow them.
    pub unsafe fn class_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let mut front = Front { first: p, decorators: [8, 0, self.arena], flags: 0, nameless: ctx & AMBIENT != 0 };
        if self.k(p) == KwClass {
            let (node, q) = self.class(p, front, ctx);
            return (Val::new(CLASS_DECLARATION, node), q);
        }
        front.nameless = true;
        let q = self.decorators(p, ctx, front.decorators.as_mut_ptr().cast());
        if self.k(q) != KwExport {
            let (node, q) = self.class_with_modifiers(q, front, ctx);
            return (Val::new(CLASS_DECLARATION, node), q);
        }
        if ctx & (OUTER | ALONE) != OUTER {
            return self.refuse(q);
        }
        self.is_module(ctx);
        let export = q;
        let default = self.k(q + 1) == KwDefault;
        let q = q + 1 + default as usize;
        front.first = q;
        if default && self.k(q) == KwDeclare {
            return self.refuse(q);
        }
        let (node, q) = self.class_with_modifiers(q, front, ctx);
        if default {
            let v = Val::new(tag!(ExportDefaultDeclarationKind::ClassDeclaration), node);
            return (self.one(EXPORT_DEFAULT, export, q, id(export, 2), 0, v), q);
        }
        let v = Val::new(CLASS_DECLARATION, node);
        (self.one(EXPORT_DECLARATION, export, q, id(export, 2), 0, v), q)
    }
    /// A class behind `export` or `export default`, perhaps with decorators or `abstract`: a `Class`.
    pub(crate) unsafe fn exported_class(&mut self, p: usize, default: bool, ctx: u32) -> (*mut u8, usize) {
        let mut front = Front { first: p, decorators: [8, 0, self.arena], flags: 0, nameless: default || self.k(p) != KwClass };
        let q = if self.k(p) == At { self.decorators(p, ctx, front.decorators.as_mut_ptr().cast()) } else { p };
        if default && self.k(q) == KwDeclare {
            let q = self.fail(q);
            return (self.nothing().node(), q);
        }
        self.class_with_modifiers(q, front, ctx)
    }
    unsafe fn class_with_modifiers(&mut self, mut q: usize, mut front: Front, ctx: u32) -> (*mut u8, usize) {
        for (word, flag) in [(KwDeclare, DECLARE), (KwAbstract, ABSTRACT)] {
            if self.ts && self.k(q) == word && !self.nl(q + 1) {
                front.flags |= flag;
                q += 1;
            }
        }
        self.class(q, front, ctx)
    }

    /// A `Class` from its keyword at `p` on.
    unsafe fn class(&mut self, p: usize, front: Front, ctx: u32) -> (*mut u8, usize) {
        if self.k(p) != KwClass || self.full(p) {
            let q = self.fail(p);
            return (self.nothing().node(), q);
        }
        let node = self.take(144);
        let words = node.cast::<u64>();
        let ctx = fresh(ctx);
        let mut q = p + 1;
        let k = self.k(q);
        if !matches!(k, LBrace | KwExtends | Lt) && !(k == KwImplements && self.ts && self.is(q + 1, IDENTISH)) {
            if !self.is_name(q, ctx) {
                return (node, self.fail(q));
            }
            self.name_at(node.add(40), q, 0);
            q += 1;
        } else {
            if !front.nameless {
                return (node, self.fail(q));
            }
            copy(self.blank.name.as_ptr().cast(), node.add(40), 4);
        }
        let mut types = null();
        if self.ts && self.k(q) == Lt {
            (types, q) = self.type_parameters(q, ctx, CONST_ALLOWED | VARIANCE_ALLOWED);
        }
        *words.add(9) = types as u64;
        if self.k(q) == KwExtends {
            let start = q + 1;
            let (mut v, e) = self.operand(start, ctx);
            q = e;
            // Neither `-a`, `<a>b`, `await a` nor `a++`: the grammar has a LeftHandSideExpression here.
            if matches!(v.tag(), UNARY | UPDATE | AWAITED | ASSERTION) {
                return (node, self.fail(start));
            }
            let mut arguments = null();
            if v.tag() == INSTANTIATION {
                arguments = *v.node().add(32).cast::<*const u8>();
                v = Val::read(v.node().add(16));
            } else if self.ts && self.k(q) == Lt {
                (arguments, q) = self.type_arguments_of_operand(q, ctx);
            }
            v.write(node.add(80));
            *words.add(12) = arguments as u64;
        } else {
            copy(self.blank.heritage.as_ptr().cast(), node.add(80), 3);
        }
        if self.ts && self.k(q) == KwImplements {
            q = self.heritage(q + 1, ctx, node.add(104));
        } else {
            self.empty(node.add(104));
        }

        // The body
        let open = q;
        q = self.expect(q, LBrace);
        let body = self.take(40);
        let base = self.top;
        loop {
            match self.k(q) {
                RBrace | Eof => break,
                Semi => q += 1,
                _ => {
                    let (v, e) = self.class_member(q, ctx);
                    self.push(v);
                    q = e;
                }
            }
        }
        q = self.expect(q, RBrace);
        self.list(base, body.add(16));
        self.head(body, open.min(self.n), q, id(open, 2), 0);
        self.head(node, front.first, q, id(p, 2), NO_SCOPE);
        node.add(16).cast::<[u64; 3]>().write(front.decorators);
        *words.add(16) = body as u64;
        *words.add(17) = front.flags as u64;
        (node, q)
    }

    /// `A, B<C>` behind `implements`, or behind `extends` in an interface, as a vector at `to`.
    pub(crate) unsafe fn heritage(&mut self, mut q: usize, ctx: u32, to: *mut u8) -> usize {
        let base = self.top;
        loop {
            let p = q;
            if !self.is(p, IDENTISH) {
                q = self.fail(p);
                break;
            }
            let entry = self.top.cast::<u8>();
            self.top = self.top.add(HERITAGE);
            let (name, e) = self.type_name(p);
            name.write(entry.add(16));
            q = e;
            let mut arguments = null();
            // Unlike in types they may begin a line.
            if self.k(q) == Lt {
                (arguments, q) = self.type_arguments(q, ctx);
            }
            *entry.cast::<*const u8>().add(4) = arguments;
            self.head(entry, p, q, id(p, 3), 0);
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        self.structs::<HERITAGE>(base, to);
        q
    }

    // ---- members

    /// Whether the word at `p` is a modifier and not the name of the member.
    #[inline(always)]
    unsafe fn is_modifier(&self, p: usize) -> bool {
        !self.is(p + 1, ENDS_NAME) && !self.nl(p + 1)
    }

    /// A member of a class: a `ClassElement`.
    pub unsafe fn class_member(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let mut q = p;
        let mut m = Modifiers { access: NO_ACCESS, ..Default::default() };
        let mut decorators = [8, 0, self.arena];
        if self.k(p) != Ident && (self.ts || matches!(self.k(p), At | KwStatic)) {
            q = self.modifiers(p, &mut m, decorators.as_mut_ptr(), ctx);
            if self.k(q) == KwStatic && self.k(q + 1) == LBrace && !m.is_static {
                return self.static_block(p, q + 1);
            }
        }
        let mut first = q;
        let mut inner = BODY | ctx & AMBIENT;
        let mut accessor = Accessor::None;
        if self.k(q) == KwAsync && self.is_modifier(q) {
            inner |= AWAIT;
            q += 1;
        }
        if self.k(q) == Star {
            inner |= YIELD;
            q += 1;
        } else if self.k(q) == Ident && q == first && !self.is(q + 1, ENDS_NAME) {
            match self.text(q) {
                "get" if self.k(q + 1) != Star => (accessor, q) = (Accessor::Get, q + 1),
                "set" if self.k(q + 1) != Star => (accessor, q) = (Accessor::Set, q + 1),
                // TypeScript has a kind for it.
                "accessor" if !self.nl(q + 1) => {
                    m.is_accessor = true;
                    q += 1;
                    first = q;
                }
                _ => {}
            }
        }
        let name = q;
        let (key, mut q) = match self.k(q) {
            LBracket if self.ts && self.k(q + 2) == Colon && self.is(q + 1, IDENTISH) && q == first => {
                return self.index_member(p, q, &m, ctx);
            }
            LBracket => self.computed_key(q, ctx),
            PrivateIdent | PrivateIdentEscaped => (Val::new(KEY_PRIVATE, self.key_name(q)), q + 1),
            _ if self.is(q, KEY) => (self.key(q), q + 1),
            _ => return self.refuse(q),
        };
        // `get a;`, `async a = 1`, `*a;`: a field has no modifier but `static`.
        let plain = name == first;
        let (mut optional, mut definite) = (false, false);
        if self.ts {
            match self.k(q) {
                Question if accessor == Accessor::None => {
                    optional = true;
                    q += 1;
                }
                Bang if self.k(q + 1) == Colon => {
                    definite = true;
                    q += 1;
                }
                _ => {}
            }
        }
        if self.k(q) == LParen || self.ts && self.k(q) == Lt {
            if m.is_accessor || definite {
                return self.refuse(q);
            }
            let kind = match accessor {
                Accessor::Get => MethodDefinitionKind::Get,
                Accessor::Set => MethodDefinitionKind::Set,
                Accessor::None if plain && !m.is_static && self.is_constructor(name, key) => MethodDefinitionKind::Constructor,
                Accessor::None => MethodDefinitionKind::Method,
            };
            let (function, e) = self.method(q, accessor, inner, ctx, true);
            let flags = m.is_abstract as u32 | (kind as u32) << 8 | (m.is_static as u32) << 16 | (m.is_override as u32) << 24;
            let node = self.node(72, p, e, id(p, 3), flags);
            node.add(16).cast::<[u64; 3]>().write(decorators);
            key.write(node.add(40));
            *node.cast::<*mut u8>().add(7) = function;
            *node.cast::<u64>().add(8) = optional as u64 | (m.access as u64) << 8;
            return (Val::new(tag!(ClassElement::MethodDefinition), node), e);
        }
        if !plain {
            return self.refuse(q);
        }
        let mut annotation = null();
        if self.ts && self.k(q) == Colon {
            (annotation, q) = self.annotation(q, if m.is_declare { ctx | AMBIENT } else { ctx });
        }
        let mut value = Val(NONE_EXPRESSION as u64);
        if self.k(q) == Eq {
            let awaited = self.awaited;
            (value, q) = self.binary(q + 1, IN | ANY);
            self.awaited = awaited;
        }
        let q = self.semicolon(q);
        let (flags, more) = if m.is_accessor {
            (m.is_abstract as u32 | (m.is_static as u32) << 8 | (m.is_override as u32) << 16 | (definite as u32) << 24, m.access as u64)
        } else {
            (
                m.is_abstract as u32 | (m.is_static as u32) << 8 | (m.is_declare as u32) << 16 | (m.is_override as u32) << 24,
                optional as u64 | (definite as u64) << 8 | (m.is_readonly as u64) << 16 | (m.access as u64) << 24,
            )
        };
        let node = self.node(88, p, q, id(p, 3), flags);
        node.add(16).cast::<[u64; 3]>().write(decorators);
        key.write(node.add(40));
        *node.cast::<*const u8>().add(7) = annotation;
        value.write(node.add(64));
        *node.cast::<u64>().add(10) = more;
        (Val::new(if m.is_accessor { tag!(ClassElement::AccessorProperty) } else { tag!(ClassElement::PropertyDefinition) }, node), q)
    }
    /// Whether the key at `p`, one token, makes a method the constructor. It may have escapes; behind a string the parameters have to follow.
    #[inline(always)]
    unsafe fn is_constructor(&self, p: usize, key: Val) -> bool {
        match self.k(p) {
            Ident => self.end(p) - self.start(p) == 11 && self.text(p) == "constructor",
            IdentEscaped => (*key.node().cast::<IdentifierName>()).name == "constructor",
            String => self.k(p + 1) == LParen && (*key.node().cast::<StringLiteral>()).value == "constructor",
            _ => false,
        }
    }

    /// `static { .. }` with the brace at `open`.
    unsafe fn static_block(&mut self, p: usize, open: usize) -> (Val, usize) {
        let (base, awaited) = (self.top, self.awaited);
        // `await` is no name here, although nothing can be awaited either.
        let q = self.statements(open + 1, IN | ANY | AWAIT);
        let q = self.expect(q, RBrace);
        self.awaited = awaited;
        let node = self.node(40, p, q, id(open, 2), NO_SCOPE);
        self.list(base, node.add(16));
        (Val::new(tag!(ClassElement::StaticBlock), node), q)
    }

    /// `[a: B]: C;`
    unsafe fn index_member(&mut self, p: usize, open: usize, m: &Modifiers, ctx: u32) -> (Val, usize) {
        let (node, q) = self.index_signature(open, ctx);
        // Like in an interface, unlike other members of a class
        let q = if self.k(q) == Comma { q + 1 } else { self.semicolon(q) };
        *node.cast::<u64>() = self.start(p) as u64 | (self.end(q - 1) as u64) << 32;
        if !self.failed() {
            let signature = &mut *node.cast::<TSIndexSignature>();
            signature.readonly = m.is_readonly;
            signature.r#static = m.is_static;
        }
        (Val::new(tag!(ClassElement::TSIndexSignature), node), q)
    }

    /// Decorators and modifiers of a member. Returns the token behind them.
    unsafe fn modifiers(&mut self, mut q: usize, m: &mut Modifiers, decorators: *mut u64, ctx: u32) -> usize {
        loop {
            let k = self.k(q);
            match k {
                // They can stand behind a modifier as well.
                At if *decorators.add(1) == 0 => {
                    q = self.decorators(q, ctx, decorators.cast());
                    continue;
                }
                // Behind one `static` another one is the member's name.
                KwStatic if !m.is_static && !self.is(q + 1, ENDS_NAME) && self.k(q + 1) != LBrace => m.is_static = true,
                KwPublic | KwPrivate | KwProtected | KwAbstract | KwOverride | KwReadonly | KwDeclare | KwAccessor if self.ts && self.is_modifier(q) => match k
                {
                    KwPublic => m.access = TSAccessibility::Public as u8,
                    KwPrivate => m.access = TSAccessibility::Private as u8,
                    KwProtected => m.access = TSAccessibility::Protected as u8,
                    KwAbstract => m.is_abstract = true,
                    KwOverride => m.is_override = true,
                    KwReadonly => m.is_readonly = true,
                    KwDeclare => m.is_declare = true,
                    _ => m.is_accessor = true,
                },
                _ => return q,
            }
            q += 1;
        }
    }

    // ---- decorators

    /// `@a @b.c(d)` as a vector at `to`.
    pub(crate) unsafe fn decorators(&mut self, mut q: usize, ctx: u32, to: *mut u8) -> usize {
        let base = self.top;
        while self.k(q) == At {
            let entry = self.top.cast::<u8>();
            self.top = self.top.add(DECORATOR_WORDS);
            let (v, e) = self.decorator_expression(q + 1, ctx);
            v.write(entry.add(16));
            self.head(entry, q, e, id(q, 2), 0);
            q = e;
        }
        self.structs::<DECORATOR_WORDS>(base, to);
        q
    }
    /// `a.b`, `a.b(c)`, `(a)`. With TypeScript anything that can be called, what makes no sense is left to the checker.
    unsafe fn decorator_expression(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let ctx = fresh(ctx) | DECORATOR;
        let (v, q) = if self.k(p) == LParen {
            let (v, q) = self.expression(p + 1, fresh(ctx));
            let q = self.expect(q, RParen);
            self.parenthesized(p, v, q)
        } else if self.is_name(p, ctx) {
            (self.name(p), p + 1)
        } else if self.ts && !matches!(self.k(p), Bang | Tilde | Plus | Minus | PlusPlus | MinusMinus | Lt | KwTypeof | KwVoid | KwDelete | KwAwait) {
            self.binary(p, OPERAND | ctx)
        } else {
            return self.refuse(p);
        };
        let (v, q) = self.suffixes(p, v, q, ctx);
        if !self.ts && !self.failed() && !Self::is_plain_decorator(v) {
            return self.refuse(p);
        }
        if self.is_marked(p) {
            self.apply_pure(p, v);
        }
        (v, q)
    }
    /// What JavaScript allows: names with dots between them, a call of that, or parentheses around everything.
    unsafe fn is_plain_decorator(mut v: Val) -> bool {
        if v.tag() == PAREN {
            return true;
        }
        if v.tag() == CALL {
            v = Val::read(v.node().add(16));
        }
        while matches!(v.tag(), STATIC | PRIVATE) {
            v = Val::read(v.node().add(16));
        }
        v.tag() == NAME
    }
}
