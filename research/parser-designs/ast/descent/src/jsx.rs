//! JSX. The lexer gives a name with hyphens as one token, and the text between tags as one.
use crate::nodes::*;
use crate::parser::*;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::Val;
use ast_common::tag;
use oxc_ast::ast::*;
use std::ptr::{null, null_mut};

const ELEMENT: u8 = tag!(Expression::JSXElement);
const FRAGMENT: u8 = tag!(Expression::JSXFragment);

impl<const LEAVES: bool> Parser<'_, '_, LEAVES> {
    /// An element or a fragment from its first `<`, as an expression.
    pub unsafe fn jsx(&mut self, open: usize, ctx: u32) -> (Val, usize) {
        if self.full() {
            return self.refuse(open);
        }
        if self.k(open + 1) == Gt {
            let base = self.top;
            let close = self.children(open + 2, ctx);
            if self.k(close) != JsxLt || self.k(close + 2) != JsxTagEnd {
                return self.refuse(close);
            }
            let q = close + 3;
            let node = self.node(72, open, q, id(open, 2), 0);
            self.head(node.add(16), open, open + 2, id(open, 3), 0);
            self.list(base, node.add(32));
            self.head(node.add(56), close, q, id(close, 2), 0);
            return (Val::new(FRAGMENT, node), q);
        }

        // The opening tag
        let (name, end_of_name) = self.element_name(open + 1);
        let (mut types, mut q) = (null(), end_of_name);
        if self.ts && self.k(q) == Lt {
            (types, q) = self.type_arguments(q, ctx);
        }
        let base = self.top;
        loop {
            let v;
            (v, q) = if self.is(q, NAMEISH) {
                self.attribute(q, ctx)
            } else if self.k(q) == LBrace && self.k(q + 1) == Ellipsis {
                let (v, e) = self.binary(q + 2, COMMA, fresh(ctx));
                let e = self.expect(e, RBrace);
                (self.one(tag!(JSXAttributeItem::SpreadAttribute), q, e, id(q, 2), 0, v), e)
            } else {
                break;
            };
            self.push(v);
        }
        let empty = self.k(q) == Slash;
        q = if empty { self.expect(q + 1, JsxTagEnd) } else { self.expect(q, Gt) };
        let opening = self.node(64, open, q, id(open, 3), 0);
        name.write(opening.add(16));
        *opening.cast::<*const u8>().add(4) = types;
        self.list(base, opening.add(40));

        // What is in it, and the closing tag
        let node = self.take(56);
        let mut closing = null_mut();
        if empty {
            self.empty(node.add(24));
        } else {
            let close = self.children(q, ctx);
            if self.k(close) != JsxLt {
                return self.refuse(close);
            }
            let (name, e) = self.element_name(close + 2);
            q = self.expect(e, JsxTagEnd);
            if !self.failed() && !self.same_name(open + 1, end_of_name, close + 2, e) {
                return self.refuse(close + 2);
            }
            closing = self.one(0, close, q, id(close, 2), 0, name).node();
            self.list(base, node.add(24));
        }
        self.head(node, open, q, id(open, 2), 0);
        *node.cast::<*mut u8>().add(2) = opening;
        *node.cast::<*mut u8>().add(6) = closing;
        (Val::new(ELEMENT, node), q)
    }
    /// Pushes the children up to a closing tag, or whatever cannot be a child.
    unsafe fn children(&mut self, mut q: usize, ctx: u32) -> usize {
        loop {
            let v;
            (v, q) = match self.k(q) {
                JsxText => {
                    let node = self.node(48, q, q + 1, id(q, 0), 0);
                    let text = self.src as u64 + self.start(q) as u64;
                    let len = (self.end(q) - self.start(q)) as u64;
                    *node.add(16).cast::<[u64; 4]>() = [text, len, text, len];
                    (Val::new(tag!(JSXChild::Text), node), q + 1)
                }
                LBrace if self.k(q + 1) == Ellipsis => {
                    let (v, e) = self.binary(q + 2, COMMA, fresh(ctx));
                    let e = self.expect(e, RBrace);
                    (self.one(tag!(JSXChild::Spread), q, e, id(q, 2), 0, v), e)
                }
                LBrace => {
                    let (v, e) = self.container(q, ctx);
                    (v.with_tag(tag!(JSXChild::ExpressionContainer)), e)
                }
                JsxLt if self.k(q + 1) != Slash => {
                    let (v, e) = self.jsx(q, ctx);
                    (v.with_tag(if v.tag() == FRAGMENT { tag!(JSXChild::Fragment) } else { tag!(JSXChild::Element) }), e)
                }
                _ => return q,
            };
            self.push(v);
        }
    }

    /// `{a}`, `{}`: a `JSXExpressionContainer`.
    unsafe fn container(&mut self, open: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = if self.k(open + 1) == RBrace {
            let node = self.take(16);
            // A comment may be in there.
            *node.cast::<u64>() = self.end(open) as u64 | (self.start(open + 1) as u64) << 32;
            *node.cast::<u64>().add(1) = id(open, 3) as u64;
            (Val::new(tag!(JSXExpression::EmptyExpression), node), open + 1)
        } else {
            self.binary(open + 1, COMMA, fresh(ctx))
        };
        let q = self.expect(q, RBrace);
        (self.one(0, open, q, id(open, 2), 0, v), q)
    }

    unsafe fn attribute(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let mut q = p + 1;
        let name = if self.k(q) == Colon {
            let v = self.namespaced(p);
            q += 2;
            v.with_tag(tag!(JSXAttributeName::NamespacedName))
        } else {
            let node = self.take(32);
            self.jsx_identifier(node, p);
            Val::new(tag!(JSXAttributeName::Identifier), node)
        };
        let mut value = Val(NONE_ATTRIBUTE as u64);
        if self.k(q) == Eq {
            q += 1;
            (value, q) = match self.k(q) {
                String => (self.attribute_text(q), q + 1),
                LBrace if !matches!(self.k(q + 1), RBrace | Ellipsis) => {
                    let (v, e) = self.container(q, ctx);
                    (v.with_tag(tag!(JSXAttributeValue::ExpressionContainer)), e)
                }
                JsxLt => {
                    let (v, e) = self.jsx(q, ctx);
                    (v.with_tag(if v.tag() == FRAGMENT { tag!(JSXAttributeValue::Fragment) } else { tag!(JSXAttributeValue::Element) }), e)
                }
                _ => return self.refuse(q),
            };
        }
        (self.two(tag!(JSXAttributeItem::Attribute), p, q, id(p, 3), 0, name, value), q)
    }
    /// A string as the value of an attribute, in which a backslash has no meaning.
    unsafe fn attribute_text(&mut self, p: usize) -> Val {
        if !LEAVES {
            // The lexer has a value for it nevertheless.
            self.read.strings += 1;
        }
        let node = self.node(48, p, p + 1, id(p, 0), 0);
        let raw = self.src as u64 + self.start(p) as u64;
        let len = (self.end(p) - self.start(p)) as u64;
        // No surrogate without the other one: the length of the value has zeros above it.
        *node.add(16).cast::<[u64; 4]>() = [raw + 1, len - 2, raw, len];
        Val::new(tag!(JSXAttributeValue::StringLiteral), node)
    }

    // ---- names

    /// A `JSXIdentifier` at `to`.
    unsafe fn jsx_identifier(&mut self, to: *mut u8, p: usize) {
        if self.k(p) == IdentEscaped {
            self.fail(p);
        }
        self.head(to, p, p + 1, id(p, 0), 0);
        *to.cast::<u64>().add(2) = self.src as u64 + self.start(p) as u64;
        *to.cast::<u64>().add(3) = (self.end(p) - self.start(p)) as u64;
    }
    /// `a:b`
    unsafe fn namespaced(&mut self, p: usize) -> Val {
        if !self.is(p + 2, NAMEISH) {
            return self.refuse(p + 2).0;
        }
        let node = self.node(80, p, p + 3, id(p + 1, 2), 0);
        self.jsx_identifier(node.add(16), p);
        self.jsx_identifier(node.add(48), p + 2);
        Val::new(0, node)
    }
    /// `a`, `A`, `a:b`, `a.b.c`: a `JSXElementName`.
    unsafe fn element_name(&mut self, p: usize) -> (Val, usize) {
        if !self.is(p, NAMEISH) {
            return self.refuse(p);
        }
        let first = *self.src.add(self.start(p) as usize);
        // The lexer has no kinds for words here.
        let this = first == b't' && self.text(p) == "this";
        let mut q = p + 1;
        match self.k(q) {
            Colon => return (self.namespaced(p).with_tag(tag!(JSXElementName::NamespacedName)), p + 3),
            Dot => {}
            _ if this => return (self.bare(tag!(JSXElementName::ThisExpression), p, q, id(p, 0)), q),
            // A variable starts with something else than a small letter.
            _ if !first.is_ascii_lowercase() && !self.text(p).contains('-') => return (Val::new(tag!(JSXElementName::IdentifierReference), self.key_name(p)), q),
            _ => {
                let node = self.take(32);
                self.jsx_identifier(node, p);
                return (Val::new(tag!(JSXElementName::Identifier), node), q);
            }
        }
        if self.text(p).contains('-') {
            return self.refuse(p);
        }
        let mut object = if this {
            self.bare(tag!(JSXMemberExpressionObject::ThisExpression), p, q, id(p, 0))
        } else {
            Val::new(tag!(JSXMemberExpressionObject::IdentifierReference), self.key_name(p))
        };
        while self.k(q) == Dot {
            if !self.is(q + 1, NAMEISH) || self.text(q + 1).contains('-') {
                return self.refuse(q + 1);
            }
            let node = self.node(64, p, q + 2, id(q + 1, 1), 0);
            object.write(node.add(16));
            self.jsx_identifier(node.add(32), q + 1);
            object = Val::new(tag!(JSXMemberExpressionObject::MemberExpression), node);
            q += 2;
        }
        (object.with_tag(tag!(JSXElementName::MemberExpression)), q)
    }
    /// Whether the names from `a` to `b` and from `c` to `d` are the same.
    unsafe fn same_name(&self, a: usize, b: usize, c: usize, d: usize) -> bool {
        b - a == d - c && (0..b - a).all(|i| self.text(a + i) == self.text(c + i))
    }
}
