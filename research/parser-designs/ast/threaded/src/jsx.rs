//! JSX, as functions like those in rare.rs. The lexer gives a name with hyphens as one token, and the text between tags as one.
use crate::engine::*;
use crate::rare::with_tag;
use crate::simd::{likely, unlikely};
use crate::types::fresh;
use ast_common::kinds::*;
use ast_common::tag;
use core::arch::x86_64::*;
use oxc_ast::ast::*;

const ELEMENT: u8 = tag!(Expression::JSXElement);
const FRAGMENT: u8 = tag!(Expression::JSXFragment);
/// An attribute without a value.
const NO_VALUE: u64 = {
    // SAFETY: `None` is a number in the first byte that no variant has.
    let x = unsafe { std::mem::transmute::<Option<JSXAttributeValue<'static>>, [std::mem::MaybeUninit<u8>; 16]>(None) };
    unsafe { x[0].assume_init() as u64 }
};

const _: () = assert!(
    size_of::<JSXElement>() == 56 && size_of::<JSXFragment>() == 72 && size_of::<JSXOpeningElement>() == 64 && size_of::<JSXClosingElement>() == 32
        && size_of::<JSXAttribute>() == 48 && size_of::<JSXText>() == 48 && size_of::<JSXMemberExpression>() == 64 && size_of::<JSXNamespacedName>() == 80
        && size_of::<JSXExpressionContainer>() == 32 && size_of::<JSXEmptyExpression>() == 16 && size_of::<JSXIdentifier>() == 32
);

impl Core {
    /// An element or a fragment from its first `<` as an operand: its value lies in front of the token that this gives.
    #[inline(never)]
    pub(crate) unsafe fn jsx_operand(&mut self, open: usize, ctx: u32) -> usize {
        let (q, v) = self.jsx_element(open, ctx);
        self.set(q.wrapping_sub(1), v);
        q
    }
    unsafe fn jsx_element(&mut self, open: usize, ctx: u32) -> (usize, u64) {
        if self.full() {
            return self.nothing(open);
        }
        if self.kind(open + 1) == Gt {
            return self.jsx_fragment(open, ctx);
        }

        // The opening tag
        let x = self.make(56 + 64, self.from(open), 0, id(open, 2), 0);
        let opening = x.add(56);
        w64(x, 16, opening as u64);
        let (end_of_name, name) = self.jsx_name(open + 1);
        put(&raw const name, opening.add(16));
        let mut q = end_of_name;
        w64(opening, 32, 0);
        if self.ts && self.kind(q) == Lt {
            let types;
            (q, types) = self.type_arguments(q, ctx);
            w64(opening, 32, types);
        }
        let base = self.top;
        loop {
            let v;
            if likely(self.is(q, NAMED)) {
                (q, v) = self.jsx_attribute(q, ctx);
            } else if self.kind(q) == LBrace && self.kind(q + 1) == Ellipsis {
                let (e, spread) = self.value(q + 2, fresh(ctx));
                let e = self.close(e, RBrace);
                v = self.wrap(tag!(JSXAttributeItem::SpreadAttribute), q, e, id(q, 2), 0, spread);
                q = e;
            } else {
                break;
            }
            self.push(v);
        }
        let empty = self.kind(q) == Slash;
        q = if empty { self.close(q + 1, JsxTagEnd) } else { self.close(q, Gt) };
        self.enums(base, opening.add(40));
        self.head(opening, open, q, id(open, 3), 0);

        // What is in it, and the closing tag
        if empty {
            self.vector(x.add(24), std::ptr::null(), 0);
            w64(x, 48, 0);
        } else {
            let close = self.jsx_children(q, ctx);
            self.enums(base, x.add(24));
            if self.kind(close) != JsxLt || self.err != NO {
                return self.nothing(close);
            }
            let closing = self.take(32);
            if likely(end_of_name == open + 2 && self.kind(close + 3) == JsxTagEnd && self.is(close + 2, NAMED) && self.same_text(open + 1, close + 2)) {
                // One name, and it is what it was in the opening tag. Only that of a variable has a hash.
                let kind = name as u8;
                let mut y = self.take(32);
                if likely(kind != tag!(JSXElementName::ThisExpression)) {
                    copy32(node(self.word(close + 2)), y);
                    let hash = *y.add(28).cast::<u32>();
                    w32(y, 28, if kind == tag!(JSXElementName::Identifier) { 0 } else { hash });
                } else {
                    y = self.between(16, close + 2, close + 3, id(close + 2, 0), 0);
                }
                put_as(entry(y, 0, 0), closing.add(16), kind);
                q = close + 4;
            } else {
                let (e, name) = self.jsx_name(close + 2);
                put(&raw const name, closing.add(16));
                q = self.close(e, JsxTagEnd);
                if self.err != NO || !self.same_name(open + 1, end_of_name, close + 2, e) {
                    return self.nothing(close + 2);
                }
            }
            self.head(closing, close, q, id(close, 2), 0);
            w64(x, 48, closing as u64);
        }
        w32(x, 4, self.end(q.wrapping_sub(1)));
        (q, entry(x, 0, ELEMENT))
    }
    /// `<>a</>`
    unsafe fn jsx_fragment(&mut self, open: usize, ctx: u32) -> (usize, u64) {
        let x = self.make(72, self.from(open), 0, id(open, 2), 0);
        self.head(x.add(16), open, open + 2, id(open, 3), 0);
        let base = self.top;
        let close = self.jsx_children(open + 2, ctx);
        self.enums(base, x.add(32));
        if self.kind(close) != JsxLt || self.kind(close + 2) != JsxTagEnd {
            return self.nothing(close);
        }
        let q = close + 3;
        self.head(x.add(56), close, q, id(close, 2), 0);
        w32(x, 4, self.end(q - 1));
        (q, entry(x, 0, FRAGMENT))
    }
    /// Children on the stack, up to a closing tag or whatever cannot be a child.
    unsafe fn jsx_children(&mut self, mut q: usize, ctx: u32) -> usize {
        loop {
            let v;
            match self.kind(q) {
                JsxText => {
                    let x = self.make(48, self.from(q), self.end(q), id(q, 0), 0);
                    let (text, len) = (self.src as u64 + self.from(q) as u64, (self.end(q) - self.from(q)) as u64);
                    x.add(16).cast::<[u64; 4]>().write([text, len, text, len]);
                    v = entry(x, 0, tag!(JSXChild::Text));
                    q += 1;
                }
                LBrace if self.kind(q + 1) == Ellipsis => {
                    let (e, spread) = self.value(q + 2, fresh(ctx));
                    let e = self.close(e, RBrace);
                    v = self.wrap(tag!(JSXChild::Spread), q, e, id(q, 2), 0, spread);
                    q = e;
                }
                LBrace => {
                    let x;
                    (q, x) = self.jsx_container(q, ctx);
                    v = entry(x, 0, tag!(JSXChild::ExpressionContainer));
                }
                JsxLt if self.kind(q + 1) != Slash => {
                    let x;
                    (q, x) = self.jsx_element(q, ctx);
                    v = with_tag(x, if x as u8 == FRAGMENT { tag!(JSXChild::Fragment) } else { tag!(JSXChild::Element) });
                }
                _ => return q,
            }
            self.push(v);
        }
    }

    /// `{a}`, `{}`: a `JSXExpressionContainer`.
    unsafe fn jsx_container(&mut self, open: usize, ctx: u32) -> (usize, *mut u8) {
        let x = self.make(32, self.from(open), 0, id(open, 2), 0);
        let (q, v) = if self.kind(open + 1) == RBrace {
            // A comment may be in there.
            let y = self.make(16, self.end(open), self.from(open + 1), id(open, 3), 0);
            (open + 1, entry(y, 0, tag!(JSXExpression::EmptyExpression)))
        } else {
            self.value(open + 1, fresh(ctx))
        };
        put(&raw const v, x.add(16));
        w32(x, 4, self.end(q));
        (self.close(q, RBrace), x)
    }

    unsafe fn jsx_attribute(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let x = self.make(48 + 32, self.from(p), 0, id(p, 3), 0);
        let mut q = p + 1;
        if likely(self.kind(q) != Colon) {
            let name = x.add(48);
            self.jsx_identifier(name, p);
            put_as(entry(name, 0, 0), x.add(16), tag!(JSXAttributeName::Identifier));
        } else {
            let name = self.jsx_namespaced(p);
            put_as(name, x.add(16), tag!(JSXAttributeName::NamespacedName));
            q += 2;
        }
        let mut value = NO_VALUE;
        if self.kind(q) == Eq {
            q += 1;
            match self.kind(q) {
                String => {
                    value = self.jsx_string(q);
                    q += 1;
                }
                LBrace if !matches!(self.kind(q + 1), RBrace | Ellipsis) => {
                    let y;
                    (q, y) = self.jsx_container(q, ctx);
                    value = entry(y, 0, tag!(JSXAttributeValue::ExpressionContainer));
                }
                JsxLt => {
                    let y;
                    (q, y) = self.jsx_element(q, ctx);
                    value = with_tag(y, if y as u8 == FRAGMENT { tag!(JSXAttributeValue::Fragment) } else { tag!(JSXAttributeValue::Element) });
                }
                _ => return self.nothing(q),
            }
        }
        put(&raw const value, x.add(32));
        w32(x, 4, self.end(q.wrapping_sub(1)));
        (q, entry(x, 0, tag!(JSXAttributeItem::Attribute)))
    }
    /// A string as the value of an attribute: the leaf, which has to be told that a backslash means nothing here.
    unsafe fn jsx_string(&mut self, p: usize) -> u64 {
        let v = *self.val(p);
        let raw = self.src as u64 + self.from(p) as u64;
        let len = (self.end(p) - self.from(p)) as u64;
        // No surrogate without the other one: the length of the value has zeros above it.
        node(v).add(16).cast::<[u64; 4]>().write([raw + 1, len - 2, raw, len]);
        with_tag(v, tag!(JSXAttributeValue::StringLiteral))
    }

    // ------------------------------------------------------------------------------------------ names

    /// A `JSXIdentifier` at `to`.
    #[inline(always)]
    unsafe fn jsx_identifier(&mut self, to: *mut u8, p: usize) {
        if self.kind(p) == IdentEscaped {
            self.fail(p);
        }
        let span = *self.spans.add(p);
        w64(to, 0, span);
        w64(to, 8, id(p, 0) as u64);
        w64(to, 16, self.src as u64 + span as u32 as u64);
        w64(to, 24, (span >> 32) - span as u32 as u64);
    }
    /// `a:b`
    unsafe fn jsx_namespaced(&mut self, p: usize) -> u64 {
        if !self.is(p + 2, NAMED) {
            return self.nothing(p + 2).1;
        }
        let x = self.between(80, p, p + 3, id(p + 1, 2), 0);
        self.jsx_identifier(x.add(16), p);
        self.jsx_identifier(x.add(48), p + 2);
        entry(x, 0, 0)
    }
    /// `a`, `A`, `a:b`, `a.b.c`: the token behind it, and a `JSXElementName`.
    unsafe fn jsx_name(&mut self, p: usize) -> (usize, u64) {
        if !self.is(p, NAMED) || self.kind(p) == IdentEscaped {
            return self.nothing(p);
        }
        // The lexer has no kinds for words here.
        let text = self.src.add(self.from(p) as usize).cast::<u32>().read_unaligned();
        let this = text == u32::from_le_bytes(*b"this") && self.end(p) - self.from(p) == 4;
        let mut q = p + 1;
        match self.kind(q) {
            Colon => return (p + 3, with_tag(self.jsx_namespaced(p), tag!(JSXElementName::NamespacedName))),
            Dot => {}
            _ if unlikely(this) => return (q, self.bare(tag!(JSXElementName::ThisExpression), p, q, id(p, 0))),
            _ if !self.is_element(p) => return (q, with_tag(self.word(p), tag!(JSXElementName::IdentifierReference))),
            _ => {
                let x = self.take(32);
                self.jsx_identifier(x, p);
                return (q, entry(x, 0, tag!(JSXElementName::Identifier)));
            }
        }
        let mut object = if this {
            self.bare(tag!(JSXMemberExpressionObject::ThisExpression), p, q, id(p, 0))
        } else {
            with_tag(self.word(p), tag!(JSXMemberExpressionObject::IdentifierReference))
        };
        while self.kind(q) == Dot {
            if !self.is(q + 1, NAMED) || self.text(q + 1).contains(&b'-') {
                return self.nothing(q + 1);
            }
            let x = self.between(64, p, q + 2, id(q + 1, 1), 0);
            put(&raw const object, x.add(16));
            self.jsx_identifier(x.add(32), q + 1);
            object = entry(x, 0, tag!(JSXMemberExpressionObject::MemberExpression));
            q += 2;
        }
        (q, with_tag(object, tag!(JSXElementName::MemberExpression)))
    }
    /// Whether the names from `a` to `b` and from `c` to `d` are the same.
    unsafe fn same_name(&self, a: usize, b: usize, c: usize, d: usize) -> bool {
        b - a == d - c && (0..b - a).all(|i| self.text(a + i) == self.text(c + i))
    }
    /// The same for two tokens.
    #[inline(always)]
    unsafe fn same_text(&self, a: usize, b: usize) -> bool {
        let (x, y) = (self.text(a), self.text(b));
        let at = |t: &[u8]| _mm256_loadu_si256(t.as_ptr().cast());
        let same = _mm256_movemask_epi8(_mm256_cmpeq_epi8(at(x), at(y))) as u32;
        x.len() == y.len() && if likely(x.len() <= 32) { _bzhi_u32(!same, x.len() as u32) == 0 } else { x == y }
    }
    /// Whether the name at `p` is that of an element and no variable: then it starts with a small letter or has a `-` in it.
    #[inline(always)]
    unsafe fn is_element(&self, p: usize) -> bool {
        let t = self.text(p);
        let minus = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_loadu_si256(t.as_ptr().cast()), _mm256_set1_epi8(b'-' as i8))) as u32;
        let small = t[0].wrapping_sub(b'a') < 26;
        if unlikely(t.len() > 32) {
            return small || t.contains(&b'-');
        }
        small | (_bzhi_u32(minus, t.len() as u32) != 0)
    }
}
