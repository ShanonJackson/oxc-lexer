//! A complete visit of the tape in tree order: every node oxc's AST has, parents before children.
//!
//! The walk goes through the tokens from left to right. Only the steps of a spine are looked at
//! twice, because the outermost one is entered first and stands last.
use crate::roles::*;
use super::view::*;
use oxc_ast::ast_kind::AstType as T;

/// Called for every node. `start` is the first token, `at` the anchor, `end` one past the last token.
pub trait Visitor {
    fn enter(&mut self, ty: T, start: usize, at: usize);
    fn leave(&mut self, ty: T, start: usize, end: usize);
    #[inline(always)]
    fn leaf(&mut self, ty: T, at: usize) {
        self.enter(ty, at, at);
        self.leave(ty, at, at + 1);
    }
}

/// Marks the point of a spine where an optional chain ends.
const CHAIN: usize = 1 << 31;

pub struct Walker<'t, V> {
    pub a: Ast<'t>,
    pub v: V,
    steps: Vec<u32>,
}

impl<'t, V: Visitor> Walker<'t, V> {
    pub fn new(a: Ast<'t>, v: V) -> Self {
        Self { a, v, steps: Vec::with_capacity(64) }
    }
    #[inline(always)]
    fn role(&self, i: usize) -> u8 {
        self.a.role(i)
    }

    pub fn program(&mut self) {
        self.v.enter(T::Program, 0, 0);
        if self.a.src.starts_with(b"#!") {
            self.v.enter(T::Hashbang, 0, 0);
            self.v.leave(T::Hashbang, 0, 0);
        }
        let i = self.directives(self.a.first());
        self.stmts(i, NONE);
        self.v.leave(T::Program, 0, self.a.n);
    }

    fn directives(&mut self, mut i: usize) -> usize {
        while self.role(i) == LIT && literal_type(self.a.kind(i)) == T::StringLiteral && self.a.step_end(i + 1).is_none() && self.role(i + 1) != SEQ {
            let e = self.a.semi(i + 1);
            self.v.enter(T::Directive, i, i);
            self.v.leaf(T::StringLiteral, i);
            self.v.leave(T::Directive, i, e);
            i = e;
        }
        i
    }

    /// Statements up to a token with role `stop`.
    fn stmts(&mut self, mut i: usize, stop: u8) -> usize {
        while self.role(i) != stop {
            i = self.stmt(i);
        }
        i
    }

    fn block(&mut self, i: usize) -> usize {
        self.v.enter(T::BlockStatement, i, i);
        let e = self.stmts(i + 1, CLOSE) + 1;
        self.v.leave(T::BlockStatement, i, e);
        e
    }

    pub fn stmt(&mut self, i: usize) -> usize {
        match self.role(i) {
            BLOCK => self.block(i),
            SEMI | EMPTY => {
                self.v.leaf(T::EmptyStatement, i);
                i + 1
            }
            IF => {
                self.v.enter(T::IfStatement, i, i);
                let j = self.expression(i + 2) + 1;
                let mut e = self.stmt(j);
                if self.role(e) == ELSE {
                    e = self.stmt(e + 1);
                }
                self.done(T::IfStatement, i, e)
            }
            FOR => self.for_stmt(i),
            WHILE => {
                self.v.enter(T::WhileStatement, i, i);
                let j = self.expression(i + 2) + 1;
                let e = self.stmt(j);
                self.done(T::WhileStatement, i, e)
            }
            WITH => {
                self.v.enter(T::WithStatement, i, i);
                let j = self.expression(i + 2) + 1;
                let e = self.stmt(j);
                self.done(T::WithStatement, i, e)
            }
            DO => {
                self.v.enter(T::DoWhileStatement, i, i);
                let w = self.stmt(i + 1);
                let e = self.expression(w + 2) + 1;
                let e = self.a.semi(e);
                self.done(T::DoWhileStatement, i, e)
            }
            SWITCH => self.switch(i),
            TRY => {
                self.v.enter(T::TryStatement, i, i);
                let mut e = self.block(i + 1);
                if self.role(e) == CATCH {
                    let c = e;
                    self.v.enter(T::CatchClause, c, c);
                    let mut j = c + 1;
                    if self.role(j) == CATCH_HEAD {
                        self.v.enter(T::CatchParameter, j + 1, j);
                        let p = self.pattern(j + 1);
                        self.v.leave(T::CatchParameter, j + 1, p);
                        j = p + 1;
                    }
                    e = self.block(j);
                    self.v.leave(T::CatchClause, c, e);
                }
                if self.role(e) == FINALLY {
                    e = self.block(e + 1);
                }
                self.done(T::TryStatement, i, e)
            }
            CLASS_DECL => self.class(i),
            FN_DECL => self.function(i, i),
            ASYNC if self.role(i + 1) == FN_DECL => self.function(i, i + 1),
            LABEL => {
                self.v.enter(T::LabeledStatement, i, i + 1);
                self.v.leaf(T::LabelIdentifier, i);
                let e = self.stmt(i + 2);
                self.done(T::LabeledStatement, i, e)
            }
            RETURN => {
                self.v.enter(T::ReturnStatement, i, i);
                let e = if self.ends(i + 1) { i + 1 } else { self.expression(i + 1) };
                let e = self.a.semi(e);
                self.done(T::ReturnStatement, i, e)
            }
            r @ (BREAK | CONTINUE) => {
                let ty = if r == BREAK { T::BreakStatement } else { T::ContinueStatement };
                self.v.enter(ty, i, i);
                let mut e = i + 1;
                if self.role(e) == LABEL && !self.a.newline_before(e) {
                    self.v.leaf(T::LabelIdentifier, e);
                    e += 1;
                }
                let e = self.a.semi(e);
                self.done(ty, i, e)
            }
            THROW => {
                self.v.enter(T::ThrowStatement, i, i);
                let e = self.expression(i + 1);
                let e = self.a.semi(e);
                self.done(T::ThrowStatement, i, e)
            }
            DEBUGGER => {
                let e = self.a.semi(i + 1);
                self.v.enter(T::DebuggerStatement, i, i);
                self.done(T::DebuggerStatement, i, e)
            }
            VAR => self.declaration(i, true),
            IMPORT => self.import(i),
            EXPORT => self.export(i),
            _ => {
                self.v.enter(T::ExpressionStatement, i, i);
                let e = self.expression(i);
                let e = self.a.semi(e);
                self.done(T::ExpressionStatement, i, e)
            }
        }
    }
    #[inline(always)]
    fn done(&mut self, ty: T, i: usize, e: usize) -> usize {
        self.v.leave(ty, i, e);
        e
    }

    /// Whether `return` in front of token `i` has no operand.
    fn ends(&self, i: usize) -> bool {
        matches!(self.role(i), SEMI | CLOSE | NONE) || self.a.newline_before(i)
    }

    fn declaration(&mut self, i: usize, semi: bool) -> usize {
        self.v.enter(T::VariableDeclaration, i, i);
        let mut j = i + 1;
        loop {
            self.v.enter(T::VariableDeclarator, j, j);
            let mut e = self.pattern(j);
            if self.role(e) == INIT {
                e = self.assignment(e + 1, usize::MAX);
            }
            self.v.leave(T::VariableDeclarator, j, e);
            if self.role(e) != DSEP {
                j = e;
                break;
            }
            j = e + 1;
        }
        let e = if semi { self.a.semi(j) } else { j };
        self.done(T::VariableDeclaration, i, e)
    }

    fn for_stmt(&mut self, i: usize) -> usize {
        let h = i + 1 + (self.role(i + 1) == FOR_AWAIT) as usize;
        let j = h + 1;
        // What kind of loop it is shows behind the first pattern or expression.
        let ty = match self.role(j) {
            FOR_SEMI => T::ForStatement,
            r => {
                let k = match r {
                    VAR if self.a.is_opener(j + 1) => self.a.link(j + 1) + 1,
                    VAR => j + 2,
                    _ => self.a.expr_end(j),
                };
                // `for (var i = 0 in …)`, an old form of sloppy code.
                let k = if self.role(k) == INIT { self.a.link(k) } else { k };
                match self.role(k) {
                    FOR_IN => T::ForInStatement,
                    FOR_OF => T::ForOfStatement,
                    _ => T::ForStatement,
                }
            }
        };
        self.v.enter(ty, i, i);
        let mut e = j;
        if ty == T::ForStatement {
            if self.role(e) == VAR {
                e = self.declaration(e, false);
            } else if self.role(e) != FOR_SEMI {
                e = self.expression(e);
            }
            e += 1;
            if self.role(e) != FOR_SEMI {
                e = self.expression(e);
            }
            e += 1;
            if self.role(e) != CLOSE {
                e = self.expression(e);
            }
        } else {
            e = if self.role(e) == VAR { self.declaration(e, false) } else { self.target(e, usize::MAX) };
            e = self.expression(e + 1);
        }
        let e = self.stmt(e + 1);
        self.done(ty, i, e)
    }

    fn switch(&mut self, i: usize) -> usize {
        self.v.enter(T::SwitchStatement, i, i);
        let mut j = self.expression(i + 2) + 2;
        while self.role(j) != CLOSE {
            let c = j;
            self.v.enter(T::SwitchCase, c, c);
            j = if self.role(c) == CASE { self.expression(c + 1) + 1 } else { c + 2 };
            while !matches!(self.role(j), CASE | DEFAULT_CASE | CLOSE) {
                j = self.stmt(j);
            }
            self.v.leave(T::SwitchCase, c, j);
        }
        self.done(T::SwitchStatement, i, j + 1)
    }

    // ---- functions and classes ----

    fn function(&mut self, start: usize, i: usize) -> usize {
        self.v.enter(T::Function, start, i);
        let mut j = i + 1;
        j += (self.role(j) == FN_STAR) as usize;
        if self.role(j) == BIND {
            self.v.leaf(T::BindingIdentifier, j);
            j += 1;
        }
        let j = self.params(j);
        let e = self.body(j);
        self.done(T::Function, start, e)
    }

    /// `( … )` of a function at `i`.
    fn params(&mut self, i: usize) -> usize {
        self.v.enter(T::FormalParameters, i, i);
        let mut j = i + 1;
        while self.role(j) != CLOSE {
            j = self.param(j);
            j += (self.role(j) == SEP) as usize;
        }
        self.done(T::FormalParameters, i, j + 1)
    }
    fn param(&mut self, i: usize) -> usize {
        if self.role(i) == REST {
            self.v.enter(T::FormalParameterRest, i, i);
            self.v.enter(T::BindingRestElement, i, i);
            let e = self.pattern(i + 1);
            self.v.leave(T::BindingRestElement, i, e);
            return self.done(T::FormalParameterRest, i, e);
        }
        self.v.enter(T::FormalParameter, i, i);
        let mut e = self.pattern(i);
        if self.role(e) == DEFAULT {
            e = self.assignment(e + 1, usize::MAX);
        }
        self.done(T::FormalParameter, i, e)
    }
    fn body(&mut self, i: usize) -> usize {
        self.v.enter(T::FunctionBody, i, i);
        let j = self.directives(i + 1);
        let e = self.stmts(j, CLOSE) + 1;
        self.done(T::FunctionBody, i, e)
    }
    /// Arrow function whose first token is `start` and whose parameters are at `i`.
    fn arrow(&mut self, start: usize, i: usize) -> usize {
        let single = self.role(i) == BIND;
        self.v.enter(T::ArrowFunctionExpression, start, i);
        let j = if single {
            self.v.enter(T::FormalParameters, i, i);
            self.v.enter(T::FormalParameter, i, i);
            self.v.leaf(T::BindingIdentifier, i);
            self.v.leave(T::FormalParameter, i, i + 1);
            self.done(T::FormalParameters, i, i + 1)
        } else {
            self.params(i)
        };
        let e = if self.role(j + 1) == FNBODY { self.body(j + 1) } else { self.assignment(j + 1, self.a.link(j)) };
        self.done(T::ArrowFunctionExpression, start, e)
    }

    fn class(&mut self, i: usize) -> usize {
        self.v.enter(T::Class, i, i);
        let mut j = i + 1;
        if self.role(j) == BIND {
            self.v.leaf(T::BindingIdentifier, j);
            j += 1;
        }
        if self.role(j) == EXTENDS {
            j = self.assignment(j + 1, usize::MAX);
        }
        self.v.enter(T::ClassBody, j, j);
        let b = j;
        j += 1;
        while self.role(j) != CLOSE {
            j = if self.role(j) == EMPTY || self.role(j) == SEMI { j + 1 } else { self.member(j) };
        }
        self.v.leave(T::ClassBody, b, j + 1);
        self.done(T::Class, i, j + 1)
    }

    fn member(&mut self, i: usize) -> usize {
        let mut j = i + (self.role(i) == STATIC) as usize;
        if self.role(j) == STATIC_BLOCK {
            self.v.enter(T::StaticBlock, i, j);
            let e = self.stmts(j + 1, CLOSE) + 1;
            return self.done(T::StaticBlock, i, e);
        }
        j = self.modifiers(j);
        let k = if self.role(j) == COMPUTED { self.a.link(j) + 1 } else { j + 1 };
        if self.role(k) == PARAMS {
            self.v.enter(T::MethodDefinition, i, j);
            self.key(j);
            let e = self.method(k);
            return self.done(T::MethodDefinition, i, e);
        }
        self.v.enter(T::PropertyDefinition, i, j);
        let mut e = self.key(j);
        if self.role(e) == FIELD {
            e = self.assignment(e + 1, usize::MAX);
        }
        let e = self.a.semi(e);
        self.done(T::PropertyDefinition, i, e)
    }
    #[inline(always)]
    fn modifiers(&self, mut j: usize) -> usize {
        while matches!(self.role(j), ASYNC | METHOD_STAR | GET | SET) {
            j += 1;
        }
        j
    }
    fn method(&mut self, i: usize) -> usize {
        self.v.enter(T::Function, i, i);
        let j = self.params(i);
        let e = self.body(j);
        self.done(T::Function, i, e)
    }
    fn key(&mut self, i: usize) -> usize {
        if self.role(i) == COMPUTED {
            return self.assignment(i + 1, usize::MAX) + 1;
        }
        self.v.leaf(key_type(self.a.kind(i)), i);
        i + 1
    }

    // ---- patterns ----

    fn pattern(&mut self, i: usize) -> usize {
        match self.role(i) {
            OBJECT_BIND => {
                self.v.enter(T::ObjectPattern, i, i);
                let mut j = i + 1;
                while self.role(j) != CLOSE {
                    j = self.binding_property(j);
                    j += (self.role(j) == SEP) as usize;
                }
                self.done(T::ObjectPattern, i, j + 1)
            }
            ARRAY_BIND => {
                self.v.enter(T::ArrayPattern, i, i);
                let mut j = i + 1;
                while self.role(j) != CLOSE {
                    j = match self.role(j) {
                        SEP => {
                            self.v.leaf(T::Elision, j);
                            j
                        }
                        REST => self.binding_rest(j),
                        _ => self.pattern_default(j),
                    };
                    j += (self.role(j) == SEP) as usize;
                }
                self.done(T::ArrayPattern, i, j + 1)
            }
            _ => {
                self.v.leaf(T::BindingIdentifier, i);
                i + 1
            }
        }
    }
    fn binding_rest(&mut self, i: usize) -> usize {
        self.v.enter(T::BindingRestElement, i, i);
        let e = self.pattern(i + 1);
        self.done(T::BindingRestElement, i, e)
    }
    fn pattern_default(&mut self, i: usize) -> usize {
        let e = if self.a.is_opener(i) { self.a.link(i) + 1 } else { i + 1 };
        if self.role(e) != DEFAULT {
            return self.pattern(i);
        }
        self.v.enter(T::AssignmentPattern, i, e);
        self.pattern(i);
        let e = self.assignment(e + 1, usize::MAX);
        self.done(T::AssignmentPattern, i, e)
    }
    fn binding_property(&mut self, i: usize) -> usize {
        match self.role(i) {
            REST => self.binding_rest(i),
            SHORT_BIND => {
                self.v.enter(T::BindingProperty, i, i);
                self.v.leaf(T::IdentifierName, i);
                let e = self.pattern_default(i);
                self.done(T::BindingProperty, i, e)
            }
            _ => {
                self.v.enter(T::BindingProperty, i, i);
                let j = self.key(i);
                let e = self.pattern_default(j + 1);
                self.done(T::BindingProperty, i, e)
            }
        }
    }

    /// Target of an assignment at `i`, in front of token `end`. Parentheses around it leave no node.
    fn target(&mut self, i: usize, end: usize) -> usize {
        match self.role(i) {
            OBJECT_TGT => {
                self.v.enter(T::ObjectAssignmentTarget, i, i);
                let mut j = i + 1;
                while self.role(j) != CLOSE {
                    j = self.target_property(j);
                    j += (self.role(j) == SEP) as usize;
                }
                self.done(T::ObjectAssignmentTarget, i, j + 1)
            }
            ARRAY_TGT => {
                self.v.enter(T::ArrayAssignmentTarget, i, i);
                let mut j = i + 1;
                while self.role(j) != CLOSE {
                    j = match self.role(j) {
                        SEP => {
                            self.v.leaf(T::Elision, j);
                            j
                        }
                        REST | SPREAD => self.target_rest(j),
                        _ => self.target_default(j),
                    };
                    j += (self.role(j) == SEP) as usize;
                }
                self.done(T::ArrayAssignmentTarget, i, j + 1)
            }
            GROUP if self.a.step_end(self.a.link(i) + 1).is_none_or(|_| self.a.link(i) + 1 >= end || self.role(self.a.link(i) + 1) == ASSIGN) => {
                self.target(i + 1, usize::MAX) + 1
            }
            _ => self.assignment(i, end),
        }
    }
    fn target_rest(&mut self, i: usize) -> usize {
        self.v.enter(T::AssignmentTargetRest, i, i);
        let e = self.target(i + 1, usize::MAX);
        self.done(T::AssignmentTargetRest, i, e)
    }
    fn target_default(&mut self, i: usize) -> usize {
        let e = self.a.expr_end(i);
        if self.role(e) != DEFAULT {
            return self.target(i, e);
        }
        self.v.enter(T::AssignmentTargetWithDefault, i, e);
        self.target(i, e);
        let e = self.assignment(e + 1, usize::MAX);
        self.done(T::AssignmentTargetWithDefault, i, e)
    }
    fn target_property(&mut self, i: usize) -> usize {
        match self.role(i) {
            REST | SPREAD => self.target_rest(i),
            SHORT => {
                self.v.enter(T::AssignmentTargetPropertyIdentifier, i, i);
                self.v.leaf(T::IdentifierReference, i);
                let e = if self.role(i + 1) == DEFAULT { self.assignment(i + 2, usize::MAX) } else { i + 1 };
                self.done(T::AssignmentTargetPropertyIdentifier, i, e)
            }
            _ => {
                self.v.enter(T::AssignmentTargetPropertyProperty, i, i);
                let j = self.key(i);
                let e = self.target_default(j + 1);
                self.done(T::AssignmentTargetPropertyProperty, i, e)
            }
        }
    }

    // ---- modules ----

    fn import(&mut self, i: usize) -> usize {
        self.v.enter(T::ImportDeclaration, i, i);
        let mut j = i + 1;
        loop {
            match self.role(j) {
                BIND => {
                    self.v.enter(T::ImportDefaultSpecifier, j, j);
                    self.v.leaf(T::BindingIdentifier, j);
                    self.v.leave(T::ImportDefaultSpecifier, j, j + 1);
                    j += 1;
                }
                STAR => {
                    self.v.enter(T::ImportNamespaceSpecifier, j, j);
                    self.v.leaf(T::BindingIdentifier, j + 2);
                    self.v.leave(T::ImportNamespaceSpecifier, j, j + 3);
                    j += 3;
                }
                IMPORT_SPECS => {
                    j += 1;
                    while self.role(j) != CLOSE {
                        let e = if self.role(j) == IMPORTED { j + 3 } else { j + 1 };
                        self.v.enter(T::ImportSpecifier, j, j);
                        self.v.leaf(key_type(self.a.kind(j)), j);
                        self.v.leaf(T::BindingIdentifier, e - 1);
                        self.v.leave(T::ImportSpecifier, j, e);
                        j = e + (self.role(e) == SEP) as usize;
                    }
                    j += 1;
                }
                SEP | FROM => j += 1,
                _ => break,
            }
        }
        let e = self.source(j);
        self.done(T::ImportDeclaration, i, e)
    }
    /// `"module" [with { … }] [;]` at `j`.
    fn source(&mut self, j: usize) -> usize {
        self.v.leaf(T::StringLiteral, j);
        let mut e = j + 1;
        if self.role(e) == WITH {
            let w = e + 1;
            self.v.enter(T::WithClause, w, w);
            e += 2;
            while self.role(e) != CLOSE {
                self.v.enter(T::ImportAttribute, e, e);
                self.v.leaf(key_type(self.a.kind(e)), e);
                self.v.leaf(T::StringLiteral, e + 2);
                self.v.leave(T::ImportAttribute, e, e + 3);
                e += 3 + (self.role(e + 3) == SEP) as usize;
            }
            e += 1;
            self.v.leave(T::WithClause, w, e);
        }
        self.a.semi(e)
    }

    fn export(&mut self, i: usize) -> usize {
        match self.role(i + 1) {
            EXPORT_DEFAULT => {
                self.v.enter(T::ExportDefaultDeclaration, i, i);
                let j = i + 2;
                let e = match self.role(j) {
                    FN_DECL => self.function(j, j),
                    ASYNC if self.role(j + 1) == FN_DECL => self.function(j, j + 1),
                    CLASS_DECL => self.class(j),
                    _ => {
                        let e = self.assignment(j, usize::MAX);
                        self.a.semi(e)
                    }
                };
                self.done(T::ExportDefaultDeclaration, i, e)
            }
            STAR => {
                self.v.enter(T::ExportAllDeclaration, i, i);
                let mut j = i + 2;
                if self.role(j) == AS {
                    self.v.leaf(key_type(self.a.kind(j + 1)), j + 1);
                    j += 2;
                }
                let e = self.source(j + 1);
                self.done(T::ExportAllDeclaration, i, e)
            }
            EXPORT_SPECS => {
                let close = self.a.link(i + 1);
                let from = self.role(close + 1) == FROM;
                let ty = if from { T::ExportFromDeclaration } else { T::ExportNamedDeclaration };
                self.v.enter(ty, i, i);
                let mut j = i + 2;
                while j < close {
                    let e = if self.role(j + 1) == AS { j + 3 } else { j + 1 };
                    self.v.enter(T::ExportSpecifier, j, j);
                    self.v.leaf(if from { key_type(self.a.kind(j)) } else { T::IdentifierReference }, j);
                    self.v.leaf(key_type(self.a.kind(e - 1)), e - 1);
                    self.v.leave(T::ExportSpecifier, j, e);
                    j = e + (self.role(e) == SEP) as usize;
                }
                let e = if from { self.source(close + 2) } else { self.a.semi(close + 1) };
                self.done(ty, i, e)
            }
            _ => {
                self.v.enter(T::ExportDeclaration, i, i);
                let e = self.stmt(i + 1);
                self.done(T::ExportDeclaration, i, e)
            }
        }
    }

    // ---- expressions ----

    /// Expression with commas at `i`.
    pub fn expression(&mut self, i: usize) -> usize {
        let p = self.a.expr_end(i);
        if self.role(p) != SEQ {
            return self.assignment(i, p);
        }
        self.v.enter(T::SequenceExpression, i, p);
        let mut e = self.assignment(i, p);
        while self.role(e) == SEQ {
            e = self.assignment(e + 1, usize::MAX);
        }
        self.done(T::SequenceExpression, i, e)
    }

    /// Expression at `i` up to token `end` or the first token that does not continue it.
    pub fn assignment(&mut self, i: usize, end: usize) -> usize {
        let mut p = self.a.operand_end(i);
        if p >= end || self.a.step_end(p).is_none() {
            self.operand(i);
            return p;
        }
        // Collect the steps, then enter them from the outermost.
        let base = self.steps.len();
        let mut chain = false;
        while p < end {
            let r = self.role(p);
            let Some(e) = self.a.step_end(p) else { break };
            if chain && !matches!(r, DOT | QDOT | CALL | INDEX) {
                self.steps.push(CHAIN as u32);
                chain = false;
            }
            chain |= r == QDOT;
            self.steps.push(p as u32);
            p = e;
        }
        if chain {
            self.steps.push(CHAIN as u32);
        }
        let count = self.steps.len();
        for s in (base..count).rev() {
            let at = self.steps[s] as usize;
            let ty = if at == CHAIN { T::ChainExpression } else { self.step_type(i, at) };
            self.v.enter(ty, i, at);
        }
        let first = self.steps[base] as usize;
        if matches!(self.role(first), ASSIGN | POSTFIX) {
            self.target(i, first);
        } else {
            self.operand(i);
        }
        let mut e = first;
        for s in base..count {
            let at = self.steps[s] as usize;
            if at == CHAIN {
                self.v.leave(T::ChainExpression, i, e);
                continue;
            }
            e = self.step(at);
            let ty = self.step_type(i, at);
            self.v.leave(ty, i, e);
        }
        self.steps.truncate(base);
        e
    }

    fn step_type(&self, i: usize, at: usize) -> T {
        match self.role(at) {
            DOT if is_private(self.a.kind(at + 1)) => T::PrivateFieldExpression,
            DOT => T::StaticMemberExpression,
            QDOT => match self.role(at + 1) {
                CALL => T::CallExpression,
                INDEX => T::ComputedMemberExpression,
                _ if is_private(self.a.kind(at + 1)) => T::PrivateFieldExpression,
                _ => T::StaticMemberExpression,
            },
            CALL => T::CallExpression,
            INDEX => T::ComputedMemberExpression,
            TAGGED | TAG_HEAD => T::TaggedTemplateExpression,
            POSTFIX => T::UpdateExpression,
            ASSIGN => T::AssignmentExpression,
            COND_Q => T::ConditionalExpression,
            _ if is_logical(self.a.kind(at)) => T::LogicalExpression,
            _ if at == i + 1 && self.role(i) == NAME => T::PrivateInExpression,
            _ => T::BinaryExpression,
        }
    }

    /// What the step at `p` adds to its operand. Returns the token behind it.
    fn step(&mut self, p: usize) -> usize {
        match self.role(p) {
            DOT => {
                self.v.leaf(key_type(self.a.kind(p + 1)), p + 1);
                p + 2
            }
            QDOT if self.a.is_opener(p + 1) => self.step(p + 1),
            QDOT => {
                self.v.leaf(key_type(self.a.kind(p + 1)), p + 1);
                p + 2
            }
            CALL => self.arguments(p),
            INDEX => self.expression(p + 1) + 1,
            BIN | ASSIGN => self.assignment(p + 1, self.a.link(p)),
            COND_Q => {
                let c = self.assignment(p + 1, usize::MAX);
                self.assignment(c + 1, self.a.link(c))
            }
            TAGGED | TAG_HEAD => self.template(p),
            _ => p + 1,
        }
    }

    fn arguments(&mut self, i: usize) -> usize {
        let mut j = i + 1;
        while self.role(j) != CLOSE {
            j = self.element(j);
            j += (self.role(j) == SEP) as usize;
        }
        j + 1
    }
    /// Array element or argument, which can be a spread.
    fn element(&mut self, i: usize) -> usize {
        if self.role(i) != SPREAD {
            return self.assignment(i, usize::MAX);
        }
        self.v.enter(T::SpreadElement, i, i);
        let e = self.assignment(i + 1, usize::MAX);
        self.done(T::SpreadElement, i, e)
    }

    fn template(&mut self, i: usize) -> usize {
        self.v.enter(T::TemplateLiteral, i, i);
        self.v.leaf(T::TemplateElement, i);
        let mut e = i + 1;
        if self.a.is_opener(i) {
            loop {
                e = self.expression(e);
                self.v.leaf(T::TemplateElement, e);
                e += 1;
                if self.role(e - 1) == TPL_TAIL {
                    break;
                }
            }
        }
        self.done(T::TemplateLiteral, i, e)
    }

    fn operand(&mut self, i: usize) -> usize {
        match self.role(i) {
            REF => {
                self.v.leaf(T::IdentifierReference, i);
                i + 1
            }
            LIT => {
                let ty = literal_type(self.a.kind(i));
                if ty == T::TemplateLiteral {
                    return self.template(i);
                }
                self.v.leaf(ty, i);
                i + 1
            }
            THIS => {
                self.v.leaf(T::ThisExpression, i);
                i + 1
            }
            SUPER => {
                self.v.leaf(T::Super, i);
                i + 1
            }
            GROUP => {
                self.v.enter(T::ParenthesizedExpression, i, i);
                let e = self.expression(i + 1) + 1;
                self.done(T::ParenthesizedExpression, i, e)
            }
            ARRAY => {
                self.v.enter(T::ArrayExpression, i, i);
                let mut j = i + 1;
                while self.role(j) != CLOSE {
                    if self.role(j) == SEP {
                        self.v.leaf(T::Elision, j);
                        j += 1;
                        continue;
                    }
                    j = self.element(j);
                    j += (self.role(j) == SEP) as usize;
                }
                self.done(T::ArrayExpression, i, j + 1)
            }
            OBJECT => {
                self.v.enter(T::ObjectExpression, i, i);
                let mut j = i + 1;
                while self.role(j) != CLOSE {
                    j = self.property(j);
                    j += (self.role(j) == SEP) as usize;
                }
                self.done(T::ObjectExpression, i, j + 1)
            }
            TPL_HEAD => self.template(i),
            FN_EXPR | FN_DECL => self.function(i, i),
            CLASS_EXPR | CLASS_DECL => self.class(i),
            BIND | ARROW_PARAMS => self.arrow(i, i),
            ASYNC => match self.role(i + 1) {
                FN_EXPR | FN_DECL => self.function(i, i + 1),
                _ => self.arrow(i, i + 1),
            },
            UNARY => {
                self.v.enter(T::UnaryExpression, i, i);
                let e = self.assignment(i + 1, self.a.link(i));
                self.done(T::UnaryExpression, i, e)
            }
            PREFIX => {
                self.v.enter(T::UpdateExpression, i, i);
                let e = self.target(i + 1, self.a.link(i));
                self.done(T::UpdateExpression, i, e)
            }
            AWAIT => {
                self.v.enter(T::AwaitExpression, i, i);
                let e = self.assignment(i + 1, self.a.link(i));
                self.done(T::AwaitExpression, i, e)
            }
            YIELD => {
                self.v.enter(T::YieldExpression, i, i);
                let j = i + 1 + (self.role(i + 1) == YIELD_STAR) as usize;
                let e = if j < self.a.link(i) { self.assignment(j, self.a.link(i)) } else { j };
                self.done(T::YieldExpression, i, e)
            }
            NEW => {
                self.v.enter(T::NewExpression, i, i);
                let (args, e) = self.a.new_parts(i);
                self.assignment(i + 1, args);
                if args < e {
                    self.arguments(args);
                }
                self.done(T::NewExpression, i, e)
            }
            META => {
                let ty = if self.a.kind(i) == crate::kinds::KwNew { T::NewTarget } else { T::ImportMeta };
                self.v.enter(ty, i, i);
                self.done(ty, i, i + 3)
            }
            IMPORT_CALL => {
                self.v.enter(T::ImportExpression, i, i);
                let e = self.arguments(i + 1);
                self.done(T::ImportExpression, i, e)
            }
            NAME => {
                self.v.leaf(T::PrivateIdentifier, i);
                i + 1
            }
            r => panic!("no expression starts with {} at token {i}", NAMES[r as usize]),
        }
    }

    fn property(&mut self, i: usize) -> usize {
        match self.role(i) {
            SPREAD => self.element(i),
            SHORT => {
                self.v.enter(T::ObjectProperty, i, i);
                self.v.leaf(T::IdentifierName, i);
                self.v.leaf(T::IdentifierReference, i);
                self.done(T::ObjectProperty, i, i + 1)
            }
            _ => {
                let j = self.modifiers(i);
                let k = if self.role(j) == COMPUTED { self.a.link(j) + 1 } else { j + 1 };
                if self.role(k) == PARAMS {
                    self.v.enter(T::ObjectMethodProperty, i, j);
                    self.key(j);
                    let e = self.method(k);
                    return self.done(T::ObjectMethodProperty, i, e);
                }
                self.v.enter(T::ObjectProperty, i, j);
                self.key(j);
                let e = self.assignment(k + 1, usize::MAX);
                self.done(T::ObjectProperty, i, e)
            }
        }
    }
}
