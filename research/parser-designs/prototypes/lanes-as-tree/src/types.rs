//! The type of every node as a lane: a complete visit without one decision per token.
//!
//! Most roles stand for one type of node, so a table lookup over 32 tokens at a time finds most types, and the tokens
//! next to them settle most of the rest: a private name behind a dot, a hole in an array, where a statement, a
//! declarator or a parameter begins. What depends on the bracket around it (a colon in a pattern, `;` in a class) or
//! has more than two nodes at one token is left to a loop over a few percent of the tokens.
//!
//! Needs the exact marks for the ends of statements that the format with spans has.
//!
//! Every node has the anchor that [`super::flat::visit`] gives it. The order is that of the tokens; of several nodes at one
//! token the outermost comes first.
use super::flat;
use super::view::*;
use super::visits::Count;
use crate::kinds as k;
use crate::roles::*;
use crate::simd::*;
use oxc_ast::ast_kind::AstType as T;

/// The program is always there, so its type is free to stand for no node.
const NO: T = T::Program;
const NOTHING: u8 = NO as u8;

#[derive(Default)]
pub struct Types {
    /// Two for each token: the type of the innermost node, behind it that of the node around it; `NOTHING` if there is none.
    /// The outer one comes first, so that reading the lane gives the nodes in order.
    lane: Vec<u8>,
    /// Even further out, in order of tokens and from the outermost in.
    more: Vec<(u32, T)>,
    /// Tokens that the tables do not settle.
    rare: Vec<u64>,
    n: usize,
}

pub(super) struct Lut {
    b4: V,
    b5: V,
    b6: V,
    x: V,
}
impl Lut {
    #[inline(always)]
    pub(super) fn new(x: V) -> Self {
        Self { b4: up::<3>(x), b5: up::<2>(x), b6: up::<1>(x), x }
    }
    /// `t[x]` for `x < 160`; the shuffles ignore bits 4 to 6 but not bit 7.
    #[inline(always)]
    pub(super) unsafe fn get(&self, t: &[u8; 160]) -> V {
        unsafe {
            let p = t.as_ptr();
            let lo = and(self.x, b(15));
            macro_rules! r {
                ($i:expr) => {
                    shuf(row(p.add($i * 16)), lo)
                };
            }
            let a = sel(r!(0), r!(1), self.b4);
            let c = sel(r!(2), r!(3), self.b4);
            let d = sel(r!(4), r!(5), self.b4);
            let e = sel(r!(6), r!(7), self.b4);
            let low = sel(sel(a, c, self.b5), sel(d, e, self.b5), self.b6);
            sel(low, sel(r!(8), r!(9), self.b4), self.x)
        }
    }
}

static OWN: [u8; 160] = {
    let mut t = [NOTHING; 160];
    let list = [
        (REF, T::IdentifierReference),
        (BIND, T::BindingIdentifier),
        (SHORT, T::IdentifierReference),
        (SHORT_BIND, T::BindingIdentifier),
        (LABEL, T::LabelIdentifier),
        (THIS, T::ThisExpression),
        (SUPER, T::Super),
        (DOT, T::StaticMemberExpression),
        (QDOT, T::StaticMemberExpression),
        (INDEX, T::ComputedMemberExpression),
        (CALL, T::CallExpression),
        (NEW, T::NewExpression),
        (BIN, T::BinaryExpression),
        (ASSIGN, T::AssignmentExpression),
        (COND_Q, T::ConditionalExpression),
        (UNARY, T::UnaryExpression),
        (PREFIX, T::UpdateExpression),
        (POSTFIX, T::UpdateExpression),
        (AWAIT, T::AwaitExpression),
        (YIELD, T::YieldExpression),
        (SPREAD, T::SpreadElement),
        (REST, T::BindingRestElement),
        (GROUP, T::ParenthesizedExpression),
        (ARRAY, T::ArrayExpression),
        (OBJECT, T::ObjectExpression),
        (PROP_COLON, T::ObjectProperty),
        (OBJECT_BIND, T::ObjectPattern),
        (ARRAY_BIND, T::ArrayPattern),
        (OBJECT_TGT, T::ObjectAssignmentTarget),
        (ARRAY_TGT, T::ArrayAssignmentTarget),
        (TPL_HEAD, T::TemplateElement),
        (TPL_MID, T::TemplateElement),
        (TPL_TAIL, T::TemplateElement),
        (TAG_HEAD, T::TemplateElement),
        (TAGGED, T::TemplateElement),
        (ARROW, T::ArrowFunctionExpression),
        (FN_EXPR, T::Function),
        (FN_DECL, T::Function),
        (PARAMS, T::FormalParameters),
        (ARROW_PARAMS, T::FormalParameters),
        (FNBODY, T::FunctionBody),
        (CLASS_EXPR, T::Class),
        (CLASS_DECL, T::Class),
        (CLASS_BODY, T::ClassBody),
        (STATIC_BLOCK, T::StaticBlock),
        (VAR, T::VariableDeclaration),
        (BLOCK, T::BlockStatement),
        (EMPTY, T::EmptyStatement),
        (IF, T::IfStatement),
        (WHILE, T::WhileStatement),
        (DO, T::DoWhileStatement),
        (WITH, T::WithStatement),
        (FOR_IN, T::ForInStatement),
        (FOR_OF, T::ForOfStatement),
        (SWITCH, T::SwitchStatement),
        (CASE, T::SwitchCase),
        (DEFAULT_CASE, T::SwitchCase),
        (TRY, T::TryStatement),
        (CATCH, T::CatchClause),
        (THROW, T::ThrowStatement),
        (RETURN, T::ReturnStatement),
        (BREAK, T::BreakStatement),
        (CONTINUE, T::ContinueStatement),
        (DEBUGGER, T::DebuggerStatement),
        (LABEL_COLON, T::LabeledStatement),
        (EXPORT, T::ExportDeclaration),
    ];
    let mut i = 0;
    while i < list.len() {
        t[list[i].0 as usize] = list[i].1 as u8;
        i += 1;
    }
    t
};

// Flags by role.
const RARE: u8 = 0x80;
/// An expression statement can start with it.
const START: u8 = 0x40;
/// A statement can follow it.
const BEFORE: u8 = 0x20;
/// Declarators follow it.
const DECLS: u8 = 0x10;
/// Parameters follow it.
const PARAMS_: u8 = 0x08;
/// A comma behind it stands for a hole.
const HOLE: u8 = 0x04;
/// Parameters start with it, not only expressions.
const PATTERN: u8 = 0x02;
static FLAGS: [u8; 160] = {
    const fn put(mut t: [u8; 160], roles: &[u8], bits: u8) -> [u8; 160] {
        let mut i = 0;
        while i < roles.len() {
            t[roles[i] as usize] |= bits;
            i += 1;
        }
        t
    }
    let mut t = [0; 160];
    t = put(t, &[SHORT, SHORT_BIND, SEQ, QDOT, TAGGED, TAG_HEAD, TPL_HEAD, META, IMPORT_CALL, COMPUTED, GROUP, FOR_SEMI, EMPTY], RARE);
    t = put(t, &[OBJECT_BIND, ARRAY_BIND, OBJECT_TGT, ARRAY_TGT, CLASS_BODY, IMPORT, EXPORT, HASHBANG], RARE);
    t = put(t, &[REF, LIT, THIS, SUPER, GROUP, ARRAY, ARRAY_TGT, OBJECT_TGT, OBJECT, TPL_HEAD, UNARY, PREFIX, AWAIT, YIELD, NEW, META], START);
    t = put(t, &[IMPORT_CALL, ARROW_PARAMS, FN_EXPR, CLASS_EXPR, NAME], START);
    t = put(t, &[SEMI, EMPTY, BLOCK, FNBODY, STATIC_BLOCK, CASE_COLON, ELSE, DO, LABEL_COLON, CLOSE, HASHBANG], BEFORE);
    t = put(t, &[VAR, DSEP], DECLS);
    t = put(t, &[PARAMS, ARROW_PARAMS], PARAMS_);
    t = put(t, &[SEP, ARRAY, ARRAY_BIND, ARRAY_TGT], HOLE);
    t = put(t, &[BIND, OBJECT_BIND, ARRAY_BIND], PATTERN);
    t
};

/// Types of literals and names by kind: kinds below 32, then literals among the keywords by their low four bits.
static KINDS: [u8; 48] = {
    let mut t = [NOTHING; 48];
    let list = [
        (k::Ident, T::IdentifierName),
        (k::IdentEscaped, T::IdentifierName),
        (k::PrivateIdent, T::PrivateIdentifier),
        (k::PrivateIdentEscaped, T::PrivateIdentifier),
        (k::Number, T::NumericLiteral),
        (k::BigInt, T::BigIntLiteral),
        (k::String, T::StringLiteral),
        (k::RegExp, T::RegExpLiteral),
        (k::TemplateNoSub, T::TemplateElement),
        (k::TemplateNoSubCooked, T::TemplateElement),
        (32 + (k::KwTrue & 15), T::BooleanLiteral),
        (32 + (k::KwFalse & 15), T::BooleanLiteral),
        (32 + (k::KwNull & 15), T::NullLiteral),
    ];
    let mut i = 0;
    while i < list.len() {
        t[list[i].0 as usize] = list[i].1 as u8;
        i += 1;
    }
    t
};

impl Types {
    pub const fn new() -> Self {
        Self { lane: Vec::new(), more: Vec::new(), rare: Vec::new(), n: 0 }
    }
    /// Finds the types of all nodes of a file.
    pub fn fill(&mut self, a: &Ast) {
        assert!(super::SPANS, "the other format does not mark the ends of statements");
        self.n = a.n;
        if self.lane.len() < 2 * a.n + 256 {
            self.lane.resize(2 * a.n + 256, NOTHING);
            self.rare.resize(a.n / 64 + 2, 0);
        }
        self.more.clear();
        // SAFETY: the lanes of an `Ast` have 64 readable bytes behind the last token, and ours are long enough.
        unsafe { self.tables(a) };
        self.others(a);
    }

    #[inline(never)]
    unsafe fn tables(&mut self, a: &Ast) {
        unsafe {
            let (role, kind, key) = (a.raw.as_ptr(), a.kinds.as_ptr(), a.levels.as_ptr());
            let to = self.lane.as_mut_ptr();
            let (mut pr, mut pf) = (b(SEMI), b(BEFORE));
            for w in 0..a.n.div_ceil(64) {
                let mut rare = 0;
                for h in 0..2 {
                    let i = w * 64 + h * 32;
                    let (r, kd) = (ld(role.add(i)), ld(kind.add(i)));
                    let (nr, nk) = (ld(role.add(i + 1)), ld(kind.add(i + 1)));
                    let lut = Lut::new(r);
                    let f = lut.get(&FLAGS);
                    let (p, q) = (prev1(r, pr), prev1(f, pf));
                    (pr, pf) = (r, f);
                    let is = |x: u8| eq(r, b(x));
                    let was = |x: u8| eq(p, b(x));
                    let next = |x: u8| eq(nr, b(x));
                    let after = |bit: u8| eq(and(q, b(bit)), b(bit));

                    // One type by role, or by kind.
                    let lo = and(kd, b(15));
                    let t = KINDS.as_ptr();
                    let (is_lit, is_name, is_key, is_bind) = (is(LIT), is(NAME), is(KEY), is(BIND));
                    let low = sel(shuf(row(t), lo), shuf(row(t.add(16)), lo), up::<3>(kd));
                    let word = sel(b(T::IdentifierName as u8), shuf(row(t.add(32)), lo), is_lit);
                    let by_kind = sel(low, word, kd);
                    let mut own = sel(lut.get(&OWN), by_kind, or(is_lit, or(is_name, is_key)));
                    let level = and(ld(key.add(i)), b(15));
                    let logical = or(eq(level, b(4)), eq(level, b(5)));
                    own = sel(own, b(T::LogicalExpression as u8), and(is(BIN), logical));
                    let (dot, qdot) = (is(DOT), is(QDOT));
                    let private = or(eq(nk, b(k::PrivateIdent)), eq(nk, b(k::PrivateIdentEscaped)));
                    own = sel(own, b(T::PrivateFieldExpression as u8), and(or(dot, qdot), private));
                    own = andnot(andnot(next(NAME), qdot), own);
                    own = or(own, and(and(is(SEP), after(HOLE)), b(T::Elision as u8)));

                    // What begins here.
                    let arrow = and(is_bind, next(ARROW));
                    let asyncs = and(is(ASYNC), or(next(ARROW_PARAMS), or(next(BIND), next(FN_EXPR))));
                    let starter = or(up::<1>(f), or(arrow, asyncs));
                    let start = and(starter, or(up::<2>(q), eq(level, b(1))));
                    let pattern = andnot(arrow, up::<6>(f));
                    let nobody = or(is(CLOSE), is(REST));
                    let param = or(andnot(nobody, up::<4>(q)), and(was(SEP), pattern));
                    let field = andnot(or(next(PROP_COLON), next(PARAMS)), is_key);
                    let mut outer = and(sel(zero(), b(255), start), b(T::ExpressionStatement as u8));
                    let put = |o: V, m: V, t: T| or(o, and(sel(zero(), b(255), m), b(t as u8)));
                    outer = put(outer, up::<3>(q), T::VariableDeclarator);
                    outer = put(outer, param, T::FormalParameter);
                    outer = put(outer, was(CATCH_HEAD), T::CatchParameter);
                    outer = put(outer, field, T::PropertyDefinition);
                    outer = put(outer, is(REST), T::FormalParameterRest);
                    let (x, y) = (_mm256_unpacklo_epi8(outer, own), _mm256_unpackhi_epi8(outer, own));
                    sv(to.add(2 * i), _mm256_permute2x128_si256::<0x20>(x, y));
                    sv(to.add(2 * i + 32), _mm256_permute2x128_si256::<0x31>(x, y));

                    let member = or(was(DOT), was(QDOT));
                    let method = and(is(PARAMS), or(was(KEY), was(CLOSE)));
                    let template = or(eq(kd, b(k::TemplateNoSub)), eq(kd, b(k::TemplateNoSubCooked)));
                    let directive = and(was(FNBODY), eq(kd, b(k::String)));
                    let odd = or(or(andnot(member, is_name), method), or(and(is_lit, or(template, directive)), arrow));
                    rare |= (mask(or(f, odd)) as u64) << (h * 32);
                }
                *self.rare.get_unchecked_mut(w) = rare;
            }
        }
    }

    fn own(&mut self, i: usize, t: T) {
        self.lane[2 * i + 1] = t as u8;
    }
    fn outer(&mut self, i: usize, t: T) {
        self.lane[2 * i] = t as u8;
    }
    /// Adds a node just around the innermost one.
    fn around(&mut self, i: usize, t: T) {
        let old = std::mem::replace(&mut self.lane[2 * i], t as u8);
        if old != NOTHING {
            self.more.push((i as u32, ty(old)));
        }
    }
    /// Adds a node inside of all others at this token.
    fn inside(&mut self, i: usize, t: T) {
        let old = std::mem::replace(&mut self.lane[2 * i + 1], t as u8);
        if old != NOTHING {
            self.around(i, ty(old));
        }
    }
    /// `"use strict";` and the like from token `i` on.
    fn directives(&mut self, a: &Ast, i: usize) {
        flat::directives(a, i, &mut |t, i| {
            if t == T::Directive {
                self.outer(i, t);
            }
        });
    }
    /// Parentheses around a target leave no node.
    fn ungroup(&mut self, a: &Ast, mut i: usize) {
        self.own(i, NO);
        while a.role(i + 1) == GROUP && a.link(i + 1) + 1 == a.link(i) {
            i += 1;
            self.own(i, NO);
        }
    }

    #[inline(never)]
    fn others(&mut self, a: &Ast) {
        // Ends of the class bodies at each depth, and whether a `for` head there has had its first `;`.
        let mut class = [0usize; 258];
        let mut semi = [false; 258];
        let mut done = 0;
        self.directives(a, a.first());
        for w in 0..a.n.div_ceil(64) {
            let mut m = self.rare[w];
            while m != 0 {
                let i = w * 64 + m.trailing_zeros() as usize;
                m &= m - 1;
                if i < done {
                    continue;
                }
                let d = a.frame(i) as usize;
                match a.role(i) {
                    GROUP => {
                        // Those in patterns are found with the pattern.
                        if flat::is_target_group(a, i, 0) {
                            self.ungroup(a, i);
                        }
                    }
                    PARAMS => {
                        self.around(i, if class[d] > i { T::MethodDefinition } else { T::ObjectMethodProperty });
                        self.around(i, T::Function);
                    }
                    BIND => {
                        self.around(i, T::FormalParameters);
                        self.around(i, T::FormalParameter);
                    }
                    SHORT => {
                        if self.lane[2 * i] == NOTHING {
                            self.around(i, T::ObjectProperty);
                            self.around(i, T::IdentifierName);
                        }
                    }
                    SHORT_BIND => {
                        self.around(i, T::BindingProperty);
                        self.around(i, T::IdentifierName);
                    }
                    LIT if a.kind(i) == k::String => self.directives(a, i),
                    LIT | TPL_HEAD => self.around(i, T::TemplateLiteral),
                    TAGGED | TAG_HEAD => {
                        self.around(i, T::TaggedTemplateExpression);
                        self.around(i, T::TemplateLiteral);
                    }
                    SEQ => {
                        // Each comma leads to the next one.
                        if self.lane[2 * i + 1] != NOTHING {
                            self.own(i, NO);
                        } else {
                            self.own(i, T::SequenceExpression);
                        }
                        let next = a.link(i);
                        if a.role(next) == SEQ {
                            // Any type will do: it says that this is not the first.
                            self.own(next, T::SequenceExpression);
                        }
                    }
                    QDOT => {
                        if flat::first_in_chain(a, i) {
                            self.around(i, T::ChainExpression);
                        }
                    }
                    FOR_SEMI => {
                        if !semi[d] {
                            self.own(i, T::ForStatement);
                        }
                        semi[d] = !semi[d];
                    }
                    CLASS_BODY => class[d + 1] = a.link(i),
                    EMPTY => {
                        if class[d] > i {
                            self.own(i, NO);
                        }
                    }
                    COMPUTED => {
                        if !matches!(a.role(a.link(i) + 1), PARAMS | PROP_COLON) {
                            self.outer(i, T::PropertyDefinition);
                        }
                    }
                    OBJECT_BIND | ARRAY_BIND => self.pattern(a, i + 1),
                    OBJECT_TGT | ARRAY_TGT => self.target(a, i + 1),
                    META => {
                        self.own(i, if a.kind(i) == k::KwNew { T::NewTarget } else { T::ImportMeta });
                        self.own(i + 1, NO);
                        self.own(i + 2, NO);
                    }
                    IMPORT_CALL => {
                        self.own(i, T::ImportExpression);
                        self.own(i + 1, NO);
                    }
                    NAME => self.own(i + 1, T::PrivateInExpression),
                    HASHBANG => self.own(i, T::Hashbang),
                    EXPORT if a.role(i + 1) == EXPORT_DEFAULT => self.own(i, T::ExportDefaultDeclaration),
                    IMPORT => done = self.module(a, i),
                    EXPORT if matches!(a.role(i + 1), STAR | EXPORT_SPECS) => done = self.module(a, i),
                    _ => {}
                }
            }
        }
    }
    /// An import or export without a declaration.
    fn module(&mut self, a: &Ast, i: usize) -> usize {
        fn read(a: &Ast, i: usize, mut f: impl FnMut(T, usize)) -> usize {
            if a.role(i) == IMPORT { flat::import(a, i, &mut f) } else { flat::export(a, i, &mut f) }
        }
        let end = read(a, i, |_, _| {});
        self.lane[2 * i..2 * end].fill(NOTHING);
        read(a, i, |t, i| self.inside(i, t))
    }

    /// The elements or properties of a binding pattern.
    fn pattern(&mut self, a: &Ast, mut j: usize) {
        loop {
            match a.role(j) {
                CLOSE => return,
                REST => self.outer(j, NO),
                BIND => self.outer(j, NO),
                OBJECT_BIND | ARRAY_BIND | COMPUTED => {
                    self.outer(j, NO);
                    j = a.link(j);
                }
                PROP_COLON => self.own(j, T::BindingProperty),
                DEFAULT => {
                    self.own(j, T::AssignmentPattern);
                    j = a.link(j);
                    continue;
                }
                _ => {}
            }
            j += 1;
        }
    }
    /// The same for targets of assignments.
    fn target(&mut self, a: &Ast, mut j: usize) {
        loop {
            j = match a.role(j) {
                CLOSE => return,
                SEP | KEY => j + 1,
                REST | SPREAD => {
                    self.outer(j, NO);
                    self.own(j, T::AssignmentTargetRest);
                    j + 1
                }
                SHORT => {
                    self.outer(j, T::AssignmentTargetPropertyIdentifier);
                    if a.role(j + 1) == DEFAULT { a.link(j + 1) } else { j + 1 }
                }
                COMPUTED => a.link(j) + 1,
                PROP_COLON => {
                    self.own(j, T::AssignmentTargetPropertyProperty);
                    j + 1
                }
                DEFAULT => {
                    self.own(j, T::AssignmentTargetWithDefault);
                    a.link(j)
                }
                r => {
                    let mut e = a.operand_end(j);
                    if r == GROUP && matches!(a.role(e), SEP | CLOSE | DEFAULT) {
                        self.ungroup(a, j);
                    }
                    while let Some(x) = a.step_end(e) {
                        e = x;
                    }
                    e
                }
            };
        }
    }

    // ---- reading ----

    /// Nodes in half a word of tokens, a bit for each entry of the lane.
    #[inline(always)]
    fn mask(&self, w: usize, hit: impl Fn(V) -> V) -> u64 {
        // SAFETY: the lane goes on for 128 entries behind the last token.
        unsafe {
            let p = self.lane.as_ptr().add(w * 64);
            mask(hit(ld(p))) as u64 | (mask(hit(ld(p.add(32)))) as u64) << 32
        }
    }
    /// Calls `f` with the type and anchor of every node, in the order of the tokens.
    #[inline(always)]
    pub fn for_each(&self, mut f: impl FnMut(T, usize)) {
        f(T::Program, 0);
        let mut more = self.more.iter().peekable();
        for w in 0..self.n.div_ceil(32) {
            let mut m = !self.mask(w, |v| eq(v, zero()));
            let end = (w as u32 + 1) * 32;
            if unlikely(more.peek().is_some_and(|x| x.0 < end)) {
                while m != 0 {
                    let e = w * 64 + m.trailing_zeros() as usize;
                    m &= m - 1;
                    while let Some(x) = more.next_if(|x| x.0 as usize == e / 2) {
                        f(x.1, e / 2);
                    }
                    f(ty(self.lane[e]), e / 2);
                }
                continue;
            }
            while m != 0 {
                let e = w * 64 + m.trailing_zeros() as usize;
                m &= m - 1;
                // SAFETY: the bit comes from this entry.
                f(ty(unsafe { *self.lane.get_unchecked(e) }), e / 2);
            }
        }
    }
    /// The anchors of all nodes of one type, in order.
    pub fn all(&self, t: T) -> impl Iterator<Item = usize> + '_ {
        let mut more: Vec<u32> = self.more.iter().filter(|x| x.1 == t).map(|x| x.0).collect();
        more.reverse();
        let (mut w, mut m) = (0, 0u64);
        std::iter::from_fn(move || {
            while m == 0 {
                if w * 32 >= self.n {
                    return None;
                }
                m = self.mask(w, |v| eq(v, b(t as u8)));
                w += 1;
                while more.last().is_some_and(|&i| (i as usize) < w * 32) {
                    m |= 1 << (2 * more.pop().unwrap() % 64);
                }
            }
            let e = (w - 1) * 64 + m.trailing_zeros() as usize;
            m &= m - 1;
            Some(e / 2)
        })
    }
    /// Nodes by type.
    pub fn count(&self) -> Count {
        // Several tables, because the same type often comes twice in a row.
        let mut c = [[0u32; 256]; 4];
        for w in 0..self.n.div_ceil(4) {
            // SAFETY: as in `mask`.
            let x = unsafe { self.lane.as_ptr().add(w * 8).cast::<u64>().read_unaligned() };
            // The outer ones are few.
            for j in 0..4 {
                c[j][(x >> (16 * j + 8)) as u8 as usize] += 1;
            }
            if x & 0x00FF_00FF_00FF_00FF != 0 {
                for j in 0..4 {
                    c[j][(x >> (16 * j)) as u8 as usize] += 1;
                }
            }
        }
        let mut sum = Count::default();
        for t in 0..256 {
            sum.0[t] = c.iter().map(|c| c[t]).sum();
        }
        for x in &self.more {
            sum.0[x.1 as usize] += 1;
        }
        // `NOTHING` is the type of the program, of which there is one.
        sum.0[NOTHING as usize] = 1;
        sum
    }
}

fn ty(t: u8) -> T {
    // SAFETY: the lanes hold discriminants of `AstType` only.
    unsafe { std::mem::transmute(t) }
}
