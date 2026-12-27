//! Printing with minimal whitespace from both formats, byte for byte the same.
//!
//! Tokens keep their spelling. Comments, line breaks, trailing commas and a `;` in front of `}` or at
//! the end go; where a line break ended a statement, a `;` is written. Two tokens get a space between
//! them only if they would otherwise read as something else.
use crate::kinds as k;
use crate::roles::*;
use super::view::Ast;
use oxc_ast::ast::*;
use oxc_span::GetSpan;

// What a token starts or ends with, as far as it matters to its neighbour.
const WORD: u8 = 1;
const PLUS: u8 = 2;
const MINUS: u8 = 4;
const SLASH: u8 = 8;
/// A number in front of a `.`.
const NUMBER: u8 = 16;
/// `a<!--b` starts a comment.
const LESS: u8 = 32;

static START: [u8; 256] = {
    let mut t = words();
    t[k::RegExp as usize] = SLASH;
    t[k::Dot as usize] = NUMBER;
    t[k::Bang as usize] = LESS;
    t[k::Plus as usize] = PLUS;
    t[k::PlusPlus as usize] = PLUS;
    t[k::Minus as usize] = MINUS;
    t[k::MinusMinus as usize] = MINUS;
    t
};
static END: [u8; 256] = {
    let mut t = words();
    let numbers = [k::Number, k::Decimal, k::Float, k::Binary, k::Octal, k::Hex, k::BigInt];
    let mut i = 0;
    while i < numbers.len() {
        t[numbers[i] as usize] |= NUMBER;
        i += 1;
    }
    t[k::PrivateIdent as usize] = WORD;
    t[k::PrivateIdentEscaped as usize] = WORD;
    t[k::RegExp as usize] = WORD;
    t[k::Slash as usize] = SLASH;
    t[k::Lt as usize] = LESS;
    t[k::Plus as usize] = PLUS;
    t[k::PlusPlus as usize] = PLUS;
    t[k::Minus as usize] = MINUS;
    t[k::MinusMinus as usize] = MINUS;
    t
};
const fn words() -> [u8; 256] {
    let mut t = [0; 256];
    let list = [k::Ident, k::IdentEscaped, k::Number, k::Decimal, k::Float, k::Binary, k::Octal, k::Hex, k::BigInt];
    let mut i = 0;
    while i < list.len() {
        t[list[i] as usize] = WORD;
        i += 1;
    }
    let mut i = k::KwBreak;
    while i <= k::KwUsing {
        t[i as usize] = WORD;
        i += 1;
    }
    t
}

#[derive(Default)]
pub struct Printer {
    out: Vec<u8>,
    at: usize,
    end: u8,
    semi: bool,
}
impl Printer {
    fn begin(&mut self, room: usize) {
        // Every token writes 32 bytes at once and may be preceded by a space and a `;`.
        if self.out.len() < room + 64 {
            self.out.resize(room + 64, 0);
        }
        self.at = 0;
        self.end = 0;
        self.semi = false;
    }
    pub fn text(&self) -> &[u8] {
        &self.out[..self.at]
    }
    /// # Safety
    /// 32 bytes are readable at `p` or `len` is their exact number and `short` is false; the buffer
    /// has room for the whole output.
    #[inline(always)]
    unsafe fn put(&mut self, p: *const u8, len: usize, start: u8, end: u8) {
        debug_assert!(self.at + len + 33 <= self.out.len());
        unsafe {
            let d = self.out.as_mut_ptr().add(self.at);
            *d = b' ';
            let space = (self.end & start != 0) as usize;
            let d = d.add(space);
            if len <= 32 {
                d.cast::<[u8; 32]>().write_unaligned(p.cast::<[u8; 32]>().read_unaligned());
            } else {
                std::ptr::copy_nonoverlapping(p, d, len);
            }
            self.at += space + len;
        }
        self.end = end;
    }
    #[inline(always)]
    fn semicolon(&mut self) {
        self.out[self.at] = b';';
        self.at += 1;
        self.end = 0;
    }
}
/// The first line, without its end.
fn hashbang(p: &mut Printer, line: &[u8]) {
    let n = line.len();
    p.out[..n].copy_from_slice(line);
    p.out[n] = b'\n';
    p.at = n + 1;
}

// ---- tape ----

/// Roles that need more than being copied.
static SPECIAL: [bool; 256] = {
    let mut t = [false; 256];
    let list = [SEMI, EMPTY, SEP, RETURN, BREAK, CONTINUE, DO_WHILE, CLASS_BODY, METHOD_STAR];
    let mut i = 0;
    while i < list.len() {
        t[list[i] as usize] = true;
        i += 1;
    }
    t
};

pub fn tape(p: &mut Printer, a: &Ast) {
    // No token is printed twice, whatever the tape says, and one brings at most a space and two `;` besides its text.
    p.begin(a.src.len() + 3 * a.n);
    if a.first() == 1 {
        hashbang(p, &a.src[..a.spans[0].end as usize]);
    }
    let mut classes = [0; 257];
    tokens(p, a, a.first(), a.n, &mut classes);
}

/// Prints tokens `i..end`. `classes[d]` is the closer of the last class body whose members have depth `d`.
fn tokens(p: &mut Printer, a: &Ast, mut i: usize, end: usize, classes: &mut [usize; 257]) {
    while i < end {
        let role = a.raw[i];
        if a.ended(i) && (super::SPANS || statement_ended(a, i)) {
            p.semicolon();
        }
        if SPECIAL[role as usize] {
            match role {
                // The last SEMI of a file or block is not printed.
                SEMI => {
                    let mut j = i + 1;
                    while j < end && a.role(j) == EMPTY && j < classes[a.frame(j) as usize] {
                        j += 1;
                    }
                    if j < a.n && a.role(j) != CLOSE {
                        p.semicolon();
                    }
                    i = j;
                    continue;
                }
                EMPTY => {
                    if i >= classes[a.frame(i) as usize] {
                        p.semicolon();
                    }
                    i += 1;
                    continue;
                }
                // `[a,]` has one element, `[,]` too, but there the comma makes it.
                SEP if a.role(i + 1) == CLOSE && a.role(i - 1) != SEP && !a.is_opener(i - 1) => {
                    i += 1;
                    continue;
                }
                CLASS_BODY => classes[a.frame(i) as usize + 1] = a.link(i),
                // A field that a line break ends in front of `*name() {}`: not marked by the parser.
                METHOD_STAR if !super::SPANS && i < classes[a.frame(i) as usize] => {
                    let field = match a.role(i - 1) {
                        CLOSE => !matches!(a.role(a.open(i - 1)), FNBODY | STATIC_BLOCK),
                        SEMI | EMPTY | STATIC | ASYNC => false,
                        _ => !a.is_opener(i - 1),
                    };
                    if field && !a.ended(i) {
                        p.semicolon();
                    }
                }
                _ => {}
            }
        }
        let s = a.spans[i];
        let len = (s.end - s.start) as usize;
        let text = &a.src[s.start as usize..s.end as usize];
        let kind = a.kinds[i] as usize;
        // SAFETY: the source is padded by more than 32 bytes, the buffer was sized by `begin`.
        unsafe { p.put(text.as_ptr(), len, START[kind], END[kind]) };
        i += 1;
        if SPECIAL[role as usize] {
            let next = a.role(i);
            match role {
                RETURN if !super::SPANS && next != SEMI && next != CLOSE && i < a.n && a.newline_before(i) => p.semicolon(),
                BREAK | CONTINUE if !super::SPANS && next != SEMI && next != CLOSE && i < a.n && (next != LABEL || a.role(i + 1) == LABEL_COLON) => p.semicolon(),
                DO_WHILE => {
                    let e = a.link(i) + 1;
                    assert!(i <= e && e <= end, "links that do not nest");
                    tokens(p, a, i, e, classes);
                    i = e;
                    if e < a.n && !matches!(a.role(e), SEMI | CLOSE) {
                        p.semicolon();
                    }
                }
                _ => {}
            }
        }
    }
}
/// The parser marks tokens in front of which a line break may have ended a statement. Whether it has,
/// and whether that statement is one that ends with a `;`, has to be found out from the tokens around.
#[cold]
#[inline(never)]
fn statement_ended(a: &Ast, i: usize) -> bool {
    if i == a.first() || matches!(a.role(i), CLOSE | FOR_IN | FOR_OF | SEMI) || a.is_opener(i - 1) {
        return false;
    }
    match a.role(i - 1) {
        SEMI | EMPTY | ELSE | DO | LABEL_COLON | CASE_COLON | RETURN | BREAK | CONTINUE | TRY | FINALLY => false,
        CLOSE => match a.role(a.open(i - 1)) {
            // The `;` behind `do … while ( … )` is written elsewhere.
            BLOCK | SWITCH_BODY | STATIC_BLOCK | HEAD | FOR_HEAD | CATCH_HEAD => false,
            FNBODY => matches!(a.role(a.before(i)), ARROW | FN_EXPR),
            CLASS_BODY => a.role(a.before(i)) == CLASS_EXPR,
            _ => true,
        },
        _ => true,
    }
}

// ---- AST ----

/// Punctuation and keywords, with 32 readable bytes each.
macro_rules! lit {
    ($s:literal) => {{
        const T: ([u8; 32], usize) = {
            let mut t = [0; 32];
            let s: &[u8] = $s.as_bytes();
            let mut i = 0;
            while i < s.len() {
                t[i] = s[i];
                i += 1;
            }
            (t, s.len())
        };
        static S: [u8; 32] = T.0;
        (&S, T.1)
    }};
}

struct Tree<'p, 's> {
    p: &'p mut Printer,
    src: &'s [u8],
}
impl<'a> Tree<'_, 'a> {
    #[inline(always)]
    fn put(&mut self, t: (&'static [u8; 32], usize), start: u8, end: u8) {
        // SAFETY: 32 readable bytes; the buffer was sized by `begin`.
        unsafe { self.p.put(t.0.as_ptr(), t.1, start, end) }
    }
    #[inline(always)]
    fn op(&mut self, t: (&'static [u8; 32], usize)) {
        self.put(t, 0, 0);
    }
    #[inline(always)]
    fn word(&mut self, t: (&'static [u8; 32], usize)) {
        self.put(t, WORD, WORD);
    }
    /// The spelling in the source.
    #[inline(always)]
    fn source(&mut self, s: Span, start: u8, end: u8) {
        let t = &self.src[s.start as usize..s.end as usize];
        // SAFETY: the caller of `ast` has promised it.
        unsafe { self.p.put(t.as_ptr(), t.len(), start, end) }
    }
    #[inline(always)]
    fn name(&mut self, s: Span) {
        self.source(s, WORD, WORD);
    }
    #[inline(always)]
    fn number(&mut self, s: Span) {
        self.source(s, WORD, WORD | NUMBER);
    }
    /// Writes the `;` that the statement before still needs.
    #[inline(always)]
    fn flush(&mut self) {
        if self.p.semi {
            self.p.semicolon();
            self.p.semi = false;
        }
    }
    #[inline(always)]
    fn close(&mut self) {
        self.p.semi = false;
        self.op(lit!("}"));
    }

    fn statements(&mut self, v: &[Statement<'a>]) {
        for s in v {
            self.statement(s);
        }
    }
    fn directives(&mut self, v: &[Directive<'a>]) {
        for d in v {
            self.flush();
            self.source(d.expression.span, 0, 0);
            self.p.semi = true;
        }
    }
    fn block(&mut self, b: &BlockStatement<'a>) {
        self.op(lit!("{"));
        self.statements(&b.body);
        self.close();
    }
    #[inline(always)]
    fn head(&mut self, e: &Expression<'a>) {
        self.op(lit!("("));
        self.expr(e);
        self.op(lit!(")"));
    }
    fn statement(&mut self, s: &Statement<'a>) {
        self.flush();
        match s {
            Statement::BlockStatement(s) => self.block(s),
            Statement::BreakStatement(s) => {
                self.word(lit!("break"));
                self.jump(&s.label);
            }
            Statement::ContinueStatement(s) => {
                self.word(lit!("continue"));
                self.jump(&s.label);
            }
            Statement::DebuggerStatement(_) => {
                self.word(lit!("debugger"));
                self.p.semi = true;
            }
            Statement::DoWhileStatement(s) => {
                self.word(lit!("do"));
                self.statement(&s.body);
                self.flush();
                self.word(lit!("while"));
                self.head(&s.test);
                self.p.semi = true;
            }
            Statement::EmptyStatement(_) => self.p.semicolon(),
            Statement::ExpressionStatement(s) => {
                self.expr(&s.expression);
                self.p.semi = true;
            }
            Statement::ForInStatement(s) => {
                self.word(lit!("for"));
                self.op(lit!("("));
                self.for_left(&s.left);
                self.word(lit!("in"));
                self.expr(&s.right);
                self.op(lit!(")"));
                self.statement(&s.body);
            }
            Statement::ForOfStatement(s) => {
                self.word(lit!("for"));
                if s.r#await {
                    self.word(lit!("await"));
                }
                self.op(lit!("("));
                self.for_left(&s.left);
                self.word(lit!("of"));
                self.expr(&s.right);
                self.op(lit!(")"));
                self.statement(&s.body);
            }
            Statement::ForStatement(s) => {
                self.word(lit!("for"));
                self.op(lit!("("));
                match &s.init {
                    Some(ForStatementInit::VariableDeclaration(d)) => self.variables(d),
                    Some(e) => self.expr(e.to_expression()),
                    None => {}
                }
                self.op(lit!(";"));
                if let Some(e) = &s.test {
                    self.expr(e);
                }
                self.op(lit!(";"));
                if let Some(e) = &s.update {
                    self.expr(e);
                }
                self.op(lit!(")"));
                self.statement(&s.body);
            }
            Statement::IfStatement(s) => {
                self.word(lit!("if"));
                self.head(&s.test);
                self.statement(&s.consequent);
                if let Some(e) = &s.alternate {
                    self.flush();
                    self.word(lit!("else"));
                    self.statement(e);
                }
            }
            Statement::LabeledStatement(s) => {
                self.name(s.label.span);
                self.op(lit!(":"));
                self.statement(&s.body);
            }
            Statement::ReturnStatement(s) => {
                self.word(lit!("return"));
                if let Some(e) = &s.argument {
                    self.expr(e);
                }
                self.p.semi = true;
            }
            Statement::SwitchStatement(s) => {
                self.word(lit!("switch"));
                self.head(&s.discriminant);
                self.op(lit!("{"));
                for c in &s.cases {
                    self.flush();
                    if let Some(t) = &c.test {
                        self.word(lit!("case"));
                        self.expr(t);
                    } else {
                        self.word(lit!("default"));
                    }
                    self.op(lit!(":"));
                    self.statements(&c.consequent);
                }
                self.close();
            }
            Statement::ThrowStatement(s) => {
                self.word(lit!("throw"));
                self.expr(&s.argument);
                self.p.semi = true;
            }
            Statement::TryStatement(s) => {
                self.word(lit!("try"));
                self.block(&s.block);
                if let Some(h) = &s.handler {
                    self.word(lit!("catch"));
                    if let Some(p) = &h.param {
                        self.op(lit!("("));
                        self.binding(&p.pattern);
                        self.op(lit!(")"));
                    }
                    self.block(&h.body);
                }
                if let Some(f) = &s.finalizer {
                    self.word(lit!("finally"));
                    self.block(f);
                }
            }
            Statement::WhileStatement(s) => {
                self.word(lit!("while"));
                self.head(&s.test);
                self.statement(&s.body);
            }
            Statement::WithStatement(s) => {
                self.word(lit!("with"));
                self.head(&s.object);
                self.statement(&s.body);
            }
            Statement::VariableDeclaration(d) => {
                self.variables(d);
                self.p.semi = true;
            }
            Statement::FunctionDeclaration(f) => self.function(f),
            Statement::ClassDeclaration(c) => self.class(c),
            _ => self.module(s.to_module_declaration()),
        }
    }
    fn jump(&mut self, l: &Option<LabelIdentifier<'a>>) {
        if let Some(l) = l {
            self.name(l.span);
        }
        self.p.semi = true;
    }
    fn for_left(&mut self, l: &ForStatementLeft<'a>) {
        match l {
            ForStatementLeft::VariableDeclaration(d) => self.variables(d),
            l => self.target(l.to_assignment_target()),
        }
    }
    fn variables(&mut self, d: &VariableDeclaration<'a>) {
        match d.kind {
            VariableDeclarationKind::Var => self.word(lit!("var")),
            VariableDeclarationKind::Let => self.word(lit!("let")),
            VariableDeclarationKind::Const => self.word(lit!("const")),
            VariableDeclarationKind::Using => self.word(lit!("using")),
            VariableDeclarationKind::AwaitUsing => {
                self.word(lit!("await"));
                self.word(lit!("using"));
            }
        }
        for (i, d) in d.declarations.iter().enumerate() {
            if i != 0 {
                self.op(lit!(","));
            }
            self.binding(&d.id);
            if let Some(e) = &d.init {
                self.op(lit!("="));
                self.expr(e);
            }
        }
    }
    fn module(&mut self, m: &ModuleDeclaration<'a>) {
        self.p.semi = true;
        match m {
            ModuleDeclaration::ImportDeclaration(x) => {
                self.p.semi = false;
                self.word(lit!("import"));
                match x.phase {
                    Some(ImportPhase::Source) => self.word(lit!("source")),
                    Some(ImportPhase::Defer) => self.word(lit!("defer")),
                    None => {}
                }
                if let Some(v) = &x.specifiers {
                    let mut open = false;
                    for (i, s) in v.iter().enumerate() {
                        if i != 0 {
                            self.op(lit!(","));
                        }
                        match s {
                            ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => self.name(s.local.span),
                            ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                                self.op(lit!("*"));
                                self.word(lit!("as"));
                                self.name(s.local.span);
                            }
                            ImportDeclarationSpecifier::ImportSpecifier(s) => {
                                if !open {
                                    self.op(lit!("{"));
                                    open = true;
                                }
                                if s.imported.span() != s.local.span {
                                    self.export_name(&s.imported);
                                    self.word(lit!("as"));
                                }
                                self.name(s.local.span);
                            }
                        }
                    }
                    if !open {
                        // `import {} from`, `import a, {} from`: the AST does not say; look.
                        let from = v.last().map_or(x.span.start as usize + 6, |s| s.span().end as usize);
                        if v.last().is_none_or(|s| matches!(s, ImportDeclarationSpecifier::ImportDefaultSpecifier(_)))
                            && self.src[from..x.source.span.start as usize].contains(&b'{')
                        {
                            if !v.is_empty() {
                                self.op(lit!(","));
                            }
                            self.op(lit!("{"));
                            open = true;
                        }
                    }
                    if open {
                        self.op(lit!("}"));
                    }
                    self.word(lit!("from"));
                }
                self.source(x.source.span, 0, 0);
                self.attributes(&x.with_clause);
                self.p.semi = true;
            }
            ModuleDeclaration::ExportAllDeclaration(x) => {
                self.word(lit!("export"));
                self.op(lit!("*"));
                if let Some(n) = &x.exported {
                    self.word(lit!("as"));
                    self.export_name(n);
                }
                self.word(lit!("from"));
                self.source(x.source.span, 0, 0);
                self.attributes(&x.with_clause);
            }
            ModuleDeclaration::ExportDefaultDeclaration(x) => {
                self.p.semi = false;
                self.word(lit!("export"));
                self.word(lit!("default"));
                match &x.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) => self.function(f),
                    ExportDefaultDeclarationKind::ClassDeclaration(c) => self.class(c),
                    e => {
                        self.expr(e.to_expression());
                        self.p.semi = true;
                    }
                }
            }
            ModuleDeclaration::ExportDeclaration(x) => {
                self.p.semi = false;
                self.word(lit!("export"));
                match &x.declaration {
                    Declaration::VariableDeclaration(d) => {
                        self.variables(d);
                        self.p.semi = true;
                    }
                    Declaration::FunctionDeclaration(f) => self.function(f),
                    Declaration::ClassDeclaration(c) => self.class(c),
                    _ => unreachable!("TypeScript"),
                }
            }
            ModuleDeclaration::ExportNamedDeclaration(x) => {
                self.word(lit!("export"));
                self.export_specifiers(&x.specifiers);
            }
            ModuleDeclaration::ExportFromDeclaration(x) => {
                self.word(lit!("export"));
                self.export_specifiers(&x.specifiers);
                self.word(lit!("from"));
                self.source(x.source.span, 0, 0);
                self.attributes(&x.with_clause);
            }
            _ => unreachable!("TypeScript"),
        }
    }
    fn export_name(&mut self, n: &ModuleExportName<'a>) {
        match n {
            ModuleExportName::StringLiteral(s) => self.source(s.span, 0, 0),
            n => self.name(n.span()),
        }
    }
    fn export_specifiers(&mut self, v: &[ExportSpecifier<'a>]) {
        self.op(lit!("{"));
        for (i, s) in v.iter().enumerate() {
            if i != 0 {
                self.op(lit!(","));
            }
            self.export_name(&s.local);
            if s.local.span() != s.exported.span() {
                self.word(lit!("as"));
                self.export_name(&s.exported);
            }
        }
        self.op(lit!("}"));
    }
    fn attributes(&mut self, w: &Option<oxc_allocator::Box<'a, WithClause<'a>>>) {
        if let Some(w) = w {
            self.word(lit!("with"));
            self.op(lit!("{"));
            for (i, e) in w.with_entries.iter().enumerate() {
                if i != 0 {
                    self.op(lit!(","));
                }
                match &e.key {
                    ImportAttributeKey::Identifier(n) => self.name(n.span),
                    ImportAttributeKey::StringLiteral(s) => self.source(s.span, 0, 0),
                }
                self.op(lit!(":"));
                self.source(e.value.span, 0, 0);
            }
            self.op(lit!("}"));
        }
    }

    fn function(&mut self, f: &Function<'a>) {
        if f.r#async {
            self.word(lit!("async"));
        }
        self.word(lit!("function"));
        if f.generator {
            self.op(lit!("*"));
        }
        if let Some(n) = &f.id {
            self.name(n.span);
        }
        self.function_rest(f);
    }
    fn function_rest(&mut self, f: &Function<'a>) {
        self.params(&f.params);
        self.body(f.body.as_ref().unwrap());
    }
    fn body(&mut self, b: &FunctionBody<'a>) {
        self.op(lit!("{"));
        self.directives(&b.directives);
        self.statements(&b.statements);
        self.close();
    }
    fn params(&mut self, p: &FormalParameters<'a>) {
        self.op(lit!("("));
        self.param_list(p);
        self.op(lit!(")"));
    }
    #[inline(always)]
    fn param_list(&mut self, p: &FormalParameters<'a>) {
        for (i, x) in p.items.iter().enumerate() {
            if i != 0 {
                self.op(lit!(","));
            }
            self.binding(&x.pattern);
            if let Some(e) = &x.initializer {
                self.op(lit!("="));
                self.expr(e);
            }
        }
        if let Some(r) = &p.rest {
            if !p.items.is_empty() {
                self.op(lit!(","));
            }
            self.op(lit!("..."));
            self.binding(&r.rest.argument);
        }
    }
    fn class(&mut self, c: &Class<'a>) {
        self.word(lit!("class"));
        if let Some(n) = &c.id {
            self.name(n.span);
        }
        if let Some(h) = &c.heritage {
            self.word(lit!("extends"));
            self.expr(&h.expression);
        }
        self.op(lit!("{"));
        for m in &c.body.body {
            self.flush();
            match m {
                ClassElement::StaticBlock(b) => {
                    self.word(lit!("static"));
                    self.op(lit!("{"));
                    self.statements(&b.body);
                    self.close();
                }
                ClassElement::MethodDefinition(m) => {
                    if m.r#static {
                        self.word(lit!("static"));
                    }
                    let kind = match m.kind {
                        MethodDefinitionKind::Get => 1,
                        MethodDefinitionKind::Set => 2,
                        _ => 0,
                    };
                    self.method(kind, &m.key, &m.value);
                }
                ClassElement::PropertyDefinition(p) => {
                    if p.r#static {
                        self.word(lit!("static"));
                    }
                    self.key(&p.key);
                    if let Some(v) = &p.value {
                        self.op(lit!("="));
                        self.expr(v);
                    }
                    self.p.semi = true;
                }
                _ => unreachable!("TypeScript"),
            }
        }
        self.close();
    }
    fn method(&mut self, kind: u8, key: &PropertyKey<'a>, f: &Function<'a>) {
        if f.r#async {
            self.word(lit!("async"));
        }
        if f.generator {
            self.op(lit!("*"));
        }
        match kind {
            1 => self.word(lit!("get")),
            2 => self.word(lit!("set")),
            _ => {}
        }
        self.key(key);
        self.function_rest(f);
    }
    fn key(&mut self, k: &PropertyKey<'a>) {
        match k {
            PropertyKey::StaticIdentifier(n) => self.name(n.span),
            PropertyKey::StaticStringLiteral(s) => self.source(s.span, 0, 0),
            PropertyKey::StaticNumericLiteral(n) => self.number(n.span),
            PropertyKey::StaticBigIntLiteral(n) => self.number(n.span),
            PropertyKey::PrivateIdentifier(n) => self.source(n.span, 0, WORD),
            k => {
                self.op(lit!("["));
                self.expr(k.to_expression());
                self.op(lit!("]"));
            }
        }
    }

    fn binding(&mut self, b: &BindingPattern<'a>) {
        match b {
            BindingPattern::BindingIdentifier(n) => self.name(n.span),
            BindingPattern::ObjectPattern(o) => {
                self.op(lit!("{"));
                for (i, p) in o.properties.iter().enumerate() {
                    if i != 0 {
                        self.op(lit!(","));
                    }
                    if !p.shorthand {
                        self.key(&p.key);
                        self.op(lit!(":"));
                    }
                    self.binding(&p.value);
                }
                self.rest(o.properties.is_empty(), &o.rest);
                self.op(lit!("}"));
            }
            BindingPattern::ArrayPattern(o) => {
                self.op(lit!("["));
                for (i, e) in o.elements.iter().enumerate() {
                    if i != 0 {
                        self.op(lit!(","));
                    }
                    if let ArrayPatternElement::Elision(_) = e {
                        if i + 1 == o.elements.len() && o.rest.is_none() {
                            self.op(lit!(","));
                        }
                    } else {
                        self.binding(e.to_binding_pattern());
                    }
                }
                self.rest(o.elements.is_empty(), &o.rest);
                self.op(lit!("]"));
            }
            BindingPattern::AssignmentPattern(p) => {
                self.binding(&p.left);
                self.op(lit!("="));
                self.expr(&p.right);
            }
        }
    }
    fn rest(&mut self, first: bool, r: &Option<oxc_allocator::Box<'a, BindingRestElement<'a>>>) {
        if let Some(r) = r {
            if !first {
                self.op(lit!(","));
            }
            self.op(lit!("..."));
            self.binding(&r.argument);
        }
    }
    fn target(&mut self, t: &AssignmentTarget<'a>) {
        match t {
            AssignmentTarget::ArrayAssignmentTarget(o) => {
                self.op(lit!("["));
                for (i, e) in o.elements.iter().enumerate() {
                    if i != 0 {
                        self.op(lit!(","));
                    }
                    if let ArrayAssignmentTargetElement::Elision(_) = e {
                        if i + 1 == o.elements.len() && o.rest.is_none() {
                            self.op(lit!(","));
                        }
                    } else {
                        self.target_default(e.to_assignment_target_maybe_default());
                    }
                }
                self.target_rest(o.elements.is_empty(), &o.rest);
                self.op(lit!("]"));
            }
            AssignmentTarget::ObjectAssignmentTarget(o) => {
                self.op(lit!("{"));
                for (i, p) in o.properties.iter().enumerate() {
                    if i != 0 {
                        self.op(lit!(","));
                    }
                    match p {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(p) => {
                            self.name(p.binding.span);
                            if let Some(e) = &p.init {
                                self.op(lit!("="));
                                self.expr(e);
                            }
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                            self.key(&p.name);
                            self.op(lit!(":"));
                            self.target_default(&p.binding);
                        }
                    }
                }
                self.target_rest(o.properties.is_empty(), &o.rest);
                self.op(lit!("}"));
            }
            t => self.simple_target(t.to_simple_assignment_target()),
        }
    }
    fn target_default(&mut self, t: &AssignmentTargetMaybeDefault<'a>) {
        match t {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(t) => {
                self.target(&t.binding);
                self.op(lit!("="));
                self.expr(&t.init);
            }
            t => self.target(t.to_assignment_target()),
        }
    }
    fn target_rest(&mut self, first: bool, r: &Option<oxc_allocator::Box<'a, AssignmentTargetRest<'a>>>) {
        if let Some(r) = r {
            if !first {
                self.op(lit!(","));
            }
            self.op(lit!("..."));
            self.target(&r.target);
        }
    }
    #[inline(always)]
    fn simple_target(&mut self, t: &SimpleAssignmentTarget<'a>) {
        match t {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(n) => self.name(n.span),
            t => self.member(t.to_member_expression()),
        }
    }

    fn member(&mut self, m: &MemberExpression<'a>) {
        match m {
            MemberExpression::ComputedMemberExpression(m) => self.computed_member(m),
            MemberExpression::StaticMemberExpression(m) => self.static_member(m),
            MemberExpression::PrivateFieldExpression(m) => self.private_member(m),
        }
    }
    #[inline(always)]
    fn static_member(&mut self, m: &StaticMemberExpression<'a>) {
        self.expr(&m.object);
        if m.optional { self.op(lit!("?.")) } else { self.put(lit!("."), NUMBER, 0) }
        self.name(m.property.span);
    }
    fn computed_member(&mut self, m: &ComputedMemberExpression<'a>) {
        self.expr(&m.object);
        if m.optional {
            self.op(lit!("?."));
        }
        self.op(lit!("["));
        self.expr(&m.expression);
        self.op(lit!("]"));
    }
    fn private_member(&mut self, m: &PrivateFieldExpression<'a>) {
        self.expr(&m.object);
        if m.optional { self.op(lit!("?.")) } else { self.put(lit!("."), NUMBER, 0) }
        self.source(m.field.span, 0, WORD);
    }
    fn arguments(&mut self, v: &[Argument<'a>]) {
        self.op(lit!("("));
        for (i, x) in v.iter().enumerate() {
            if i != 0 {
                self.op(lit!(","));
            }
            match x {
                Argument::SpreadElement(s) => self.spread(s),
                x => self.expr(x.to_expression()),
            }
        }
        self.op(lit!(")"));
    }
    fn spread(&mut self, s: &SpreadElement<'a>) {
        self.op(lit!("..."));
        self.expr(&s.argument);
    }
    #[inline(always)]
    fn call(&mut self, x: &CallExpression<'a>) {
        self.expr(&x.callee);
        if x.optional {
            self.op(lit!("?."));
        }
        self.arguments(&x.arguments);
    }
    fn template(&mut self, t: &TemplateLiteral<'a>) {
        for (i, q) in t.quasis.iter().enumerate() {
            // The span of a quasi leaves out the delimiters around it.
            let s = Span::new(q.span.start - 1, q.span.end + if q.tail { 1 } else { 2 });
            self.source(s, 0, 0);
            if let Some(e) = t.expressions.get(i) {
                self.expr(e);
            }
        }
    }
    fn expr(&mut self, e: &Expression<'a>) {
        match e {
            Expression::Identifier(n) => self.name(n.span),
            Expression::StringLiteral(n) => self.source(n.span, 0, 0),
            Expression::NumericLiteral(n) => self.number(n.span),
            Expression::BigIntLiteral(n) => self.number(n.span),
            Expression::BooleanLiteral(n) => self.name(n.span),
            Expression::NullLiteral(n) => self.name(n.span),
            Expression::RegExpLiteral(n) => self.source(n.span, SLASH, WORD),
            Expression::TemplateLiteral(t) => self.template(t),
            Expression::TaggedTemplateExpression(t) => {
                self.expr(&t.tag);
                self.template(&t.quasi);
            }
            Expression::ThisExpression(_) => self.word(lit!("this")),
            Expression::Super(_) => self.word(lit!("super")),
            Expression::StaticMemberExpression(m) => self.static_member(m),
            Expression::ComputedMemberExpression(m) => self.computed_member(m),
            Expression::PrivateFieldExpression(m) => self.private_member(m),
            Expression::CallExpression(x) => self.call(x),
            Expression::ChainExpression(x) => match &x.expression {
                ChainElement::CallExpression(x) => self.call(x),
                x => self.member(x.to_member_expression()),
            },
            Expression::NewExpression(x) => {
                self.word(lit!("new"));
                self.expr(&x.callee);
                // `new a` and `new a()` are the same tree.
                if x.span.end != x.callee.span().end {
                    self.arguments(&x.arguments);
                }
            }
            Expression::BinaryExpression(x) => {
                self.expr(&x.left);
                self.binary(x.operator);
                self.expr(&x.right);
            }
            Expression::LogicalExpression(x) => {
                self.expr(&x.left);
                self.op(match x.operator {
                    LogicalOperator::Or => lit!("||"),
                    LogicalOperator::And => lit!("&&"),
                    LogicalOperator::Coalesce => lit!("??"),
                });
                self.expr(&x.right);
            }
            Expression::PrivateInExpression(x) => {
                self.source(x.left.span, 0, WORD);
                self.word(lit!("in"));
                self.expr(&x.right);
            }
            Expression::ConditionalExpression(x) => {
                self.expr(&x.test);
                self.op(lit!("?"));
                self.expr(&x.consequent);
                self.op(lit!(":"));
                self.expr(&x.alternate);
            }
            Expression::AssignmentExpression(x) => {
                self.target(&x.left);
                self.op(match x.operator {
                    AssignmentOperator::Assign => lit!("="),
                    AssignmentOperator::Addition => lit!("+="),
                    AssignmentOperator::Subtraction => lit!("-="),
                    AssignmentOperator::Multiplication => lit!("*="),
                    AssignmentOperator::Division => lit!("/="),
                    AssignmentOperator::Remainder => lit!("%="),
                    AssignmentOperator::Exponential => lit!("**="),
                    AssignmentOperator::ShiftLeft => lit!("<<="),
                    AssignmentOperator::ShiftRight => lit!(">>="),
                    AssignmentOperator::ShiftRightZeroFill => lit!(">>>="),
                    AssignmentOperator::BitwiseOR => lit!("|="),
                    AssignmentOperator::BitwiseXOR => lit!("^="),
                    AssignmentOperator::BitwiseAnd => lit!("&="),
                    AssignmentOperator::LogicalOr => lit!("||="),
                    AssignmentOperator::LogicalAnd => lit!("&&="),
                    AssignmentOperator::LogicalNullish => lit!("??="),
                });
                self.expr(&x.right);
            }
            Expression::UnaryExpression(x) => {
                match x.operator {
                    UnaryOperator::UnaryPlus => self.put(lit!("+"), PLUS, PLUS),
                    UnaryOperator::UnaryNegation => self.put(lit!("-"), MINUS, MINUS),
                    UnaryOperator::LogicalNot => self.put(lit!("!"), LESS, 0),
                    UnaryOperator::BitwiseNot => self.op(lit!("~")),
                    UnaryOperator::Typeof => self.word(lit!("typeof")),
                    UnaryOperator::Void => self.word(lit!("void")),
                    UnaryOperator::Delete => self.word(lit!("delete")),
                }
                self.expr(&x.argument);
            }
            Expression::UpdateExpression(x) => {
                if !x.prefix {
                    self.simple_target(&x.argument);
                }
                match x.operator {
                    UpdateOperator::Increment => self.put(lit!("++"), PLUS, PLUS),
                    UpdateOperator::Decrement => self.put(lit!("--"), MINUS, MINUS),
                }
                if x.prefix {
                    self.simple_target(&x.argument);
                }
            }
            Expression::AwaitExpression(x) => {
                self.word(lit!("await"));
                self.expr(&x.argument);
            }
            Expression::YieldExpression(x) => {
                self.word(lit!("yield"));
                if x.delegate {
                    self.op(lit!("*"));
                }
                if let Some(e) = &x.argument {
                    self.expr(e);
                }
            }
            Expression::ParenthesizedExpression(x) => self.head(&x.expression),
            Expression::SequenceExpression(x) => {
                for (i, e) in x.expressions.iter().enumerate() {
                    if i != 0 {
                        self.op(lit!(","));
                    }
                    self.expr(e);
                }
            }
            Expression::ArrayExpression(x) => {
                self.op(lit!("["));
                for (i, e) in x.elements.iter().enumerate() {
                    if i != 0 {
                        self.op(lit!(","));
                    }
                    match e {
                        ArrayExpressionElement::SpreadElement(s) => self.spread(s),
                        ArrayExpressionElement::Elision(_) => {
                            if i + 1 == x.elements.len() {
                                self.op(lit!(","));
                            }
                        }
                        e => self.expr(e.to_expression()),
                    }
                }
                self.op(lit!("]"));
            }
            Expression::ObjectExpression(x) => {
                self.op(lit!("{"));
                for (i, p) in x.properties.iter().enumerate() {
                    if i != 0 {
                        self.op(lit!(","));
                    }
                    match p {
                        ObjectPropertyKind::ObjectProperty(p) => {
                            if !p.shorthand {
                                self.key(&p.key);
                                self.op(lit!(":"));
                            }
                            self.expr(&p.value);
                        }
                        ObjectPropertyKind::MethodProperty(p) => self.method(p.kind as u8, &p.key, &p.value),
                        ObjectPropertyKind::SpreadProperty(s) => self.spread(s),
                    }
                }
                self.op(lit!("}"));
            }
            Expression::FunctionExpression(f) => self.function(f),
            Expression::ArrowFunctionExpression(f) => {
                if f.r#async {
                    self.word(lit!("async"));
                }
                // `a => a` and `(a) => a` are the same tree.
                if self.src[f.params.span.start as usize] == b'(' {
                    self.params(&f.params);
                } else {
                    self.param_list(&f.params);
                }
                self.op(lit!("=>"));
                match &f.body {
                    ArrowFunctionBody::FunctionBody(b) => self.body(b),
                    b => self.expr(b.to_expression()),
                }
            }
            Expression::ClassExpression(c) => self.class(c),
            Expression::ImportExpression(x) => {
                self.word(lit!("import"));
                match x.phase {
                    Some(ImportPhase::Source) => {
                        self.put(lit!("."), NUMBER, 0);
                        self.word(lit!("source"));
                    }
                    Some(ImportPhase::Defer) => {
                        self.put(lit!("."), NUMBER, 0);
                        self.word(lit!("defer"));
                    }
                    None => {}
                }
                self.op(lit!("("));
                self.expr(&x.source);
                if let Some(o) = &x.options {
                    self.op(lit!(","));
                    self.expr(o);
                }
                self.op(lit!(")"));
            }
            Expression::ImportMeta(_) => {
                self.word(lit!("import"));
                self.put(lit!("."), NUMBER, 0);
                self.word(lit!("meta"));
            }
            Expression::NewTarget(_) => {
                self.word(lit!("new"));
                self.put(lit!("."), NUMBER, 0);
                self.word(lit!("target"));
            }
            _ => unreachable!("TypeScript, JSX"),
        }
    }
    #[inline(always)]
    fn binary(&mut self, o: BinaryOperator) {
        use BinaryOperator as B;
        let t = match o {
            B::Addition => return self.put(lit!("+"), PLUS, PLUS),
            B::Subtraction => return self.put(lit!("-"), MINUS, MINUS),
            B::Division => return self.put(lit!("/"), 0, SLASH),
            B::LessThan => return self.put(lit!("<"), 0, LESS),
            B::In => return self.word(lit!("in")),
            B::Instanceof => return self.word(lit!("instanceof")),
            B::Equality => lit!("=="),
            B::Inequality => lit!("!="),
            B::StrictEquality => lit!("==="),
            B::StrictInequality => lit!("!=="),
            B::LessEqualThan => lit!("<="),
            B::GreaterThan => lit!(">"),
            B::GreaterEqualThan => lit!(">="),
            B::ShiftLeft => lit!("<<"),
            B::ShiftRight => lit!(">>"),
            B::ShiftRightZeroFill => lit!(">>>"),
            B::Multiplication => lit!("*"),
            B::Remainder => lit!("%"),
            B::Exponential => lit!("**"),
            B::BitwiseOR => lit!("|"),
            B::BitwiseXOR => lit!("^"),
            B::BitwiseAnd => lit!("&"),
        };
        self.op(t);
    }
}

/// # Safety
/// The source of `x` has 32 more readable bytes behind its end, and `x` is as the parser has made it: the room for the output
/// is guessed from the length of the source.
pub unsafe fn ast(p: &mut Printer, x: &Program) {
    // The AST has no number of tokens; a token has at least one byte.
    p.begin(x.source_text.len() * 2);
    if let Some(h) = &x.hashbang {
        hashbang(p, &x.source_text.as_bytes()[..h.span.end as usize]);
    }
    let mut t = Tree { p, src: x.source_text.as_bytes() };
    t.directives(&x.directives);
    t.statements(&x.body);
}
