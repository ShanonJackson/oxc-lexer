//! What has no steps of its own: functions that call each other in the usual way, for patterns, imports and exports, the heads of classes and their members.
//!
//! A function gets the token that it starts with and gives the one behind what it has read. Values are entries as in the lane `val`: the address of a
//! node and the number of the variant. Where an expression is due the function starts the engine again, which leaves its value at the last token.
use crate::engine::*;
use crate::simd::{likely, unlikely};
use crate::types::{CONST_ALLOWED, VARIANCE_ALLOWED};
use ast_common::kinds::*;
use ast_common::raw::NONE_EXPRESSION;
use ast_common::tag;
use oxc_ast::ast::*;
use oxc_str::Ident as Name;

/// A member of a class as `class_member` has read it.
#[derive(Clone, Copy)]
pub(crate) struct Member {
    pub what: What,
    /// The node with its tag.
    pub value: u64,
    /// The function of a method, whose parameters come next, and what is a keyword in there.
    pub function: *mut u8,
    pub inside: u32,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum What {
    /// All of it has been read.
    Done,
    Method,
    /// `static {`
    Static,
    /// `a =`
    Value,
}
impl Default for Member {
    fn default() -> Self {
        Member { what: What::Done, value: 0, function: std::ptr::null_mut(), inside: 0 }
    }
}

/// The value that an enum in a node is.
#[inline(always)]
pub(crate) unsafe fn read(from: *const u8) -> u64 {
    *from.cast::<u64>().add(1) << 16 | *from as u64
}
#[inline(always)]
pub(crate) fn with_tag(v: u64, tag: u8) -> u64 {
    v & !0xFFFF | tag as u64
}
/// Whether a class ends an expression, if a simple operand is in front of it.
#[inline(always)]
fn ends(x: u8) -> bool {
    x.wrapping_sub(c::COMMA) <= c::CLAUSE - c::COMMA
}
const PURE_: u8 = 13;
const _: () = assert!(
    std::mem::offset_of!(CallExpression, pure) == 13 && std::mem::offset_of!(NewExpression, pure) == 12 && size_of::<ModuleExportName>() == 56
        && size_of::<BindingProperty>() == 48 && size_of::<FormalParameterRest>() == 80
);

impl<const LEAVES: bool> Core<LEAVES> {
    // ------------------------------------------------------------------------------------------ memory

    #[inline(always)]
    pub(crate) unsafe fn from(&self, i: usize) -> u32 {
        *self.spans.add(i) as u32
    }
    #[inline(always)]
    pub(crate) unsafe fn end(&self, i: usize) -> u32 {
        (*self.spans.add(i) >> 32) as u32
    }
    /// Room for a node. Memory is taken from the end of the block: what is left over is in one piece with the rest of the arena, and the next file finds in
    /// the cache what this one has used.
    #[inline(always)]
    pub(crate) unsafe fn take(&mut self, size: usize) -> *mut u8 {
        self.bump = self.bump.sub(size);
        #[cfg(feature = "checks")]
        self.fits(self.bump, self.top);
        ast_common::raw::soon(self.bump.wrapping_sub(ast_common::raw::SOON));
        self.bump
    }
    /// A node with everything that all of them have.
    #[inline(always)]
    pub(crate) unsafe fn make(&mut self, size: usize, start: u32, end: u32, id: u32, small: u32) -> *mut u8 {
        let x = self.take(size);
        w64(x, 0, start as u64 | (end as u64) << 32);
        w64(x, 8, id as u64 | (small as u64) << 32);
        x
    }
    #[inline(always)]
    pub(crate) unsafe fn push(&mut self, v: u64) {
        self.top = self.top.add(1);
        *self.top = v;
    }
    /// Room for `words` words on the stack.
    #[inline(always)]
    pub(crate) unsafe fn aside(&mut self, words: usize) -> *mut u8 {
        let x = self.top.add(1);
        self.top = self.top.add(words);
        x.cast()
    }
    /// A vector of `n` elements at `items`.
    #[inline(always)]
    pub(crate) unsafe fn vector(&self, to: *mut u8, items: *const u8, n: usize) {
        w64(to, 0, if n == 0 { 8 } else { items as u64 });
        w64(to, 8, n as u64 | (n as u64) << 32);
        w64(to, 16, self.arena);
    }
    /// The entries above `base` as a vector of enums.
    #[inline(always)]
    pub(crate) unsafe fn enums(&mut self, base: *mut u64, to: *mut u8) {
        let n = self.top.offset_from_unsigned(base);
        spread(self.top, self.bump, n);
        let items = self.take(16 * n);
        self.vector(to, items, n);
        self.top = base;
    }
    /// The nodes of `words` words each above `base` as a vector.
    #[inline(always)]
    pub(crate) unsafe fn nodes(&mut self, base: *mut u64, words: usize, to: *mut u8) {
        let all = self.top.offset_from_unsigned(base);
        let items = self.take(8 * all);
        // From the end on, 32 bytes at once: what is written in front of the nodes is free.
        let (mut from, mut at) = (self.top.add(1).cast::<u8>(), items.add(8 * all));
        while at > items {
            (from, at) = (from.sub(32), at.sub(32));
            copy32(from, at);
        }
        self.vector(to, items, all / words);
        self.top = base;
    }
    /// The token that made a node, by its id.
    #[inline(always)]
    pub(crate) unsafe fn token(&self, node: *mut u8) -> usize {
        ((*node.add(8).cast::<u32>() - 4) / 4) as usize
    }
    /// The function whose parameters and body are being read.
    pub(crate) unsafe fn function_of(&self, fp: *mut u64) -> *mut u8 {
        *fp.sub(1) as *mut u8
    }
    pub(crate) unsafe fn text(&self, i: usize) -> &[u8] {
        std::slice::from_raw_parts(self.src.add(self.from(i) as usize), (self.end(i) - self.from(i)) as usize)
    }
    /// Whether token `i` is this name, written without an escape.
    pub(crate) unsafe fn is_word(&self, i: usize, t: &[u8]) -> bool {
        self.kind(i) == Ident && self.text(i) == t
    }
    #[inline(always)]
    pub(crate) unsafe fn is(&self, i: usize, what: u8) -> bool {
        IS[self.kind(i) as usize] & what != 0
    }
    /// The closer of a bracket, which has to be at `p`.
    #[inline(always)]
    pub(crate) unsafe fn close(&mut self, p: usize, kind: u8) -> usize {
        if self.kind(p) != kind { self.fail(p) } else { p + 1 }
    }
    /// The semicolon that ends a statement in front of or at `p`.
    pub(crate) unsafe fn terminated(&mut self, p: usize) -> usize {
        match self.semicolon(p) {
            NO => self.fail(p),
            i => i,
        }
    }
    /// The name that token `i` is, which may be any keyword.
    #[inline(always)]
    pub(crate) unsafe fn word(&mut self, i: usize) -> u64 {
        if !LEAVES {
            let x = self.take(32);
            self.word_to(x, i);
            return entry(x, 0, t::IDENT);
        }
        let v = *self.val(i);
        if likely(v as u8 == t::IDENT) {
            return v;
        }
        self.keyword(i)
    }
    /// Reserved words are no names, so that they have no node yet.
    #[inline(never)]
    unsafe fn keyword(&mut self, i: usize) -> u64 {
        let at = self.take(32);
        self.name(i, at)
    }
    pub(crate) unsafe fn name(&self, i: usize, at: *mut u8) -> u64 {
        let text = std::str::from_utf8_unchecked(self.text(i));
        w64(at, 0, *self.spans.add(i));
        w64(at, 8, id(i, 0) as u64);
        at.add(16).cast::<Name>().write(Name::from(text));
        entry(at, 0, t::IDENT)
    }

    // ------------------------------------------------------------------------------------------ the engine, for the functions below

    /// An assignment expression.
    #[inline]
    pub(crate) unsafe fn one(&mut self, p: usize, ctx: u32) -> usize {
        // One simple operand needs no engine.
        let w = self.info(p);
        if ends(w as u8) {
            return p + (w >> 8) as usize - 1;
        }
        let place: Place = if ctx & IN == 0 {
            &place::ONE_NO_IN
        } else if ctx & TERN != 0 {
            &place::ONE_TERN
        } else {
            &place::ONE
        };
        self.run(p, place, ctx, 0)
    }
    /// An operand and what is attached to it.
    #[inline(never)]
    pub(crate) unsafe fn unit(&mut self, p: usize, ctx: u32) -> usize {
        self.run(p, &place::UNIT, ctx, UNARY)
    }

    // ------------------------------------------------------------------------------------------ patterns

    /// A name or a pattern: the token behind it, and the pattern.
    #[inline]
    pub(crate) unsafe fn binding(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let k = self.kind(p);
        if likely(k == Ident || is_name(k, ctx)) {
            return (p + 1, with_tag(self.leaf(p), t::BIND));
        }
        match k {
            LBrace => self.object_pattern(p, ctx),
            LBracket => self.array_pattern(p, ctx),
            _ => self.nothing(p),
        }
    }
    /// The same with the value that may follow it.
    #[inline]
    unsafe fn element(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let (q, v) = self.binding(p, ctx);
        if self.kind(q) != Eq { (q, v) } else { self.default(q, v, self.from(p), ctx) }
    }
    /// `= value` at `p` behind the pattern `v`, which starts at `start`.
    unsafe fn default(&mut self, p: usize, v: u64, start: u32, ctx: u32) -> (usize, u64) {
        let (q, value) = self.value(p + 1, ctx | IN);
        let x = self.make(48, start, self.end(q.wrapping_sub(1)), id(p, 2), 0);
        put(&raw const v, x.add(16));
        put(&raw const value, x.add(32));
        (q, entry(x, 0, tag!(BindingPattern::AssignmentPattern)))
    }
    /// `...a` at `p`. It is the last one: no default value can follow, and a comma only where nothing is run, as in `declare function a([...b,])`.
    unsafe fn rest(&mut self, p: usize, closer: u8, ctx: u32) -> (usize, u64) {
        let (mut q, v) = self.binding(p + 1, ctx);
        let x = self.make(32, self.from(p), self.end(q - 1), id(p, 2), 0);
        put(&raw const v, x.add(16));
        q += (ctx & AMBIENT != 0 && self.kind(q) == Comma) as usize;
        if self.kind(q) != closer {
            return self.nothing(q);
        }
        (q, entry(x, 0, v as u8))
    }
    #[inline(never)]
    unsafe fn array_pattern(&mut self, open: usize, ctx: u32) -> (usize, u64) {
        if self.full() {
            return self.nothing(open);
        }
        let x = self.make(48, self.from(open), 0, id(open, 2), 0);
        w64(x, 40, 0);
        let base = self.top;
        let mut p = open + 1;
        loop {
            let k = self.kind(p);
            if k == RBracket {
                break;
            }
            if k == Comma {
                let e = self.make(16, self.from(p), self.end(p), id(p, 2), 0);
                self.push(entry(e, 0, tag!(ArrayPatternElement::Elision)));
                p += 1;
                continue;
            }
            if k == Ellipsis {
                let (q, v) = self.rest(p, RBracket, ctx);
                w64(x, 40, node(v) as u64);
                p = q;
                break;
            }
            let (q, v) = self.element(p, ctx);
            self.push(v);
            p = q;
            if self.kind(p) != Comma {
                break;
            }
            p += 1;
        }
        self.enums(base, x.add(16));
        w32(x, 4, self.end(p));
        (self.close(p, RBracket), entry(x, 0, tag!(BindingPattern::ArrayPattern)))
    }
    #[inline(never)]
    unsafe fn object_pattern(&mut self, open: usize, ctx: u32) -> (usize, u64) {
        let x = self.make(48, self.from(open), 0, id(open, 2), 0);
        w64(x, 40, 0);
        let e = self.names(open, RBrace);
        if likely(e != 0) {
            // `{a, b, c}`: the properties, then the names once more as their keys
            let n = (e - open) / 2;
            let items = self.take((48 + 32) * n);
            let mut key = items.add(48 * n);
            self.vector(x.add(16), items, n);
            for j in 0..n {
                let i = open + 1 + 2 * j;
                // `near` would not do. Nobody may have asked for a value for a while, as in a long `[{a}, {b}, {c}, ..]`, and there can be more names than
                // the lanes have room for.
                let v = if LEAVES { *self.val(i) } else { self.word(i) };
                self.shorthand(items.add(48 * j), key, i, v);
                key = key.add(32);
            }
            w32(x, 4, self.end(e));
            return (e + 1, entry(x, 0, tag!(BindingPattern::ObjectPattern)));
        }
        if self.full() {
            return self.nothing(open);
        }
        let base = self.top;
        let mut p = open + 1;
        loop {
            let k = self.kind(p);
            if k == RBrace {
                break;
            }
            if k == Ellipsis {
                let (q, v) = self.rest(p, RBrace, ctx);
                if v as u8 != t::BIND {
                    return (self.fail(p + 1), v);
                }
                w64(x, 40, node(v) as u64);
                p = q;
                break;
            }
            let m = self.aside(6);
            let first = p;
            if self.kind(p + 1) != Colon && k != LBracket {
                if k != Ident && !is_name(k, ctx) {
                    return self.nothing(p);
                }
                let v = self.leaf(p);
                let key = self.take(32);
                self.shorthand(m, key, p, v);
                p += 1;
                if self.kind(p) == Eq {
                    let (q, v) = self.default(p, with_tag(v, t::BIND), self.from(first), ctx);
                    put(&raw const v, m.add(32));
                    w32(m, 4, self.end(q - 1));
                    p = q;
                }
            } else {
                let (q, key) = self.key(p, ctx);
                if self.kind(q) != Colon {
                    return self.nothing(q);
                }
                let (e, v) = self.element(q + 1, ctx);
                w64(m, 0, self.from(first) as u64 | (self.end(e - 1) as u64) << 32);
                w64(m, 8, id(q, 2) as u64);
                put(&raw const key, m.add(16));
                put(&raw const v, m.add(32));
                p = e;
            }
            if self.kind(p) != Comma {
                break;
            }
            p += 1;
        }
        self.nodes(base, 6, x.add(16));
        w32(x, 4, self.end(p));
        (self.close(p, RBrace), entry(x, 0, tag!(BindingPattern::ObjectPattern)))
    }
    /// `a` in a pattern: the property at `m`, whose key is a copy of the name at `key`.
    #[inline(always)]
    unsafe fn shorthand(&self, m: *mut u8, key: *mut u8, i: usize, v: u64) {
        copy32(node(v), key);
        w64(key, 8, id(i, 1) as u64);
        w64(m, 0, *self.spans.add(i));
        w64(m, 8, id(i, 2) as u64 | 1 << 32);
        put_as(entry(key, 0, 0), m.add(16), t::KEY);
        put_as(v, m.add(32), t::BIND);
    }
    /// The name of a property at `p`: a word, a literal or an expression in brackets.
    #[inline]
    pub(crate) unsafe fn key(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let k = self.kind(p);
        if k == LBracket {
            if !LEAVES {
                let (q, v) = self.value(p + 1, ctx | IN);
                return (self.close(q, RBracket), v);
            }
            let q = self.computed_key(p, ctx);
            return (q, *self.val(q.wrapping_sub(1)));
        }
        if IS[k as usize] & KEYED == 0 {
            return self.nothing(p);
        }
        if !LEAVES {
            let v = if IS[k as usize] & NAMED != 0 { self.word(p) } else { self.literal(p) };
            return (p + 1, with_tag(v, KEY[v as u8 as usize]));
        }
        let v = *self.val(p);
        let tag = KEY[v as u8 as usize];
        if likely(tag != 0) { (p + 1, with_tag(v, tag)) } else { (p + 1, with_tag(self.keyword(p), t::KEY)) }
    }
    /// `[ expression ]` as a key; its value lies at the bracket that closes it.
    pub(crate) unsafe fn computed_key(&mut self, p: usize, ctx: u32) -> usize {
        let q = self.one(p + 1, ctx | IN);
        if self.kind(q) != RBracket {
            return self.fail(q);
        }
        let v = *self.val(q - 1);
        self.set(q, v);
        q + 1
    }

    // ------------------------------------------------------------------------------------------ parameters

    /// The parameters from the parenthesis at `open` on, whatever they look like, into the node at `f`. What `this` is comes into `Core::this`.
    #[inline(never)]
    pub(crate) unsafe fn parameters(&mut self, f: *mut u8, open: usize, kind: u32, ctx: u32) -> usize {
        w64(f, 0, self.from(open) as u64);
        w64(f, 8, id(open, 2) as u64 | (kind as u64) << 32);
        w64(f, 40, 0);
        let base = self.top;
        let mut p = open + 1;
        let mut this = 0;
        loop {
            let k = self.kind(p);
            if k == RParen {
                break;
            }
            let first = p;
            let x = self.aside(9);
            let mut decorators = Listed::default();
            let mut modifiers = NO_ACCESS << 8;
            if unlikely(k != Ident && self.ts) {
                if k == KwThis && p == open + 1 && kind != FormalParameterKind::ArrowFormalParameters as u32 {
                    self.top = base;
                    (p, this) = self.this_parameter(p, ctx);
                    if self.kind(p) != Comma {
                        break;
                    }
                    p += 1;
                    continue;
                }
                (p, decorators, modifiers) = self.parameter_modifiers(p, ctx);
            }
            if self.kind(p) == Ellipsis {
                self.top = base.add((x.cast::<u64>().offset_from_unsigned(base)) - 1);
                p = self.rest_parameter(f, first, p, decorators, ctx);
                break;
            }
            let (mut q, mut v) = self.binding(p, ctx);
            let mut annotation = 0;
            let mut value = 0;
            let mut optional = 0;
            if self.ts {
                optional = (self.kind(q) == Question) as u64;
                q += optional as usize;
                if self.kind(q) == Colon {
                    (q, annotation) = self.annotation(q, ctx);
                }
            }
            if self.kind(q) == Eq {
                if optional != 0 && annotation == 0 {
                    return self.fail(q);
                }
                let v;
                (q, v) = self.value(q + 1, ctx | IN);
                let e = self.take(16);
                put(&raw const v, e);
                value = e as u64;
            }
            w64(x, 0, self.from(first) as u64 | (self.end(q - 1) as u64) << 32);
            w64(x, 8, id(first, 3) as u64 | (optional | modifiers) << 32);
            self.vector(x.add(16), decorators.items, decorators.n);
            put(&raw mut v, x.add(40));
            w64(x, 56, annotation);
            w64(x, 64, value);
            p = q;
            if self.kind(p) != Comma {
                break;
            }
            p += 1;
        }
        self.nodes(base, 9, f.add(16));
        w32(f, 4, self.end(p));
        // Not before the end: there can be functions in the parameters.
        self.this = this;
        self.close(p, RParen)
    }
    /// `...a: T`, the last one. `first` is its first token.
    unsafe fn rest_parameter(&mut self, f: *mut u8, first: usize, p: usize, decorators: Listed, ctx: u32) -> usize {
        let x = self.make(80, self.from(first), 0, id(p, 3), 0);
        let (mut q, v) = self.binding(p + 1, ctx);
        w64(x, 40, self.from(p) as u64 | (self.end(q - 1) as u64) << 32);
        w64(x, 48, id(p, 2) as u64);
        put(&raw const v, x.add(56));
        let mut annotation = 0;
        if self.ts && self.kind(q) == Colon {
            (q, annotation) = self.annotation(q, ctx);
        }
        self.vector(x.add(16), decorators.items, decorators.n);
        w64(x, 72, annotation);
        w32(x, 4, self.end(q - 1));
        w64(f, 40, x as u64);
        // In a declaration file a comma may follow.
        if self.kind(q) == Comma && ctx & AMBIENT != 0 {
            q += 1;
        }
        if self.kind(q) != RParen { self.fail(q) } else { q }
    }
    /// `(a) catch`: the pattern of `catch (` with the parenthesis at `i`, into the clause's place for it.
    pub(crate) unsafe fn catch_head(&mut self, to: *mut u8, i: usize, ctx: u32) -> usize {
        let (mut q, v) = self.binding(i + 1, ctx);
        let mut annotation = 0;
        if self.ts && self.kind(q) == Colon {
            (q, annotation) = self.annotation(q, ctx);
        }
        w64(to, 0, self.from(i + 1) as u64 | (self.end(q - 1) as u64) << 32);
        w64(to, 8, id(i + 1, 3) as u64);
        put(&raw const v, to.add(16));
        w64(to, 32, annotation);
        self.close(q, RParen)
    }

    // ------------------------------------------------------------------------------------------ arrow functions

    /// Parameters of an arrow function that are not plain names, from the parenthesis at `p` on, and its return type. Gives the token `=>`, in front of
    /// which the value is.
    #[inline(never)]
    pub(crate) unsafe fn arrow_head(&mut self, p: usize, ctx: u32) -> usize {
        self.arrow_parameters(p, p, 0, false, arrow_ctx(ctx, false))
    }
    /// The function starts with token `first` and has the type parameters `types`; `inside`: the words that are no names in there.
    pub(crate) unsafe fn arrow_parameters(&mut self, first: usize, open: usize, types: u64, is_async: bool, inside: u32) -> usize {
        let f = self.take(48);
        let mut q = self.parameters(f, open, FormalParameterKind::ArrowFormalParameters as u32, inside | ANY | IN);
        let mut returns = 0;
        if self.ts && self.kind(q) == Colon {
            (q, returns) = self.returned(q, inside | ANY | IN);
        }
        if self.kind(q) != Arrow {
            return self.fail(q);
        }
        self.set(q - 1, entry(f, 0, t::PARAMS));
        // Not before the end: there can be arrow functions in the parameters.
        self.arrow_start = self.from(first);
        self.arrow_types = types;
        self.arrow_returns = returns;
        self.arrow_async = is_async;
        q
    }
    /// `async (` with the parenthesis at `open`: the token `=>` of the function if it is one, and 0 for a call.
    #[inline(never)]
    pub(crate) unsafe fn async_params(&mut self, open: usize, ctx: u32) -> usize {
        let e = self.closing(open);
        if e == 0 {
            return 0;
        }
        if self.ts && self.kind(e + 1) == Colon {
            return self.async_with_type(open, e, ctx);
        }
        if self.kind(e + 1) != Arrow {
            return 0;
        }
        self.arrow_parameters(open - 1, open, 0, true, arrow_ctx(ctx, true))
    }

    // ------------------------------------------------------------------------------------------ targets

    /// The value in front of `p` as something to assign to, for the operator at `p`.
    #[inline(never)]
    pub(crate) unsafe fn assign_target(&mut self, p: usize, _ctx: u32) -> usize {
        let v = *self.val(p - 1);
        let x = if matches!(v as u8, t::ARRAY | t::OBJECT) && matches!(self.kind(p), Eq | KwOf | KwIn) { self.target(v) } else { self.simple(v) };
        if x == 0 {
            return self.fail(p);
        }
        self.set(p - 1, x);
        p
    }
    #[inline(never)]
    pub(crate) unsafe fn simple_target(&mut self, p: usize, _ctx: u32) -> usize {
        let v = *self.val(p - 1);
        let x = self.simple(v);
        if x == 0 {
            return self.fail(p);
        }
        self.set(p - 1, x);
        p
    }
    /// An expression as a target that is no pattern, or 0.
    unsafe fn simple(&mut self, mut v: u64) -> u64 {
        // Parentheses around a target are not part of the tree.
        while v as u8 == t::PAREN {
            v = read(node(v).add(16));
        }
        match v as u8 {
            t::IDENT => with_tag(v, t::TO_IDENT),
            t::COMPUTED | t::STATIC | t::PRIVATE => v & !0xFF00,
            x if self.ts => {
                let tag = match x {
                    TS_AS => tag!(AssignmentTarget::TSAsExpression),
                    TS_SATISFIES => tag!(AssignmentTarget::TSSatisfiesExpression),
                    TS_NONNULL => tag!(AssignmentTarget::TSNonNullExpression),
                    TS_ASSERTION => tag!(AssignmentTarget::TSTypeAssertion),
                    _ => return 0,
                };
                let mut inner = v;
                loop {
                    inner = match inner as u8 {
                        t::PAREN | TS_AS | TS_SATISFIES | TS_NONNULL | TS_INSTANTIATION => read(node(inner).add(16)),
                        TS_ASSERTION => read(node(inner).add(32)),
                        _ => break,
                    };
                }
                if matches!(inner as u8, t::IDENT | t::COMPUTED | t::STATIC | t::PRIVATE) { with_tag(v, tag) } else { 0 }
            }
            _ => 0,
        }
    }
    /// An expression as a target or a pattern, or 0.
    unsafe fn target(&mut self, v: u64) -> u64 {
        match v as u8 {
            t::IDENT => with_tag(v, t::TO_IDENT),
            t::ARRAY => self.array_target(node(v)),
            t::OBJECT => self.object_target(node(v)),
            _ => self.simple(v),
        }
    }
    /// The same for an element, which may have a value: `a = 1` is an assignment until now.
    #[inline]
    unsafe fn element_target(&mut self, v: u64) -> u64 {
        if v as u8 == t::ASSIGN {
            // Both nodes have the target at the same place, which was made one when its `=` came.
            if *node(v).add(12) != AssignmentOperator::Assign as u8 {
                return 0;
            }
            return with_tag(v, tag!(AssignmentTargetMaybeDefault::AssignmentTargetWithDefault));
        }
        self.target(v)
    }
    /// The comma in front of the closer of a list whose node ends at `end` of the text.
    unsafe fn ends_with_comma(&self, end: u32) -> bool {
        let spans = std::slice::from_raw_parts(self.spans, self.n);
        let i = spans.partition_point(|&s| (s >> 32) as u32 <= end);
        i >= 2 && self.kind(i - 2) == Comma
    }
    /// The last element of a list at `list` if it is a spread one, as what takes the rest. 1 if there is none, 0 if it is wrong.
    unsafe fn rest_target(&mut self, list: *mut u8, literal: *mut u8, tag: u8) -> u64 {
        let n = *list.add(8).cast::<u32>() as usize;
        if n == 0 {
            return 1;
        }
        let last = (*list.cast::<*mut u8>()).add(16 * (n - 1));
        if *last != tag {
            return 1;
        }
        let x = node(read(last));
        let v = self.target(read(x.add(16)));
        if v == 0 || tag == t::OBJECT_SPREAD && matches!(v as u8, TO_ARRAY | TO_OBJECT) || self.ends_with_comma(*literal.add(4).cast::<u32>()) {
            return 0;
        }
        put(&raw const v, x.add(16));
        w32(list, 8, n as u32 - 1);
        x as u64
    }
    /// Lists keep their place, since elements of literals and patterns have the same size.
    unsafe fn array_target(&mut self, from: *mut u8) -> u64 {
        if self.full() {
            return 0;
        }
        let x = self.take(48);
        copy32(from, x);
        w64(x, 32, *from.add(32).cast::<u64>());
        w64(x, 40, 0);
        match self.rest_target(x.add(16), from, t::SPREAD) {
            0 => return 0,
            1 => {}
            rest => w64(x, 40, rest),
        }
        let (items, n) = (*x.add(16).cast::<*mut u8>(), *x.add(24).cast::<u32>() as usize);
        for i in 0..n {
            let at = items.add(16 * i);
            let v = read(at);
            if v as u8 == tag!(ArrayExpressionElement::Elision) {
                continue;
            }
            let v = self.element_target(v);
            if v == 0 {
                return 0;
            }
            put(&raw const v, at);
        }
        entry(x, 0, TO_ARRAY)
    }
    unsafe fn object_target(&mut self, from: *mut u8) -> u64 {
        if self.full() {
            return 0;
        }
        let x = self.take(48);
        copy32(from, x);
        w64(x, 32, *from.add(32).cast::<u64>());
        w64(x, 40, 0);
        match self.rest_target(x.add(16), from, t::OBJECT_SPREAD) {
            0 => return 0,
            1 => {}
            rest => w64(x, 40, rest),
        }
        let (items, n) = (*x.add(16).cast::<*mut u8>(), *x.add(24).cast::<u32>() as usize);
        for i in 0..n {
            let at = items.add(16 * i);
            let v = read(at);
            if v as u8 != t::PROPERTY {
                return 0;
            }
            let m = node(v);
            let value = read(m.add(32));
            if *m.add(12) != 0 {
                // `a` or `a = 1`
                let y = self.take(64);
                w64(y, 0, *m.cast::<u64>());
                w64(y, 8, *m.add(8).cast::<u32>() as u64);
                if value as u8 == t::ASSIGN {
                    self.covers -= 1;
                    copy32(node(read(node(value).add(16))), y.add(16));
                    let init = read(node(value).add(32));
                    put(&raw const init, y.add(48));
                } else {
                    copy32(node(value), y.add(16));
                    w64(y, 48, NONE_EXPRESSION as u64);
                }
                put_as(entry(y, 0, 0), at, tag!(AssignmentTargetProperty::AssignmentTargetPropertyIdentifier));
            } else {
                // The node for `a: b` looks the same.
                let v = self.element_target(value);
                if v == 0 {
                    return 0;
                }
                put(&raw const v, m.add(32));
                put_as(entry(m, 0, 0), at, tag!(AssignmentTargetProperty::AssignmentTargetPropertyProperty));
            }
        }
        entry(x, 0, TO_OBJECT)
    }

    // ------------------------------------------------------------------------------------------ expressions

    /// Operands that begin with a token no step takes care of. `free` tells that no operator is waiting for it.
    #[inline(never)]
    pub(crate) unsafe fn primary(&mut self, p: usize, _free: bool, ctx: u32) -> usize {
        let k = self.kind(p);
        match k {
            KwNew if self.kind(p + 1) == Dot && self.is_word(p + 2, b"target") => {
                let x = self.make(16, self.from(p), self.end(p + 2), id(p, 2), 0);
                self.set(p + 2, entry(x, 0, tag!(Expression::NewTarget)));
                p + 3
            }
            // `import.defer(a)`
            KwImport if self.kind(p + 1) == Dot && self.kind(p + 3) == LParen => {
                let phase = if self.is_word(p + 2, b"defer") {
                    ImportPhase::Defer
                } else if self.is_word(p + 2, b"source") {
                    ImportPhase::Source
                } else {
                    return self.fail(p + 2);
                };
                self.import_call(p, p + 3, phase as u32, ctx)
            }
            // In TypeScript its class is none of an operand, since it is no type.
            RegExp => p + 1,
            At => self.decorated_class(p, ctx),
            _ => self.fail(p),
        }
    }
    unsafe fn import_call(&mut self, p: usize, open: usize, phase: u32, ctx: u32) -> usize {
        let x = self.make(48, self.from(p), 0, id(p, 2), phase);
        let mut q = self.one(open + 1, ctx | IN);
        put(self.val(q - 1), x.add(16));
        w64(x, 32, NONE_EXPRESSION as u64);
        if self.kind(q) == Comma && self.kind(q + 1) != RParen {
            q = self.one(q + 1, ctx | IN);
            put(self.val(q - 1), x.add(32));
        }
        q += (self.kind(q) == Comma) as usize;
        w32(x, 4, self.end(q));
        self.set(q, entry(x, 0, tag!(Expression::ImportExpression)));
        self.close(q, RParen)
    }
    /// The comments in front of token `i` say something about the call, `new` or function that the operand `v` is. `alone`: it is a whole expression.
    pub(crate) unsafe fn pure(&mut self, i: usize, mut v: u64, alone: bool) {
        if alone
            && v as u8 == t::FUNCTION
            && let Some(range) = (*self.marks).no_side_effects(i)
        {
            self.pure_function(v, range);
        }
        let Some(range) = (*self.marks).pure(i) else { return };
        // Parentheses and types around it do not count, and a member is looked into.
        loop {
            let x = node(v);
            v = match v as u8 {
                t::CALL => {
                    *x.add(PURE_ as usize) = 1;
                    break;
                }
                t::NEW => {
                    *x.add(12) = 1;
                    break;
                }
                t::COMPUTED | t::STATIC | t::PRIVATE | t::PAREN | TS_AS | TS_SATISFIES | TS_NONNULL | TS_INSTANTIATION => read(x.add(16)),
                TS_ASSERTION => read(x.add(32)),
                t::CHAIN => {
                    let inner = read(x.add(16));
                    match inner as u8 {
                        t::CHAIN_CALL => with_tag(inner, t::CALL),
                        t::CHAIN_NONNULL => read(node(inner).add(16)),
                        _ => inner,
                    }
                }
                _ => return,
            };
        }
        self.applied(range, CommentContent::Pure);
    }
    /// The same for the comments `/* @__PURE__ */` in front of type assertions, of which `t` is the last one on the stack: all of them have the operand `v`.
    pub(crate) unsafe fn pure_assertions(&mut self, mut t: *const u64, v: u64) {
        while *t as u16 == TS_ASSERTION as u16 | (UNARY as u16) << 8 {
            self.pure(self.token(node(*t)), v, false);
            t = t.sub(1);
        }
    }
    /// Whether somebody has to do that behind the operand that starts at token `i`. If there is a comment in front of that as well, it is done anyway.
    #[cold]
    #[inline(never)]
    pub(crate) unsafe fn has_pure_assertion(&self, mut t: *const u64, i: usize) -> bool {
        let marks = &*self.marks;
        if self.is_prefix(i) || marks.pure(i).is_some() || marks.no_side_effects(i).is_some() {
            return false;
        }
        while *t as u16 == TS_ASSERTION as u16 | (UNARY as u16) << 8 {
            if marks.pure(self.token(node(*t))).is_some() {
                return true;
            }
            t = t.sub(1);
        }
        false
    }
    unsafe fn applied(&mut self, range: (u32, u32), content: CommentContent) {
        if (*self.comments.add(range.1 as usize - 1)).content != content {
            (*self.applied).push((range, content));
        }
        ast_common::comments::applied(std::slice::from_raw_parts_mut(self.comments, self.comment_count), range, content);
    }
    /// What an attempt has found out about comments is forgotten with it.
    #[cold]
    #[inline(never)]
    pub(crate) unsafe fn take_back(&mut self, count: usize) {
        while (*self.applied).len() > count {
            let Some(((from, to), content)) = (*self.applied).pop() else { return };
            let before = if content == CommentContent::Pure { CommentContent::PureNotApplied } else { CommentContent::NoSideEffectsNotApplied };
            for i in from..to {
                let c = &mut *self.comments.add(i as usize);
                if c.content == content {
                    c.content = before;
                }
            }
        }
    }
    /// The function that `v` is, which has comments `/* @__NO_SIDE_EFFECTS__ */`. Nothing else can have them.
    unsafe fn pure_function(&mut self, v: u64, range: (u32, u32)) {
        match v as u8 {
            t::FUNCTION => w8(node(v), 92, 1),
            t::ARROW => w8(node(v), 57, 1),
            _ => return,
        }
        self.applied(range, CommentContent::NoSideEffects);
    }
    /// The same for the arrow function at `a`, whose text starts at `start`.
    pub(crate) unsafe fn pure_arrow(&mut self, a: *mut u8, start: u32) {
        let spans = self.spans;
        let list = &(*self.marks).list;
        if let Ok(m) = list.binary_search_by_key(&start, |m| *spans.add(m.token as usize) as u32)
            && let Some(range) = (*self.marks).no_side_effects(list[m].token as usize)
        {
            self.pure_function(entry(a, 0, t::ARROW), range);
        }
    }
    /// The same for the function `v` in the parentheses `group`.
    pub(crate) unsafe fn pure_in_group(&mut self, group: *mut u8, v: u64) {
        if let Some(range) = (*self.marks).no_side_effects(self.token(group)) {
            self.pure_function(v, range);
        }
    }
    /// The same for the statement `v`, which starts with token `i`.
    pub(crate) unsafe fn pure_statement(&mut self, i: usize, v: u64) {
        let Some(range) = (*self.marks).no_side_effects(i) else { return };
        let mut v = v;
        if v as u8 == tag!(Statement::ExportDefaultDeclaration) {
            v = read(node(v).add(16));
            if v as u8 == tag!(ExportDefaultDeclarationKind::FunctionDeclaration) {
                v = with_tag(v, t::FUNCTION);
            }
            return self.pure_function(v, range);
        }
        if v as u8 == tag!(Statement::ExportDeclaration) {
            v = read(node(v).add(16));
        }
        if v as u8 == t::S_FUNCTION {
            self.pure_function(with_tag(v, t::FUNCTION), range);
        } else if v as u8 == t::S_VAR && *node(v).add(12) == VariableDeclarationKind::Const as u8 {
            let first = *node(v).add(16).cast::<*mut u8>();
            self.pure_function(read(first.add(40)), range);
        }
    }
    /// Whether the operand at token `i` starts with an operator, which a comment in front of it does not look behind.
    pub(crate) unsafe fn is_prefix(&self, i: usize) -> bool {
        let k = self.kind(i);
        matches!(self.class_of(i), c::UNOP | c::ADD | c::BANG | c::INCDEC | c::LT | c::SPREAD | c::JSX)
            || k == KwYield && self.ctx & YIELD_CTX != 0
            || is_private(k)
            || k == KwAwait && self.ctx & AWAIT_CTX != 0
    }
    /// The token behind the simple operand that starts at `p`.
    pub(crate) unsafe fn operand_end(&self, mut p: usize) -> usize {
        while self.kind(p + 1) == Dot && self.is(p + 2, DOTTED) {
            p += 2;
        }
        p + 1
    }

    // ------------------------------------------------------------------------------------------ statements

    /// The leaves behind token `open` get their own values back, so that they can be read again.
    pub(crate) unsafe fn restore(&mut self, open: usize) {
        let mut at = self.lost;
        while *at.sub(2) as usize > open {
            at = at.sub(2);
            self.value_again(*at as usize, *at.add(1));
        }
        self.lost = at;
        // It starts an operand, so there is no value in front of it.
        self.back_to(open, entry(self.bump.sub(NOWHERE), 0, 0));
    }

    /// The statements like `"use strict"` in front of all others, from the entry behind `t` on, as a vector at `to`: the entry in front of the first other one.
    #[inline(never)]
    pub(crate) unsafe fn directives(&mut self, t: *mut u64, top: *mut u64, to: *mut u8) -> *mut u64 {
        let mut last = t;
        // Not in parentheses
        while last < top && *last.add(1) as u8 == t::S_EXPR && *node(*last.add(1)).add(16) == t::STRING {
            last = last.add(1);
        }
        let n = last.offset_from_unsigned(t);
        let items = self.take(80 * n);
        for i in 0..n {
            let x = node(*t.add(1 + i));
            let string = node(read(x.add(16)));
            let d = items.add(80 * i);
            w64(d, 0, *x.cast::<u64>());
            w64(d, 8, *x.add(8).cast::<u32>() as u64);
            copy32(string, d.add(16));
            copy32(string.add(16), d.add(32));
            // What is between the quotes, as it was written
            let span = *string.cast::<u64>();
            let (from, end) = (span as u32 as usize + 1, (span >> 32) as usize - 1);
            w64(d, 64, self.src.add(from) as u64);
            w64(d, 72, (end - from) as u64);
        }
        self.vector(to, items, n);
        last
    }

    /// The name or pattern of a declaration at `i`, for the node at `d`, if it is more than a plain name.
    #[inline(never)]
    pub(crate) unsafe fn declarator_name(&mut self, d: *mut u8, i: usize, ctx: u32) -> usize {
        let (mut q, v) = self.binding(i, ctx);
        put(&raw const v, d.add(16));
        if self.ts {
            if self.kind(q) == Bang && self.kind(q + 1) == Colon && q == i + 1 && self.goes_on(q) {
                w8(d, 12, 1);
                q += 1;
            }
            if self.kind(q) == Colon {
                let (e, annotation) = self.annotation(q, ctx);
                w64(d, 32, annotation);
                q = e;
            }
        }
        q
    }
    /// Whether something else than a value can follow what a declaration has in front of token `i`. In a file of declarations even the body of a function
    /// is ambient.
    pub(crate) unsafe fn needs_no_value(&self, in_for: bool, i: usize) -> bool {
        self.ctx & AMBIENT != 0 || self.dts || in_for && matches!(self.kind(i), KwOf | KwIn)
    }
    /// What follows the word `await` at `p` cannot continue an expression that starts with a name. Outside of functions this makes the source a module.
    #[cold]
    #[inline(never)]
    pub(crate) unsafe fn surely_awaits(&self, p: usize) -> bool {
        let k = self.kind(p + 1);
        let clear = match k {
            KwOf | KwIn | KwInstanceof => false,
            Tilde => true,
            Bang => !self.ts,
            Number | BigInt | String | IdentEscaped | Decimal | Float | Binary | Octal | Hex | Ident => true,
            _ => k >= KwBreak && k != Invalid,
        };
        clear && !self.nl(p + 1)
    }
    /// Whether one of the statements of the program, which lie at `from`, belongs into a module.
    pub(crate) unsafe fn has_module(&self, mut from: *const u64) -> bool {
        while from < self.end {
            from = from.add(1);
            let v = *from;
            if v as u8 >= tag!(Statement::ImportDeclaration) || v as u8 == tag!(Statement::TSImportEqualsDeclaration) && *node(v).add(48) == tag!(TSModuleReference::ExternalModuleReference) {
                return true;
            }
        }
        false
    }
    /// `using a = b`, `await using a = b` with the first word at `p`. In `for (using of b)` it is a name.
    #[inline(never)]
    pub(crate) unsafe fn is_using(&self, p: usize) -> bool {
        let q = p + (self.kind(p) == KwAwait) as usize;
        let next = self.kind(q + 1);
        let word = self.kind(q) == KwUsing || !self.ts && self.is_word(q, b"using");
        word && self.is(q + 1, IDENT) && (next != KwOf || q > p || self.kind(q + 2) == Eq) && (q == p || !self.nl(q)) && !self.nl(q + 1)
    }
    /// The declaration that starts so: the token behind it, and the declaration.
    unsafe fn using(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let q = p + (self.kind(p) == KwAwait) as usize;
        let kind = if q == p { VariableDeclarationKind::Using } else { VariableDeclarationKind::AwaitUsing };
        if q != p {
            if ctx & AWAIT_CTX == 0 {
                return self.nothing(p);
            }
            self.found |= if ctx & UNDECIDED != 0 { MODULE } else { 0 };
        }
        let x = self.make(40, self.from(p), 0, id(q, 2), kind as u32);
        let base = self.top;
        let mut q = q + 1;
        loop {
            let first = q;
            let d = self.aside(7);
            let (e, v) = self.binding(q, ctx);
            q = e;
            w64(d, 0, self.from(first) as u64);
            w64(d, 8, id(first, 3) as u64);
            put(&raw const v, d.add(16));
            w64(d, 32, 0);
            if self.ts && self.kind(q) == Colon {
                let (e, annotation) = self.annotation(q, ctx);
                w64(d, 32, annotation);
                q = e;
            }
            w64(d, 40, NONE_EXPRESSION as u64);
            if self.kind(q) == Eq {
                q = self.one(q + 1, ctx);
                put(self.val(q - 1), d.add(40));
            } else if !(ctx & IN == 0 && matches!(self.kind(q), KwOf | KwIn)) && ctx & AMBIENT == 0 {
                return self.nothing(q);
            }
            if v as u8 != t::BIND {
                return self.nothing(first);
            }
            w32(d, 4, self.end(q - 1));
            if self.kind(q) != Comma {
                break;
            }
            q += 1;
        }
        self.nodes(base, 7, x.add(16));
        w32(x, 4, self.end(q - 1));
        (q, entry(x, 0, t::S_VAR))
    }
    /// The first part of `for (using a of b)`, which starts at `i`, for the loop at `e`.
    #[inline(never)]
    pub(crate) unsafe fn for_using(&mut self, e: *mut u8, i: usize, ctx: u32) -> usize {
        let (q, v) = self.using(i, ctx & !IN);
        if self.kind(q) == Semi {
            put_as(v, e.add(16), tag!(ForStatementInit::VariableDeclaration));
            return q;
        }
        let list = node(v).add(16);
        if self.kind(q) != KwOf || *list.add(8).cast::<u32>() != 1 || *(*list.cast::<*mut u8>()).add(40) != NONE_EXPRESSION {
            return self.fail(q);
        }
        put_as(v, e.add(16), tag!(ForStatementLeft::VariableDeclaration));
        q
    }

    /// Statements without steps. `NO`: what stands there is an expression.
    #[inline(never)]
    pub(crate) unsafe fn statement_rare(&mut self, p: usize, ctx: u32) -> usize {
        match self.kind(p) {
            KwUsing | KwAwait | Ident if self.is_using(p) => {
                if ctx & ALONE != 0 {
                    return self.fail(p);
                }
                let (q, v) = self.using(p, ctx | IN);
                let q = self.terminated(q);
                w32(node(v), 4, self.end(q - 1));
                self.set(q - 1, v);
                q
            }
            At => self.decorated(p, ctx),
            KwAwait => NO,
            _ if self.ts => {
                // `await` is a name in there, but not in `export declare abstract class`.
                let declared = *self.top as u16 == W_DECLARE as u16 | (PART as u16) << 8;
                let exported = declared && behind_export(self.top.sub(1));
                let q = self.ts_statement(p, if exported { ctx } else { ctx & !AWAIT_CTX });
                if q != NO && ctx & ALONE != 0 { self.fail(p) } else { q }
            }
            _ => NO,
        }
    }

    // ------------------------------------------------------------------------------------------ imports and exports

    /// A string or, in the places where that is possible, any word: the name of something in a module, as an enum of 56 bytes at `to`. The variants of
    /// `ModuleExportName` hold no boxes: `IdentifierName` is 0, `IdentifierReference` 1 and `StringLiteral` 2.
    #[inline]
    unsafe fn module_name(&mut self, p: usize, to: *mut u8, reference: bool) -> usize {
        let k = self.kind(p);
        if IS[k as usize] & NAMED != 0 {
            w64(to, 0, reference as u64);
            self.word_to(to.add(8), p);
        } else if k == String {
            w64(to, 0, 2);
            self.string(p, to.add(8));
        } else {
            return self.fail(p);
        }
        p + 1
    }
    /// The literal at `p` as a part of another node.
    #[inline(always)]
    pub(crate) unsafe fn string(&mut self, p: usize, to: *mut u8) {
        if !LEAVES {
            return self.write_string(to, p);
        }
        let v = node(*self.val(p));
        copy32(v, to);
        copy32(v.add(16), to.add(16));
    }
    /// `"module" with { type: "json" };` behind `from` or a bare `import`: the string at `x + 40`, the attributes at `$at`.
    unsafe fn source(&mut self, x: *mut u8, literal: usize, attributes: usize, p: usize) -> usize {
        if self.kind(p) != String {
            return self.fail(p);
        }
        self.string(p, x.add(literal));
        w64(x, attributes, 0);
        let mut q = p + 1;
        if (self.kind(q) == KwWith || self.is_word(q, b"assert") && !self.nl(q)) && self.kind(q + 1) == LBrace {
            let (e, with) = self.attributes(q);
            w64(x, attributes, with as u64);
            q = e;
        }
        let q = self.terminated(q);
        w32(x, 4, self.end(q - 1));
        q
    }
    #[inline(never)]
    pub(crate) unsafe fn attributes(&mut self, p: usize) -> (usize, *mut u8) {
        let open = p + 1;
        let keyword = if self.kind(p) == KwWith { WithClauseKeyword::With } else { WithClauseKeyword::Assert };
        let x = self.make(40, self.from(open), 0, id(p, 2), keyword as u32);
        let base = self.top;
        let mut q = open + 1;
        while self.kind(q) != RBrace {
            let a = self.aside(15);
            if !(self.is(q, NAMED) || self.kind(q) == String) || self.kind(q + 1) != Colon || self.kind(q + 2) != String {
                return (self.fail(q), x);
            }
            w64(a, 0, self.from(q) as u64 | (self.end(q + 2) as u64) << 32);
            w64(a, 8, id(q + 1, 2) as u64);
            // The names of the variants are those of `ModuleExportName`, but not their numbers.
            if self.kind(q) == String {
                w64(a, 16, 1);
                self.string(q, a.add(24));
            } else {
                w64(a, 16, 0);
                self.word_to(a.add(24), q);
            }
            self.string(q + 2, a.add(72));
            q += 3;
            if self.kind(q) != Comma {
                break;
            }
            q += 1;
        }
        self.nodes(base, 15, x.add(16));
        w32(x, 4, self.end(q));
        (self.close(q, RBrace), x)
    }
    /// Whether `type` at `p` in a list of names says something about the name behind it.
    unsafe fn type_only_name(&self, p: usize) -> bool {
        match self.kind(p + 1) {
            Comma | RBrace => false,
            KwAs => match self.kind(p + 2) {
                KwAs => !matches!(self.kind(p + 3), Comma | RBrace),
                k => matches!(k, Comma | RBrace),
            },
            _ => true,
        }
    }

    /// These two leave the statement as a value at the last token.
    pub(crate) unsafe fn import_statement(&mut self, p: usize, ctx: u32) -> usize {
        let (q, v) = self.import(p, ctx);
        self.set(q.wrapping_sub(1), v);
        q
    }
    pub(crate) unsafe fn export_statement(&mut self, p: usize, ctx: u32) -> usize {
        let (q, v) = self.export(p, ctx);
        self.set(q.wrapping_sub(1), v);
        q
    }
    #[inline(always)]
    pub(crate) unsafe fn import(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let x = self.make(96, self.from(p), 0, id(p, 2), NO_PHASE as u32);
        let mut q = p + 1;
        if self.ts {
            let next = self.kind(q + 1);
            if self.kind(q) == KwType
                && (next == LBrace || next == Star || self.is(q + 1, IDENT) && (next != KwFrom || matches!(self.kind(q + 2), KwFrom | Eq)))
            {
                w8(x, 13, ImportOrExportKind::Type as u8);
                q += 1;
            }
            if self.is(q, IDENT) && self.kind(q + 1) == Eq {
                return self.import_equals(p, q);
            }
        }
        // `import source a from "m"`, `import defer * as a from "m"`
        let star = self.kind(q + 1) == Star;
        if q == p + 1
            && self.kind(q) == Ident
            && (star || is_name(self.kind(q + 1), ctx))
            && self.is_word(q, if star { b"defer" } else { b"source" })
            && (self.kind(q + 1) != KwFrom || self.kind(q + 2) == KwFrom)
        {
            w8(x, 12, if star { ImportPhase::Defer } else { ImportPhase::Source } as u8);
            q += 1;
            if !star && self.kind(q + 1) != KwFrom {
                return self.nothing(q + 1);
            }
        }
        let base = self.top;
        if self.kind(q) == String {
            w64(x, 16, 0);
            w64(x, 24, 0);
            w64(x, 32, 0);
        } else {
            let k = self.kind(q);
            let mut more = true;
            if is_name(k, ctx) && !(k == KwFrom && self.kind(q + 1) == String) {
                let s = self.make(48, self.from(q), self.end(q), id(q, 2), 0);
                self.leaf_to(s.add(16), q);
                self.push(entry(s, 0, tag!(ImportDeclarationSpecifier::ImportDefaultSpecifier)));
                q += 1;
                more = self.kind(q) == Comma;
                if more && *x.add(13) == ImportOrExportKind::Type as u8 {
                    return self.nothing(q);
                }
                q += more as usize;
            }
            if more {
                match self.kind(q) {
                    Star => {
                        if self.kind(q + 1) != KwAs || !is_name(self.kind(q + 2), ctx) {
                            return self.nothing(q + 1);
                        }
                        let s = self.make(48, self.from(q), self.end(q + 2), id(q, 2), 0);
                        self.leaf_to(s.add(16), q + 2);
                        self.push(entry(s, 0, tag!(ImportDeclarationSpecifier::ImportNamespaceSpecifier)));
                        q += 3;
                    }
                    LBrace => q = self.imported(q, ctx),
                    _ => return self.nothing(q),
                }
            }
            self.enums(base, x.add(16));
            if self.kind(q) != KwFrom {
                return self.nothing(q);
            }
            q += 1;
        }
        (self.source(x, 40, 88, q), entry(x, 0, tag!(Statement::ImportDeclaration)))
    }
    /// The names in the braces of an import, on the stack.
    unsafe fn imported(&mut self, open: usize, ctx: u32) -> usize {
        let mut p = open + 1;
        loop {
            if self.kind(p) == RBrace {
                break;
            }
            let first = p;
            let mut kind = ImportOrExportKind::Value;
            if self.kind(p) == KwType && self.type_only_name(p) {
                kind = ImportOrExportKind::Type;
                p += 1;
            }
            let s = self.make(104, self.from(first), 0, id(first, 2), kind as u32);
            let k = self.kind(p);
            let (next, k2) = (self.kind(p + 1), self.kind(p + 2));
            let q = self.module_name(p, s.add(16), false);
            if next == KwAs && k2 != Comma && k2 != RBrace {
                if !is_name(k2, ctx) {
                    return self.fail(p + 2);
                }
                self.leaf_to(s.add(72), p + 2);
                p += 3;
            } else {
                if !is_name(k, ctx) {
                    return self.fail(p);
                }
                // The same name, but as another node
                copy32(s.add(24), s.add(72));
                w64(s, 80, id(p, 1) as u64);
                p = q;
            }
            w32(s, 4, self.end(p - 1));
            self.push(entry(s, 0, tag!(ImportDeclarationSpecifier::ImportSpecifier)));
            if self.kind(p) != Comma {
                break;
            }
            p += 1;
        }
        self.close(p, RBrace)
    }
    /// Exports that are no declarations and not `export default`.
    #[inline(always)]
    pub(crate) unsafe fn export(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let start = self.from(p);
        let mut q = p + 1;
        let mut kind = ImportOrExportKind::Value;
        if self.ts && self.kind(q) == KwType && matches!(self.kind(q + 1), LBrace | Star) {
            kind = ImportOrExportKind::Type;
            q += 1;
        }
        match self.kind(q) {
            LBrace => {
                let closer = self.matching(q);
                let named = self.kind(closer + 1) != KwFrom || closer == 0;
                let x = self.make(96, start, 0, id(p, 2), kind as u32);
                let e = self.exported(q, x.add(16), named, ctx);
                let (e, tag) = if named {
                    let e = self.terminated(e);
                    w32(x, 4, self.end(e.wrapping_sub(1)));
                    (e, tag!(Statement::ExportNamedDeclaration))
                } else {
                    (self.source(x, 40, 88, e + 1), tag!(Statement::ExportFromDeclaration))
                };
                (e, entry(x, 0, tag))
            }
            Star => {
                let x = self.make(128, start, 0, id(p, 2), kind as u32);
                let mut e = q + 1;
                w64(x, 16, NO_NAME);
                if self.kind(e) == KwAs {
                    e = self.module_name(e + 1, x.add(16), false);
                }
                if self.kind(e) != KwFrom {
                    return self.nothing(e);
                }
                (self.source(x, 72, 120, e + 1), entry(x, 0, tag!(Statement::ExportAllDeclaration)))
            }
            At if LEAVES => {
                let e = self.decorated_export(p, q, ctx);
                (e, *self.val(e.wrapping_sub(1)))
            }
            _ if self.ts => self.ts_export(p, q, ctx),
            _ => self.nothing(q),
        }
    }
    /// The names in the braces of an export as a vector at `to`. `named`: they are variables of this module.
    unsafe fn exported(&mut self, open: usize, to: *mut u8, named: bool, ctx: u32) -> usize {
        let base = self.top;
        let mut p = open + 1;
        loop {
            if self.kind(p) == RBrace {
                break;
            }
            let first = p;
            let mut kind = ImportOrExportKind::Value;
            if self.kind(p) == KwType && self.type_only_name(p) {
                kind = ImportOrExportKind::Type;
                p += 1;
            }
            let s = self.aside(16);
            let k = self.kind(p);
            if named && !is_name(k, ctx) {
                return self.fail(p);
            }
            w64(s, 0, self.from(first) as u64);
            w64(s, 8, id(first, 2) as u64 | (kind as u64) << 32);
            self.module_name(p, s.add(16), named);
            let k2 = self.kind(p + 2);
            if self.kind(p + 1) == KwAs && k2 != Comma && k2 != RBrace {
                p = self.module_name(p + 2, s.add(72), false);
            } else {
                // The same once more, but as another node
                w64(s, 72, if k == String { 2 } else { 0 });
                copy32(s.add(16 + 8), s.add(72 + 8));
                if unlikely(k == String) {
                    copy32(s.add(16 + 24), s.add(72 + 24));
                }
                w32(s, 72 + 8 + 8, id(p, 1));
                p += 1;
            }
            w32(s, 4, self.end(p.wrapping_sub(1)));
            if self.kind(p) != Comma {
                break;
            }
            p += 1;
        }
        self.nodes(base, 16, to);
        self.close(p, RBrace)
    }

    // ------------------------------------------------------------------------------------------ classes

    /// `class A extends b` with `class` at `p`: the node is written up to its body. Gives the brace.
    #[inline(never)]
    pub(crate) unsafe fn class_head(&mut self, p: usize, ctx: u32, decl: bool) -> usize {
        let start = self.from(p);
        self.class_from(p, start, Listed::default(), 0, ctx, decl)
    }
    /// The same with what may stand in front of `class`: decorators, and `flags`, 256 for `abstract` and 65536 for `declare`.
    pub(crate) unsafe fn class_from(&mut self, p: usize, start: u32, decorators: Listed, flags: u32, ctx: u32, decl: bool) -> usize {
        let x = self.make(CLASS_SIZE, start, 0, id(p, 2), 0);
        let mut q = p + 1;
        let k = self.kind(q);
        w64(x, 56, 0);
        if (k == Ident || is_name(k, ctx)) && !(k == KwImplements && self.ts && self.implements_ahead(q)) {
            self.leaf_to(x.add(40), q);
            q += 1;
        } else if decl && self.nameless != p {
            return self.fail(q);
        }
        self.vector(x.add(16), decorators.items, decorators.n);
        w64(x, 72, 0);
        w64(x, 80, NONE_EXPRESSION as u64);
        w64(x, 104, 8);
        w64(x, 112, 0);
        w64(x, 120, self.arena);
        w64(x, 136, if decl { ClassType::ClassDeclaration } else { ClassType::ClassExpression } as u64 | flags as u64);
        if self.ts && self.kind(q) == Lt {
            q = self.type_parameters(x.add(72), q, ctx, CONST_ALLOWED | VARIANCE_ALLOWED);
        }
        if self.kind(q) == KwExtends {
            q = self.extended(x, q + 1, ctx);
        }
        if self.ts && self.kind(q) == KwImplements {
            q = self.heritage(x.add(104), q + 1, ctx);
        }
        q
    }
    /// What a class extends, at `p`, with its type arguments.
    unsafe fn extended(&mut self, x: *mut u8, p: usize, ctx: u32) -> usize {
        if !LEAVES {
            return self.plainly_extended(x, p, ctx);
        }
        let e = self.operand_end(p);
        if likely(self.kind(e) == LBrace && self.class_of(p).wrapping_sub(c::TPL) <= c::NAME - c::TPL) {
            put(self.val(e - 1), x.add(80));
            w64(x, 96, 0);
            return e;
        }
        if self.ts && self.kind(e) == Lt && self.class_of(p).wrapping_sub(c::TPL) <= c::NAME - c::TPL {
            // `extends a<b>`: the arguments belong to the class, unless this is only a part of what it extends.
            let word = *self.val(p - 1);
            let saved = self.save(e);
            let v = *self.val(e - 1);
            let (q, types) = self.type_arguments(e, ctx);
            if self.err == NO && matches!(self.kind(q), LBrace | KwImplements) {
                put(&raw const v, x.add(80));
                w64(x, 96, types);
                return q;
            }
            self.put_back(saved);
            self.back_to(p, word);
        }
        let mut q = self.unit(p, ctx | IN);
        let (v, mut types) = Self::unwrapped(*self.val(q.wrapping_sub(1)));
        if v as u8 == t::UPDATE {
            return self.fail(p);
        }
        if self.ts && self.kind(q) == Lt && types == 0 {
            // In front of `{` they did not look like type arguments.
            (q, types) = self.type_arguments(q, ctx);
        }
        put(&raw const v, x.add(80));
        w64(x, 96, types);
        q
    }
    /// The kind of the method with this key, which is one token, if no word in front of it says more.
    #[inline(always)]
    pub(crate) unsafe fn method_kind(&mut self, i: usize) -> u8 {
        let s = *self.spans.add(i);
        let len = (s >> 32) as u32 - s as u32;
        let maybe = len == 11 || matches!(self.kind(i), String | IdentEscaped);
        if unlikely(maybe) && self.is_constructor(i) { MethodDefinitionKind::Constructor as u8 } else { MethodDefinitionKind::Method as u8 }
    }
    /// Whether token `i` is `constructor`, perhaps with escapes, or a string with this text and nothing between it and the parameters.
    unsafe fn is_constructor(&mut self, i: usize) -> bool {
        let k = self.kind(i);
        if !matches!(k, Ident | IdentEscaped) && (k != String || self.kind(i + 1) != LParen) {
            return false;
        }
        if !LEAVES {
            // An escape is `unusual` when the key is made.
            let text = self.text(i);
            return if k == String { &text[1..text.len() - 1] == b"constructor" } else { text == b"constructor" };
        }
        // The nodes of both have the decoded text at the same place.
        let v = node(*self.val(i));
        let (text, len) = (*v.add(16).cast::<*const u8>(), *v.add(24).cast::<u32>() & 0x7FFF_FFFF);
        std::slice::from_raw_parts(text, len as usize) == b"constructor"
    }
    /// Whether the token behind a word that could be a modifier shows that the word is the name of the member.
    #[inline(always)]
    pub(crate) fn ends_name(k: u8) -> bool {
        matches!(k, LParen | Eq | Semi | RBrace | Comma | Colon | Eof | Question | Bang | Lt | At)
    }
    /// A member of a class from its first token on, up to where steps go on. See `What`.
    #[inline(never)]
    pub(crate) unsafe fn class_member(&mut self, p: usize, ctx: u32) -> usize {
        let start = self.from(p);
        let mut q = p;
        let mut m = Modifiers::default();
        let decorators = self.modifiers(&mut q, &mut m, ctx);
        if self.kind(q) == KwStatic && !m.is_static && self.kind(q + 1) == LBrace && q == p {
            let x = self.make(40, start, 0, id(q, 2), 0);
            self.member = Member { what: What::Static, value: entry(x, 0, tag!(ClassElement::StaticBlock)), ..Member::default() };
            return q + 1;
        }
        let first = q;
        let mut flags = 0;
        let mut inside = 0;
        let mut kind = MethodDefinitionKind::Method;
        // Behind `accessor` JavaScript has only a name.
        let words = self.ts || !m.accessor;
        if words && self.kind(q) == KwAsync && !Self::ends_name(self.kind(q + 1)) && !self.nl(q + 1) {
            flags = 1 << 8;
            inside = AWAIT_CTX;
            q += 1;
        }
        if self.kind(q) == Star {
            flags |= 1;
            inside |= YIELD_CTX;
            q += 1;
        } else if words && self.kind(q) == Ident && q == first && !Self::ends_name(self.kind(q + 1)) && self.kind(q + 1) != Star {
            if self.is_text(q, b"get") {
                kind = MethodDefinitionKind::Get;
                q += 1;
            } else if self.is_text(q, b"set") {
                kind = MethodDefinitionKind::Set;
                q += 1;
            }
        }
        // A field has no modifier of these.
        let plain = q == first;
        let named = q;
        let k = self.kind(q);
        if k == LBracket && self.ts && self.kind(q + 2) == Colon && self.is(q + 1, IDENT) && plain {
            return self.class_index(q, start, &m, ctx);
        }
        let key;
        if is_private(k) {
            key = self.private_key(q);
            q += 1;
        } else {
            (q, key) = self.key(q, ctx);
        }
        let mut optional = 0u64;
        let mut definite = 0u64;
        if self.ts {
            match self.kind(q) {
                Question if kind as u8 <= MethodDefinitionKind::Method as u8 => {
                    optional = 1;
                    q += 1;
                }
                Bang if self.kind(q + 1) == Colon => {
                    definite = 1;
                    q += 1;
                }
                _ => {}
            }
        }
        if self.kind(q) == LParen || self.ts && self.kind(q) == Lt {
            if m.accessor {
                return self.fail(q);
            }
            if plain && !m.is_static && k != LBracket && self.method_kind(named) == MethodDefinitionKind::Constructor as u8 {
                kind = MethodDefinitionKind::Constructor;
            }
            // In a declaration file it has no body.
            let x = self.make(72 + 96 + 48 + if LEAVES { 64 } else { 0 }, start, 0, 0, 0);
            let f = x.add(72);
            let mut types = 0;
            let mut open = q;
            if self.kind(q) == Lt {
                open = self.type_parameters((&raw mut types).cast(), q, ctx, CONST_ALLOWED);
                if self.kind(open) != LParen {
                    return self.fail(open);
                }
            }
            let small = if m.is_abstract { MethodDefinitionType::TSAbstractMethodDefinition } else { MethodDefinitionType::MethodDefinition } as u32
                | (kind as u32) << 8
                | (m.is_static as u32) << 16
                | (m.is_override as u32) << 24;
            w64(x, 8, id(open, 1) as u64 | (small as u64) << 32);
            self.vector(x.add(16), decorators.items, decorators.n);
            put(&raw const key, x.add(40));
            w64(x, 56, f as u64);
            w64(x, 64, optional | m.access << 8);
            w64(f, 0, self.from(open) as u64);
            w64(f, 8, id(open, 3) as u64);
            w64(f, 32, 0);
            w64(f, 48, types);
            w64(f, 56, 0);
            w64(f, 64, f as u64 + 96);
            w64(f, 72, 0);
            w64(f, 80, f as u64 + 96 + 48);
            w64(f, 88, FunctionType::FunctionExpression as u64 | (flags as u64) << 8);
            if types != 0 {
                // The function starts with its type parameters.
                w32(f, 0, self.from(q));
            }
            self.member = Member { what: What::Method, value: entry(x, 0, tag!(ClassElement::MethodDefinition)), function: f, inside };
            return open;
        }
        if !plain {
            return self.fail(q);
        }
        let x = self.make(88, start, 0, id(named, 3), 0);
        self.vector(x.add(16), decorators.items, decorators.n);
        put(&raw const key, x.add(40));
        w64(x, 56, 0);
        w64(x, 64, NONE_EXPRESSION as u64);
        if self.ts && self.kind(q) == Colon {
            let (e, annotation) = self.annotation(q, if m.is_declare { ctx | AMBIENT } else { ctx });
            w64(x, 56, annotation);
            q = e;
        }
        let element;
        if m.accessor {
            element = tag!(ClassElement::AccessorProperty);
            let small = if m.is_abstract { AccessorPropertyType::TSAbstractAccessorProperty } else { AccessorPropertyType::AccessorProperty } as u32
                | (m.is_static as u32) << 8
                | (m.is_override as u32) << 16
                | (definite as u32) << 24;
            w32(x, 12, small);
            w64(x, 80, m.access);
            if optional != 0 {
                return self.fail(q);
            }
        } else {
            element = tag!(ClassElement::PropertyDefinition);
            let small = if m.is_abstract { PropertyDefinitionType::TSAbstractPropertyDefinition } else { PropertyDefinitionType::PropertyDefinition } as u32
                | (m.is_static as u32) << 8
                | (m.is_declare as u32) << 16
                | (m.is_override as u32) << 24;
            w32(x, 12, small);
            w64(x, 80, optional | definite << 8 | (m.is_readonly as u64) << 16 | m.access << 24);
        }
        if self.kind(q) == Eq {
            self.member = Member { what: What::Value, value: entry(x, 0, if m.accessor { t::ACCESSOR } else { t::FIELD }), ..Member::default() };
            return q;
        }
        let q = self.terminated(q);
        w32(x, 4, self.end(q.wrapping_sub(1)));
        self.member = Member { what: What::Done, value: entry(x, 0, element), ..Member::default() };
        q
    }
    /// The words in front of a member that say something about it, and its decorators.
    #[inline(always)]
    unsafe fn modifiers(&mut self, q: &mut usize, m: &mut Modifiers, ctx: u32) -> Listed {
        let mut decorators = Listed::default();
        loop {
            if !self.ts && m.accessor {
                // In JavaScript this is the last word.
                return decorators;
            }
            let k = self.kind(*q);
            if k == At {
                let base = self.top;
                // All of them together: they can stand between the words too.
                *q = self.decorators(*q, ctx);
                decorators = self.listed(decorators, base);
                continue;
            }
            let next = self.kind(*q + 1);
            if !(k == KwStatic || k == KwAccessor || self.ts && (KwAbstract..=KwUnknown).contains(&k) || !self.ts && k == Ident && self.is_word(*q, b"accessor"))
                || Self::ends_name(next)
            {
                return decorators;
            }
            if k == KwStatic {
                if m.is_static || next == LBrace {
                    return decorators;
                }
                m.is_static = true;
                *q += 1;
                continue;
            }
            if self.nl(*q + 1) {
                return decorators;
            }
            match k {
                KwPublic => m.access = TSAccessibility::Public as u64,
                KwPrivate => m.access = TSAccessibility::Private as u64,
                KwProtected => m.access = TSAccessibility::Protected as u64,
                KwAbstract => m.is_abstract = true,
                KwOverride => m.is_override = true,
                KwReadonly => m.is_readonly = true,
                KwDeclare => m.is_declare = true,
                KwAccessor | Ident => m.accessor = true,
                _ => return decorators,
            }
            *q += 1;
        }
    }

    // ------------------------------------------------------------------------------------------ decorators

    /// Decorators from `p` on, on the stack.
    pub(crate) unsafe fn decorators(&mut self, mut p: usize, ctx: u32) -> usize {
        if !LEAVES {
            return self.unusual(p).0;
        }
        while self.kind(p) == At {
            let q = self.decorator_operand(p + 1, ctx);
            let x = self.make(32, self.from(p), self.end(q.wrapping_sub(1)), id(p, 2), 0);
            put(self.val(q.wrapping_sub(1)), x.add(16));
            let to = self.aside(4);
            copy32(x, to);
            p = q;
        }
        p
    }
    /// The nodes on the stack above `base` behind those that `list` has.
    pub(crate) unsafe fn listed(&mut self, list: Listed, base: *mut u64) -> Listed {
        let more = self.top.offset_from_unsigned(base) / 4;
        let items = self.take(32 * (list.n + more));
        std::ptr::copy_nonoverlapping(list.items, items, 32 * list.n);
        std::ptr::copy_nonoverlapping(base.add(1).cast::<u8>(), items.add(32 * list.n), 32 * more);
        self.top = base;
        Listed { items, n: list.n + more }
    }
    /// `a.b(c)` or `(a)` behind `@`.
    unsafe fn decorator_operand(&mut self, p: usize, ctx: u32) -> usize {
        if self.kind(p) != LParen && !self.is(p, IDENT) {
            return self.fail(p);
        }
        // `@a [b]` is a decorator and a computed name.
        self.run(p, &place::DECORATOR, ctx | IN, UNARY)
    }
    /// `@a class {}` as an expression or behind `new`.
    unsafe fn decorated_class(&mut self, p: usize, ctx: u32) -> usize {
        let base = self.top;
        let q = self.decorators(p, ctx);
        let decorators = self.listed(Listed::default(), base);
        if self.kind(q) != KwClass {
            return self.fail(q);
        }
        self.whole_class(q, self.from(p), decorators, 0, ctx, false)
    }
    /// All of a class, for functions.
    pub(crate) unsafe fn whole_class(&mut self, p: usize, start: u32, decorators: Listed, flags: u32, ctx: u32, decl: bool) -> usize {
        // What that takes first
        let x = self.bump.sub(CLASS_SIZE);
        let open = self.class_from(p, start, decorators, flags, ctx, decl);
        if self.err != NO {
            return self.n;
        }
        if self.kind(open) != LBrace {
            return self.fail(open);
        }
        // To the steps it is an expression, whose end they give back.
        self.set(open, entry(x, 0, t::CLASS));
        let q = self.run_class(open, ctx);
        if decl && self.err == NO {
            self.set(q - 1, entry(x, 0, t::S_CLASS));
        }
        q
    }
    /// A statement that starts with a decorator.
    unsafe fn decorated(&mut self, p: usize, ctx: u32) -> usize {
        let base = self.top;
        let q = self.decorators(p, ctx);
        let decorators = self.listed(Listed::default(), base);
        if ctx & ALONE != 0 {
            return self.fail(p);
        }
        let start = self.from(p);
        if self.kind(q) == KwExport {
            // The export starts behind the decorators, and so does the class in it.
            if ctx & OUTER == 0 {
                return self.fail(q);
            }
            let default = self.kind(q + 1) == KwDefault;
            let first = q + 1 + default as usize;
            return self.exported_class(q, first, default, decorators, self.from(first), ctx);
        }
        self.class_statement(q, start, decorators, ctx)
    }
    /// `export @a class`, with the decorator at `q`.
    unsafe fn decorated_export(&mut self, p: usize, q: usize, ctx: u32) -> usize {
        self.exported_class(p, q, false, Listed::default(), self.from(q), ctx)
    }
    /// `export default` with a decorator or a word of TypeScript behind it.
    #[inline(never)]
    pub(crate) unsafe fn export_default(&mut self, p: usize, ctx: u32) -> usize {
        if self.kind(p + 2) == KwInterface {
            let (q, v) = self.ts_export_default(p, ctx);
            self.set(q.wrapping_sub(1), v);
            return q;
        }
        self.exported_class(p, p + 2, true, Listed::default(), self.from(p + 2), ctx)
    }
    /// What stands behind `export` or `export default` at `p` is a class with decorators, which may be in front of all that.
    pub(crate) unsafe fn exported_class(&mut self, p: usize, first: usize, default: bool, mut decorators: Listed, mut start: u32, ctx: u32) -> usize {
        let base = self.top;
        let mut q = first;
        if self.kind(q) == At {
            if decorators.n != 0 {
                return self.fail(q);
            }
            start = self.from(q);
            q = self.decorators(q, ctx);
            decorators = self.listed(decorators, base);
        }
        let x = self.make(32, self.from(p), 0, id(p, 2), 0);
        if default {
            // The class needs no name.
            self.nameless = q + (self.kind(q) == KwAbstract) as usize;
        }
        let e = self.class_statement(q, start, decorators, ctx);
        let v = *self.val(e.wrapping_sub(1));
        put_as(v, x.add(16), if default { tag!(ExportDefaultDeclarationKind::ClassDeclaration) } else { t::S_CLASS });
        w32(x, 4, self.end(e.wrapping_sub(1)));
        self.set(e.wrapping_sub(1), entry(x, 0, if default { tag!(Statement::ExportDefaultDeclaration) } else { tag!(Statement::ExportDeclaration) }));
        e
    }
    /// `abstract class` or `class` at `p`, behind decorators.
    pub(crate) unsafe fn class_statement(&mut self, p: usize, start: u32, decorators: Listed, ctx: u32) -> usize {
        let (mut q, mut flags) = (p, 0);
        while self.ts && matches!(self.kind(q), KwAbstract | KwDeclare) && !self.nl(q + 1) {
            flags |= if self.kind(q) == KwAbstract { 1 << 8 } else { 1 << 16 };
            q += 1;
        }
        if self.kind(q) != KwClass {
            return self.fail(q);
        }
        self.whole_class(q, start, decorators, flags, ctx, true)
    }
}

/// A finished list of nodes, all behind each other.
#[derive(Clone, Copy)]
pub(crate) struct Listed {
    pub items: *mut u8,
    pub n: usize,
}
impl Default for Listed {
    fn default() -> Self {
        Listed { items: 8 as *mut u8, n: 0 }
    }
}
/// The words in front of a member.
pub(crate) struct Modifiers {
    pub access: u64,
    pub is_static: bool,
    pub is_abstract: bool,
    pub is_override: bool,
    pub is_readonly: bool,
    pub is_declare: bool,
    pub accessor: bool,
}
impl Default for Modifiers {
    fn default() -> Self {
        Modifiers { access: NO_ACCESS, is_static: false, is_abstract: false, is_override: false, is_readonly: false, is_declare: false, accessor: false }
    }
}

const TO_ARRAY: u8 = tag!(AssignmentTarget::ArrayAssignmentTarget);
const TO_OBJECT: u8 = tag!(AssignmentTarget::ObjectAssignmentTarget);
pub(crate) const TS_AS: u8 = tag!(Expression::TSAsExpression);
pub(crate) const TS_SATISFIES: u8 = tag!(Expression::TSSatisfiesExpression);
pub(crate) const TS_NONNULL: u8 = tag!(Expression::TSNonNullExpression);
pub(crate) const TS_ASSERTION: u8 = tag!(Expression::TSTypeAssertion);
pub(crate) const TS_INSTANTIATION: u8 = tag!(Expression::TSInstantiationExpression);
