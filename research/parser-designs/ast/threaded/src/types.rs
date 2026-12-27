//! Types, as functions like those in rare.rs.
//!
//! Most types are one token, a name, a literal or a word like `string`, with something behind it that ends a type: `ty` recognizes them with two lookups in a
//! table, and `single` writes them without asking which of these it is. What `<` behind an operand starts, and whether `(a): b` is the head of an arrow
//! function, shows only behind the type. The rules for that try to read one, and put everything back if that does not work.
use crate::engine::*;
use crate::rare::{Listed, TS_INSTANTIATION, read, with_tag};
use crate::simd::{likely, unlikely};
use ast_common::kinds::*;
use ast_common::{are_options, tag};
use oxc_ast::ast::*;

// The bits of `TYPES`.
/// A token that is a type by itself.
const SINGLE: u8 = 1;
/// What ends a type that is one token.
const END: u8 = 2;
/// What a type can start with.
const START: u8 = 4;
/// With `SINGLE`: a name, which can have type arguments.
const NAME: u8 = 8;
/// Behind a type of one token that is itself in type arguments: more of them, or more of the type, also in `abstract new () => a`.
const LONGER: u8 = 16;
/// What starts something that is more than parts and operators between them.
const ODD: u8 = 32;
/// What belongs to the type in front of it, if it is on the same line: `[]`, `[A]`, and `!` and `?` from comments.
const SUFFIX: u8 = 64;

const fn is_number(k: u8) -> bool {
    matches!(k, Number | Decimal | Float | Binary | Octal | Hex)
}
static TYPES: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let k = i as u8;
        let name = IS[i] & IDENT != 0 && !matches!(k, KwKeyof | KwUnique | KwReadonly | KwInfer | KwAsserts);
        if name || is_number(k) || matches!(k, String | BigInt | KwTrue | KwFalse | TemplateNoSub | KwNull | KwThis | KwVoid) {
            t[i] |= SINGLE;
        }
        if name && SHORT[i] as u8 == REFERENCE {
            t[i] |= NAME;
        }
        if matches!(k, Comma | RParen | Semi | Eq | Gt | LBrace | RBrace | RBracket | Arrow | Colon | Eof) {
            t[i] |= END;
        }
        if matches!(k, LBracket | Bang | Question) {
            t[i] |= SUFFIX;
        }
        if t[i] & SINGLE != 0
            || IS[i] & IDENT != 0
            || matches!(k, KwFunction | KwTypeof | KwNew | KwImport | LBrace | LBracket | LParen | Lt | Pipe | Amp | Minus | TemplateHead | Bang | Question)
        {
            t[i] |= START;
        }
        if matches!(k, Comma | Gt | LBracket | Dot | Lt | Pipe | Amp | KwExtends | KwNew) {
            t[i] |= LONGER;
        }
        if matches!(k, LParen | Lt | KwNew | KwAbstract | Pipe | Amp) {
            t[i] |= ODD;
        }
        i += 1;
    }
    t
};
/// The node that a token with `SINGLE` is: its tag, the tag of what it holds, which is always the leaf, if anything at all, and which of the ids of the token it
/// has. A statement that ends with a template has the first one.
static SHORT: [u32; 256] = {
    const fn node(tag: u8, holds: u8) -> u32 {
        tag as u32 | (holds as u32) << 16 | 1 << 24
    }
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        if IS[i] & IDENT != 0 {
            t[i] = node(REFERENCE, ONE_NAME);
        }
        if is_number(i as u8) {
            t[i] = node(LITERAL, tag!(TSLiteral::NumericLiteral));
        }
        i += 1;
    }
    macro_rules! words { ($($k:ident $v:ident),+) => { $(t[$k as usize] = node(tag!(TSType::$v), 0);)+ } }
    words! { KwAny TSAnyKeyword, KwUnknown TSUnknownKeyword, KwNumber TSNumberKeyword, KwObject TSObjectKeyword, KwBoolean TSBooleanKeyword,
        KwString TSStringKeyword, KwSymbol TSSymbolKeyword, KwNever TSNeverKeyword, KwUndefined TSUndefinedKeyword, KwBigInt TSBigIntKeyword,
        KwVoid TSVoidKeyword, KwNull TSNullKeyword, KwThis TSThisType }
    macro_rules! literals { ($($k:ident $v:ident),+) => { $(t[$k as usize] = node(LITERAL, tag!(TSLiteral::$v));)+ } }
    literals! { String StringLiteral, BigInt BigIntLiteral, KwTrue BooleanLiteral, KwFalse BooleanLiteral, TemplateNoSub TemplateLiteral }
    t[TemplateNoSub as usize] += 1 << 24;
    t
};

const REFERENCE: u8 = tag!(TSType::TSTypeReference);
const NULLABLE: u8 = tag!(TSType::JSDocNullableType);
const NON_NULLABLE: u8 = tag!(TSType::JSDocNonNullableType);
const LITERAL: u8 = tag!(TSType::TSLiteralType);
/// A `TSTypeName` that is one name.
const ONE_NAME: u8 = tag!(TSTypeName::IdentifierReference);
pub(crate) const QUALIFIED: u8 = tag!(TSTypeName::QualifiedName);

macro_rules! none {
    ($t:ty, $size:literal) => {{
        // SAFETY: `None` of these enums is a number in the first byte that no variant has.
        let x = unsafe { std::mem::transmute::<Option<$t>, [std::mem::MaybeUninit<u8>; $size]>(None) };
        unsafe { x[0].assume_init() as u64 }
    }};
}
pub(crate) const NO_TYPE: u64 = none!(TSType<'static>, 16);
const NO_QUALIFIER: u64 = none!(TSImportTypeQualifier<'static>, 16);
const NO_MODIFIER: u64 = none!(TSMappedTypeModifierOperator, 1);

/// What type parameters may have in front of them: `const` for functions and classes, `in` and `out` for classes, interfaces and aliases.
pub(crate) const CONST_ALLOWED: u8 = 1;
pub(crate) const VARIANCE_ALLOWED: u8 = 2 | 4;

// Kinds of attempts, next to the context, for the list of those that have been made in vain. Type arguments have none.
const GENERIC: u32 = 1 << 16;
const INFERRED: u32 = 1 << 17;
const PATTERN: u32 = 1 << 18;
const NO_PATTERN: u32 = 1 << 19;
const RETURNS: u32 = 1 << 20;

/// What `arrow_with_type` gives if the group has to be read again. The token `=>` is never the second one there.
pub(crate) const AGAIN: usize = 1;

/// The context between brackets.
#[inline(always)]
pub(crate) const fn fresh(ctx: u32) -> u32 {
    ctx & !(TERN | MAYBE) | IN
}

/// What an attempt has to put back if it fails.
#[derive(Clone, Copy)]
pub(crate) struct Saved {
    /// The token that the attempt begins with, and the value in front of it
    from: usize,
    front: u64,
    bump: *mut u8,
    top: *mut u64,
    covers: u32,
    cover: usize,
    lost: *mut u64,
    tagged: usize,
    applied: usize,
}

/// The parts of a call signature or method signature.
struct Signature {
    types: u64,
    this: u64,
    params: *mut u8,
    returns: u64,
}

const _: () = assert!(
    size_of::<TSTypeReference>() == 40 && size_of::<TSLiteralType>() == 32 && size_of::<TSMappedType>() == 104 && size_of::<TSImportType>() == 96
        && size_of::<TSMethodSignature>() == 72 && size_of::<TSTypeParameter>() == 80 && size_of::<TSFunctionType>() == 48
        && std::mem::offset_of!(JSDocNullableType, postfix) == 12 && std::mem::offset_of!(JSDocNonNullableType, postfix) == 12
);

impl<const LEAVES: bool> Core<LEAVES> {
    // ------------------------------------------------------------------------------------------ attempts

    pub(crate) unsafe fn save(&mut self, from: usize) -> Saved {
        let front = if LEAVES { *self.val(from.wrapping_sub(1)) } else { 0 };
        Saved { from, front, bump: self.bump, top: self.top, covers: self.covers, cover: self.cover, lost: self.lost, tagged: (*self.tagged).len(), applied: (*self.applied).len() }
    }
    pub(crate) unsafe fn put_back(&mut self, s: Saved) {
        (self.bump, self.top, self.covers, self.cover) = (s.bump, s.top, s.covers, s.cover);
        while self.lost > s.lost {
            self.lost = self.lost.sub(2);
            self.value_again(*self.lost as usize, *self.lost.add(1));
        }
        (*self.tagged).truncate(s.tagged);
        if unlikely((*self.applied).len() > s.applied) {
            self.take_back(s.applied);
        }
        self.err = NO;
        if LEAVES {
            self.back_to(s.from, s.front);
        }
    }
    /// Whether the same attempt at `p` has failed before. Without this list the work would double with every level of
    /// `a ? (b, a ? (b, a ? (b, c) : d) : d) : d`: whoever tries to read something around an attempt in another way gets there again.
    #[inline(always)]
    unsafe fn in_vain(&self, p: usize, what: u32) -> bool {
        let list = &*self.vain;
        !list.is_empty() && list.binary_search(&(p as u32, what)).is_ok()
    }
    /// Notes that an attempt at `p` has failed after reading up to `end`.
    #[cold]
    unsafe fn note(&mut self, p: usize, end: usize, what: u32) {
        // What attempts inside of this one have read counts as well.
        self.reached = self.reached.max(end);
        if self.reached > p + 16 {
            self.never_again(p, what);
        }
    }
    unsafe fn never_again(&mut self, p: usize, what: u32) {
        let list = &mut *self.vain;
        if let Err(at) = list.binary_search(&(p as u32, what)) {
            list.insert(at, (p as u32, what));
        }
    }
    /// Ends an attempt at `p` that has failed, after reading up to `e` or to the error.
    #[inline(never)]
    unsafe fn give_up(&mut self, saved: Saved, p: usize, e: usize, what: u32) {
        let end = if self.err != NO { self.err } else { e };
        self.put_back(saved);
        self.note(p, end, what);
    }

    // ------------------------------------------------------------------------------------------ nodes

    #[inline(always)]
    unsafe fn is_type(&self, i: usize, what: u8) -> bool {
        *TYPES.as_ptr().add(self.kind(i) as usize) & what != 0
    }
    /// A node from token `p` up to the one in front of `q`.
    #[inline(always)]
    pub(crate) unsafe fn between(&mut self, size: usize, p: usize, q: usize, id: u32, small: u32) -> *mut u8 {
        self.make(size, self.from(p), self.end(q.wrapping_sub(1)), id, small)
    }
    /// What all nodes have, for one that has its place already.
    #[inline(always)]
    pub(crate) unsafe fn head(&self, x: *mut u8, p: usize, q: usize, id: u32, small: u32) {
        w64(x, 0, self.from(p) as u64 | (self.end(q.wrapping_sub(1)) as u64) << 32);
        w64(x, 8, id as u64 | (small as u64) << 32);
    }
    /// A node with nothing in it.
    #[inline(always)]
    pub(crate) unsafe fn bare(&mut self, tag: u8, p: usize, q: usize, id: u32) -> u64 {
        entry(self.between(16, p, q, id, 0), 0, tag)
    }
    /// A node with one enum in it.
    #[inline(always)]
    pub(crate) unsafe fn wrap(&mut self, tag: u8, p: usize, q: usize, id: u32, small: u32, v: u64) -> u64 {
        let x = self.between(32, p, q, id, small);
        put(&raw const v, x.add(16));
        entry(x, 0, tag)
    }
    /// A node with two of them.
    #[inline(always)]
    pub(crate) unsafe fn pair(&mut self, tag: u8, p: usize, q: usize, id: u32, small: u32, a: u64, b: u64) -> u64 {
        let x = self.between(48, p, q, id, small);
        put(&raw const a, x.add(16));
        put(&raw const b, x.add(32));
        entry(x, 0, tag)
    }
    /// The name at `p`, which stands behind a dot, as the 32 bytes at `to`. The leaf pass took it for the last part of a member expression.
    #[inline(always)]
    pub(crate) unsafe fn behind_dot(&mut self, to: *mut u8, p: usize) {
        if !LEAVES {
            return self.word_to(to, p);
        }
        let v = *self.val(p);
        let from = if likely(v as u8 == t::STATIC) { node(v).add(32) } else { node(self.word(p)) };
        copy32(from, to);
    }
    /// An assignment expression: the token behind it, and the expression.
    #[inline(always)]
    pub(crate) unsafe fn value(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        if !LEAVES {
            return self.plain_value(p, ctx);
        }
        let q = self.one(p, ctx);
        (q, *self.val(q.wrapping_sub(1)))
    }

    // ------------------------------------------------------------------------------------------ what others ask for

    /// Any type: the token behind it, and a `TSType`.
    #[inline(always)]
    pub(crate) unsafe fn ty(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        if likely(self.is_type(p, SINGLE) && self.is_type(p + 1, END)) { (p + 1, self.single(p)) } else { self.full_type(p, ctx, true) }
    }
    /// `: T`: the token behind it, and the address of a `TSTypeAnnotation`.
    #[inline(always)]
    pub(crate) unsafe fn annotation(&mut self, colon: usize, ctx: u32) -> (usize, u64) {
        if likely(self.is_type(colon + 1, SINGLE) && self.is_type(colon + 2, END)) {
            (colon + 2, self.short_annotation(colon))
        } else {
            self.long_annotation(colon, ctx)
        }
    }
    /// With a type of one token.
    #[inline(never)]
    unsafe fn short_annotation(&mut self, colon: usize) -> u64 {
        let x = self.take(32);
        let v = self.single(colon + 1);
        put(&raw const v, x.add(16));
        self.head(x, colon, colon + 2, id(colon, 2), 0);
        x as u64
    }
    #[inline(never)]
    unsafe fn long_annotation(&mut self, colon: usize, ctx: u32) -> (usize, u64) {
        let x = self.take(32);
        let (q, v) = self.full_type(colon + 1, ctx, true);
        put(&raw const v, x.add(16));
        self.head(x, colon, q, id(colon, 2), 0);
        (q, x as u64)
    }
    /// `: T` behind parameters, where T may be a predicate.
    #[inline(never)]
    pub(crate) unsafe fn returned(&mut self, colon: usize, ctx: u32) -> (usize, u64) {
        self.returned_behind(colon, id(colon, 2), ctx)
    }
    /// The same for a node that has a place for it at `to`.
    #[inline]
    pub(crate) unsafe fn return_type(&mut self, to: *mut u8, colon: usize, ctx: u32) -> usize {
        let (q, x) = self.returned(colon, ctx);
        w64(to, 0, x);
        q
    }
    /// The annotation that starts with `:` or `=>`.
    #[inline(always)]
    unsafe fn returned_behind(&mut self, sign: usize, id: u32, ctx: u32) -> (usize, u64) {
        let p = sign + 1;
        if likely(id & 3 == 2 && self.is_type(p, SINGLE) && self.is_type(p + 1, END)) {
            return (p + 1, self.short_annotation(sign));
        }
        let x = self.take(32);
        let (q, v) = self.type_or_predicate(p, ctx);
        put(&raw const v, x.add(16));
        self.head(x, sign, q, id, 0);
        (q, x as u64)
    }

    // ------------------------------------------------------------------------------------------ types

    /// The type that the token at `p` is, for which `SINGLE` holds.
    #[inline(always)]
    unsafe fn single(&mut self, p: usize) -> u64 {
        let what = *SHORT.as_ptr().add(self.kind(p) as usize);
        if !LEAVES {
            return self.single_in_place(p, what);
        }
        // Each of them gets the room that the largest one needs, a reference: what stands behind smaller ones is not looked at.
        let x = self.take(40);
        w64(x, 0, *self.spans.add(p));
        w64(x, 8, (id(p, 0) + (what >> 24)) as u64);
        w64(x, 16, (what >> 16) as u64);
        w64(x, 24, *self.val(p) >> 16);
        w64(x, 32, 0);
        entry(x, 0, what as u8)
    }

    /// The same with the name or literal, for which there is no node yet.
    #[inline(always)]
    unsafe fn single_in_place(&mut self, p: usize, what: u32) -> u64 {
        if what as u8 == REFERENCE {
            let x = self.take(40 + 32);
            w64(x, 0, *self.spans.add(p));
            w64(x, 8, id(p, 1) as u64);
            w64(x, 16, ONE_NAME as u64);
            w64(x, 24, x as u64 + 40);
            w64(x, 32, 0);
            self.leaf_to(x.add(40), p);
            return entry(x, 0, REFERENCE);
        }
        if likely(what as u8 != LITERAL) {
            let x = self.take(16);
            w64(x, 0, *self.spans.add(p));
            w64(x, 8, id(p, 1) as u64);
            return entry(x, 0, what as u8);
        }
        let v = self.literal(p);
        self.wrap(LITERAL, p, p + 1, id(p, 1), 0, with_tag(v, (what >> 16) as u8))
    }

    /// `cond`: a conditional type may stand here without parentheses.
    #[inline(never)]
    unsafe fn full_type(&mut self, p: usize, ctx: u32, cond: bool) -> (usize, u64) {
        // In types `await` and `yield` are names.
        let ctx = ctx & !(AWAIT_CTX | YIELD_CTX);
        if self.is_type(p, ODD) || self.full() {
            return self.odd_type(p, ctx, cond);
        }
        let (q, v) = self.part(p, ctx, cond);
        if self.is_type(q, END) { (q, v) } else { self.joined_type(p, q, v, ctx, cond) }
    }
    #[inline(never)]
    unsafe fn odd_type(&mut self, p: usize, ctx: u32, cond: bool) -> (usize, u64) {
        if self.full() {
            return self.nothing(p);
        }
        match self.kind(p) {
            LParen if self.is_function_type(p, ctx) => return self.function_type(p, p, 0, ctx),
            Lt => {
                let mut types = 0u64;
                let q = self.type_parameters((&raw mut types).cast(), p, ctx, CONST_ALLOWED);
                return self.function_type(p, q, types, ctx);
            }
            KwNew => return self.constructor_type(p, p, ctx),
            KwAbstract if self.kind(p + 1) == KwNew => return self.constructor_type(p, p + 1, ctx),
            Pipe | Amp => return self.joined_type(p, p, 0, ctx, cond),
            _ => {}
        }
        let (q, v) = self.part(p, ctx, cond);
        self.joined_type(p, q, v, ctx, cond)
    }
    /// What can stand behind the first part `v` of a type, which ends in front of `q`: `& B`, `| C`, `extends D ? E : F`. A type that starts with an operator has
    /// no part in front of it, there `q` is `p`.
    #[inline(never)]
    unsafe fn joined_type(&mut self, p: usize, mut q: usize, mut v: u64, ctx: u32, cond: bool) -> (usize, u64) {
        if self.kind(q) == Amp {
            (q, v) = self.joined::<false>(p, q, v, ctx, cond);
        }
        if self.kind(q) == Pipe {
            (q, v) = self.joined::<true>(p, q, v, ctx, cond);
        }
        if likely(self.kind(q) != KwExtends) || !cond || self.nl(q) {
            return (q, v);
        }
        let (question, extends) = self.full_type(q + 1, ctx, false);
        if self.kind(question) != Question {
            return self.nothing(question);
        }
        let (colon, yes) = self.ty(question + 1, ctx);
        if self.kind(colon) != Colon {
            return self.nothing(colon);
        }
        let (q, no) = self.ty(colon + 1, ctx);
        let x = self.between(80, p, q, id(question, 2), 0);
        put(&raw const v, x.add(16));
        put(&raw const extends, x.add(32));
        put(&raw const yes, x.add(48));
        put(&raw const no, x.add(64));
        (q, entry(x, 0, tag!(TSType::TSConditionalType)))
    }
    /// `A | B` or, if not `UNION`, `A & B`, which binds tighter, with an operator at `operator` and `v` in front of it. An operator in front of the first type
    /// makes a node even of a single type.
    #[inline(never)]
    unsafe fn joined<const UNION: bool>(&mut self, p: usize, operator: usize, v: u64, ctx: u32, cond: bool) -> (usize, u64) {
        let sign = if UNION { Pipe } else { Amp };
        let x = self.take(40);
        let base = self.top;
        if operator != p {
            self.push(v);
        }
        let mut q = operator;
        while self.kind(q) == sign {
            q += 1;
            let mut v;
            if likely(self.is_type(q, SINGLE) && (self.kind(q + 1) == sign || self.is_type(q + 1, END))) {
                v = self.single(q);
                q += 1;
            } else {
                let first = q;
                if !UNION || self.kind(q) != Amp {
                    (q, v) = self.part(q, ctx, cond);
                } else {
                    v = 0;
                }
                if UNION && self.kind(q) == Amp {
                    (q, v) = self.joined::<false>(first, q, v, ctx, cond);
                }
            }
            self.push(v);
        }
        self.enums(base, x.add(16));
        self.head(x, p, q, id(operator, 2), 0);
        (q, entry(x, 0, if UNION { tag!(TSType::TSUnionType) } else { tag!(TSType::TSIntersectionType) }))
    }

    /// A type without an operator between types: `A`, `A.B<C>`, `A[]`, `keyof A`.
    #[inline(never)]
    unsafe fn part(&mut self, p: usize, ctx: u32, cond: bool) -> (usize, u64) {
        if unlikely(!self.is_type(p, SINGLE)) {
            return self.other_part(p, ctx, cond);
        }
        let mut q = p + 1;
        let k = self.kind(q);
        if k == Dot && self.is(p, IDENT) {
            // Also `number.a`
            return self.long_reference(p, ctx);
        }
        let v = self.single(p);
        // `a as number < b` compares.
        if k == Lt && self.is_type(p, NAME) && self.goes_on(q) {
            let types;
            (q, types) = self.type_arguments(q, ctx);
            let x = node(v);
            w64(x, 32, types);
            w32(x, 4, self.end(q.wrapping_sub(1)));
        }
        if self.is_type(q, SUFFIX) { self.indexed(p, q, v, ctx) } else { (q, v) }
    }
    #[inline(never)]
    unsafe fn other_part(&mut self, p: usize, ctx: u32, cond: bool) -> (usize, u64) {
        if self.kind(p + 1) == Dot && self.is(p, IDENT) {
            // `keyof.a`
            return self.long_reference(p, ctx);
        }
        let operator = match self.kind(p) {
            KwKeyof => TSTypeOperatorOperator::Keyof,
            KwUnique => TSTypeOperatorOperator::Unique,
            KwReadonly => TSTypeOperatorOperator::Readonly,
            KwInfer => return self.inferred_type(p, ctx, cond),
            _ => {
                let (q, v) = self.other_type(p, ctx);
                return if self.is_type(q, SUFFIX) { self.indexed(p, q, v, ctx) } else { (q, v) };
            }
        };
        if self.full() {
            return self.nothing(p);
        }
        let (q, v) = self.part(p + 1, ctx, cond);
        (q, self.wrap(tag!(TSType::TSTypeOperatorType), p, q, id(p, 2), operator as u32, v))
    }
    /// `A[]`, `A[B]` with the bracket at `q` behind the type `v`, which starts at `p`. On the next line it is something else. Also `A!` and `A?`, which
    /// only comments should have, as long as this `?` is not the one of a conditional.
    #[inline(never)]
    unsafe fn indexed(&mut self, p: usize, mut q: usize, mut v: u64, ctx: u32) -> (usize, u64) {
        while self.is_type(q, SUFFIX) && self.goes_on(q) {
            let open = q;
            if unlikely(self.kind(open) != LBracket) {
                let tag = if self.kind(open) == Bang { NON_NULLABLE } else { NULLABLE };
                if tag == NULLABLE && self.may_be_type(open + 1) {
                    break;
                }
                q = open + 1;
                v = self.wrap(tag, p, q, id(open, 2), 1, v);
            } else if likely(self.kind(open + 1) == RBracket) {
                q = open + 2;
                v = self.wrap(tag!(TSType::TSArrayType), p, q, id(open, 2), 0, v);
            } else {
                let (e, index) = self.ty(open + 1, ctx);
                q = self.close(e, RBracket);
                v = self.pair(tag!(TSType::TSIndexedAccessType), p, q, id(open, 2), 0, v, index);
            }
        }
        (q, v)
    }
    /// `!A`, `?A` and `?` without a type, which only comments should have. TypeScript reads them everywhere, to say so.
    #[cold]
    unsafe fn commented(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let q = p + 1;
        if self.full() {
            return self.nothing(p);
        }
        if self.kind(p) == Question {
            if matches!(self.kind(q), Comma | RBrace | RParen | Gt | Eq | Pipe | TemplateMiddle | TemplateTail | TemplateMiddleCooked | TemplateTailCooked) {
                return (q, self.bare(tag!(TSType::JSDocUnknownType), p, q, id(p, 2)));
            }
            let (e, v) = self.ty(q, ctx);
            return (e, self.wrap(NULLABLE, p, e, id(p, 2), 0, v));
        }
        // What stands behind the next type belongs to all of this.
        let (e, v) = if self.is(q, IDENT) && (self.kind(q + 1) == Dot || !self.is_type(q, SINGLE) || self.is_type(q, NAME)) {
            self.reference(q, ctx)
        } else if self.is_type(q, SINGLE) {
            (q + 1, self.single(q))
        } else {
            self.other_type(q, ctx)
        };
        (e, self.wrap(NON_NULLABLE, p, e, id(p, 2), 0, v))
    }
    /// `infer A`, `infer A extends B`
    unsafe fn inferred_type(&mut self, p: usize, ctx: u32, cond: bool) -> (usize, u64) {
        let name = p + 1;
        if !self.is(name, IDENT) {
            return self.nothing(name);
        }
        let leaf = if LEAVES { node(*self.val(name)) } else { std::ptr::null_mut() };
        let mut q = name + 1;
        let mut constraint = NO_TYPE;
        if self.kind(q) == KwExtends && self.err == NO && !(cond && self.in_vain(q, ctx | INFERRED)) {
            // A constraint, unless `?` shows that this is the condition around it.
            let saved = self.save(q);
            let (e, v) = self.full_type(q + 1, ctx, false);
            if !cond || self.err == NO && self.kind(e) != Question {
                (constraint, q) = (v, e);
            } else {
                self.give_up(saved, q, e, ctx | INFERRED);
            }
        }
        let y = self.between(80, name, q, id(name, 1), 0);
        if LEAVES { copy32(leaf, y.add(16)) } else { self.leaf_to(y.add(16), name) }
        put(&raw const constraint, y.add(48));
        w64(y, 64, NO_TYPE);
        let x = self.between(24, p, q, id(p, 2), 0);
        w64(x, 16, y as u64);
        (q, entry(x, 0, tag!(TSType::TSInferType)))
    }

    /// Whether the parenthesis at `p` starts parameters: `( )`, `( ...`, `(a :`, `(a ,`, `(a ?`, `(a = `, `(a) =>`, and the same behind a pattern.
    unsafe fn is_function_type(&mut self, p: usize, ctx: u32) -> bool {
        let mut q = p + 2;
        match self.kind(p + 1) {
            RParen | Ellipsis => return true,
            LBrace | LBracket => {
                if self.in_vain(p, ctx | PATTERN) || self.in_vain(p, ctx | NO_PATTERN) {
                    return self.in_vain(p, ctx | PATTERN);
                }
                q = self.matching(p + 1);
                if q == 0 {
                    return false;
                }
                q += 1;
            }
            KwThis => {}
            _ if self.is(p + 1, IDENT) => {}
            _ => return false,
        }
        let yes = match self.kind(q) {
            Colon | Comma | Question | Eq => true,
            RParen if self.kind(q + 1) == Arrow => {
                if q == p + 2 || self.err != NO {
                    return true;
                }
                // `(a): ({ b: c; d: e }) => f`: the braces have to be a pattern.
                let saved = self.save(p);
                let (e, _) = self.binding(p + 1, fresh(ctx));
                let fine = self.err == NO && e == q;
                self.put_back(saved);
                fine
            }
            _ => false,
        };
        if q > p + 2 && self.err == NO {
            self.note(p, q, ctx | if yes { PATTERN } else { NO_PATTERN });
        }
        yes
    }
    /// The parameters of a type from the parenthesis at `open` on, into the node at `f`. What `this` is comes into `Core::this`.
    unsafe fn parameters_of_type(&mut self, f: *mut u8, open: usize, ctx: u32) -> usize {
        if self.kind(open) != LParen {
            return self.fail(open);
        }
        let kind = FormalParameterKind::Signature as u32;
        if self.kind(open + 1) == RParen {
            self.plain_params(open, open + 1, kind, f, self.bump);
            self.this = 0;
            return open + 2;
        }
        self.parameters(f, open, kind, fresh(ctx))
    }
    /// `(a: B) => C` from the parenthesis at `open` on.
    unsafe fn function_type(&mut self, p: usize, open: usize, types: u64, ctx: u32) -> (usize, u64) {
        let x = self.take(48 + 48);
        let f = x.add(48);
        let arrow = self.parameters_of_type(f, open, ctx);
        let this = self.this;
        let (q, returns) = self.arrow_and_type(arrow, ctx);
        self.head(x, p, q, id(arrow, 2), 0);
        w64(x, 16, types);
        w64(x, 24, this);
        w64(x, 32, f as u64);
        w64(x, 40, returns);
        (q, entry(x, 0, tag!(TSType::TSFunctionType)))
    }
    /// `=> C`, which is a type annotation as well.
    unsafe fn arrow_and_type(&mut self, arrow: usize, ctx: u32) -> (usize, u64) {
        if self.kind(arrow) != Arrow {
            let (q, v) = self.nothing(arrow);
            return (q, node(v) as u64);
        }
        self.returned_behind(arrow, id(arrow, 3), ctx)
    }
    /// `new (a: B) => C` with `new` at `new`.
    unsafe fn constructor_type(&mut self, p: usize, new: usize, ctx: u32) -> (usize, u64) {
        let (mut types, mut open) = (0u64, new + 1);
        if self.kind(open) == Lt {
            open = self.type_parameters((&raw mut types).cast(), open, ctx, CONST_ALLOWED);
        }
        let x = self.take(48 + 48);
        let f = x.add(48);
        let arrow = self.parameters_of_type(f, open, ctx);
        if self.this != 0 {
            return self.nothing(open + 1);
        }
        let (q, returns) = self.arrow_and_type(arrow, ctx);
        self.head(x, p, q, id(new, 2), 0);
        w64(x, 16, types);
        w64(x, 24, f as u64);
        w64(x, 32, returns);
        w64(x, 40, (new != p) as u64);
        (q, entry(x, 0, tag!(TSType::TSConstructorType)))
    }
    /// What a function returns: a type or `a is T`. The other predicates, `asserts a` and `asserts a is T`, are types like all others for the grammar.
    #[inline(never)]
    unsafe fn type_or_predicate(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let next = self.kind(p + 1);
        if next == KwIs && (self.is(p, IDENT) || self.kind(p) == KwThis) && !self.nl(p + 1) {
            return self.predicate(p, p, ctx);
        }
        self.full_type(p, ctx, true)
    }
    unsafe fn predicate(&mut self, p: usize, name: usize, ctx: u32) -> (usize, u64) {
        let x = self.take(40);
        let leaf = if self.kind(name) == KwThis { 0 } else { self.leaf(name) };
        let mut q = name + 1;
        w64(x, 32, 0);
        if self.kind(q) == KwIs {
            let (e, v) = self.ty(q + 1, ctx);
            let y = self.between(32, q + 1, e, id(q, 3), 0);
            put(&raw const v, y.add(16));
            w64(x, 32, y as u64);
            q = e;
        }
        let what = if self.kind(name) == KwThis {
            self.bare(tag!(TSTypePredicateName::This), name, name + 1, id(name, 1))
        } else {
            with_tag(leaf, tag!(TSTypePredicateName::Identifier))
        };
        put(&raw const what, x.add(16));
        // With `asserts` that is its token, else `is`.
        self.head(x, p, q, id(if p < name { p } else { p + 1 }, 2), (p < name) as u32);
        (q, entry(x, 0, tag!(TSType::TSTypePredicate)))
    }

    /// `a.b.c`: a `TSTypeName`.
    #[inline]
    pub(crate) unsafe fn type_name(&mut self, p: usize) -> (usize, u64) {
        let name = with_tag(self.word(p), ONE_NAME);
        if likely(self.kind(p + 1) != Dot) { (p + 1, name) } else { self.qualified(p, name) }
    }
    /// `.b.c` behind the name or `this` at `p`.
    #[inline(never)]
    unsafe fn qualified(&mut self, p: usize, mut name: u64) -> (usize, u64) {
        let mut q = p + 1;
        while self.kind(q) == Dot {
            if !self.is(q + 1, NAMED) {
                return self.nothing(q + 1);
            }
            let x = self.between(64, p, q + 2, id(q + 1, 1), 0);
            self.behind_dot(x.add(32), q + 1);
            put(&raw const name, x.add(16));
            name = entry(x, 0, QUALIFIED);
            q += 2;
        }
        (q, name)
    }
    /// Type arguments, if there are any on the same line.
    #[inline(always)]
    unsafe fn arguments_of_name(&mut self, q: usize, ctx: u32) -> (usize, u64) {
        if self.kind(q) == Lt && self.goes_on(q) { self.type_arguments(q, ctx) } else { (q, 0) }
    }

    /// `a.b<C>`
    unsafe fn reference(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let (q, name) = self.type_name(p);
        let (q, arguments) = self.arguments_of_name(q, ctx);
        let x = self.between(40, p, q, id(p, 1), 0);
        put(&raw const name, x.add(16));
        w64(x, 32, arguments);
        (q, entry(x, 0, REFERENCE))
    }
    /// The same with what belongs to it.
    #[inline]
    unsafe fn long_reference(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let (q, v) = self.reference(p, ctx);
        if self.is_type(q, SUFFIX) { self.indexed(p, q, v, ctx) } else { (q, v) }
    }
    /// The types that start with something else than a name or a literal.
    unsafe fn other_type(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let q = p + 1;
        match self.kind(p) {
            LBrace => {
                if self.is_mapped(p) {
                    return self.mapped_type(p, ctx);
                }
                let (q, x) = self.type_members(p, ctx);
                (q, entry(x, 0, tag!(TSType::TSTypeLiteral)))
            }
            LBracket => self.tuple(p, ctx),
            LParen => {
                let (q, v) = self.ty(q, ctx);
                let q = self.close(q, RParen);
                (q, self.wrap(tag!(TSType::TSParenthesizedType), p, q, id(p, 2), 0, v))
            }
            KwTypeof => self.query(p, ctx),
            KwImport => self.import_type(p, ctx),
            // `as const`
            KwConst => self.reference(p, ctx),
            KwAsserts if (self.is(q, IDENT) || self.kind(q) == KwThis) && !self.nl(q) => self.predicate(p, q, ctx),
            KwAsserts => self.reference(p, ctx),
            Minus if is_number(self.kind(q)) || self.kind(q) == BigInt => {
                let v = self.literal(q);
                let v = self.wrap(tag!(TSLiteral::UnaryExpression), p, q + 1, id(p, 2), UnaryOperator::UnaryNegation as u32, v);
                (q + 1, self.wrap(LITERAL, p, q + 1, id(p, 1), 0, v))
            }
            TemplateHead => self.template_type(p, ctx),
            Bang | Question => self.commented(p, ctx),
            // To the parser of TypeScript a reserved word is as good a name of a type as any.
            _ if self.is(p, NAMED) => self.reference(p, ctx),
            _ => self.nothing(p),
        }
    }
    /// `` `a${B}c` ``
    unsafe fn template_type(&mut self, head: usize, ctx: u32) -> (usize, u64) {
        let x = self.make(64, self.from(head), 0, id(head, 2), 0);
        let base = self.top;
        let mut q = head;
        // The parts and the types between them take turns on the stack. Parts without a leaf are their token there.
        let v = if LEAVES { *self.val(q) } else { q as u64 };
        self.push(v);
        while self.kind(q) != TemplateTail {
            let (e, v) = self.ty(q + 1, ctx);
            if !matches!(self.kind(e), TemplateMiddle | TemplateTail) {
                return self.nothing(e);
            }
            self.push(v);
            let v = if LEAVES { *self.val(e) } else { e as u64 };
            self.push(v);
            q = e;
        }
        let n = (self.top.offset_from_unsigned(base) - 1) / 2;
        let parts = self.take(48 * (n + 1) + 16 * n);
        let types = parts.add(48 * (n + 1));
        for i in 0..=n {
            let (part, to) = (*base.add(1 + 2 * i), parts.add(48 * i));
            if LEAVES {
                copy32(node(part), to);
                copy32(node(part).add(16), to.add(16));
            } else {
                self.write_part(to, part as usize);
            }
            if i < n {
                put(base.add(2 + 2 * i), types.add(16 * i));
            }
        }
        self.top = base;
        w32(x, 4, self.end(q));
        self.vector(x.add(16), parts, n + 1);
        self.vector(x.add(40), types, n);
        (q + 1, entry(x, 0, tag!(TSType::TSTemplateLiteralType)))
    }

    /// `typeof a.b<C>`, `typeof import("a")`
    unsafe fn query(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let name = p + 1;
        let (q, what) = match self.kind(name) {
            KwImport => {
                let (q, v) = self.import_type(name, ctx);
                (q, with_tag(v, tag!(TSTypeQueryExprName::TSImportType)))
            }
            KwThis => {
                let v = with_tag(self.literal(name), tag!(TSTypeName::ThisExpression));
                self.qualified(name, v)
            }
            _ if self.is(name, NAMED) => self.type_name(name),
            _ => return self.nothing(name),
        };
        let (q, arguments) = if self.kind(name) == KwImport { (q, 0) } else { self.arguments_of_name(q, ctx) };
        let x = self.between(40, p, q, id(p, 2), 0);
        put(&raw const what, x.add(16));
        w64(x, 32, arguments);
        (q, entry(x, 0, tag!(TSType::TSTypeQuery)))
    }
    /// `import("a", { with: {} }).b<C>`
    unsafe fn import_type(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        if self.kind(p + 1) != LParen || self.kind(p + 2) != String {
            return self.nothing(p + 1);
        }
        let x = self.take(96);
        self.string(p + 2, x.add(16));
        let mut q = p + 3;
        w64(x, 64, 0);
        if self.kind(q) == Comma {
            let word = q + 2;
            if self.kind(q + 1) != LBrace || self.kind(word) != KwWith && !self.is_word(word, b"assert") {
                return self.nothing(word);
            }
            let (e, v) = self.value(q + 1, fresh(ctx));
            if v as u8 != t::OBJECT || !are_options(&*node(v).cast()) {
                return self.nothing(word);
            }
            w64(x, 64, v >> 16);
            q = e;
        }
        q = self.close(q, RParen);
        let mut qualifier = NO_QUALIFIER;
        let first = q + 1;
        while self.kind(q) == Dot {
            if !self.is(q + 1, NAMED) {
                return self.nothing(q + 1);
            }
            if q + 1 == first {
                let name = self.take(32);
                self.behind_dot(name, first);
                qualifier = entry(name, 0, tag!(TSImportTypeQualifier::Identifier));
            } else {
                let y = self.between(64, first, q + 2, id(q + 1, 1), 0);
                put(&raw const qualifier, y.add(16));
                self.behind_dot(y.add(32), q + 1);
                qualifier = entry(y, 0, tag!(TSImportTypeQualifier::QualifiedName));
            }
            q += 2;
        }
        let (q, arguments) = self.arguments_of_name(q, ctx);
        self.head(x, p, q, id(p, 2), 0);
        put(&raw const qualifier, x.add(72));
        w64(x, 88, arguments);
        (q, entry(x, 0, tag!(TSType::TSImportType)))
    }

    /// `[A, b: C, D?, ...E]`
    unsafe fn tuple(&mut self, open: usize, ctx: u32) -> (usize, u64) {
        let x = self.make(40, self.from(open), 0, id(open, 2), 0);
        let base = self.top;
        let mut q = open + 1;
        while self.kind(q) != RBracket {
            let first = q;
            let rest = self.kind(q) == Ellipsis;
            q += rest as usize;
            let p = q;
            let optional = self.kind(p + 1) == Question;
            let mut v;
            if self.is(p, NAMED) && self.kind(p + 1 + optional as usize) == Colon {
                let y = self.make(64, self.from(p), 0, id(p, 1), optional as u32);
                self.word_to(y.add(16), p);
                (q, v) = self.ty(p + 2 + optional as usize, ctx);
                put(&raw const v, y.add(48));
                w32(y, 4, self.end(q.wrapping_sub(1)));
                if v as u8 == NULLABLE {
                    q = self.fail(p);
                }
                v = entry(y, 0, tag!(TSTupleElement::TSNamedTupleMember));
            } else {
                (q, v) = self.ty(p, ctx);
                // In `keyof a?` or `a | b?` the `?` belongs to the last type in there.
                if v as u8 == NULLABLE && *node(v).add(12) != 0 && !rest {
                    v = entry(node(v), 0, tag!(TSTupleElement::TSOptionalType));
                }
            }
            if rest {
                v = self.wrap(tag!(TSTupleElement::TSRestType), first, q, id(first, 2), 0, v);
            }
            self.push(v);
            if self.kind(q) != Comma {
                break;
            }
            q += 1;
        }
        self.enums(base, x.add(16));
        w32(x, 4, self.end(q));
        (self.close(q, RBracket), entry(x, 0, tag!(TSType::TSTupleType)))
    }

    // ------------------------------------------------------------------------------------------ type arguments and parameters

    /// `<A, B>`: the token behind it, and the address of a `TSTypeParameterInstantiation`.
    #[inline(never)]
    pub(crate) unsafe fn type_arguments(&mut self, open: usize, ctx: u32) -> (usize, u64) {
        self.type_arguments_of::<false>(open, ctx)
    }
    /// The same behind an operand, where `await` and `yield` can be operators.
    #[inline(always)]
    unsafe fn type_arguments_of<const OPERAND: bool>(&mut self, open: usize, ctx: u32) -> (usize, u64) {
        let x = self.take(40);
        let base = self.top;
        let mut q = open + 1;
        loop {
            // Reserved words are no types here.
            if unlikely(!self.is_type(q, START)) || OPERAND && matches!(self.kind(q), KwAwait | KwYield) && !is_name(self.kind(q), ctx) {
                q = self.fail(q);
                break;
            }
            let v;
            (q, v) = self.ty(q, ctx);
            self.push(v);
            if self.kind(q) != Comma {
                break;
            }
            q += 1;
            if self.kind(q) == Gt {
                break;
            }
        }
        self.enums(base, x.add(16));
        self.head(x, open, q + 1, id(open, 2), 0);
        (self.close(q, Gt), x as u64)
    }

    /// Type arguments behind an operand, whose address comes into `Core::slot`. 0 if this is a comparison.
    #[inline(never)]
    pub(crate) unsafe fn try_type_arguments(&mut self, p: usize, ctx: u32) -> usize {
        // `a < b;`, `a < b && c`: most comparisons show with the second token behind the operator.
        if !self.is_type(p + 1, START) || self.is_type(p + 1, SINGLE) && !self.is_type(p + 2, LONGER) && !self.is_commented(p + 2) || self.in_vain(p, ctx) {
            return 0;
        }
        let saved = self.save(p);
        let (q, types) = self.type_arguments_of::<true>(p, ctx);
        if self.err == NO && self.follows_type_arguments(q) {
            // `a<b>` has no members.
            let k = self.kind(q);
            if k == Dot || k == OptionalChain && !matches!(self.kind(q + 1), LParen | LBracket | Lt) {
                return self.fail(q);
            }
            self.slot = types;
            return q;
        }
        self.give_up(saved, p, q, ctx);
        0
    }
    /// `!` or `?` at `p` belongs to a type in front of it, in type arguments.
    #[inline(always)]
    unsafe fn is_commented(&self, p: usize) -> bool {
        match self.kind(p) {
            Bang => matches!(self.kind(p + 1), Comma | Gt | LBracket | Pipe | Amp | KwExtends | Bang | Question),
            Question => matches!(self.kind(p + 1), Comma | Gt | KwExtends),
            _ => false,
        }
    }
    #[inline]
    unsafe fn follows_type_arguments(&self, q: usize) -> bool {
        match self.kind(q) {
            LParen | TemplateNoSub | TemplateHead => true,
            Lt | JsxLt | Gt | Ge | RShift | RShiftEq | URShift | URShiftEq | Plus | Minus => false,
            KwIn | KwInstanceof | KwAs | KwSatisfies | Slash => true,
            LBrace | LBracket | Number | BigInt | Decimal | Float | Binary | Octal | Hex | String | RegExp | Bang | Tilde | PlusPlus | MinusMinus | PrivateIdent
            | PrivateIdentEscaped | At => self.nl(q),
            // Keywords that cannot start an expression end it.
            KwExtends | KwCase | KwCatch | KwDefault | KwElse | KwFinally => true,
            k if k == Ident || k == IdentEscaped || k >= KwBreak => self.nl(q),
            _ => true,
        }
    }

    /// `<A, const B extends C = D>`: a `TSTypeParameterDeclaration`, whose address comes to `to`.
    #[inline(never)]
    pub(crate) unsafe fn type_parameters(&mut self, to: *mut u8, open: usize, ctx: u32, allowed: u8) -> usize {
        let x = self.take(40);
        let base = self.top;
        let mut q = open + 1;
        while self.kind(q) != Gt {
            let p = q;
            let mut seen = 0;
            loop {
                let modifier = match self.kind(q) {
                    KwConst => CONST_ALLOWED,
                    KwIn => 2,
                    KwOut if self.is(q + 1, NAMED) => 4,
                    _ => break,
                };
                if self.nl(q + 1) {
                    break;
                }
                if allowed & !seen & modifier == 0 {
                    return self.fail(q);
                }
                seen |= modifier;
                q += 1;
            }
            if !self.is(q, IDENT) || self.err != NO {
                return self.fail(q);
            }
            let name = q;
            q += 1;
            let y = self.aside(10);
            self.leaf_to(y.add(16), name);
            w64(y, 48, NO_TYPE);
            w64(y, 64, NO_TYPE);
            if self.kind(q) == KwExtends {
                let v;
                (q, v) = self.ty(q + 1, ctx);
                put(&raw const v, y.add(48));
            }
            if self.kind(q) == Eq {
                let v;
                (q, v) = self.ty(q + 1, ctx);
                put(&raw const v, y.add(64));
            }
            let flags = (seen >> 1 & 1) as u32 | ((seen >> 2 & 1) as u32) << 8 | ((seen & 1) as u32) << 16;
            self.head(y, p, q, id(name, 1), flags);
            if self.kind(q) != Comma {
                break;
            }
            q += 1;
        }
        self.nodes(base, 10, x.add(16));
        self.head(x, open, q + 1, id(open, 2), 0);
        // Not before the end: `to` can be a place that is also used in there.
        w64(to, 0, x as u64);
        self.close(q, Gt)
    }

    /// `this: T` as the first parameter: the address of a `TSThisParameter`.
    pub(crate) unsafe fn this_parameter(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let (q, annotation) = if self.kind(p + 1) == Colon { self.annotation(p + 1, ctx) } else { (p + 1, 0) };
        let x = self.between(32, p, q, id(p, 3), 0);
        w64(x, 16, *self.spans.add(p));
        w64(x, 24, annotation);
        (q, x as u64)
    }
    /// What stands in front of a parameter: decorators, and words like `private` as the bits of its node.
    pub(crate) unsafe fn parameter_modifiers(&mut self, p: usize, ctx: u32) -> (usize, Listed, u64) {
        let mut q = p;
        let mut decorators = Listed::default();
        if self.kind(q) == At {
            let base = self.top;
            q = self.decorators(q, ctx);
            decorators = self.listed(decorators, base);
        }
        let (mut access, mut readonly, mut overrides) = (NO_ACCESS, 0, 0);
        while matches!(self.kind(q), KwPublic | KwPrivate | KwProtected | KwReadonly | KwOverride)
            && (matches!(self.kind(q + 1), LBrace | LBracket) || self.is(q + 1, IDENT))
            && !self.nl(q + 1)
        {
            match self.kind(q) {
                KwPublic => access = TSAccessibility::Public as u64,
                KwPrivate => access = TSAccessibility::Private as u64,
                KwProtected => access = TSAccessibility::Protected as u64,
                KwReadonly => readonly = 1,
                _ => overrides = 1,
            }
            q += 1;
        }
        (q, decorators, access << 8 | readonly << 16 | overrides << 24)
    }

    // ------------------------------------------------------------------------------------------ members of types

    unsafe fn is_mapped(&self, open: usize) -> bool {
        let mut q = open + 1;
        if matches!(self.kind(q), Plus | Minus) {
            return self.kind(q + 1) == KwReadonly;
        }
        q += (self.kind(q) == KwReadonly) as usize;
        self.kind(q) == LBracket && self.is(q + 1, IDENT) && self.kind(q + 2) == KwIn
    }
    /// `+a`, `-a`, `a` or nothing, where `a` is a certain word.
    unsafe fn mapped_modifier(&self, q: &mut usize, word: u8) -> u64 {
        let sign = match self.kind(*q) {
            Plus => TSMappedTypeModifierOperator::Plus as u64,
            Minus => TSMappedTypeModifierOperator::Minus as u64,
            _ => NO_MODIFIER,
        };
        let at = *q + (sign != NO_MODIFIER) as usize;
        if self.kind(at) != word {
            return NO_MODIFIER;
        }
        *q = at + 1;
        if sign == NO_MODIFIER { TSMappedTypeModifierOperator::True as u64 } else { sign }
    }
    /// `{ -readonly [K in T as U]-?: V; }`
    unsafe fn mapped_type(&mut self, open: usize, ctx: u32) -> (usize, u64) {
        let x = self.make(104, self.from(open), 0, id(open, 2), 0);
        let mut q = open + 1;
        let readonly = self.mapped_modifier(&mut q, KwReadonly);
        if self.kind(q) != LBracket || !self.is(q + 1, IDENT) || self.kind(q + 2) != KwIn {
            return self.nothing(q);
        }
        self.leaf_to(x.add(16), q + 1);
        let v;
        (q, v) = self.ty(q + 3, ctx);
        put(&raw const v, x.add(48));
        w64(x, 64, NO_TYPE);
        if self.kind(q) == KwAs {
            let v;
            (q, v) = self.ty(q + 1, ctx);
            put(&raw const v, x.add(64));
        }
        q = self.close(q, RBracket);
        let optional = self.mapped_modifier(&mut q, Question);
        w64(x, 80, NO_TYPE);
        if self.kind(q) == Colon {
            let v;
            (q, v) = self.ty(q + 1, ctx);
            put(&raw const v, x.add(80));
        }
        q += (self.kind(q) == Semi) as usize;
        w64(x, 96, optional | readonly << 8);
        w32(x, 4, self.end(q));
        (self.close(q, RBrace), entry(x, 0, tag!(TSType::TSMappedType)))
    }

    /// `{ .. }` of an interface or a type: a `TSInterfaceBody` or `TSTypeLiteral`, which are the same.
    #[inline(never)]
    pub(crate) unsafe fn type_members(&mut self, open: usize, ctx: u32) -> (usize, *mut u8) {
        let x = self.make(40, self.from(open), 0, id(open, 2), 0);
        let mut q = self.close(open, LBrace);
        let base = self.top;
        loop {
            let k = self.kind(q);
            if matches!(k, RBrace | Eof) {
                break;
            }
            let v;
            let first = q;
            let mut small = 0;
            if k == KwReadonly && self.is(q + 1, LEAF_KEY) && self.goes_on(q + 1) {
                (q, small) = (q + 1, 1 << 8);
            }
            // Without leaves the usual keys are words, and they are written with the member.
            let (key, tag) = if LEAVES {
                // Most keywords have no leaf.
                let key = *self.val(q);
                (key, *KEY.as_ptr().add(key as u8 as usize))
            } else {
                (0, t::KEY)
            };
            let usual = self.is(q, if LEAVES { LEAF_KEY } else { NAMED });
            let optional = self.kind(q + 1) == Question;
            let behind = q + 1 + optional as usize;
            let next = self.kind(behind);
            small |= optional as u32;
            if likely(next == Colon && tag != 0 && usual) {
                // `a: B`, `readonly a?: B`
                let y = self.make(40 + if LEAVES { 0 } else { 32 }, self.from(first), 0, id(first, 3), small);
                if LEAVES {
                    put_as(key, y.add(16), tag);
                } else {
                    put_as(entry(y.add(40), 0, 0), y.add(16), t::KEY);
                    self.word_to(y.add(40), q);
                }
                let annotation;
                (q, annotation) = self.annotation(behind, ctx);
                w32(y, 4, self.end(q.wrapping_sub(1)));
                w64(y, 32, annotation);
                v = entry(y, 0, tag!(TSSignature::TSPropertySignature));
            } else if likely(next == LParen && tag != 0 && k != KwNew && k != KwReadonly && usual) {
                // `a(b: C): D`
                let key = if LEAVES { with_tag(key, tag) } else { with_tag(self.word(q), t::KEY) };
                (q, v) = self.method(q, behind, key, small as u64 | (TSMethodSignatureKind::Method as u64) << 8, ctx);
            } else {
                (q, v) = self.type_member(first, ctx);
            }
            self.push(v);
            let k = self.kind(q);
            if likely(matches!(k, Semi | Comma)) {
                // It belongs to the member.
                w32(node(v), 4, self.end(q));
                q += 1;
            } else if k != RBrace && !self.last_in_line(q) {
                q = self.fail(q);
            }
        }
        self.enums(base, x.add(16));
        w32(x, 4, self.end(q));
        (self.close(q, RBrace), x)
    }
    /// A `TSSignature`.
    #[inline(never)]
    unsafe fn type_member(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let (k, next) = (self.kind(p), self.kind(p + 1));
        if matches!(k, LParen | Lt) {
            let x = self.take(48);
            let (q, s) = self.signature(p, ctx);
            self.head(x, p, q, id(p, 3), 0);
            w64(x, 16, s.types);
            w64(x, 24, s.this);
            w64(x, 32, s.params as u64);
            w64(x, 40, s.returns);
            return (q, entry(x, 0, tag!(TSSignature::TSCallSignatureDeclaration)));
        }
        if k == KwNew && matches!(next, LParen | Lt) {
            let x = self.take(40);
            let (q, s) = self.signature(p + 1, ctx);
            if s.this != 0 {
                return self.nothing(p + 1);
            }
            self.head(x, p, q, id(p, 3), 0);
            w64(x, 16, s.types);
            w64(x, 24, s.params as u64);
            w64(x, 32, s.returns);
            return (q, entry(x, 0, tag!(TSSignature::TSConstructSignatureDeclaration)));
        }
        let mut q = p;
        while self.kind(q) == KwReadonly && !Self::ends_name(self.kind(q + 1)) && !self.nl(q + 1) {
            q += 1;
        }
        let readonly = q != p;
        let mut kind = TSMethodSignatureKind::Method;
        if self.kind(q) == Ident && !Self::ends_name(self.kind(q + 1)) {
            if self.is_text(q, b"get") {
                (kind, q) = (TSMethodSignatureKind::Get, q + 1);
            } else if self.is_text(q, b"set") {
                (kind, q) = (TSMethodSignatureKind::Set, q + 1);
            }
        }
        let accessor = kind as u8 != TSMethodSignatureKind::Method as u8;
        if self.kind(q) == LBracket && self.kind(q + 2) == Colon && self.is(q + 1, IDENT) {
            let (e, x) = self.index_signature(q, ctx);
            w32(x, 0, self.from(p));
            w8(x, 12, readonly as u8);
            return (e, entry(x, 0, tag!(TSSignature::TSIndexSignature)));
        }
        let key;
        (q, key) = self.key(q, fresh(ctx));
        let optional = self.kind(q) == Question && !accessor;
        q += optional as usize;
        if matches!(self.kind(q), LParen | Lt) {
            return self.method(p, q, key, optional as u64 | (kind as u64) << 8, ctx);
        }
        if accessor {
            return self.nothing(q);
        }
        let mut annotation = 0;
        if self.kind(q) == Colon {
            (q, annotation) = self.annotation(q, ctx);
        }
        let x = self.between(40, p, q, id(p, 3), optional as u32 | (readonly as u32) << 8);
        put(&raw const key, x.add(16));
        w64(x, 32, annotation);
        (q, entry(x, 0, tag!(TSSignature::TSPropertySignature)))
    }
    /// The method `key` with its parameters or type parameters at `q`. `p` is its first token.
    #[inline(never)]
    unsafe fn method(&mut self, p: usize, q: usize, key: u64, small: u64, ctx: u32) -> (usize, u64) {
        let x = self.take(72);
        put(&raw const key, x.add(16));
        w64(x, 64, small);
        let (q, s) = self.signature(q, ctx);
        self.head(x, p, q, id(p, 3), 0);
        w64(x, 32, s.types);
        w64(x, 40, s.this);
        w64(x, 48, s.params as u64);
        w64(x, 56, s.returns);
        (q, entry(x, 0, tag!(TSSignature::TSMethodSignature)))
    }
    /// `<T>(a: B): C`
    unsafe fn signature(&mut self, mut q: usize, ctx: u32) -> (usize, Signature) {
        let (mut types, mut returns) = (0u64, 0);
        if self.kind(q) == Lt {
            q = self.type_parameters((&raw mut types).cast(), q, ctx, CONST_ALLOWED);
        }
        let params = self.take(48);
        q = self.parameters_of_type(params, q, ctx);
        let this = self.this;
        if self.kind(q) == Colon {
            (q, returns) = self.returned(q, ctx);
        }
        (q, Signature { types, this, params, returns })
    }
    /// `[key: T]: U`: a `TSIndexSignature`.
    pub(crate) unsafe fn index_signature(&mut self, open: usize, ctx: u32) -> (usize, *mut u8) {
        let name = open + 1;
        let x = self.make(64, self.from(open), 0, id(open, 3), 0);
        // The name and the parameter are one node: the span of the parameter goes up to the end of its type.
        self.leaf_to(x.add(16), name);
        let (q, annotation) = self.annotation(name + 1, ctx);
        self.head(x.add(16), name, q, id(name, 1), 0);
        w64(x, 48, annotation);
        let q = self.close(q, RBracket);
        if self.kind(q) != Colon {
            return (self.fail(q), x);
        }
        let (q, annotation) = self.annotation(q, ctx);
        w64(x, 56, annotation);
        w32(x, 4, self.end(q.wrapping_sub(1)));
        (q, x)
    }

    // ------------------------------------------------------------------------------------------ operators of types

    /// `as T`, `satisfies T` at `p` behind the value `v`, as often as they follow each other. `last` is the level of the operator that has made that value, 0 if
    /// none has. The result is the value at the last token of the type, with `WHOLE` if an operator follows that would bind in another way without the types.
    #[inline(never)]
    pub(crate) unsafe fn casts(&mut self, mut p: usize, mut v: u64, last: u8, ctx: u32) -> usize {
        loop {
            let x = self.make(48, start(v), 0, id(p, 2), 0);
            put(&raw const v, x.add(16));
            let (q, ty) = self.ty(p + 1, ctx);
            if self.err != NO {
                return self.n;
            }
            put(&raw const ty, x.add(32));
            w32(x, 4, self.end(q - 1));
            v = entry(x, 0, if self.kind(p) == KwAs { tag!(Expression::TSAsExpression) } else { tag!(Expression::TSSatisfiesExpression) });
            let k = self.kind(q);
            let next = level_of(k);
            if unlikely(last != 0 && (next > last || next == POW && last >= POW)) {
                self.set(q - 1, v);
                return q | WHOLE;
            }
            if !matches!(k, KwAs | KwSatisfies) || self.nl(q) {
                self.set(q - 1, v);
                return q;
            }
            p = q;
        }
    }
    /// Whether what stands behind the `?` in front of `p` may be a type. If not, TypeScript takes the `?` for a part of the type in front of it, as in
    /// `a as b ? + c : d`.
    unsafe fn may_be_type(&self, mut p: usize) -> bool {
        while self.kind(p) == LParen {
            p += 1;
            if matches!(self.kind(p), RParen | At | PrivateIdent | PrivateIdentEscaped) {
                return true;
            }
        }
        match self.kind(p) {
            Star | Question | Bang | Ellipsis | JsxLt | KwFunction => true,
            KwConst => false,
            Minus => is_number(self.kind(p + 1)) || self.kind(p + 1) == BigInt,
            _ => self.is_type(p, START),
        }
    }
    /// `<T>` in front of an operand, for the node at `x`: the token behind it.
    pub(crate) unsafe fn assertion(&mut self, x: *mut u8, p: usize, ctx: u32) -> usize {
        if self.jsx {
            return self.fail(p);
        }
        let (q, v) = self.ty(p + 1, ctx);
        put(&raw const v, x.add(16));
        self.close(q, Gt)
    }

    // ------------------------------------------------------------------------------------------ where only trying helps

    /// `<T>(a: T) => b` with the angle at `lt`: the token `=>`, or what `run_arrow` gives if only what follows the function shows that it is one. 0 if it is something
    /// else. The function starts with token `first`, which is `async` or the angle.
    #[inline(never)]
    pub(crate) unsafe fn generic_arrow(&mut self, lt: usize, first: usize, ctx: u32) -> usize {
        let (k, next) = (self.kind(lt + 1), self.kind(lt + 2));
        let is_async = first != lt;
        // In TSX `async <a>(b) => c` has to be `async <a,>(b) => c`, else TypeScript reads a call.
        if self.jsx && is_async && !matches!(self.kind(lt + 2 + (k == KwConst) as usize), Comma | Eq | KwExtends) {
            return 0;
        }
        let head = k == KwConst || self.is(lt + 1, IDENT) && matches!(next, Gt | Comma | KwExtends | Eq);
        if !head || self.in_vain(lt, ctx | GENERIC) {
            return 0;
        }
        let saved = self.save(lt);
        let mut types = 0u64;
        let mut q = self.type_parameters((&raw mut types).cast(), lt, ctx, CONST_ALLOWED);
        if self.kind(q) == LParen {
            q = self.arrow_parameters(first, q, types, is_async, arrow_ctx(ctx, is_async));
            q = self.arrow_ends(q, ctx);
            if self.err == NO && (q & WHOLE != 0 || ctx & TERN == 0) {
                return q;
            }
        }
        self.give_up(saved, lt, q, ctx | GENERIC);
        0
    }
    /// `(a, b): T => c` with the parenthesis at `p`, which closes a group. As above, but `AGAIN` if the group has to be read once more, since its tokens have
    /// been read as something else in vain. For 0 nothing has happened to it.
    #[inline(never)]
    pub(crate) unsafe fn arrow_with_type(&mut self, p: usize, ctx: u32) -> usize {
        let group = node(*self.val(p));
        // Whether these can be parameters shows when they are read again.
        if !matches!(*group.add(16), t::IDENT | t::ARRAY | t::OBJECT | t::ASSIGN | t::SEQUENCE) || !self.type_ahead(p + 1, ctx) {
            return 0;
        }
        let (open, covers, top, applied) = (self.token(group), *group.add(12).cast::<u32>(), self.top, (*self.applied).len());
        self.covers = covers;
        self.restore(open);
        self.bump = group.add(GROUP_SIZE);
        let q = self.arrow_parameters(open, open, 0, false, arrow_ctx(ctx, false));
        let q = self.arrow_ends(q, ctx);
        if self.is_arrow(q, ctx) {
            // If a group around this one is read again, this is known already.
            self.known(open);
            return q;
        }
        self.err = NO;
        self.covers = covers;
        self.restore(open);
        self.take_back(applied);
        (self.bump, self.top) = (group.add(GROUP_SIZE), top);
        self.never_again(p + 1, ctx | RETURNS);
        AGAIN
    }
    /// The same for the arguments of a call of `async`, which have not been read yet.
    pub(crate) unsafe fn async_with_type(&mut self, open: usize, p: usize, ctx: u32) -> usize {
        let word = *self.val(open - 1);
        let is_type = self.type_ahead(p + 1, ctx);
        // The parentheses can be a long way behind that.
        self.back_to(open, word);
        if !is_type {
            return 0;
        }
        let saved = self.save(open);
        let q = self.arrow_parameters(open - 1, open, 0, true, arrow_ctx(ctx, true));
        let q = self.arrow_ends(q, ctx);
        if self.is_arrow(q, ctx) {
            return q;
        }
        self.give_up(saved, p + 1, q, ctx | RETURNS);
        0
    }
    /// Whether a type and `=>` follow the colon behind a parenthesis. Where nothing else can stand they do, or it is an error anyway.
    unsafe fn type_ahead(&mut self, colon: usize, ctx: u32) -> bool {
        if ctx & MAYBE == 0 {
            return true;
        }
        if self.in_vain(colon, ctx | RETURNS) {
            return false;
        }
        let saved = self.save(colon);
        let (q, _) = self.returned(colon, ctx);
        if self.err != NO || self.kind(q) != Arrow {
            self.give_up(saved, colon, q, ctx | RETURNS);
            return false;
        }
        self.put_back(saved);
        true
    }
    /// What `arrow_ends` has given is an arrow function, or an error where nothing else can stand.
    unsafe fn is_arrow(&self, q: usize, ctx: u32) -> bool {
        self.err == NO && (q & WHOLE != 0 || ctx & TERN == 0) || ctx & MAYBE == 0
    }
    /// Between `?` and `:` the function at whose `=>` the token `q` is has to be followed by a `:`. Then its end is the result, with `WHOLE`.
    unsafe fn arrow_ends(&mut self, q: usize, ctx: u32) -> usize {
        if ctx & TERN == 0 || self.err != NO {
            return q;
        }
        let e = self.run_arrow(q, ctx);
        if self.err == NO && self.kind(e) == Colon { e | WHOLE } else { e }
    }
}

/// The level of an infix operator that binds tighter than `as`, else 0.
const fn level_of(k: u8) -> u8 {
    match k {
        LShift | RShift | URShift => SHIFT,
        Plus | Minus => ADD,
        Star | Slash | Percent => MUL,
        StarStar => POW,
        _ => 0,
    }
}

impl<const LEAVES: bool> Core<LEAVES> {
    /// `a<b>` as what `new` makes or a class extends: the type arguments belong to that. The value without them, and their address.
    #[inline(always)]
    pub(crate) unsafe fn unwrapped(v: u64) -> (u64, u64) {
        if unlikely(v as u8 == TS_INSTANTIATION) {
            let x = node(v);
            return (read(x.add(16)), *x.add(32).cast::<u64>());
        }
        (v, 0)
    }
}
