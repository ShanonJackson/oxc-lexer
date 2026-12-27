//! The tape as a typed syntax tree.
//!
//! ```ignore
//! let file = Parsed::new(input)?;
//! let tree = file.tree();
//! for s in tree.program().body() {
//!     if let StmtKind::If(s) = s.kind() && let ExprKind::Call(c) = s.test().kind() {
//!         println!("{} with {} arguments", c.callee().text(), c.arguments().count());
//!     }
//! }
//! ```
//!
//! A [`Node`] is a handle of 32 bytes: a type, the first token, the anchor and the token behind it.
//! Nothing is allocated and nothing stored: a view finds its parts from the roles and links when it
//! is asked. [`Expr`], [`Stmt`], [`Pattern`] and [`Element`] are the categories. `kind()` turns each into
//! an enum over small typed structs. All of them deref to [`Node`].
//!
//! # What it costs
//!
//! * Down: the object of a member, the callee of a call, both sides of an operator are a few steps from the anchor. The first
//!   expression behind a keyword or bracket is found by walking over its steps once.
//! * Lists: from one element to the next is a walk over the element, or a jump if it is a bracket.
//! * Up: [`Node::parent`] is immediate for the operands of an expression, because an operator in front of them knows where it
//!   ends. Everything else is looked up from the enclosing bracket and costs a walk over its elements.
//!
//! A complete traversal costs about three times as much as one of a tree of pointers, because every view finds its parts
//! anew. It is linear except for deep nesting without brackets, see [`super::view`].
//!
//! # What to use for what
//!
//! | question | tool |
//! |---|---|
//! | all nodes of a few types | [`Ast::with_roles`], then [`Ast::node_of`] for those that look promising |
//! | something at every node, in the order of the source | [`super::types::Types`] (spans), [`super::flat::visit`] |
//! | something at every node, parents before children, with a call at the end of each | [`super::walk::Walker`] |
//! | the parts of one node | the views in this file |
//! | the function around many tokens | [`super::index::Functions`] |
use crate::input::Input;
use crate::kinds as k;
use crate::roles::*;
use super::flat;
use super::scope::scan;
use crate::tape::{Out, lex, pad_kinds, tape};
use super::SPANS;
use super::view::*;
use oxc_lexer::Tokens;
use oxc_span::Span;

/// A source file with its tokens and its tape.
pub struct Parsed {
    input: Input,
    buffers: Buffers,
}
/// What a file needs besides its source, to be used again for the next file.
pub struct Buffers {
    tokens: Tokens,
    pad: Vec<u8>,
    out: Out,
    parser: Reader,
}
impl std::default::Default for Buffers {
    fn default() -> Self {
        Self { tokens: Tokens::new(), pad: Vec::new(), out: Out::with_len(0), parser: Reader::default() }
    }
}
impl Parsed {
    /// `None` if the parser refuses the file.
    pub fn new(input: Input) -> Option<Self> {
        Self::with(input, Buffers::default()).ok()
    }
    /// The same in memory that an earlier file has left. Gives it back if the parser refuses the file.
    pub fn with(input: Input, mut buffers: Buffers) -> Result<Self, Buffers> {
        let Buffers { tokens, pad, out, parser } = &mut buffers;
        // That there is enough of it is checked by the lexer.
        assert!(input.bytes[input.len..].iter().all(|&b| b == 0), "the source has to be padded with zeros");
        lex(&input, tokens);
        *pad = pad_kinds(tokens);
        let t = tape(&input, tokens, pad);
        if out.role.len() < t.n + 64 {
            *out = Out::with_len(t.n);
        }
        if parser.parse(&t, out) { Ok(Self { input, buffers }) } else { Err(buffers) }
    }
    pub fn into_buffers(self) -> Buffers {
        self.buffers
    }
    pub fn tokens(&self) -> &Tokens {
        &self.buffers.tokens
    }
    pub fn tree(&self) -> Ast<'_> {
        let b = &self.buffers;
        let t = tape(&self.input, &b.tokens, &b.pad);
        // SAFETY: the last thing the parser has read are these very tokens, and it was content with them.
        unsafe { b.parser.ast(&t, &b.out) }
    }
}

/// Roles to look for with [`Ast::with_roles`].
#[derive(Clone, Copy)]
pub struct Roles([[u8; 16]; 2]);
impl Roles {
    /// The parser stores the token class where several share a role; this includes all of them.
    pub const fn new(roles: &[u8]) -> Self {
        let mut t = [[0u8; 16]; 2];
        let mut raw = 0;
        while raw < 256 {
            let mut i = 0;
            while i < roles.len() {
                if NORM[raw] == roles[i] {
                    t[raw >> 7][raw & 15] |= 1 << (raw >> 4 & 7);
                }
                i += 1;
            }
            raw += 1;
        }
        Self(t)
    }
}

#[derive(Clone, Copy)]
pub struct Node<'t> {
    pub tree: &'t Ast<'t>,
    pub start: u32,
    /// The token that makes it what it is, see [`super::view`].
    pub at: u32,
    /// One past the last token.
    pub end: u32,
    /// If the node ends with an expression, making it has walked over that and found its root.
    last: Root,
    pub ty: Ty,
}
/// The outermost step of an expression, or its first token if it is an operand without steps.
#[derive(Clone, Copy)]
struct Root {
    at: u32,
    /// Whether that step ends an optional chain.
    chain: bool,
}
impl Root {
    const UNKNOWN: Self = Self { at: u32::MAX, chain: false };
}
impl PartialEq for Node<'_> {
    fn eq(&self, o: &Self) -> bool {
        (self.ty, self.start, self.at, self.end) == (o.ty, o.start, o.at, o.end)
    }
}
impl std::fmt::Debug for Node<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:?} {}..{} at {}", self.ty, self.start, self.end, self.at)
    }
}

impl<'t> Ast<'t> {
    pub fn program(&'t self) -> Program<'t> {
        Program(self.node(Ty::Program, 0, 0, self.n))
    }
    /// All tokens from `at` to `end` whose role is in `roles`, 32 tokens a step.
    pub fn with_roles<'s>(&'s self, roles: &'s Roles, at: usize, end: usize) -> impl Iterator<Item = usize> + 's {
        assert!(end <= self.n && self.raw.len() >= self.n + 32);
        (at..end).step_by(32).flat_map(move |at| {
            // SAFETY: 32 readable bytes, see above.
            let mut m = unsafe { scan(self.raw.as_ptr(), at, &roles.0) };
            std::iter::from_fn(move || {
                let i = at + m.trailing_zeros() as usize;
                (m != 0 && i < end).then(|| {
                    m &= m - 1;
                    i
                })
            })
        })
    }
    /// The node that token `i` makes: the call for its `(`, the statement for its keyword, the function
    /// for `function` or `=>`, the property for its key. This is the way from a scan into the tree.
    ///
    /// `None` for tokens that only separate, close or modify (`else`, `)`, `async`, `as`, a comma), and for
    /// parentheses around an assignment target: like oxc's AST this tree has no node for them. If a
    /// token makes several nodes this is the innermost expression: the call and not the optional chain
    /// that ends with it, the name and not the parameter.
    pub fn node_of(&'t self, i: usize) -> Option<Node<'t>> {
        let r = self.role(i);
        Some(match r {
            DOT if i > 0 && self.role(i - 1) == META => self.operand(i - 1, i + 2),
            NAME if i > 1 && self.role(i - 2) == META => self.operand(i - 2, i + 1),
            CALL if self.role(i - 1) == IMPORT_CALL => self.operand(i - 1, self.link(i) + 1),
            CALL | INDEX if self.role(i - 1) == QDOT => return self.node_of(i - 1),
            DOT | QDOT | CALL | INDEX | TAGGED | TAG_HEAD | POSTFIX | BIN | ASSIGN | COND_Q => {
                self.step(self.start_of(i), i, self.step_end(i)?)
            }
            REF if self.role(i + 1) == AS => return self.node_of_key(i),
            GROUP if self.around_target(i) => return None,
            REF | LIT | THIS | SUPER | GROUP | ARRAY | OBJECT | ARRAY_TGT | OBJECT_TGT | TPL_HEAD | UNARY | PREFIX | AWAIT | YIELD | NEW | META
            | IMPORT_CALL | CLASS_EXPR | CLASS_DECL => self.operand(i, self.operand_end(i)),
            NEWARGS => {
                let n = self.before(self.link(i) + 1);
                self.operand(n, self.link(i) + 1)
            }
            FN_EXPR | FN_DECL => self.node(Ty::Function, i - (i > 0 && self.role(i - 1) == ASYNC) as usize, i, self.function_end(i)),
            ARROW => {
                let p = if self.role(i - 1) == BIND { i - 1 } else { self.open(i - 1) };
                self.node(Ty::ArrowFunctionExpression, p - (p > 0 && self.role(p - 1) == ASYNC) as usize, p, self.link(i))
            }
            SOURCE => self.leaf(Ty::StringLiteral, i),
            NAME => self.leaf(key_type(self.kind(i)), i),
            BIND => self.leaf(Ty::BindingIdentifier, i),
            TPL_MID | TPL_TAIL => self.leaf(Ty::TemplateElement, i),
            OBJECT_BIND | ARRAY_BIND => self.binding(i),
            PARAMS | ARROW_PARAMS => self.params(i),
            FNBODY => self.body(i).0,
            CLASS_BODY => self.node(Ty::ClassBody, i, i, self.link(i) + 1),
            STATIC_BLOCK => self.node(Ty::StaticBlock, i - 1, i, self.link(i) + 1),
            INIT => {
                let p = if self.role(i - 1) == CLOSE { self.open(i - 1) } else { i - 1 };
                self.declarator(p)
            }
            VAR if i > 0 && self.role(i - 1) == FOR_HEAD => self.declarations(i, false),
            LABEL if self.role(i + 1) != LABEL_COLON => self.leaf(Ty::LabelIdentifier, i),
            WITH if self.role(i + 1) != HEAD => return None,
            BLOCK | IF | FOR | WHILE | WITH | DO | SWITCH | TRY | LABEL | RETURN | BREAK | CONTINUE | THROW | DEBUGGER | VAR | IMPORT | EXPORT => {
                self.stmt(i, UNKNOWN)
            }
            CATCH => self.catch(i),
            CASE | DEFAULT_CASE => self.case(i),
            SPREAD => self.element(i),
            KEY | COMPUTED | SHORT | SHORT_BIND | IMPORTED | REST => return self.node_of_key(i),
            _ => return None,
        })
    }
    fn around_target(&self, mut i: usize) -> bool {
        // Of several pairs the outermost one counts.
        while i > 0 && self.role(i - 1) == GROUP && self.link(i - 1) == self.link(i) + 1 {
            i -= 1;
        }
        let in_pattern = matches!(self.role(self.link(i) + 1), SEP | CLOSE | DEFAULT);
        flat::is_target_group(self, i, if in_pattern { self.opener(i).map_or(0, |o| self.role(o)) } else { 0 })
    }
    /// Properties, class members and specifiers look the same from inside, so this asks the bracket.
    fn node_of_key(&'t self, i: usize) -> Option<Node<'t>> {
        let mut s = i;
        while matches!(self.role(s - 1), ASYNC | METHOD_STAR | GET | SET | STATIC) {
            s -= 1;
        }
        Some(match self.role(self.opener(i)?) {
            OBJECT => self.property(s),
            CLASS_BODY => self.member(s),
            OBJECT_BIND => self.binding_property(i),
            OBJECT_TGT => self.target_property(i),
            ARRAY_BIND => self.node(Ty::BindingRestElement, i, i, self.bracket_end(i + 1)),
            ARRAY_TGT => self.node_with(Ty::AssignmentTargetRest, i, i, self.walk(i + 1, UNKNOWN)),
            PARAMS | ARROW_PARAMS => self.param(i),
            ATTRS => self.node(Ty::ImportAttribute, i, i, i + 3),
            IMPORT_SPECS => self.node(Ty::ImportSpecifier, i, i, if self.role(i) == IMPORTED { i + 3 } else { i + 1 }),
            EXPORT_SPECS => self.export_specifier(i),
            _ => return None,
        })
    }
    #[inline(always)]
    fn node(&'t self, ty: Ty, start: usize, at: usize, end: usize) -> Node<'t> {
        Node { tree: self, ty, start: start as u32, at: at as u32, end: end as u32, last: Root::UNKNOWN }
    }
    /// A node that ends with an expression of its own.
    #[inline(always)]
    fn node_with(&'t self, ty: Ty, start: usize, at: usize, (end, last): (usize, Root)) -> Node<'t> {
        Node { tree: self, ty, start: start as u32, at: at as u32, end: end as u32, last }
    }
    #[inline(always)]
    fn leaf(&'t self, ty: Ty, i: usize) -> Node<'t> {
        self.node(ty, i, i, i + 1)
    }

    // ---- expressions ----

    /// The expression without commas that starts at token `i`.
    pub fn expression_at(&'t self, i: usize) -> Expr<'t> {
        Expr(self.assignment(i, usize::MAX))
    }
    /// The same, up to token `end` at most.
    #[inline(always)]
    fn assignment(&'t self, i: usize, end: usize) -> Node<'t> {
        let (e, root) = self.walk(i, end);
        self.rooted(i, root, e)
    }
    /// Walks over the steps of the expression at `i`: where it ends and what its root is.
    #[inline(always)]
    fn walk(&self, i: usize, end: usize) -> (usize, Root) {
        let (mut p, mut at, mut chain) = (self.operand_end(i), i, false);
        while p < end
            && let Some(e) = self.step_end(p)
        {
            let r = self.role(p);
            chain = is_link(r) & (chain | (r == QDOT));
            at = p;
            p = e;
        }
        (p, Root { at: at as u32, chain })
    }
    /// The same for an expression that may have commas: the root is then the first of those.
    #[inline(always)]
    fn walk_sequence(&self, i: usize) -> (usize, Root) {
        let (mut e, mut root) = self.walk(i, usize::MAX);
        if self.role(e) == SEQ {
            root = Root { at: e as u32, chain: false };
            while self.role(e) == SEQ {
                e = self.expr_end(e + 1);
            }
        }
        (e, root)
    }
    #[inline(always)]
    fn rooted(&'t self, start: usize, root: Root, end: usize) -> Node<'t> {
        let at = root.at as usize;
        if at == start {
            self.operand(start, end)
        } else if root.chain {
            self.node(Ty::ChainExpression, start, at, end)
        } else {
            self.step(start, at, end)
        }
    }
    /// Expression at `i`, which may be a sequence.
    #[inline(always)]
    fn sequence(&'t self, i: usize) -> Node<'t> {
        let (e, root) = self.walk_sequence(i);
        self.rooted(i, root, e)
    }
    /// The step at `at` with everything it is applied to.
    #[inline(always)]
    fn step(&'t self, start: usize, at: usize, end: usize) -> Node<'t> {
        let mut ty = STEP_TYPE[self.raw[at] as usize];
        if self.raw[at] == BIN {
            // The level tells `||`, `??` and `&&` from the others. With links the role mostly does, but not always.
            ty = match self.levels[at] {
                _ if self.kind(at) == k::KwIn => ASK,
                l if (if SPANS { l & 15 <= 5 } else { l <= 15 }) => Ty::LogicalExpression,
                _ => Ty::BinaryExpression,
            };
        }
        if ty == ASK || ty == Ty::StaticMemberExpression && is_private(self.kind(at + 1)) {
            ty = self.odd_step(start, at);
        }
        self.node(ty, start, at, end)
    }
    #[inline(never)]
    fn odd_step(&self, start: usize, at: usize) -> Ty {
        let name = |i: usize| if is_private(self.kind(i)) { Ty::PrivateFieldExpression } else { Ty::StaticMemberExpression };
        match self.role(at) {
            DOT => name(at + 1),
            QDOT => match self.role(at + 1) {
                CALL => Ty::CallExpression,
                INDEX => Ty::ComputedMemberExpression,
                _ => name(at + 1),
            },
            BIN if at == start + 1 && self.role(start) == NAME => Ty::PrivateInExpression,
            BIN => Ty::BinaryExpression,
            r => panic!("{} at token {at} is no operator", NAMES[r as usize]),
        }
    }
    #[inline(always)]
    fn operand(&'t self, i: usize, end: usize) -> Node<'t> {
        let ty = if SPANS && self.raw[i] == LIT { literal_type(self.kind(i)) } else { OPERAND_TYPE[self.raw[i] as usize] };
        if ty == ASK || ty == Ty::NumericLiteral && self.kind(i) == k::BigInt {
            return self.odd_operand(i, end);
        }
        self.node(ty, i, i, end)
    }
    #[inline(never)]
    fn odd_operand(&'t self, i: usize, end: usize) -> Node<'t> {
        let mut at = i;
        let ty = match self.role(i) {
            LIT => literal_type(self.kind(i)),
            ASYNC => {
                at = i + 1;
                if matches!(self.role(at), FN_EXPR | FN_DECL) { Ty::Function } else { Ty::ArrowFunctionExpression }
            }
            META if self.kind(i) == k::KwNew => Ty::NewTarget,
            META => Ty::ImportMeta,
            r => panic!("no expression starts with {} at token {i}", NAMES[r as usize]),
        };
        self.node(ty, i, at, end)
    }
    /// What the member, call, tag or postfix operator at `e` is applied to, given where that starts.
    #[inline(always)]
    fn applied_to(&'t self, start: usize, e: usize) -> Node<'t> {
        let c = self.before(e);
        if is_step(self.role(c)) { self.step(start, c, e) } else { self.operand(start, e) }
    }
    /// First token of the chain that ends in front of `e`, and whether its last run has a `?.`.
    fn chain(&self, e: usize) -> (usize, bool) {
        let mut at = self.before(e);
        let (mut run, mut optional) = (true, false);
        while is_step(self.role(at)) {
            run &= is_link(self.role(at));
            optional |= run && self.role(at) == QDOT;
            at = self.before(at);
        }
        let start = match self.role(at) {
            FN_EXPR | FN_DECL | ARROW_PARAMS | BIND if at > 0 && self.role(at - 1) == ASYNC => at - 1,
            _ => at,
        };
        (start, optional)
    }
    /// The operand `start..at` to the left of an infix operator at `at`.
    ///
    /// Its root is the outermost operator whose right side ends at `at`, so this looks at the operators
    /// from right to left. One that binds as tightly as `at` itself must be the root: a looser one in
    /// front of it would have taken `at` in. That keeps a walk down `a + b + c + …` linear.
    fn left(&'t self, start: usize, at: usize) -> Node<'t> {
        let (mut s, optional) = self.chain(at);
        if s == start {
            let c = self.before(at);
            return self.rooted(start, Root { at: if is_step(self.role(c)) { c as u32 } else { start as u32 }, chain: optional }, at);
        }
        let mut root = None;
        loop {
            while s > start && matches!(self.role(s - 1), UNARY | PREFIX | AWAIT | NEW) {
                s -= 1;
            }
            if s <= start {
                break;
            }
            let p = s - 1;
            if self.link(p) == at {
                root = Some(p);
                if self.levels[p] == self.levels[at] {
                    break;
                }
            }
            s = self.chain(p).0;
        }
        match root {
            Some(p) => self.step(start, p, at),
            None => self.operand(start, at),
        }
    }
    /// First token of the expression whose root is the step or infix operator at `at`.
    fn start_of(&self, at: usize) -> usize {
        let mut s = self.chain(at).0;
        if is_step(self.role(at)) {
            return s;
        }
        while s > 0 {
            match self.role(s - 1) {
                UNARY | PREFIX | AWAIT | NEW => s -= 1,
                // Its right side ends at `at` or in front of it: it belongs to the left operand.
                BIN if self.link(s - 1) <= at => s = self.chain(s - 1).0,
                _ => break,
            }
        }
        s
    }
    /// Target of an assignment. Parentheses around it leave no node in oxc's AST.
    fn target(&'t self, mut n: Node<'t>) -> Node<'t> {
        while n.ty == Ty::ParenthesizedExpression {
            n = self.assignment(n.start as usize + 1, usize::MAX);
        }
        n
    }

    // ---- statements ----

    /// The statement that starts at token `i`.
    pub fn statement_at(&'t self, i: usize) -> Stmt<'t> {
        Stmt(self.stmt(i, UNKNOWN))
    }
    /// The same with its end, or [`UNKNOWN`].
    fn stmt(&'t self, i: usize, end: usize) -> Node<'t> {
        let mut at = i;
        let ty = match self.role(i) {
            BLOCK => Ty::BlockStatement,
            SEMI | EMPTY => Ty::EmptyStatement,
            IF => Ty::IfStatement,
            FOR => self.loop_type(i),
            WHILE => Ty::WhileStatement,
            WITH => Ty::WithStatement,
            DO => Ty::DoWhileStatement,
            SWITCH => Ty::SwitchStatement,
            TRY => Ty::TryStatement,
            CLASS_DECL => Ty::Class,
            FN_DECL => Ty::Function,
            ASYNC if self.role(i + 1) == FN_DECL => {
                at = i + 1;
                Ty::Function
            }
            LABEL => Ty::LabeledStatement,
            RETURN | THROW => {
                let ty = if self.role(i) == RETURN { Ty::ReturnStatement } else { Ty::ThrowStatement };
                if matches!(self.role(i + 1), SEMI | CLOSE) || end == i + 1 || i + 1 == self.n || self.newline_before(i + 1) {
                    return self.node(ty, i, i, self.semi(i + 1));
                }
                let (e, root) = self.walk_sequence(i + 1);
                return self.node_with(ty, i, i, (self.semi(e), root));
            }
            BREAK => Ty::BreakStatement,
            CONTINUE => Ty::ContinueStatement,
            DEBUGGER => Ty::DebuggerStatement,
            VAR => Ty::VariableDeclaration,
            IMPORT => Ty::ImportDeclaration,
            EXPORT => match self.role(i + 1) {
                EXPORT_DEFAULT => Ty::ExportDefaultDeclaration,
                STAR => Ty::ExportAllDeclaration,
                EXPORT_SPECS if self.role(self.link(i + 1) + 1) == FROM => Ty::ExportFromDeclaration,
                EXPORT_SPECS => Ty::ExportNamedDeclaration,
                _ => Ty::ExportDeclaration,
            },
            _ => {
                let (e, root) = self.walk_sequence(i);
                return self.node_with(Ty::ExpressionStatement, i, i, (self.semi(e), root));
            }
        };
        self.node(ty, i, at, if end == UNKNOWN { self.stmt_end(i) } else { end })
    }
    /// `for`, `for in` or `for of`: shows behind the first pattern or expression of the head.
    fn loop_type(&self, i: usize) -> Ty {
        let j = self.head_of(i) + 1;
        let k = match self.role(j) {
            FOR_SEMI => return Ty::ForStatement,
            VAR if self.is_opener(j + 1) => self.link(j + 1) + 1,
            VAR => j + 2,
            _ => self.expr_end(j),
        };
        // `for (var i = 0 in …)`, an old form of sloppy code.
        let k = if self.role(k) == INIT { self.link(k) } else { k };
        match self.role(k) {
            FOR_IN => Ty::ForInStatement,
            FOR_OF => Ty::ForOfStatement,
            _ => Ty::ForStatement,
        }
    }
    /// The `(` of a loop.
    fn head_of(&self, i: usize) -> usize {
        i + 1 + (self.role(i + 1) == FOR_AWAIT) as usize
    }
    fn block(&'t self, i: usize) -> Block<'t> {
        Block(self.node(Ty::BlockStatement, i, i, self.link(i) + 1))
    }
    fn statements(&'t self, at: usize, end: usize) -> Statements<'t> {
        Statements { tree: self, at, end }
    }
    /// Whether the statement at `i` is a directive, given that only directives stand in front of it.
    fn is_directive(&self, i: usize) -> bool {
        self.role(i) == LIT && self.kind(i) == k::String && self.step_end(i + 1).is_none() && self.role(i + 1) != SEQ
    }

    // ---- functions, classes, patterns ----

    fn declarations(&'t self, i: usize, semi: bool) -> Node<'t> {
        let mut e = i;
        while e == i || self.role(e) == DSEP {
            e = self.declarator(e + 1).end as usize;
        }
        self.node(Ty::VariableDeclaration, i, i, if semi { self.semi(e) } else { e })
    }
    fn declarator(&'t self, i: usize) -> Node<'t> {
        let e = self.bracket_end(i);
        self.with_value(Ty::VariableDeclarator, i, i, e, INIT)
    }
    /// A node that ends at `e`, or with the expression behind the sign `r` that stands there.
    #[inline(always)]
    fn with_value(&'t self, ty: Ty, start: usize, at: usize, e: usize, r: u8) -> Node<'t> {
        if self.role(e) == r { self.node_with(ty, start, at, self.walk(e + 1, UNKNOWN)) } else { self.node(ty, start, at, e) }
    }
    /// One past the bracket or single token at `i`.
    #[inline(always)]
    fn bracket_end(&self, i: usize) -> usize {
        if self.is_opener(i) { self.link(i) + 1 } else { i + 1 }
    }
    fn params(&'t self, i: usize) -> Node<'t> {
        self.node(Ty::FormalParameters, i, i, self.bracket_end(i))
    }
    fn body(&'t self, i: usize) -> Body<'t> {
        Body(self.node(Ty::FunctionBody, i, i, self.link(i) + 1))
    }
    fn param(&'t self, i: usize) -> Node<'t> {
        if self.role(i) == REST {
            return self.node(Ty::FormalParameterRest, i, i, self.bracket_end(i + 1));
        }
        self.with_value(Ty::FormalParameter, i, i, self.bracket_end(i), DEFAULT)
    }
    /// What a declaration binds at `i`: a name or a pattern, without a default value.
    fn binding(&'t self, i: usize) -> Node<'t> {
        let ty = match self.role(i) {
            OBJECT_BIND => Ty::ObjectPattern,
            ARRAY_BIND => Ty::ArrayPattern,
            _ => Ty::BindingIdentifier,
        };
        self.node(ty, i, i, self.bracket_end(i))
    }
    fn binding_default(&'t self, i: usize) -> Node<'t> {
        let e = self.bracket_end(i);
        if self.role(e) != DEFAULT {
            return self.binding(i);
        }
        self.node_with(Ty::AssignmentPattern, i, e, self.walk(e + 1, UNKNOWN))
    }
    fn target_default(&'t self, i: usize) -> Node<'t> {
        let n = self.assignment(i, usize::MAX);
        let e = n.end as usize;
        if self.role(e) != DEFAULT {
            return self.target(n);
        }
        self.node_with(Ty::AssignmentTargetWithDefault, i, e, self.walk(e + 1, UNKNOWN))
    }
    fn key(&'t self, i: usize) -> Node<'t> {
        if self.role(i) == COMPUTED { self.assignment(i + 1, usize::MAX) } else { self.leaf(key_type(self.kind(i)), i) }
    }
    /// The key behind `static`, `async`, `*`, `get` and `set`.
    fn modifiers(&self, mut i: usize) -> usize {
        i += (self.role(i) == STATIC) as usize;
        while matches!(self.role(i), ASYNC | METHOD_STAR | GET | SET) {
            i += 1;
        }
        i
    }
    /// Property of an object literal, or of a pattern.
    fn property(&'t self, i: usize) -> Node<'t> {
        match self.role(i) {
            SPREAD => self.element(i),
            SHORT => self.node(Ty::ObjectProperty, i, i, i + 1),
            _ => {
                let j = self.modifiers(i);
                let k = self.bracket_end(j);
                if self.role(k) == PARAMS {
                    return self.node(Ty::ObjectMethodProperty, i, j, self.link(self.link(k) + 1) + 1);
                }
                self.node_with(Ty::ObjectProperty, i, j, self.walk(k + 1, UNKNOWN))
            }
        }
    }
    fn binding_property(&'t self, i: usize) -> Node<'t> {
        match self.role(i) {
            REST => self.node(Ty::BindingRestElement, i, i, self.bracket_end(i + 1)),
            SHORT_BIND => self.node(Ty::BindingProperty, i, i, self.binding_default(i).end as usize),
            _ => self.node(Ty::BindingProperty, i, i, self.binding_default(self.bracket_end(i) + 1).end as usize),
        }
    }
    fn target_property(&'t self, i: usize) -> Node<'t> {
        match self.role(i) {
            REST | SPREAD => self.node_with(Ty::AssignmentTargetRest, i, i, self.walk(i + 1, UNKNOWN)),
            SHORT => self.with_value(Ty::AssignmentTargetPropertyIdentifier, i, i, i + 1, DEFAULT),
            _ => {
                let e = self.expr_end(self.bracket_end(i) + 1);
                self.node(Ty::AssignmentTargetPropertyProperty, i, i, if self.role(e) == DEFAULT { self.expr_end(e + 1) } else { e })
            }
        }
    }
    /// Array element or argument.
    fn element(&'t self, i: usize) -> Node<'t> {
        if self.role(i) != SPREAD {
            return self.assignment(i, usize::MAX);
        }
        self.node_with(Ty::SpreadElement, i, i, self.walk(i + 1, UNKNOWN))
    }
    fn member(&'t self, i: usize) -> Node<'t> {
        let j = i + (self.role(i) == STATIC) as usize;
        if self.role(j) == STATIC_BLOCK {
            return self.node(Ty::StaticBlock, i, j, self.link(j) + 1);
        }
        let j = self.modifiers(i);
        let k = self.bracket_end(j);
        if self.role(k) == PARAMS {
            return self.node(Ty::MethodDefinition, i, j, self.link(self.link(k) + 1) + 1);
        }
        let mut n = self.with_value(Ty::PropertyDefinition, i, j, k, FIELD);
        n.end = self.semi(n.e()) as u32;
        n
    }
    fn template(&'t self, i: usize) -> Node<'t> {
        self.node(Ty::TemplateLiteral, i, i, self.bracket_end(i))
    }
    fn catch(&'t self, i: usize) -> Node<'t> {
        let b = if self.role(i + 1) == CATCH_HEAD { self.link(i + 1) + 1 } else { i + 1 };
        self.node(Ty::CatchClause, i, i, self.link(b) + 1)
    }
    fn case(&'t self, i: usize) -> Node<'t> {
        let mut e = if self.role(i) == CASE { self.sequence(i + 1).e() + 1 } else { i + 2 };
        while !matches!(self.role(e), CASE | DEFAULT_CASE | CLOSE) {
            e = self.stmt_end(e);
        }
        self.node(Ty::SwitchCase, i, i, e)
    }
    fn export_specifier(&'t self, i: usize) -> Node<'t> {
        self.node(Ty::ExportSpecifier, i, i, if self.role(i + 1) == AS { i + 3 } else { i + 1 })
    }
}
/// For an end that has to be found.
const UNKNOWN: usize = usize::MAX;
/// Members and calls, which can form an optional chain.
const fn is_link(r: u8) -> bool {
    matches!(r, DOT | QDOT | CALL | INDEX)
}
/// Types by what the parser stores. [`ASK`] needs a look at the kind or at the tokens around.
const ASK: Ty = Ty::Program;
static OPERAND_TYPE: [Ty; 256] = {
    let mut t = [ASK; 256];
    t[REF as usize] = Ty::IdentifierReference;
    // Classes of the skeleton parser: string, number, template without substitutions.
    t[37] = Ty::StringLiteral;
    t[38] = Ty::NumericLiteral;
    t[35] = Ty::TemplateLiteral;
    t[39] = Ty::PrivateIdentifier;
    t[NAME as usize] = Ty::PrivateIdentifier;
    t[THIS as usize] = Ty::ThisExpression;
    t[SUPER as usize] = Ty::Super;
    t[GROUP as usize] = Ty::ParenthesizedExpression;
    t[ARRAY as usize] = Ty::ArrayExpression;
    t[OBJECT as usize] = Ty::ObjectExpression;
    t[ARRAY_TGT as usize] = Ty::ArrayAssignmentTarget;
    t[OBJECT_TGT as usize] = Ty::ObjectAssignmentTarget;
    t[TPL_HEAD as usize] = Ty::TemplateLiteral;
    t[FN_EXPR as usize] = Ty::Function;
    t[FN_DECL as usize] = Ty::Function;
    t[CLASS_EXPR as usize] = Ty::Class;
    t[CLASS_DECL as usize] = Ty::Class;
    t[BIND as usize] = Ty::ArrowFunctionExpression;
    t[ARROW_PARAMS as usize] = Ty::ArrowFunctionExpression;
    t[UNARY as usize] = Ty::UnaryExpression;
    t[PREFIX as usize] = Ty::UpdateExpression;
    t[AWAIT as usize] = Ty::AwaitExpression;
    t[YIELD as usize] = Ty::YieldExpression;
    t[NEW as usize] = Ty::NewExpression;
    t[IMPORT_CALL as usize] = Ty::ImportExpression;
    t
};
static STEP_TYPE: [Ty; 256] = {
    let mut t = [ASK; 256];
    t[DOT as usize] = Ty::StaticMemberExpression;
    t[CALL as usize] = Ty::CallExpression;
    t[INDEX as usize] = Ty::ComputedMemberExpression;
    t[TAGGED as usize] = Ty::TaggedTemplateExpression;
    t[TAG_HEAD as usize] = Ty::TaggedTemplateExpression;
    t[POSTFIX as usize] = Ty::UpdateExpression;
    t[COND_Q as usize] = Ty::ConditionalExpression;
    t[SEQ as usize] = Ty::SequenceExpression;
    t[ASSIGN as usize] = Ty::AssignmentExpression;
    let mut raw = 0;
    while !SPANS && raw < 32 {
        if NORM[raw] == ASSIGN {
            t[raw] = Ty::AssignmentExpression;
        }
        if NORM[raw] == BIN {
            // `||`, `??`, `&&` bind loosest; `in` can have a private name in front.
            t[raw] = if raw <= 20 { Ty::LogicalExpression } else if raw == 26 { ASK } else { Ty::BinaryExpression };
        }
        raw += 1;
    }
    t
};
/// Steps that stand behind their operand.
const fn is_step(r: u8) -> bool {
    matches!(r, DOT | QDOT | CALL | INDEX | TAGGED | TAG_HEAD | POSTFIX)
}

macro_rules! views {
    ($($(#[$m:meta])* $name:ident)*) => {$(
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $name<'t>(pub Node<'t>);
        impl<'t> std::ops::Deref for $name<'t> {
            type Target = Node<'t>;
            fn deref(&self) -> &Node<'t> {
                &self.0
            }
        }
        impl<'t> From<$name<'t>> for Node<'t> {
            fn from(x: $name<'t>) -> Node<'t> {
                x.0
            }
        }
    )*};
}
macro_rules! category {
    ($(#[$m:meta])* $name:ident, $kind:ident { $($(#[$vm:meta])* $variant:ident($view:ident) = $($ty:ident)|+,)* }) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq)]
        pub struct $name<'t>(Node<'t>);
        /// The kinds of its category, see there.
        #[derive(Clone, Copy, Debug)]
        pub enum $kind<'t> {
            $($(#[$vm])* $variant($view<'t>),)*
        }
        impl<'t> $name<'t> {
            /// `None` if the node is of another category.
            pub fn cast(n: Node<'t>) -> Option<Self> {
                matches!(n.ty, $($(Ty::$ty)|+)|*).then_some(Self(n))
            }
            pub fn kind(self) -> $kind<'t> {
                match self.0.ty {
                    $($(Ty::$ty)|+ => $kind::$variant($view(self.0)),)*
                    ty => panic!("{ty:?} is no {}", stringify!($name)),
                }
            }
        }
        impl<'t> std::ops::Deref for $name<'t> {
            type Target = Node<'t>;
            #[inline(always)]
            fn deref(&self) -> &Node<'t> {
                &self.0
            }
        }
        impl<'t> From<$name<'t>> for Node<'t> {
            #[inline(always)]
            fn from(x: $name<'t>) -> Node<'t> {
                x.0
            }
        }
        impl std::fmt::Debug for $name<'_> {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                self.kind().fmt(f)
            }
        }
    };
}

category! {
    /// Any expression.
    Expr, ExprKind {
        Name(Leaf) = IdentifierReference,
        This(Leaf) = ThisExpression,
        Super(Leaf) = Super,
        /// `#x` on the left of `in`.
        PrivateName(Leaf) = PrivateIdentifier,
        Literal(Leaf) = StringLiteral | NumericLiteral | BigIntLiteral | RegExpLiteral | BooleanLiteral | NullLiteral,
        Template(Template) = TemplateLiteral,
        Tagged(Tagged) = TaggedTemplateExpression,
        Array(Array) = ArrayExpression,
        Object(Object) = ObjectExpression,
        Function(Function) = Function,
        Arrow(Arrow) = ArrowFunctionExpression,
        Class(Class) = Class,
        /// `a.b`, `a.#b`
        Member(Member) = StaticMemberExpression | PrivateFieldExpression,
        /// `a[b]`
        Index(Index) = ComputedMemberExpression,
        Call(Call) = CallExpression,
        New(New) = NewExpression,
        Import(ImportCall) = ImportExpression,
        /// `import.meta`, `new.target`
        Meta(Leaf) = ImportMeta | NewTarget,
        /// The end of a chain of members and calls with a `?.` in it.
        Chain(Chain) = ChainExpression,
        Unary(Prefix) = UnaryExpression,
        Await(Prefix) = AwaitExpression,
        Yield(Yield) = YieldExpression,
        Update(Update) = UpdateExpression,
        /// Arithmetic, comparisons, `&&`, `||`, `??`, `in`, `instanceof`.
        Binary(Binary) = BinaryExpression | LogicalExpression | PrivateInExpression,
        Conditional(Conditional) = ConditionalExpression,
        Assign(Assign) = AssignmentExpression,
        Sequence(Sequence) = SequenceExpression,
        Paren(Paren) = ParenthesizedExpression,
    }
}
category! {
    /// Any statement, declarations included.
    Stmt, StmtKind {
        Expr(ExprStmt) = ExpressionStatement,
        Block(Block) = BlockStatement,
        Empty(Leaf) = EmptyStatement,
        Debugger(Leaf) = DebuggerStatement,
        Var(Var) = VariableDeclaration,
        Function(Function) = Function,
        Class(Class) = Class,
        If(If) = IfStatement,
        For(For) = ForStatement,
        /// `for in` and `for of`
        ForEach(ForEach) = ForInStatement | ForOfStatement,
        /// `while`, `with`
        While(While) = WhileStatement | WithStatement,
        DoWhile(DoWhile) = DoWhileStatement,
        /// `return`, `throw`
        Return(Return) = ReturnStatement | ThrowStatement,
        /// `break`, `continue`
        Jump(Jump) = BreakStatement | ContinueStatement,
        Try(Try) = TryStatement,
        Switch(Switch) = SwitchStatement,
        Labeled(Labeled) = LabeledStatement,
        Import(Import) = ImportDeclaration,
        Export(Export) = ExportDefaultDeclaration | ExportAllDeclaration | ExportNamedDeclaration | ExportFromDeclaration | ExportDeclaration,
    }
}
category! {
    /// What a declaration, a parameter or an assignment can write to.
    Pattern, PatternKind {
        /// `BindingIdentifier` if it declares, `IdentifierReference` in an assignment.
        Name(Leaf) = BindingIdentifier | IdentifierReference,
        Object(ObjectPattern) = ObjectPattern | ObjectAssignmentTarget,
        Array(ArrayPattern) = ArrayPattern | ArrayAssignmentTarget,
        /// Target with a default value.
        Default(Default) = AssignmentPattern | AssignmentTargetWithDefault,
        Rest(Rest) = BindingRestElement | AssignmentTargetRest,
        Hole(Leaf) = Elision,
        Member(Member) = StaticMemberExpression | PrivateFieldExpression,
        Index(Index) = ComputedMemberExpression,
    }
}
category! {
    /// Argument, array element, property, class member.
    Element, ElementKind {
        Property(Property) = ObjectProperty | BindingProperty | AssignmentTargetPropertyProperty | AssignmentTargetPropertyIdentifier,
        Method(Method) = ObjectMethodProperty | MethodDefinition,
        Field(Field) = PropertyDefinition,
        StaticBlock(StaticBlock) = StaticBlock,
        Spread(Spread) = SpreadElement,
        Rest(Rest) = BindingRestElement | AssignmentTargetRest,
        Hole(Leaf) = Elision,
    }
}
views! {
    /// A single token, or a node without parts.
    Leaf Program Block Body Directive
    ExprStmt Var Declarator If For ForEach While DoWhile Return Jump Try Catch Switch Case Labeled Import Export Specifier Attributes Attribute
    Template Tagged Array Object Function Arrow Class ClassBody Member Index Call New ImportCall Chain Prefix Yield Update Binary Conditional Assign
    Sequence Paren
    Params Param ObjectPattern ArrayPattern Default Rest
    Property Method Field StaticBlock Spread
}

/// Statements of a block, a function body, a file or a `case`.
#[derive(Clone)]
pub struct Statements<'t> {
    tree: &'t Ast<'t>,
    at: usize,
    end: usize,
}
impl Statements<'_> {
    pub fn is_empty(&self) -> bool {
        self.at >= self.end
    }
}
impl<'t> Iterator for Statements<'t> {
    type Item = Stmt<'t>;
    #[inline]
    fn next(&mut self) -> Option<Stmt<'t>> {
        (self.at < self.end).then(|| {
            let s = self.tree.statement_at(self.at);
            self.at = s.end as usize;
            s
        })
    }
}
/// Elements between brackets, or the parts of a declaration or sequence.
#[derive(Clone)]
pub struct List<'t> {
    tree: &'t Ast<'t>,
    at: usize,
    end: usize,
    get: Get<'t>,
}
/// Makes the element at a token, and says where the separator behind it stands. That is not always the
/// end of the node: parentheses around an assignment target are no node, and a hole is its comma.
type Get<'t> = fn(&'t Ast<'t>, usize) -> (Node<'t>, usize);
fn whole(n: Node) -> (Node, usize) {
    (n, n.e())
}
impl<'t> Iterator for List<'t> {
    type Item = Node<'t>;
    #[inline]
    fn next(&mut self) -> Option<Node<'t>> {
        (self.at < self.end).then(|| {
            let (n, e) = (self.get)(self.tree, self.at);
            self.at = e + matches!(self.tree.role(e), SEP | DSEP | SEQ) as usize;
            n
        })
    }
}

impl<'t> Node<'t> {
    #[inline(always)]
    fn s(self) -> usize {
        self.start as usize
    }
    #[inline(always)]
    fn a(self) -> usize {
        self.at as usize
    }
    #[inline(always)]
    fn e(self) -> usize {
        self.end as usize
    }
    #[inline(always)]
    fn role(self, i: usize) -> u8 {
        self.tree.role(i)
    }
    fn list(self, open: usize, get: Get<'t>) -> List<'t> {
        List { tree: self.tree, at: open + 1, end: self.tree.link(open), get }
    }
    /// The same bytes that oxc's AST reports.
    pub fn span(self) -> Span {
        let spans = self.tree.spans;
        if self.ty == Ty::Program {
            return Span::new(0, self.tree.source_len() as u32);
        }
        let mut s = Span::new(spans[self.s()].start, spans[self.e() - 1].end);
        if self.ty == Ty::TemplateElement {
            s.start += 1;
            s.end -= if self.tree.src[s.end as usize - 1] == b'{' { 2 } else { 1 };
        }
        s
    }
    pub fn text(self) -> &'t str {
        self.tree.slice(self.span())
    }
    /// Lexer kind of its anchor: the operator, the keyword, the sort of a literal.
    pub fn token(self) -> u8 {
        self.tree.kind(self.a())
    }
    /// The expression from `start` to `end` that this node ends with.
    #[inline(always)]
    fn last_expr(self, start: usize, end: usize) -> Expr<'t> {
        Expr(if self.last.at == Root::UNKNOWN.at { self.tree.assignment(start, end) } else { self.tree.rooted(start, self.last, end) })
    }
    /// Its end without the `;`.
    #[inline(always)]
    fn before_semi(self) -> usize {
        self.e() - (self.role(self.e() - 1) == SEMI) as usize
    }
    pub fn expr(self) -> Option<Expr<'t>> {
        Expr::cast(self)
    }
    pub fn stmt(self) -> Option<Stmt<'t>> {
        Stmt::cast(self)
    }
    pub fn pattern(self) -> Option<Pattern<'t>> {
        Pattern::cast(self)
    }
    pub fn element(self) -> Option<Element<'t>> {
        Element::cast(self)
    }
}

// ---- statements ----

impl<'t> Program<'t> {
    pub fn directives(&self) -> Directives<'t> {
        Directives { tree: self.tree, at: self.tree.first() }
    }
    /// All statements behind the directives.
    pub fn body(&self) -> Statements<'t> {
        self.tree.statements(self.directives().skip_all(), self.tree.n)
    }
}
#[derive(Clone)]
pub struct Directives<'t> {
    tree: &'t Ast<'t>,
    at: usize,
}
impl Directives<'_> {
    fn skip_all(mut self) -> usize {
        while self.next().is_some() {}
        self.at
    }
}
impl<'t> Iterator for Directives<'t> {
    type Item = Directive<'t>;
    fn next(&mut self) -> Option<Directive<'t>> {
        self.tree.is_directive(self.at).then(|| {
            let i = self.at;
            self.at = self.tree.semi(i + 1);
            Directive(self.tree.node(Ty::Directive, i, i, self.at))
        })
    }
}
impl<'t> Directive<'t> {
    pub fn string(&self) -> Leaf<'t> {
        Leaf(self.tree.leaf(Ty::StringLiteral, self.a()))
    }
}
impl<'t> Block<'t> {
    pub fn body(&self) -> Statements<'t> {
        self.tree.statements(self.a() + 1, self.e() - 1)
    }
}
impl<'t> Body<'t> {
    pub fn directives(&self) -> Directives<'t> {
        Directives { tree: self.tree, at: self.a() + 1 }
    }
    pub fn statements(&self) -> Statements<'t> {
        self.tree.statements(self.directives().skip_all(), self.e() - 1)
    }
}
impl<'t> ExprStmt<'t> {
    pub fn expression(&self) -> Expr<'t> {
        self.last_expr(self.s(), self.before_semi())
    }
}
impl<'t> Var<'t> {
    /// `var`, `let`, `const`, `using`, `await` for `await using`: see [`Node::token`].
    pub fn declarators(&self) -> impl Iterator<Item = Declarator<'t>> + Clone {
        let end = self.e() - (self.role(self.e() - 1) == SEMI) as usize;
        List { tree: self.tree, at: self.a() + 1, end, get: |t, i| whole(t.declarator(i)) }.map(Declarator)
    }
}
impl<'t> Declarator<'t> {
    pub fn pattern(&self) -> Pattern<'t> {
        Pattern(self.tree.binding(self.s()))
    }
    pub fn init(&self) -> Option<Expr<'t>> {
        let e = self.tree.bracket_end(self.s());
        (e < self.e()).then(|| self.last_expr(e + 1, self.e()))
    }
}
/// Expression in the round brackets at `i`, and what stands behind them.
fn head<'t>(n: Node<'t>, i: usize) -> Expr<'t> {
    Expr(n.tree.sequence(i + 1))
}
impl<'t> If<'t> {
    pub fn test(&self) -> Expr<'t> {
        head(self.0, self.a() + 1)
    }
    pub fn consequent(&self) -> Stmt<'t> {
        self.tree.statement_at(self.tree.link(self.a() + 1) + 1)
    }
    pub fn alternate(&self) -> Option<Stmt<'t>> {
        self.behind(self.tree.stmt_end(self.tree.link(self.a() + 1) + 1))
    }
    /// The `else` part, given the end of the other.
    fn behind(&self, e: usize) -> Option<Stmt<'t>> {
        (e < self.e()).then(|| Stmt(self.tree.stmt(e + 1, self.e())))
    }
}
impl<'t> While<'t> {
    pub fn test(&self) -> Expr<'t> {
        head(self.0, self.a() + 1)
    }
    pub fn body(&self) -> Stmt<'t> {
        Stmt(self.tree.stmt(self.tree.link(self.a() + 1) + 1, self.e()))
    }
}
impl<'t> DoWhile<'t> {
    pub fn body(&self) -> Stmt<'t> {
        self.tree.statement_at(self.a() + 1)
    }
    pub fn test(&self) -> Expr<'t> {
        head(self.0, self.body().e() + 1)
    }
}
impl<'t> For<'t> {
    fn semicolons(&self) -> [usize; 2] {
        let j = self.tree.head_of(self.a()) + 1;
        let a = match self.role(j) {
            FOR_SEMI => j,
            VAR => self.tree.declarations(j, false).e(),
            _ => self.tree.sequence(j).e(),
        };
        [a, if self.role(a + 1) == FOR_SEMI { a + 1 } else { self.tree.sequence(a + 1).e() }]
    }
    /// A declaration ([`Var`]) or an expression.
    pub fn init(&self) -> Option<Node<'t>> {
        let j = self.tree.head_of(self.a()) + 1;
        match self.role(j) {
            FOR_SEMI => None,
            VAR => Some(self.tree.declarations(j, false)),
            _ => Some(self.tree.sequence(j)),
        }
    }
    pub fn test(&self) -> Option<Expr<'t>> {
        let [a, b] = self.semicolons();
        (a + 1 < b).then(|| Expr(self.tree.sequence(a + 1)))
    }
    pub fn update(&self) -> Option<Expr<'t>> {
        let b = self.semicolons()[1];
        (self.role(b + 1) != CLOSE).then(|| Expr(self.tree.sequence(b + 1)))
    }
    pub fn body(&self) -> Stmt<'t> {
        Stmt(self.tree.stmt(self.tree.link(self.tree.head_of(self.a())) + 1, self.e()))
    }
}
impl<'t> ForEach<'t> {
    pub fn is_await(&self) -> bool {
        self.role(self.a() + 1) == FOR_AWAIT
    }
    /// A declaration ([`Var`]) or a [`Pattern`].
    pub fn left(&self) -> Node<'t> {
        let j = self.tree.head_of(self.a()) + 1;
        if self.role(j) == VAR { self.tree.declarations(j, false) } else { self.tree.target(self.tree.assignment(j, usize::MAX)) }
    }
    pub fn right(&self) -> Expr<'t> {
        let j = self.tree.head_of(self.a()) + 1;
        let e = if self.role(j) == VAR { self.tree.declarations(j, false).e() } else { self.tree.expr_end(j) };
        Expr(self.tree.sequence(e + 1))
    }
    pub fn body(&self) -> Stmt<'t> {
        Stmt(self.tree.stmt(self.tree.link(self.tree.head_of(self.a())) + 1, self.e()))
    }
}
impl<'t> Return<'t> {
    pub fn argument(&self) -> Option<Expr<'t>> {
        let i = self.a() + 1;
        (i < self.e() && self.role(i) != SEMI).then(|| self.last_expr(i, self.before_semi()))
    }
}
impl<'t> Jump<'t> {
    pub fn label(&self) -> Option<Leaf<'t>> {
        let i = self.a() + 1;
        (i < self.e() && self.role(i) == LABEL).then(|| Leaf(self.tree.leaf(Ty::LabelIdentifier, i)))
    }
}
impl<'t> Labeled<'t> {
    pub fn label(&self) -> Leaf<'t> {
        Leaf(self.tree.leaf(Ty::LabelIdentifier, self.s()))
    }
    pub fn body(&self) -> Stmt<'t> {
        Stmt(self.tree.stmt(self.s() + 2, self.e()))
    }
}
impl<'t> Try<'t> {
    pub fn block(&self) -> Block<'t> {
        self.tree.block(self.a() + 1)
    }
    pub fn handler(&self) -> Option<Catch<'t>> {
        let c = self.block().e();
        (c < self.e() && self.role(c) == CATCH).then(|| Catch(self.tree.catch(c)))
    }
    pub fn finalizer(&self) -> Option<Block<'t>> {
        let e = self.handler().map_or_else(|| self.block().e(), |h| h.e());
        (e < self.e()).then(|| self.tree.block(e + 1))
    }
}
impl<'t> Catch<'t> {
    pub fn param(&self) -> Option<Pattern<'t>> {
        (self.role(self.a() + 1) == CATCH_HEAD).then(|| Pattern(self.tree.binding(self.a() + 2)))
    }
    pub fn body(&self) -> Block<'t> {
        let i = self.a() + 1;
        self.tree.block(if self.role(i) == CATCH_HEAD { self.tree.link(i) + 1 } else { i })
    }
}
impl<'t> Switch<'t> {
    pub fn discriminant(&self) -> Expr<'t> {
        head(self.0, self.a() + 1)
    }
    pub fn cases(&self) -> impl Iterator<Item = Case<'t>> + Clone {
        self.list(self.tree.link(self.a() + 1) + 1, |t, i| whole(t.case(i))).map(Case)
    }
}
impl<'t> Case<'t> {
    /// `None` for `default`.
    pub fn test(&self) -> Option<Expr<'t>> {
        (self.role(self.a()) == CASE).then(|| Expr(self.tree.sequence(self.a() + 1)))
    }
    pub fn body(&self) -> Statements<'t> {
        self.tree.statements(self.test().map_or(self.a() + 1, |t| t.e()) + 1, self.e())
    }
}

// ---- modules ----

impl<'t> Import<'t> {
    /// Default, namespace and named imports; empty for `import "x"`.
    pub fn specifiers(&self) -> impl Iterator<Item = Specifier<'t>> + Clone {
        let (t, mut i) = (self.tree, self.a() + 1);
        std::iter::from_fn(move || {
            while matches!(t.role(i), SEP | IMPORT_SPECS | CLOSE) {
                i += 1;
            }
            let (ty, e) = match t.role(i) {
                BIND if t.role(i - 1) != IMPORT_SPECS => (Ty::ImportDefaultSpecifier, i + 1),
                STAR => (Ty::ImportNamespaceSpecifier, i + 3),
                IMPORTED => (Ty::ImportSpecifier, i + 3),
                SHORT_BIND => (Ty::ImportSpecifier, i + 1),
                _ => return None,
            };
            let s = Specifier(t.node(ty, i, i, e));
            i = e;
            Some(s)
        })
    }
    pub fn source(&self) -> Leaf<'t> {
        let mut i = self.a() + 1;
        while self.role(i) != SOURCE {
            i = self.tree.bracket_end(i);
        }
        Leaf(self.tree.leaf(Ty::StringLiteral, i))
    }
    pub fn attributes(&self) -> Option<Attributes<'t>> {
        attributes(self.0, self.source().e())
    }
}
fn attributes<'t>(n: Node<'t>, i: usize) -> Option<Attributes<'t>> {
    (i < n.e() && n.role(i) == WITH).then(|| Attributes(n.tree.node(Ty::WithClause, i + 1, i + 1, n.tree.link(i + 1) + 1)))
}
impl<'t> Attributes<'t> {
    pub fn entries(&self) -> impl Iterator<Item = Attribute<'t>> + Clone {
        self.list(self.a(), |t, i| whole(t.node(Ty::ImportAttribute, i, i, i + 3))).map(Attribute)
    }
}
impl<'t> Attribute<'t> {
    pub fn key(&self) -> Leaf<'t> {
        Leaf(self.tree.key(self.a()))
    }
    pub fn value(&self) -> Leaf<'t> {
        Leaf(self.tree.leaf(Ty::StringLiteral, self.a() + 2))
    }
}
impl<'t> Specifier<'t> {
    /// The name in the other module (`import`) or in this one (`export`); `None` for a default or
    /// namespace import.
    pub fn name(&self) -> Option<Leaf<'t>> {
        let ty = match self.ty {
            Ty::ImportSpecifier => key_type(self.tree.kind(self.s())),
            Ty::ExportSpecifier if self.role(self.tree.link(self.tree.opener(self.s())?) + 1) != FROM => Ty::IdentifierReference,
            Ty::ExportSpecifier => key_type(self.tree.kind(self.s())),
            _ => return None,
        };
        Some(Leaf(self.tree.leaf(ty, self.s())))
    }
    /// What it is called here (`import`) or outside (`export`).
    pub fn alias(&self) -> Leaf<'t> {
        let i = self.e() - 1;
        Leaf(self.tree.leaf(if self.ty == Ty::ExportSpecifier { key_type(self.tree.kind(i)) } else { Ty::BindingIdentifier }, i))
    }
}
impl<'t> Export<'t> {
    /// The declaration or expression that is exported.
    pub fn declaration(&self) -> Option<Node<'t>> {
        let i = self.a() + 1;
        match self.ty {
            Ty::ExportDeclaration => Some(self.tree.stmt(i, UNKNOWN)),
            Ty::ExportDefaultDeclaration => match self.role(i + 1) {
                FN_DECL | CLASS_DECL => Some(self.tree.stmt(i + 1, UNKNOWN)),
                ASYNC if self.role(i + 2) == FN_DECL => Some(self.tree.stmt(i + 1, UNKNOWN)),
                _ => Some(self.tree.assignment(i + 1, usize::MAX)),
            },
            _ => None,
        }
    }
    pub fn specifiers(&self) -> impl Iterator<Item = Specifier<'t>> + Clone {
        let i = self.a() + 1;
        let end = if self.role(i) == EXPORT_SPECS { self.tree.link(i) } else { i };
        List { tree: self.tree, at: i + 1, end, get: |t, i| whole(t.export_specifier(i)) }.map(Specifier)
    }
    /// `x` in `export * as x from "y"`.
    pub fn namespace(&self) -> Option<Leaf<'t>> {
        let i = self.a() + 1;
        (self.role(i) == STAR && self.role(i + 1) == AS).then(|| Leaf(self.tree.leaf(key_type(self.tree.kind(i + 2)), i + 2)))
    }
    pub fn source(&self) -> Option<Leaf<'t>> {
        let i = self.a() + 1;
        let i = match self.ty {
            Ty::ExportAllDeclaration => i + 2 + 2 * (self.role(i + 1) == AS) as usize,
            Ty::ExportFromDeclaration => self.tree.link(i) + 2,
            _ => return None,
        };
        Some(Leaf(self.tree.leaf(Ty::StringLiteral, i)))
    }
    pub fn attributes(&self) -> Option<Attributes<'t>> {
        attributes(self.0, self.source()?.e())
    }
}

// ---- functions and classes ----

impl<'t> Function<'t> {
    /// `r` among the modifiers in front of the key; for the function of a method.
    fn modifier(&self, r: u8) -> bool {
        let mut i = self.a() - 1;
        if self.role(i) == CLOSE {
            i = self.tree.open(i);
        }
        while i > 0 && matches!(self.role(i - 1), ASYNC | METHOD_STAR) {
            i -= 1;
            if self.role(i) == r {
                return true;
            }
        }
        false
    }
    pub fn is_async(&self) -> bool {
        if self.role(self.a()) == PARAMS { self.modifier(ASYNC) } else { self.start != self.at }
    }
    pub fn is_generator(&self) -> bool {
        if self.role(self.a()) == PARAMS { self.modifier(METHOD_STAR) } else { self.role(self.a() + 1) == FN_STAR }
    }
    pub fn name(&self) -> Option<Leaf<'t>> {
        let i = self.a() + 1 + (self.role(self.a() + 1) == FN_STAR) as usize;
        (self.role(self.a()) != PARAMS && self.role(i) == BIND).then(|| Leaf(self.tree.leaf(Ty::BindingIdentifier, i)))
    }
    pub fn params(&self) -> Params<'t> {
        let i = if self.role(self.a()) == PARAMS { self.a() } else { self.tree.function_params(self.a()) };
        Params(self.tree.params(i))
    }
    pub fn body(&self) -> Body<'t> {
        self.tree.body(self.params().e())
    }
}
impl<'t> Arrow<'t> {
    pub fn is_async(&self) -> bool {
        self.start != self.at
    }
    pub fn params(&self) -> Params<'t> {
        Params(self.tree.params(self.a()))
    }
    /// A [`Body`] or an expression.
    pub fn body(&self) -> Node<'t> {
        let i = self.params().e();
        if self.role(i + 1) == FNBODY { self.tree.body(i + 1).0 } else { self.tree.assignment(i + 1, self.tree.link(i)) }
    }
}
impl<'t> Params<'t> {
    pub fn iter(&self) -> impl Iterator<Item = Param<'t>> + Clone {
        // `x => …` has no brackets.
        let bare = self.role(self.a()) == BIND;
        let (at, end) = if bare { (self.a(), self.e()) } else { (self.a() + 1, self.e() - 1) };
        List { tree: self.tree, at, end, get: |t, i| whole(t.param(i)) }.map(Param)
    }
}
impl<'t> Param<'t> {
    pub fn pattern(&self) -> Pattern<'t> {
        if self.ty == Ty::FormalParameterRest {
            return Pattern(Node { ty: Ty::BindingRestElement, ..self.0 });
        }
        Pattern(self.tree.binding(self.s()))
    }
    pub fn default(&self) -> Option<Expr<'t>> {
        let e = self.tree.bracket_end(self.s());
        (self.ty == Ty::FormalParameter && e < self.e()).then(|| self.last_expr(e + 1, self.e()))
    }
}
impl<'t> Class<'t> {
    pub fn name(&self) -> Option<Leaf<'t>> {
        let i = self.a() + 1;
        (self.role(i) == BIND).then(|| Leaf(self.tree.leaf(Ty::BindingIdentifier, i)))
    }
    fn behind_name(&self) -> usize {
        self.a() + 1 + (self.role(self.a() + 1) == BIND) as usize
    }
    pub fn heritage(&self) -> Option<Expr<'t>> {
        let i = self.behind_name();
        (self.role(i) == EXTENDS).then(|| self.tree.expression_at(i + 1))
    }
    pub fn body(&self) -> ClassBody<'t> {
        let i = self.tree.open(self.e() - 1);
        ClassBody(self.tree.node(Ty::ClassBody, i, i, self.e()))
    }
}
impl<'t> ClassBody<'t> {
    /// Methods, fields and static blocks.
    pub fn members(&self) -> impl Iterator<Item = Element<'t>> + Clone {
        let (t, mut i, end) = (self.tree, self.a() + 1, self.e() - 1);
        std::iter::from_fn(move || {
            while matches!(t.role(i), EMPTY | SEMI) {
                i += 1;
            }
            (i < end).then(|| {
                let m = t.member(i);
                i = m.e();
                Element(m)
            })
        })
    }
}
/// The parts that properties and class members have in common.
macro_rules! keyed {
    ($($name:ident)*) => {$(
        impl<'t> $name<'t> {
            /// A name or literal, or the expression in the brackets if [`Self::is_computed`].
            pub fn key(&self) -> Node<'t> {
                self.tree.key(self.a())
            }
            pub fn is_computed(&self) -> bool {
                self.role(self.a()) == COMPUTED
            }
            pub fn is_static(&self) -> bool {
                self.role(self.s()) == STATIC
            }
        }
    )*};
}
keyed!(Property Method Field);
impl<'t> Property<'t> {
    pub fn is_shorthand(&self) -> bool {
        matches!(self.role(self.a()), SHORT | SHORT_BIND)
    }
    /// An expression, or a [`Pattern`] if the property belongs to one.
    pub fn value(&self) -> Node<'t> {
        let t = self.tree;
        let i = if self.is_shorthand() { self.a() } else { t.bracket_end(self.a()) + 1 };
        match self.ty {
            Ty::ObjectProperty if self.is_shorthand() => t.leaf(Ty::IdentifierReference, i),
            Ty::ObjectProperty => *self.last_expr(i, self.e()),
            Ty::BindingProperty => t.binding_default(i),
            Ty::AssignmentTargetPropertyIdentifier => t.leaf(Ty::IdentifierReference, i),
            _ => t.target_default(i),
        }
    }
    /// Default value of `{ a = 1 } = b`; elsewhere it is part of [`Self::value`].
    pub fn default(&self) -> Option<Expr<'t>> {
        (self.ty == Ty::AssignmentTargetPropertyIdentifier && self.a() + 1 < self.e()).then(|| self.last_expr(self.a() + 2, self.e()))
    }
}
impl<'t> Method<'t> {
    pub fn function(&self) -> Function<'t> {
        let i = self.tree.bracket_end(self.a());
        Function(self.tree.node(Ty::Function, i, i, self.e()))
    }
    fn has(&self, r: u8) -> bool {
        (self.s()..self.a()).any(|i| self.role(i) == r)
    }
    pub fn is_getter(&self) -> bool {
        self.has(GET)
    }
    pub fn is_setter(&self) -> bool {
        self.has(SET)
    }
}
impl<'t> Field<'t> {
    pub fn value(&self) -> Option<Expr<'t>> {
        let i = self.tree.bracket_end(self.a());
        (i < self.e() && self.role(i) == FIELD).then(|| self.last_expr(i + 1, self.before_semi()))
    }
}
impl<'t> StaticBlock<'t> {
    pub fn body(&self) -> Statements<'t> {
        self.tree.statements(self.a() + 1, self.e() - 1)
    }
}

// ---- patterns ----

impl<'t> ObjectPattern<'t> {
    pub fn properties(&self) -> impl Iterator<Item = Element<'t>> + Clone {
        let binding: Get = |t, i| whole(t.binding_property(i));
        self.list(self.a(), if self.ty == Ty::ObjectPattern { binding } else { |t, i| whole(t.target_property(i)) }).map(Element)
    }
}
impl<'t> ArrayPattern<'t> {
    pub fn elements(&self) -> impl Iterator<Item = Pattern<'t>> + Clone {
        let binding: Get = |t, i| match t.role(i) {
            SEP => (t.leaf(Ty::Elision, i), i),
            REST => whole(t.node(Ty::BindingRestElement, i, i, t.bracket_end(i + 1))),
            _ => whole(t.binding_default(i)),
        };
        let target: Get = |t, i| match t.role(i) {
            SEP => (t.leaf(Ty::Elision, i), i),
            REST | SPREAD => whole(t.node_with(Ty::AssignmentTargetRest, i, i, t.walk(i + 1, UNKNOWN))),
            _ => {
                let n = t.target_default(i);
                (n, if n.ty == Ty::AssignmentTargetWithDefault { n.e() } else { t.expr_end(i) })
            }
        };
        self.list(self.a(), if self.ty == Ty::ArrayPattern { binding } else { target }).map(Pattern)
    }
}
impl<'t> Default<'t> {
    pub fn target(&self) -> Pattern<'t> {
        let t = self.tree;
        Pattern(if self.ty == Ty::AssignmentPattern { t.binding(self.s()) } else { t.target(t.assignment(self.s(), self.a())) })
    }
    pub fn value(&self) -> Expr<'t> {
        self.last_expr(self.a() + 1, self.e())
    }
}
impl<'t> Rest<'t> {
    pub fn target(&self) -> Pattern<'t> {
        let (t, i) = (self.tree, self.a() + 1);
        Pattern(if self.ty == Ty::BindingRestElement { t.binding(i) } else { t.target(*self.last_expr(i, self.e())) })
    }
}

// ---- expressions ----

impl<'t> Member<'t> {
    pub fn object(&self) -> Expr<'t> {
        Expr(self.tree.applied_to(self.s(), self.a()))
    }
    pub fn property(&self) -> Leaf<'t> {
        let i = self.a() + 1;
        Leaf(self.tree.leaf(key_type(self.tree.kind(i)), i))
    }
    pub fn is_optional(&self) -> bool {
        self.role(self.a()) == QDOT
    }
}
impl<'t> Index<'t> {
    pub fn object(&self) -> Expr<'t> {
        Expr(self.tree.applied_to(self.s(), self.a()))
    }
    pub fn index(&self) -> Expr<'t> {
        head(self.0, self.a() + self.is_optional() as usize)
    }
    pub fn is_optional(&self) -> bool {
        self.role(self.a()) == QDOT
    }
}
/// Arguments and array elements: expressions, [`Spread`]s, holes.
fn elements<'t>(n: Node<'t>, open: usize) -> impl Iterator<Item = Node<'t>> + Clone + use<'t> {
    n.list(open, |t, i| if t.role(i) == SEP { (t.leaf(Ty::Elision, i), i) } else { whole(t.element(i)) })
}
impl<'t> Call<'t> {
    pub fn callee(&self) -> Expr<'t> {
        Expr(self.tree.applied_to(self.s(), self.a()))
    }
    pub fn arguments(&self) -> impl Iterator<Item = Node<'t>> + Clone + use<'t> {
        elements(self.0, self.a() + self.is_optional() as usize)
    }
    pub fn is_optional(&self) -> bool {
        self.role(self.a()) == QDOT
    }
}
impl<'t> New<'t> {
    pub fn callee(&self) -> Expr<'t> {
        Expr(self.tree.assignment(self.a() + 1, self.tree.new_parts(self.a()).0))
    }
    pub fn arguments(&self) -> impl Iterator<Item = Node<'t>> + Clone + use<'t> {
        let (open, end) = self.tree.new_parts(self.a());
        // Without brackets there is nothing between the two.
        List { tree: self.tree, at: open + 1, end: end - 1, get: |t, i| whole(t.element(i)) }
    }
}
impl<'t> ImportCall<'t> {
    /// The module, then the options.
    pub fn arguments(&self) -> impl Iterator<Item = Node<'t>> + Clone + use<'t> {
        elements(self.0, self.a() + 1)
    }
}
impl<'t> Chain<'t> {
    pub fn expression(&self) -> Expr<'t> {
        Expr(self.tree.step(self.s(), self.a(), self.e()))
    }
}
impl<'t> Tagged<'t> {
    pub fn tag(&self) -> Expr<'t> {
        Expr(self.tree.applied_to(self.s(), self.a()))
    }
    pub fn quasi(&self) -> Template<'t> {
        Template(self.tree.template(self.a()))
    }
}
impl<'t> Template<'t> {
    /// Text and expressions in turn, beginning and ending with text (`TemplateElement`).
    pub fn parts(&self) -> impl Iterator<Item = Node<'t>> + Clone + use<'t> {
        let (t, mut i, end, mut text) = (self.tree, self.a(), self.e(), true);
        std::iter::from_fn(move || {
            (i < end).then(|| {
                let n = if text { t.leaf(Ty::TemplateElement, i) } else { t.sequence(i) };
                text = !text;
                i = n.e();
                n
            })
        })
    }
}
impl<'t> Array<'t> {
    pub fn elements(&self) -> impl Iterator<Item = Node<'t>> + Clone + use<'t> {
        elements(self.0, self.a())
    }
}
impl<'t> Object<'t> {
    pub fn properties(&self) -> impl Iterator<Item = Element<'t>> + Clone + use<'t> {
        self.list(self.a(), |t, i| whole(t.property(i))).map(Element)
    }
}
impl<'t> Prefix<'t> {
    pub fn argument(&self) -> Expr<'t> {
        Expr(self.tree.assignment(self.a() + 1, self.e()))
    }
}
impl<'t> Yield<'t> {
    pub fn is_delegate(&self) -> bool {
        self.role(self.a() + 1) == YIELD_STAR
    }
    pub fn argument(&self) -> Option<Expr<'t>> {
        let i = self.a() + 1 + self.is_delegate() as usize;
        (i < self.e()).then(|| Expr(self.tree.assignment(i, self.e())))
    }
}
impl<'t> Update<'t> {
    pub fn is_prefix(&self) -> bool {
        self.role(self.a()) == PREFIX
    }
    pub fn argument(&self) -> Pattern<'t> {
        let t = self.tree;
        Pattern(t.target(if self.is_prefix() { t.assignment(self.a() + 1, self.e()) } else { t.applied_to(self.s(), self.a()) }))
    }
}
impl<'t> Binary<'t> {
    pub fn left(&self) -> Expr<'t> {
        Expr(self.tree.left(self.s(), self.a()))
    }
    pub fn right(&self) -> Expr<'t> {
        Expr(self.tree.assignment(self.a() + 1, self.e()))
    }
}
impl<'t> Conditional<'t> {
    pub fn test(&self) -> Expr<'t> {
        Expr(self.tree.left(self.s(), self.a()))
    }
    pub fn consequent(&self) -> Expr<'t> {
        self.tree.expression_at(self.a() + 1)
    }
    pub fn alternate(&self) -> Expr<'t> {
        Expr(self.tree.assignment(self.tree.link(self.a()) + 1, self.e()))
    }
}
impl<'t> Assign<'t> {
    pub fn left(&self) -> Pattern<'t> {
        Pattern(self.tree.target(self.tree.applied_to(self.s(), self.a())))
    }
    pub fn right(&self) -> Expr<'t> {
        Expr(self.tree.assignment(self.a() + 1, self.e()))
    }
}
impl<'t> Sequence<'t> {
    pub fn expressions(&self) -> impl Iterator<Item = Expr<'t>> + Clone + use<'t> {
        List { tree: self.tree, at: self.s(), end: self.e(), get: |t, i| whole(t.assignment(i, usize::MAX)) }.map(Expr)
    }
}
impl<'t> Paren<'t> {
    pub fn expression(&self) -> Expr<'t> {
        head(self.0, self.a())
    }
}
impl<'t> Spread<'t> {
    pub fn argument(&self) -> Expr<'t> {
        self.last_expr(self.a() + 1, self.e())
    }
}

// ---- any node: children and parent ----

static LEAF: [bool; 256] = {
    let mut t = [false; 256];
    let list = [
        Ty::IdentifierName, Ty::IdentifierReference, Ty::BindingIdentifier, Ty::LabelIdentifier, Ty::PrivateIdentifier, Ty::ThisExpression, Ty::Super,
        Ty::StringLiteral, Ty::NumericLiteral, Ty::BigIntLiteral, Ty::RegExpLiteral, Ty::BooleanLiteral, Ty::NullLiteral, Ty::TemplateElement, Ty::Elision,
        Ty::EmptyStatement, Ty::DebuggerStatement, Ty::ImportMeta, Ty::NewTarget, Ty::Hashbang,
    ];
    let mut i = 0;
    while i < list.len() {
        t[list[i] as usize] = true;
        i += 1;
    }
    t
};

impl<'t> Node<'t> {
    /// Calls `f` for every child in source order. The tree is the one oxc's AST has, node for node.
    pub fn for_each_child(self, mut f: impl FnMut(Node<'t>)) {
        self.children_until(&mut |n| {
            f(n);
            false
        });
    }
    /// The same until `f` returns true.
    #[inline(always)]
    pub fn children_until(self, f: &mut impl FnMut(Node<'t>) -> bool) -> bool {
        !self.is_leaf() && self.inner_children(f)
    }
    /// Names, literals and other nodes that never have children.
    #[inline(always)]
    pub fn is_leaf(self) -> bool {
        LEAF[self.ty as usize]
    }
    fn inner_children(self, f: &mut impl FnMut(Node<'t>) -> bool) -> bool {
        let t = self.tree;
        macro_rules! all {
            ($($list:expr),* $(,)?) => {{ $(for x in $list { if f(x.into()) { return true; } })* false }};
        }
        match self.ty {
            Ty::Program => {
                let x = Program(self);
                let hashbang = (t.first() == 1).then(|| t.leaf(Ty::Hashbang, 0));
                all!(hashbang, x.directives(), x.body())
            }
            Ty::Directive => f(*Directive(self).string()),
            Ty::BlockStatement => all!(Block(self).body()),
            Ty::FunctionBody => all!(Body(self).directives(), Body(self).statements()),
            Ty::StaticBlock => all!(StaticBlock(self).body()),
            Ty::ExpressionStatement => f(*ExprStmt(self).expression()),
            Ty::VariableDeclaration => all!(Var(self).declarators()),
            Ty::VariableDeclarator => all!([*Declarator(self).pattern()], Declarator(self).init()),
            Ty::IfStatement => {
                let then = If(self).consequent();
                all!([*If(self).test()], [*then], If(self).behind(then.e()))
            }
            Ty::WhileStatement | Ty::WithStatement => all!([*While(self).test()], [*While(self).body()]),
            Ty::DoWhileStatement => all!([*DoWhile(self).body()], [*DoWhile(self).test()]),
            Ty::ForStatement => all!(For(self).init(), For(self).test(), For(self).update(), [*For(self).body()]),
            Ty::ForInStatement | Ty::ForOfStatement => all!([ForEach(self).left()], [*ForEach(self).right()], [*ForEach(self).body()]),
            Ty::ReturnStatement | Ty::ThrowStatement => all!(Return(self).argument()),
            Ty::BreakStatement | Ty::ContinueStatement => all!(Jump(self).label()),
            Ty::LabeledStatement => all!([*Labeled(self).label()], [*Labeled(self).body()]),
            Ty::TryStatement => all!([*Try(self).block()], Try(self).handler(), Try(self).finalizer()),
            Ty::CatchClause => {
                let i = self.a() + 1;
                let param = (self.role(i) == CATCH_HEAD).then(|| t.node(Ty::CatchParameter, i + 1, i, t.link(i)));
                all!(param, [*Catch(self).body()])
            }
            Ty::CatchParameter => f(t.binding(self.s())),
            Ty::SwitchStatement => all!([*Switch(self).discriminant()], Switch(self).cases()),
            Ty::SwitchCase => all!(Case(self).test(), Case(self).body()),
            Ty::ImportDeclaration => all!(Import(self).specifiers(), [*Import(self).source()], Import(self).attributes()),
            Ty::WithClause => all!(Attributes(self).entries()),
            Ty::ImportAttribute => all!([*Attribute(self).key()], [*Attribute(self).value()]),
            Ty::ImportSpecifier | Ty::ImportDefaultSpecifier | Ty::ImportNamespaceSpecifier | Ty::ExportSpecifier => {
                all!(Specifier(self).name(), [*Specifier(self).alias()])
            }
            Ty::ExportDefaultDeclaration | Ty::ExportDeclaration => all!(Export(self).declaration()),
            Ty::ExportAllDeclaration => all!(Export(self).namespace(), Export(self).source(), Export(self).attributes()),
            Ty::ExportNamedDeclaration | Ty::ExportFromDeclaration => all!(Export(self).specifiers(), Export(self).source(), Export(self).attributes()),
            Ty::Function => all!(Function(self).name(), [*Function(self).params()], [*Function(self).body()]),
            Ty::ArrowFunctionExpression => all!([*Arrow(self).params()], [Arrow(self).body()]),
            Ty::FormalParameters => all!(Params(self).iter()),
            Ty::FormalParameter | Ty::FormalParameterRest => all!([*Param(self).pattern()], Param(self).default()),
            Ty::Class => all!(Class(self).name(), Class(self).heritage(), [*Class(self).body()]),
            Ty::ClassBody => all!(ClassBody(self).members()),
            Ty::MethodDefinition | Ty::ObjectMethodProperty => all!([Method(self).key()], [*Method(self).function()]),
            Ty::PropertyDefinition => all!([Field(self).key()], Field(self).value()),
            Ty::AssignmentTargetPropertyIdentifier => all!([Property(self).value()], Property(self).default()),
            Ty::ObjectProperty | Ty::BindingProperty | Ty::AssignmentTargetPropertyProperty => all!([Property(self).key()], [Property(self).value()]),
            Ty::ObjectPattern | Ty::ObjectAssignmentTarget => all!(ObjectPattern(self).properties()),
            Ty::ArrayPattern | Ty::ArrayAssignmentTarget => all!(ArrayPattern(self).elements()),
            Ty::AssignmentPattern | Ty::AssignmentTargetWithDefault => all!([*Default(self).target()], [*Default(self).value()]),
            Ty::BindingRestElement | Ty::AssignmentTargetRest => f(*Rest(self).target()),
            Ty::StaticMemberExpression | Ty::PrivateFieldExpression => all!([*Member(self).object()], [*Member(self).property()]),
            Ty::ComputedMemberExpression => all!([*Index(self).object()], [*Index(self).index()]),
            Ty::CallExpression => all!([*Call(self).callee()], Call(self).arguments()),
            Ty::NewExpression => all!([*New(self).callee()], New(self).arguments()),
            Ty::ImportExpression => all!(ImportCall(self).arguments()),
            Ty::ChainExpression => f(*Chain(self).expression()),
            Ty::TaggedTemplateExpression => all!([*Tagged(self).tag()], [*Tagged(self).quasi()]),
            Ty::TemplateLiteral => all!(Template(self).parts()),
            Ty::ArrayExpression => all!(Array(self).elements()),
            Ty::ObjectExpression => all!(Object(self).properties()),
            Ty::SpreadElement => f(*Spread(self).argument()),
            Ty::UnaryExpression | Ty::AwaitExpression => f(*Prefix(self).argument()),
            Ty::YieldExpression => all!(Yield(self).argument()),
            Ty::UpdateExpression => f(*Update(self).argument()),
            Ty::BinaryExpression | Ty::LogicalExpression | Ty::PrivateInExpression => all!([*Binary(self).left()], [*Binary(self).right()]),
            Ty::ConditionalExpression => all!([*Conditional(self).test()], [*Conditional(self).consequent()], [*Conditional(self).alternate()]),
            Ty::AssignmentExpression => all!([*Assign(self).left()], [*Assign(self).right()]),
            Ty::SequenceExpression => all!(Sequence(self).expressions()),
            Ty::ParenthesizedExpression => f(*Paren(self).expression()),
            _ => false,
        }
    }

    /// The node around this one; `None` for the program.
    pub fn parent(self) -> Option<Node<'t>> {
        if self.ty == Ty::Program {
            return None;
        }
        if let Some(p) = self.operator_around() {
            return Some(p);
        }
        // From the enclosing bracket down to the child that is this node.
        let mut p = self.bracket_around();
        loop {
            let (mut found, mut inside) = (false, None);
            p.children_until(&mut |c| {
                if c.start <= self.start && self.end <= c.end {
                    found = c == self;
                    inside = Some(c);
                }
                found || c.start > self.start
            });
            if found {
                return Some(p);
            }
            p = inside.unwrap_or_else(|| panic!("{self:?} is not in {p:?}"));
        }
    }
    /// The parent of an operand, found from the operators beside it.
    fn operator_around(self) -> Option<Node<'t>> {
        let (t, s, e) = (self.tree, self.s(), self.e());
        // The name behind a dot.
        if s > 0 && self.end == self.start + 1 && matches!(t.role(s - 1), DOT | QDOT) && matches!(self.ty, Ty::IdentifierName | Ty::PrivateIdentifier) {
            return Some(t.step(t.start_of(s - 1), s - 1, e));
        }
        if self.expr().is_none() && !matches!(self.ty, Ty::ObjectAssignmentTarget | Ty::ArrayAssignmentTarget) || self.role(s) == SHORT {
            return None;
        }
        // The end of a run of members and calls with a `?.` in it has a node of its own.
        if self.ty != Ty::ChainExpression && is_link(self.role(self.a())) && self.at > self.start && !is_link(t.role(e)) {
            let mut at = self.a();
            while at > s && is_link(t.role(at)) {
                if t.role(at) == QDOT {
                    return Some(t.node(Ty::ChainExpression, s, self.a(), e));
                }
                at = t.before(at);
            }
        }
        if s > 0 {
            let p = s - 1;
            match t.role(p) {
                BIN | ASSIGN if t.link(p) == e => return Some(t.step(t.start_of(p), p, e)),
                UNARY | PREFIX | AWAIT | YIELD if t.link(p) == e => return Some(t.operand(p, e)),
                YIELD_STAR if t.link(p - 1) == e => return Some(t.operand(p - 1, e)),
                ARROW if t.link(p) == e => {
                    let i = if t.role(p - 1) == BIND { p - 1 } else { t.open(p - 1) };
                    let i = i - (i > 0 && t.role(i - 1) == ASYNC) as usize;
                    return Some(t.operand(i, e));
                }
                COND_Q if t.link(p) == e => return Some(t.step(t.start_of(p), p, t.link(e))),
                COND_C if t.link(p) == e => {
                    let q = t.opener(p)?;
                    return Some(t.step(t.start_of(q), q, e));
                }
                NEW if t.new_parts(p).0 == e => return Some(t.operand(p, t.new_parts(p).1)),
                _ => {}
            }
        }
        // The template behind a tag.
        if matches!(t.role(s), TAGGED | TAG_HEAD) {
            return Some(t.step(t.start_of(s), s, e));
        }
        // Nothing in front takes it, so what stands behind it does.
        t.step_end(e).map(|x| t.step(s, e, x))
    }
    /// The closest enclosing bracket that is a node by itself or together with what it is applied to.
    fn bracket_around(self) -> Node<'t> {
        let (t, mut i) = (self.tree, self.s());
        while let Some(o) = t.opener(i) {
            let ty = match t.role(o) {
                BLOCK => Ty::BlockStatement,
                FNBODY => Ty::FunctionBody,
                CLASS_BODY => Ty::ClassBody,
                OBJECT => Ty::ObjectExpression,
                ARRAY => Ty::ArrayExpression,
                OBJECT_BIND => Ty::ObjectPattern,
                ARRAY_BIND => Ty::ArrayPattern,
                OBJECT_TGT => Ty::ObjectAssignmentTarget,
                ARRAY_TGT => Ty::ArrayAssignmentTarget,
                PARAMS | ARROW_PARAMS => Ty::FormalParameters,
                TPL_HEAD | TAG_HEAD => Ty::TemplateLiteral,
                CALL | INDEX if t.role(o - 1) != IMPORT_CALL => {
                    let at = o - (t.role(o - 1) == QDOT) as usize;
                    return t.step(t.start_of(at), at, t.link(o) + 1);
                }
                // A parenthesis may be part of an assignment target, others belong to a statement.
                _ => {
                    i = o;
                    continue;
                }
            };
            return t.node(ty, o, o, t.link(o) + 1);
        }
        t.program().0
    }
}
