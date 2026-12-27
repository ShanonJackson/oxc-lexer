//! Builds oxc's pointer AST from the tape, by recursive descent.
//!
//! The tape has settled every question a parser asks: which token starts what, where the right side
//! of an operator ends, whether `{` is a block, an object or a pattern. What is left is to allocate
//! nodes and fill them in, strictly from left to right, so that the lexer's value tables (numbers,
//! strings, templates) are read in order without an index.
//!
//! Not covered: `pure` flags, which come from comments, and `Program::comments`.
use crate::kinds as k;
use super::linear::Linear;
use crate::roles::*;
use super::view::{Ast, is_logical, is_private};
use oxc_allocator::{Allocator, Box, GetAllocator, Vec as AVec};
use oxc_ast::ast::*;
use oxc_ast::builder::{AstBuild, GetAstBuilder};
use oxc_lexer::Tokens;
use oxc_span::{SourceType, Span};
use oxc_str::{Ident, JSStr, JSStrBuilder, Str};
use oxc_syntax::node::NodeId;
use std::cell::Cell;
use std::mem::{ManuallyDrop, MaybeUninit};

const MAX: usize = usize::MAX;

/// Hands out node ids like oxc_parser: a counter, 0 is the program.
pub struct Ids<'a> {
    pub allocator: &'a Allocator,
    pub next: Cell<u32>,
}
impl<'a> AstBuild<'a> for Ids<'a> {
    #[inline(always)]
    fn node_id(&self) -> NodeId {
        let id = self.next.get();
        self.next.set(id + 1);
        // SAFETY: there are fewer nodes than 6 times the number of tokens, which is below 2^30 / 2.
        unsafe { NodeId::from_raw_unchecked(id) }
    }
}
impl<'a> GetAstBuilder<'a> for Ids<'a> {
    type Builder = Self;
    #[inline(always)]
    fn builder(&self) -> &Self {
        self
    }
}
impl<'a> GetAllocator<'a> for Ids<'a> {
    #[inline(always)]
    fn allocator(&self) -> &'a Allocator {
        self.allocator
    }
}

/// Where a string's value lies in the cooked bytes.
#[derive(Clone, Copy)]
struct Cooked {
    start: usize,
    end: usize,
    lone: bool,
    invalid: bool,
}
/// Reads the lexer's value tables in token order.
pub(super) struct Values<'t> {
    pub(super) tokens: &'t Tokens,
    cooked: &'t [u8],
    pub(super) numbers: usize,
    pub(super) strings: usize,
    templates: usize,
    bigints: usize,
    atoms: usize,
    flags: usize,
}
impl Values<'_> {
    /// Goes on as if the tokens with these kinds had been read.
    pub(super) fn skip(&mut self, kinds: &[u8]) {
        let is = |x: u8, class: usize| match class {
            0 => x == k::String,
            1 => x == k::Number || (k::Decimal..=k::Hex).contains(&x),
            2 => (k::TemplateNoSub..=k::TemplateTail).contains(&x) || (k::TemplateNoSubCooked..=k::TemplateTailCooked).contains(&x),
            3 => x == k::BigInt,
            4 => x == k::IdentEscaped || x == k::PrivateIdentEscaped,
            _ => x == k::RegExp,
        };
        // At most 255 in a byte, so that the compiler can count 32 tokens at a time.
        for part in kinds.chunks(255) {
            let count = |class| part.iter().map(|&x| is(x, class) as u8).sum::<u8>() as usize;
            self.strings += count(0);
            self.numbers += count(1);
            self.templates += count(2);
            self.bigints += count(3);
            self.atoms += count(4);
            self.flags += count(5);
        }
    }
    pub(super) fn restart(&mut self) {
        (self.numbers, self.strings, self.templates, self.bigints, self.atoms, self.flags) = (0, 0, 0, 0, 0, 0);
    }
}
macro_rules! next {
    ($s:ident . $lane:ident) => {{
        let x = $s.values.tokens.$lane()[$s.values.$lane];
        $s.values.$lane += 1;
        Cooked { start: x.start() as usize, end: x.end() as usize, lone: x.lone_surrogates(), invalid: x.cooked_invalid() }
    }};
}

/// What reads the statement lists: this file, the forward pass in `linear.rs`, or `bulk.rs`, which has made all lists, names
/// and literals before anything here is asked for.
pub const RECURSIVE: u8 = 0;
pub const LINEAR: u8 = 1;
pub const BULK: u8 = 2;

pub struct Builder<'a, 't, const HOW: u8> {
    pub(crate) roles: *const u8,
    kinds: *const u8,
    links: *const u32,
    near: *const u8,
    spans: *const Span,
    levels: *const u8,
    /// Address of the arena, as the vectors store it.
    pub(crate) arena: u64,
    pub(crate) l: &'t mut Linear,
    pub(crate) view: Ast<'t>,
    pub(crate) src: &'a str,
    /// Current token.
    pub(crate) i: usize,
    pub(crate) b: Ids<'a>,
    pub(super) values: Values<'t>,
    /// Elements of the lists under construction.
    list: &'t mut Vec<MaybeUninit<u64>>,
    /// For `BULK`.
    pub(crate) side: *mut super::bulk::Side,
}

/// Builds the AST of a parsed file. `list` is scratch space.
///
/// # Safety
/// `a` has to come from a parser that accepted the file: its links and roles are trusted.
pub unsafe fn build<'a, const HOW: u8>(
    a: &Ast,
    tokens: &Tokens,
    src: &'a str,
    module: bool,
    alloc: &'a Allocator,
    list: &mut Vec<MaybeUninit<u64>>,
    linear: &mut Linear,
    side: &mut super::bulk::Side,
) -> Program<'a> {
    if HOW == LINEAR {
        linear.reset(a.n);
    }
    let mut b = Builder::<HOW>::new(a, tokens, src, alloc, list, linear, side);
    if HOW == BULK {
        // SAFETY: the caller's promise.
        unsafe { b.prepare() };
    }
    b.program(module)
}

/// Conversions that only change the enum around a box.
fn simple_target(e: Expression<'_>) -> SimpleAssignmentTarget<'_> {
    match e {
        Expression::Identifier(b) => SimpleAssignmentTarget::AssignmentTargetIdentifier(b),
        Expression::StaticMemberExpression(b) => SimpleAssignmentTarget::StaticMemberExpression(b),
        Expression::ComputedMemberExpression(b) => SimpleAssignmentTarget::ComputedMemberExpression(b),
        Expression::PrivateFieldExpression(b) => SimpleAssignmentTarget::PrivateFieldExpression(b),
        // Parentheses around a target leave no node.
        Expression::ParenthesizedExpression(b) => simple_target(b.unbox().expression),
        _ => unreachable!("not a target"),
    }
}

impl<'a, 't, const HOW: u8> Builder<'a, 't, HOW> {
    #[inline(always)]
    pub(super) fn new(
        a: &Ast<'t>,
        tokens: &'t Tokens,
        src: &'a str,
        alloc: &'a Allocator,
        list: &'t mut Vec<MaybeUninit<u64>>,
        linear: &'t mut Linear,
        side: *mut super::bulk::Side,
    ) -> Self {
        list.clear();
        let empty = AVec::<u64>::new_in(&alloc);
        // SAFETY: the third word of a vector is the address of its arena.
        let arena = unsafe { (&raw const empty).cast::<u64>().add(2).read() };
        Self {
            levels: a.levels.as_ptr(),
            arena,
            l: linear,
            roles: a.raw.as_ptr(),
            kinds: a.kinds.as_ptr(),
            links: a.links.as_ptr(),
            near: a.near.as_ptr(),
            spans: a.spans.as_ptr(),
            view: *a,
            src,
            i: a.first(),
            b: Ids { allocator: alloc, next: Cell::new(1) },
            values: Values { tokens, cooked: tokens.cooked_bytes(), numbers: 0, strings: 0, templates: 0, bigints: 0, atoms: 0, flags: 0 },
            list,
            side,
        }
    }
}
impl<'a, const HOW: u8> Builder<'a, '_, HOW> {
    // ---- tape ----

    #[inline(always)]
    pub(crate) fn role(&self, i: usize) -> u8 {
        // SAFETY: the lanes are padded behind the last token, and links are in bounds.
        NORM[unsafe { *self.roles.add(i) } as usize]
    }
    #[inline(always)]
    pub(crate) fn at(&self, r: u8) -> bool {
        self.role(self.i) == r
    }
    #[inline(always)]
    pub(crate) fn kind(&self, i: usize) -> u8 {
        // SAFETY: see `role`.
        unsafe { *self.kinds.add(i) }
    }
    #[inline(always)]
    pub(crate) fn link(&self, i: usize) -> usize {
        // SAFETY: see `role`.
        unsafe {
            if !super::SPANS {
                return *self.links.add(i) as usize;
            }
            let near = *self.near.add(i);
            if near != 0 { i + near as usize } else { self.view.link(i) }
        }
    }
    /// See `Ast::ended`.
    #[inline(always)]
    pub(crate) fn ended(&self, i: usize) -> bool {
        // SAFETY: see `role`.
        let level = unsafe { *self.levels.add(i) };
        if super::SPANS { level & 15 == 1 && self.view.ended(i) } else { level == 0 }
    }
    #[inline(always)]
    pub(crate) fn span(&self, i: usize) -> Span {
        // SAFETY: only called for tokens.
        unsafe { *self.spans.add(i) }
    }
    #[inline(always)]
    pub(crate) fn start(&self) -> u32 {
        self.span(self.i).start
    }
    /// Span from `start` to the end of the last token consumed.
    #[inline(always)]
    pub(crate) fn since(&self, start: u32) -> Span {
        Span::new(start, self.span(self.i - 1).end)
    }
    #[inline(always)]
    fn text(&self, s: Span) -> &'a str {
        // SAFETY: token boundaries are character boundaries.
        unsafe { self.src.get_unchecked(s.start as usize..s.end as usize) }
    }
    #[inline(always)]
    pub(crate) fn eat(&mut self, r: u8) -> bool {
        let yes = self.at(r);
        self.i += yes as usize;
        yes
    }

    // ---- lists ----

    #[inline(always)]
    fn push<T>(&mut self, v: T) {
        const { assert!(size_of::<T>().is_multiple_of(8) && align_of::<T>() <= 8) };
        let (v, words, len) = (ManuallyDrop::new(v), size_of::<T>() / 8, self.list.len());
        self.list.reserve(words);
        // SAFETY: there is room for `words` words.
        unsafe {
            self.list.as_mut_ptr().add(len).cast::<T>().copy_from_nonoverlapping((&raw const *v).cast(), 1);
            self.list.set_len(len + words);
        }
    }
    /// Moves everything pushed since `base` to the arena.
    #[inline(always)]
    fn take<T>(&mut self, base: usize) -> AVec<'a, T> {
        let n = (self.list.len() - base) * 8 / size_of::<T>();
        if n == 0 {
            return AVec::new_in(&self.b);
        }
        // SAFETY: the words since `base` are `n` values of type `T`, which move to new memory of that size.
        unsafe {
            let to = self.b.allocator.alloc_layout(std::alloc::Layout::array::<T>(n).unwrap_unchecked()).cast::<T>();
            to.as_ptr().copy_from_nonoverlapping(self.list.as_ptr().add(base).cast(), n);
            self.list.set_len(base);
            AVec::from_raw_parts_in(to, n, n, &self.b)
        }
    }

    // ---- values ----

    #[cold]
    #[inline(never)]
    pub(crate) fn atom(&mut self, i: usize) -> &'a str {
        if HOW == BULK {
            self.values.atoms = self.rank(super::bulk::ATOMS, i);
        }
        let s = next!(self.atoms);
        let bytes = &self.values.cooked[s.start..s.end];
        self.b.allocator.alloc_str(std::str::from_utf8(bytes).unwrap())
    }
    /// Name in token `i`, which has to be the next name of the file.
    #[inline(always)]
    pub(crate) fn name(&mut self, i: usize) -> Ident<'a> {
        if self.kind(i) == k::IdentEscaped {
            return Ident::from(self.atom(i));
        }
        // SAFETY: tokens are not empty and lie in the padded source.
        unsafe { hashed(self.text(self.span(i))) }
    }
    pub(crate) fn private(&mut self, i: usize) -> PrivateIdentifier<'a> {
        let s = self.span(i);
        let name = if self.kind(i) == k::PrivateIdentEscaped { self.atom(i) } else { &self.text(s)[1..] };
        PrivateIdentifier::new(s, name, &self.b)
    }
    #[cold]
    #[inline(never)]
    fn cooked(&self, s: Cooked) -> JSStr<'a> {
        let bytes = &self.values.cooked[s.start..s.end];
        if !s.lone {
            return JSStr::from(self.b.allocator.alloc_str(std::str::from_utf8(bytes).unwrap()) as &str);
        }
        // WTF-8: a lone surrogate is `ED A0..BF 80..BF`.
        let mut out = JSStrBuilder::with_capacity_in(bytes.len(), &self.b);
        let (mut from, mut at) = (0, 0);
        while at < bytes.len() {
            if bytes[at] == 0xED && bytes[at + 1] >= 0xA0 {
                out.push_str(std::str::from_utf8(&bytes[from..at]).unwrap());
                out.push_code_unit(0xD000 | (bytes[at + 1] as u16 & 0x3F) << 6 | (bytes[at + 2] as u16 & 0x3F));
                at += 3;
                from = at;
            } else {
                at += 1;
            }
        }
        out.push_str(std::str::from_utf8(&bytes[from..]).unwrap());
        out.into_js_str()
    }
    #[inline(always)]
    pub(crate) fn string(&mut self, i: usize) -> StringLiteral<'a> {
        if HOW == BULK {
            // SAFETY: all strings have been built.
            return unsafe { self.built::<StringLiteral>(i).read() };
        }
        self.next_string(i)
    }
    /// The next string of the file, which is token `i`.
    #[inline(always)]
    pub(crate) fn next_string(&mut self, i: usize) -> StringLiteral<'a> {
        let s = self.span(i);
        let raw = self.text(s);
        let c = next!(self.strings);
        let value = if c.end - c.start == raw.len() - 2 && !c.lone {
            JSStr::from(&raw[1..raw.len() - 1])
        } else {
            self.cooked(c)
        };
        StringLiteral::new(s, value, Some(Str::from(raw)), &self.b)
    }
    fn quasi(&mut self, i: usize) -> TemplateElement<'a> {
        let s = self.span(i);
        let tail = matches!(self.kind(i), k::TemplateNoSub | k::TemplateTail | k::TemplateNoSubCooked | k::TemplateTailCooked);
        let s = Span::new(s.start + 1, s.end - 2 + tail as u32);
        let mut raw = Str::from(self.text(s));
        if HOW == BULK {
            self.values.templates = self.rank(super::bulk::TEMPLATES, i);
        }
        let c = next!(self.templates);
        let cooked = if c.invalid {
            None
        } else if self.values.cooked[c.start..c.end] == *raw.as_bytes() {
            Some(JSStr::from(raw))
        } else {
            Some(self.cooked(c))
        };
        if raw.contains('\r') {
            raw = Str::from(self.b.allocator.alloc_str(&raw.replace("\r\n", "\n").replace('\r', "\n")) as &str);
        }
        TemplateElement::new(s, TemplateElementValue { raw, cooked }, tail, &self.b)
    }
    fn number(&mut self, i: usize) -> Box<'a, NumericLiteral<'a>> {
        if HOW == BULK {
            // SAFETY: all numbers have been built, and a box is a pointer.
            return unsafe { std::mem::transmute::<*mut NumericLiteral<'a>, Box<'a, NumericLiteral<'a>>>(self.built(i)) };
        }
        Box::new_in(self.next_number(i), &self.b)
    }
    /// The next number of the file, which is token `i`.
    #[inline(always)]
    pub(crate) fn next_number(&mut self, i: usize) -> NumericLiteral<'a> {
        let s = self.span(i);
        let value = self.values.tokens.numbers()[self.values.numbers];
        self.values.numbers += 1;
        NumericLiteral::new(s, value, Some(Str::from(self.text(s))), &self.b)
    }
    fn bigint(&mut self, i: usize) -> Box<'a, BigIntLiteral<'a>> {
        let s = self.span(i);
        if HOW == BULK {
            self.values.bigints = self.rank(super::bulk::BIGINTS, i);
        }
        let c = next!(self.bigints);
        let value = std::str::from_utf8(&self.values.cooked[c.start..c.end]).unwrap();
        let value: &'a str = self.b.allocator.alloc_str(value);
        BigIntLiteral::boxed(s, Str::from(value), Some(Str::from(self.text(s))), &self.b)
    }
    fn regex(&mut self, i: usize) -> Expression<'a> {
        let s = self.span(i);
        let raw = self.text(s);
        if HOW == BULK {
            self.values.flags = self.rank(super::bulk::REGEXES, i);
        }
        let flags = self.values.tokens.regex_flags()[self.values.flags];
        self.values.flags += 1;
        let end = raw.len() - 1 - flags.bits().count_ones() as usize;
        let pattern = RegExpPattern { text: Str::from(&raw[1..end]), pattern: None };
        Expression::new_reg_exp_literal(s, RegExp { pattern, flags }, Some(Str::from(raw)), &self.b)
    }

    // ---- statements ----

    fn program(&mut self, module: bool) -> Program<'a> {
        let hashbang = (self.i == 1).then(|| {
            let end = self.span(0).end as usize;
            Hashbang::new(Span::new(0, end as u32), Str::from(&self.src[2..end]), &self.b)
        });
        let open = self.i.wrapping_sub(1);
        let directives = self.directives();
        let body = self.stmts(open, NONE);
        let ty = if module { SourceType::mjs() } else { SourceType::script() };
        let mut p = Program::new(Span::new(0, self.src.len() as u32), ty.with_jsx(false), self.src, AVec::new_in(&self.b), hashbang, directives, body, &self.b);
        p.node_id = Cell::new(NodeId::DUMMY);
        p
    }

    pub(crate) fn directives(&mut self) -> AVec<'a, Directive<'a>> {
        let base = self.list.len();
        while self.at(LIT) && self.kind(self.i) == k::String {
            if matches!(self.role(self.i + 1), DOT | QDOT | CALL | INDEX | BIN | COND_Q | SEQ | TAGGED | TAG_HEAD | ASSIGN | POSTFIX) {
                break;
            }
            let i = self.i;
            let s = self.start();
            let e = self.string(i);
            self.i += 1;
            self.eat(SEMI);
            let raw = self.text(e.span);
            let d = Directive::new(self.since(s), e, &raw[1..raw.len() - 1], &self.b);
            self.push(d);
        }
        self.take(base)
    }

    /// Statements behind token `open`, up to a token with role `stop`.
    fn stmts(&mut self, open: usize, stop: u8) -> AVec<'a, Statement<'a>> {
        if HOW == LINEAR {
            return self.run();
        }
        if HOW == BULK {
            return self.listed(open);
        }
        let base = self.list.len();
        while !self.at(stop) {
            let s = self.stmt();
            self.push(s);
        }
        self.take(base)
    }

    fn block(&mut self) -> Box<'a, BlockStatement<'a>> {
        let s = self.start();
        self.i += 1;
        let body = self.stmts(self.i - 1, CLOSE);
        self.i += 1;
        BlockStatement::boxed(self.since(s), body, &self.b)
    }

    /// `( expression )`
    fn head(&mut self) -> Expression<'a> {
        self.i += 1;
        let e = self.expression();
        self.i += 1;
        e
    }

    pub(crate) fn stmt(&mut self) -> Statement<'a> {
        let i = self.i;
        let s = self.start();
        match self.role(i) {
            BLOCK => Statement::BlockStatement(self.block()),
            SEMI | EMPTY => {
                self.i += 1;
                Statement::EmptyStatement(EmptyStatement::boxed(self.since(s), &self.b))
            }
            IF => {
                self.i += 1;
                let test = self.head();
                let then = self.stmt();
                let other = if self.eat(ELSE) { Some(self.stmt()) } else { None };
                Statement::IfStatement(IfStatement::boxed(self.since(s), test, then, other, &self.b))
            }
            FOR => self.for_stmt(),
            WHILE => {
                self.i += 1;
                let test = self.head();
                let body = self.stmt();
                Statement::WhileStatement(WhileStatement::boxed(self.since(s), test, body, &self.b))
            }
            WITH => {
                self.i += 1;
                let object = self.head();
                let body = self.stmt();
                Statement::WithStatement(WithStatement::boxed(self.since(s), object, body, &self.b))
            }
            DO => {
                self.i += 1;
                let body = self.stmt();
                self.i += 1;
                let test = self.head();
                self.eat(SEMI);
                Statement::DoWhileStatement(DoWhileStatement::boxed(self.since(s), body, test, &self.b))
            }
            SWITCH => self.switch(),
            TRY => {
                self.i += 1;
                let block = self.block();
                let c = self.start();
                let handler = self.eat(CATCH).then(|| {
                    let param = if self.eat(CATCH_HEAD) {
                        let p = self.start();
                        let pattern = self.pattern();
                        let p = CatchParameter::new(self.since(p), pattern, None, &self.b);
                        self.i += 1;
                        Some(p)
                    } else {
                        None
                    };
                    let body = self.block();
                    CatchClause::boxed(self.since(c), param, body, &self.b)
                });
                let finalizer = self.eat(FINALLY).then(|| self.block());
                Statement::TryStatement(TryStatement::boxed(self.since(s), block, handler, finalizer, &self.b))
            }
            CLASS_DECL => Statement::ClassDeclaration(self.class(ClassType::ClassDeclaration)),
            FN_DECL => Statement::FunctionDeclaration(self.function(FunctionType::FunctionDeclaration, false)),
            ASYNC if self.role(i + 1) == FN_DECL => Statement::FunctionDeclaration(self.function(FunctionType::FunctionDeclaration, true)),
            LABEL => {
                let name = self.name(i);
                let label = LabelIdentifier::new(self.span(i), name, &self.b);
                self.i += 2;
                let body = self.stmt();
                Statement::LabeledStatement(LabeledStatement::boxed(self.since(s), label, body, &self.b))
            }
            RETURN => {
                self.i += 1;
                let ends = matches!(self.role(i + 1), SEMI | CLOSE | NONE) || self.view.newline_before(i + 1);
                let argument = if ends { None } else { Some(self.expression()) };
                self.eat(SEMI);
                Statement::ReturnStatement(ReturnStatement::boxed(self.since(s), argument, &self.b))
            }
            r @ (BREAK | CONTINUE) => {
                self.i += 1;
                let label = if self.at(LABEL) && !self.view.newline_before(i + 1) {
                    let name = self.name(i + 1);
                    self.i += 1;
                    Some(LabelIdentifier::new(self.span(i + 1), name, &self.b))
                } else {
                    None
                };
                self.eat(SEMI);
                if r == BREAK {
                    Statement::BreakStatement(BreakStatement::boxed(self.since(s), label, &self.b))
                } else {
                    Statement::ContinueStatement(ContinueStatement::boxed(self.since(s), label, &self.b))
                }
            }
            THROW => {
                self.i += 1;
                let argument = self.expression();
                self.eat(SEMI);
                Statement::ThrowStatement(ThrowStatement::boxed(self.since(s), argument, &self.b))
            }
            DEBUGGER => {
                self.i += 1;
                self.eat(SEMI);
                Statement::DebuggerStatement(DebuggerStatement::boxed(self.since(s), &self.b))
            }
            VAR => Statement::VariableDeclaration(self.declaration(true)),
            IMPORT => self.import(),
            EXPORT => self.export(),
            _ => {
                let e = self.expression();
                self.eat(SEMI);
                Statement::ExpressionStatement(ExpressionStatement::boxed(self.since(s), e, &self.b))
            }
        }
    }

    fn declaration(&mut self, semi: bool) -> Box<'a, VariableDeclaration<'a>> {
        let s = self.start();
        let kind = match self.kind(self.i) {
            k::KwVar => VariableDeclarationKind::Var,
            k::KwLet => VariableDeclarationKind::Let,
            _ => VariableDeclarationKind::Const,
        };
        let base = self.list.len();
        loop {
            self.i += 1;
            let d = self.start();
            let id = self.pattern();
            let init = if self.eat(INIT) { Some(self.assign(MAX)) } else { None };
            let d = VariableDeclarator::new(self.since(d), id, None, init, false, &self.b);
            self.push(d);
            if !self.at(DSEP) {
                break;
            }
        }
        if semi {
            self.eat(SEMI);
        }
        let list = self.take(base);
        VariableDeclaration::boxed(self.since(s), kind, list, false, &self.b)
    }

    fn for_stmt(&mut self) -> Statement<'a> {
        let s = self.start();
        self.i += 1;
        let wait = self.eat(FOR_AWAIT);
        self.i += 1;
        let i = self.i;
        let mut init = None;
        let left = match self.role(i) {
            FOR_SEMI => None,
            VAR => {
                let d = self.declaration(false);
                if self.at(FOR_SEMI) {
                    init = Some(ForStatementInit::VariableDeclaration(d));
                    None
                } else {
                    Some(ForStatementLeft::VariableDeclaration(d))
                }
            }
            OBJECT_TGT | ARRAY_TGT if matches!(self.role(self.link(i) + 1), FOR_IN | FOR_OF) => Some(ForStatementLeft::from(self.target_pattern())),
            _ => {
                let e = self.expression();
                if self.at(FOR_SEMI) {
                    init = Some(ForStatementInit::from(e));
                    None
                } else {
                    Some(ForStatementLeft::from(simple_target(e)))
                }
            }
        };
        if let Some(left) = left {
            let of = self.at(FOR_OF);
            self.i += 1;
            let right = self.expression();
            self.i += 1;
            let body = self.stmt();
            return if of {
                Statement::ForOfStatement(ForOfStatement::boxed(self.since(s), wait, left, right, body, &self.b))
            } else {
                Statement::ForInStatement(ForInStatement::boxed(self.since(s), left, right, body, &self.b))
            };
        }
        self.i += 1;
        let test = if self.at(FOR_SEMI) { None } else { Some(self.expression()) };
        self.i += 1;
        let update = if self.at(CLOSE) { None } else { Some(self.expression()) };
        self.i += 1;
        let body = self.stmt();
        Statement::ForStatement(ForStatement::boxed(self.since(s), init, test, update, body, &self.b))
    }

    fn switch(&mut self) -> Statement<'a> {
        let s = self.start();
        self.i += 1;
        let discriminant = self.head();
        self.i += 1;
        let base = self.list.len();
        while !self.at(CLOSE) {
            let c = self.start();
            let case = self.at(CASE);
            self.i += 1;
            let test = if case { Some(self.expression()) } else { None };
            self.i += 1;
            let inner = self.list.len();
            while HOW == RECURSIVE && !matches!(self.role(self.i), CASE | DEFAULT_CASE | CLOSE) {
                let s = self.stmt();
                self.push(s);
            }
            let body: AVec<Statement> = match HOW {
                LINEAR => self.run(),
                BULK => self.listed(self.i - 1),
                _ => self.take(inner),
            };
            let c = SwitchCase::new(self.since(c), test, body, &self.b);
            self.push(c);
        }
        self.i += 1;
        let cases = self.take(base);
        Statement::SwitchStatement(SwitchStatement::boxed(self.since(s), discriminant, cases, &self.b))
    }

    // ---- functions and classes ----

    #[inline(always)]
    fn binding(&mut self) -> BindingIdentifier<'a> {
        let i = self.i;
        let name = self.name(i);
        self.i += 1;
        BindingIdentifier::new(self.span(i), name, &self.b)
    }

    /// `[async] function` at the current token.
    fn function(&mut self, ty: FunctionType, is_async: bool) -> Box<'a, Function<'a>> {
        let s = self.start();
        self.i += 1 + is_async as usize;
        let generator = self.eat(FN_STAR);
        let id = if self.at(BIND) { Some(self.binding()) } else { None };
        self.function_rest(s, ty, id, generator, is_async, FormalParameterKind::FormalParameter)
    }
    #[inline(always)]
    fn function_rest(&mut self, s: u32, ty: FunctionType, id: Option<BindingIdentifier<'a>>, generator: bool, is_async: bool, kind: FormalParameterKind) -> Box<'a, Function<'a>> {
        let params = self.params(kind);
        let body = self.body();
        Function::boxed(self.since(s), ty, id, generator, is_async, false, None, None, params, None, Some(body), &self.b)
    }

    pub(crate) fn params(&mut self, kind: FormalParameterKind) -> Box<'a, FormalParameters<'a>> {
        let s = self.start();
        self.i += 1;
        let base = self.list.len();
        let mut rest = None;
        while !self.at(CLOSE) {
            let p = self.start();
            if self.eat(REST) {
                let argument = self.pattern();
                let r = BindingRestElement::new(self.since(p), argument, &self.b);
                rest = Some(FormalParameterRest::boxed(self.since(p), AVec::new_in(&self.b), r, None, &self.b));
            } else {
                let pattern = self.pattern();
                let init = if self.eat(DEFAULT) {
                    let e = self.assign(MAX);
                    Some(Box::new_in(e, &self.b))
                } else {
                    None
                };
                let p = FormalParameter::new(self.since(p), AVec::new_in(&self.b), pattern, None, init, false, None, false, false, &self.b);
                self.push(p);
            }
            self.eat(SEP);
        }
        self.i += 1;
        let items = self.take(base);
        FormalParameters::boxed(self.since(s), kind, items, rest, &self.b)
    }
    fn body(&mut self) -> Box<'a, FunctionBody<'a>> {
        let s = self.start();
        let open = self.i;
        self.i += 1;
        let directives = self.directives();
        let body = self.stmts(open, CLOSE);
        self.i += 1;
        FunctionBody::boxed(self.since(s), directives, body, &self.b)
    }

    #[inline(always)]
    pub(crate) fn arrow_params(&mut self) -> Box<'a, FormalParameters<'a>> {
        if self.at(BIND) {
            let id = self.binding();
            let span = id.span;
            let pattern = BindingPattern::BindingIdentifier(Box::new_in(id, &self.b));
            let p = FormalParameter::new(span, AVec::new_in(&self.b), pattern, None, None, false, None, false, false, &self.b);
            let base = self.list.len();
            self.push(p);
            let items = self.take(base);
            FormalParameters::boxed(span, FormalParameterKind::ArrowFormalParameters, items, None, &self.b)
        } else {
            self.params(FormalParameterKind::ArrowFormalParameters)
        }
    }
    fn arrow(&mut self) -> Expression<'a> {
        let s = self.start();
        let is_async = self.eat(ASYNC);
        let params = self.arrow_params();
        let end = self.link(self.i);
        self.i += 1;
        let body = if self.at(FNBODY) { ArrowFunctionBody::FunctionBody(self.body()) } else { ArrowFunctionBody::from(self.assign(end)) };
        Expression::ArrowFunctionExpression(ArrowFunctionExpression::boxed(self.since(s), is_async, None, params, None, body, &self.b))
    }

    pub(crate) fn class(&mut self, ty: ClassType) -> Box<'a, Class<'a>> {
        let s = self.start();
        self.i += 1;
        let id = if self.at(BIND) { Some(self.binding()) } else { None };
        let heritage = if self.eat(EXTENDS) { Some(ClassHeritage::new(self.assign(MAX), None, &self.b)) } else { None };
        let c = self.start();
        self.i += 1;
        let base = self.list.len();
        while !self.at(CLOSE) {
            if matches!(self.role(self.i), EMPTY | SEMI) {
                self.i += 1;
                continue;
            }
            let m = self.member();
            self.push(m);
        }
        self.i += 1;
        let body = self.take(base);
        let body = ClassBody::boxed(self.since(c), body, &self.b);
        Class::boxed(self.since(s), ty, AVec::new_in(&self.b), id, None, heritage, AVec::new_in(&self.b), body, false, false, &self.b)
    }

    fn member(&mut self) -> ClassElement<'a> {
        let s = self.start();
        let is_static = self.eat(STATIC);
        if self.eat(STATIC_BLOCK) {
            let body = self.stmts(self.i - 1, CLOSE);
            self.i += 1;
            return ClassElement::StaticBlock(StaticBlock::boxed(self.since(s), body, &self.b));
        }
        let m = self.modifiers();
        let i = self.i;
        let computed = self.at(COMPUTED);
        let key = self.key();
        if self.at(PARAMS) {
            let kind = if m.get {
                MethodDefinitionKind::Get
            } else if m.set {
                MethodDefinitionKind::Set
            } else if !is_static && !computed && self.kind(i) != k::PrivateIdent && self.is_constructor(&key) {
                MethodDefinitionKind::Constructor
            } else {
                MethodDefinitionKind::Method
            };
            let f = self.start();
            let value = self.function_rest(f, FunctionType::FunctionExpression, None, m.star, m.wait, FormalParameterKind::UniqueFormalParameters);
            return ClassElement::MethodDefinition(MethodDefinition::boxed(
                self.since(s),
                MethodDefinitionType::MethodDefinition,
                AVec::new_in(&self.b),
                key,
                value,
                kind,
                is_static,
                false,
                false,
                None,
                &self.b,
            ));
        }
        let value = if self.eat(FIELD) { Some(self.assign(MAX)) } else { None };
        self.eat(SEMI);
        ClassElement::PropertyDefinition(PropertyDefinition::boxed(
            self.since(s),
            PropertyDefinitionType::PropertyDefinition,
            AVec::new_in(&self.b),
            key,
            None,
            value,
            is_static,
            false,
            false,
            false,
            false,
            false,
            None,
            &self.b,
        ))
    }
    fn is_constructor(&self, key: &PropertyKey<'a>) -> bool {
        match key {
            PropertyKey::StaticIdentifier(n) => n.name.as_str() == "constructor",
            PropertyKey::StaticStringLiteral(s) => s.value.as_str() == Some("constructor"),
            _ => false,
        }
    }

    #[inline(always)]
    fn modifiers(&mut self) -> Modifiers {
        let mut m = Modifiers::default();
        loop {
            match self.role(self.i) {
                ASYNC => m.wait = true,
                METHOD_STAR => m.star = true,
                GET => m.get = true,
                SET => m.set = true,
                _ => return m,
            }
            self.i += 1;
        }
    }

    /// Property name, computed or not.
    #[inline(always)]
    pub(crate) fn key(&mut self) -> PropertyKey<'a> {
        let i = self.i;
        if self.at(COMPUTED) {
            self.i += 1;
            let e = self.assign(MAX);
            self.i += 1;
            return PropertyKey::from(e);
        }
        self.i += 1;
        match self.kind(i) {
            k::String => {
                let s = self.string(i);
                PropertyKey::StaticStringLiteral(Box::new_in(s, &self.b))
            }
            k::Number => PropertyKey::StaticNumericLiteral(self.number(i)),
            k::BigInt => PropertyKey::StaticBigIntLiteral(self.bigint(i)),
            k::PrivateIdent | k::PrivateIdentEscaped => {
                let p = self.private(i);
                PropertyKey::PrivateIdentifier(Box::new_in(p, &self.b))
            }
            _ => {
                let name = self.name(i);
                PropertyKey::StaticIdentifier(IdentifierName::boxed(self.span(i), name, &self.b))
            }
        }
    }

    // ---- patterns ----

    pub(crate) fn pattern(&mut self) -> BindingPattern<'a> {
        let s = self.start();
        match self.role(self.i) {
            OBJECT_BIND => {
                self.i += 1;
                let base = self.list.len();
                let mut rest = None;
                while !self.at(CLOSE) {
                    if self.at(REST) {
                        rest = Some(self.binding_rest());
                    } else {
                        let p = self.binding_property();
                        self.push(p);
                    }
                    self.eat(SEP);
                }
                self.i += 1;
                let list = self.take(base);
                BindingPattern::ObjectPattern(ObjectPattern::boxed(self.since(s), list, rest, &self.b))
            }
            ARRAY_BIND => {
                self.i += 1;
                let base = self.list.len();
                let mut rest = None;
                while !self.at(CLOSE) {
                    match self.role(self.i) {
                        SEP => {
                            let e = ArrayPatternElement::Elision(self.elision());
                            self.push(e);
                        }
                        REST => rest = Some(self.binding_rest()),
                        _ => {
                            let p = ArrayPatternElement::from(self.pattern_default());
                            self.push(p);
                        }
                    }
                    self.eat(SEP);
                }
                self.i += 1;
                let list = self.take(base);
                BindingPattern::ArrayPattern(ArrayPattern::boxed(self.since(s), list, rest, &self.b))
            }
            _ => {
                let id = self.binding();
                BindingPattern::BindingIdentifier(Box::new_in(id, &self.b))
            }
        }
    }
    fn elision(&self) -> Box<'a, Elision> {
        self.elision_at(self.i)
    }
    pub(crate) fn elision_at(&self, i: usize) -> Box<'a, Elision> {
        Elision::boxed(self.span(i), &self.b)
    }
    fn binding_rest(&mut self) -> Box<'a, BindingRestElement<'a>> {
        let s = self.start();
        self.i += 1;
        let p = self.pattern();
        BindingRestElement::boxed(self.since(s), p, &self.b)
    }
    fn pattern_default(&mut self) -> BindingPattern<'a> {
        let s = self.start();
        let p = self.pattern();
        if !self.eat(DEFAULT) {
            return p;
        }
        let right = self.assign(MAX);
        BindingPattern::AssignmentPattern(AssignmentPattern::boxed(self.since(s), p, right, &self.b))
    }
    fn binding_property(&mut self) -> BindingProperty<'a> {
        let s = self.start();
        let short = self.at(SHORT_BIND);
        let (key, value) = if short {
            let i = self.i;
            let name = self.name(i);
            self.i += 1;
            let key = PropertyKey::StaticIdentifier(IdentifierName::boxed(self.span(i), name, &self.b));
            let mut p = BindingPattern::BindingIdentifier(BindingIdentifier::boxed(self.span(i), name, &self.b));
            if self.eat(DEFAULT) {
                let right = self.assign(MAX);
                p = BindingPattern::AssignmentPattern(AssignmentPattern::boxed(self.since(s), p, right, &self.b));
            }
            (key, p)
        } else {
            let key = self.key();
            self.i += 1;
            (key, self.pattern_default())
        };
        BindingProperty::new(self.since(s), key, value, short, &self.b)
    }

    // ---- assignment targets ----

    /// `{ … }` or `[ … ]` on the left of an assignment.
    pub(crate) fn target_pattern(&mut self) -> AssignmentTarget<'a> {
        let s = self.start();
        let object = self.at(OBJECT_TGT);
        self.i += 1;
        let base = self.list.len();
        let mut rest = None;
        while !self.at(CLOSE) {
            match self.role(self.i) {
                REST | SPREAD => {
                    let r = self.start();
                    self.i += 1;
                    let t = self.target();
                    rest = Some(AssignmentTargetRest::boxed(self.since(r), t, &self.b));
                }
                SEP => {
                    let e = ArrayAssignmentTargetElement::Elision(self.elision());
                    self.push(e);
                }
                _ if object => {
                    let p = self.target_property();
                    self.push(p);
                }
                _ => {
                    let t = ArrayAssignmentTargetElement::from(self.target_default());
                    self.push(t);
                }
            }
            self.eat(SEP);
        }
        self.i += 1;
        if object {
            let list = self.take(base);
            return AssignmentTarget::ObjectAssignmentTarget(ObjectAssignmentTarget::boxed(self.since(s), list, rest, &self.b));
        }
        let list = self.take(base);
        AssignmentTarget::ArrayAssignmentTarget(ArrayAssignmentTarget::boxed(self.since(s), list, rest, &self.b))
    }
    fn target(&mut self) -> AssignmentTarget<'a> {
        if matches!(self.role(self.i), OBJECT_TGT | ARRAY_TGT) {
            return self.target_pattern();
        }
        AssignmentTarget::from(simple_target(self.assign(MAX)))
    }
    fn target_default(&mut self) -> AssignmentTargetMaybeDefault<'a> {
        let s = self.start();
        let t = self.target();
        if !self.eat(DEFAULT) {
            return AssignmentTargetMaybeDefault::from(t);
        }
        let init = self.assign(MAX);
        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(AssignmentTargetWithDefault::boxed(self.since(s), t, init, &self.b))
    }
    fn target_property(&mut self) -> AssignmentTargetProperty<'a> {
        let i = self.i;
        let s = self.start();
        if self.at(SHORT) {
            let name = self.name(i);
            let id = IdentifierReference::new(self.span(i), name, &self.b);
            self.i += 1;
            let init = if self.eat(DEFAULT) { Some(self.assign(MAX)) } else { None };
            return AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(AssignmentTargetPropertyIdentifier::boxed(self.since(s), id, init, &self.b));
        }
        let key = self.key();
        self.i += 1;
        let t = self.target_default();
        AssignmentTargetProperty::AssignmentTargetPropertyProperty(AssignmentTargetPropertyProperty::boxed(self.since(s), key, t, &self.b))
    }

    // ---- modules ----

    fn export_name(&mut self, reference: bool) -> ModuleExportName<'a> {
        let i = self.i;
        self.i += 1;
        if self.kind(i) == k::String {
            return ModuleExportName::StringLiteral(self.string(i));
        }
        let (s, name) = (self.span(i), self.name(i));
        if reference {
            ModuleExportName::IdentifierReference(IdentifierReference::new(s, name, &self.b))
        } else {
            ModuleExportName::IdentifierName(IdentifierName::new(s, name, &self.b))
        }
    }
    fn import(&mut self) -> Statement<'a> {
        let s = self.start();
        self.i += 1;
        let base = self.list.len();
        let mut any = false;
        loop {
            let i = self.i;
            let n = self.start();
            match self.role(i) {
                BIND => {
                    let local = self.binding();
                    let x = ImportDeclarationSpecifier::ImportDefaultSpecifier(ImportDefaultSpecifier::boxed(local.span, local, &self.b));
                    self.push(x);
                }
                STAR => {
                    self.i += 2;
                    let local = self.binding();
                    let x = ImportDeclarationSpecifier::ImportNamespaceSpecifier(ImportNamespaceSpecifier::boxed(self.since(n), local, &self.b));
                    self.push(x);
                }
                IMPORT_SPECS => {
                    self.i += 1;
                    while !self.at(CLOSE) {
                        let n = self.start();
                        let (imported, local) = if self.at(IMPORTED) {
                            let x = self.export_name(false);
                            self.i += 1;
                            (x, self.binding())
                        } else {
                            let i = self.i;
                            let (s, name) = (self.span(i), self.name(i));
                            self.i += 1;
                            (ModuleExportName::IdentifierName(IdentifierName::new(s, name, &self.b)), BindingIdentifier::new(s, name, &self.b))
                        };
                        let x = ImportSpecifier::boxed(self.since(n), imported, local, ImportOrExportKind::Value, &self.b);
                        self.push(ImportDeclarationSpecifier::ImportSpecifier(x));
                        self.eat(SEP);
                    }
                    self.i += 1;
                }
                SEP | FROM => self.i += 1,
                _ => break,
            }
            any = true;
        }
        let list = self.take(base);
        let (source, with) = self.source();
        Statement::ImportDeclaration(ImportDeclaration::boxed(self.since(s), any.then_some(list), source, None, with, ImportOrExportKind::Value, &self.b))
    }
    /// `"module" [with { … }] [;]`
    fn source(&mut self) -> (StringLiteral<'a>, Option<Box<'a, WithClause<'a>>>) {
        let i = self.i;
        let source = self.string(i);
        self.i += 1;
        let mut with = None;
        if self.eat(WITH) {
            let s = self.start();
            self.i += 1;
            let base = self.list.len();
            while !self.at(CLOSE) {
                let n = self.start();
                let i = self.i;
                self.i += 2;
                let key = if self.kind(i) == k::String {
                    ImportAttributeKey::StringLiteral(self.string(i))
                } else {
                    let name = self.name(i);
                    ImportAttributeKey::Identifier(IdentifierName::new(self.span(i), name, &self.b))
                };
                let value = self.string(i + 2);
                self.i += 1;
                let x = ImportAttribute::new(self.since(n), key, value, &self.b);
                self.push(x);
                self.eat(SEP);
            }
            self.i += 1;
            let list = self.take(base);
            with = Some(WithClause::boxed(self.since(s), WithClauseKeyword::With, list, &self.b));
        }
        self.eat(SEMI);
        (source, with)
    }
    fn export(&mut self) -> Statement<'a> {
        let i = self.i;
        let s = self.start();
        self.i += 1;
        match self.role(i + 1) {
            EXPORT_DEFAULT => {
                self.i += 1;
                let d = match self.role(i + 2) {
                    FN_DECL => ExportDefaultDeclarationKind::FunctionDeclaration(self.function(FunctionType::FunctionDeclaration, false)),
                    ASYNC if self.role(i + 3) == FN_DECL => ExportDefaultDeclarationKind::FunctionDeclaration(self.function(FunctionType::FunctionDeclaration, true)),
                    CLASS_DECL => ExportDefaultDeclarationKind::ClassDeclaration(self.class(ClassType::ClassDeclaration)),
                    _ => {
                        let e = self.assign(MAX);
                        self.eat(SEMI);
                        ExportDefaultDeclarationKind::from(e)
                    }
                };
                Statement::ExportDefaultDeclaration(ExportDefaultDeclaration::boxed(self.since(s), d, &self.b))
            }
            STAR => {
                self.i += 1;
                let exported = if self.eat(AS) { Some(self.export_name(false)) } else { None };
                self.i += 1;
                let (source, with) = self.source();
                Statement::ExportAllDeclaration(ExportAllDeclaration::boxed(self.since(s), exported, source, with, ImportOrExportKind::Value, &self.b))
            }
            EXPORT_SPECS => {
                let from = self.role(self.link(i + 1) + 1) == FROM;
                self.i += 1;
                let base = self.list.len();
                while !self.at(CLOSE) {
                    let n = self.start();
                    let first = self.i;
                    let (local, exported) = if self.role(first + 1) == AS {
                        let local = self.export_name(!from);
                        self.i += 1;
                        (local, self.export_name(false))
                    } else if self.kind(first) == k::String {
                        let local = self.export_name(false);
                        // The exported name is a copy.
                        let ModuleExportName::StringLiteral(l) = &local else { unreachable!() };
                        let copy = StringLiteral::new(l.span, l.value, l.raw, &self.b);
                        (local, ModuleExportName::StringLiteral(copy))
                    } else {
                        let (s, name) = (self.span(first), self.name(first));
                        self.i += 1;
                        let local = if from {
                            ModuleExportName::IdentifierName(IdentifierName::new(s, name, &self.b))
                        } else {
                            ModuleExportName::IdentifierReference(IdentifierReference::new(s, name, &self.b))
                        };
                        (local, ModuleExportName::IdentifierName(IdentifierName::new(s, name, &self.b)))
                    };
                    let x = ExportSpecifier::new(self.since(n), local, exported, ImportOrExportKind::Value, &self.b);
                    self.push(x);
                    self.eat(SEP);
                }
                self.i += 1;
                let list = self.take(base);
                if from {
                    self.i += 1;
                    let (source, with) = self.source();
                    Statement::ExportFromDeclaration(ExportFromDeclaration::boxed(self.since(s), list, source, ImportOrExportKind::Value, with, &self.b))
                } else {
                    self.eat(SEMI);
                    Statement::ExportNamedDeclaration(ExportNamedDeclaration::boxed(self.since(s), list, ImportOrExportKind::Value, &self.b))
                }
            }
            _ => {
                let d = match self.stmt() {
                    Statement::VariableDeclaration(d) => Declaration::VariableDeclaration(d),
                    Statement::FunctionDeclaration(d) => Declaration::FunctionDeclaration(d),
                    Statement::ClassDeclaration(d) => Declaration::ClassDeclaration(d),
                    _ => unreachable!("not a declaration"),
                };
                Statement::ExportDeclaration(ExportDeclaration::boxed(self.since(s), d, &self.b))
            }
        }
    }

    // ---- expressions ----

    /// Expression with commas.
    fn expression(&mut self) -> Expression<'a> {
        let s = self.start();
        let first = self.assign(MAX);
        if !self.at(SEQ) {
            return first;
        }
        let base = self.list.len();
        self.push(first);
        while self.eat(SEQ) {
            let e = self.assign(MAX);
            self.push(e);
        }
        let list = self.take(base);
        Expression::new_sequence_expression(self.since(s), list, &self.b)
    }

    /// Expression without commas, up to token `end` or the first token that does not continue it.
    pub(crate) fn assign(&mut self, end: usize) -> Expression<'a> {
        let s = self.start();
        let i = self.i;
        let mut left = match self.role(i) {
            REF => {
                let name = self.name(i);
                self.i += 1;
                Expression::new_identifier(self.span(i), name, &self.b)
            }
            LIT => {
                self.i += 1;
                self.literal(i)
            }
            OBJECT_TGT | ARRAY_TGT => {
                let left = self.target_pattern();
                let end = self.link(self.i);
                self.i += 1;
                let right = self.assign(end);
                Expression::new_assignment_expression(self.since(s), AssignmentOperator::Assign, left, right, &self.b)
            }
            _ => self.operand(),
        };
        loop {
            let i = self.i;
            if i >= end {
                return left;
            }
            match self.role(i) {
                DOT => {
                    self.i += 2;
                    left = self.named(s, left, i + 1, false);
                }
                CALL => {
                    let args = self.arguments();
                    left = Expression::new_call_expression(self.since(s), left, None, args, false, &self.b);
                }
                BIN => {
                    self.i += 1;
                    let right = self.assign(self.link(i));
                    left = self.binary(s, self.kind(i), left, right);
                }
                ASSIGN => {
                    self.i += 1;
                    let right = self.assign(self.link(i));
                    let left_ = AssignmentTarget::from(simple_target(left));
                    left = Expression::new_assignment_expression(self.since(s), assignment_operator(self.kind(i)), left_, right, &self.b);
                }
                INDEX => {
                    let e = self.head();
                    left = Expression::new_computed_member_expression(self.since(s), left, e, false, &self.b);
                }
                COND_Q => {
                    self.i += 1;
                    let then = self.assign(MAX);
                    let end = self.link(self.i);
                    self.i += 1;
                    let other = self.assign(end);
                    left = Expression::new_conditional_expression(self.since(s), left, then, other, &self.b);
                }
                POSTFIX => {
                    self.i += 1;
                    left = Expression::new_update_expression(self.since(s), update_operator(self.kind(i)), false, simple_target(left), &self.b);
                }
                QDOT => left = self.chain(s, left),
                TAGGED | TAG_HEAD => {
                    let quasi = self.template();
                    left = Expression::new_tagged_template_expression(self.since(s), left, None, quasi, &self.b);
                }
                _ => return left,
            }
        }
    }

    #[inline(always)]
    fn binary(&mut self, s: u32, kind: u8, left: Expression<'a>, right: Expression<'a>) -> Expression<'a> {
        let span = self.since(s);
        if is_logical(kind) {
            let op = match kind {
                k::AmpAmp => LogicalOperator::And,
                k::PipePipe => LogicalOperator::Or,
                _ => LogicalOperator::Coalesce,
            };
            return Expression::new_logical_expression(span, left, op, right, &self.b);
        }
        Expression::new_binary_expression(span, left, binary_operator(kind), right, &self.b)
    }

    /// `left.name` or `left.#name` with the name in token `i`.
    #[inline(always)]
    pub(crate) fn named(&mut self, s: u32, left: Expression<'a>, i: usize, optional: bool) -> Expression<'a> {
        let span = Span::new(s, self.span(i).end);
        if is_private(self.kind(i)) {
            let p = self.private(i);
            return Expression::new_private_field_expression(span, left, p, optional, &self.b);
        }
        let name = self.name(i);
        let name = IdentifierName::new(self.span(i), name, &self.b);
        Expression::new_static_member_expression(span, left, name, optional, &self.b)
    }

    /// The rest of a member chain from its first `?.` on.
    pub(crate) fn chain(&mut self, s: u32, mut left: Expression<'a>) -> Expression<'a> {
        loop {
            let optional = self.eat(QDOT);
            let i = self.i;
            left = match self.role(i) {
                CALL => {
                    let args = self.arguments();
                    Expression::new_call_expression(self.since(s), left, None, args, optional, &self.b)
                }
                INDEX => {
                    let e = self.head();
                    Expression::new_computed_member_expression(self.since(s), left, e, optional, &self.b)
                }
                r if optional || r == DOT => {
                    let n = i + (r == DOT) as usize;
                    self.i = n + 1;
                    self.named(s, left, n, optional)
                }
                _ => break,
            };
        }
        let e = match left {
            Expression::CallExpression(b) => ChainElement::CallExpression(b),
            Expression::StaticMemberExpression(b) => ChainElement::StaticMemberExpression(b),
            Expression::ComputedMemberExpression(b) => ChainElement::ComputedMemberExpression(b),
            Expression::PrivateFieldExpression(b) => ChainElement::PrivateFieldExpression(b),
            _ => unreachable!(),
        };
        Expression::new_chain_expression(self.since(s), e, &self.b)
    }

    fn arguments(&mut self) -> AVec<'a, Argument<'a>> {
        self.i += 1;
        let base = self.list.len();
        while !self.at(CLOSE) {
            let a = if self.at(SPREAD) { Argument::SpreadElement(self.spread()) } else { Argument::from(self.assign(MAX)) };
            self.push(a);
            self.eat(SEP);
        }
        self.i += 1;
        self.take(base)
    }
    pub(crate) fn spread(&mut self) -> Box<'a, SpreadElement<'a>> {
        let s = self.start();
        self.i += 1;
        let e = self.assign(MAX);
        SpreadElement::boxed(self.since(s), e, &self.b)
    }

    pub(crate) fn template(&mut self) -> TemplateLiteral<'a> {
        let i = self.i;
        self.i += 1;
        let first = self.quasi(i);
        let whole = self.span(i);
        let base = self.list.len();
        self.push(first);
        if matches!(self.role(i), TAGGED | LIT) {
            let quasis = self.take(base);
            return TemplateLiteral::new(whole, quasis, AVec::new_in(&self.b), &self.b);
        }
        // Expressions and strings alternate: count them on the way and sort them apart at the end.
        let mut n = 0;
        loop {
            let e = self.expression();
            let last = self.at(TPL_TAIL);
            let q = self.quasi(self.i);
            self.i += 1;
            self.push(e);
            self.push(q);
            n += 1;
            if last {
                break;
            }
        }
        let mut quasis = AVec::with_capacity_in(n + 1, &self.b);
        let mut expressions = AVec::with_capacity_in(n, &self.b);
        // SAFETY: that is what was pushed.
        unsafe {
            let mut p = self.list.as_ptr().add(base);
            quasis.push(p.cast::<TemplateElement>().read());
            p = p.add(size_of::<TemplateElement>() / 8);
            for _ in 0..n {
                expressions.push(p.cast::<Expression>().read());
                p = p.add(size_of::<Expression>() / 8);
                quasis.push(p.cast::<TemplateElement>().read());
                p = p.add(size_of::<TemplateElement>() / 8);
            }
            self.list.set_len(base);
        }
        TemplateLiteral::new(self.since(whole.start), quasis, expressions, &self.b)
    }

    #[inline(always)]
    pub(crate) fn literal(&mut self, i: usize) -> Expression<'a> {
        let s = self.span(i);
        match self.kind(i) {
            k::String => {
                let x = self.string(i);
                Expression::StringLiteral(Box::new_in(x, &self.b))
            }
            k::Number => Expression::NumericLiteral(self.number(i)),
            k::KwTrue => Expression::new_boolean_literal(s, true, &self.b),
            k::KwFalse => Expression::new_boolean_literal(s, false, &self.b),
            k::KwNull => Expression::new_null_literal(s, &self.b),
            k::RegExp => self.regex(i),
            k::BigInt => Expression::BigIntLiteral(self.bigint(i)),
            _ => {
                self.i -= 1;
                let t = self.template();
                Expression::TemplateLiteral(Box::new_in(t, &self.b))
            }
        }
    }

    /// Everything an expression can start with, apart from names, literals and patterns.
    pub(crate) fn operand(&mut self) -> Expression<'a> {
        let i = self.i;
        let s = self.start();
        match self.role(i) {
            THIS => {
                self.i += 1;
                Expression::new_this_expression(self.span(i), &self.b)
            }
            SUPER => {
                self.i += 1;
                Expression::new_super(self.span(i), &self.b)
            }
            GROUP => {
                let mut e = self.head();
                match &mut e {
                    Expression::FunctionExpression(f) => f.pife = true,
                    Expression::ArrowFunctionExpression(f) => f.pife = true,
                    _ => {}
                }
                Expression::new_parenthesized_expression(self.since(s), e, &self.b)
            }
            ARRAY => {
                self.i += 1;
                let base = self.list.len();
                while !self.at(CLOSE) {
                    let e = match self.role(self.i) {
                        SEP => ArrayExpressionElement::Elision(self.elision()),
                        SPREAD => ArrayExpressionElement::SpreadElement(self.spread()),
                        _ => ArrayExpressionElement::from(self.assign(MAX)),
                    };
                    self.push(e);
                    self.eat(SEP);
                }
                self.i += 1;
                let list = self.take(base);
                Expression::new_array_expression(self.since(s), list, &self.b)
            }
            OBJECT => {
                self.i += 1;
                let base = self.list.len();
                while !self.at(CLOSE) {
                    let p = self.property();
                    self.push(p);
                    self.eat(SEP);
                }
                self.i += 1;
                let list = self.take(base);
                Expression::new_object_expression(self.since(s), list, &self.b)
            }
            TPL_HEAD => {
                let t = self.template();
                Expression::TemplateLiteral(Box::new_in(t, &self.b))
            }
            FN_EXPR => Expression::FunctionExpression(self.function(FunctionType::FunctionExpression, false)),
            CLASS_EXPR => Expression::ClassExpression(self.class(ClassType::ClassExpression)),
            BIND | ARROW_PARAMS => self.arrow(),
            ASYNC if self.role(i + 1) == FN_EXPR => Expression::FunctionExpression(self.function(FunctionType::FunctionExpression, true)),
            ASYNC => self.arrow(),
            UNARY => {
                self.i += 1;
                let e = self.assign(self.link(i));
                Expression::new_unary_expression(self.since(s), unary_operator(self.kind(i)), e, &self.b)
            }
            PREFIX => {
                self.i += 1;
                let e = simple_target(self.assign(self.link(i)));
                Expression::new_update_expression(self.since(s), update_operator(self.kind(i)), true, e, &self.b)
            }
            AWAIT => {
                self.i += 1;
                let e = self.assign(self.link(i));
                Expression::new_await_expression(self.since(s), e, &self.b)
            }
            YIELD => {
                self.i += 1;
                let delegate = self.eat(YIELD_STAR);
                let end = self.link(i);
                let e = if self.i < end { Some(self.assign(end)) } else { None };
                Expression::new_yield_expression(self.since(s), delegate, e, &self.b)
            }
            NEW => {
                self.i += 1;
                let callee = self.callee();
                let args = if self.at(NEWARGS) { self.arguments() } else { AVec::new_in(&self.b) };
                Expression::new_new_expression(self.since(s), callee, None, args, &self.b)
            }
            META => {
                self.i += 3;
                let span = self.since(s);
                if self.kind(i) == k::KwNew { Expression::new_new_target(span, &self.b) } else { Expression::new_import_meta(span, &self.b) }
            }
            IMPORT_CALL => {
                self.i += 2;
                let source = self.assign(MAX);
                self.eat(SEP);
                let options = if self.at(CLOSE) { None } else { Some(self.assign(MAX)) };
                self.eat(SEP);
                self.i += 1;
                Expression::new_import_expression(self.since(s), source, options, None, &self.b)
            }
            NAME => {
                // `#name in right`
                let left = self.private(i);
                self.i += 2;
                let right = self.assign(self.link(i + 1));
                Expression::new_private_in_expression(self.since(s), left, right, &self.b)
            }
            r => unreachable!("no expression starts with {} at token {i}", NAMES[r as usize]),
        }
    }

    /// What `new` constructs: an operand and its members, without calls.
    fn callee(&mut self) -> Expression<'a> {
        let i = self.i;
        let s = self.start();
        let mut left = match self.role(i) {
            REF => {
                let name = self.name(i);
                self.i += 1;
                Expression::new_identifier(self.span(i), name, &self.b)
            }
            LIT => {
                self.i += 1;
                self.literal(i)
            }
            _ => self.operand(),
        };
        loop {
            let i = self.i;
            left = match self.role(i) {
                DOT => {
                    self.i += 2;
                    self.named(s, left, i + 1, false)
                }
                INDEX => {
                    let e = self.head();
                    Expression::new_computed_member_expression(self.since(s), left, e, false, &self.b)
                }
                TAGGED | TAG_HEAD => {
                    let quasi = self.template();
                    Expression::new_tagged_template_expression(self.since(s), left, None, quasi, &self.b)
                }
                _ => return left,
            };
        }
    }

    pub(crate) fn property(&mut self) -> ObjectPropertyKind<'a> {
        let i = self.i;
        let s = self.start();
        match self.role(i) {
            KEY if self.role(i + 1) == PROP_COLON => {
                let key = self.key();
                self.i += 1;
                let value = self.assign(MAX);
                ObjectPropertyKind::ObjectProperty(ObjectProperty::boxed(self.since(s), key, value, false, &self.b))
            }
            SPREAD => ObjectPropertyKind::SpreadProperty(self.spread()),
            SHORT => {
                let name = self.name(i);
                let span = self.span(i);
                self.i += 1;
                let key = PropertyKey::StaticIdentifier(IdentifierName::boxed(span, name, &self.b));
                let value = Expression::new_identifier(span, name, &self.b);
                ObjectPropertyKind::ObjectProperty(ObjectProperty::boxed(span, key, value, true, &self.b))
            }
            _ => {
                let m = self.modifiers();
                let key = self.key();
                if self.at(PARAMS) {
                    let kind = if m.get {
                        ObjectMethodKind::Get
                    } else if m.set {
                        ObjectMethodKind::Set
                    } else {
                        ObjectMethodKind::Method
                    };
                    let f = self.start();
                    let value = self.function_rest(f, FunctionType::FunctionExpression, None, m.star, m.wait, FormalParameterKind::UniqueFormalParameters);
                    return ObjectPropertyKind::MethodProperty(ObjectMethodProperty::boxed(self.since(s), kind, key, value, &self.b));
                }
                self.i += 1;
                let value = self.assign(MAX);
                ObjectPropertyKind::ObjectProperty(ObjectProperty::boxed(self.since(s), key, value, false, &self.b))
            }
        }
    }
}

#[derive(Default)]
struct Modifiers {
    wait: bool,
    star: bool,
    get: bool,
    set: bool,
}

pub fn binary_operator(kind: u8) -> BinaryOperator {
    use BinaryOperator::*;
    match kind {
        k::EqEq => Equality,
        k::BangEq => Inequality,
        k::EqEqEq => StrictEquality,
        k::BangEqEq => StrictInequality,
        k::Lt => LessThan,
        k::Le => LessEqualThan,
        k::Gt => GreaterThan,
        k::Ge => GreaterEqualThan,
        k::Plus => Addition,
        k::Minus => Subtraction,
        k::Star => Multiplication,
        k::Slash => Division,
        k::Percent => Remainder,
        k::StarStar => Exponential,
        k::LShift => ShiftLeft,
        k::RShift => ShiftRight,
        k::URShift => ShiftRightZeroFill,
        k::Pipe => BitwiseOR,
        k::Caret => BitwiseXOR,
        k::Amp => BitwiseAnd,
        k::KwIn => In,
        _ => Instanceof,
    }
}
pub fn assignment_operator(kind: u8) -> AssignmentOperator {
    use AssignmentOperator::*;
    match kind {
        k::Eq => Assign,
        k::PlusEq => Addition,
        k::MinusEq => Subtraction,
        k::StarEq => Multiplication,
        k::SlashEq => Division,
        k::PercentEq => Remainder,
        k::StarStarEq => Exponential,
        k::LShiftEq => ShiftLeft,
        k::RShiftEq => ShiftRight,
        k::URShiftEq => ShiftRightZeroFill,
        k::PipeEq => BitwiseOR,
        k::CaretEq => BitwiseXOR,
        k::AmpEq => BitwiseAnd,
        k::PipePipeEq => LogicalOr,
        k::AmpAmpEq => LogicalAnd,
        _ => LogicalNullish,
    }
}
pub fn unary_operator(kind: u8) -> UnaryOperator {
    use UnaryOperator::*;
    match kind {
        k::Plus => UnaryPlus,
        k::Minus => UnaryNegation,
        k::Bang => LogicalNot,
        k::Tilde => BitwiseNot,
        k::KwTypeof => Typeof,
        k::KwVoid => Void,
        _ => Delete,
    }
}
fn update_operator(kind: u8) -> UpdateOperator {
    if kind == k::PlusPlus { UpdateOperator::Increment } else { UpdateOperator::Decrement }
}

/// `Ident::from`, without its branches on the length: names are too irregular to predict.
/// The checker compares every name with oxc's.
///
/// # Safety
/// `s` is not empty, and four bytes are readable from its start on even if it is shorter. So it is for names in the source.
#[inline(always)]
pub(crate) unsafe fn hashed(s: &str) -> Ident<'_> {
    let (p, len) = (s.as_ptr(), s.len());
    // SAFETY: as above; an `Ident` is an address, a length and the hash.
    unsafe {
        let hash = name_hash(p, p, len);
        std::mem::transmute::<[u64; 2], Ident>([p as u64, len as u64 | (hash as u64) << 32])
    }
}
/// The hash that an `Ident` keeps with its name.
///
/// # Safety
/// `p` has `len` bytes, at least one. `wide` is `p`, or four readable bytes anywhere if the name has less than four.
#[inline(always)]
pub(crate) unsafe fn name_hash(p: *const u8, wide: *const u8, len: usize) -> u32 {
    const SEED1: u32 = 0x9E37_79B9;
    const SEED2: u32 = 0x85EB_CA6B;
    // SAFETY: from four bytes on all offsets are inside the name; below that they are 0, and what is read there is not used.
    unsafe {
        let read = |at: usize| wide.add(at).cast::<u32>().read_unaligned();
        let short = len < 4;
        let long = len > 16;
        // Exact for 32-bit numbers.
        let (third, two) = ((len * 0xAAAA_AAAB) >> 33, (2 * len * 0xAAAA_AAAB) >> 33);
        let at1 = if long { third } else { (len >> 1).saturating_sub(2) };
        let at2 = if long { two } else { 0 };
        let mid1 = read(at1) & if len > 8 { u32::MAX } else { 0 };
        let mid2 = read(at2) & if long { u32::MAX } else { 0 };
        let (a, b) = (read(0) ^ mid1, mid2 ^ read(len.max(4) - 4));
        let packed = (*p as u32) << 16 | (*p.add(len >> 1) as u32) << 8 | *p.add(len - 1) as u32;
        let (a, b) = (std::hint::select_unpredictable(short, packed, a), std::hint::select_unpredictable(short, packed, b));
        let m = (a ^ SEED1) as u64 * (b ^ SEED2) as u64;
        m as u32 ^ (m >> 32) as u32
    }
}
