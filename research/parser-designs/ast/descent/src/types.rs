//! Types.
//!
//! Most types are one token, a name or a word like `string`, with something behind it that ends a type: `ty` recognizes them with two lookups in a table.
//! What `<` behind an operand starts, and whether `(a): b` is the head of an arrow function, shows only behind the type. The rules here try to read
//! one, and put everything back if that does not work.
//!
//! No rule changes the nodes that the pass over the leaves has made: a token may have been read as a type and be a part of an expression in the end.
use crate::expressions::Accessor;
use crate::nodes::*;
use crate::parser::*;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, set_end};
use ast_common::tag;
use oxc_ast::ast::*;
use std::ptr::null;

// The bits of `TYPES`.
/// A name that is a type or the start of one, including the words that are types by themselves.
const TYPE_NAME: u8 = 1;
/// What ends a type that is one token.
const TYPE_END: u8 = 2;
/// What a type can start with.
const TYPE_START: u8 = 4;
/// What starts a function type, perhaps, or is an operator in front of the first member of a union.
const TYPE_ODD: u8 = 8;
/// What belongs to the type in front of it, if it is on the same line: `[]`, `[A]`, and `!` and `?` from comments.
const TYPE_SUFFIX: u8 = 16;

static TYPES: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let k = i as u8;
        let name = FACTS[i] & IDENTISH != 0 || k == KwVoid || k == KwConst;
        if name && !matches!(k, KwKeyof | KwUnique | KwReadonly | KwInfer | KwAsserts) {
            t[i] |= TYPE_NAME;
        }
        if matches!(k, Comma | RParen | Semi | Eq | Gt | LBrace | RBrace | RBracket | Arrow | Colon | Eof) {
            t[i] |= TYPE_END;
        }
        if matches!(k, LBracket | Bang | Question) {
            t[i] |= TYPE_SUFFIX;
        }
        if name && k != KwConst
            || matches!(k, KwFunction | Bang | Question)
            || matches!(k, KwNull | KwTrue | KwFalse | KwThis | KwTypeof | KwNew | KwImport | LBrace | LBracket | LParen | Lt | Pipe | Amp | Minus | String)
            || matches!(k, Number | BigInt | Decimal | Float | Binary | Octal | Hex | TemplateNoSub | TemplateHead)
        {
            t[i] |= TYPE_START;
        }
        if matches!(k, LParen | Lt | KwNew | KwAbstract | Pipe | Amp) {
            t[i] |= TYPE_ODD;
        }
        i += 1;
    }
    t
};

/// For words that are a type by themselves the number of the variant, for all others 255.
static WORDS: [u8; 256] = {
    let mut t = [255; 256];
    t[KwAny as usize] = tag!(TSType::TSAnyKeyword);
    t[KwUnknown as usize] = tag!(TSType::TSUnknownKeyword);
    t[KwNumber as usize] = tag!(TSType::TSNumberKeyword);
    t[KwObject as usize] = tag!(TSType::TSObjectKeyword);
    t[KwBoolean as usize] = tag!(TSType::TSBooleanKeyword);
    t[KwString as usize] = tag!(TSType::TSStringKeyword);
    t[KwSymbol as usize] = tag!(TSType::TSSymbolKeyword);
    t[KwNever as usize] = tag!(TSType::TSNeverKeyword);
    t[KwUndefined as usize] = tag!(TSType::TSUndefinedKeyword);
    t[KwBigInt as usize] = tag!(TSType::TSBigIntKeyword);
    t[KwVoid as usize] = tag!(TSType::TSVoidKeyword);
    t
};

const REFERENCE: u8 = tag!(TSType::TSTypeReference);
const LITERAL: u8 = tag!(TSType::TSLiteralType);
const INFER: u8 = tag!(TSType::TSInferType);
const UNION: u8 = tag!(TSType::TSUnionType);
const INTERSECTION: u8 = tag!(TSType::TSIntersectionType);
const CONDITIONAL: u8 = tag!(TSType::TSConditionalType);
const OPERATOR: u8 = tag!(TSType::TSTypeOperatorType);
const FUNCTION_TYPE: u8 = tag!(TSType::TSFunctionType);
const CONSTRUCTOR_TYPE: u8 = tag!(TSType::TSConstructorType);
const PREDICATE: u8 = tag!(TSType::TSTypePredicate);
const NULLABLE: u8 = tag!(TSType::JSDocNullableType);
const NON_NULLABLE: u8 = tag!(TSType::JSDocNonNullableType);
/// A `TSTypeName` that is one name.
const ONE_NAME: u8 = tag!(TSTypeName::IdentifierReference);
pub(crate) const QUALIFIED: u8 = tag!(TSTypeName::QualifiedName);

/// What type parameters may have in front of them: `const` for functions and classes, `in` and `out` for classes, interfaces and aliases.
pub const CONST_ALLOWED: u8 = 1;
pub const VARIANCE_ALLOWED: u8 = 2 | 4;
/// How many words a `TSTypeParameter` has.
const PARAMETER: usize = 10;

// Kinds of attempts, next to the context, for the list of those that have been made in vain. Type arguments have none.
const GENERIC: u32 = 1 << 16;
const INFERRED: u32 = 1 << 17;
const PATTERN: u32 = 1 << 18;
const NO_PATTERN: u32 = 1 << 19;
const RETURNS: u32 = 1 << 20;

/// The context of the expressions inside of a type, like `[a]: b`: `await` and `yield` are names there.
const fn in_type(ctx: u32) -> u32 {
    ctx & !(AWAIT | YIELD)
}

/// Whether these are options of an import type, `{with: {a: "b", "c": "d"}}`: one property, and in its object only names and strings as keys.
fn are_options(options: &ObjectExpression) -> bool {
    let plain = |property: &ObjectPropertyKind| match property {
        ObjectPropertyKind::ObjectProperty(p) => !p.shorthand && matches!(p.key, PropertyKey::StaticIdentifier(_) | PropertyKey::StaticStringLiteral(_)),
        _ => false,
    };
    let [ObjectPropertyKind::ObjectProperty(only)] = options.properties.as_slice() else { return false };
    match &only.value {
        Expression::ObjectExpression(attributes) => !only.shorthand && attributes.properties.iter().all(plain),
        _ => !only.shorthand,
    }
}

impl<'a, const LEAVES: bool> Parser<'a, '_, LEAVES> {
    #[inline(always)]
    unsafe fn is_type(&self, i: usize, fact: u8) -> bool {
        *TYPES.get_unchecked(self.k(i) as usize) & fact != 0
    }
    #[inline(always)]
    pub(crate) unsafe fn starts_type(&self, p: usize) -> bool {
        self.is_type(p, TYPE_START)
    }
    /// Whether what stands behind the `?` in front of `p` may be a type. If not, TypeScript takes the `?` for a part of the type in front of it, which only
    /// comments can have.
    pub(crate) unsafe fn may_be_type(&self, mut p: usize) -> bool {
        while self.k(p) == LParen {
            p += 1;
            if matches!(self.k(p), RParen | At | PrivateIdent | PrivateIdentEscaped) {
                return true;
            }
        }
        match self.k(p) {
            Star | Question | Bang | Ellipsis | JsxLt | KwFunction => true,
            KwConst => false,
            Minus => matches!(self.k(p + 1), Number | BigInt | Decimal | Float | Binary | Octal | Hex),
            _ => self.starts_type(p),
        }
    }

    // ---- what other rules ask for

    /// Any type: a `TSType`.
    //
    // The functions for types call others only as the last thing they do where that is possible: then they have no registers to save.
    #[inline(never)]
    pub unsafe fn ty(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.is_type(p, TYPE_NAME) && self.is_type(p + 1, TYPE_END) {
            if let Some(v) = self.short_type(p) { (v, p + 1) } else { self.reference(p, ctx) }
        } else {
            self.full_type(p, ctx, true)
        }
    }
    /// `: T`: a `TSTypeAnnotation`.
    #[inline]
    pub unsafe fn annotation(&mut self, colon: usize, ctx: u32) -> (*const u8, usize) {
        let (v, q) = self.ty(colon + 1, ctx);
        (self.one(0, colon, q, id(colon, 2), 0, v).node(), q)
    }
    /// `: T` behind parameters, where T may be a predicate.
    #[inline]
    pub(crate) unsafe fn return_annotation(&mut self, colon: usize, ctx: u32) -> (*const u8, usize) {
        let (v, q) = self.return_type(colon + 1, ctx);
        (self.one(0, colon, q, id(colon, 2), 0, v).node(), q)
    }

    // ---- types

    /// The type that is just the token at `p`, for which `TYPE_NAME` holds, unless it is an unusual name.
    #[inline(always)]
    unsafe fn short_type(&mut self, p: usize) -> Option<Val> {
        let word = WORDS[self.k(p) as usize];
        if word != 255 {
            return Some(self.bare(word, p, p + 1, id(p, 1)));
        }
        let name = if LEAVES { Val::new(NAME, self.key_name(p)) } else { self.usual_name(p)? };
        let node = self.node(40, p, p + 1, id(p, 1), 0);
        name.with_tag(ONE_NAME).write(node.add(16));
        *node.cast::<u64>().add(4) = 0;
        Some(Val::new(REFERENCE, node))
    }

    /// `cond`: a conditional type may stand here without parentheses.
    #[inline(never)]
    unsafe fn full_type(&mut self, p: usize, ctx: u32, cond: bool) -> (Val, usize) {
        if self.is_type(p, TYPE_ODD) || self.is_full() {
            return self.odd_type(p, ctx, cond);
        }
        let (v, q) = self.part(p, ctx, cond);
        if self.is_type(q, TYPE_END) { (v, q) } else { self.joined_type(p, v, q, ctx, cond) }
    }
    #[inline(never)]
    unsafe fn odd_type(&mut self, p: usize, ctx: u32, cond: bool) -> (Val, usize) {
        if self.full(p) {
            return self.refuse(p);
        }
        let ctx = in_type(ctx);
        match self.k(p) {
            LParen if self.is_function_type(p, ctx) => return self.function_type(p, p, null(), ctx),
            Lt => {
                let (types, q) = self.type_parameters(p, ctx, CONST_ALLOWED);
                return self.function_type(p, q, types, ctx);
            }
            KwNew => return self.constructor_type(p, p, ctx),
            KwAbstract if self.k(p + 1) == KwNew => return self.constructor_type(p, p + 1, ctx),
            Pipe | Amp => {
                let none = self.nothing();
                return self.joined_type(p, none, p, ctx, cond);
            }
            _ => {}
        }
        let (v, q) = self.part(p, ctx, cond);
        self.joined_type(p, v, q, ctx, cond)
    }
    /// What can stand behind the first part `v` of a type, which ends in front of `q`: `& B`, `| C`, `extends D ? E : F`. A type that starts with an operator
    /// has no part in front of it, there `q` is `p`.
    #[inline(never)]
    unsafe fn joined_type(&mut self, p: usize, mut v: Val, mut q: usize, ctx: u32, cond: bool) -> (Val, usize) {
        if self.k(q) == Amp {
            (v, q) = self.joined::<false>(p, v, q, ctx, cond);
        }
        if self.k(q) == Pipe {
            (v, q) = self.joined::<true>(p, v, q, ctx, cond);
        }
        if !cond || self.k(q) != KwExtends || self.nl(q) {
            return (v, q);
        }
        let (extends, question) = self.full_type(q + 1, ctx, false);
        if self.k(question) != Question {
            return self.refuse(question);
        }
        let (yes, colon) = self.ty(question + 1, ctx);
        if self.k(colon) != Colon {
            return self.refuse(colon);
        }
        let (no, q) = self.ty(colon + 1, ctx);
        let node = self.node(80, p, q, id(question, 2), NO_SCOPE);
        v.write(node.add(16));
        extends.write(node.add(32));
        yes.write(node.add(48));
        no.write(node.add(64));
        (Val::new(CONDITIONAL, node), q)
    }
    /// `A | B` or, if not `OR`, `A & B`, which binds tighter, with an operator at `q` and `v` in front of it. An operator in front of the first type makes a
    /// node even of a single type.
    unsafe fn joined<const OR: bool>(&mut self, p: usize, mut v: Val, operator: usize, ctx: u32, cond: bool) -> (Val, usize) {
        let base = self.top;
        let mut q = operator;
        if q != p {
            self.push(v);
        }
        while self.k(q) == if OR { Pipe } else { Amp } {
            (v, q) = if OR { self.member_of_union(q + 1, ctx, cond) } else { self.part(q + 1, ctx, cond) };
            self.push(v);
        }
        let node = self.node(40, p, q, id(operator, 2), 0);
        self.list(base, node.add(16));
        (Val::new(if OR { UNION } else { INTERSECTION }, node), q)
    }
    #[inline(always)]
    unsafe fn member_of_union(&mut self, p: usize, ctx: u32, cond: bool) -> (Val, usize) {
        let (v, q) = if self.k(p) == Amp { (self.nothing(), p) } else { self.part(p, ctx, cond) };
        if self.k(q) == Amp { self.joined::<false>(p, v, q, ctx, cond) } else { (v, q) }
    }

    /// A type without an operator between types: `A`, `A.B<C>`, `A[]`, `keyof A`.
    #[inline(never)]
    unsafe fn part(&mut self, p: usize, ctx: u32, cond: bool) -> (Val, usize) {
        if !self.is_type(p, TYPE_NAME) {
            return self.other_part(p, ctx, cond);
        }
        let next = self.k(p + 1);
        if matches!(next, Dot | Lt) {
            // `a as number < b` compares; `number.a` is a name, `void.a` is not.
            let k = self.k(p);
            if WORDS[k as usize] == 255 || next == Dot && k != KwVoid {
                return self.reference(p, ctx);
            }
        }
        let Some(v) = self.short_type(p) else { return self.reference(p, ctx) };
        if self.is_type(p + 1, TYPE_SUFFIX) { self.indexed(p, v, p + 1, ctx) } else { (v, p + 1) }
    }
    #[inline(never)]
    unsafe fn other_part(&mut self, p: usize, ctx: u32, cond: bool) -> (Val, usize) {
        let operator = match self.k(p) {
            // `keyof.a` is a name.
            KwKeyof | KwUnique | KwReadonly | KwInfer if self.k(p + 1) == Dot => return self.reference(p, ctx),
            String => {
                let v = self.string(p).with_tag(tag!(TSLiteral::StringLiteral));
                let v = self.one(LITERAL, p, p + 1, id(p, 1), 0, v);
                return if self.is_type(p + 1, TYPE_SUFFIX) { self.indexed(p, v, p + 1, ctx) } else { (v, p + 1) };
            }
            KwKeyof => TSTypeOperatorOperator::Keyof,
            KwUnique => TSTypeOperatorOperator::Unique,
            KwReadonly => TSTypeOperatorOperator::Readonly,
            KwInfer => return self.inferred_type(p, ctx, cond),
            _ => return self.bracketed_type(p, ctx),
        };
        self.operator_type(p, operator, ctx, cond)
    }
    /// `keyof A`
    #[inline(never)]
    unsafe fn operator_type(&mut self, p: usize, operator: TSTypeOperatorOperator, ctx: u32, cond: bool) -> (Val, usize) {
        if self.full(p) {
            return self.refuse(p);
        }
        let (v, q) = self.part(p + 1, ctx, cond);
        (self.one(OPERATOR, p, q, id(p, 2), operator as u32, v), q)
    }
    /// `infer A`, `infer A extends B`
    #[inline(never)]
    unsafe fn inferred_type(&mut self, p: usize, ctx: u32, cond: bool) -> (Val, usize) {
        let name = p + 1;
        if !self.is(name, IDENTISH) {
            return self.refuse(name);
        }
        let mut q = name + 1;
        let mut constraint = Val(NONE_TYPE as u64);
        if self.k(q) == KwExtends && !self.failed() && !(cond && self.in_vain(q, ctx | INFERRED)) {
            // A constraint, unless `?` shows that this is the condition around it.
            let saved = self.save();
            let (v, e) = self.full_type(q + 1, ctx, false);
            if !cond || !self.failed() && self.k(e) != Question {
                (constraint, q) = (v, e);
            } else {
                self.give_up(saved, q, e, ctx | INFERRED);
            }
        }
        let parameter = self.type_parameter_node(name, name, q, 0, constraint, Val(NONE_TYPE as u64));
        let node = self.node(24, p, q, id(p, 2), 0);
        *node.cast::<*mut u8>().add(2) = parameter;
        (Val::new(INFER, node), q)
    }

    /// Ends an attempt at `p` that has failed, after reading up to `e` or to the error.
    unsafe fn give_up(&mut self, saved: Saved, p: usize, e: usize, what: u32) {
        let end = if self.failed() { self.err } else { e };
        self.restore(saved);
        self.note(p, end, what);
    }

    /// Whether the parenthesis at `p` starts parameters: `( )`, `( ...`, `(a :`, `(a ,`, `(a ?`, `(a = `, `(a) =>`, and the same behind a pattern.
    unsafe fn is_function_type(&mut self, p: usize, ctx: u32) -> bool {
        let mut q = p + 2;
        match self.k(p + 1) {
            RParen | Ellipsis => return true,
            LBrace | LBracket => {
                if self.in_vain(p, ctx | PATTERN) || self.in_vain(p, ctx | NO_PATTERN) {
                    return self.in_vain(p, ctx | PATTERN);
                }
                let mut depth = 1;
                while depth > 0 {
                    match self.k(q) {
                        LBrace | LBracket | LParen => depth += 1,
                        RBrace | RBracket | RParen => depth -= 1,
                        Eof => return false,
                        _ => {}
                    }
                    q += 1;
                }
            }
            KwThis => {}
            _ if self.is(p + 1, IDENTISH) => {}
            _ => return false,
        }
        let yes = match self.k(q) {
            Colon | Comma | Question | Eq => true,
            RParen if self.k(q + 1) == Arrow => {
                if q == p + 2 || self.failed() {
                    return true;
                }
                // `(a): ({ b: c; d: e }) => f`: the braces have to be a pattern.
                let saved = self.save();
                let (_, e) = self.binding(p + 1, fresh(ctx));
                let fine = !self.failed() && e == q;
                self.restore(saved);
                fine
            }
            _ => false,
        };
        if q > p + 2 && !self.failed() {
            self.note(p, q, ctx | if yes { PATTERN } else { NO_PATTERN });
        }
        yes
    }
    /// `(a: B) => C` from the parenthesis at `open` on.
    unsafe fn function_type(&mut self, p: usize, open: usize, types: *const u8, ctx: u32) -> (Val, usize) {
        let params = self.parameters(open, FormalParameterKind::Signature, fresh(ctx));
        let (returns, q) = self.arrow_and_type(params.end, ctx);
        let node = self.node(48, p, q, id(params.end, 2), NO_SCOPE);
        *node.cast::<*const u8>().add(2) = types;
        *node.cast::<*const u8>().add(3) = params.this;
        *node.cast::<*mut u8>().add(4) = params.node;
        *node.cast::<*const u8>().add(5) = returns;
        (Val::new(FUNCTION_TYPE, node), q)
    }
    /// `=> C`, which is a type annotation as well.
    unsafe fn arrow_and_type(&mut self, arrow: usize, ctx: u32) -> (*const u8, usize) {
        if self.k(arrow) != Arrow {
            let q = self.fail(arrow);
            return (self.nothing().node(), q);
        }
        let (v, q) = self.return_type(arrow + 1, ctx);
        (self.one(0, arrow, q, id(arrow, 3), 0, v).node(), q)
    }
    /// `new (a: B) => C` with `new` at `new`.
    unsafe fn constructor_type(&mut self, p: usize, new: usize, ctx: u32) -> (Val, usize) {
        let (mut types, mut open) = (null(), new + 1);
        if self.k(open) == Lt {
            (types, open) = self.type_parameters(open, ctx, CONST_ALLOWED);
        }
        let params = self.parameters(open, FormalParameterKind::Signature, fresh(ctx));
        let (returns, q) = self.arrow_and_type(params.end, ctx);
        if !params.this.is_null() {
            return self.refuse(open + 1);
        }
        let node = self.node(48, p, q, id(new, 2), NO_SCOPE);
        *node.cast::<*const u8>().add(2) = types;
        *node.cast::<*mut u8>().add(3) = params.node;
        *node.cast::<*const u8>().add(4) = returns;
        *node.cast::<u64>().add(5) = (new != p) as u64;
        (Val::new(CONSTRUCTOR_TYPE, node), q)
    }
    /// What a function returns: a type or `a is T`. The other predicates, `this is T` and `asserts a is T`, are types like all others for the grammar.
    unsafe fn return_type(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.k(p + 1) == KwIs && (self.is(p, IDENTISH) || self.k(p) == KwThis) && !self.nl(p + 1) {
            return self.predicate(p, p, ctx);
        }
        self.ty(p, ctx)
    }
    /// A predicate with the name at `name`, in front of which `asserts` may stand at `p`.
    #[inline(never)]
    unsafe fn predicate(&mut self, p: usize, name: usize, ctx: u32) -> (Val, usize) {
        let mut q = name + 1;
        let mut annotation = null();
        if self.k(q) == KwIs {
            let (v, e) = self.ty(q + 1, ctx);
            annotation = self.one(0, q + 1, e, id(q, 3), 0, v).node().cast_const();
            q = e;
        }
        let what = if self.k(name) == KwThis {
            self.bare(tag!(TSTypePredicateName::This), name, name + 1, id(name, 1))
        } else {
            Val::new(tag!(TSTypePredicateName::Identifier), self.key_name(name))
        };
        // With `asserts` that is its token, else `is`.
        let node = self.node(40, p, q, id(if p < name { p } else { p + 1 }, 2), (p < name) as u32);
        what.write(node.add(16));
        *node.cast::<*const u8>().add(4) = annotation;
        (Val::new(PREDICATE, node), q)
    }

    /// `a.b.c`: a `TSTypeName`.
    #[inline]
    pub(crate) unsafe fn type_name(&mut self, p: usize) -> (Val, usize) {
        let name = Val::new(ONE_NAME, self.key_name(p));
        if self.k(p + 1) == Dot { self.qualified(p, name) } else { (name, p + 1) }
    }
    /// `.b.c` behind the name or `this` at `p`.
    pub(crate) unsafe fn qualified(&mut self, p: usize, mut name: Val) -> (Val, usize) {
        let mut q = p + 1;
        while self.k(q) == Dot {
            if !self.is(q + 1, NAMEISH) {
                return self.refuse(q + 1);
            }
            let node = self.take(64);
            self.name_behind_dot(node.add(32), q + 1);
            q += 2;
            self.head(node, p, q, id(q - 1, 1), 0);
            name.write(node.add(16));
            name = Val::new(QUALIFIED, node);
        }
        (name, q)
    }
    /// Type arguments, if there are any on the same line.
    #[inline(always)]
    unsafe fn arguments_of_name(&mut self, q: usize, ctx: u32) -> (*const u8, usize) {
        if self.k(q) == Lt && !self.nl(q) { self.type_arguments(q, ctx) } else { (null(), q) }
    }

    /// `[]`, `[B]`, `!`, `?` behind the type `v` that ends in front of `q`
    #[inline(never)]
    unsafe fn indexed(&mut self, p: usize, mut v: Val, mut q: usize, ctx: u32) -> (Val, usize) {
        while self.is_type(q, TYPE_SUFFIX) && !self.nl(q) {
            let open = q;
            if self.k(open) != LBracket {
                let tag = if self.k(open) == Bang { NON_NULLABLE } else { NULLABLE };
                if tag == NULLABLE && self.may_be_type(open + 1) {
                    break;
                }
                q = open + 1;
                v = self.one(tag, p, q, id(open, 2), 1, v);
            } else if self.k(open + 1) == RBracket {
                q = open + 2;
                v = self.one(tag!(TSType::TSArrayType), p, q, id(open, 2), 0, v);
            } else {
                let (index, e) = self.ty(open + 1, ctx);
                q = self.expect(e, RBracket);
                v = self.two(tag!(TSType::TSIndexedAccessType), p, q, id(open, 2), 0, v, index);
            }
        }
        (v, q)
    }
    /// `!A`, `?A` and `?` without a type, which only comments should have. TypeScript reads them everywhere, to say so.
    #[cold]
    #[inline(never)]
    unsafe fn commented(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.full(p) {
            return self.refuse(p);
        }
        let first = p + 1;
        let k = self.k(first);
        if self.k(p) == Question {
            if matches!(k, Comma | RBrace | RParen | Gt | Eq | Pipe | TemplateMiddle | TemplateTail | TemplateMiddleCooked | TemplateTailCooked) {
                return (self.bare(tag!(TSType::JSDocUnknownType), p, first, id(p, 2)), first);
            }
            let (v, q) = self.ty(first, ctx);
            return (self.one(NULLABLE, p, q, id(p, 2), 0, v), q);
        }
        // What stands behind the next type belongs to all of this.
        let (v, q) = if self.is(first, IDENTISH) && (WORDS[k as usize] == 255 || self.k(first + 1) == Dot) {
            self.reference_alone(first, ctx)
        } else if WORDS[k as usize] != 255 {
            (self.bare(WORDS[k as usize], first, first + 1, id(first, 1)), first + 1)
        } else {
            self.other_type(first, ctx)
        };
        (self.one(NON_NULLABLE, p, q, id(p, 2), 0, v), q)
    }
    /// `a.b<C>`
    #[inline(never)]
    unsafe fn reference(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.reference_alone(p, ctx);
        if self.is_type(q, TYPE_SUFFIX) { self.indexed(p, v, q, ctx) } else { (v, q) }
    }
    /// The same without what follows it.
    #[inline(always)]
    unsafe fn reference_alone(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (name, q) = self.type_name(p);
        let (arguments, q) = self.arguments_of_name(q, ctx);
        let node = self.node(40, p, q, id(p, 1), 0);
        name.write(node.add(16));
        *node.cast::<*const u8>().add(4) = arguments;
        (Val::new(REFERENCE, node), q)
    }
    #[inline(never)]
    unsafe fn bracketed_type(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.other_type(p, ctx);
        if self.is_type(q, TYPE_SUFFIX) { self.indexed(p, v, q, ctx) } else { (v, q) }
    }
    /// The types that start with something else than a name.
    unsafe fn other_type(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let q = p + 1;
        let literal = match self.k(p) {
            Number | Decimal | Float | Binary | Octal | Hex => tag!(TSLiteral::NumericLiteral),
            BigInt => tag!(TSLiteral::BigIntLiteral),
            KwTrue | KwFalse => tag!(TSLiteral::BooleanLiteral),
            String => tag!(TSLiteral::StringLiteral),
            TemplateNoSub => tag!(TSLiteral::TemplateLiteral),
            KwNull => return (self.bare(tag!(TSType::TSNullKeyword), p, q, id(p, 1)), q),
            KwThis if self.k(q) == KwIs && !self.nl(q) => return self.predicate(p, p, ctx),
            KwThis => return (self.bare(tag!(TSType::TSThisType), p, q, id(p, 1)), q),
            KwAsserts if (self.is(q, IDENTISH) || self.k(q) == KwThis) && !self.nl(q) => return self.predicate(p, q, ctx),
            KwAsserts => return self.reference_alone(p, ctx),
            LBrace => {
                if self.is_mapped(p) {
                    return self.mapped_type(p, ctx);
                }
                let (node, q) = self.type_members(p, in_type(ctx));
                return (Val::new(tag!(TSType::TSTypeLiteral), node), q);
            }
            LBracket => return self.tuple(p, ctx),
            LParen => {
                let (v, q) = self.ty(q, ctx);
                let q = self.expect(q, RParen);
                return (self.one(tag!(TSType::TSParenthesizedType), p, q, id(p, 2), 0, v), q);
            }
            KwTypeof => return self.query(p, ctx),
            KwImport => return self.import_type(p, ctx),
            Minus if matches!(self.k(q), Number | BigInt | Decimal | Float | Binary | Octal | Hex) => {
                let number = self.leaf(q);
                let v = self.one(tag!(TSLiteral::UnaryExpression), p, q + 1, id(p, 2), UnaryOperator::UnaryNegation as u32, number);
                return (self.one(LITERAL, p, q + 1, id(p, 1), 0, v), q + 1);
            }
            TemplateHead => {
                let node = self.take(64);
                let q = self.template::<true>(node, p, ctx, false);
                return (Val::new(tag!(TSType::TSTemplateLiteralType), node), q);
            }
            Bang | Question => return self.commented(p, ctx),
            // To the parser of TypeScript a reserved word is as good a name of a type as any.
            _ if self.is(p, NAMEISH) => return self.reference_alone(p, ctx),
            _ => return self.refuse(p),
        };
        let v = self.leaf(p).with_tag(literal);
        // At a template 1 is for a statement that ends with it.
        let which = 1 + (self.k(p) == TemplateNoSub) as u32;
        (self.one(LITERAL, p, q, id(p, which), 0, v), q)
    }

    /// `typeof a.b<C>`, `typeof import("a")`
    unsafe fn query(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let name = p + 1;
        let (what, q) = match self.k(name) {
            KwImport => {
                let (v, q) = self.import_type(name, ctx);
                (v.with_tag(tag!(TSTypeQueryExprName::TSImportType)), q)
            }
            KwThis => {
                let v = self.leaf(name).with_tag(tag!(TSTypeName::ThisExpression));
                self.qualified(name, v)
            }
            _ if self.is(name, NAMEISH) => self.type_name(name),
            _ => return self.refuse(name),
        };
        let (arguments, q) = if self.k(name) == KwImport { (null(), q) } else { self.arguments_of_name(q, ctx) };
        let node = self.node(40, p, q, id(p, 2), 0);
        what.write(node.add(16));
        *node.cast::<*const u8>().add(4) = arguments;
        (Val::new(tag!(TSType::TSTypeQuery), node), q)
    }
    /// `import("a", { with: {} }).b<C>`
    unsafe fn import_type(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.k(p + 1) != LParen || self.k(p + 2) != String {
            return self.refuse(p + 1);
        }
        let node = self.take(96);
        self.string_at(node.add(16), p + 2);
        let mut q = p + 3;
        let mut options = null();
        if self.k(q) == Comma {
            let word = q + 2;
            if self.k(q + 1) != LBrace || self.k(word) != KwWith && !self.is_word(word, "assert") {
                return self.refuse(word);
            }
            let (v, e) = self.object(q + 1, OPERAND | fresh(in_type(ctx)));
            if self.failed() || !are_options(&*v.node().cast()) {
                return self.refuse(word);
            }
            options = v.node().cast_const();
            q = e;
        }
        q = self.expect(q, RParen);
        let mut qualifier = Val(NONE_QUALIFIER as u64);
        let first = q + 1;
        while self.k(q) == Dot {
            if !self.is(q + 1, NAMEISH) {
                return self.refuse(q + 1);
            }
            if q + 1 == first {
                let name = self.take(32);
                self.name_behind_dot(name, first);
                qualifier = Val::new(tag!(TSImportTypeQualifier::Identifier), name);
            } else {
                let node = self.node(64, first, q + 2, id(q + 1, 1), 0);
                qualifier.write(node.add(16));
                self.name_behind_dot(node.add(32), q + 1);
                qualifier = Val::new(tag!(TSImportTypeQualifier::QualifiedName), node);
            }
            q += 2;
        }
        let (arguments, q) = self.arguments_of_name(q, ctx);
        self.head(node, p, q, id(p, 2), 0);
        *node.cast::<*const u8>().add(8) = options;
        qualifier.write(node.add(72));
        *node.cast::<*const u8>().add(11) = arguments;
        (Val::new(tag!(TSType::TSImportType), node), q)
    }

    /// `[A, b: C, D?, ...E]`
    unsafe fn tuple(&mut self, open: usize, ctx: u32) -> (Val, usize) {
        let base = self.top;
        let mut q = open + 1;
        while self.k(q) != RBracket {
            let first = q;
            let rest = self.k(q) == Ellipsis;
            q += rest as usize;
            let p = q;
            let optional = self.k(p + 1) == Question;
            let mut v;
            if self.is(p, NAMEISH) && self.k(p + 1 + optional as usize) == Colon {
                let node = self.take(64);
                self.name_at(node.add(16), p, 0);
                (v, q) = self.ty(p + 2 + optional as usize, ctx);
                v.write(node.add(48));
                if v.tag() == NULLABLE {
                    q = self.fail(p);
                }
                self.head(node, p, q, id(p, 1), optional as u32);
                v = Val::new(tag!(TSTupleElement::TSNamedTupleMember), node);
            } else {
                (v, q) = self.ty(p, ctx);
                // In `keyof a?` or `a | b?` the `?` belongs to the last type in there.
                if v.tag() == NULLABLE && *v.node().add(12) != 0 && !rest {
                    v = v.with_tag(tag!(TSTupleElement::TSOptionalType));
                }
            }
            if rest {
                v = self.one(tag!(TSTupleElement::TSRestType), first, q, id(first, 2), 0, v);
            }
            self.push(v);
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        let q = self.expect(q, RBracket);
        let node = self.node(40, open, q, id(open, 2), 0);
        self.list(base, node.add(16));
        (Val::new(tag!(TSType::TSTupleType), node), q)
    }

    // ---- type arguments and parameters

    /// `<A, B>`: a `TSTypeParameterInstantiation`.
    #[inline]
    pub unsafe fn type_arguments(&mut self, open: usize, ctx: u32) -> (*const u8, usize) {
        self.type_arguments_of::<false>(open, ctx)
    }
    /// The same behind an operand, where `await` and `yield` can be operators.
    pub(crate) unsafe fn type_arguments_of_operand(&mut self, open: usize, ctx: u32) -> (*const u8, usize) {
        self.type_arguments_of::<true>(open, ctx)
    }
    unsafe fn type_arguments_of<const OPERAND: bool>(&mut self, open: usize, ctx: u32) -> (*const u8, usize) {
        let base = self.top;
        let mut q = open + 1;
        loop {
            // Reserved words are no types here.
            if !self.starts_type(q) || OPERAND && matches!(self.k(q), KwAwait | KwYield) && !self.is_name(q, ctx) {
                q = self.fail(q);
                break;
            }
            let (v, e) = self.ty(q, ctx);
            self.push(v);
            q = e;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
            if self.k(q) == Gt {
                break;
            }
        }
        let q = self.expect(q, Gt);
        if self.failed() {
            // Behind an operand they make no more sense. An attempt that starts further left gets there next.
            self.note(open, self.err, ctx);
        }
        let node = self.node(40, open, q, id(open, 2), 0);
        self.list(base, node.add(16));
        (node, q)
    }

    /// Type arguments behind an operand. The token is 0 if this is a comparison.
    pub(crate) unsafe fn try_type_arguments(&mut self, p: usize, ctx: u32) -> (*const u8, usize) {
        if self.failed() || !self.starts_type(p + 1) || self.in_vain(p, ctx) {
            return (null(), 0);
        }
        let saved = self.save();
        let (types, q) = self.type_arguments_of_operand(p, ctx);
        if !self.failed() && self.follows_type_arguments(q) {
            // `a<b>` has no members.
            let k = self.k(q);
            if k == Dot || k == OptionalChain && !matches!(self.k(q + 1), LParen | LBracket | Lt) {
                return (types, self.fail(q));
            }
            return (types, q);
        }
        self.give_up(saved, p, q, ctx);
        (null(), 0)
    }
    unsafe fn follows_type_arguments(&self, q: usize) -> bool {
        match self.k(q) {
            LParen | TemplateNoSub | TemplateHead => true,
            Lt | JsxLt | Gt | Ge | RShift | RShiftEq | URShift | URShiftEq | Plus | Minus => false,
            KwIn | KwInstanceof | KwAs | KwSatisfies | Slash => true,
            LBrace | LBracket | Number | BigInt | Decimal | Float | Binary | Octal | Hex | String | RegExp | Bang | Tilde | PlusPlus | MinusMinus
            | PrivateIdent | PrivateIdentEscaped | At => self.nl(q),
            // Keywords that cannot start an expression end it.
            KwExtends | KwCase | KwCatch | KwDefault | KwElse | KwExport | KwFinally => true,
            k if k == Ident || k == IdentEscaped || k >= KwBreak => self.nl(q),
            _ => true,
        }
    }

    /// `<A, const B extends C = D>`: a `TSTypeParameterDeclaration`.
    pub unsafe fn type_parameters(&mut self, open: usize, ctx: u32, allowed: u8) -> (*const u8, usize) {
        let base = self.top;
        let mut q = open + 1;
        while self.k(q) != Gt {
            let p = q;
            let mut seen = 0;
            while !self.nl(q + 1) {
                let modifier = match self.k(q) {
                    KwConst => CONST_ALLOWED,
                    KwIn => 2,
                    KwOut if !matches!(self.k(q + 1), Comma | Eq | Gt) => 4,
                    _ => break,
                };
                if allowed & !seen & modifier == 0 {
                    self.fail(q);
                }
                seen |= modifier;
                q += 1;
            }
            if !self.is(q, IDENTISH) || self.failed() {
                q = self.fail(q);
                break;
            }
            let name = q;
            q += 1;
            let entry = self.top.cast::<u8>();
            self.top = self.top.add(PARAMETER);
            let (mut constraint, mut default) = (Val(NONE_TYPE as u64), Val(NONE_TYPE as u64));
            if self.k(q) == KwExtends {
                (constraint, q) = self.ty(q + 1, ctx);
            }
            if self.k(q) == Eq {
                (default, q) = self.ty(q + 1, ctx);
            }
            self.name_at(entry.add(16), name, 0);
            constraint.write(entry.add(48));
            default.write(entry.add(64));
            let flags = (seen >> 1 & 1) as u32 | ((seen >> 2 & 1) as u32) << 8 | ((seen & 1) as u32) << 16;
            self.head(entry, p, q, id(name, 1), flags);
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        let q = self.expect(q, Gt);
        let node = self.node(40, open, q, id(open, 2), 0);
        self.structs::<PARAMETER>(base, node.add(16));
        (node, q)
    }
    /// A `TSTypeParameter` of its own.
    unsafe fn type_parameter_node(&mut self, p: usize, name: usize, q: usize, flags: u32, constraint: Val, default: Val) -> *mut u8 {
        let node = self.node(80, p, q, id(name, 1), flags);
        self.name_at(node.add(16), name, 0);
        constraint.write(node.add(48));
        default.write(node.add(64));
        node
    }

    /// `this: T` as the first parameter: a `TSThisParameter`.
    pub(crate) unsafe fn this_parameter(&mut self, p: usize, ctx: u32) -> (*const u8, usize) {
        let (annotation, q) = if self.k(p + 1) == Colon { self.annotation(p + 1, ctx) } else { (null(), p + 1) };
        let node = self.node(32, p, q, id(p, 3), 0);
        *node.cast::<u64>().add(2) = self.start(p) as u64 | (self.end(p) as u64) << 32;
        *node.cast::<*const u8>().add(3) = annotation;
        (node, q)
    }

    // ---- members of types

    unsafe fn is_mapped(&self, open: usize) -> bool {
        let mut q = open + 1;
        if matches!(self.k(q), Plus | Minus) {
            return self.k(q + 1) == KwReadonly;
        }
        q += (self.k(q) == KwReadonly) as usize;
        self.k(q) == LBracket && self.is(q + 1, IDENTISH) && self.k(q + 2) == KwIn
    }
    /// `{ -readonly [K in T as U]-?: V; }`
    unsafe fn mapped_type(&mut self, open: usize, ctx: u32) -> (Val, usize) {
        let mut q = open + 1;
        // `+a`, `-a`, `a` or nothing
        let modifier = |s: &Self, q: &mut usize, word: u8| {
            let sign = match s.k(*q) {
                Plus => Some(TSMappedTypeModifierOperator::Plus),
                Minus => Some(TSMappedTypeModifierOperator::Minus),
                _ => None,
            };
            let at = *q + sign.is_some() as usize;
            if s.k(at) != word {
                return None;
            }
            *q = at + 1;
            Some(sign.unwrap_or(TSMappedTypeModifierOperator::True))
        };
        let readonly = modifier(self, &mut q, KwReadonly);
        if self.k(q) != LBracket || !self.is(q + 1, IDENTISH) || self.k(q + 2) != KwIn {
            return self.refuse(q);
        }
        let key = self.name_as(q + 1, 0);
        let (constraint, mut q) = self.ty(q + 3, ctx);
        let mut name_type = Val(NONE_TYPE as u64);
        if self.k(q) == KwAs {
            (name_type, q) = self.ty(q + 1, ctx);
        }
        q = self.expect(q, RBracket);
        let optional = modifier(self, &mut q, Question);
        let mut annotation = Val(NONE_TYPE as u64);
        if self.k(q) == Colon {
            (annotation, q) = self.ty(q + 1, ctx);
        }
        q += (self.k(q) == Semi) as usize;
        let q = self.expect(q, RBrace);
        if self.failed() {
            return self.refuse(q);
        }
        let with = self.with(id(open, 2));
        let x = TSMappedType::new(self.span(open, q), key, constraint.get(), name_type.get(), annotation.get(), optional, readonly, &with);
        (self.put(tag!(TSType::TSMappedType), x), q)
    }

    /// `{ .. }` of an interface or a type: a `TSInterfaceBody` or `TSTypeLiteral`, which are the same.
    pub(crate) unsafe fn type_members(&mut self, open: usize, ctx: u32) -> (*mut u8, usize) {
        let mut q = self.expect(open, LBrace);
        let base = self.top;
        while !matches!(self.k(q), RBrace | Eof) {
            let (v, e) = self.type_member(q, ctx);
            self.push(v);
            q = e;
            match self.k(q) {
                Semi | Comma => {
                    // It belongs to the member.
                    set_end(v.node(), self.end(q));
                    q += 1;
                }
                RBrace => {}
                _ => {
                    if !self.nl(q) {
                        q = self.fail(q);
                    }
                }
            }
        }
        let q = self.expect(q, RBrace);
        let node = self.node(40, open.min(self.n), q, id(open, 2), 0);
        self.list(base, node.add(16));
        (node, q)
    }
    /// A `TSSignature`.
    #[inline(always)]
    unsafe fn type_member(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        // Nearly all of them are like `readonly a?: b`, where nobody can know whether the first and the third token are there.
        let name = p + (self.k(p) == KwReadonly) as usize;
        let colon = name + 1 + (self.k(name + 1) == Question) as usize;
        if self.k(colon) == Colon && self.is(name, KEY) && (name == p || !self.nl(name)) {
            let key = self.key(name);
            let (annotation, q) = self.annotation(colon, ctx);
            let flags = (colon - name - 1) as u32 | ((name - p) as u32) << 8;
            return (self.property_signature(p, q, flags, key, annotation), q);
        }
        self.odd_member(p, ctx)
    }
    #[inline(never)]
    unsafe fn odd_member(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (k, next) = (self.k(p), self.k(p + 1));
        if matches!(k, LParen | Lt) {
            let s = self.signature(p, ctx);
            let node = self.node(48, p, s.end, id(p, 3), NO_SCOPE);
            *node.cast::<[*const u8; 6]>() = [*node.cast(), *node.cast::<*const u8>().add(1), s.types, s.this, s.params, s.returns];
            return (Val::new(tag!(TSSignature::TSCallSignatureDeclaration), node), s.end);
        }
        if k == KwNew && matches!(next, LParen | Lt) {
            let s = self.signature(p + 1, ctx);
            if !s.this.is_null() {
                return self.refuse(p + 1);
            }
            let node = self.node(40, p, s.end, id(p, 3), NO_SCOPE);
            *node.cast::<*const u8>().add(2) = s.types;
            *node.cast::<*const u8>().add(3) = s.params;
            *node.cast::<*const u8>().add(4) = s.returns;
            return (Val::new(tag!(TSSignature::TSConstructSignatureDeclaration), node), s.end);
        }
        let mut q = p;
        while self.k(q) == KwReadonly && !self.is(q + 1, ENDS_NAME) && !self.nl(q + 1) {
            q += 1;
        }
        let readonly = q != p;
        let mut kind = TSMethodSignatureKind::Method;
        let mut accessor = Accessor::None;
        if self.k(q) == Ident && !self.is(q + 1, ENDS_NAME) {
            match self.text(q) {
                "get" => (kind, accessor, q) = (TSMethodSignatureKind::Get, Accessor::Get, q + 1),
                "set" => (kind, accessor, q) = (TSMethodSignatureKind::Set, Accessor::Set, q + 1),
                _ => {}
            }
        }
        let (key, mut q) = match self.k(q) {
            LBracket if self.k(q + 2) == Colon && self.is(q + 1, IDENTISH) => {
                let (node, e) = self.index_signature(q, ctx);
                *node.cast::<u32>() = self.start(p);
                *node.add(12) = readonly as u8;
                return (Val::new(tag!(TSSignature::TSIndexSignature), node), e);
            }
            LBracket => self.computed_key(q, ctx),
            _ if self.is(q, KEY) => (self.key(q), q + 1),
            _ => return self.refuse(q),
        };
        let optional = self.k(q) == Question && accessor == Accessor::None;
        q += optional as usize;
        if matches!(self.k(q), LParen | Lt) {
            let s = self.signature(q, ctx);
            if accessor != Accessor::None && !self.failed() && !(s.this.is_null() && Self::fits_accessor(accessor, s.types, s.params, s.returns)) {
                return self.refuse(q);
            }
            let node = self.node(72, p, s.end, id(p, 3), NO_SCOPE);
            key.write(node.add(16));
            *node.cast::<*const u8>().add(4) = s.types;
            *node.cast::<*const u8>().add(5) = s.this;
            *node.cast::<*const u8>().add(6) = s.params;
            *node.cast::<*const u8>().add(7) = s.returns;
            *node.cast::<u64>().add(8) = optional as u64 | (kind as u64) << 8;
            return (Val::new(tag!(TSSignature::TSMethodSignature), node), s.end);
        }
        if accessor != Accessor::None {
            return self.refuse(q);
        }
        let mut annotation = null();
        if self.k(q) == Colon {
            (annotation, q) = self.annotation(q, ctx);
        }
        (self.property_signature(p, q, optional as u32 | (readonly as u32) << 8, key, annotation), q)
    }
    #[inline(always)]
    unsafe fn property_signature(&mut self, p: usize, q: usize, flags: u32, key: Val, annotation: *const u8) -> Val {
        let node = self.node(40, p, q, id(p, 3), flags);
        key.write(node.add(16));
        *node.cast::<*const u8>().add(4) = annotation;
        Val::new(tag!(TSSignature::TSPropertySignature), node)
    }
    /// `<T>(a: B): C`
    unsafe fn signature(&mut self, mut q: usize, ctx: u32) -> Signature {
        let (mut types, mut returns) = (null(), null());
        if self.k(q) == Lt {
            (types, q) = self.type_parameters(q, ctx, CONST_ALLOWED);
        }
        let params = self.parameters(q, FormalParameterKind::Signature, fresh(ctx));
        q = params.end;
        if self.k(q) == Colon {
            (returns, q) = self.return_annotation(q, ctx);
        }
        Signature { types, this: params.this, params: params.node, returns, end: q }
    }
    /// `[key: T]: U`: a `TSIndexSignature`.
    pub(crate) unsafe fn index_signature(&mut self, open: usize, ctx: u32) -> (*mut u8, usize) {
        let name = open + 1;
        let node = self.take(64);
        self.name_at(node.add(16), name, 1);
        // The name and the parameter are one node: the span of the parameter goes up to the end of its type.
        let (annotation, q) = self.annotation(name + 1, ctx);
        self.head(node.add(16), name, q, id(name, 1), 0);
        *node.cast::<*const u8>().add(6) = annotation;
        let q = self.expect(q, RBracket);
        if self.k(q) != Colon {
            return (node, self.fail(q));
        }
        let (annotation, q) = self.annotation(q, ctx);
        *node.cast::<*const u8>().add(7) = annotation;
        self.head(node, open, q, id(open, 3), 0);
        (node, q)
    }

    // ---- where only trying helps

    /// `<T>(a: T) => b` with the angle at `lt`. The token is 0 if it is something else.
    #[inline(never)]
    pub(crate) unsafe fn generic_arrow(&mut self, lt: usize, first: usize, asynchronous: u32, ctx: u32) -> (Val, usize) {
        let no = (self.nothing(), 0);
        let (k, next) = (self.k(lt + 1), self.k(lt + 2));
        // In TSX `async <a>(b) => c` has to be `async <a,>(b) => c`, else TypeScript reads a call.
        if self.jsx && first != lt && !matches!(self.k(lt + 2 + (k == KwConst) as usize), Comma | Eq | KwExtends) {
            return no;
        }
        let head = k == KwConst || self.is(lt + 1, IDENTISH) && matches!(next, Gt | Comma | KwExtends | Eq);
        if self.failed() || !head || self.in_vain(lt, ctx | GENERIC) {
            return no;
        }
        let saved = self.save();
        let (types, mut q) = self.type_parameters(lt, ctx, CONST_ALLOWED);
        if self.k(q) == LParen {
            let params = self.parameters(q, FormalParameterKind::ArrowFormalParameters, fresh(ctx) | asynchronous);
            let (v, e) = self.arrow_of(first, params.node, types, params.end, asynchronous, ctx);
            if !self.failed() && (ctx & BRANCH == 0 || self.k(e) == Colon) {
                return (v, e);
            }
            q = e;
        }
        self.give_up(saved, lt, q, ctx | GENERIC);
        no
    }

    /// `(a, b): T => c` with the colon at `colon`. What is in the parentheses from `open` on has been read as expressions that lie on the stack from `base`
    /// on, and as `rest`. The token is 0 if it is something else; then nothing has happened to them.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn try_return_type(
        &mut self,
        first: usize,
        open: usize,
        base: *mut u64,
        colon: usize,
        rest: *const u8,
        asynchronous: u32,
        ctx: u32,
    ) -> (Val, usize) {
        let no = (self.nothing(), 0);
        if self.failed() || self.in_vain(colon, ctx | RETURNS) {
            return no;
        }
        let len = self.top.offset_from_unsigned(base);
        for i in 0..len {
            let mut v = Val(*base.add(i));
            if v.tag() == SPREAD && i + 1 == len {
                v = Val::read(v.node().add(16));
                if v.tag() == ASSIGNMENT {
                    return no;
                }
            }
            if !self.can_bind(v) {
                return no;
            }
        }
        let saved = self.save();
        let (returns, mut q) = self.return_annotation(colon, ctx);
        if self.k(q) == Arrow {
            // The parameters stay expressions until it is clear that they are none.
            let (v, e) = self.arrow(first, null(), null(), returns, q, asynchronous, ctx);
            if !self.failed() && (ctx & BRANCH == 0 || self.k(e) == Colon) {
                let params = self.plain_parameters(open, base, colon, rest, FormalParameterKind::ArrowFormalParameters);
                *v.node().cast::<*const u8>().add(3) = params;
                return (v, e);
            }
            q = e;
        }
        self.give_up(saved, colon, q, ctx | RETURNS);
        no
    }

    /// `<T>a`
    pub(crate) unsafe fn assertion(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.jsx {
            return self.refuse(p);
        }
        let (t, q) = self.ty(p + 1, ctx);
        let q = self.expect(q, Gt);
        let (v, q) = self.binary(q, POWER | ctx);
        (self.two(ASSERTION, p, q, id(p, 2), 0, t, v), q)
    }
}

/// The parts of a call signature or method signature.
struct Signature {
    types: *const u8,
    this: *const u8,
    params: *const u8,
    returns: *const u8,
    end: usize,
}
