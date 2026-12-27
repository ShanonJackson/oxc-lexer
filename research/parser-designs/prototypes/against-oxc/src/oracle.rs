//! An independent answer to "is this tape the JavaScript syntax tree?".
//!
//! `derive` parses the source with oxc_parser (preserving parentheses), walks its AST and writes down, for
//! every token of the lexer's tape, the role and the link that the AST implies. Nothing here looks at what
//! `rd` or any other tape parser does: byte offsets of the AST are mapped to token numbers through the
//! lexer's spans, and tokens the AST has no offset for (operators, commas, colons, `=>`, brackets) are found
//! right behind the node in front of them. Every token must get exactly one role, and its kind must be the
//! one the AST asks for; anything else is a complaint, so a hole in this file or a token cut differently by
//! the two lexers cannot pass silently.
//!
//! # The tree that is expected
//!
//! `end(x)` is the number of the first token behind node `x`; statements include their `;`.
//!
//! | node | token: role -> link |
//! |---|---|
//! | brackets of any kind | opener -> closer, closer: `CLOSE` -> opener |
//! | list separators | `SEP` -> end of the (possibly empty) element behind it |
//! | declarators | `,` `DSEP` -> end of the next declarator; `=` `INIT` -> end(init) |
//! | binary, logical, `#x in y` | operator `BIN` -> end(right) |
//! | assignment | operator `ASSIGN` -> end(right) |
//! | conditional | `?` `COND_Q` -> its `:`; `:` `COND_C` -> end(alternate) |
//! | sequence | `,` `SEQ` -> end of the next expression |
//! | unary, `++x`, await, yield, `...x` | operator -> end(node) |
//! | arrow | `=>` `ARROW` -> end(body); body braces `FNBODY` |
//! | defaults in patterns and parameters | `=` `DEFAULT` -> end(default) |
//! | `key: value` | key `KEY`; `:` `PROP_COLON` -> end(value with its default) |
//! | function, class, `new`, `extends`, `field =` | keyword or `=` -> end(node) |
//! | statements | first keyword -> end(statement); `else`, `catch`, `finally`, `while` of `do` -> end(their part) |
//! | `case x:` | `CASE` -> end of the last statement of the clause |
//!
//! Names: `REF` a reference, `BIND` a binding, `NAME` behind a dot, `KEY` a property name, `SHORT` and
//! `SHORT_BIND` shorthand properties and specifiers, `LABEL`. One irregularity is taken over as it is: the
//! comma of `import a, {b}` links to the token behind it, not to the end of `{b}`.
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast::{
    match_assignment_target, match_assignment_target_maybe_default, match_assignment_target_pattern, match_binding_pattern,
    match_declaration, match_expression, match_member_expression, match_module_declaration, match_simple_assignment_target,
};
use oxc_lexer::Tokens;
use oxc_parser::{ParseOptions, Parser as Oxc, ParserReturn, config::TokensParserConfig};
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, SourceType, Span};

use crate::input::Input;
use crate::kinds as k;
use crate::lean::{Nodes, Tree};
use crate::parsers::Parser;
use crate::roles::*;
use crate::tape::{Out, Tape};

/// What a link is before the AST has set it.
pub const NOLINK: u32 = u32::MAX;
/// The role of a token the walk has not reached.
const UNSET: u8 = 0;
/// The complaint about TypeScript, JSX and proposals.
const FOREIGN: &str = "not ES2025";

/// The grammar to parse with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    Script,
    Module,
    /// A function body in all but name: `return` and `new.target` at the top level.
    CommonJs,
}

impl Goal {
    pub fn source_type(self) -> SourceType {
        match self {
            Goal::Script => SourceType::script(),
            Goal::Module => SourceType::mjs().with_jsx(false),
            Goal::CommonJs => SourceType::cjs().with_jsx(false),
        }
    }
    pub fn is_module(self) -> bool {
        self == Goal::Module
    }
}

pub struct Complaint {
    pub message: String,
    pub offset: u32,
}

/// A statement and where it stands: raw material for the mutation tester.
#[derive(Clone, Copy)]
pub struct Stmt {
    pub start: u32,
    pub end: u32,
    pub ctx: u8,
}
/// Bits of `Stmt::ctx`.
pub const IN_FUNCTION: u8 = 1;
pub const IN_ASYNC: u8 = 2;
pub const IN_GENERATOR: u8 = 4;

/// Everything oxc says about a source text, and the tape its AST implies.
pub struct Truth {
    /// oxc_parser gave up: there is no tree.
    pub fatal: bool,
    /// Errors of oxc_parser. With `fatal == false` it recovered, mostly from what the specification calls
    /// early errors, and the tree below exists all the same.
    pub errors: Vec<Complaint>,
    /// Errors of oxc_semantic: the early errors oxc_parser leaves to it. Only filled on request.
    pub semantic: Vec<Complaint>,
    pub role: Vec<u8>,
    pub link: Vec<u32>,
    /// Places where AST and tape do not fit together. Empty unless this file has a hole, the lexers
    /// disagree, or oxc recovered from an error.
    pub complaints: Vec<String>,
    /// Every statement, outer ones first.
    pub statements: Vec<Stmt>,
}

impl Truth {
    pub fn accepted(&self) -> bool {
        !self.fatal && self.errors.is_empty() && self.semantic.is_empty()
    }
    /// Whether the text uses something this check does not cover: TypeScript, JSX, decorators, `accessor`,
    /// `using`, import phases.
    pub fn is_foreign(&self) -> bool {
        self.complaints.iter().any(|c| c.ends_with(FOREIGN))
    }
    /// Whether `role` and `link` can be compared.
    pub fn has_tree(&self) -> bool {
        !self.fatal && self.complaints.is_empty()
    }
}

fn messages(d: &oxc_diagnostics::Diagnostics) -> Vec<Complaint> {
    d.errors()
        .map(|e| Complaint { message: e.message.to_string(), offset: e.labels.first().map_or(0, |l| l.offset()) })
        .collect()
}

/// Parses `input` with oxc and derives the tape. `semantic` asks for the early errors as well.
///
/// A tape says whether it is a module, but not whether something else is a script or a CommonJS module. So a
/// script that has a `return` at the top level is judged as CommonJS.
pub fn derive(input: &Input, t: &Tape, goal: Goal, semantic: bool) -> Truth {
    let truth = derive_as(input, t, goal, semantic);
    if goal == Goal::Script && truth.errors.iter().any(|e| e.message.contains("A 'return' statement can only be used")) {
        return derive_as(input, t, Goal::CommonJs, semantic);
    }
    truth
}

fn derive_as(input: &Input, t: &Tape, goal: Goal, semantic: bool) -> Truth {
    with_ast(input, goal, |ret| {
        let mut truth = Truth {
            fatal: ret.fatal_error,
            errors: messages(&ret.diagnostics),
            semantic: Vec::new(),
            role: Vec::new(),
            link: Vec::new(),
            complaints: Vec::new(),
            statements: Vec::new(),
        };
        if ret.fatal_error {
            return truth;
        }
        if semantic {
            let s = SemanticBuilder::new().with_check_syntax_error(true).build(&ret.program);
            truth.semantic = messages(&s.diagnostics);
        }
        let mut w = Walk::new(t, input.len);
        w.program(&ret.program);
        truth.statements = std::mem::take(&mut w.statements);
        (truth.role, truth.link, truth.complaints) = w.finish();
        truth
    })
}

/// Runs `f` on what oxc_parser returns for `input`.
pub fn with_ast<R>(input: &Input, goal: Goal, f: impl FnOnce(&ParserReturn) -> R) -> R {
    let allocator = Allocator::default();
    let text = std::str::from_utf8(&input.bytes[..input.len]).expect("source is UTF-8");
    let options = ParseOptions { preserve_parens: true, ..ParseOptions::default() };
    let ret = Oxc::new(&allocator, text, goal.source_type()).with_options(options).parse();
    f(&ret)
}

/// The first place where oxc's own lexer, driven by its parser, cuts tokens differently from the tape, as a
/// byte offset. Only meaningful if oxc_parser did not give up.
pub fn token_mismatch(input: &Input, tokens: &Tokens, goal: Goal) -> Option<u32> {
    let allocator = Allocator::default();
    let text = std::str::from_utf8(&input.bytes[..input.len]).expect("source is UTF-8");
    let ret = Oxc::new(&allocator, text, goal.source_type()).with_config(TokensParserConfig).parse();
    let mut mine = &tokens.spans()[..tokens.token_count()];
    if !mine.is_empty() && tokens.kinds()[0] as u8 == k::Hashbang {
        mine = &mine[1..]; // oxc_parser keeps it apart
    }
    let theirs: Vec<Span> = ret.tokens.iter().map(|t| Span::new(t.start(), t.end())).filter(|s| s.start < s.end).collect();
    for (a, b) in mine.iter().zip(&theirs) {
        if a != b {
            return Some(a.start.min(b.start));
        }
    }
    (mine.len() != theirs.len() && !ret.fatal_error).then(|| mine.last().map_or(0, |s| s.end))
}

/// One token a parser got wrong.
pub struct Diff {
    pub token: usize,
    pub want: (u8, u32),
    pub got: (u8, u32),
}

/// Reads the links of a tape that parser `p` wrote, for tokens whose (normalized) role is in `HAS_LINK`.
pub struct Links<'a> {
    p: &'a dyn Parser,
    t: &'a Tape<'a>,
    out: &'a Out,
    tree: Option<Tree<'a>>,
}

impl<'a> Links<'a> {
    pub fn new(p: &'a dyn Parser, t: &'a Tape<'a>, out: &'a Out) -> Self {
        let tree = p.lanes().map(|(depth, level)| Tree { t, role: &out.role, link: &out.link, depth, level });
        Self { p, t, out, tree }
    }
    /// The link of token `i`: from the parser's own tape if it has one, stored, or derived from the depth and
    /// level lanes. `None` if a lean tape comes without lanes, as from `rdl`.
    pub fn of(&self, i: usize, role: u8) -> Option<usize> {
        if let Some(l) = self.p.full_link(self.t, self.out, i) {
            return Some(l);
        }
        if !self.p.lean() || LEAN_LINK[role as usize] {
            return Some(self.out.link[i] as usize);
        }
        self.tree.as_ref().map(|x| x.full_link(i))
    }
}

/// Compares what parser `p` wrote with the truth, links as far as the tape says anything about them.
pub fn compare(truth: &Truth, t: &Tape, p: &dyn Parser, out: &Out) -> Vec<Diff> {
    let links = Links::new(p, t, out);
    let mut v = Vec::new();
    for i in 0..t.n {
        let (want, got) = (truth.role[i], NORM[out.role[i] as usize]);
        let link = if got == want && HAS_LINK[want as usize] { links.of(i, want).map_or(truth.link[i], |l| l as u32) } else { 0 };
        if got != want || HAS_LINK[want as usize] && link != truth.link[i] {
            v.push(Diff { token: i, want: (want, truth.link[i]), got: (got, link) });
        }
    }
    v
}

/// The commas of one bracketed list, element by element.
struct List {
    /// Where the next element starts.
    pos: usize,
    comma: Option<usize>,
}

struct Walk<'t> {
    t: &'t Tape<'t>,
    /// Byte offset -> number of the first token that starts there or behind it.
    first: Vec<u32>,
    role: Vec<u8>,
    link: Vec<u32>,
    bad: Vec<String>,
    statements: Vec<Stmt>,
    ctx: u8,
}

const STRING: &[u8] = &[k::String, k::StringCooked];
const NUMBER: &[u8] = &[k::Number, k::Decimal, k::Float, k::Binary, k::Octal, k::Hex];
const NOSUB: &[u8] = &[k::TemplateNoSub, k::TemplateNoSubCooked];
const HEAD_PART: &[u8] = &[k::TemplateHead, k::TemplateHeadCooked];
const MID_PART: &[u8] = &[k::TemplateMiddle, k::TemplateMiddleCooked];
const TAIL_PART: &[u8] = &[k::TemplateTail, k::TemplateTailCooked];
const PRIVATE: &[u8] = &[k::PrivateIdent, k::PrivateIdentEscaped];
/// Any identifier or keyword; which keywords may be names where is for oxc to say.
const WORD: &[u8] = &[];

impl<'t> Walk<'t> {
    fn new(t: &'t Tape<'t>, len: usize) -> Self {
        let mut first = vec![t.n as u32; len + 2];
        let mut i = t.n;
        for off in (0..len + 2).rev() {
            while i > 0 && t.spans[i - 1].start as usize >= off {
                i -= 1;
            }
            first[off] = i as u32;
        }
        Self { t, first, role: vec![UNSET; t.n], link: vec![NOLINK; t.n], bad: Vec::new(), statements: Vec::new(), ctx: 0 }
    }

    fn finish(mut self) -> (Vec<u8>, Vec<u32>, Vec<String>) {
        for i in 0..self.t.n {
            if self.role[i] == UNSET {
                self.complain(i, "no node of the AST claims this token");
            } else if HAS_LINK[self.role[i] as usize] && self.link[i] == NOLINK {
                self.complain(i, "no link");
            }
        }
        (self.role, self.link, self.bad)
    }

    #[cold]
    fn complain(&mut self, i: usize, why: &str) {
        if self.bad.len() < 20 {
            let text = if i < self.t.n { self.t.text(i) } else { "<end>" };
            self.bad.push(format!("token {i} `{}`: {why}", text.chars().take(20).collect::<String>()));
        }
    }

    // --- offsets to tokens ---

    /// The token that starts at byte `off`.
    fn at(&mut self, off: u32) -> usize {
        let i = self.first[off as usize] as usize;
        if i >= self.t.n || self.t.spans[i].start != off {
            self.complain(i, &format!("a node starts at byte {off}, where no token starts"));
        }
        i
    }

    /// The first token behind byte `off`, which must be the end of a token.
    fn after(&mut self, off: u32) -> usize {
        let i = self.first[off as usize] as usize;
        if i == 0 || self.t.spans[i - 1].end != off {
            self.complain(i, &format!("a node ends at byte {off}, where no token ends"));
        }
        i
    }

    fn start(&mut self, x: &impl GetSpan) -> usize {
        self.at(x.span().start)
    }

    fn end(&mut self, x: &impl GetSpan) -> usize {
        self.after(x.span().end)
    }

    // --- roles and links ---

    fn is(&self, i: usize, kinds: &[u8]) -> bool {
        i < self.t.n
            && if kinds.is_empty() {
                let k = self.t.kinds[i];
                k == k::Ident || k == k::IdentEscaped || k >= k::KwBreak && k != k::Invalid
            } else {
                kinds.contains(&self.t.kinds[i])
            }
    }

    /// Token `i` is of one of `kinds` and plays `role`.
    fn set(&mut self, i: usize, kinds: &[u8], role: u8) {
        if !self.is(i, kinds) {
            self.complain(i, &format!("the AST wants {} here", NAMES[role as usize]));
        } else if self.role[i] != UNSET {
            self.complain(i, &format!("is {} and {}", NAMES[self.role[i] as usize], NAMES[role as usize]));
        } else {
            self.role[i] = role;
        }
    }

    fn link(&mut self, i: usize, to: usize) {
        if i < self.t.n {
            if self.link[i] != NOLINK {
                self.complain(i, "linked twice");
            }
            self.link[i] = to as u32;
        }
    }

    fn set_to(&mut self, i: usize, kinds: &[u8], role: u8, to: usize) {
        self.set(i, kinds, role);
        self.link(i, to);
    }

    fn pair(&mut self, open: usize, close: usize, role: u8) {
        let kinds = match role {
            BLOCK | FNBODY | CLASS_BODY | SWITCH_BODY | STATIC_BLOCK | OBJECT | OBJECT_BIND | OBJECT_TGT | IMPORT_SPECS | EXPORT_SPECS | ATTRS => {
                [k::LBrace, k::RBrace]
            }
            INDEX | ARRAY | ARRAY_BIND | ARRAY_TGT | COMPUTED => [k::LBracket, k::RBracket],
            _ => [k::LParen, k::RParen],
        };
        self.set_to(open, &kinds[..1], role, close);
        self.set_to(close, &kinds[1..], CLOSE, open);
    }

    /// The `;` of a statement whose last other token is `p - 1` and that ends at `end`.
    fn semi(&mut self, p: usize, end: usize) {
        if end == p + 1 {
            self.set(p, &[k::Semi], SEMI);
        } else if end != p {
            self.complain(p, "between a statement and its end");
        }
    }

    fn list(open: usize) -> List {
        List { pos: open + 1, comma: None }
    }

    /// An element of `l` ended at `end`.
    fn element(&mut self, l: &mut List, end: usize) {
        if let Some(c) = l.comma.take() {
            self.link(c, end);
        }
        l.pos = end;
        if self.is(end, &[k::Comma]) {
            self.set(end, &[k::Comma], SEP);
            l.comma = Some(end);
            l.pos = end + 1;
        }
    }

    /// `l` is over; a comma in front of the closer has an empty element behind it.
    fn end_list(&mut self, l: List, close: usize) {
        if let Some(c) = l.comma {
            self.link(c, close);
        }
        if l.pos != close {
            self.complain(l.pos, "between the last element of a list and its closer");
        }
    }

    // --- statements ---

    fn program(&mut self, p: &Program) {
        if p.hashbang.is_some() {
            self.set(0, &[k::Hashbang], HASHBANG);
        }
        self.directives(&p.directives);
        self.statements(&p.body);
    }

    fn directives(&mut self, v: &[Directive]) {
        for d in v {
            let (i, e) = (self.start(d), self.end(d));
            self.set(i, STRING, LIT);
            self.semi(i + 1, e);
        }
    }

    fn statements(&mut self, v: &[Statement]) {
        for s in v {
            self.statement(s);
        }
    }

    fn block(&mut self, b: &BlockStatement) {
        let (i, e) = (self.start(b), self.end(b));
        self.pair(i, e - 1, BLOCK);
        self.statements(&b.body);
    }

    fn body(&mut self, b: &FunctionBody, wait: bool, generator: bool) {
        let (i, e) = (self.start(b), self.end(b));
        self.pair(i, e - 1, FNBODY);
        let ctx = std::mem::replace(&mut self.ctx, IN_FUNCTION | if wait { IN_ASYNC } else { 0 } | if generator { IN_GENERATOR } else { 0 });
        self.directives(&b.directives);
        self.statements(&b.statements);
        self.ctx = ctx;
    }

    /// `( expression )` at `open`; returns the token behind it.
    fn head(&mut self, open: usize, x: &Expression) -> usize {
        let e = self.end(x);
        self.pair(open, e, HEAD);
        self.expression(x);
        e + 1
    }

    fn jump(&mut self, i: usize, e: usize, kind: u8, role: u8, label: Option<&LabelIdentifier>) {
        self.set_to(i, &[kind], role, e);
        if let Some(l) = label {
            let j = self.start(l);
            self.set(j, WORD, LABEL);
            self.semi(j + 1, e);
        } else {
            self.semi(i + 1, e);
        }
    }

    fn statement(&mut self, s: &Statement) {
        let (i, e) = (self.start(s), self.end(s));
        self.statements.push(Stmt { start: i as u32, end: e as u32, ctx: self.ctx });
        match s {
            Statement::BlockStatement(b) => self.block(b),
            Statement::EmptyStatement(_) => {
                self.set(i, &[k::Semi], EMPTY);
                if e != i + 1 {
                    self.complain(i, "empty statement of several tokens");
                }
            }
            Statement::ExpressionStatement(x) => {
                self.expression(&x.expression);
                let p = self.end(&x.expression);
                self.semi(p, e);
            }
            Statement::BreakStatement(x) => self.jump(i, e, k::KwBreak, BREAK, x.label.as_ref()),
            Statement::ContinueStatement(x) => self.jump(i, e, k::KwContinue, CONTINUE, x.label.as_ref()),
            Statement::DebuggerStatement(_) => self.jump(i, e, k::KwDebugger, DEBUGGER, None),
            Statement::ReturnStatement(x) => {
                self.set_to(i, &[k::KwReturn], RETURN, e);
                let mut p = i + 1;
                if let Some(a) = &x.argument {
                    self.expression(a);
                    p = self.end(a);
                }
                self.semi(p, e);
            }
            Statement::ThrowStatement(x) => {
                self.set_to(i, &[k::KwThrow], THROW, e);
                self.expression(&x.argument);
                let p = self.end(&x.argument);
                self.semi(p, e);
            }
            Statement::IfStatement(x) => {
                self.set_to(i, &[k::KwIf], IF, e);
                self.head(i + 1, &x.test);
                self.statement(&x.consequent);
                if let Some(a) = &x.alternate {
                    let p = self.end(&x.consequent);
                    let to = self.end(a);
                    self.set_to(p, &[k::KwElse], ELSE, to);
                    self.statement(a);
                }
            }
            Statement::WhileStatement(x) => {
                self.set_to(i, &[k::KwWhile], WHILE, e);
                self.head(i + 1, &x.test);
                self.statement(&x.body);
            }
            Statement::DoWhileStatement(x) => {
                self.set_to(i, &[k::KwDo], DO, e);
                self.statement(&x.body);
                let w = self.end(&x.body);
                self.set_to(w, &[k::KwWhile], DO_WHILE, e);
                let p = self.head(w + 1, &x.test);
                self.semi(p, e);
            }
            Statement::WithStatement(x) => {
                self.set_to(i, &[k::KwWith], WITH, e);
                self.head(i + 1, &x.object);
                self.statement(&x.body);
            }
            Statement::LabeledStatement(x) => {
                self.set(i, WORD, LABEL);
                self.set_to(i + 1, &[k::Colon], LABEL_COLON, e);
                self.statement(&x.body);
            }
            Statement::TryStatement(x) => {
                self.set_to(i, &[k::KwTry], TRY, e);
                self.block(&x.block);
                if let Some(c) = &x.handler {
                    let (j, to) = (self.start(&**c), self.end(&**c));
                    self.set_to(j, &[k::KwCatch], CATCH, to);
                    if let Some(p) = &c.param {
                        let q = self.binding(j + 2, &p.pattern);
                        self.pair(j + 1, q, CATCH_HEAD);
                    }
                    self.block(&c.body);
                }
                if let Some(f) = &x.finalizer {
                    let j = self.start(&**f) - 1;
                    let to = self.end(&**f);
                    self.set_to(j, &[k::KwFinally], FINALLY, to);
                    self.block(f);
                }
            }
            Statement::SwitchStatement(x) => {
                self.set_to(i, &[k::KwSwitch], SWITCH, e);
                let open = self.head(i + 1, &x.discriminant);
                self.pair(open, e - 1, SWITCH_BODY);
                for c in &x.cases {
                    let (j, to) = (self.start(c), self.end(c));
                    let colon = if let Some(test) = &c.test {
                        self.set_to(j, &[k::KwCase], CASE, to);
                        self.expression(test);
                        self.end(test)
                    } else {
                        self.set_to(j, &[k::KwDefault], DEFAULT_CASE, to);
                        j + 1
                    };
                    self.set(colon, &[k::Colon], CASE_COLON);
                    self.statements(&c.consequent);
                }
            }
            Statement::ForStatement(x) => {
                self.set_to(i, &[k::KwFor], FOR, e);
                let mut p = i + 2;
                match &x.init {
                    Some(ForStatementInit::VariableDeclaration(d)) => p = self.variables(d, false),
                    Some(x @ match_expression!(ForStatementInit)) => {
                        self.expression(x.to_expression());
                        p = self.end(x);
                    }
                    None => {}
                }
                self.set(p, &[k::Semi], FOR_SEMI);
                p += 1;
                if let Some(x) = &x.test {
                    self.expression(x);
                    p = self.end(x);
                }
                self.set(p, &[k::Semi], FOR_SEMI);
                p += 1;
                if let Some(x) = &x.update {
                    self.expression(x);
                    p = self.end(x);
                }
                self.pair(i + 1, p, FOR_HEAD);
                self.statement(&x.body);
            }
            Statement::ForInStatement(x) => self.for_iter(i, e, false, &x.left, None, &x.right, &x.body),
            Statement::ForOfStatement(x) => self.for_iter(i, e, x.r#await, &x.left, Some(()), &x.right, &x.body),
            match_declaration!(Statement) => {
                self.declaration(s.to_declaration());
            }
            match_module_declaration!(Statement) => self.module_declaration(s.to_module_declaration()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn for_iter(&mut self, i: usize, e: usize, wait: bool, left: &ForStatementLeft, of: Option<()>, right: &Expression, body: &Statement) {
        self.set_to(i, &[k::KwFor], FOR, e);
        let mut open = i + 1;
        if wait {
            self.set(open, &[k::KwAwait], FOR_AWAIT);
            open += 1;
        }
        let p = match left {
            ForStatementLeft::VariableDeclaration(d) => self.variables(d, false),
            x @ match_assignment_target!(ForStatementLeft) => self.target(open + 1, x.to_assignment_target()),
        };
        let to = self.end(right);
        if of.is_some() {
            self.set_to(p, &[k::KwOf], FOR_OF, to);
        } else {
            self.set_to(p, &[k::KwIn], FOR_IN, to);
        }
        self.expression(right);
        self.pair(open, to, FOR_HEAD);
        self.statement(body);
    }

    /// Returns the token behind the declaration.
    fn declaration(&mut self, d: &Declaration) -> usize {
        match d {
            Declaration::VariableDeclaration(d) => self.variables(d, true),
            Declaration::FunctionDeclaration(f) => self.function(f),
            Declaration::ClassDeclaration(c) => self.class(c),
            Declaration::TSTypeAliasDeclaration(_)
            | Declaration::TSInterfaceDeclaration(_)
            | Declaration::TSEnumDeclaration(_)
            | Declaration::TSExternalModuleDeclaration(_)
            | Declaration::TSNamespaceDeclaration(_)
            | Declaration::TSGlobalDeclaration(_)
            | Declaration::TSImportEqualsDeclaration(_) => self.foreign(d),
        }
    }

    /// TypeScript, JSX and proposals: not covered.
    fn foreign(&mut self, x: &impl GetSpan) -> usize {
        let i = self.start(x);
        self.complain(i, FOREIGN);
        self.end(x)
    }

    fn decorators(&mut self, v: &[Decorator]) {
        if let Some(x) = v.first() {
            self.foreign(x);
        }
    }

    /// `statement` is false in the head of a `for`, where the `;` is not part of the declaration.
    fn variables(&mut self, d: &VariableDeclaration, statement: bool) -> usize {
        let (i, e) = (self.start(d), self.end(d));
        let kind = match d.kind {
            VariableDeclarationKind::Var => k::KwVar,
            VariableDeclarationKind::Let => k::KwLet,
            VariableDeclarationKind::Const => k::KwConst,
            VariableDeclarationKind::Using | VariableDeclarationKind::AwaitUsing => return self.foreign(d),
        };
        self.set_to(i, &[kind], VAR, e);
        let mut p = i + 1;
        for (at, x) in d.declarations.iter().enumerate() {
            let comma = p;
            if at > 0 {
                p += 1;
            }
            p = self.binding(p, &x.id);
            if let Some(init) = &x.init {
                let to = self.end(init);
                self.set_to(p, &[k::Eq], INIT, to);
                self.expression(init);
                p = to;
            }
            if at > 0 {
                self.set_to(comma, &[k::Comma], DSEP, p);
            }
        }
        if statement {
            self.semi(p, e);
        } else if p != e {
            self.complain(p, "between a declaration and its end");
        }
        e
    }

    // --- modules ---

    fn module_name(&mut self, i: usize, n: &ModuleExportName, role: u8) {
        let kinds = if matches!(n, ModuleExportName::StringLiteral(_)) { STRING } else { WORD };
        if self.start(n) != i {
            self.complain(i, "in front of a specifier's name");
        }
        self.set(i, kinds, role);
    }

    /// `from "source" with {..};`, `p` at the source, up to the end `e` of the declaration.
    fn source(&mut self, p: usize, s: &StringLiteral, with: Option<&WithClause>, e: usize) {
        if self.start(s) != p {
            self.complain(p, "in front of a module specifier");
        }
        self.set(p, STRING, SOURCE);
        let mut p = p + 1;
        if let Some(w) = with {
            // The node starts at the `{`.
            let to = self.end(w);
            if self.start(w) != p + 1 {
                self.complain(p, "in front of import attributes");
            }
            self.set_to(p, &[k::KwWith], WITH, to);
            self.pair(p + 1, to - 1, ATTRS);
            let mut l = Self::list(p + 1);
            for a in &w.with_entries {
                let j = l.pos;
                let kinds = if matches!(a.key, ImportAttributeKey::StringLiteral(_)) { STRING } else { WORD };
                self.set(j, kinds, KEY);
                self.set_to(j + 1, &[k::Colon], PROP_COLON, j + 3);
                self.set(j + 2, STRING, LIT);
                self.element(&mut l, j + 3);
            }
            self.end_list(l, to - 1);
            p = to;
        }
        self.semi(p, e);
    }

    fn module_declaration(&mut self, d: &ModuleDeclaration) {
        let (i, e) = (self.start(d), self.end(d));
        match d {
            ModuleDeclaration::ImportDeclaration(x) => {
                self.set_to(i, &[k::KwImport], IMPORT, e);
                if x.phase.is_some() {
                    self.complain(i, FOREIGN);
                }
                let mut p = i + 1;
                if let Some(v) = &x.specifiers {
                    let mut v = v.iter().peekable();
                    if let Some(ImportDeclarationSpecifier::ImportDefaultSpecifier(_)) = v.peek() {
                        v.next();
                        self.set(p, WORD, BIND);
                        p += 1;
                        if self.is(p, &[k::Comma]) {
                            self.set_to(p, &[k::Comma], SEP, p + 1);
                            p += 1;
                        }
                    }
                    if let Some(ImportDeclarationSpecifier::ImportNamespaceSpecifier(_)) = v.peek() {
                        v.next();
                        self.set(p, &[k::Star], STAR);
                        self.set(p + 1, &[k::KwAs], AS);
                        self.set(p + 2, WORD, BIND);
                        p += 3;
                    } else if self.is(p, &[k::LBrace]) {
                        let open = p;
                        let mut l = Self::list(open);
                        for s in v.by_ref() {
                            let j = l.pos;
                            let ImportDeclarationSpecifier::ImportSpecifier(s) = s else {
                                self.complain(j, "unexpected specifier");
                                continue;
                            };
                            if s.imported.span() == s.local.span {
                                self.module_name(j, &s.imported, SHORT_BIND);
                                self.element(&mut l, j + 1);
                            } else {
                                self.module_name(j, &s.imported, IMPORTED);
                                self.set(j + 1, &[k::KwAs], AS);
                                self.set(j + 2, WORD, BIND);
                                self.element(&mut l, j + 3);
                            }
                        }
                        p = l.pos;
                        self.pair(open, p, IMPORT_SPECS);
                        self.end_list(l, p);
                        p += 1;
                    }
                    if v.next().is_some() {
                        self.complain(p, "specifiers left over");
                    }
                    self.set(p, &[k::KwFrom], FROM);
                    p += 1;
                }
                self.source(p, &x.source, x.with_clause.as_deref(), e);
            }
            ModuleDeclaration::ExportAllDeclaration(x) => {
                self.set_to(i, &[k::KwExport], EXPORT, e);
                self.set(i + 1, &[k::Star], STAR);
                let mut p = i + 2;
                if let Some(n) = &x.exported {
                    self.set(p, &[k::KwAs], AS);
                    self.module_name(p + 1, n, EXPORTED);
                    p += 2;
                }
                self.set(p, &[k::KwFrom], FROM);
                self.source(p + 1, &x.source, x.with_clause.as_deref(), e);
            }
            ModuleDeclaration::ExportDefaultDeclaration(x) => {
                self.set_to(i, &[k::KwExport], EXPORT, e);
                self.set(i + 1, &[k::KwDefault], EXPORT_DEFAULT);
                let p = match &x.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) => self.function(f),
                    ExportDefaultDeclarationKind::ClassDeclaration(c) => self.class(c),
                    ExportDefaultDeclarationKind::TSInterfaceDeclaration(x) => self.foreign(&**x),
                    x @ match_expression!(ExportDefaultDeclarationKind) => {
                        self.expression(x.to_expression());
                        self.end(x)
                    }
                };
                self.semi(p, e);
            }
            ModuleDeclaration::ExportDeclaration(x) => {
                self.set_to(i, &[k::KwExport], EXPORT, e);
                let p = self.declaration(&x.declaration);
                if p != e {
                    self.complain(p, "between a declaration and the end of its export");
                }
            }
            ModuleDeclaration::ExportNamedDeclaration(x) => {
                self.set_to(i, &[k::KwExport], EXPORT, e);
                let p = self.export_specifiers(i + 1, &x.specifiers);
                self.semi(p, e);
            }
            ModuleDeclaration::ExportFromDeclaration(x) => {
                self.set_to(i, &[k::KwExport], EXPORT, e);
                let p = self.export_specifiers(i + 1, &x.specifiers);
                self.set(p, &[k::KwFrom], FROM);
                self.source(p + 1, &x.source, x.with_clause.as_deref(), e);
            }
            ModuleDeclaration::TSExportAssignment(_) | ModuleDeclaration::TSNamespaceExportDeclaration(_) => {
                self.foreign(d);
            }
        }
    }

    fn export_specifiers(&mut self, open: usize, v: &[ExportSpecifier]) -> usize {
        let mut l = Self::list(open);
        for s in v {
            let j = l.pos;
            if s.local.span() == s.exported.span() {
                self.module_name(j, &s.local, SHORT);
                self.element(&mut l, j + 1);
            } else {
                self.module_name(j, &s.local, REF);
                self.set(j + 1, &[k::KwAs], AS);
                self.module_name(j + 2, &s.exported, EXPORTED);
                self.element(&mut l, j + 3);
            }
        }
        let close = l.pos;
        self.pair(open, close, EXPORT_SPECS);
        self.end_list(l, close);
        close + 1
    }

    // --- functions and classes ---

    fn function(&mut self, f: &Function) -> usize {
        let (i, e) = (self.start(f), self.end(f));
        let mut p = i;
        if f.r#async {
            self.set(p, &[k::KwAsync], ASYNC);
            p += 1;
        }
        let role = match f.r#type {
            FunctionType::FunctionDeclaration => FN_DECL,
            FunctionType::FunctionExpression => FN_EXPR,
            FunctionType::TSDeclareFunction | FunctionType::TSEmptyBodyFunctionExpression => return self.foreign(f),
        };
        self.set_to(p, &[k::KwFunction], role, e);
        p += 1;
        if f.generator {
            self.set(p, &[k::Star], FN_STAR);
            p += 1;
        }
        if let Some(id) = &f.id {
            if self.start(id) != p {
                self.complain(p, "in front of a function's name");
            }
            self.set(p, WORD, BIND);
            p += 1;
        }
        self.parameters_and_body(p, f)
    }

    /// `(..) {..}` at `open`; returns the token behind it.
    fn parameters_and_body(&mut self, open: usize, f: &Function) -> usize {
        let p = self.parameters(open, &f.params, PARAMS);
        let Some(b) = &f.body else { return self.foreign(f) };
        if self.start(&**b) != p {
            self.complain(p, "in front of a function body");
        }
        self.body(b, f.r#async, f.generator);
        self.end(&**b)
    }

    fn parameters(&mut self, open: usize, v: &FormalParameters, role: u8) -> usize {
        let mut l = Self::list(open);
        for x in &v.items {
            let mut e = self.binding(l.pos, &x.pattern);
            if let Some(init) = &x.initializer {
                e = self.default(e, init);
            }
            self.element(&mut l, e);
        }
        if let Some(r) = &v.rest {
            let e = self.rest_binding(l.pos, &r.rest);
            self.element(&mut l, e);
        }
        let close = l.pos;
        self.pair(open, close, role);
        self.end_list(l, close);
        close + 1
    }

    /// `= init` at `p`.
    fn default(&mut self, p: usize, init: &Expression) -> usize {
        let e = self.end(init);
        self.set_to(p, &[k::Eq], DEFAULT, e);
        self.expression(init);
        e
    }

    fn class(&mut self, c: &Class) -> usize {
        let (i, e) = (self.start(c), self.end(c));
        self.set_to(i, &[k::KwClass], if c.r#type == ClassType::ClassDeclaration { CLASS_DECL } else { CLASS_EXPR }, e);
        let mut p = i + 1;
        if c.id.is_some() {
            self.set(p, WORD, BIND);
            p += 1;
        }
        self.decorators(&c.decorators);
        if let Some(h) = &c.heritage {
            let to = self.end(&h.expression);
            self.set_to(p, &[k::KwExtends], EXTENDS, to);
            self.expression(&h.expression);
            p = to;
        }
        if self.start(&*c.body) != p {
            self.complain(p, "in front of a class body");
        }
        self.pair(p, e - 1, CLASS_BODY);
        p += 1;
        for m in &c.body.body {
            p = self.empty(p, m.span().start);
            let to = self.end(m);
            let q = match m {
                ClassElement::StaticBlock(b) => {
                    self.set(p, &[k::KwStatic], STATIC);
                    self.pair(p + 1, to - 1, STATIC_BLOCK);
                    let ctx = std::mem::replace(&mut self.ctx, 0);
                    self.statements(&b.body);
                    self.ctx = ctx;
                    to
                }
                ClassElement::MethodDefinition(m) => {
                    self.decorators(&m.decorators);
                    if m.r#static {
                        self.set(p, &[k::KwStatic], STATIC);
                        p += 1;
                    }
                    let (get, set) = (m.kind == MethodDefinitionKind::Get, m.kind == MethodDefinitionKind::Set);
                    self.method(p, get, set, &m.key, &m.value)
                }
                ClassElement::PropertyDefinition(m) => {
                    self.decorators(&m.decorators);
                    if m.r#static {
                        self.set(p, &[k::KwStatic], STATIC);
                        p += 1;
                    }
                    let mut q = self.key(p, &m.key);
                    if let Some(v) = &m.value {
                        let to = self.end(v);
                        self.set_to(q, &[k::Eq], FIELD, to);
                        self.expression(v);
                        q = to;
                    }
                    self.semi(q, to);
                    to
                }
                ClassElement::AccessorProperty(_) | ClassElement::TSIndexSignature(_) => self.foreign(m),
            };
            if q != to {
                self.complain(q, "between a class member and its end");
            }
            p = to;
        }
        let close = c.body.span.end - 1;
        self.empty(p, close);
        e
    }

    /// The `;` between class members, from token `p` to byte `off`.
    fn empty(&mut self, mut p: usize, off: u32) -> usize {
        let e = self.at(off);
        while p < e {
            self.set(p, &[k::Semi], EMPTY);
            p += 1;
        }
        p
    }

    /// `async * key (..) {..}` at `p`; returns the token behind it.
    fn method(&mut self, mut p: usize, get: bool, set: bool, key: &PropertyKey, f: &Function) -> usize {
        if get || set {
            if self.t.text(p) != if get { "get" } else { "set" } {
                self.complain(p, "`get` or `set` expected");
            }
            self.set(p, &[k::Ident], if get { GET } else { SET });
            p += 1;
        }
        if f.r#async {
            self.set(p, &[k::KwAsync], ASYNC);
            p += 1;
        }
        if f.generator {
            self.set(p, &[k::Star], METHOD_STAR);
            p += 1;
        }
        let p = self.key(p, key);
        self.parameters_and_body(p, f)
    }

    /// A property name at `p`; returns the token behind it.
    fn key(&mut self, p: usize, x: &PropertyKey) -> usize {
        let kinds = match x {
            PropertyKey::StaticIdentifier(_) => WORD,
            PropertyKey::StaticStringLiteral(_) => STRING,
            PropertyKey::StaticNumericLiteral(_) => NUMBER,
            PropertyKey::StaticBigIntLiteral(_) => &[k::BigInt],
            PropertyKey::PrivateIdentifier(_) => PRIVATE,
            x @ match_expression!(PropertyKey) => {
                let e = self.end(x);
                self.pair(p, e, COMPUTED);
                self.expression(x.to_expression());
                return e + 1;
            }
        };
        if self.start(x) != p {
            self.complain(p, "in front of a property name");
        }
        self.set(p, kinds, KEY);
        p + 1
    }

    // --- patterns ---

    /// A binding pattern at `p`; returns the token behind it.
    fn binding(&mut self, p: usize, x: &BindingPattern) -> usize {
        if self.start(x) != p {
            self.complain(p, "in front of a binding");
        }
        match x {
            BindingPattern::BindingIdentifier(_) => {
                self.set(p, WORD, BIND);
                p + 1
            }
            BindingPattern::ObjectPattern(x) => {
                let e = self.end(&**x);
                self.pair(p, e - 1, OBJECT_BIND);
                let mut l = Self::list(p);
                for x in &x.properties {
                    let q = if x.shorthand {
                        self.set(l.pos, WORD, SHORT_BIND);
                        match &x.value {
                            BindingPattern::BindingIdentifier(_) => l.pos + 1,
                            BindingPattern::AssignmentPattern(a) if a.left.is_binding_identifier() => self.default(l.pos + 1, &a.right),
                            _ => {
                                self.complain(l.pos, "odd shorthand binding");
                                l.pos + 1
                            }
                        }
                    } else {
                        let colon = self.key(l.pos, &x.key);
                        let to = self.binding(colon + 1, &x.value);
                        self.set_to(colon, &[k::Colon], PROP_COLON, to);
                        to
                    };
                    self.element(&mut l, q);
                }
                if let Some(r) = &x.rest {
                    let q = self.rest_binding(l.pos, r);
                    self.element(&mut l, q);
                }
                self.end_list(l, e - 1);
                e
            }
            BindingPattern::ArrayPattern(x) => {
                let e = self.end(&**x);
                self.pair(p, e - 1, ARRAY_BIND);
                let mut l = Self::list(p);
                for x in &x.elements {
                    let q = match x {
                        ArrayPatternElement::Elision(_) => l.pos,
                        x @ match_binding_pattern!(ArrayPatternElement) => self.binding(l.pos, x.to_binding_pattern()),
                    };
                    self.element(&mut l, q);
                }
                if let Some(r) = &x.rest {
                    let q = self.rest_binding(l.pos, r);
                    self.element(&mut l, q);
                }
                self.end_list(l, e - 1);
                e
            }
            BindingPattern::AssignmentPattern(x) => {
                let q = self.binding(p, &x.left);
                self.default(q, &x.right)
            }
        }
    }

    fn rest_binding(&mut self, p: usize, r: &BindingRestElement) -> usize {
        let e = self.binding(p + 1, &r.argument);
        self.set_to(p, &[k::Ellipsis], REST, e);
        e
    }

    /// The parentheses around an assignment target, which the AST drops: `p` is the first token of the
    /// element, `core` the span of the target in it. Returns the tokens of the target and behind it all.
    fn unwrap_target(&mut self, p: usize, core: Span) -> (usize, usize) {
        let (i, e) = (self.at(core.start), self.after(core.end));
        if i < p {
            self.complain(p, "a target starts in front of its place");
            return (i, e);
        }
        for d in 0..i - p {
            self.pair(p + d, e + (i - p) - 1 - d, GROUP);
        }
        (i, e + (i - p))
    }

    /// An assignment target at `p`; returns the token behind it.
    fn target(&mut self, p: usize, x: &AssignmentTarget) -> usize {
        match x {
            x @ match_simple_assignment_target!(AssignmentTarget) => self.simple_target(p, x.to_simple_assignment_target()),
            x @ match_assignment_target_pattern!(AssignmentTarget) => {
                if self.start(x) != p {
                    self.complain(p, "in front of a pattern");
                }
                match x.to_assignment_target_pattern() {
                    AssignmentTargetPattern::ArrayAssignmentTarget(x) => self.array_target(p, x),
                    AssignmentTargetPattern::ObjectAssignmentTarget(x) => self.object_target(p, x),
                }
            }
        }
    }

    fn simple_target(&mut self, p: usize, x: &SimpleAssignmentTarget) -> usize {
        let (i, e) = self.unwrap_target(p, x.span());
        match x {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(_) => self.set(i, WORD, REF),
            x @ match_member_expression!(SimpleAssignmentTarget) => self.member(x.to_member_expression()),
            SimpleAssignmentTarget::TSAsExpression(_)
            | SimpleAssignmentTarget::TSSatisfiesExpression(_)
            | SimpleAssignmentTarget::TSNonNullExpression(_)
            | SimpleAssignmentTarget::TSTypeAssertion(_) => {
                self.foreign(x);
            }
        }
        e
    }

    fn target_with_default(&mut self, p: usize, x: &AssignmentTargetMaybeDefault) -> usize {
        match x {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(x) => {
                let q = self.target(p, &x.binding);
                self.default(q, &x.init)
            }
            x @ match_assignment_target!(AssignmentTargetMaybeDefault) => self.target(p, x.to_assignment_target()),
        }
    }

    fn rest_target(&mut self, p: usize, r: &AssignmentTargetRest) -> usize {
        let e = self.target(p + 1, &r.target);
        self.set_to(p, &[k::Ellipsis], REST, e);
        e
    }

    fn array_target(&mut self, p: usize, x: &ArrayAssignmentTarget) -> usize {
        let e = self.end(x);
        self.pair(p, e - 1, ARRAY_TGT);
        let mut l = Self::list(p);
        for x in &x.elements {
            let q = match x {
                ArrayAssignmentTargetElement::Elision(_) => l.pos,
                x @ match_assignment_target_maybe_default!(ArrayAssignmentTargetElement) => {
                    self.target_with_default(l.pos, x.to_assignment_target_maybe_default())
                }
            };
            self.element(&mut l, q);
        }
        if let Some(r) = &x.rest {
            let q = self.rest_target(l.pos, r);
            self.element(&mut l, q);
        }
        self.end_list(l, e - 1);
        e
    }

    fn object_target(&mut self, p: usize, x: &ObjectAssignmentTarget) -> usize {
        let e = self.end(x);
        self.pair(p, e - 1, OBJECT_TGT);
        let mut l = Self::list(p);
        for x in &x.properties {
            let q = match x {
                AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(x) => {
                    self.set(l.pos, WORD, SHORT);
                    match &x.init {
                        Some(init) => self.default(l.pos + 1, init),
                        None => l.pos + 1,
                    }
                }
                AssignmentTargetProperty::AssignmentTargetPropertyProperty(x) => {
                    let colon = self.key(l.pos, &x.name);
                    let to = self.target_with_default(colon + 1, &x.binding);
                    self.set_to(colon, &[k::Colon], PROP_COLON, to);
                    to
                }
            };
            self.element(&mut l, q);
        }
        if let Some(r) = &x.rest {
            let q = self.rest_target(l.pos, r);
            self.element(&mut l, q);
        }
        self.end_list(l, e - 1);
        e
    }

    // --- expressions ---

    fn single(&mut self, x: &impl GetSpan, kinds: &[u8], role: u8) {
        let i = self.start(x);
        if self.end(x) != i + 1 {
            self.complain(i, "one node, several tokens");
        }
        self.set(i, kinds, role);
    }

    fn arguments(&mut self, open: usize, close: usize, v: &[Argument], role: u8) {
        self.pair(open, close, role);
        let mut l = Self::list(open);
        for a in v {
            match a {
                Argument::SpreadElement(x) => self.spread(x),
                a @ match_expression!(Argument) => self.expression(a.to_expression()),
            }
            let e = self.end(a);
            self.element(&mut l, e);
        }
        self.end_list(l, close);
    }

    fn spread(&mut self, x: &SpreadElement) {
        let (i, e) = (self.start(x), self.end(x));
        self.set_to(i, &[k::Ellipsis], SPREAD, e);
        self.expression(&x.argument);
    }

    fn template(&mut self, x: &TemplateLiteral, head: u8, whole: u8) {
        let (i, e) = (self.start(x), self.end(x));
        if x.expressions.is_empty() {
            return self.single(x, NOSUB, whole);
        }
        self.set_to(i, HEAD_PART, head, e - 1);
        for (at, v) in x.expressions.iter().enumerate() {
            self.expression(v);
            let p = self.end(v);
            if at + 1 == x.expressions.len() {
                self.set_to(p, TAIL_PART, TPL_TAIL, i);
                if p != e - 1 {
                    self.complain(p, "between a template's tail and its end");
                }
            } else {
                let next = self.end(&x.expressions[at + 1]);
                self.set_to(p, MID_PART, TPL_MID, next);
            }
        }
    }

    fn call(&mut self, x: &CallExpression) {
        self.expression(&x.callee);
        let mut p = self.end(&x.callee);
        if x.optional {
            self.set(p, &[k::OptionalChain], QDOT);
            p += 1;
        }
        let e = self.end(x);
        self.arguments(p, e - 1, &x.arguments, CALL);
    }

    fn member(&mut self, x: &MemberExpression) {
        let object = x.object();
        self.expression(object);
        let mut p = self.end(object);
        let e = self.end(x);
        match x {
            MemberExpression::ComputedMemberExpression(x) => {
                if x.optional {
                    self.set(p, &[k::OptionalChain], QDOT);
                    p += 1;
                }
                self.pair(p, e - 1, INDEX);
                self.expression(&x.expression);
                if self.end(&x.expression) != e - 1 {
                    self.complain(p, "between an index and its bracket");
                }
            }
            MemberExpression::StaticMemberExpression(x) => {
                self.dot(p, x.optional);
                self.single(&x.property, WORD, NAME);
            }
            MemberExpression::PrivateFieldExpression(x) => {
                self.dot(p, x.optional);
                self.single(&x.field, PRIVATE, NAME);
            }
        }
    }

    fn dot(&mut self, p: usize, optional: bool) {
        if optional {
            self.set(p, &[k::OptionalChain], QDOT);
        } else {
            self.set(p, &[k::Dot], DOT);
        }
    }

    fn meta(&mut self, x: &impl GetSpan, kind: u8, name: &str) {
        let (i, e) = (self.start(x), self.end(x));
        self.set(i, &[kind], META);
        self.set(i + 1, &[k::Dot], DOT);
        self.set(i + 2, WORD, NAME);
        if e != i + 3 || self.t.text(i + 2) != name {
            self.complain(i, "odd meta property");
        }
    }

    fn binary(&mut self, x: &impl GetSpan, left: &Expression, operator: &str, right: &Expression) {
        self.expression(left);
        let p = self.end(left);
        let e = self.end(x);
        self.operator(p, operator, BIN, e);
        self.expression(right);
    }

    /// The operator token `text` at `p`.
    fn operator(&mut self, p: usize, text: &str, role: u8, to: usize) {
        if p >= self.t.n || self.t.text(p) != text {
            self.complain(p, &format!("the AST has operator {text} here"));
        } else {
            let kind = [self.t.kinds[p]];
            self.set_to(p, &kind, role, to);
        }
    }

    fn expression(&mut self, x: &Expression) {
        match x {
            Expression::BooleanLiteral(_) => self.single(x, &[k::KwTrue, k::KwFalse], LIT),
            Expression::NullLiteral(_) => self.single(x, &[k::KwNull], LIT),
            Expression::NumericLiteral(_) => self.single(x, NUMBER, LIT),
            Expression::BigIntLiteral(_) => self.single(x, &[k::BigInt], LIT),
            Expression::RegExpLiteral(_) => self.single(x, &[k::RegExp], LIT),
            Expression::StringLiteral(_) => self.single(x, STRING, LIT),
            Expression::TemplateLiteral(x) => self.template(x, TPL_HEAD, LIT),
            Expression::Identifier(_) => self.single(x, WORD, REF),
            Expression::Super(_) => self.single(x, &[k::KwSuper], SUPER),
            Expression::ThisExpression(_) => self.single(x, &[k::KwThis], THIS),
            Expression::ArrayExpression(x) => {
                let (i, e) = (self.start(&**x), self.end(&**x));
                self.pair(i, e - 1, ARRAY);
                let mut l = Self::list(i);
                for x in &x.elements {
                    let q = match x {
                        ArrayExpressionElement::Elision(_) => l.pos,
                        ArrayExpressionElement::SpreadElement(x) => {
                            self.spread(x);
                            self.end(&**x)
                        }
                        x @ match_expression!(ArrayExpressionElement) => {
                            self.expression(x.to_expression());
                            self.end(x)
                        }
                    };
                    self.element(&mut l, q);
                }
                self.end_list(l, e - 1);
            }
            Expression::ObjectExpression(x) => {
                let (i, e) = (self.start(&**x), self.end(&**x));
                self.pair(i, e - 1, OBJECT);
                let mut l = Self::list(i);
                for x in &x.properties {
                    let q = match x {
                        ObjectPropertyKind::SpreadProperty(x) => {
                            self.spread(x);
                            self.end(&**x)
                        }
                        ObjectPropertyKind::MethodProperty(x) => {
                            self.method(l.pos, x.kind == ObjectMethodKind::Get, x.kind == ObjectMethodKind::Set, &x.key, &x.value)
                        }
                        ObjectPropertyKind::ObjectProperty(x) if x.shorthand => {
                            self.single(&**x, WORD, SHORT);
                            l.pos + 1
                        }
                        ObjectPropertyKind::ObjectProperty(x) => {
                            let colon = self.key(l.pos, &x.key);
                            let to = self.end(&x.value);
                            self.set_to(colon, &[k::Colon], PROP_COLON, to);
                            self.expression(&x.value);
                            to
                        }
                    };
                    self.element(&mut l, q);
                }
                self.end_list(l, e - 1);
            }
            Expression::ArrowFunctionExpression(x) => {
                let (i, e) = (self.start(&**x), self.end(&**x));
                let mut p = i;
                if x.r#async {
                    self.set(p, &[k::KwAsync], ASYNC);
                    p += 1;
                }
                if self.is(p, &[k::LParen]) {
                    p = self.parameters(p, &x.params, ARROW_PARAMS);
                } else {
                    let one = x.params.items.len() == 1 && x.params.rest.is_none() && x.params.items[0].initializer.is_none();
                    if !one || !x.params.items[0].pattern.is_binding_identifier() {
                        self.complain(p, "odd parameter without parentheses");
                    }
                    self.set(p, WORD, BIND);
                    p += 1;
                }
                self.set_to(p, &[k::Arrow], ARROW, e);
                match &x.body {
                    ArrowFunctionBody::FunctionBody(b) => self.body(b, x.r#async, false),
                    b @ match_expression!(ArrowFunctionBody) => self.expression(b.to_expression()),
                }
            }
            Expression::AssignmentExpression(x) => {
                let (i, e) = (self.start(&**x), self.end(&**x));
                let p = self.target(i, &x.left);
                self.operator(p, x.operator.as_str(), ASSIGN, e);
                self.expression(&x.right);
            }
            Expression::AwaitExpression(x) => {
                let (i, e) = (self.start(&**x), self.end(&**x));
                self.set_to(i, &[k::KwAwait], AWAIT, e);
                self.expression(&x.argument);
            }
            Expression::BinaryExpression(x) => self.binary(&**x, &x.left, x.operator.as_str(), &x.right),
            Expression::LogicalExpression(x) => self.binary(&**x, &x.left, x.operator.as_str(), &x.right),
            Expression::PrivateInExpression(x) => {
                self.single(&x.left, PRIVATE, NAME);
                let p = self.end(&x.left);
                let e = self.end(&**x);
                self.set_to(p, &[k::KwIn], BIN, e);
                self.expression(&x.right);
            }
            Expression::CallExpression(x) => self.call(x),
            Expression::ChainExpression(x) => match &x.expression {
                ChainElement::CallExpression(x) => self.call(x),
                x @ match_member_expression!(ChainElement) => self.member(x.to_member_expression()),
                ChainElement::TSNonNullExpression(x) => {
                    self.foreign(&**x);
                }
            },
            match_member_expression!(Expression) => self.member(x.to_member_expression()),
            Expression::ClassExpression(x) => {
                self.class(x);
            }
            Expression::FunctionExpression(x) => {
                self.function(x);
            }
            Expression::ConditionalExpression(x) => {
                self.expression(&x.test);
                let (q, c, e) = (self.end(&x.test), self.end(&x.consequent), self.end(&**x));
                self.set_to(q, &[k::Question], COND_Q, c);
                self.expression(&x.consequent);
                self.set_to(c, &[k::Colon], COND_C, e);
                self.expression(&x.alternate);
            }
            Expression::ImportExpression(x) => {
                let (i, e) = (self.start(&**x), self.end(&**x));
                self.set(i, &[k::KwImport], IMPORT_CALL);
                if x.phase.is_some() {
                    self.complain(i, FOREIGN);
                }
                self.pair(i + 1, e - 1, CALL);
                let mut l = Self::list(i + 1);
                for x in std::iter::once(&x.source).chain(&x.options) {
                    self.expression(x);
                    let e = self.end(x);
                    self.element(&mut l, e);
                }
                self.end_list(l, e - 1);
            }
            Expression::NewExpression(x) => {
                let (i, e) = (self.start(&**x), self.end(&**x));
                self.set_to(i, &[k::KwNew], NEW, e);
                self.expression(&x.callee);
                let p = self.end(&x.callee);
                if p < e {
                    self.arguments(p, e - 1, &x.arguments, NEWARGS);
                }
            }
            Expression::ParenthesizedExpression(x) => {
                let (i, e) = (self.start(&**x), self.end(&**x));
                self.pair(i, e - 1, GROUP);
                self.expression(&x.expression);
            }
            Expression::SequenceExpression(x) => {
                for (at, v) in x.expressions.iter().enumerate() {
                    if at > 0 {
                        let (p, to) = (self.end(&x.expressions[at - 1]), self.end(v));
                        self.set_to(p, &[k::Comma], SEQ, to);
                    }
                    self.expression(v);
                }
            }
            Expression::TaggedTemplateExpression(x) => {
                self.expression(&x.tag);
                self.template(&x.quasi, TAG_HEAD, TAGGED);
            }
            Expression::UnaryExpression(x) => {
                let (i, e) = (self.start(&**x), self.end(&**x));
                self.operator(i, x.operator.as_str(), UNARY, e);
                self.expression(&x.argument);
            }
            Expression::UpdateExpression(x) => {
                let (i, e) = (self.start(&**x), self.end(&**x));
                if x.prefix {
                    self.operator(i, x.operator.as_str(), PREFIX, e);
                    self.simple_target(i + 1, &x.argument);
                } else {
                    let p = self.simple_target(i, &x.argument);
                    self.operator(p, x.operator.as_str(), POSTFIX, e);
                    if p + 1 != e {
                        self.complain(p, "between a postfix operator and its end");
                    }
                }
            }
            Expression::YieldExpression(x) => {
                let (i, e) = (self.start(&**x), self.end(&**x));
                self.set_to(i, &[k::KwYield], YIELD, e);
                if x.delegate {
                    self.set(i + 1, &[k::Star], YIELD_STAR);
                }
                if let Some(a) = &x.argument {
                    self.expression(a);
                } else if e != i + 1 {
                    self.complain(i, "yield without argument, but longer");
                }
            }
            Expression::ImportMeta(x) => self.meta(&**x, k::KwImport, "meta"),
            Expression::NewTarget(x) => self.meta(&**x, k::KwNew, "target"),
            Expression::JSXElement(_)
            | Expression::JSXFragment(_)
            | Expression::TSAsExpression(_)
            | Expression::TSSatisfiesExpression(_)
            | Expression::TSTypeAssertion(_)
            | Expression::TSNonNullExpression(_)
            | Expression::TSInstantiationExpression(_)
            | Expression::V8IntrinsicExpression(_) => {
                self.foreign(x);
            }
        }
    }
}

// --- verdicts ---

/// A source text with the tape of oxc_lexer.
pub struct Lexed {
    pub input: Input,
    pub tokens: Tokens,
    pub pad: Vec<u8>,
}

impl Lexed {
    pub fn new(name: &str, text: &str, goal: Goal) -> Self {
        let mut bytes = text.as_bytes().to_vec();
        let len = bytes.len();
        bytes.resize(len + oxc_lexer::PAD, 0);
        Self::from(Input { name: name.to_string(), bytes, len, module: goal.is_module() })
    }
    pub fn from(input: Input) -> Self {
        let mut tokens = Tokens::new();
        crate::tape::lex(&input, &mut tokens);
        let pad = crate::tape::pad_kinds(&tokens);
        Self { input, tokens, pad }
    }
    pub fn tape(&self) -> Tape<'_> {
        crate::tape::tape(&self.input, &self.tokens, &self.pad)
    }
}

/// How a parser's answer relates to oxc's.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Answer {
    /// Both accept and the trees are the same.
    Same,
    /// Both refuse.
    BothRefuse,
    /// oxc finds nothing but early errors, which are not this parser's business; the trees are the same.
    Early(String),
    /// Accepted; oxc gave up on an early error, so there is no tree to compare with.
    Unseen(String),
    /// Refused, and oxc has an early error to show for it.
    RefusesEarly(String),
    /// Both accept, or oxc has only early errors, but the trees differ.
    WrongTree(String),
    /// Accepts what the grammar does not allow.
    AcceptsBad(String),
    /// Refuses what oxc accepts.
    RefusesGood,
    /// Refuses a proposal, TypeScript or JSX.
    Foreign,
    /// oxc_lexer itself reports an error, or cuts the text differently from oxc_parser's lexer.
    Lexer(String),
    /// The AST could not be laid over the tape. Always worth a look.
    Hole(String),
}

impl Answer {
    /// Whether the parser did its job, as far as this check can tell.
    pub fn is_fine(&self) -> bool {
        matches!(self, Answer::Same | Answer::BothRefuse | Answer::Early(_) | Answer::Unseen(_) | Answer::RefusesEarly(_) | Answer::Foreign)
    }
}

/// Messages of oxc_parser and oxc_semantic that stand for early errors: programs that match the grammar of
/// the specification and are refused by an additional rule ("It is a Syntax Error if ..."), plus what
/// depends on strict mode or on the inside of a token. Everything that is not listed here counts as a
/// violation of the grammar, which a parser has to find.
pub static EARLY: &[&str] = &[
    // names and scopes
    "has already been declared",
    "is not defined",
    "Duplicated export",
    "A module cannot have multiple default exports",
    "cannot be declared as a variable name inside of a",
    "Multiple constructor implementations are not allowed",
    "must be declared in an enclosing class",
    "is not allowed outside class bodies",
    "Use of undefined label",
    "Illegal break statement",
    "Illegal continue statement",
    "can only jump to a label of an enclosing",
    "Jump target cannot cross function boundary",
    // strict mode
    "in strict mode",
    "is reserved",
    "'with' statements are not allowed",
    "octal escape sequences are deprecated",
    "Illegal 'use strict' directive",
    // where `super`, `new.target`, `arguments`, `await`, `yield` may stand
    "'super' can only be referenced",
    "Super calls are not permitted",
    "Unexpected new.target expression",
    "'arguments' is not allowed in",
    "expression not allowed in formal parameter",
    "in class static initialization block",
    // classes
    "Classes may not have a static property named 'prototype'",
    "Classes can't have an element named '#constructor'",
    "Classes may not have a field named 'constructor'",
    "Classes can't have a field named 'constructor'",
    "Constructor can't",
    "The operand of a 'delete' operator cannot be a private identifier",
    // the rest
    "Missing initializer in const declaration",
    "Duplicate import attribute key",
    "Unexpected import.meta expression", // in a script
    // inside of a token
    "Bad escape sequence in untagged template literal",
    "Keywords cannot contain escape characters",
    "lone surrogate",
];

/// Whether an identifier written with escapes spells a reserved word.
fn is_escaped_keyword(text: &str) -> bool {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("\\u") {
        plain.push_str(&rest[..at]);
        rest = &rest[at + 2..];
        let (digits, len) = match rest.strip_prefix('{') {
            Some(x) => match x.find('}') {
                Some(e) => (&x[..e], e + 2),
                None => return false,
            },
            None => (rest.get(..4).unwrap_or(""), 4.min(rest.len())),
        };
        plain.push(u32::from_str_radix(digits, 16).ok().and_then(char::from_u32).unwrap_or('?'));
        rest = &rest[len..];
    }
    plain.push_str(rest);
    const RESERVED: &[&str] = &[
        "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do", "else", "enum", "export", "extends", "false",
        "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null", "return", "super", "switch", "this", "throw", "true",
        "try", "typeof", "var", "void", "while", "with",
    ];
    RESERVED.contains(&plain.as_str())
}

/// Whether error `e` of oxc on `t` is an early error, see `EARLY`.
pub fn is_early(e: &Complaint, t: &Tape) -> bool {
    let i = t.spans[..t.n].partition_point(|s| s.start < e.offset);
    if e.message.contains("for-in loop variable declaration may not have an initializer") {
        // Annex B allows `for (var a = 1 in b)` outside of strict mode, and nothing else.
        return t.kinds[i] == k::KwVar && !matches!(t.kinds[i + 1], k::LBrace | k::LBracket);
    }
    if e.message.starts_with("Expected `(`") && i >= 2 && matches!(t.text(i - 1), "constructor" | "\"constructor\"" | "'constructor'") {
        // `class { constructor }` is a field with a forbidden name.
        let gap = &t.src[t.spans[i - 1].end as usize..t.spans[i].start.max(t.spans[i - 1].end) as usize];
        let ends = matches!(t.kinds[i], k::RBrace | k::Semi | k::Eq) || i < t.n && gap.contains(&b'\n');
        return ends && matches!(t.text(i - 2), "{" | "}" | ";" | "static");
    }
    if e.message.contains("reserved word") {
        // Names in sloppy code, reserved in strict code only.
        return i < t.n && ["let", "static", "yield", "implements", "interface", "package", "private", "protected", "public"].contains(&t.text(i));
    }
    if (i.max(1) - 1..=i).any(|j| t.kinds[j] == k::IdentEscaped && is_escaped_keyword(t.text(j))) {
        return true; // `\u{69}f`, up to the consumer of the name
    }
    if e.message.contains("Invalid function declaration") {
        // `while (1) function f() {}` breaks the grammar. A labelled function there is an early error, and
        // `if (1) function f() {}` is one in strict mode only.
        return i == 0
            || match t.kinds[i - 1] {
                k::Colon | k::KwElse => true,
                k::RParen => {
                    let (mut j, mut depth) = (i - 1, 0);
                    loop {
                        depth += (t.kinds[j] == k::RParen) as usize;
                        depth -= (t.kinds[j] == k::LParen) as usize;
                        if depth == 0 || j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    j > 0 && t.kinds[j - 1] == k::KwIf
                }
                _ => false,
            };
    }
    EARLY.iter().any(|m| e.message.contains(m))
}

/// What `accepted` and `out` of parser `p` are worth.
pub fn judge(x: &Lexed, truth: &Truth, goal: Goal, p: &dyn Parser, accepted: bool, out: &Out) -> Answer {
    let t = x.tape();
    let all = || truth.errors.iter().chain(&truth.semantic);
    let syntax = all().find(|e| !is_early(e, &t));
    if let Some(d) = x.tokens.diagnostics().first() {
        // The caller refuses such a text whatever the parser says.
        return match syntax {
            Some(_) => Answer::BothRefuse,
            None => Answer::Lexer(format!("oxc_lexer reports {:?}", d.code)),
        };
    }
    match (accepted, syntax) {
        (false, Some(_)) => Answer::BothRefuse,
        (false, None) => match all().next() {
            Some(e) => Answer::RefusesEarly(e.message.clone()),
            None if truth.is_foreign() => Answer::Foreign,
            None => match token_mismatch(&x.input, &x.tokens, goal) {
                Some(at) => Answer::Lexer(format!("tokens differ at byte {at}")),
                None => Answer::RefusesGood,
            },
        },
        (true, Some(e)) => match token_mismatch(&x.input, &x.tokens, goal) {
            Some(at) if at < e.offset => Answer::Lexer(format!("tokens differ at byte {at}")),
            // U+0085 and U+200B, which oxc_lexer takes for white space.
            _ if e.message.starts_with("Invalid Character") => Answer::Lexer(e.message.clone()),
            _ => Answer::AcceptsBad(e.message.clone()),
        },
        (true, None) => {
            if !truth.has_tree() {
                return match token_mismatch(&x.input, &x.tokens, goal) {
                    Some(at) => Answer::Lexer(format!("tokens differ at byte {at}")),
                    None if truth.is_foreign() => Answer::AcceptsBad(FOREIGN.to_string()),
                    None if truth.fatal => Answer::Unseen(truth.errors.first().map_or(String::new(), |e| e.message.clone())),
                    None => Answer::Hole(truth.complaints.first().cloned().unwrap_or_default()),
                };
            }
            let v = compare(truth, &t, p, out);
            if let Some(d) = v.first() {
                let what = if d.want.0 == d.got.0 { "link of ".to_string() } else { format!("{} for ", NAMES[d.got.0 as usize]) };
                return Answer::WrongTree(format!("{what}{}", NAMES[d.want.0 as usize]));
            }
            match all().next() {
                Some(e) => Answer::Early(e.message.clone()),
                None => Answer::Same,
            }
        }
    }
}
