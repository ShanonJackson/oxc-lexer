//! Statements, lists of them, and the program.
use crate::nodes::*;
use crate::parser::*;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, set_end};
use ast_common::tag;
use oxc_ast::ast::*;
use std::ptr::null_mut;

/// How many words a `VariableDeclarator` and a `SwitchCase` have.
const SEVEN: usize = 7;

/// The context of what is directly inside of a block.
const fn nested(ctx: u32) -> u32 {
    ctx & !(OUTER | ALONE | FUNCTION_TOO)
}
/// The context of the body of a loop.
const fn body_of_loop(ctx: u32) -> u32 {
    ctx & !FUNCTION_TOO | ALONE
}

impl<'a, const LEAVES: bool> Parser<'a, '_, LEAVES> {
    /// The whole program: its directives and statements as vectors at `directives` and `body`. If the source type does not say whether it is a module, it is read
    /// as one unless `script` is set, and `found` tells what it is.
    ///
    /// # Safety
    /// Both need room for three words.
    pub unsafe fn program(&mut self, script: bool, directives: *mut u8, body: *mut u8) {
        let source_type = self.input.source_type;
        let mut ctx = IN | ANY;
        if source_type.is_module() {
            ctx |= AWAIT | OUTER;
        } else if source_type.is_unambiguous() {
            ctx |= if script { UNDECIDED | OUTER } else { AWAIT | UNDECIDED | OUTER };
        } else if source_type.is_commonjs() {
            // It is the body of a function.
            ctx |= RETURN;
        }
        if self.ts {
            ctx |= OUTER;
        }
        if source_type.is_typescript_definition() {
            ctx |= AMBIENT;
        }
        let mut p = (self.k(0) == Hashbang) as usize;
        let base = self.top;
        if self.k(p) == String { p = self.directives(p, ctx, directives) } else { self.empty(directives) }
        p = self.statements(p, ctx);
        if p < self.n {
            // `}`
            self.fail(p);
        }
        if self.covers != 0 {
            self.fail(self.cover);
        }
        if let Some(&part) = self.illegal.first() {
            self.fail(part as usize);
        }
        self.list(base, body);
    }

    /// Pushes the statements up to a `}` or the end of the file.
    #[inline(always)]
    pub(crate) unsafe fn statements(&mut self, mut p: usize, ctx: u32) -> usize {
        while !matches!(self.k(p), RBrace | Eof) {
            let (v, q) = self.statement(p, ctx);
            self.push(v);
            p = q;
        }
        p
    }

    /// Any statement or declaration.
    pub unsafe fn statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.full() {
            return self.refuse(p);
        }
        let k = self.k(p);
        match k {
            Ident => return if self.k(p + 1) == Colon { self.labeled(p, ctx) } else { self.expression_statement(p, ctx) },
            LBrace => {
                let (node, q) = self.block(p, nested(ctx));
                return (Val::new(tag!(Statement::BlockStatement), node), q);
            }
            Semi => return (self.bare(tag!(Statement::EmptyStatement), p, p + 1, id(p, 2)), p + 1),
            KwConst if self.ts && self.k(p + 1) == KwEnum => return self.enumeration(p, ctx),
            KwVar => return self.variable_statement(p, VariableDeclarationKind::Var, ctx),
            KwConst => {
                if ctx & ALONE != 0 {
                    return self.refuse(p);
                }
                return self.variable_statement(p, VariableDeclarationKind::Const, ctx);
            }
            KwLet => {
                let next = self.k(p + 1);
                if ctx & ALONE == 0 {
                    if self.is(p + 1, IDENTISH) || matches!(next, LBrace | LBracket) {
                        return self.variable_statement(p, VariableDeclarationKind::Let, ctx);
                    }
                } else if next == LBracket {
                    return self.refuse(p);
                }
                // A name
            }
            KwIf => return self.if_statement(p, ctx),
            KwReturn => {
                if ctx & RETURN == 0 {
                    return self.refuse(p);
                }
                let mut q = p + 1;
                let mut v = Val(NONE_EXPRESSION as u64);
                if !matches!(self.k(q), Semi | RBrace | Eof) && !self.nl(q) {
                    (v, q) = self.expression(q, fresh(ctx));
                }
                let q = self.semicolon(q);
                return (self.one(tag!(Statement::ReturnStatement), p, q, id(p, 2), 0, v), q);
            }
            KwFor => return self.for_statement(p, ctx),
            KwWhile => {
                let (test, q) = self.condition(p + 1, ctx);
                let (body, q) = self.statement(q, body_of_loop(ctx));
                return (self.two(tag!(Statement::WhileStatement), p, q, id(p, 2), 0, test, body), q);
            }
            KwDo => {
                let (body, q) = self.statement(p + 1, body_of_loop(ctx));
                let q = self.expect(q, KwWhile);
                let (test, q) = self.condition(q, ctx);
                let q = q + (self.k(q) == Semi) as usize;
                return (self.two(tag!(Statement::DoWhileStatement), p, q, id(p, 2), 0, body, test), q);
            }
            KwThrow => {
                if self.nl(p + 1) {
                    return self.refuse(p + 1);
                }
                let (v, q) = self.expression(p + 1, fresh(ctx));
                let q = self.semicolon(q);
                return (self.one(tag!(Statement::ThrowStatement), p, q, id(p, 2), 0, v), q);
            }
            KwBreak | KwContinue => {
                let node = self.take(48);
                let mut q = p + 1;
                if self.is_name(q, ctx) && !self.nl(q) {
                    self.name_at(node.add(16), q, 0);
                    q += 1;
                } else {
                    copy(self.blank.label.as_ptr().cast(), node.add(16), 4);
                }
                let q = self.semicolon(q);
                self.head(node, p, q, id(p, 2), 0);
                return (Val::new(if k == KwBreak { tag!(Statement::BreakStatement) } else { tag!(Statement::ContinueStatement) }, node), q);
            }
            KwTry => return self.try_statement(p, ctx),
            KwSwitch => return self.switch_statement(p, ctx),
            KwWith => {
                let (object, q) = self.condition(p + 1, ctx);
                let (body, q) = self.statement(q, body_of_loop(ctx));
                return (self.two(tag!(Statement::WithStatement), p, q, id(p, 2), NO_SCOPE, object, body), q);
            }
            KwDebugger => {
                let q = self.semicolon(p + 1);
                return (self.bare(tag!(Statement::DebuggerStatement), p, q, id(p, 2)), q);
            }
            KwFunction => {
                if ctx & ALONE != 0 && (ctx & FUNCTION_TOO == 0 || self.k(p + 1) == Star) {
                    return self.refuse(p);
                }
                return self.function_declaration(p, p, 0, ctx, false);
            }
            KwClass | At => {
                if ctx & ALONE != 0 {
                    return self.refuse(p);
                }
                return self.class_statement(p, ctx);
            }
            KwAsync if self.k(p + 1) == KwFunction && !self.nl(p + 1) => {
                if ctx & ALONE != 0 {
                    return self.refuse(p);
                }
                return self.function_declaration(p, p + 1, AWAIT, ctx, false);
            }
            KwImport if !matches!(self.k(p + 1), LParen | Dot) => {
                return if ctx & (OUTER | ALONE) == OUTER { self.import(p, ctx) } else { self.refuse(p) };
            }
            KwExport => return if ctx & (OUTER | ALONE) == OUTER { self.export(p, ctx) } else { self.refuse(p) },
            KwUsing | KwAwait if self.is_using(p) => return self.using_statement(p, ctx),
            KwEnum if self.ts => return if ctx & ALONE == 0 { self.enumeration(p, ctx) } else { self.refuse(p) },
            KwAbstract..=KwUnknown if self.k(p + 1) != Colon => {
                let (v, q) = self.typescript_statement(p, ctx);
                if q != 0 {
                    // `if (a) type b = c`
                    return if ctx & ALONE == 0 { (v, q) } else { self.refuse(p) };
                }
            }
            _ => {}
        }
        if self.k(p + 1) == Colon && self.is(p, IDENTISH) {
            return if self.is_name(p, ctx) { self.labeled(p, ctx) } else { self.refuse(p) };
        }
        self.expression_statement(p, ctx)
    }

    unsafe fn expression_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.expression(p, fresh(ctx));
        // JavaScript has no kind for `using`.
        if q == p + 1 && self.is(q, IDENTISH) && self.is_using(p) {
            return self.using_statement(p, ctx);
        }
        let q = self.semicolon(q);
        // The last token has this id left, unless it is the end of a template.
        let which = 3 - 2 * matches!(self.k(q - 1), TemplateNoSub | TemplateTail) as u32;
        (self.one(tag!(Statement::ExpressionStatement), p, q, id(q - 1, which), 0, v), q)
    }

    /// `a: b`
    unsafe fn labeled(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let node = self.take(64);
        self.name_at(node.add(16), p, 0);
        // A label may name a function, but not where the labelled statement itself could not be one.
        let ctx = if ctx & ALONE == 0 { ctx | ALONE | FUNCTION_TOO } else { ctx };
        let (body, q) = self.statement(p + 2, ctx);
        self.head(node, p, q, id(p + 1, 2), 0);
        body.write(node.add(48));
        (Val::new(tag!(Statement::LabeledStatement), node), q)
    }

    /// `{ .. }`: a `BlockStatement`.
    pub(crate) unsafe fn block(&mut self, open: usize, ctx: u32) -> (*mut u8, usize) {
        if self.k(open) != LBrace {
            let q = self.fail(open);
            return (self.nothing().node(), q);
        }
        let base = self.top;
        let q = self.statements(open + 1, ctx);
        let q = self.expect(q, RBrace);
        let node = self.node(40, open, q, id(open, 2), NO_SCOPE);
        self.list(base, node.add(16));
        (node, q)
    }

    /// `( expression )`
    #[inline(always)]
    unsafe fn condition(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.k(p) != LParen {
            return self.refuse(p);
        }
        let (v, q) = self.expression(p + 1, fresh(ctx));
        (v, self.expect(q, RParen))
    }

    unsafe fn if_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (test, q) = self.condition(p + 1, ctx);
        let ctx = ctx | ALONE | FUNCTION_TOO;
        let (consequent, mut q) = self.statement(q, ctx);
        let mut alternate = Val(NONE_STATEMENT as u64);
        if self.k(q) == KwElse {
            (alternate, q) = self.statement(q + 1, ctx);
        }
        (self.three(tag!(Statement::IfStatement), p, q, id(p, 2), test, consequent, alternate), q)
    }

    unsafe fn try_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let ctx = nested(ctx);
        let (block, mut q) = self.block(p + 1, ctx);
        let (mut handler, mut finalizer) = (null_mut(), null_mut());
        if self.k(q) == KwCatch {
            let catch = q;
            handler = self.take(64);
            q += 1;
            if self.k(q) == LParen {
                let start = q + 1;
                let (v, e) = self.binding(start, ctx);
                v.write(handler.add(32));
                q = e;
                let mut annotation = std::ptr::null();
                if self.ts && self.k(q) == Colon {
                    (annotation, q) = self.annotation(q, ctx);
                }
                *handler.cast::<*const u8>().add(6) = annotation;
                self.head(handler.add(16), start, q, id(start, 3), 0);
                q = self.expect(q, RParen);
            } else {
                copy(self.blank.catch.as_ptr().cast(), handler.add(16), 5);
            }
            let (body, e) = self.block(q, ctx);
            q = e;
            *handler.cast::<*mut u8>().add(7) = body;
            self.head(handler, catch, q, id(catch, 2), NO_SCOPE);
        }
        if self.k(q) == KwFinally {
            (finalizer, q) = self.block(q + 1, ctx);
        } else if handler.is_null() {
            return self.refuse(q);
        }
        let node = self.node(40, p, q, id(p, 2), 0);
        *node.cast::<*mut u8>().add(2) = block;
        *node.cast::<*mut u8>().add(3) = handler;
        *node.cast::<*mut u8>().add(4) = finalizer;
        (Val::new(tag!(Statement::TryStatement), node), q)
    }

    unsafe fn switch_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (discriminant, q) = self.condition(p + 1, ctx);
        let mut q = self.expect(q, LBrace);
        let ctx = nested(ctx);
        let base = self.top;
        let mut default = false;
        loop {
            let case = q;
            let entry = self.top.cast::<u8>();
            let mut test = Val(NONE_EXPRESSION as u64);
            match self.k(q) {
                KwCase => (test, q) = self.expression(q + 1, fresh(ctx)),
                KwDefault if !default => (default, q) = (true, q + 1),
                _ => break,
            }
            q = self.expect(q, Colon);
            self.top = self.top.add(SEVEN);
            let statements = self.top;
            while !matches!(self.k(q), KwCase | KwDefault | RBrace | Eof) {
                let (v, e) = self.statement(q, ctx);
                self.push(v);
                q = e;
            }
            self.head(entry, case, q, id(case, 2), 0);
            test.write(entry.add(16));
            self.list(statements, entry.add(32));
        }
        let q = self.expect(q, RBrace);
        let node = self.node(56, p, q, id(p, 2), NO_SCOPE);
        discriminant.write(node.add(16));
        self.structs(base, SEVEN, node.add(32));
        (Val::new(tag!(Statement::SwitchStatement), node), q)
    }

    /// `/* @__NO_SIDE_EFFECTS__ */` in front of token `p` applies to the function that the statement `v` declares, exports or gives a name to with `const`.
    #[inline(never)]
    pub(crate) unsafe fn apply_to_statement(&mut self, p: usize, mut v: Val) {
        while !self.failed() && self.no_side_effects(p).is_some() {
            let node = v.node();
            v = match v.tag() {
                EXPORT_DECLARATION => Val::read(node.add(16)),
                EXPORT_DEFAULT => {
                    v = Val::read(node.add(16));
                    if v.tag() != tag!(ExportDefaultDeclarationKind::FunctionDeclaration) && !matches!(v.tag(), FUNCTION | ARROW) {
                        return;
                    }
                    return self.apply_no_side_effects(p, v);
                }
                FUNCTION_DECLARATION => return self.apply_no_side_effects(p, v.with_tag(FUNCTION)),
                VARIABLES if *node.add(12) == VariableDeclarationKind::Const as u8 => {
                    let value = Val::read((*node.cast::<*mut u8>().add(2)).add(40));
                    if matches!(value.tag(), FUNCTION | ARROW) {
                        self.apply_no_side_effects(p, value);
                    }
                    return;
                }
                _ => return,
            }
        }
    }

    // ---- variables

    unsafe fn variable_statement(&mut self, p: usize, kind: VariableDeclarationKind, ctx: u32) -> (Val, usize) {
        let (node, q) = self.variables(p, p, kind, ctx);
        let (v, q) = self.end_of_variables(node, q);
        if self.marked {
            self.apply_to_statement(p, v);
        }
        (v, q)
    }
    #[inline(always)]
    unsafe fn end_of_variables(&mut self, node: *mut u8, q: usize) -> (Val, usize) {
        let q = self.semicolon(q);
        set_end(node, self.end(q - 1));
        (Val::new(VARIABLES, node), q)
    }
    /// `var a = 1, {b} = c` with the keyword at `p`, but without the `;`: a `VariableDeclaration`.
    pub(crate) unsafe fn variables(&mut self, first: usize, p: usize, kind: VariableDeclarationKind, ctx: u32) -> (*mut u8, usize) {
        let base = self.top;
        let mut q = p + 1;
        loop {
            let entry = self.top;
            self.top = entry.add(SEVEN);
            let start = q;
            let (v, e) = self.binding(q, ctx);
            q = e;
            // A pattern needs a value unless it stands in the head of a for-in or for-of loop.
            let needs_value = v.tag() != BOUND && self.k(q) != Colon;
            let (mut annotation, mut definite) = (std::ptr::null(), false);
            if self.ts {
                if self.k(q) == Bang && self.k(q + 1) == Colon && v.tag() == BOUND && !self.nl(q) {
                    definite = true;
                    q += 1;
                }
                if self.k(q) == Colon {
                    (annotation, q) = self.annotation(q, ctx);
                }
            }
            let mut value = Val(NONE_EXPRESSION as u64);
            if self.k(q) == Eq {
                (value, q) = self.binary(q + 1, COMMA, ctx);
            } else if needs_value && ctx & AMBIENT == 0 && (ctx & IN != 0 || start != p + 1 || !matches!(self.k(q), KwOf | KwIn)) {
                q = self.fail(q);
            }
            self.head(entry.cast(), start, q, id(start, 3), definite as u32);
            v.write(entry.add(2).cast());
            *entry.add(4) = annotation as u64;
            value.write(entry.add(5).cast());
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        let node = self.node(40, first, q, id(p, 2), kind as u32);
        self.structs(base, SEVEN, node.add(16));
        (node, q)
    }

    /// Whether `using a` or `await using a` stands at `p`.
    #[inline(never)]
    unsafe fn is_using(&self, p: usize) -> bool {
        let q = p + (self.k(p) == KwAwait) as usize;
        let word = self.k(q) == KwUsing || !self.ts && self.is_word(q, "using");
        word && self.is(q + 1, IDENTISH) && (self.k(q + 1) != KwOf || self.k(q + 2) == Eq) && (q == p || !self.nl(q)) && !self.nl(q + 1)
    }
    unsafe fn using_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if ctx & ALONE != 0 {
            return self.refuse(p);
        }
        let (node, q) = self.using_variables(p, ctx);
        self.end_of_variables(node, q)
    }
    unsafe fn using_variables(&mut self, p: usize, ctx: u32) -> (*mut u8, usize) {
        let await_too = self.k(p) == KwAwait;
        if await_too {
            self.is_module(ctx);
        }
        self.variables(p, p + await_too as usize, if await_too { VariableDeclarationKind::AwaitUsing } else { VariableDeclarationKind::Using }, ctx)
    }

    // ---- loops

    unsafe fn for_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let mut open = p + 1;
        let await_too = self.k(open) == KwAwait;
        if await_too {
            if ctx & AWAIT == 0 {
                return self.refuse(open);
            }
            self.is_module(ctx);
            open += 1;
        }
        let start = self.expect(open, LParen);
        let mut q = start;
        let outside = ctx & !IN;
        // What stands in front of the first `;`, or in front of `in` or `of`
        let mut left = Val(NONE_INIT as u64);
        let next = self.k(q + 1);
        let declares = match self.k(q) {
            Semi => false,
            KwVar | KwConst => true,
            KwLet => {
                self.is(q + 1, IDENTISH) && next != KwOf || matches!(next, LBrace | LBracket) || next == KwOf && self.k(q + 2) != RParen
            }
            KwUsing | KwAwait => self.is_using(q),
            Ident => self.is(q + 1, IDENTISH) && self.is_using(q),
            _ => false,
        };
        if declares {
            let (node, e) = match self.k(q) {
                KwVar => self.variables(q, q, VariableDeclarationKind::Var, outside),
                KwLet => self.variables(q, q, VariableDeclarationKind::Let, outside),
                KwConst => self.variables(q, q, VariableDeclarationKind::Const, outside),
                _ => self.using_variables(q, outside),
            };
            q = e;
            left = Val::new(tag!(ForStatementInit::VariableDeclaration), node);
            if matches!(self.k(q), KwOf | KwIn) && !self.failed() && !self.is_one_binding(node, self.k(start) == KwVar && self.k(q) == KwIn) {
                return self.refuse(q);
            }
        } else if self.k(q) != Semi {
            (left, q) = self.expression(q, outside);
        }
        let k = self.k(q);
        if await_too && k != KwOf {
            return self.refuse(q);
        }
        if matches!(k, KwOf | KwIn) {
            let left = if declares {
                left.with_tag(tag!(ForStatementLeft::VariableDeclaration))
            } else {
                // `for (let.a of b)` and `for (async of b)` look too much like something else.
                let first = self.k(start);
                if k == KwOf && (first == KwLet || first == KwAsync && q == start + 1 && !await_too) {
                    return self.refuse(start);
                }
                self.target(left)
            };
            let (right, e) = if k == KwOf { self.binary(q + 1, COMMA, fresh(ctx)) } else { self.expression(q + 1, fresh(ctx)) };
            let e = self.expect(e, RParen);
            let (body, e) = self.statement(e, body_of_loop(ctx));
            let node = self.node(if k == KwOf { 72 } else { 64 }, p, e, id(p, 2), NO_SCOPE);
            left.write(node.add(16));
            right.write(node.add(32));
            body.write(node.add(48));
            if k == KwOf {
                *node.cast::<u64>().add(8) = await_too as u64;
                return (Val::new(tag!(Statement::ForOfStatement), node), e);
            }
            return (Val::new(tag!(Statement::ForInStatement), node), e);
        }
        q = self.expect(q, Semi);
        let (mut test, mut update) = (Val(NONE_EXPRESSION as u64), Val(NONE_EXPRESSION as u64));
        if self.k(q) != Semi {
            (test, q) = self.expression(q, fresh(ctx));
        }
        q = self.expect(q, Semi);
        if self.k(q) != RParen {
            (update, q) = self.expression(q, fresh(ctx));
        }
        q = self.expect(q, RParen);
        let (body, q) = self.statement(q, body_of_loop(ctx));
        let node = self.node(80, p, q, id(p, 2), NO_SCOPE);
        left.write(node.add(16));
        test.write(node.add(32));
        update.write(node.add(48));
        body.write(node.add(64));
        (Val::new(tag!(Statement::ForStatement), node), q)
    }
    /// Whether the `VariableDeclaration` in front of `of` or `in` is one binding without a value. Annex B adds `for (var a = 1 in b)`.
    unsafe fn is_one_binding(&self, node: *const u8, annex_b: bool) -> bool {
        let (declarator, len) = items(node.add(16));
        let named = *declarator.add(16) == BOUND;
        len == 1 && (*declarator.add(40) == NONE_EXPRESSION || annex_b && named) && *declarator.add(32).cast::<u64>() == 0
    }
}
