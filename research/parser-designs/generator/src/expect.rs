//! The tape a correct parser must write, derived from oxc_parser's AST. Every token gets its role from
//! the node it belongs to and its link from the spans of that node's children; nothing here looks at
//! what the parsers under test do. Tokens no node accounts for keep role 0 and are reported.
use automaton::kinds::*;
use automaton::roles::*;
use automaton::tape::Tape;
use oxc_ast::ast::*;
use oxc_span::{GetSpan, Span};

pub struct X<'t> {
    pub t: &'t Tape<'t>,
    /// Token starting (and ending) at a byte offset, plus one.
    start: Vec<u32>,
    end: Vec<u32>,
    pub role: Vec<u8>,
    pub link: Vec<u32>,
    pub err: Vec<String>,
}

type E<'a> = Expression<'a>;

impl<'t> X<'t> {
    pub fn new(t: &'t Tape<'t>, bytes: usize) -> Self {
        let mut start = vec![0; bytes + 2];
        let mut end = vec![0; bytes + 2];
        for i in 0..t.n {
            start[t.spans[i].start as usize] = i as u32 + 1;
            end[t.spans[i].end as usize] = i as u32 + 1;
        }
        Self { t, start, end, role: vec![0; t.n + 64], link: vec![0; t.n + 64], err: Vec::new() }
    }

    fn bad(&mut self, what: &str, at: usize) {
        if self.err.len() < 20 {
            let line = self.t.src[..at.min(self.t.src.len())].iter().filter(|&&c| c == b'\n').count() + 1;
            self.err.push(format!("{what} at line {line}"));
        }
    }
    /// Token that starts at byte `o`.
    fn at(&mut self, o: u32) -> usize {
        match self.start[o as usize] {
            0 => {
                self.bad("no token starts", o as usize);
                self.t.n
            }
            i => i as usize - 1,
        }
    }
    /// One past the token that ends at byte `o`.
    fn past(&mut self, o: u32) -> usize {
        match self.end[o as usize] {
            0 => {
                self.bad("no token ends", o as usize);
                self.t.n
            }
            i => i as usize,
        }
    }
    fn first(&mut self, s: Span) -> usize {
        self.at(s.start)
    }
    fn k(&self, i: usize) -> u8 {
        self.t.kinds[i.min(self.t.n)]
    }
    fn set(&mut self, i: usize, r: u8) {
        if i >= self.t.n {
            return;
        }
        if self.role[i] != 0 && self.role[i] != r {
            let (a, o) = (self.role[i], self.t.spans[i].start as usize);
            self.bad(&format!("token {i} `{}` is {} and {}", self.t.text(i), NAMES[a as usize], NAMES[r as usize]), o);
        }
        self.role[i] = r;
    }
    fn expect(&mut self, i: usize, k: u8, r: u8) {
        if self.k(i) != k {
            let o = self.t.spans[i.min(self.t.n - 1)].start as usize;
            self.bad(&format!("token {i} `{}` should become {}", self.t.text(i.min(self.t.n - 1)), NAMES[r as usize]), o);
        }
        self.set(i, r);
    }
    fn to(&mut self, i: usize, e: usize) {
        if i < self.t.n {
            self.link[i] = e as u32;
        }
    }
    fn put(&mut self, i: usize, r: u8, e: usize) {
        self.set(i, r);
        self.to(i, e);
    }
    fn br(&mut self, open: usize, close: usize, r: u8) {
        self.put(open, r, close);
        self.put(close, CLOSE, open);
        let pair = (self.k(open), self.k(close));
        if !matches!(pair, (LParen, RParen) | (LBracket, RBracket) | (LBrace, RBrace) | (Lt, Gt)) {
            let o = self.t.spans[open.min(self.t.n - 1)].start as usize;
            self.bad(&format!("{} is not a bracket", NAMES[r as usize]), o);
        }
    }
    /// The last token of a span if it is a semicolon.
    fn semi(&mut self, s: Span) {
        let p = self.past(s.end);
        if self.k(p - 1) == Semi {
            self.set(p - 1, SEMI);
        }
    }
    /// Separators of a list whose elements end at `ends` (`None` for a hole), from token `p` up to
    /// the closer: each comma links behind the element after it.
    fn commas(&mut self, mut p: usize, ends: &[Option<u32>], role: u8) -> usize {
        let mut sep = None;
        for e in ends {
            if let Some(e) = e {
                p = self.past(*e);
            }
            if let Some(s) = sep {
                self.to(s, p);
            }
            if self.k(p) == Comma {
                self.set(p, role);
                sep = Some(p);
                p += 1;
            } else {
                sep = None;
            }
        }
        if let Some(s) = sep {
            self.to(s, p);
        }
        p
    }

    /// `;` or `,` behind a member of a type.
    fn member_end(&mut self, q: usize) -> bool {
        match self.k(q) {
            Semi if self.role[q] == 0 => self.set(q, SEMI),
            Comma if self.role[q] == 0 => self.set(q, SEMI),
            _ => return false,
        }
        true
    }

    // ---------------------------------------------------------------- program and statements

    pub fn program(&mut self, p: &Program) {
        if p.hashbang.is_some() {
            self.set(0, HASHBANG);
        }
        self.directives(&p.directives);
        self.stmts(&p.body);
    }
    fn directives(&mut self, d: &[Directive]) {
        for d in d {
            let i = self.first(d.expression.span);
            self.set(i, LIT);
            self.semi(d.span);
        }
    }
    fn stmts(&mut self, b: &[Statement]) {
        for s in b {
            self.stmt(s);
        }
    }
    fn block(&mut self, s: Span, r: u8) {
        let (o, c) = (self.at(s.start), self.past(s.end) - 1);
        self.br(o, c, r);
    }
    fn head(&mut self, e: &E, r: u8) {
        let (o, c) = (self.first(e.span()) - 1, self.past(e.span().end));
        self.br(o, c, r);
        self.expr(e);
    }

    fn stmt(&mut self, s: &Statement) {
        let sp = s.span();
        let i = self.at(sp.start);
        let e = self.past(sp.end);
        match s {
            Statement::BlockStatement(b) => {
                self.block(b.span, BLOCK);
                self.stmts(&b.body);
            }
            Statement::BreakStatement(b) => {
                self.put(i, BREAK, e);
                if let Some(l) = &b.label {
                    let l = self.first(l.span);
                    self.set(l, LABEL);
                }
                self.semi(sp);
            }
            Statement::ContinueStatement(b) => {
                self.put(i, CONTINUE, e);
                if let Some(l) = &b.label {
                    let l = self.first(l.span);
                    self.set(l, LABEL);
                }
                self.semi(sp);
            }
            Statement::DebuggerStatement(_) => {
                self.put(i, DEBUGGER, e);
                self.semi(sp);
            }
            Statement::DoWhileStatement(d) => {
                self.put(i, DO, e);
                self.stmt(&d.body);
                let w = self.past(d.body.span().end);
                self.put(w, DO_WHILE, e);
                self.head(&d.test, HEAD);
                self.semi(sp);
            }
            Statement::EmptyStatement(_) => self.set(i, EMPTY),
            Statement::ExpressionStatement(x) => {
                self.expr(&x.expression);
                self.semi(sp);
            }
            Statement::ForInStatement(f) => {
                self.put(i, FOR, e);
                let (o, c) = (i + 1, self.past(f.right.span().end));
                self.br(o, c, FOR_HEAD);
                let x = self.for_left(&f.left, o + 1);
                self.put(x, FOR_IN, c);
                self.expr(&f.right);
                self.stmt(&f.body);
            }
            Statement::ForOfStatement(f) => {
                self.put(i, FOR, e);
                if f.r#await {
                    self.set(i + 1, FOR_AWAIT);
                }
                let (o, c) = (i + 1 + f.r#await as usize, self.past(f.right.span().end));
                self.br(o, c, FOR_HEAD);
                let x = self.for_left(&f.left, o + 1);
                self.put(x, FOR_OF, c);
                self.expr(&f.right);
                self.stmt(&f.body);
            }
            Statement::ForStatement(f) => {
                self.put(i, FOR, e);
                let c = self.first(f.body.span()) - 1;
                self.br(i + 1, c, FOR_HEAD);
                let mut p = i + 2;
                match &f.init {
                    Some(ForStatementInit::VariableDeclaration(d)) => {
                        self.var(d);
                        p = self.past(d.span.end);
                        let v = self.first(d.span);
                        self.to(v, p);
                    }
                    Some(x) => {
                        let x = x.to_expression();
                        self.expr(x);
                        p = self.past(x.span().end);
                    }
                    None => {}
                }
                self.expect(p, Semi, FOR_SEMI);
                p += 1;
                if let Some(x) = &f.test {
                    self.expr(x);
                    p = self.past(x.span().end);
                }
                self.expect(p, Semi, FOR_SEMI);
                if let Some(x) = &f.update {
                    self.expr(x);
                }
                self.stmt(&f.body);
            }
            Statement::IfStatement(f) => {
                self.put(i, IF, e);
                self.head(&f.test, HEAD);
                self.stmt(&f.consequent);
                if let Some(a) = &f.alternate {
                    let x = self.first(a.span()) - 1;
                    self.expect(x, KwElse, ELSE);
                    self.to(x, e);
                    self.stmt(a);
                }
            }
            Statement::LabeledStatement(l) => {
                self.set(i, LABEL);
                self.expect(i + 1, Colon, LABEL_COLON);
                self.to(i + 1, e);
                self.stmt(&l.body);
            }
            Statement::ReturnStatement(r) => {
                self.put(i, RETURN, e);
                if let Some(a) = &r.argument {
                    self.expr(a);
                }
                self.semi(sp);
            }
            Statement::SwitchStatement(s) => {
                self.put(i, SWITCH, e);
                self.head(&s.discriminant, HEAD);
                let o = self.past(s.discriminant.span().end) + 1;
                self.br(o, e - 1, SWITCH_BODY);
                for (n, c) in s.cases.iter().enumerate() {
                    let x = self.first(c.span);
                    let end = match s.cases.get(n + 1) {
                        Some(c) => self.first(c.span),
                        None => e - 1,
                    };
                    let colon = match &c.test {
                        Some(x) => {
                            self.expr(x);
                            self.past(x.span().end)
                        }
                        None => x + 1,
                    };
                    self.put(x, if c.test.is_some() { CASE } else { DEFAULT_CASE }, end);
                    self.expect(colon, Colon, CASE_COLON);
                    self.stmts(&c.consequent);
                }
            }
            Statement::ThrowStatement(r) => {
                self.put(i, THROW, e);
                self.expr(&r.argument);
                self.semi(sp);
            }
            Statement::TryStatement(t) => {
                self.put(i, TRY, e);
                self.block(t.block.span, BLOCK);
                self.stmts(&t.block.body);
                if let Some(c) = &t.handler {
                    let x = self.first(c.span);
                    let end = self.past(c.span.end);
                    self.put(x, CATCH, end);
                    if c.param.is_some() {
                        let body = self.first(c.body.span);
                        self.br(x + 1, body - 1, CATCH_HEAD);
                    }
                    if let Some(p) = &c.param {
                        self.binding(&p.pattern);
                        self.annot(p.type_annotation.as_deref());
                    }
                    self.block(c.body.span, BLOCK);
                    self.stmts(&c.body.body);
                }
                if let Some(f) = &t.finalizer {
                    let x = self.first(f.span) - 1;
                    let end = self.past(f.span.end);
                    self.expect(x, KwFinally, FINALLY);
                    self.to(x, end);
                    self.block(f.span, BLOCK);
                    self.stmts(&f.body);
                }
            }
            Statement::WhileStatement(w) => {
                self.put(i, WHILE, e);
                self.head(&w.test, HEAD);
                self.stmt(&w.body);
            }
            Statement::WithStatement(w) => {
                self.put(i, WITH, e);
                self.head(&w.object, HEAD);
                self.stmt(&w.body);
            }
            Statement::ImportDeclaration(d) => self.import(d),
            Statement::ExportAllDeclaration(d) => {
                self.put(i, EXPORT, e);
                let mut p = i + 1;
                if d.export_kind == ImportOrExportKind::Type {
                    self.set(p, TYPE_ONLY);
                    p += 1;
                }
                self.expect(p, Star, STAR);
                if let Some(x) = &d.exported {
                    self.set(p + 1, AS);
                    let x = self.first(x.span());
                    self.set(x, EXPORTED);
                    p = x;
                }
                self.expect(p + 1, KwFrom, FROM);
                self.source(&d.source, d.with_clause.as_deref());
                self.semi(sp);
            }
            Statement::ExportDefaultDeclaration(d) => {
                self.put(i, EXPORT, e);
                let mut p = i + 1;
                // `export default @dec class` and `@dec export default class` both exist.
                if self.k(i) != KwExport {
                    self.role[i] = 0;
                    p = i;
                    while self.k(p) != KwExport && p < self.t.n {
                        p += 1;
                    }
                    self.put(p, EXPORT, e);
                    p += 1;
                }
                self.expect(p, KwDefault, EXPORT_DEFAULT);
                match &d.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) => self.function(f, FN_DECL),
                    ExportDefaultDeclarationKind::ClassDeclaration(c) => self.class(c, CLASS_DECL),
                    ExportDefaultDeclarationKind::TSInterfaceDeclaration(c) => self.interface(c),
                    x => {
                        self.expr(x.to_expression());
                        self.semi(sp);
                    }
                }
            }
            Statement::ExportDeclaration(d) => {
                let mut p = i;
                while self.k(p) != KwExport && p < self.t.n {
                    p += 1;
                }
                self.put(p, EXPORT, e);
                self.decl(&d.declaration);
            }
            Statement::ExportNamedDeclaration(d) => {
                self.put(i, EXPORT, e);
                self.export_specs(i + 1, d.export_kind, &d.specifiers);
                self.semi(sp);
            }
            Statement::ExportFromDeclaration(d) => {
                self.put(i, EXPORT, e);
                let c = self.export_specs(i + 1, d.export_kind, &d.specifiers);
                self.expect(c + 1, KwFrom, FROM);
                self.source(&d.source, d.with_clause.as_deref());
                self.semi(sp);
            }
            Statement::TSExportAssignment(d) => {
                self.put(i, EXPORT, e);
                self.expect(i + 1, Eq, EXPORT_EQ);
                self.expr(&d.expression);
                self.semi(sp);
            }
            Statement::TSNamespaceExportDeclaration(d) => {
                self.put(i, EXPORT, e);
                self.expect(i + 1, KwAs, AS);
                self.expect(i + 2, KwNamespace, NAMESPACE);
                self.to(i + 2, e);
                let n = self.first(d.id.span);
                self.set(n, BIND);
                self.semi(sp);
            }
            d => self.decl(d.to_declaration()),
        }
    }

    /// Returns the token behind it.
    fn for_left(&mut self, l: &ForStatementLeft, from: usize) -> usize {
        match l {
            ForStatementLeft::VariableDeclaration(d) => {
                self.var(d);
                let (v, e) = (self.first(d.span), self.past(d.span.end));
                self.to(v, e);
                e
            }
            x => self.target(x.to_assignment_target(), from),
        }
    }

    fn var(&mut self, d: &VariableDeclaration) {
        let mut i = self.first(d.span);
        let e = self.past(d.span.end);
        while matches!(self.k(i), KwDeclare) {
            self.set(i, MOD);
            i += 1;
        }
        if d.kind == VariableDeclarationKind::AwaitUsing {
            self.set(i, MOD);
            i += 1;
        }
        self.put(i, VAR, e);
        for x in &d.declarations {
            self.binding(&x.id);
            if x.definite {
                let p = self.past(x.id.span().end);
                self.expect(p, Bang, DEFINITE);
            }
            self.annot(x.type_annotation.as_deref());
            if let Some(v) = &x.init {
                let (p, end) = (self.first(v.span()) - 1, self.past(v.span().end));
                self.expect(p, Eq, INIT);
                self.to(p, end);
                self.expr(v);
            }
        }
        let ends: Vec<_> = d.declarations.iter().map(|x| Some(x.span.end)).collect();
        self.commas(i + 1, &ends, DSEP);
        self.semi(d.span);
    }

    fn decl(&mut self, d: &Declaration) {
        let sp = d.span();
        let mut i = self.at(sp.start);
        let e = self.past(sp.end);
        match d {
            Declaration::VariableDeclaration(d) => self.var(d),
            Declaration::FunctionDeclaration(f) => self.function(f, FN_DECL),
            Declaration::ClassDeclaration(c) => self.class(c, CLASS_DECL),
            Declaration::TSTypeAliasDeclaration(d) => {
                i = self.declare(i);
                self.expect(i, KwType, TYPE_DECL);
                self.to(i, e);
                self.name(d.id.span, BIND);
                self.tparams(d.type_parameters.as_deref());
                let (p, end) = (self.type_first(&d.type_annotation) - 1, self.past(d.type_annotation.span().end));
                self.expect(p, Eq, TASSIGN);
                self.to(p, end);
                self.ty(&d.type_annotation);
                self.semi(sp);
            }
            Declaration::TSInterfaceDeclaration(d) => self.interface(d),
            Declaration::TSEnumDeclaration(d) => {
                i = self.declare(i);
                if d.r#const {
                    self.expect(i, KwConst, MOD);
                    i += 1;
                }
                self.expect(i, KwEnum, ENUM);
                self.to(i, e);
                self.name(d.id.span, BIND);
                self.block(d.body.span, ENUM_BODY);
                for m in &d.body.members {
                    let p = self.first(m.span);
                    match &m.id {
                        TSEnumMemberName::Identifier(_) => self.set(p, KEY),
                        TSEnumMemberName::String(_) => self.set(p, LIT),
                        TSEnumMemberName::ComputedString(s) => {
                            self.br(p, p + 2, COMPUTED);
                            self.name(s.span, LIT);
                        }
                        TSEnumMemberName::ComputedTemplateString(s) => {
                            self.br(p, p + 2, COMPUTED);
                            self.name(s.span, LIT);
                        }
                    }
                    if let Some(v) = &m.initializer {
                        let (p, end) = (self.first(v.span()) - 1, self.past(v.span().end));
                        self.expect(p, Eq, INIT);
                        self.to(p, end);
                        self.expr(v);
                    }
                }
                let ends: Vec<_> = d.body.members.iter().map(|x| Some(x.span.end)).collect();
                let p = self.first(d.body.span) + 1;
                self.commas(p, &ends, SEP);
            }
            Declaration::TSExternalModuleDeclaration(d) => {
                i = self.declare(i);
                self.put(i, NAMESPACE, e);
                self.name(d.id.span, LIT);
                self.with(d.attributes.as_deref());
                if let Some(b) = &d.body {
                    self.module_block(b);
                } else {
                    self.semi(sp);
                }
            }
            Declaration::TSNamespaceDeclaration(d) => {
                i = self.declare(i);
                self.put(i, NAMESPACE, e);
                self.name(d.id.span, BIND);
                let mut body = &d.body;
                loop {
                    match body {
                        TSNamespaceDeclarationBody::TSModuleBlock(b) => {
                            self.module_block(b);
                            break;
                        }
                        TSNamespaceDeclarationBody::TSNamespaceDeclaration(n) => {
                            let p = self.first(n.id.span);
                            self.expect(p - 1, Dot, DOT);
                            self.set(p, NAME);
                            body = &n.body;
                        }
                    }
                }
            }
            Declaration::TSGlobalDeclaration(d) => {
                i = self.declare(i);
                self.put(i, NAMESPACE, e);
                self.module_block(&d.body);
            }
            Declaration::TSImportEqualsDeclaration(d) => {
                self.put(i, IMPORT, e);
                if d.import_kind == ImportOrExportKind::Type {
                    self.set(i + 1, TYPE_ONLY);
                }
                self.name(d.id.span, BIND);
                let p = self.first(d.id.span) + 1;
                self.expect(p, Eq, IMPORT_EQ);
                match &d.module_reference {
                    TSModuleReference::ExternalModuleReference(x) => {
                        let s = self.first(x.expression.span);
                        self.set(s - 2, REF);
                        self.br(s - 1, s + 1, CALL);
                        self.set(s, SOURCE);
                    }
                    TSModuleReference::IdentifierReference(x) => self.name(x.span, REF),
                    TSModuleReference::QualifiedName(x) => self.qualified(x, REF),
                }
                self.semi(sp);
            }
        }
    }

    fn declare(&mut self, i: usize) -> usize {
        if self.k(i) == KwDeclare {
            self.set(i, MOD);
            return i + 1;
        }
        i
    }
    fn module_block(&mut self, b: &TSModuleBlock) {
        self.block(b.span, NS_BODY);
        self.directives(&b.directives);
        self.stmts(&b.body);
    }

    fn interface(&mut self, d: &TSInterfaceDeclaration) {
        let i = self.first(d.span);
        let e = self.past(d.span.end);
        let i = self.declare(i);
        self.expect(i, KwInterface, INTERFACE);
        self.to(i, e);
        self.name(d.id.span, BIND);
        self.tparams(d.type_parameters.as_deref());
        let body = self.first(d.body.span);
        if let Some(h) = d.extends.first() {
            let p = self.first(h.span) - 1;
            self.expect(p, KwExtends, EXTENDS);
            self.to(p, body);
            for h in &d.extends {
                self.type_name(&h.type_name, TREF);
                self.targs(h.type_arguments.as_deref());
            }
            let ends: Vec<_> = d.extends.iter().map(|x| Some(x.span.end)).collect();
            self.commas(p + 1, &ends, HSEP);
        }
        self.block(d.body.span, IFACE_BODY);
        self.signatures(&d.body.body);
    }

    fn import(&mut self, d: &ImportDeclaration) {
        let i = self.first(d.span);
        let e = self.past(d.span.end);
        self.put(i, IMPORT, e);
        let mut p = i + 1;
        if d.import_kind == ImportOrExportKind::Type {
            self.set(p, TYPE_ONLY);
            p += 1;
        }
        if d.phase.is_some() {
            self.set(p, MOD);
            p += 1;
        }
        if let Some(specs) = &d.specifiers {
            let mut named = Vec::new();
            for s in specs {
                match s {
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                        self.name(s.local.span, BIND);
                        p = self.first(s.span) + 1;
                        if self.k(p) == Comma {
                            self.put(p, SEP, p + 1);
                            p += 1;
                        }
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                        let x = self.first(s.span);
                        self.expect(x, Star, STAR);
                        self.expect(x + 1, KwAs, AS);
                        self.name(s.local.span, BIND);
                        p = x + 3;
                    }
                    ImportDeclarationSpecifier::ImportSpecifier(s) => named.push(s),
                }
            }
            if self.k(p) == LBrace {
                for s in &named {
                    let mut x = self.first(s.span);
                    let z = self.past(s.span.end) - 1;
                    if s.import_kind == ImportOrExportKind::Type {
                        self.set(x, TYPE_ONLY);
                        x += 1;
                    }
                    if x == z {
                        self.set(x, SHORT_BIND);
                    } else {
                        self.set(x, IMPORTED);
                        self.set(x + 1, AS);
                        self.set(x + 2, BIND);
                    }
                }
                let ends: Vec<_> = named.iter().map(|x| Some(x.span.end)).collect();
                let c = self.commas(p + 1, &ends, SEP);
                self.br(p, c, IMPORT_SPECS);
                p = c + 1;
            }
            self.expect(p, KwFrom, FROM);
        }
        self.source(&d.source, d.with_clause.as_deref());
        self.semi(d.span);
    }
    fn source(&mut self, s: &StringLiteral, w: Option<&WithClause>) {
        self.name(s.span, SOURCE);
        self.with(w);
    }
    fn with(&mut self, w: Option<&WithClause>) {
        let Some(w) = w else { return };
        let i = self.first(w.span);
        let i = i - (self.k(i) == LBrace) as usize;
        self.set(i, WITH);
        for x in &w.with_entries {
            let p = self.first(x.span);
            self.set(p, KEY);
            self.put(p + 1, PROP_COLON, p + 3);
            self.set(p + 2, LIT);
        }
        let ends: Vec<_> = w.with_entries.iter().map(|x| Some(x.span.end)).collect();
        let c = self.commas(i + 2, &ends, SEP);
        self.br(i + 1, c, ATTRS);
    }
    /// Returns the closing brace.
    fn export_specs(&mut self, mut p: usize, kind: ImportOrExportKind, specs: &[ExportSpecifier]) -> usize {
        if kind == ImportOrExportKind::Type {
            self.set(p, TYPE_ONLY);
            p += 1;
        }
        for s in specs {
            let mut x = self.first(s.span);
            let z = self.past(s.span.end) - 1;
            if s.export_kind == ImportOrExportKind::Type {
                self.set(x, TYPE_ONLY);
                x += 1;
            }
            if x == z {
                self.set(x, SHORT);
            } else {
                self.set(x, REF);
                self.set(x + 1, AS);
                self.set(x + 2, EXPORTED);
            }
        }
        let ends: Vec<_> = specs.iter().map(|x| Some(x.span.end)).collect();
        let c = self.commas(p + 1, &ends, SEP);
        self.br(p, c, EXPORT_SPECS);
        c
    }

    // ---------------------------------------------------------------- functions and classes

    fn name(&mut self, s: Span, r: u8) {
        let i = self.first(s);
        self.set(i, r);
    }

    fn function(&mut self, f: &Function, r: u8) {
        let mut i = self.first(f.span);
        let e = self.past(f.span.end);
        i = self.declare(i);
        if f.r#async {
            self.set(i, ASYNC);
            i += 1;
        }
        self.expect(i, KwFunction, r);
        self.to(i, e);
        if f.generator {
            self.expect(i + 1, Star, FN_STAR);
        }
        if let Some(id) = &f.id {
            self.name(id.span, BIND);
        }
        self.signature(f);
        if f.body.is_none() {
            self.semi(f.span);
        }
    }
    /// Type parameters, parameters, return type and body.
    fn signature(&mut self, f: &Function) {
        self.tparams(f.type_parameters.as_deref());
        self.params(&f.params, f.this_param.as_deref(), PARAMS);
        self.annot(f.return_type.as_deref());
        if let Some(b) = &f.body {
            self.fn_body(b);
        }
    }
    fn fn_body(&mut self, b: &FunctionBody) {
        self.block(b.span, FNBODY);
        self.directives(&b.directives);
        self.stmts(&b.statements);
    }
    fn params(&mut self, p: &FormalParameters, this: Option<&TSThisParameter>, r: u8) {
        self.block(p.span, r);
        let mut ends = Vec::new();
        if let Some(t) = this {
            self.name(t.this_span, TTHIS);
            self.annot(t.type_annotation.as_deref());
            ends.push(Some(t.span.end));
        }
        for x in &p.items {
            self.decorators(&x.decorators);
            let mut i = match x.decorators.last() {
                Some(d) => self.past(d.span.end),
                None => self.first(x.span),
            };
            let n = self.first(x.pattern.span());
            while i < n {
                self.set(i, MOD);
                i += 1;
            }
            self.binding(&x.pattern);
            if x.optional {
                let p = self.past(x.pattern.span().end);
                self.expect(p, Question, OPT);
            }
            self.annot(x.type_annotation.as_deref());
            if let Some(v) = &x.initializer {
                self.default(v);
            }
            ends.push(Some(x.span.end));
        }
        if let Some(x) = &p.rest {
            self.decorators(&x.decorators);
            self.rest(&x.rest);
            self.annot(x.type_annotation.as_deref());
            ends.push(Some(x.span.end));
        }
        let i = self.first(p.span) + 1;
        self.commas(i, &ends, SEP);
    }
    fn rest(&mut self, r: &BindingRestElement) {
        let i = self.first(r.span);
        self.expect(i, Ellipsis, REST);
        // Behind the pattern; an annotation follows it.
        let e = self.past(r.argument.span().end);
        self.to(i, e);
        self.binding(&r.argument);
    }
    fn default(&mut self, v: &E) {
        let (p, end) = (self.first(v.span()) - 1, self.past(v.span().end));
        self.expect(p, Eq, DEFAULT);
        self.to(p, end);
        self.expr(v);
    }

    fn binding(&mut self, b: &BindingPattern) {
        match b {
            BindingPattern::BindingIdentifier(i) => self.name(i.span, BIND),
            BindingPattern::ObjectPattern(o) => {
                self.block(o.span, OBJECT_BIND);
                let mut ends = Vec::new();
                for p in &o.properties {
                    let e = self.past(p.span.end);
                    if p.shorthand {
                        self.name(p.key.span(), SHORT_BIND);
                        if let BindingPattern::AssignmentPattern(a) = &p.value {
                            self.default(&a.right);
                        }
                    } else {
                        let c = self.key(&p.key);
                        self.expect(c, Colon, PROP_COLON);
                        self.to(c, e);
                        self.binding(&p.value);
                    }
                    ends.push(Some(p.span.end));
                }
                if let Some(r) = &o.rest {
                    self.rest(r);
                    ends.push(Some(r.span.end));
                }
                let i = self.first(o.span) + 1;
                self.commas(i, &ends, SEP);
            }
            BindingPattern::ArrayPattern(a) => {
                self.block(a.span, ARRAY_BIND);
                let mut ends = Vec::new();
                for x in &a.elements {
                    if matches!(x, ArrayPatternElement::Elision(_)) {
                        ends.push(None);
                    } else {
                        let b = x.to_binding_pattern();
                        self.binding(b);
                        ends.push(Some(b.span().end));
                    }
                }
                if let Some(r) = &a.rest {
                    self.rest(r);
                    ends.push(Some(r.span.end));
                }
                let i = self.first(a.span) + 1;
                self.commas(i, &ends, SEP);
            }
            BindingPattern::AssignmentPattern(a) => {
                self.binding(&a.left);
                self.default(&a.right);
            }
        }
    }

    fn decorators(&mut self, d: &[Decorator]) {
        for d in d {
            let (i, e) = (self.first(d.span), self.past(d.span.end));
            self.expect(i, At, DECORATOR);
            self.to(i, e);
            self.expr(&d.expression);
        }
    }

    fn class(&mut self, c: &Class, r: u8) {
        self.decorators(&c.decorators);
        let mut i = self.first(c.span);
        let e = self.past(c.span.end);
        // Decorators stand before or behind `export`, inside or outside the span.
        while self.k(i) != KwClass && i < self.t.n {
            if self.k(i) == At {
                let o = self.t.spans[i].start;
                if let Some(d) = c.decorators.iter().find(|d| d.span.start == o) {
                    i = self.past(d.span.end);
                    continue;
                }
            }
            if matches!(self.k(i), KwAbstract | KwDeclare) {
                self.set(i, MOD);
            }
            i += 1;
            if i >= self.t.n {
                self.bad("class without keyword", c.span.start as usize);
                return;
            }
        }
        self.put(i, r, e);
        if let Some(id) = &c.id {
            self.name(id.span, BIND);
        }
        self.tparams(c.type_parameters.as_deref());
        let body = self.first(c.body.span);
        if let Some(h) = &c.heritage {
            let x = self.first(h.expression.span()) - 1;
            self.expect(x, KwExtends, EXTENDS);
            self.expr(&h.expression);
            self.targs(h.type_arguments.as_deref());
            let end = h.type_arguments.as_ref().map_or(h.expression.span().end, |t| t.span.end);
            let end = self.past(end);
            self.to(x, end);
        }
        if let Some(h) = c.implements.first() {
            let x = self.first(h.span) - 1;
            self.expect(x, KwImplements, IMPLEMENTS);
            self.to(x, body);
            for h in &c.implements {
                self.type_name(&h.expression, TREF);
                self.targs(h.type_arguments.as_deref());
            }
            let ends: Vec<_> = c.implements.iter().map(|x| Some(x.span.end)).collect();
            self.commas(x + 1, &ends, HSEP);
        }
        self.block(c.body.span, CLASS_BODY);
        let mut p = body + 1;
        for m in &c.body.body {
            // Semicolons between members belong to no node.
            while p < self.first(m.span()) {
                self.expect(p, Semi, EMPTY);
                p += 1;
            }
            self.member(m);
            p = self.past(m.span().end);
        }
        while p < e - 1 {
            self.expect(p, Semi, EMPTY);
            p += 1;
        }
    }

    /// Modifiers from token `i` up to the member's name at token `n`.
    fn modifiers(&mut self, mut i: usize, n: usize) {
        while i < n {
            let r = match self.k(i) {
                KwStatic => STATIC,
                KwAsync => ASYNC,
                Star => METHOD_STAR,
                Ident if self.t.text(i) == "get" => GET,
                Ident if self.t.text(i) == "set" => SET,
                _ => MOD,
            };
            self.set(i, r);
            i += 1;
        }
    }
    /// First token of a key, brackets included.
    fn key_first(&mut self, k: &PropertyKey) -> usize {
        let i = self.first(k.span());
        i - k.is_expression() as usize
    }

    fn member(&mut self, m: &ClassElement) {
        let sp = m.span();
        match m {
            ClassElement::StaticBlock(b) => {
                let (i, e) = (self.first(sp), self.past(sp.end));
                self.put(i, STATIC, e);
                self.br(i + 1, e - 1, STATIC_BLOCK);
                self.stmts(&b.body);
            }
            ClassElement::MethodDefinition(m) => {
                self.decorators(&m.decorators);
                let i = self.member_start(&m.decorators, sp);
                let n = self.key_first(&m.key);
                self.modifiers(i, n);
                let p = self.key(&m.key);
                if m.optional {
                    self.expect(p, Question, OPT);
                }
                self.signature(&m.value);
                if m.value.body.is_none() {
                    self.semi(sp);
                }
            }
            ClassElement::PropertyDefinition(m) => {
                self.decorators(&m.decorators);
                let i = self.member_start(&m.decorators, sp);
                let n = self.key_first(&m.key);
                self.modifiers(i, n);
                let p = self.key(&m.key);
                if m.optional {
                    self.expect(p, Question, OPT);
                }
                if m.definite {
                    self.expect(p, Bang, DEFINITE);
                }
                self.annot(m.type_annotation.as_deref());
                if let Some(v) = &m.value {
                    let (p, end) = (self.first(v.span()) - 1, self.past(v.span().end));
                    self.expect(p, Eq, FIELD);
                    self.to(p, end);
                    self.expr(v);
                }
                self.semi(sp);
            }
            ClassElement::AccessorProperty(m) => {
                self.decorators(&m.decorators);
                let i = self.member_start(&m.decorators, sp);
                let n = self.key_first(&m.key);
                self.modifiers(i, n);
                let p = self.key(&m.key);
                if m.definite {
                    self.expect(p, Bang, DEFINITE);
                }
                self.annot(m.type_annotation.as_deref());
                if let Some(v) = &m.value {
                    let (p, end) = (self.first(v.span()) - 1, self.past(v.span().end));
                    self.expect(p, Eq, FIELD);
                    self.to(p, end);
                    self.expr(v);
                }
                self.semi(sp);
            }
            ClassElement::TSIndexSignature(s) => {
                self.index_signature(s);
                self.semi(sp);
            }
        }
    }
    fn member_start(&mut self, d: &[Decorator], s: Span) -> usize {
        match d.last() {
            Some(d) => self.past(d.span.end),
            None => self.first(s),
        }
    }

    /// Returns the token behind the key.
    fn key(&mut self, k: &PropertyKey) -> usize {
        match k {
            PropertyKey::StaticIdentifier(_)
            | PropertyKey::StaticStringLiteral(_)
            | PropertyKey::StaticNumericLiteral(_)
            | PropertyKey::StaticBigIntLiteral(_)
            | PropertyKey::PrivateIdentifier(_) => {
                let i = self.first(k.span());
                self.set(i, KEY);
                i + 1
            }
            k => {
                let e = k.to_expression();
                let (o, c) = (self.first(e.span()) - 1, self.past(e.span().end));
                self.br(o, c, COMPUTED);
                self.expr(e);
                c + 1
            }
        }
    }

    // ---------------------------------------------------------------- expressions

    fn args(&mut self, open: usize, a: &[Argument], r: u8) {
        let mut ends = Vec::new();
        for a in a {
            if let Argument::SpreadElement(s) = a {
                self.spread(s);
            } else {
                self.expr(a.to_expression());
            }
            ends.push(Some(a.span().end));
        }
        let c = self.commas(open + 1, &ends, SEP);
        self.br(open, c, r);
    }
    fn spread(&mut self, s: &SpreadElement) {
        let (i, e) = (self.first(s.span), self.past(s.span.end));
        self.put(i, SPREAD, e);
        self.expr(&s.argument);
    }

    fn template(&mut self, t: &TemplateLiteral, tagged: bool) {
        let i = self.first(t.span);
        let e = self.past(t.span.end) - 1;
        if t.expressions.is_empty() {
            self.set(i, if tagged { TAGGED } else { LIT });
            return;
        }
        self.put(i, if tagged { TAG_HEAD } else { TPL_HEAD }, e);
        self.put(e, TPL_TAIL, i);
        let mut part = None;
        for x in &t.expressions {
            self.expr(x);
            let p = self.past(x.span().end);
            if let Some(part) = part {
                self.to(part, p);
            }
            if p != e {
                self.set(p, TPL_MID);
            }
            part = Some(p);
        }
    }

    fn arrow(&mut self, f: &ArrowFunctionExpression) {
        let mut i = self.first(f.span);
        let e = self.past(f.span.end);
        if f.r#async {
            self.set(i, ASYNC);
            i += 1;
        }
        self.tparams(f.type_parameters.as_deref());
        if let Some(t) = &f.type_parameters {
            i = self.past(t.span.end);
        }
        if self.k(i) == LParen {
            self.params(&f.params, None, ARROW_PARAMS);
        } else {
            self.set(i, BIND);
        }
        self.annot(f.return_type.as_deref());
        let b = match &f.body {
            ArrowFunctionBody::FunctionBody(b) => {
                self.fn_body(b);
                self.first(b.span)
            }
            x => {
                let x = x.to_expression();
                self.expr(x);
                self.first(x.span())
            }
        };
        self.expect(b - 1, Arrow, ARROW);
        self.to(b - 1, e);
    }

    fn expr(&mut self, x: &E) {
        let sp = x.span();
        let i = self.first(sp);
        let e = self.past(sp.end);
        match x {
            E::BooleanLiteral(_) | E::NullLiteral(_) | E::NumericLiteral(_) | E::BigIntLiteral(_) | E::RegExpLiteral(_) | E::StringLiteral(_) => {
                self.set(i, LIT);
            }
            E::TemplateLiteral(t) => self.template(t, false),
            E::Identifier(_) => self.set(i, REF),
            E::Super(_) => self.set(i, SUPER),
            E::ThisExpression(_) => self.set(i, THIS),
            E::ArrayExpression(a) => {
                let mut ends = Vec::new();
                for x in &a.elements {
                    match x {
                        ArrayExpressionElement::Elision(_) => ends.push(None),
                        ArrayExpressionElement::SpreadElement(s) => {
                            self.spread(s);
                            ends.push(Some(s.span.end));
                        }
                        x => {
                            self.expr(x.to_expression());
                            ends.push(Some(x.span().end));
                        }
                    }
                }
                self.commas(i + 1, &ends, SEP);
                self.br(i, e - 1, ARRAY);
            }
            E::ArrowFunctionExpression(f) => self.arrow(f),
            E::AssignmentExpression(a) => {
                let p = self.target(&a.left, i);
                self.put(p, ASSIGN, e);
                self.expr(&a.right);
            }
            E::AwaitExpression(a) => {
                self.put(i, AWAIT, e);
                self.expr(&a.argument);
            }
            E::BinaryExpression(b) => {
                self.expr(&b.left);
                let p = self.past(b.left.span().end);
                let end = self.past(b.right.span().end);
                self.put(p, BIN, end);
                self.expr(&b.right);
            }
            E::LogicalExpression(b) => {
                self.expr(&b.left);
                let p = self.past(b.left.span().end);
                let end = self.past(b.right.span().end);
                self.put(p, BIN, end);
                self.expr(&b.right);
            }
            E::PrivateInExpression(b) => {
                self.name(b.left.span, NAME);
                self.put(i + 1, BIN, e);
                self.expr(&b.right);
            }
            E::CallExpression(c) => {
                self.expr(&c.callee);
                let mut p = self.past(c.callee.span().end);
                if c.optional {
                    self.expect(p, OptionalChain, QDOT);
                    p += 1;
                }
                if let Some(t) = &c.type_arguments {
                    self.targs(Some(t));
                    p = self.past(t.span.end);
                }
                self.args(p, &c.arguments, CALL);
            }
            E::ChainExpression(c) => match &c.expression {
                ChainElement::CallExpression(c) => {
                    self.expr(&c.callee);
                    let mut p = self.past(c.callee.span().end);
                    if c.optional {
                        self.expect(p, OptionalChain, QDOT);
                        p += 1;
                    }
                    if let Some(t) = &c.type_arguments {
                        self.targs(Some(t));
                        p = self.past(t.span.end);
                    }
                    self.args(p, &c.arguments, CALL);
                }
                ChainElement::TSNonNullExpression(n) => {
                    self.expr(&n.expression);
                    let p = self.past(n.expression.span().end);
                    self.expect(p, Bang, NONNULL);
                }
                m => self.memberx(m.to_member_expression()),
            },
            E::ClassExpression(c) => self.class(c, CLASS_EXPR),
            E::ConditionalExpression(c) => {
                self.expr(&c.test);
                let q = self.past(c.test.span().end);
                let d = self.past(c.consequent.span().end);
                self.expect(q, Question, COND_Q);
                self.to(q, d);
                self.expect(d, Colon, COND_C);
                self.to(d, e);
                self.expr(&c.consequent);
                self.expr(&c.alternate);
            }
            E::FunctionExpression(f) => self.function(f, FN_EXPR),
            E::ImportExpression(c) => {
                self.set(i, IMPORT_CALL);
                if c.phase.is_some() {
                    self.set(i + 1, DOT);
                    self.set(i + 2, NAME);
                }
                let o = i + 1 + 2 * c.phase.is_some() as usize;
                self.expr(&c.source);
                let mut ends = vec![Some(c.source.span().end)];
                if let Some(x) = &c.options {
                    self.expr(x);
                    ends.push(Some(x.span().end));
                }
                self.commas(o + 1, &ends, SEP);
                self.br(o, e - 1, CALL);
            }
            E::NewExpression(n) => {
                self.put(i, NEW, e);
                self.expr(&n.callee);
                self.targs(n.type_arguments.as_deref());
                let p = match &n.type_arguments {
                    Some(t) => self.past(t.span.end),
                    None => self.past(n.callee.span().end),
                };
                if p < e {
                    self.args(p, &n.arguments, NEWARGS);
                }
            }
            E::ObjectExpression(o) => {
                self.object(o);
            }
            E::ParenthesizedExpression(p) => {
                self.br(i, e - 1, GROUP);
                self.expr(&p.expression);
            }
            E::SequenceExpression(s) => {
                for x in &s.expressions {
                    self.expr(x);
                }
                let ends: Vec<_> = s.expressions.iter().map(|x| Some(x.span().end)).collect();
                // The last one is followed by whatever ends the sequence, so no comma is taken there.
                let mut prev = None;
                for (n, end) in ends.iter().enumerate() {
                    let p = self.past(end.unwrap());
                    if let Some(c) = prev {
                        self.to(c, p);
                    }
                    if n + 1 < ends.len() {
                        self.expect(p, Comma, SEQ);
                        prev = Some(p);
                    }
                }
            }
            E::TaggedTemplateExpression(t) => {
                self.expr(&t.tag);
                self.targs(t.type_arguments.as_deref());
                self.template(&t.quasi, true);
            }
            E::UnaryExpression(u) => {
                self.put(i, UNARY, e);
                self.expr(&u.argument);
            }
            E::UpdateExpression(u) => {
                self.simple_target(&u.argument, i + u.prefix as usize);
                if u.prefix {
                    self.put(i, PREFIX, e);
                } else {
                    self.set(e - 1, POSTFIX);
                }
            }
            E::YieldExpression(y) => {
                self.put(i, YIELD, e);
                if y.delegate {
                    self.expect(i + 1, Star, YIELD_STAR);
                }
                if let Some(a) = &y.argument {
                    self.expr(a);
                }
            }
            E::ImportMeta(_) | E::NewTarget(_) => {
                self.set(i, META);
                self.set(i + 1, DOT);
                self.set(i + 2, NAME);
            }
            E::JSXElement(x) => self.jsx(x),
            E::JSXFragment(x) => self.jsx_fragment(x),
            E::TSAsExpression(a) => {
                self.expr(&a.expression);
                let p = self.past(a.expression.span().end);
                self.expect(p, KwAs, TAS);
                self.to(p, e);
                self.ty(&a.type_annotation);
            }
            E::TSSatisfiesExpression(a) => {
                self.expr(&a.expression);
                let p = self.past(a.expression.span().end);
                self.expect(p, KwSatisfies, TAS);
                self.to(p, e);
                self.ty(&a.type_annotation);
            }
            E::TSTypeAssertion(a) => {
                let c = self.past(a.type_annotation.span().end);
                self.br(i, c, TASSERT);
                self.ty(&a.type_annotation);
                self.expr(&a.expression);
            }
            E::TSNonNullExpression(n) => {
                self.expr(&n.expression);
                let p = self.past(n.expression.span().end);
                self.expect(p, Bang, NONNULL);
            }
            E::TSInstantiationExpression(n) => {
                self.expr(&n.expression);
                self.targs(Some(&n.type_arguments));
            }
            E::V8IntrinsicExpression(_) => self.bad("v8 intrinsic", sp.start as usize),
            m => self.memberx(m.to_member_expression()),
        }
    }

    fn object(&mut self, o: &ObjectExpression) {
        self.block(o.span, OBJECT);
        let mut ends = Vec::new();
        for p in &o.properties {
            match p {
                ObjectPropertyKind::ObjectProperty(p) => {
                    if p.shorthand {
                        self.name(p.key.span(), SHORT);
                    } else {
                        let c = self.key(&p.key);
                        let e = self.past(p.value.span().end);
                        self.expect(c, Colon, PROP_COLON);
                        self.to(c, e);
                        self.expr(&p.value);
                    }
                }
                ObjectPropertyKind::MethodProperty(p) => {
                    let i = self.first(p.span);
                    let n = self.key_first(&p.key);
                    self.modifiers(i, n);
                    self.key(&p.key);
                    self.signature(&p.value);
                }
                ObjectPropertyKind::SpreadProperty(s) => self.spread(s),
            }
            ends.push(Some(p.span().end));
        }
        let i = self.first(o.span) + 1;
        self.commas(i, &ends, SEP);
    }

    fn memberx(&mut self, m: &MemberExpression) {
        match m {
            MemberExpression::ComputedMemberExpression(m) => {
                self.expr(&m.object);
                let mut p = self.past(m.object.span().end);
                if m.optional {
                    self.expect(p, OptionalChain, QDOT);
                    p += 1;
                }
                let c = self.past(m.expression.span().end);
                self.br(p, c, INDEX);
                self.expr(&m.expression);
            }
            MemberExpression::StaticMemberExpression(m) => {
                self.expr(&m.object);
                let p = self.past(m.object.span().end);
                self.set(p, if m.optional { QDOT } else { DOT });
                self.name(m.property.span, NAME);
            }
            MemberExpression::PrivateFieldExpression(m) => {
                self.expr(&m.object);
                let p = self.past(m.object.span().end);
                self.set(p, if m.optional { QDOT } else { DOT });
                self.name(m.field.span, NAME);
            }
        }
    }

    fn simple_target(&mut self, t: &SimpleAssignmentTarget, from: usize) -> usize {
        match t {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(i) => self.name(i.span, REF),
            SimpleAssignmentTarget::TSAsExpression(a) => {
                self.expr(&a.expression);
                let (p, e) = (self.past(a.expression.span().end), self.past(a.span.end));
                self.put(p, TAS, e);
                self.ty(&a.type_annotation);
            }
            SimpleAssignmentTarget::TSSatisfiesExpression(a) => {
                self.expr(&a.expression);
                let (p, e) = (self.past(a.expression.span().end), self.past(a.span.end));
                self.put(p, TAS, e);
                self.ty(&a.type_annotation);
            }
            SimpleAssignmentTarget::TSNonNullExpression(n) => {
                self.expr(&n.expression);
                let p = self.past(n.expression.span().end);
                self.expect(p, Bang, NONNULL);
            }
            SimpleAssignmentTarget::TSTypeAssertion(a) => {
                let (i, c) = (self.first(a.span), self.past(a.type_annotation.span().end));
                self.br(i, c, TASSERT);
                self.ty(&a.type_annotation);
                self.expr(&a.expression);
            }
            m => self.memberx(m.to_member_expression()),
        }
        self.target_parens(t.span(), from)
    }
    /// Parentheses around assignment targets are not in the AST; the target starts at token `from`. Returns the token behind it.
    fn target_parens(&mut self, s: Span, from: usize) -> usize {
        let (mut i, mut e) = (self.first(s), self.past(s.end));
        while i > from && self.k(i - 1) == LParen && self.k(e) == RParen {
            i -= 1;
            self.br(i, e, GROUP);
            e += 1;
        }
        e
    }

    /// Separators of a pattern whose elements end in front of the tokens `ends`.
    fn pattern_commas(&mut self, mut p: usize, ends: &[Option<usize>]) {
        let mut sep = None;
        for e in ends {
            if let Some(e) = e {
                p = *e;
            }
            if let Some(s) = sep {
                self.to(s, p);
            }
            if self.k(p) == Comma {
                self.set(p, SEP);
                sep = Some(p);
                p += 1;
            } else {
                sep = None;
            }
        }
        if let Some(s) = sep {
            self.to(s, p);
        }
    }

    /// `from`: the first token, parentheses included. Returns the token behind the target.
    fn target(&mut self, t: &AssignmentTarget, from: usize) -> usize {
        match t {
            AssignmentTarget::ArrayAssignmentTarget(a) => {
                self.block(a.span, ARRAY_TGT);
                let mut ends = Vec::new();
                let start = self.first(a.span) + 1;
                let mut p = start;
                for x in &a.elements {
                    if matches!(x, ArrayAssignmentTargetElement::Elision(_)) {
                        ends.push(None);
                    } else {
                        p = self.maybe_default(x.to_assignment_target_maybe_default(), p);
                        ends.push(Some(p));
                    }
                    p += 1;
                }
                if let Some(r) = &a.rest {
                    let e = self.target_rest(r);
                    ends.push(Some(e));
                }
                self.pattern_commas(start, &ends);
                self.past(a.span.end)
            }
            AssignmentTarget::ObjectAssignmentTarget(o) => {
                self.block(o.span, OBJECT_TGT);
                let mut ends = Vec::new();
                for p in &o.properties {
                    match p {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(p) => {
                            self.name(p.binding.span, SHORT);
                            let mut e = self.past(p.binding.span.end);
                            if let Some(v) = &p.init {
                                self.default(v);
                                e = self.past(v.span().end);
                            }
                            ends.push(Some(e));
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                            let c = self.key(&p.name);
                            let e = self.maybe_default(&p.binding, c + 1);
                            self.expect(c, Colon, PROP_COLON);
                            self.to(c, e);
                            ends.push(Some(e));
                        }
                    }
                }
                if let Some(r) = &o.rest {
                    let e = self.target_rest(r);
                    ends.push(Some(e));
                }
                let i = self.first(o.span) + 1;
                self.pattern_commas(i, &ends);
                self.past(o.span.end)
            }
            t => self.simple_target(t.to_simple_assignment_target(), from),
        }
    }
    fn target_rest(&mut self, r: &AssignmentTargetRest) -> usize {
        let i = self.first(r.span);
        let e = self.target(&r.target, i + 1);
        self.put(i, REST, e);
        e
    }
    fn maybe_default(&mut self, t: &AssignmentTargetMaybeDefault, from: usize) -> usize {
        match t {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(d) => {
                self.target(&d.binding, from);
                self.default(&d.init);
                self.past(d.init.span().end)
            }
            t => self.target(t.to_assignment_target(), from),
        }
    }

    // ---------------------------------------------------------------- types

    /// First token of a type, a leading `|` or `&` included.
    fn type_first(&mut self, t: &TSType) -> usize {
        self.first(t.span())
    }

    /// `: T`
    fn annot(&mut self, a: Option<&TSTypeAnnotation>) {
        let Some(a) = a else { return };
        let (p, e) = (self.type_first(&a.type_annotation) - 1, self.past(a.type_annotation.span().end));
        self.expect(p, Colon, ANNOT);
        self.to(p, e);
        self.ty(&a.type_annotation);
    }

    fn targs(&mut self, a: Option<&TSTypeParameterInstantiation>) {
        let Some(a) = a else { return };
        self.block(a.span, TARGS);
        for x in &a.params {
            self.ty(x);
        }
        let ends: Vec<_> = a.params.iter().map(|x| Some(x.span().end)).collect();
        let i = self.first(a.span) + 1;
        self.commas(i, &ends, SEP);
    }

    fn tparam(&mut self, x: &TSTypeParameter) {
        let mut i = self.first(x.span);
        let n = self.first(x.name.span);
        while i < n {
            self.set(i, MOD);
            i += 1;
        }
        self.set(n, BIND);
        if let Some(c) = &x.constraint {
            let (p, e) = (self.type_first(c) - 1, self.past(c.span().end));
            self.expect(p, KwExtends, TCONSTRAINT);
            self.to(p, e);
            self.ty(c);
        }
        if let Some(c) = &x.default {
            let (p, e) = (self.type_first(c) - 1, self.past(c.span().end));
            self.expect(p, Eq, TDEFAULT);
            self.to(p, e);
            self.ty(c);
        }
    }
    fn tparams(&mut self, a: Option<&TSTypeParameterDeclaration>) {
        let Some(a) = a else { return };
        self.block(a.span, TPARAMS);
        for x in &a.params {
            self.tparam(x);
        }
        let ends: Vec<_> = a.params.iter().map(|x| Some(x.span.end)).collect();
        let i = self.first(a.span) + 1;
        self.commas(i, &ends, SEP);
    }

    fn type_name(&mut self, n: &TSTypeName, r: u8) {
        match n {
            TSTypeName::IdentifierReference(i) => self.name(i.span, r),
            TSTypeName::QualifiedName(q) => self.qualified(q, r),
            TSTypeName::ThisExpression(t) => self.name(t.span, THIS),
        }
    }
    fn qualified(&mut self, q: &TSQualifiedName, r: u8) {
        self.type_name(&q.left, r);
        let i = self.first(q.right.span);
        self.expect(i - 1, Dot, DOT);
        self.set(i, NAME);
    }

    fn index_signature(&mut self, s: &TSIndexSignature) {
        let i = self.first(s.span);
        let n = self.first(s.parameter.span);
        self.modifiers(i, n - 1);
        self.set(n, BIND);
        self.annot(Some(&s.parameter.type_annotation));
        let c = self.past(s.parameter.span.end);
        self.br(n - 1, c, INDEXSIG);
        self.annot(Some(&s.type_annotation));
    }

    fn signatures(&mut self, m: &[TSSignature]) {
        for m in m {
            let sp = m.span();
            let i = self.first(sp);
            match m {
                TSSignature::TSIndexSignature(s) => self.index_signature(s),
                TSSignature::TSPropertySignature(p) => {
                    let n = self.key_first(&p.key);
                    self.modifiers(i, n);
                    let c = self.key(&p.key);
                    if p.optional {
                        self.expect(c, Question, OPT);
                    }
                    self.annot(p.type_annotation.as_deref());
                }
                TSSignature::TSCallSignatureDeclaration(c) => {
                    self.tparams(c.type_parameters.as_deref());
                    self.params(&c.params, c.this_param.as_deref(), PARAMS);
                    self.annot(c.return_type.as_deref());
                }
                TSSignature::TSConstructSignatureDeclaration(c) => {
                    self.expect(i, KwNew, TNEW);
                    self.tparams(c.type_parameters.as_deref());
                    self.params(&c.params, None, PARAMS);
                    self.annot(c.return_type.as_deref());
                }
                TSSignature::TSMethodSignature(m) => {
                    let n = self.key_first(&m.key);
                    self.modifiers(i, n);
                    let c = self.key(&m.key);
                    if m.optional {
                        self.expect(c, Question, OPT);
                    }
                    self.tparams(m.type_parameters.as_deref());
                    self.params(&m.params, m.this_param.as_deref(), PARAMS);
                    self.annot(m.return_type.as_deref());
                }
            }
            // The separator may be inside the span or behind it.
            let p = self.past(sp.end);
            for q in [p - 1, p] {
                if self.member_end(q) {
                    break;
                }
            }
        }
    }

    fn list(&mut self, i: usize, types: &[TSType], op: u8, role: u8) {
        if self.k(i) == op {
            self.set(i, TLEAD);
        }
        let mut prev = None;
        for (n, t) in types.iter().enumerate() {
            self.ty(t);
            let p = self.past(t.span().end);
            if let Some(o) = prev {
                self.to(o, p);
            }
            if n + 1 < types.len() {
                self.expect(p, op, role);
                prev = Some(p);
            }
        }
    }

    fn ty(&mut self, x: &TSType) {
        let sp = x.span();
        let i = self.first(sp);
        let e = self.past(sp.end);
        match x {
            TSType::TSAnyKeyword(_)
            | TSType::TSBigIntKeyword(_)
            | TSType::TSBooleanKeyword(_)
            | TSType::TSIntrinsicKeyword(_)
            | TSType::TSNeverKeyword(_)
            | TSType::TSNumberKeyword(_)
            | TSType::TSObjectKeyword(_)
            | TSType::TSStringKeyword(_)
            | TSType::TSSymbolKeyword(_)
            | TSType::TSUndefinedKeyword(_)
            | TSType::TSUnknownKeyword(_)
            | TSType::TSVoidKeyword(_) => self.set(i, TREF),
            TSType::TSNullKeyword(_) => self.set(i, LIT),
            TSType::TSThisType(_) => self.set(i, THIS),
            TSType::TSArrayType(a) => {
                self.ty(&a.element_type);
                self.br(e - 2, e - 1, TINDEX);
            }
            TSType::TSConditionalType(c) => {
                self.ty(&c.check_type);
                self.ty(&c.extends_type);
                self.ty(&c.true_type);
                self.ty(&c.false_type);
                let x = self.past(c.check_type.span().end);
                let q = self.past(c.extends_type.span().end);
                let d = self.past(c.true_type.span().end);
                self.expect(x, KwExtends, TEXTENDS);
                self.to(x, q);
                self.expect(q, Question, TCOND_Q);
                self.to(q, d);
                self.expect(d, Colon, TCOND_C);
                self.to(d, e);
            }
            TSType::TSConstructorType(f) => {
                let mut i = i;
                if f.r#abstract {
                    self.set(i, MOD);
                    i += 1;
                }
                self.expect(i, KwNew, TNEW);
                self.tparams(f.type_parameters.as_deref());
                self.params(&f.params, None, TFNPARAMS);
                self.tarrow(&f.return_type);
            }
            TSType::TSFunctionType(f) => {
                self.tparams(f.type_parameters.as_deref());
                self.params(&f.params, f.this_param.as_deref(), TFNPARAMS);
                self.tarrow(&f.return_type);
            }
            TSType::TSImportType(t) => self.import_type(t),
            TSType::TSIndexedAccessType(t) => {
                self.ty(&t.object_type);
                self.ty(&t.index_type);
                let o = self.past(t.object_type.span().end);
                self.br(o, e - 1, TINDEX);
            }
            TSType::TSInferType(t) => {
                self.set(i, TINFER);
                self.tparam(&t.type_parameter);
                if let Some(c) = &t.type_parameter.constraint {
                    let p = self.type_first(c) - 1;
                    self.role[p] = TBOUND;
                }
            }
            TSType::TSIntersectionType(t) => self.list(i, &t.types, Amp, TINTER),
            TSType::TSUnionType(t) => self.list(i, &t.types, Pipe, TUNION),
            TSType::TSLiteralType(l) => match &l.literal {
                TSLiteral::TemplateLiteral(t) => self.template(t, false),
                TSLiteral::UnaryExpression(u) => {
                    self.put(i, UNARY, e);
                    self.expr(&u.argument);
                }
                _ => self.set(i, LIT),
            },
            TSType::TSMappedType(m) => {
                self.br(i, e - 1, TOBJECT);
                let n = self.first(m.key.span);
                self.modifiers(i + 1, n - 1);
                self.set(n, BIND);
                let c = self.past(m.constraint.span().end);
                self.expect(n + 1, KwIn, MAP_IN);
                self.to(n + 1, c);
                self.ty(&m.constraint);
                let mut c = c;
                if let Some(t) = &m.name_type {
                    let end = self.past(t.span().end);
                    self.expect(c, KwAs, MAP_AS);
                    self.to(c, end);
                    self.ty(t);
                    c = end;
                }
                self.br(n - 1, c, MAPKEY);
                let mut p = c + 1;
                if matches!(self.k(p), Plus | Minus) {
                    self.set(p, MOD);
                    p += 1;
                }
                if self.k(p) == Question {
                    self.set(p, OPT);
                }
                if let Some(t) = &m.type_annotation {
                    let (p, end) = (self.type_first(t) - 1, self.past(t.span().end));
                    self.expect(p, Colon, ANNOT);
                    self.to(p, end);
                    self.ty(t);
                }
                self.member_end(e - 2);
            }
            TSType::TSNamedTupleMember(m) => self.named_member(m),
            TSType::TSTemplateLiteralType(t) => {
                self.put(i, TPL_HEAD, e - 1);
                self.put(e - 1, TPL_TAIL, i);
                let mut part = None;
                for x in &t.types {
                    self.ty(x);
                    let p = self.past(x.span().end);
                    if let Some(part) = part {
                        self.to(part, p);
                    }
                    if p != e - 1 {
                        self.set(p, TPL_MID);
                    }
                    part = Some(p);
                }
            }
            TSType::TSTupleType(t) => {
                self.br(i, e - 1, TTUPLE);
                let mut ends = Vec::new();
                for x in &t.element_types {
                    self.tuple_element(x);
                    ends.push(Some(x.span().end));
                }
                self.commas(i + 1, &ends, SEP);
            }
            TSType::TSTypeLiteral(t) => {
                self.br(i, e - 1, TOBJECT);
                self.signatures(&t.members);
            }
            TSType::TSTypeOperatorType(t) => {
                self.put(i, TOP, e);
                self.ty(&t.type_annotation);
            }
            TSType::TSTypePredicate(p) => {
                if p.asserts {
                    self.set(i, TASSERTS);
                }
                let n = i + p.asserts as usize;
                match &p.parameter_name {
                    TSTypePredicateName::Identifier(_) => self.set(n, REF),
                    TSTypePredicateName::This(_) => self.set(n, THIS),
                }
                if let Some(t) = &p.type_annotation {
                    let q = self.type_first(&t.type_annotation) - 1;
                    self.expect(q, KwIs, TIS);
                    self.to(q, e);
                    self.ty(&t.type_annotation);
                }
            }
            TSType::TSTypeQuery(q) => {
                self.set(i, TQUERY);
                match &q.expr_name {
                    TSTypeQueryExprName::TSImportType(t) => self.import_type(t),
                    n => self.type_name(n.to_ts_type_name(), REF),
                }
                self.targs(q.type_arguments.as_deref());
            }
            TSType::TSTypeReference(r) => {
                self.type_name(&r.type_name, TREF);
                self.targs(r.type_arguments.as_deref());
            }
            TSType::TSParenthesizedType(p) => {
                self.br(i, e - 1, TGROUP);
                self.ty(&p.type_annotation);
            }
            TSType::JSDocNullableType(_) | TSType::JSDocNonNullableType(_) | TSType::JSDocUnknownType(_) => self.bad("jsdoc type", sp.start as usize),
        }
    }

    fn tarrow(&mut self, r: &TSTypeAnnotation) {
        let (p, e) = (self.type_first(&r.type_annotation) - 1, self.past(r.type_annotation.span().end));
        self.expect(p, Arrow, TARROW);
        self.to(p, e);
        self.ty(&r.type_annotation);
    }

    fn named_member(&mut self, m: &TSNamedTupleMember) {
        self.name(m.label.span, KEY);
        let mut p = self.first(m.label.span) + 1;
        if m.optional {
            self.expect(p, Question, OPT);
            p += 1;
        }
        let e = self.past(m.element_type.span().end);
        self.expect(p, Colon, ANNOT);
        self.to(p, e);
        self.tuple_element(&m.element_type);
    }

    fn tuple_element(&mut self, x: &TSTupleElement) {
        match x {
            TSTupleElement::TSOptionalType(o) => {
                self.ty(&o.type_annotation);
                let p = self.past(o.type_annotation.span().end);
                self.expect(p, Question, OPT);
            }
            TSTupleElement::TSRestType(r) => {
                let (i, e) = (self.first(r.span), self.past(r.span.end));
                self.expect(i, Ellipsis, REST);
                self.to(i, e);
                self.ty(&r.type_annotation);
            }
            t => self.ty(t.to_ts_type()),
        }
    }

    fn import_type(&mut self, t: &TSImportType) {
        let i = self.first(t.span);
        self.expect(i, KwImport, TIMPORT);
        self.set(i + 2, LIT);
        let mut ends = vec![Some(t.source.span.end)];
        if let Some(o) = &t.options {
            self.object(o);
            ends.push(Some(o.span.end));
        }
        let c = self.commas(i + 2, &ends, SEP);
        self.br(i + 1, c, CALL);
        fn quals(x: &mut X, q: &TSImportTypeQualifier) {
            let s = match q {
                TSImportTypeQualifier::Identifier(i) => i.span,
                TSImportTypeQualifier::QualifiedName(q) => {
                    quals(x, &q.left);
                    q.right.span
                }
            };
            let i = x.first(s);
            x.expect(i - 1, Dot, DOT);
            x.set(i, NAME);
        }
        if let Some(q) = &t.qualifier {
            quals(self, q);
        }
        self.targs(t.type_arguments.as_deref());
    }

    // ---------------------------------------------------------------- JSX

    fn jsx_name(&mut self, n: &JSXElementName) {
        match n {
            JSXElementName::Identifier(i) => self.name(i.span, JSX_NAME),
            JSXElementName::IdentifierReference(i) => self.name(i.span, JSX_NAME),
            JSXElementName::ThisExpression(i) => self.name(i.span, JSX_NAME),
            JSXElementName::NamespacedName(n) => {
                self.name(n.namespace.span, JSX_NAME);
                let i = self.first(n.name.span);
                self.expect(i - 1, Colon, JSX_COLON);
                self.set(i, NAME);
            }
            JSXElementName::MemberExpression(m) => self.jsx_member(m),
        }
    }
    fn jsx_member(&mut self, m: &JSXMemberExpression) {
        match &m.object {
            JSXMemberExpressionObject::IdentifierReference(i) => self.name(i.span, JSX_NAME),
            JSXMemberExpressionObject::ThisExpression(i) => self.name(i.span, JSX_NAME),
            JSXMemberExpressionObject::MemberExpression(m) => self.jsx_member(m),
        }
        let i = self.first(m.property.span);
        self.expect(i - 1, Dot, DOT);
        self.set(i, NAME);
    }
    fn jsx(&mut self, x: &JSXElement) {
        let (i, e) = (self.first(x.span), self.past(x.span.end));
        self.expect(i, JsxLt, JSX_ELEM);
        self.to(i, e - 1);
        self.expect(e - 1, JsxTagEnd, CLOSE);
        self.to(e - 1, i);
        let o = &x.opening_element;
        self.jsx_name(&o.name);
        self.targs(o.type_arguments.as_deref());
        for a in &o.attributes {
            match a {
                JSXAttributeItem::Attribute(a) => {
                    match &a.name {
                        JSXAttributeName::Identifier(i) => self.name(i.span, JSX_ATTR),
                        JSXAttributeName::NamespacedName(n) => {
                            self.name(n.namespace.span, JSX_ATTR);
                            let i = self.first(n.name.span);
                            self.expect(i - 1, Colon, JSX_COLON);
                            self.set(i, NAME);
                        }
                    }
                    if let Some(v) = &a.value {
                        let s = v.span();
                        let p = self.first(s);
                        self.expect(p - 1, Eq, JSX_EQ);
                        match v {
                            JSXAttributeValue::StringLiteral(_) => self.set(p, LIT),
                            JSXAttributeValue::ExpressionContainer(c) => self.jsx_container(c),
                            JSXAttributeValue::Element(x) => self.jsx(x),
                            JSXAttributeValue::Fragment(x) => self.jsx_fragment(x),
                        }
                    }
                }
                JSXAttributeItem::SpreadAttribute(s) => {
                    let (o, c) = (self.first(s.span), self.past(s.span.end) - 1);
                    self.br(o, c, JSX_EXPR);
                    self.put(o + 1, SPREAD, c);
                    self.expr(&s.argument);
                }
            }
        }
        let end = self.past(o.span.end) - 1;
        if let Some(c) = &x.closing_element {
            self.expect(end, Gt, JSX_GT);
            self.jsx_children(&x.children);
            let l = self.first(c.span);
            self.expect(l, JsxLt, JSX_CLOSE_LT);
            self.expect(l + 1, Slash, JSX_SLASH);
            self.jsx_name(&c.name);
        } else {
            self.expect(end - 1, Slash, JSX_SLASH);
        }
    }
    fn jsx_fragment(&mut self, x: &JSXFragment) {
        let (i, e) = (self.first(x.span), self.past(x.span.end));
        self.expect(i, JsxLt, JSX_ELEM);
        self.to(i, e - 1);
        self.expect(i + 1, Gt, JSX_GT);
        self.expect(e - 1, JsxTagEnd, CLOSE);
        self.to(e - 1, i);
        self.jsx_children(&x.children);
        let l = self.first(x.closing_fragment.span);
        self.expect(l, JsxLt, JSX_CLOSE_LT);
        self.expect(l + 1, Slash, JSX_SLASH);
    }
    fn jsx_container(&mut self, c: &JSXExpressionContainer) {
        self.block(c.span, JSX_EXPR);
        if !matches!(c.expression, JSXExpression::EmptyExpression(_)) {
            self.expr(c.expression.to_expression());
        }
    }
    fn jsx_children(&mut self, c: &[JSXChild]) {
        for c in c {
            match c {
                JSXChild::Text(t) => self.name(t.span, JSX_TEXT),
                JSXChild::Element(x) => self.jsx(x),
                JSXChild::Fragment(x) => self.jsx_fragment(x),
                JSXChild::ExpressionContainer(c) => self.jsx_container(c),
                JSXChild::Spread(s) => {
                    let (o, c) = (self.first(s.span), self.past(s.span.end) - 1);
                    self.br(o, c, JSX_EXPR);
                    self.put(o + 1, SPREAD, c);
                    self.expr(&s.expression);
                }
            }
        }
    }
}
