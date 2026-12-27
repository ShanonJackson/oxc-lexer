//! From the tape back to the tree: rebuilds the nodes of oxc's AST from roles, links and token kinds alone.
//!
//! `oracle.rs` derives a tape from the AST, which shows that every role and link is right. This is the other
//! direction and shows that nothing is missing: the reader never looks at the source text, at line breaks or at
//! operator precedence, it has no table of what may follow what, and still finds every node with its type and
//! its extent. `nodes_of` gives oxc's own nodes for comparison (`oracle nodes`).
//!
//! It is also the pattern for any consumer that wants to walk a tape. The full tape is expected; for a lean one
//! ask `lean::Tree::full_link` for the links.
use oxc_ast::AstKind;
use oxc_ast::AstType as A;
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

use crate::kinds as k;
use crate::roles::*;
use crate::tape::Tape;

/// First token, one past the last token, type.
pub type Node = (u32, std::cmp::Reverse<u32>, u8);

pub struct Reader<'a> {
    t: &'a Tape<'a>,
    role: &'a [u8],
    link: &'a dyn Fn(usize) -> usize,
    nodes: Vec<Node>,
    /// The first place where the tape makes no sense.
    pub stuck: Option<usize>,
    steps: usize,
}

impl<'a> Reader<'a> {
    /// `role` normalized, `link` for the roles in `HAS_LINK`.
    pub fn new(t: &'a Tape<'a>, role: &'a [u8], link: &'a dyn Fn(usize) -> usize) -> Self {
        Self { t, role, link, nodes: Vec::new(), stuck: None, steps: 0 }
    }

    /// All nodes, sorted.
    pub fn read(mut self) -> (Vec<Node>, Option<usize>) {
        self.put(A::Program, 0, self.t.n);
        let mut i = 0;
        if self.is(0, HASHBANG) {
            self.put(A::Hashbang, 0, 1);
            i = 1;
        }
        self.body(i, self.t.n);
        self.nodes.sort_unstable();
        (self.nodes, self.stuck)
    }

    // --- basics ---

    fn role(&self, i: usize) -> u8 {
        if i < self.t.n { NORM[self.role[i] as usize] } else { NONE }
    }
    fn is(&self, i: usize, role: u8) -> bool {
        self.role(i) == role
    }
    fn kind(&self, i: usize) -> u8 {
        if i < self.t.n { self.t.kinds[i] } else { k::Eof }
    }
    /// The link of `i`, which must point forwards. Broken tapes end the walk instead of hanging it.
    fn to(&mut self, i: usize) -> usize {
        let e = if i < self.t.n { (self.link)(i) } else { 0 };
        self.steps += 1;
        if e <= i || e > self.t.n || self.steps > 20 * self.t.n + 100 {
            self.stop(i);
            return self.t.n;
        }
        e
    }
    fn stop(&mut self, i: usize) {
        if self.stuck.is_none() {
            self.stuck = Some(i);
        }
    }
    fn put(&mut self, ty: A, start: usize, end: usize) {
        self.nodes.push((start as u32, std::cmp::Reverse(end as u32), ty as u8));
    }
    /// A node of one token.
    fn one(&mut self, ty: A, i: usize) -> usize {
        self.put(ty, i, i + 1);
        i + 1
    }
    /// `p` has to be the end `e` that a link promised.
    fn meet(&mut self, p: usize, e: usize) {
        if p != e {
            self.stop(p.min(e));
        }
    }

    // --- statements ---

    /// Statements behind a directive prologue: a program or a function body.
    fn body(&mut self, mut i: usize, end: usize) {
        while i < end && self.is(i, LIT) && matches!(self.kind(i), k::String | k::StringCooked) {
            // A statement that is a string and nothing else.
            let e = if self.is(i + 1, SEMI) { i + 2 } else { i + 1 };
            if e == i + 1 && self.continues(e) {
                break;
            }
            self.put(A::Directive, i, e);
            self.one(A::StringLiteral, i);
            i = e;
        }
        self.statements(i, end);
    }

    /// Whether the token at `p` belongs to the expression in front of it.
    fn continues(&self, p: usize) -> bool {
        matches!(self.role(p), BIN | ASSIGN | COND_Q | SEQ | DOT | QDOT | INDEX | CALL | NEWARGS | TAGGED | TAG_HEAD | POSTFIX | ARROW)
    }

    fn statements(&mut self, mut i: usize, end: usize) {
        while i < end && self.stuck.is_none() {
            i = self.statement(i);
        }
        self.meet(i, end);
    }

    /// `{ ... }` with a node of type `ty` around it.
    fn block(&mut self, open: usize, ty: A) -> usize {
        let close = self.to(open);
        self.put(ty, open, close + 1);
        if ty as u8 == A::FunctionBody as u8 { self.body(open + 1, close) } else { self.statements(open + 1, close) }
        close + 1
    }

    /// `( expression )`, returns the token behind it.
    fn head(&mut self, open: usize) -> usize {
        let close = self.to(open);
        self.region(open + 1, close);
        close + 1
    }

    /// `e` without the semicolon in front of it.
    fn bare(&self, e: usize) -> usize {
        if e > 0 && self.is(e - 1, SEMI) { e - 1 } else { e }
    }

    fn statement(&mut self, i: usize) -> usize {
        let simple = |s: &mut Self, ty: A| {
            let e = s.to(i);
            s.put(ty, i, e);
            e
        };
        match self.role(i) {
            BLOCK => self.block(i, A::BlockStatement),
            EMPTY => self.one(A::EmptyStatement, i),
            VAR => {
                let e = simple(self, A::VariableDeclaration);
                let p = self.declarators(i + 1);
                let to = self.bare(e);
                self.meet(p, to);
                e
            }
            IF => {
                let e = simple(self, A::IfStatement);
                let mut p = self.head(i + 1);
                p = self.statement(p);
                if p < e {
                    if !self.is(p, ELSE) {
                        self.stop(p);
                    }
                    p = self.statement(p + 1);
                }
                self.meet(p, e);
                e
            }
            FOR => self.for_statement(i),
            WHILE => {
                let e = simple(self, A::WhileStatement);
                let p = self.head(i + 1);
                let p = self.statement(p);
                self.meet(p, e);
                e
            }
            DO => {
                let e = simple(self, A::DoWhileStatement);
                let p = self.statement(i + 1);
                if !self.is(p, DO_WHILE) {
                    self.stop(p);
                    return e;
                }
                self.head(p + 1);
                e
            }
            WITH => {
                let e = simple(self, A::WithStatement);
                let p = self.head(i + 1);
                let p = self.statement(p);
                self.meet(p, e);
                e
            }
            RETURN | THROW => {
                let e = simple(self, if self.is(i, RETURN) { A::ReturnStatement } else { A::ThrowStatement });
                let to = self.bare(e);
                if i + 1 < to {
                    self.region(i + 1, to);
                }
                e
            }
            BREAK | CONTINUE => {
                let e = simple(self, if self.is(i, BREAK) { A::BreakStatement } else { A::ContinueStatement });
                if self.is(i + 1, LABEL) && i + 1 < e {
                    self.one(A::LabelIdentifier, i + 1);
                }
                e
            }
            DEBUGGER => simple(self, A::DebuggerStatement),
            TRY => {
                let e = simple(self, A::TryStatement);
                let mut p = self.block(i + 1, A::BlockStatement);
                if self.is(p, CATCH) && p < e {
                    let to = self.to(p);
                    self.put(A::CatchClause, p, to);
                    p += 1;
                    if self.is(p, CATCH_HEAD) {
                        let close = self.to(p);
                        self.put(A::CatchParameter, p + 1, close);
                        let q = self.binding(p + 1);
                        self.meet(q, close);
                        p = close + 1;
                    }
                    p = self.block(p, A::BlockStatement);
                    self.meet(p, to);
                }
                if self.is(p, FINALLY) && p < e {
                    p = self.block(p + 1, A::BlockStatement);
                }
                self.meet(p, e);
                e
            }
            SWITCH => {
                let e = simple(self, A::SwitchStatement);
                let open = self.head(i + 1);
                let close = self.to(open);
                let mut p = open + 1;
                while p < close && self.stuck.is_none() {
                    let to = self.to(p);
                    self.put(A::SwitchCase, p, to);
                    let colon = if self.is(p, CASE) { self.expression(p + 1) } else { p + 1 };
                    if !self.is(colon, CASE_COLON) {
                        self.stop(colon);
                    }
                    self.statements(colon + 1, to);
                    p = to;
                }
                self.meet(close + 1, e);
                e
            }
            LABEL => {
                self.one(A::LabelIdentifier, i);
                let e = self.to(i + 1);
                self.put(A::LabeledStatement, i, e);
                let p = self.statement(i + 2);
                self.meet(p, e);
                e
            }
            FN_DECL => self.function(i, i),
            ASYNC if self.is(i + 1, FN_DECL) => self.function(i, i + 1),
            CLASS_DECL => self.class(i),
            IMPORT => self.import(i),
            EXPORT => self.export(i),
            _ => {
                let p = self.expression(i);
                let p = if self.is(p, SEMI) { p + 1 } else { p };
                self.put(A::ExpressionStatement, i, p);
                p
            }
        }
    }

    fn for_statement(&mut self, i: usize) -> usize {
        let e = self.to(i);
        let open = i + 1 + self.is(i + 1, FOR_AWAIT) as usize;
        let close = self.to(open);
        let mut p = open + 1;
        if self.is(p, VAR) {
            let to = self.to(p);
            self.put(A::VariableDeclaration, p, to);
            let q = self.declarators(p + 1);
            self.meet(q, to);
            p = to;
        } else if !self.is(p, FOR_SEMI) {
            let start = p;
            p = self.expression(p);
            if matches!(self.role(p), FOR_IN | FOR_OF) {
                self.unwrap(start);
            }
        }
        let ty = match self.role(p) {
            FOR_IN | FOR_OF => {
                let to = self.to(p);
                self.region(p + 1, to);
                self.meet(to, close);
                if self.is(p, FOR_IN) { A::ForInStatement } else { A::ForOfStatement }
            }
            _ => {
                for _ in 0..2 {
                    if !self.is(p, FOR_SEMI) {
                        self.stop(p);
                    }
                    p += 1;
                    if p < close && !self.is(p, FOR_SEMI) {
                        p = self.expression(p);
                    }
                }
                self.meet(p, close);
                A::ForStatement
            }
        };
        self.put(ty, i, e);
        let p = self.statement(close + 1);
        self.meet(p, e);
        e
    }

    fn declarators(&mut self, mut p: usize) -> usize {
        loop {
            let start = p;
            p = self.binding(p);
            if self.is(p, INIT) {
                p = self.value(p);
            }
            self.put(A::VariableDeclarator, start, p);
            if !self.is(p, DSEP) || self.stuck.is_some() {
                return p;
            }
            p += 1;
        }
    }

    /// `= value` at `p`, returns its end.
    fn value(&mut self, p: usize) -> usize {
        let e = self.to(p);
        self.region(p + 1, e);
        e
    }

    // --- modules ---

    /// `from "a" with {..};` up to `e`.
    fn source(&mut self, p: usize, e: usize) {
        if !self.is(p, SOURCE) {
            return self.stop(p);
        }
        let mut p = self.one(A::StringLiteral, p);
        if self.is(p, WITH) && p < e {
            let to = self.to(p);
            self.put(A::WithClause, p + 1, to);
            let mut q = p + 2;
            while q < to - 1 && self.stuck.is_none() {
                self.put(A::ImportAttribute, q, q + 3);
                self.name(q);
                self.one(A::StringLiteral, q + 2);
                q += 3 + self.is(q + 3, SEP) as usize;
            }
            p = to;
        }
        let to = self.bare(e);
        self.meet(p, to);
    }

    /// A name that may be a string.
    fn name(&mut self, i: usize) -> usize {
        let string = matches!(self.kind(i), k::String | k::StringCooked);
        self.one(if string { A::StringLiteral } else { A::IdentifierName }, i)
    }

    fn import(&mut self, i: usize) -> usize {
        let e = self.to(i);
        self.put(A::ImportDeclaration, i, e);
        let mut p = i + 1;
        if self.is(p, BIND) {
            self.one(A::ImportDefaultSpecifier, p);
            p = self.one(A::BindingIdentifier, p);
            p += self.is(p, SEP) as usize;
        }
        if self.is(p, STAR) {
            self.put(A::ImportNamespaceSpecifier, p, p + 3);
            p = self.one(A::BindingIdentifier, p + 2);
        } else if self.is(p, IMPORT_SPECS) {
            let close = self.to(p);
            p += 1;
            while p < close && self.stuck.is_none() {
                let start = p;
                p = self.name(p);
                if self.is(start, IMPORTED) {
                    p += 1; // `as`
                    p = self.one(A::BindingIdentifier, p);
                } else {
                    self.one(A::BindingIdentifier, start);
                }
                self.put(A::ImportSpecifier, start, p);
                p += self.is(p, SEP) as usize;
            }
            p = close + 1;
        }
        self.source(p + self.is(p, FROM) as usize, e);
        e
    }

    fn export(&mut self, i: usize) -> usize {
        let e = self.to(i);
        let p = i + 1;
        match self.role(p) {
            EXPORT_DEFAULT => {
                self.put(A::ExportDefaultDeclaration, i, e);
                let q = match self.role(p + 1) {
                    FN_DECL => self.function(p + 1, p + 1),
                    ASYNC if self.is(p + 2, FN_DECL) => self.function(p + 1, p + 2),
                    CLASS_DECL => self.class(p + 1),
                    _ => self.expression(p + 1),
                };
                let to = self.bare(e);
                self.meet(q, to);
            }
            STAR => {
                self.put(A::ExportAllDeclaration, i, e);
                let mut q = p + 1;
                if self.is(q, AS) {
                    q = self.name(q + 1);
                }
                self.source(q + 1, e);
            }
            EXPORT_SPECS => {
                let close = self.to(p);
                let from = self.is(close + 1, FROM) && close + 1 < e;
                self.put(if from { A::ExportFromDeclaration } else { A::ExportNamedDeclaration }, i, e);
                let mut q = p + 1;
                while q < close && self.stuck.is_none() {
                    let start = q;
                    if from {
                        self.name(start);
                    } else {
                        self.one(A::IdentifierReference, start);
                    }
                    q += 1;
                    if self.is(q, AS) {
                        q = self.name(q + 1);
                    } else {
                        self.name(start);
                    }
                    self.put(A::ExportSpecifier, start, q);
                    q += self.is(q, SEP) as usize;
                }
                if from {
                    self.source(close + 2, e);
                }
            }
            _ => {
                self.put(A::ExportDeclaration, i, e);
                let q = self.statement(p);
                self.meet(q, e);
            }
        }
        e
    }

    // --- functions and classes ---

    /// `function` at `i`, or `async` at `start` in front of it.
    fn function(&mut self, start: usize, i: usize) -> usize {
        let mut p = i + 1 + self.is(i + 1, FN_STAR) as usize;
        if self.is(p, BIND) {
            p = self.one(A::BindingIdentifier, p);
        }
        let e = self.params_and_body(p);
        self.put(A::Function, start, e);
        let to = self.to(i);
        self.meet(e, to);
        e
    }

    fn params_and_body(&mut self, open: usize) -> usize {
        let p = self.params(open);
        self.block(p, A::FunctionBody)
    }

    fn params(&mut self, open: usize) -> usize {
        let close = self.to(open);
        self.put(A::FormalParameters, open, close + 1);
        let mut p = open + 1;
        while p < close && self.stuck.is_none() {
            let start = p;
            if self.is(p, REST) {
                let to = self.to(p);
                p = self.rest(p);
                self.put(A::FormalParameterRest, start, to);
            } else {
                p = self.binding(p);
                if self.is(p, DEFAULT) {
                    p = self.value(p);
                }
                self.put(A::FormalParameter, start, p);
            }
            p += self.is(p, SEP) as usize;
        }
        self.meet(p, close);
        close + 1
    }

    fn class(&mut self, i: usize) -> usize {
        let e = self.to(i);
        self.put(A::Class, i, e);
        let mut p = i + 1;
        if self.is(p, BIND) {
            p = self.one(A::BindingIdentifier, p);
        }
        if self.is(p, EXTENDS) {
            p = self.value(p);
        }
        if !self.is(p, CLASS_BODY) {
            self.stop(p);
            return e;
        }
        let close = self.to(p);
        self.put(A::ClassBody, p, close + 1);
        p += 1;
        while p < close && self.stuck.is_none() {
            if self.is(p, EMPTY) {
                p += 1;
                continue;
            }
            let start = p;
            if self.is(p, STATIC) {
                p += 1;
                if self.is(p, STATIC_BLOCK) {
                    let to = self.to(p);
                    self.put(A::StaticBlock, start, to + 1);
                    self.statements(p + 1, to);
                    p = to + 1;
                    continue;
                }
            }
            p = self.modifiers(p);
            p = self.key(p);
            if self.is(p, PARAMS) {
                p = self.method(p);
                self.put(A::MethodDefinition, start, p);
            } else {
                if self.is(p, FIELD) {
                    p = self.value(p);
                }
                p += self.is(p, SEMI) as usize;
                self.put(A::PropertyDefinition, start, p);
            }
        }
        self.meet(close + 1, e);
        e
    }

    fn modifiers(&self, mut p: usize) -> usize {
        while matches!(self.role(p), ASYNC | METHOD_STAR | GET | SET) {
            p += 1;
        }
        p
    }

    /// Parameters and body of a method, a node without a word of its own.
    fn method(&mut self, open: usize) -> usize {
        let e = self.params_and_body(open);
        self.put(A::Function, open, e);
        e
    }

    fn key(&mut self, p: usize) -> usize {
        match self.role(p) {
            COMPUTED => self.head(p),
            KEY => {
                if matches!(self.kind(p), k::PrivateIdent | k::PrivateIdentEscaped) {
                    return self.one(A::PrivateIdentifier, p);
                }
                match self.literal(p) {
                    Some(ty) => self.one(ty, p),
                    None => self.one(A::IdentifierName, p),
                }
            }
            _ => {
                self.stop(p);
                p + 1
            }
        }
    }

    // --- patterns ---

    fn rest(&mut self, p: usize) -> usize {
        let e = self.to(p);
        self.put(A::BindingRestElement, p, e);
        let q = self.binding(p + 1);
        self.meet(q, e);
        e
    }

    /// A binding with its default value.
    fn binding_default(&mut self, start: usize) -> usize {
        let p = self.binding(start);
        if !self.is(p, DEFAULT) {
            return p;
        }
        let e = self.value(p);
        self.put(A::AssignmentPattern, start, e);
        e
    }

    fn binding(&mut self, p: usize) -> usize {
        match self.role(p) {
            BIND | SHORT_BIND => self.one(A::BindingIdentifier, p),
            ARRAY_BIND => {
                let close = self.to(p);
                self.put(A::ArrayPattern, p, close + 1);
                let mut q = p + 1;
                while q < close && self.stuck.is_none() {
                    q = match self.role(q) {
                        SEP => q,
                        REST => self.rest(q),
                        _ => self.binding_default(q),
                    };
                    q += self.is(q, SEP) as usize;
                }
                self.meet(q, close);
                close + 1
            }
            OBJECT_BIND => {
                let close = self.to(p);
                self.put(A::ObjectPattern, p, close + 1);
                let mut q = p + 1;
                while q < close && self.stuck.is_none() {
                    let start = q;
                    if self.is(q, REST) {
                        q = self.rest(q);
                    } else {
                        if self.is(q, SHORT_BIND) {
                            self.one(A::IdentifierName, q);
                            q = self.binding_default(q);
                        } else {
                            let colon = self.key(q);
                            let to = self.to(colon);
                            q = self.binding_default(colon + 1);
                            self.meet(q, to);
                        }
                        self.put(A::BindingProperty, start, q);
                    }
                    q += self.is(q, SEP) as usize;
                }
                self.meet(q, close);
                close + 1
            }
            _ => {
                self.stop(p);
                p + 1
            }
        }
    }

    /// An assignment target with its default value.
    fn target_default(&mut self, start: usize) -> usize {
        let p = self.operand(start);
        self.unwrap(start);
        if !self.is(p, DEFAULT) {
            return p;
        }
        let e = self.value(p);
        self.put(A::AssignmentTargetWithDefault, start, e);
        e
    }

    fn rest_target(&mut self, p: usize) -> usize {
        let e = self.to(p);
        self.put(A::AssignmentTargetRest, p, e);
        let q = self.operand(p + 1);
        self.unwrap(p + 1);
        self.meet(q, e);
        e
    }

    /// oxc drops the parentheses around the assignment target at `i`.
    fn unwrap(&mut self, mut i: usize) {
        while self.is(i, GROUP) {
            let e = self.to(i) + 1;
            let node = (i as u32, std::cmp::Reverse(e as u32), A::ParenthesizedExpression as u8);
            if let Some(at) = self.nodes.iter().rposition(|n| *n == node) {
                // Not if the target only starts there: `(a).b = 1`.
                if self.continues(e) && !matches!(self.role(e), ASSIGN | POSTFIX) {
                    return;
                }
                self.nodes.swap_remove(at);
            }
            i += 1;
        }
    }

    // --- expressions ---

    /// The expression from `i` to `end`.
    fn region(&mut self, i: usize, end: usize) {
        let p = self.expression_to(i, end);
        self.meet(p, end);
    }

    /// The expression at `s`, which ends where no role continues it.
    fn expression(&mut self, s: usize) -> usize {
        self.expression_to(s, self.t.n)
    }

    /// The expression at `s`, up to `end` at the most: an operand and everything that has it on its left.
    /// What is on the right of an operator is what its link spans.
    fn expression_to(&mut self, s: usize, end: usize) -> usize {
        let mut p = self.operand(s);
        loop {
            if self.stuck.is_some() {
                return self.t.n;
            }
            if p >= end {
                return p;
            }
            match self.role(p) {
                BIN => {
                    let ty = match self.kind(p) {
                        k::AmpAmp | k::PipePipe | k::Nullish => A::LogicalExpression,
                        k::KwIn if self.is(s, NAME) && p == s + 1 => A::PrivateInExpression,
                        _ => A::BinaryExpression,
                    };
                    p = self.value(p);
                    self.put(ty, s, p);
                }
                ASSIGN => {
                    self.unwrap(s);
                    p = self.value(p);
                    self.put(A::AssignmentExpression, s, p);
                }
                COND_Q => {
                    let colon = self.value(p);
                    p = self.value(colon);
                    self.put(A::ConditionalExpression, s, p);
                }
                SEQ => {
                    while p < end && self.is(p, SEQ) && self.stuck.is_none() {
                        p = self.value(p);
                    }
                    self.put(A::SequenceExpression, s, p);
                }
                _ => return p,
            }
        }
    }

    /// The literal at `i`.
    fn literal(&self, i: usize) -> Option<A> {
        Some(match self.kind(i) {
            k::String | k::StringCooked => A::StringLiteral,
            k::Number | k::Decimal | k::Float | k::Binary | k::Octal | k::Hex => A::NumericLiteral,
            k::BigInt => A::BigIntLiteral,
            k::RegExp => A::RegExpLiteral,
            k::KwTrue | k::KwFalse if self.is(i, LIT) => A::BooleanLiteral,
            k::KwNull if self.is(i, LIT) => A::NullLiteral,
            k::TemplateNoSub | k::TemplateNoSubCooked => A::TemplateLiteral,
            _ => return None,
        })
    }

    /// An operand with everything that binds as tightly as `.`, and prefix operators with their operand.
    fn operand(&mut self, i: usize) -> usize {
        let p = match self.role(i) {
            REF => self.one(A::IdentifierReference, i),
            LIT => match self.literal(i) {
                Some(ty) => self.one(ty, i),
                None => {
                    self.stop(i);
                    i + 1
                }
            },
            THIS => self.one(A::ThisExpression, i),
            SUPER => self.one(A::Super, i),
            NAME => return self.one(A::PrivateIdentifier, i), // `#a in b`
            META => {
                let ty = if self.kind(i) == k::KwNew { A::NewTarget } else { A::ImportMeta };
                self.put(ty, i, i + 3);
                i + 3
            }
            GROUP => {
                let p = self.head(i);
                self.put(A::ParenthesizedExpression, i, p);
                p
            }
            ARRAY => {
                let close = self.to(i);
                self.put(A::ArrayExpression, i, close + 1);
                self.elements(i + 1, close)
            }
            OBJECT => self.object(i),
            ARRAY_TGT => {
                let close = self.to(i);
                self.put(A::ArrayAssignmentTarget, i, close + 1);
                let mut p = i + 1;
                while p < close && self.stuck.is_none() {
                    p = match self.role(p) {
                        SEP => p,
                        REST => self.rest_target(p),
                        _ => self.target_default(p),
                    };
                    p += self.is(p, SEP) as usize;
                }
                self.meet(p, close);
                close + 1
            }
            OBJECT_TGT => {
                let close = self.to(i);
                self.put(A::ObjectAssignmentTarget, i, close + 1);
                let mut p = i + 1;
                while p < close && self.stuck.is_none() {
                    let start = p;
                    match self.role(p) {
                        REST => p = self.rest_target(p),
                        SHORT => {
                            p = self.one(A::IdentifierReference, p);
                            if self.is(p, DEFAULT) {
                                p = self.value(p);
                            }
                            self.put(A::AssignmentTargetPropertyIdentifier, start, p);
                        }
                        _ => {
                            let colon = self.key(p);
                            let to = self.to(colon);
                            p = self.target_default(colon + 1);
                            self.meet(p, to);
                            self.put(A::AssignmentTargetPropertyProperty, start, p);
                        }
                    }
                    p += self.is(p, SEP) as usize;
                }
                self.meet(p, close);
                close + 1
            }
            TPL_HEAD => {
                let e = self.template(i);
                self.put(A::TemplateLiteral, i, e);
                e
            }
            FN_EXPR => self.function(i, i),
            CLASS_EXPR => self.class(i),
            ASYNC if self.is(i + 1, FN_EXPR) => self.function(i, i + 1),
            ASYNC => return self.arrow(i, i + 1),
            ARROW_PARAMS | BIND => return self.arrow(i, i),
            UNARY | PREFIX | AWAIT | YIELD => {
                let ty = match self.role(i) {
                    UNARY => A::UnaryExpression,
                    PREFIX => A::UpdateExpression,
                    AWAIT => A::AwaitExpression,
                    _ => A::YieldExpression,
                };
                let e = self.to(i);
                self.put(ty, i, e);
                let p = i + 1 + self.is(i + 1, YIELD_STAR) as usize;
                if p < e {
                    self.region(p, e);
                    if self.is(i, PREFIX) {
                        self.unwrap(p);
                    }
                }
                return e;
            }
            NEW => {
                let mut p = self.operand(i + 1);
                if self.is(p, NEWARGS) {
                    p = self.arguments(p);
                }
                self.put(A::NewExpression, i, p);
                let e = self.to(i);
                self.meet(p, e);
                p
            }
            IMPORT_CALL => {
                let p = self.arguments(i + 1);
                self.put(A::ImportExpression, i, p);
                p
            }
            _ => {
                self.stop(i);
                i + 1
            }
        };
        self.chain(i, p)
    }

    /// `.a`, `[a]`, `(a)` and templates behind the operand from `s` to `p`.
    fn chain(&mut self, s: usize, mut p: usize) -> usize {
        let mut optional = false;
        while self.stuck.is_none() {
            let dots = matches!(self.role(p), DOT | QDOT);
            if self.is(p, QDOT) {
                optional = true;
                p += 1;
            } else if dots {
                p += 1;
            }
            match self.role(p) {
                NAME if dots => {
                    if matches!(self.kind(p), k::PrivateIdent | k::PrivateIdentEscaped) {
                        self.one(A::PrivateIdentifier, p);
                        self.put(A::PrivateFieldExpression, s, p + 1);
                    } else {
                        self.one(A::IdentifierName, p);
                        self.put(A::StaticMemberExpression, s, p + 1);
                    }
                    p += 1;
                }
                INDEX => {
                    p = self.head(p);
                    self.put(A::ComputedMemberExpression, s, p);
                }
                CALL => {
                    p = self.arguments(p);
                    self.put(A::CallExpression, s, p);
                }
                TAGGED => {
                    self.one(A::TemplateLiteral, p);
                    p += 1;
                    self.put(A::TaggedTemplateExpression, s, p);
                }
                TAG_HEAD => {
                    let e = self.template(p);
                    self.put(A::TemplateLiteral, p, e);
                    self.put(A::TaggedTemplateExpression, s, e);
                    p = e;
                }
                POSTFIX => {
                    self.unwrap(s);
                    p += 1;
                    self.put(A::UpdateExpression, s, p);
                    break;
                }
                _ => {
                    if dots {
                        self.stop(p);
                    }
                    break;
                }
            }
        }
        if optional {
            self.put(A::ChainExpression, s, p);
        }
        p
    }

    /// `async` at `start` if there is one, parameters at `p`.
    fn arrow(&mut self, start: usize, p: usize) -> usize {
        let arrow = if self.is(p, BIND) {
            self.one(A::FormalParameters, p);
            self.one(A::FormalParameter, p);
            self.one(A::BindingIdentifier, p)
        } else {
            self.params(p)
        };
        if !self.is(arrow, ARROW) {
            self.stop(arrow);
            return arrow;
        }
        let e = self.to(arrow);
        self.put(A::ArrowFunctionExpression, start, e);
        if self.is(arrow + 1, FNBODY) {
            let p = self.block(arrow + 1, A::FunctionBody);
            self.meet(p, e);
        } else {
            self.region(arrow + 1, e);
        }
        e
    }

    fn arguments(&mut self, open: usize) -> usize {
        let close = self.to(open);
        self.elements(open + 1, close)
    }

    /// The elements of an array or of arguments up to `close`, holes included.
    fn elements(&mut self, mut p: usize, close: usize) -> usize {
        while p < close && self.stuck.is_none() {
            p = match self.role(p) {
                SEP => p,
                SPREAD => {
                    let e = self.value(p);
                    self.put(A::SpreadElement, p, e);
                    e
                }
                _ => self.expression(p),
            };
            p += self.is(p, SEP) as usize;
        }
        self.meet(p, close);
        close + 1
    }

    fn object(&mut self, open: usize) -> usize {
        let close = self.to(open);
        self.put(A::ObjectExpression, open, close + 1);
        let mut p = open + 1;
        while p < close && self.stuck.is_none() {
            let start = p;
            match self.role(p) {
                SPREAD => {
                    p = self.value(p);
                    self.put(A::SpreadElement, start, p);
                }
                SHORT => {
                    self.one(A::IdentifierName, p);
                    p = self.one(A::IdentifierReference, p);
                    self.put(A::ObjectProperty, start, p);
                }
                _ => {
                    p = self.modifiers(p);
                    p = self.key(p);
                    if self.is(p, PARAMS) {
                        p = self.method(p);
                        self.put(A::ObjectMethodProperty, start, p);
                    } else {
                        if !self.is(p, PROP_COLON) {
                            self.stop(p);
                        }
                        p = self.value(p);
                        self.put(A::ObjectProperty, start, p);
                    }
                }
            }
            p += self.is(p, SEP) as usize;
        }
        self.meet(p, close);
        close + 1
    }

    /// The expressions of the template that opens at `i`.
    fn template(&mut self, i: usize) -> usize {
        let e = self.to(i);
        let mut p = i;
        while p < e && self.stuck.is_none() {
            p = self.expression(p + 1);
            if !matches!(self.role(p), TPL_MID | TPL_TAIL) {
                self.stop(p);
            }
        }
        self.meet(p, e);
        e + 1
    }
}

/// The nodes of oxc's AST in tokens, sorted. Left out: template elements, which are parts of tokens, and the
/// empty nodes for the holes of arrays.
struct Collect<'a> {
    t: &'a Tape<'a>,
    nodes: Vec<Node>,
}

impl<'a> Visit<'a> for Collect<'_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        let ty = kind.ty();
        if matches!(ty, A::TemplateElement | A::Elision) {
            return;
        }
        let s = kind.span();
        let at = |off: u32| self.t.spans[..self.t.n].partition_point(|s| s.start < off) as u32;
        let node = if ty as u8 == A::Program as u8 { (0, self.t.n as u32) } else { (at(s.start), at(s.end)) };
        self.nodes.push((node.0, std::cmp::Reverse(node.1), ty as u8));
    }
}

pub fn nodes_of(program: &oxc_ast::ast::Program, t: &Tape) -> Vec<Node> {
    let mut c = Collect { t, nodes: Vec::new() };
    c.visit_program(program);
    c.nodes.sort_unstable();
    c.nodes
}

/// The name of a node type.
pub fn type_name(ty: u8) -> String {
    // SAFETY: only called with values made from an `AstType`.
    format!("{:?}", unsafe { std::mem::transmute::<u8, A>(ty) })
}
