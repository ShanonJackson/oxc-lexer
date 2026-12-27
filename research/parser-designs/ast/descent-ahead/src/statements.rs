//! Statements, lists of them, and the program.
use crate::ahead::{OWN, class, start};
use crate::nodes::*;
use crate::parser::*;
use crate::targets::token;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, set_end, vector};
use ast_common::tag;
use oxc_ast::ast::*;
use std::ptr::{null, null_mut};

/// How many words a `VariableDeclarator` and a `SwitchCase` have.
const SEVEN: usize = 7;
/// What a `VariableDeclarator` consists of.
#[derive(Clone, Copy)]
struct Declarator {
    start: usize,
    /// The token behind it.
    end: usize,
    name: Val,
    annotation: *const u8,
    definite: bool,
    value: Val,
}
/// What there is instead of a statement at the end of a list.
const NO_STATEMENT: Val = Val(0);

/// The context of what is directly inside of a block.
const fn nested(ctx: u32) -> u32 {
    ctx & !(OUTER | ALONE | FUNCTION_TOO)
}
/// The context of the body of a loop.
const fn body_of_loop(ctx: u32) -> u32 {
    ctx & !FUNCTION_TOO | ALONE
}

/// The rule for a statement gets its first token and gives back the statement and the token behind it.
type Rule<'a, 't> = unsafe fn(&mut Parser<'a, 't>, usize, u32) -> (Val, usize);

impl<'a, 't> Parser<'a, 't> {
    /// The whole program: its directives and statements as vectors at `directives` and `body`. If the source type does not say whether it is a module, it is
    /// read as one unless `script` is set, and `found` tells what it is.
    ///
    /// # Safety
    /// Both need room for three words.
    pub unsafe fn program(&mut self, script: bool, directives: *mut u8, body: *mut u8) {
        let source_type = self.input.source_type;
        let mut ctx = IN | ANY | ELEMENT;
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
        if self.k(p) == String {
            p = self.directives(p, ctx, directives)
        } else {
            self.empty(directives)
        }
        p = self.statements(p, ctx);
        if p < self.n || self.is_exhausted() {
            // `}`, or an attempt that had no room
            self.fail(p);
        }
        if self.covers != 0 {
            self.fail(self.cover);
        }
        if let Some(&part) = self.leaves.illegal.first() {
            self.fail(part as usize);
        }
        self.list(base, body);
    }

    /// Pushes the statements up to a `}` or the end of the file.
    #[inline(always)]
    pub(crate) unsafe fn statements(&mut self, mut p: usize, ctx: u32) -> usize {
        if self.full(p) {
            return self.n;
        }
        let mut top = self.top;
        loop {
            let (v, q) = self.statement_or_end(p, ctx);
            if v == NO_STATEMENT {
                return q;
            }
            // Whatever a statement has put there is gone again.
            *top = v.0;
            top = top.add(1);
            self.top = top;
            p = q;
        }
    }

    /// Any statement or declaration.
    #[inline(always)]
    pub unsafe fn statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.is_full() {
            return self.exhausted(p);
        }
        let (v, q) = self.statement_or_end(p, ctx);
        if v == NO_STATEMENT { self.refuse(p) } else { (v, q) }
    }
    /// The same for a list of statements, which may end at `p`. The jump that finds out which statement it is sees that as well, and whoever reads the list
    /// only has to look at the result, where the processor knows already what comes.
    #[inline(always)]
    unsafe fn statement_or_end(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        (Self::STATEMENTS[(self.entry(p) >> 8) as usize])(self, p, ctx)
    }
    /// The rules by the class in the entry of the first token. If a statement starts with a simple operand, that is the class of the token behind it. Two names
    /// or a name and `{` go to `rarer_statement`: the first of them can be a word that means something here, or a line ends between them.
    const STATEMENTS: [Rule<'a, 't>; 256] = {
        let mut t: [Rule<'a, 't>; 256] = [Self::rarer_statement; 256];
        macro_rules! rules { ($of:ident: $($rule:ident: $($class:ident)+;)+) => { $($(t[$of::$class as usize] = Self::$rule;)+)+ }; }
        rules! { class:
            call_statement: PAREN; assignment_statement: ASSIGN;
            expression_statement: DOT BRACKET POSTFIX COMMA QUESTION AND OR COMPUTE CLOSE_BRACE;
        }
        rules! { start:
            no_statement: CLOSE_BRACE END; expression_statement: PAREN PREFIX BANG NEW; block_statement: BRACE; if_statement: IF; return_statement: RETURN;
            var_statement: VAR; const_statement: CONST; let_statement: LET; function_statement: FUNCTION; for_statement: FOR; throw_statement: THROW;
            jump_statement: JUMP; try_statement: TRY; switch_statement: SWITCH; export: EXPORT; marked_statement: MARKED; later_statement: LATER;
        }
        t
    };
    unsafe fn no_statement(&mut self, p: usize, _: u32) -> (Val, usize) {
        (NO_STATEMENT, p)
    }
    /// The look-ahead has not got to `p` yet.
    #[cold]
    #[inline(never)]
    unsafe fn later_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.failed() {
            return (NO_STATEMENT, self.n);
        }
        self.prepare(p);
        self.statement_or_end(p, ctx)
    }
    /// A statement with a comment in front of it that says something about the code
    #[inline(never)]
    unsafe fn marked_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let class = (self.unmarked(p) >> 8) as u8;
        if class & OWN == 0 {
            // The rules for simple operands need the entry.
            return self.rarer_statement(p, ctx);
        }
        let (v, q) = (Self::STATEMENTS[class as usize])(self, p, ctx);
        if v.tag() == VARIABLES {
            self.apply_to_statement(p, v);
        }
        (v, q)
    }
    #[inline(never)]
    unsafe fn rarer_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        match self.k(p) {
            Semi => return (self.bare(tag!(Statement::EmptyStatement), p, p + 1, id(p, 2)), p + 1),
            KwWhile => return self.while_statement(p, ctx),
            KwDo => return self.do_statement(p, ctx),
            KwWith => return self.with_statement(p, ctx),
            KwDebugger => {
                let q = self.semicolon(p + 1);
                return (self.bare(tag!(Statement::DebuggerStatement), p, q, id(p, 2)), q);
            }
            KwClass | At => return if ctx & ALONE == 0 { self.class_statement(p, ctx) } else { self.refuse(p) },
            KwAsync if self.k(p + 1) == KwFunction && !self.nl(p + 1) => {
                return if ctx & ALONE == 0 { self.function_declaration(p, p + 1, AWAIT, ctx, false) } else { self.refuse(p) };
            }
            KwImport if !matches!(self.k(p + 1), LParen | Dot) => {
                return if ctx & (OUTER | ALONE) == OUTER { self.import(p, ctx) } else { self.refuse(p) };
            }
            KwUsing | KwAwait if self.is_using(p) => return self.using_statement(p, ctx),
            KwEnum if self.ts => return if ctx & ALONE == 0 { self.enumeration(p, ctx) } else { self.refuse(p) },
            KwAbstract..=KwUnknown if self.k(p + 1) != Colon => {
                // `await` is a name in these declarations, but not in the same behind `export`.
                let (v, q) = self.typescript_statement(p, ctx & !AWAIT);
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

    #[inline(never)]
    unsafe fn expression_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.expression(p, ctx);
        self.terminated(p, v, q, ctx)
    }
    /// `a.b(c)` and all that starts like that
    #[inline(never)]
    unsafe fn call_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, open) = self.simple(p, self.entry(p));
        let (v, q) = self.call(v, open, with_comma(ctx));
        self.terminated(p, v, q, ctx)
    }
    /// `a.b = c`
    #[inline(never)]
    unsafe fn assignment_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, equals) = self.simple(p, self.entry(p));
        let (v, q) = self.assign(v, equals, with_comma(ctx));
        self.terminated(p, v, q, ctx)
    }
    /// The statement of the expression `v`, which ends in front of `q`.
    #[inline(always)]
    unsafe fn terminated(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if self.k(q) != Semi {
            return self.unterminated(p, v, q, ctx);
        }
        (self.one(EXPRESSION_STATEMENT, p, q + 1, id(q, 3), 0, v), q + 1)
    }
    /// An expression without a semicolon behind it, as in front of `}`.
    #[inline(never)]
    unsafe fn unterminated(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if self.k(q) != RBrace {
            // JavaScript has no kind for `using`.
            if q == p + 1 && self.is(q, IDENTISH) && self.is_using(p) {
                return self.using_statement(p, ctx);
            }
            if !matches!(self.k(q), Eof) && !self.nl(q) {
                return self.refuse(q);
            }
        }
        // The last token has this id left, unless it is the end of a template.
        let which = 3 - 2 * matches!(self.k(q - 1), TemplateNoSub | TemplateTail) as u32;
        (self.one(EXPRESSION_STATEMENT, p, q, id(q - 1, which), 0, v), q)
    }

    #[inline(never)]
    unsafe fn return_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if ctx & RETURN == 0 {
            return self.refuse(p);
        }
        let node = self.open_node(32, self.start(p), id(p, 2), 0);
        let mut q = p + 1;
        let mut v = Val(NONE_EXPRESSION as u64);
        if !matches!(self.k(q), Semi | RBrace | Eof) && !self.nl(q) {
            (v, q) = self.expression(q, ctx);
        }
        v.write(node.add(16));
        let q = self.semicolon(q);
        set_end(node, self.end(q - 1));
        (Val::new(tag!(Statement::ReturnStatement), node), q)
    }
    #[inline(never)]
    unsafe fn throw_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.nl(p + 1) {
            return self.refuse(p + 1);
        }
        let (v, q) = self.expression(p + 1, fresh(ctx));
        let q = self.semicolon(q);
        (self.one(tag!(Statement::ThrowStatement), p, q, id(p, 2), 0, v), q)
    }
    /// `break` and `continue`, with a label or without
    #[inline(never)]
    unsafe fn jump_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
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
        (Val::new(if self.k(p) == KwBreak { tag!(Statement::BreakStatement) } else { tag!(Statement::ContinueStatement) }, node), q)
    }
    #[inline(never)]
    unsafe fn while_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (test, q) = self.condition(p + 1, ctx);
        let (body, q) = self.statement(q, body_of_loop(ctx));
        (self.two(tag!(Statement::WhileStatement), p, q, id(p, 2), 0, test, body), q)
    }
    #[inline(never)]
    unsafe fn do_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (body, q) = self.statement(p + 1, body_of_loop(ctx));
        let q = self.expect(q, KwWhile);
        let (test, q) = self.condition(q, ctx);
        let q = q + (self.k(q) == Semi) as usize;
        (self.two(tag!(Statement::DoWhileStatement), p, q, id(p, 2), 0, body, test), q)
    }
    #[inline(never)]
    unsafe fn with_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (object, q) = self.condition(p + 1, ctx);
        let (body, q) = self.statement(q, body_of_loop(ctx));
        (self.two(tag!(Statement::WithStatement), p, q, id(p, 2), NO_SCOPE, object, body), q)
    }

    /// `a: b`
    #[inline(never)]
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

    #[inline(never)]
    unsafe fn function_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if ctx & ALONE != 0 && (ctx & FUNCTION_TOO == 0 || self.k(p + 1) == Star) {
            return self.refuse(p);
        }
        self.function_declaration(p, p, 0, ctx, false)
    }
    #[inline(never)]
    unsafe fn block_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (node, q) = self.block(p, nested(ctx));
        (Val::new(tag!(Statement::BlockStatement), node), q)
    }
    /// `{ .. }`: a `BlockStatement`.
    pub(crate) unsafe fn block(&mut self, open: usize, ctx: u32) -> (*mut u8, usize) {
        if self.k(open) != LBrace {
            let q = self.fail(open);
            return (self.nothing().node(), q);
        }
        let node = self.open_node(40, self.start(open), id(open, 2), NO_SCOPE);
        let base = self.top;
        let q = self.statements(open + 1, ctx);
        let q = self.expect(q, RBrace);
        set_end(node, self.end(q - 1));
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

    #[inline(never)]
    unsafe fn if_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let node = self.open_node(64, self.start(p), id(p, 2), 0);
        let (test, q) = self.condition(p + 1, ctx);
        test.write(node.add(16));
        let ctx = ctx | ALONE | FUNCTION_TOO;
        let (consequent, mut q) = self.statement(q, ctx);
        consequent.write(node.add(32));
        let mut alternate = Val(NONE_STATEMENT as u64);
        if self.k(q) == KwElse {
            (alternate, q) = self.statement(q + 1, ctx);
        }
        alternate.write(node.add(48));
        set_end(node, self.end(q - 1));
        (Val::new(tag!(Statement::IfStatement), node), q)
    }

    #[inline(never)]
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

    #[inline(never)]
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
        self.structs::<SEVEN>(base, node.add(32));
        (Val::new(tag!(Statement::SwitchStatement), node), q)
    }

    /// `/* @__NO_SIDE_EFFECTS__ */` in front of token `p` applies to the function that the statement `v` declares, exports or gives a name to with `const`.
    #[inline(never)]
    pub(crate) unsafe fn apply_to_statement(&mut self, p: usize, mut v: Val) {
        while !self.failed() && self.is_marked(p) {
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

    #[inline(never)]
    unsafe fn var_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        self.usual_variables(p, VariableDeclarationKind::Var, ctx)
    }
    #[inline(never)]
    unsafe fn const_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.ts && self.k(p + 1) == KwEnum {
            // `if (a) const enum b {}` is accepted as well.
            return self.enumeration(p, ctx);
        }
        if ctx & ALONE != 0 {
            return self.refuse(p);
        }
        self.usual_variables(p, VariableDeclarationKind::Const, ctx)
    }
    #[inline(never)]
    unsafe fn let_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if !self.is(p + 1, IDENTISH) && !matches!(self.k(p + 1), LBrace | LBracket) || ctx & ALONE != 0 && self.k(p + 1) != LBracket {
            // It is a name.
            return self.rarer_statement(p, ctx);
        }
        if ctx & ALONE != 0 {
            return self.refuse(p);
        }
        self.usual_variables(p, VariableDeclarationKind::Let, ctx)
    }
    /// The statement `var a = 1;`, with one variable that is a name, or any other.
    #[inline(always)]
    unsafe fn usual_variables(&mut self, p: usize, kind: VariableDeclarationKind, ctx: u32) -> (Val, usize) {
        if self.entry(p + 1) != (class::ASSIGN as u16) << 8 | 1 || self.made_leaf(p + 1).tag() != NAME {
            return self.variables(p, p, kind, ctx, true);
        }
        let name = self.made_leaf(p + 1);
        let node = self.open_node(40 + 8 * SEVEN, self.start(p), id(p, 2), kind as u32);
        let declarator = node.add(40);
        vector(node.add(16), declarator, 1, self.arena);
        *declarator.cast::<u64>() = name.start() as u64;
        *declarator.cast::<u64>().add(1) = id(p + 1, 3) as u64;
        name.with_tag(BOUND).write(declarator.add(16));
        *declarator.cast::<u64>().add(4) = 0;
        let (value, q) = self.binary(p + 3, ctx);
        value.write(declarator.add(40));
        let end = self.end(q - 1);
        set_end(declarator, end);
        if self.k(q) != Semi {
            return self.rest_of_variables(node, q, ctx);
        }
        set_end(node, self.end(q));
        (Val::new(VARIABLES, node), q + 1)
    }
    /// What comes behind the first variable of the statement `node` if that is not the semicolon.
    #[inline(never)]
    unsafe fn rest_of_variables(&mut self, node: *mut u8, q: usize, ctx: u32) -> (Val, usize) {
        if self.k(q) == Comma {
            let (p, first) = (token(Val::new(VARIABLES, node)), node.add(40));
            let kind = node.add(12).cast::<VariableDeclarationKind>().read();
            let d = Declarator { start: p + 1, end: q, name: Val::read(first.add(16)), annotation: null(), definite: false, value: Val::read(first.add(40)) };
            return self.list_of_variables(p, p, kind, ctx, true, d);
        }
        let q = self.semicolon(q);
        set_end(node, self.end(q - 1));
        (Val::new(VARIABLES, node), q)
    }
    /// `var a = 1, {b} = c;` with the keyword at `p`. If this is not a statement it ends in front of the semicolon.
    #[inline(never)]
    unsafe fn variables(&mut self, first: usize, p: usize, kind: VariableDeclarationKind, ctx: u32, statement: bool) -> (Val, usize) {
        let d = self.declarator(p + 1, kind, true, ctx);
        if self.k(d.end) == Comma {
            return self.list_of_variables(first, p, kind, ctx, statement, d);
        }
        // Most declarations have one variable, whose node goes behind the other one.
        let q = if statement { self.semicolon(d.end) } else { d.end };
        let node = self.node(40 + 8 * SEVEN, first, q, id(p, 2), kind as u32);
        vector(node.add(16), node.add(40), 1, self.arena);
        self.write_declarator(node.add(40), d);
        self.declared(p, node, q, statement)
    }
    #[inline(never)]
    unsafe fn list_of_variables(
        &mut self,
        first: usize,
        p: usize,
        kind: VariableDeclarationKind,
        ctx: u32,
        statement: bool,
        mut d: Declarator,
    ) -> (Val, usize) {
        let base = self.top;
        loop {
            self.write_declarator(self.top.cast(), d);
            self.top = self.top.add(SEVEN);
            if self.k(d.end) != Comma {
                break;
            }
            d = self.declarator(d.end + 1, kind, false, ctx);
            if d.name.tag() != BOUND && matches!(kind, VariableDeclarationKind::Using | VariableDeclarationKind::AwaitUsing) {
                d.end = self.fail(d.start);
            }
        }
        let q = if statement { self.semicolon(d.end) } else { d.end };
        let node = self.node(40, first, q, id(p, 2), kind as u32);
        self.structs::<SEVEN>(base, node.add(16));
        self.declared(p, node, q, statement)
    }
    #[inline(always)]
    unsafe fn declared(&mut self, p: usize, node: *mut u8, q: usize, statement: bool) -> (Val, usize) {
        let v = Val::new(VARIABLES, node);
        if statement && self.is_marked(p) {
            self.apply_to_statement(p, v);
        }
        (v, q)
    }
    /// `a: b = c`
    #[inline(always)]
    unsafe fn declarator(&mut self, start: usize, kind: VariableDeclarationKind, is_first: bool, ctx: u32) -> Declarator {
        let (name, mut q) = self.binding(start, ctx);
        let (mut annotation, mut definite) = (std::ptr::null(), false);
        if self.ts {
            if self.k(q) == Bang && self.k(q + 1) == Colon && name.tag() == BOUND && !self.nl(q) {
                definite = true;
                q += 1;
            }
            if self.k(q) == Colon {
                (annotation, q) = self.annotation(q, ctx);
            }
        }
        let mut value = Val(NONE_EXPRESSION as u64);
        if self.k(q) == Eq {
            (value, q) = self.binary(q + 1, ctx);
        } else if (name.tag() != BOUND || !matches!(kind, VariableDeclarationKind::Var | VariableDeclarationKind::Let))
            && ctx & AMBIENT == 0
            && (ctx & IN != 0 || !is_first || !matches!(self.k(q), KwOf | KwIn))
        {
            // A constant or a pattern needs a value unless it stands in the head of a for-in or for-of loop.
            q = self.fail(q);
        }
        Declarator { start, end: q, name, annotation, definite, value }
    }
    #[inline(always)]
    unsafe fn write_declarator(&self, to: *mut u8, d: Declarator) {
        self.head(to, d.start, d.end, id(d.start, 3), d.definite as u32);
        d.name.write(to.add(16));
        *to.add(32).cast::<*const u8>() = d.annotation;
        d.value.write(to.add(40));
    }

    /// Whether `using a` or `await using a` stands at `p`. In `for (using of b)` it is a name.
    #[inline(never)]
    unsafe fn is_using(&self, p: usize) -> bool {
        let q = p + (self.k(p) == KwAwait) as usize;
        let word = self.k(q) == KwUsing || !self.ts && self.is_word(q, "using");
        let name = self.is(q + 1, IDENTISH) && (self.k(q + 1) != KwOf || q > p || self.k(q + 2) == Eq);
        word && name && (q == p || !self.nl(q)) && !self.nl(q + 1)
    }
    unsafe fn using_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if ctx & ALONE != 0 {
            return self.refuse(p);
        }
        self.using_variables(p, ctx, true)
    }
    unsafe fn using_variables(&mut self, p: usize, ctx: u32, statement: bool) -> (Val, usize) {
        let await_too = self.k(p) == KwAwait;
        if await_too {
            if ctx & AWAIT == 0 {
                return self.refuse(p);
            }
            self.is_module(ctx);
        }
        let kind = if await_too { VariableDeclarationKind::AwaitUsing } else { VariableDeclarationKind::Using };
        self.variables(p, p + await_too as usize, kind, ctx, statement)
    }

    // ---- loops

    #[inline(never)]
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
            KwLet => self.is(q + 1, IDENTISH) && next != KwOf || matches!(next, LBrace | LBracket) || next == KwOf && self.k(q + 2) != RParen,
            KwUsing | KwAwait => self.is_using(q),
            Ident => self.is(q + 1, IDENTISH) && self.is_using(q),
            _ => false,
        };
        if declares {
            let (v, e) = match self.k(q) {
                KwVar => self.variables(q, q, VariableDeclarationKind::Var, outside, false),
                KwLet => self.variables(q, q, VariableDeclarationKind::Let, outside, false),
                KwConst => self.variables(q, q, VariableDeclarationKind::Const, outside, false),
                _ => self.using_variables(q, outside, false),
            };
            q = e;
            left = v.with_tag(tag!(ForStatementInit::VariableDeclaration));
            if matches!(self.k(q), KwOf | KwIn) && !self.failed() && !self.is_one_binding(v.node(), self.k(start) == KwVar && self.k(q) == KwIn) {
                return self.refuse(q);
            }
            if self.k(q) == KwIn && !matches!(self.k(start), KwVar | KwLet | KwConst) {
                return self.refuse(start);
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
            let (right, e) = if k == KwOf { self.binary(q + 1, fresh(ctx)) } else { self.expression(q + 1, fresh(ctx)) };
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
        len == 1 && (*declarator.add(40) == NONE_EXPRESSION || annex_b && named)
    }
}
