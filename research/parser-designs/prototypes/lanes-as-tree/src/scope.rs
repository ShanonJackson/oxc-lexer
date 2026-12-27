//! Scope analysis over both formats: scopes, symbols, and for every reference the symbol it means.
//!
//! One resolver, two feeds. The resolver needs no second pass: a name keeps a list of its unresolved
//! references, and a scope hands the ones made inside it to its own symbols when it closes. The rules are
//! those of oxc_semantic for JavaScript (hoisting, Annex B functions, parameters that cannot see the
//! body, names of function and class expressions, `arguments`).
use crate::kinds as k;
use crate::roles::*;
use super::view::Ast;
use oxc_ast::ast::*;
use oxc_ast_visit::{VisitJs, walk_js};
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::arch::x86_64::*;
use std::cell::Cell;

pub struct Name {
    key: [u64; 2],
    ptr: *const u8,
    len: u32,
    /// Innermost visible symbol of this name.
    top: u32,
    /// Latest unresolved reference to it.
    refs: u32,
}
#[derive(Clone, Copy)]
pub struct Symbol {
    pub name: u32,
    pub scope: u32,
    /// Byte offset of its first declaration.
    pub pos: u32,
    /// Next outer symbol of the same name.
    outer: u32,
    /// Next symbol of the same scope.
    next: u32,
    /// Innermost scope a `var` or function was hoisted from.
    via: u32,
    /// Name of a function expression, which a parameter may replace.
    own: bool,
}
#[derive(Clone, Copy)]
pub struct Ref {
    pub pos: u32,
    next: u32,
    /// 0: unresolved, a global.
    pub symbol: u32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Block,
    Arrow,
    Function,
    /// Program and static blocks.
    Var,
}
#[derive(Clone, Copy)]
pub struct Scope {
    pub parent: u32,
    /// Where `var` goes.
    var: u32,
    symbols: u32,
    /// References from this one on belong to the scope.
    refs: u32,
    pub kind: Kind,
    pub strict: bool,
}

/// All ids start at 1.
pub struct Resolver {
    table: Vec<u32>,
    names: Vec<Name>,
    pub symbols: Vec<Symbol>,
    pub refs: Vec<Ref>,
    pub scopes: Vec<Scope>,
    cur: u32,
    arguments: u32,
}
impl Default for Resolver {
    fn default() -> Self {
        Self { table: vec![0; 1 << 10], names: Vec::new(), symbols: Vec::new(), refs: Vec::new(), scopes: Vec::new(), cur: 0, arguments: 0 }
    }
}

static MASK: [[u64; 2]; 17] = {
    let mut m = [[0; 2]; 17];
    let mut i = 1;
    while i <= 16 {
        m[i] = if i <= 8 { [u64::MAX >> (64 - 8 * i), 0] } else { [u64::MAX, u64::MAX >> (128 - 8 * i)] };
        i += 1;
    }
    m
};

impl Resolver {
    pub fn begin(&mut self, strict: bool) {
        self.begin_with(strict, 0);
    }
    /// `names`: how many names have a number already, see [`Numbers`].
    fn begin_with(&mut self, strict: bool, names: usize) {
        self.table.fill(0);
        self.names.clear();
        self.symbols.clear();
        self.refs.clear();
        self.scopes.clear();
        self.names.push(Name { key: [0; 2], ptr: std::ptr::null(), len: 0, top: 0, refs: 0 });
        self.symbols.push(Symbol { name: 0, scope: 0, pos: 0, outer: 0, next: 0, via: 0, own: false });
        self.refs.push(Ref { pos: 0, next: 0, symbol: 0 });
        self.scopes.push(Scope { parent: 0, var: 0, symbols: 0, refs: 0, kind: Kind::Var, strict: false });
        self.cur = 0;
        self.arguments = self.intern("arguments\0\0\0\0\0\0\0\0", 9);
        self.names.extend((2..names).map(|_| Name { key: [0; 2], ptr: std::ptr::null(), len: 0, top: 0, refs: 0 }));
        self.enter(Kind::Var);
        self.scopes[1].strict = strict;
    }
    /// Leaves the program: what has not been resolved is global.
    pub fn end(&mut self) {
        while self.cur != 0 {
            self.leave();
        }
    }
    /// A number that depends on every scope, symbol and reference.
    pub fn digest(&self) -> u64 {
        let refs = self.refs.iter().fold(0u64, |h, r| h.wrapping_add(r.pos as u64 * 31 + self.symbols[r.symbol as usize].pos as u64 * 7 + (r.symbol != 0) as u64));
        refs.wrapping_mul(3) + self.symbols.len() as u64 * 1_000_003 + self.scopes.len() as u64
    }

    /// Number of the name in `text[..len]`; `text` has to be readable for 16 bytes.
    #[inline(always)]
    fn intern(&mut self, text: &str, len: usize) -> u32 {
        let p = text.as_ptr();
        // SAFETY: the callers pass text with padding behind it.
        let raw = unsafe { p.cast::<[u64; 2]>().read_unaligned() };
        let m = MASK[len.min(16)];
        let key = [raw[0] & m[0], raw[1] & m[1]];
        let x = (key[0] ^ 0x9E37_79B9_7F4A_7C15).wrapping_mul(0xE703_7ED1_A0B4_28DB) ^ (key[1] ^ len as u64).wrapping_mul(0x8EBC_6AF0_9C88_C6E3);
        let mut at = (x >> 32) as usize ^ (x as usize >> 15);
        loop {
            at &= self.table.len() - 1;
            let n = self.table[at];
            if n == 0 {
                return self.new_name(at, key, p, len);
            }
            let name = &self.names[n as usize];
            if name.key == key && name.len == len as u32 && (len <= 16 || same(name.ptr, p, len)) {
                return n;
            }
            at += 1;
        }
    }
    #[cold]
    #[inline(never)]
    fn new_name(&mut self, at: usize, key: [u64; 2], ptr: *const u8, len: usize) -> u32 {
        let n = self.names.len() as u32;
        self.names.push(Name { key, ptr, len: len as u32, top: 0, refs: 0 });
        self.table[at] = n;
        if self.names.len() * 2 > self.table.len() {
            let size = self.table.len() * 2;
            self.table.clear();
            self.table.resize(size, 0);
            for n in 1..self.names.len() {
                let Name { key, len, .. } = self.names[n];
                let x = (key[0] ^ 0x9E37_79B9_7F4A_7C15).wrapping_mul(0xE703_7ED1_A0B4_28DB) ^ (key[1] ^ len as u64).wrapping_mul(0x8EBC_6AF0_9C88_C6E3);
                let mut at = (x >> 32) as usize ^ (x as usize >> 15);
                while self.table[at & (size - 1)] != 0 {
                    at += 1;
                }
                self.table[at & (size - 1)] = n as u32;
            }
        }
        n
    }

    #[inline(always)]
    pub fn enter(&mut self, kind: Kind) {
        let id = self.scopes.len() as u32;
        let up = self.scopes[self.cur as usize];
        self.scopes.push(Scope {
            parent: self.cur,
            var: if kind == Kind::Block { up.var } else { id },
            symbols: 0,
            refs: self.refs.len() as u32,
            kind,
            strict: up.strict,
        });
        self.cur = id;
    }
    pub fn strict(&mut self) {
        let cur = self.cur as usize;
        self.scopes[cur].strict = true;
    }
    /// Hands the references of the current scope to its symbols.
    #[inline(always)]
    fn settle(&mut self, scope: Scope, pop: bool) {
        let mut s = scope.symbols;
        while s != 0 {
            let sym = self.symbols[s as usize];
            let name = &mut self.names[sym.name as usize];
            let mut r = name.refs;
            while r >= scope.refs && r != 0 {
                let x = &mut self.refs[r as usize];
                x.symbol = s;
                r = x.next;
            }
            name.refs = r;
            if pop {
                name.top = sym.outer;
            }
            s = sym.next;
        }
        if scope.kind == Kind::Function {
            // The implicit `arguments` object: such references go no further out.
            let name = &mut self.names[self.arguments as usize];
            while name.refs >= scope.refs && name.refs != 0 {
                name.refs = self.refs[name.refs as usize].next;
            }
        }
    }
    /// The parameters of the current function are complete: they cannot see what the body declares.
    #[inline(always)]
    pub fn body(&mut self) {
        let cur = self.cur as usize;
        let scope = self.scopes[cur];
        if self.refs.len() as u32 != scope.refs {
            self.settle(scope, false);
            self.scopes[cur].refs = self.refs.len() as u32;
        }
    }
    #[inline(always)]
    pub fn leave(&mut self) {
        let scope = self.scopes[self.cur as usize];
        self.settle(scope, true);
        self.cur = scope.parent;
    }

    #[inline(always)]
    fn reference(&mut self, text: &str, len: usize, pos: u32) {
        let n = self.intern(text, len);
        self.reference_nr(n, pos);
    }
    #[inline(always)]
    fn reference_nr(&mut self, n: u32, pos: u32) {
        let r = self.refs.len() as u32;
        let name = &mut self.names[n as usize];
        self.refs.push(Ref { pos, next: name.refs, symbol: 0 });
        name.refs = r;
    }

    /// The symbol of name `n` in `scope`, one of the open scopes.
    #[inline(always)]
    fn find(&self, n: u32, scope: u32) -> u32 {
        let mut s = self.names[n as usize].top;
        while self.symbols[s as usize].scope > scope {
            s = self.symbols[s as usize].outer;
        }
        if self.symbols[s as usize].scope == scope { s } else { 0 }
    }
    #[inline(always)]
    fn add(&mut self, n: u32, scope: u32, pos: u32, own: bool) {
        let id = self.symbols.len() as u32;
        let name = &mut self.names[n as usize];
        let mut outer = name.top;
        let mut inner = 0;
        while self.symbols[outer as usize].scope > scope {
            inner = outer;
            outer = self.symbols[outer as usize].outer;
        }
        if inner == 0 {
            name.top = id;
        } else {
            self.symbols[inner as usize].outer = id;
        }
        let list = &mut self.scopes[scope as usize].symbols;
        self.symbols.push(Symbol { name: n, scope, pos, outer, next: *list, via: self.cur, own });
        *list = id;
    }
    /// `let`, `const`, class, import, parameter: binds in the current scope.
    #[inline(always)]
    fn lexical(&mut self, text: &str, len: usize, pos: u32) {
        let n = self.intern(text, len);
        self.lexical_nr(n, pos);
    }
    #[inline(always)]
    fn lexical_nr(&mut self, n: u32, pos: u32) {
        let s = self.find(n, self.cur);
        if s == 0 || self.symbols[s as usize].own {
            self.add(n, self.cur, pos, false);
        }
    }
    /// The name of a function expression, inside its own scope.
    #[inline(always)]
    fn own_name(&mut self, text: &str, len: usize, pos: u32) {
        let n = self.intern(text, len);
        self.own_name_nr(n, pos);
    }
    #[inline(always)]
    fn own_name_nr(&mut self, n: u32, pos: u32) {
        // Inside `function arguments() {}` the name means the arguments object: no name, no reference.
        self.add(if n == self.arguments { 0 } else { n }, self.cur, pos, true);
    }
    #[inline(always)]
    fn var(&mut self, text: &str, len: usize, pos: u32) {
        let n = self.intern(text, len);
        self.var_nr(n, pos);
    }
    #[inline(always)]
    fn var_nr(&mut self, n: u32, pos: u32) {
        let scope = self.scopes[self.cur as usize].var;
        let s = self.find(n, scope);
        if s == 0 || self.symbols[s as usize].own {
            self.add(n, scope, pos, false);
        } else {
            self.symbols[s as usize].via = self.cur;
        }
    }
    /// Function declaration; `plain` is neither async nor a generator.
    #[inline(always)]
    fn function(&mut self, text: &str, len: usize, pos: u32, plain: bool) {
        let n = self.intern(text, len);
        self.function_nr(n, pos, plain);
    }
    #[inline(always)]
    fn function_nr(&mut self, n: u32, pos: u32, plain: bool) {
        let scope = self.scopes[self.cur as usize];
        let s = self.find(n, self.cur);
        if s != 0 && !self.symbols[s as usize].own {
            return;
        }
        if scope.var == self.cur {
            return self.add(n, self.cur, pos, false);
        }
        let outer = self.find(n, scope.var);
        // A function or `var` hoisted out of this very block before is the same variable.
        if outer != 0 && self.symbols[outer as usize].via >= self.cur {
            return;
        }
        // Annex B: a plain function in a block of sloppy code is a `var`.
        let hoist = plain && !scope.strict && outer == 0;
        self.add(n, if hoist { scope.var } else { self.cur }, pos, false);
    }
}
#[cold]
#[inline(never)]
fn same(a: *const u8, b: *const u8, len: usize) -> bool {
    // SAFETY: both are names of that length.
    unsafe { std::slice::from_raw_parts(a, len) == std::slice::from_raw_parts(b, len) }
}

// ---- feed from the AST ----

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Lexical,
    Var,
}
struct Feed<'r> {
    r: &'r mut Resolver,
    mode: Mode,
    /// 16 readable bytes for names that do not lie in the source.
    src: std::ops::Range<usize>,
}
impl Feed<'_> {
    /// Name as the resolver wants it.
    #[inline(always)]
    fn text<'a>(&self, n: &Ident<'a>) -> (&'a str, usize) {
        // SAFETY: only turns the lifetime of a copy into that of the text.
        let s: &'a str = unsafe { &*(n.as_str() as *const str) };
        if self.src.contains(&(s.as_ptr() as usize)) { (s, s.len()) } else { escaped(s) }
    }
}
#[cold]
fn escaped<'a>(s: &str) -> (&'a str, usize) {
    // Escaped names are too rare to be worth an arena.
    (Box::leak(format!("{s}{}", "\0".repeat(16)).into_boxed_str()), s.len())
}
fn use_strict(d: &[Directive]) -> bool {
    d.iter().any(Directive::is_use_strict)
}
impl<'a> VisitJs<'a> for Feed<'_> {
    fn enter_scope(&mut self, flags: ScopeFlags, _: &Cell<Option<ScopeId>>) {
        self.r.enter(if flags.contains(ScopeFlags::ClassStaticBlock) { Kind::Var } else { Kind::Block });
    }
    fn leave_scope(&mut self) {
        self.r.leave();
    }
    fn visit_identifier_reference(&mut self, x: &IdentifierReference<'a>) {
        let (s, len) = self.text(&x.name);
        self.r.reference(s, len, x.span.start);
    }
    fn visit_binding_identifier(&mut self, x: &BindingIdentifier<'a>) {
        let (s, len) = self.text(&x.name);
        if self.mode == Mode::Var { self.r.var(s, len, x.span.start) } else { self.r.lexical(s, len, x.span.start) }
    }
    fn visit_variable_declaration(&mut self, x: &VariableDeclaration<'a>) {
        let mode = std::mem::replace(&mut self.mode, if x.kind.is_var() { Mode::Var } else { Mode::Lexical });
        walk_js::walk_variable_declaration(self, x);
        self.mode = mode;
    }
    fn visit_function(&mut self, x: &Function<'a>, _: ScopeFlags) {
        let declaration = x.is_declaration();
        if let Some(id) = &x.id
            && declaration
        {
            let (s, len) = self.text(&id.name);
            self.r.function(s, len, id.span.start, !x.r#async && !x.generator);
        }
        self.r.enter(Kind::Function);
        if let Some(id) = &x.id
            && !declaration
        {
            let (s, len) = self.text(&id.name);
            self.r.own_name(s, len, id.span.start);
        }
        let mode = std::mem::replace(&mut self.mode, Mode::Lexical);
        self.visit_formal_parameters(&x.params);
        self.r.body();
        if let Some(b) = &x.body {
            if use_strict(&b.directives) {
                self.r.strict();
            }
            self.visit_statements(&b.statements);
        }
        self.mode = mode;
        self.r.leave();
    }
    fn visit_arrow_function_expression(&mut self, x: &ArrowFunctionExpression<'a>) {
        self.r.enter(Kind::Arrow);
        let mode = std::mem::replace(&mut self.mode, Mode::Lexical);
        self.visit_formal_parameters(&x.params);
        self.r.body();
        match &x.body {
            ArrowFunctionBody::FunctionBody(b) => {
                if use_strict(&b.directives) {
                    self.r.strict();
                }
                self.visit_statements(&b.statements);
            }
            b => self.visit_expression(b.to_expression()),
        }
        self.mode = mode;
        self.r.leave();
    }
    fn visit_class(&mut self, x: &Class<'a>) {
        let declaration = x.is_declaration();
        let mode = std::mem::replace(&mut self.mode, Mode::Lexical);
        if let Some(id) = &x.id
            && declaration
        {
            self.visit_binding_identifier(id);
        }
        self.r.enter(Kind::Block);
        self.r.strict();
        if let Some(id) = &x.id
            && !declaration
        {
            self.visit_binding_identifier(id);
        }
        if let Some(h) = &x.heritage {
            self.visit_expression(&h.expression);
        }
        self.visit_class_body(&x.body);
        self.mode = mode;
        self.r.leave();
    }
    fn visit_catch_parameter(&mut self, x: &CatchParameter<'a>) {
        let mode = std::mem::replace(&mut self.mode, Mode::Lexical);
        self.visit_binding_pattern(&x.pattern);
        self.mode = mode;
    }
}

/// Scope analysis over oxc's AST.
///
/// # Safety
/// The source of `p` has 16 more readable bytes behind its end.
pub unsafe fn ast(r: &mut Resolver, p: &Program, module: bool) {
    r.begin(module || use_strict(&p.directives));
    let src = p.source_text.as_bytes().as_ptr_range();
    let mut f = Feed { r, mode: Mode::Lexical, src: src.start as usize..src.end as usize };
    f.visit_statements(&p.body);
    r.end();
}

// ---- feed from the tape ----

/// Set of roles for [`scan`]: one bit per upper nibble, a table for the lower and one for the upper half.
pub const fn set(list: &[u8]) -> [[u8; 16]; 2] {
    let mut t = [[0u8; 16]; 2];
    let mut i = 0;
    while i < list.len() {
        t[(list[i] >> 7) as usize][(list[i] & 15) as usize] |= 1 << (list[i] >> 4 & 7);
        i += 1;
    }
    t
}
const EVENTS: [[u8; 16]; 2] = set(&[
    REF, SHORT, SHORT_BIND, BIND, VAR, PARAMS, ARROW_PARAMS, ARROW, FN_DECL, FN_EXPR, FNBODY, CLASS_DECL, CLASS_EXPR, BLOCK, FOR, 70, SWITCH_BODY, WITH, CATCH,
    CATCH_HEAD, STATIC_BLOCK, OBJECT_BIND, ARRAY_BIND, IMPORT, EXPORT_SPECS,
]);

/// Bit `j` of the result: whether token `at + j` has a role in `set`.
///
/// # Safety
/// `roles` has 32 readable bytes from `at` on, and the machine has AVX2.
#[inline(always)]
pub unsafe fn scan(roles: *const u8, at: usize, set: &[[u8; 16]; 2]) -> u32 {
    unsafe {
        let lower = _mm256_broadcastsi128_si256(_mm_loadu_si128(set[0].as_ptr().cast()));
        let upper = _mm256_broadcastsi128_si256(_mm_loadu_si128(set[1].as_ptr().cast()));
        let bits = _mm256_set1_epi64x(0x8040_2010_0804_0201u64 as i64);
        let x = _mm256_loadu_si256(roles.add(at).cast());
        // `pshufb` gives 0 for a byte of 128 or more, so each table answers for its own half.
        let a = _mm256_or_si256(_mm256_shuffle_epi8(lower, x), _mm256_shuffle_epi8(upper, _mm256_xor_si256(x, _mm256_set1_epi8(-128))));
        let b = _mm256_shuffle_epi8(bits, _mm256_and_si256(_mm256_srli_epi16::<4>(x), _mm256_set1_epi8(7)));
        !_mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(a, b), _mm256_setzero_si256())) as u32
    }
}

/// Where the feed gets the number of a name from.
trait Names {
    fn number(&mut self, r: &mut Resolver, i: usize) -> u32;
}
/// Scope analysis over the tape: stops only at names and at tokens that open a scope or change what a
/// name declares. Scopes end where the links say.
pub fn tape(r: &mut Resolver, a: &Ast, atoms: &mut dyn Iterator<Item = (u32, u32)>, cooked: &[u8], module: bool) {
    r.begin(module || strict_directive(a, a.first()));
    let escapes = Escapes { a, atoms, cooked, at: 0 };
    let any = escapes.any();
    feed(r, a, Text { a, escapes, any });
}
/// The same with names that have been numbered before.
pub fn tape_numbered(r: &mut Resolver, a: &Ast, numbers: &Numbers, module: bool) {
    r.begin_with(module || strict_directive(a, a.first()), numbers.count);
    feed(r, a, &numbers.lane[..]);
}
struct Text<'a, 't> {
    a: &'a Ast<'t>,
    escapes: Escapes<'a, 't>,
    any: bool,
}
impl Names for Text<'_, '_> {
    #[inline(always)]
    fn number(&mut self, r: &mut Resolver, i: usize) -> u32 {
        if self.any && self.a.kinds[i] == k::IdentEscaped {
            let (s, len, _) = self.escapes.get(i);
            return r.intern(s, len);
        }
        let s = self.a.spans[i];
        // SAFETY: tokens lie inside the padded source.
        r.intern(unsafe { std::str::from_utf8_unchecked(&self.a.src[s.start as usize..s.end as usize]) }, (s.end - s.start) as usize)
    }
}
impl Names for &[u32] {
    #[inline(always)]
    fn number(&mut self, _: &mut Resolver, i: usize) -> u32 {
        self[i]
    }
}
/// Experiment: the number of every name of a file in a lane of its own. The link slots of names are
/// unused, so a lexer could put it there without more memory.
#[derive(Default)]
pub struct Numbers {
    pub lane: Vec<u32>,
    pub count: usize,
    r: Resolver,
}
impl Numbers {
    /// Numbers what declares and refers to variables; with `ALL_NAMES` property names, too.
    pub fn build<const ALL_NAMES: bool>(&mut self, a: &Ast, atoms: &mut dyn Iterator<Item = (u32, u32)>, cooked: &[u8]) {
        const VARIABLES: [[u8; 16]; 2] = set(&[REF, SHORT, SHORT_BIND, BIND]);
        const EVERY: [[u8; 16]; 2] = set(&[REF, SHORT, SHORT_BIND, BIND, NAME, 39, KEY]);
        self.r.begin(false);
        self.lane.resize(self.lane.len().max(a.n), 0);
        let escapes = Escapes { a, atoms, cooked, at: 0 };
        let any = escapes.any();
        let mut text = Text { a, escapes, any };
        assert!(a.raw.len() >= a.n + 32);
        for at in (0..a.n).step_by(32) {
            // SAFETY: 32 readable bytes, see above.
            let mut m = unsafe { scan(a.raw.as_ptr(), at, if ALL_NAMES { &EVERY } else { &VARIABLES }) };
            while m != 0 {
                let i = at + m.trailing_zeros() as usize;
                m &= m - 1;
                if i < a.n {
                    self.lane[i] = text.number(&mut self.r, i);
                }
            }
        }
        self.count = self.r.names.len();
    }
}

#[inline(always)]
fn feed(r: &mut Resolver, a: &Ast, mut names: impl Names) {
    // Last token of every open scope; the program never ends.
    let mut ends: Vec<u32> = Vec::with_capacity(256);
    ends.push(u32::MAX);
    let mut end = u32::MAX;
    // Per depth: whether names there are declared by `var`.
    let mut is_var = [false; 257];
    let mut skip = a.first();
    macro_rules! name {
        ($i:expr) => {{
            let i = $i;
            (names.number(r, i), a.spans[i].start)
        }};
    }
    macro_rules! open {
        ($kind:expr, $last:expr) => {{
            r.enter($kind);
            end = $last as u32;
            ends.push(end);
        }};
    }
    let mut at = 0;
    while at < a.n {
        // SAFETY: the lanes of an `Ast` have 64 readable bytes behind the last token.
        let mut m = unsafe { scan(a.raw.as_ptr(), at, &EVENTS) };
        while m != 0 {
            let i = at + m.trailing_zeros() as usize;
            m &= m - 1;
            while i as u32 > end {
                r.leave();
                ends.pop();
                end = ends[ends.len() - 1];
            }
            let role = a.raw[i];
            if role == REF {
                if i >= skip {
                    let (n, pos) = name!(i);
                    r.reference_nr(n, pos);
                }
                continue;
            }
            if i < skip || i >= a.n {
                continue;
            }
            match role {
                BIND | SHORT_BIND => {
                    let (n, pos) = name!(i);
                    if a.role(i + 1) == ARROW {
                        open!(Kind::Arrow, arrow_end(a, i + 1));
                        r.lexical_nr(n, pos);
                    } else if is_var[a.frame(i) as usize] {
                        r.var_nr(n, pos);
                    } else {
                        r.lexical_nr(n, pos);
                    }
                }
                VAR => is_var[a.frame(i) as usize] = a.kinds[i] == k::KwVar,
                SHORT => {
                    let (n, pos) = name!(i);
                    r.reference_nr(n, pos);
                }
                BLOCK | SWITCH_BODY => open!(Kind::Block, a.link(i)),
                FN_DECL | FN_EXPR => {
                    let star = a.role(i + 1) == FN_STAR;
                    let own = i + 1 + star as usize;
                    let named = a.role(own) == BIND;
                    let p = own + named as usize;
                    if named && role == FN_DECL {
                        let (n, pos) = name!(own);
                        r.function_nr(n, pos, !star && (i == 0 || a.role(i - 1) != ASYNC));
                    }
                    open!(Kind::Function, a.link(a.link(p) + 1));
                    if named && role == FN_EXPR {
                        let (n, pos) = name!(own);
                        r.own_name_nr(n, pos);
                    }
                    is_var[a.frame(p) as usize + 1] = false;
                    skip = p + 1;
                }
                // A method; the parameters of other functions are skipped above.
                PARAMS => {
                    open!(Kind::Function, a.link(a.link(i) + 1));
                    is_var[a.frame(i) as usize + 1] = false;
                }
                ARROW_PARAMS => {
                    open!(Kind::Arrow, arrow_end(a, a.link(i) + 1));
                    is_var[a.frame(i) as usize + 1] = false;
                }
                ARROW => {
                    if a.role(i + 1) != FNBODY {
                        r.body();
                    }
                }
                FNBODY => {
                    r.body();
                    if strict_directive(a, i + 1) {
                        r.strict();
                    }
                }
                OBJECT_BIND | ARRAY_BIND => {
                    let d = a.frame(i) as usize;
                    is_var[d + 1] = is_var[d];
                }
                // Import attributes.
                WITH if a.role(i + 1) == ATTRS => {}
                FOR | 70 | WITH => {
                    let h = i + 1 + (a.role(i + 1) == FOR_AWAIT) as usize;
                    let b = a.link(h) + 1;
                    open!(Kind::Block, if a.role(b) == BLOCK { a.link(b) } else { a.stmt_end(b) - 1 });
                }
                CATCH => {
                    let b = if a.role(i + 1) == CATCH_HEAD { a.link(i + 1) + 1 } else { i + 1 };
                    open!(Kind::Block, a.link(b));
                }
                CATCH_HEAD => is_var[a.frame(i) as usize + 1] = false,
                CLASS_DECL | CLASS_EXPR => {
                    let named = a.role(i + 1) == BIND;
                    if named && role == CLASS_DECL {
                        let (n, pos) = name!(i + 1);
                        r.lexical_nr(n, pos);
                    }
                    open!(Kind::Block, a.class_end(i) - 1);
                    r.strict();
                    if named && role == CLASS_EXPR {
                        let (n, pos) = name!(i + 1);
                        r.lexical_nr(n, pos);
                    }
                    skip = i + 1 + named as usize;
                }
                STATIC_BLOCK => open!(Kind::Var, a.link(i)),
                IMPORT => {
                    is_var[0] = false;
                    is_var[1] = false;
                }
                // `export { … } from`: names of the other module.
                EXPORT_SPECS if a.role(a.link(i) + 1) == FROM => skip = a.link(i),
                _ => {}
            }
        }
        at += 32;
    }
    r.end();
}
/// Last token of the arrow function with `=>` at `i`.
#[inline(always)]
fn arrow_end(a: &Ast, i: usize) -> usize {
    if a.role(i + 1) == FNBODY { a.link(i + 1) } else { a.link(i) - 1 }
}
/// Whether the directives from token `i` on include `"use strict"`.
#[inline(always)]
fn strict_directive(a: &Ast, i: usize) -> bool {
    a.kinds[i] == k::String && a.role(i) == LIT && strict_slow(a, i)
}
#[cold]
fn strict_slow(a: &Ast, mut i: usize) -> bool {
    while a.role(i) == LIT && a.kinds[i] == k::String && a.step_end(i + 1).is_none() && a.role(i + 1) != SEQ {
        if &a.text(i)[1..a.text(i).len() - 1] == "use strict" {
            return true;
        }
        i = a.semi(i + 1);
    }
    false
}
/// Values of escaped names, which the lexer stores in token order.
struct Escapes<'a, 't> {
    a: &'a Ast<'t>,
    atoms: &'a mut dyn Iterator<Item = (u32, u32)>,
    cooked: &'a [u8],
    at: usize,
}
impl Escapes<'_, '_> {
    fn any(&self) -> bool {
        self.atoms.size_hint().1 != Some(0)
    }
    #[cold]
    #[inline(never)]
    fn get<'x>(&mut self, i: usize) -> (&'x str, usize, u32) {
        while self.at < i {
            if matches!(self.a.kinds[self.at], k::IdentEscaped | k::PrivateIdentEscaped) {
                self.atoms.next();
            }
            self.at += 1;
        }
        self.at = i + 1;
        let (s, e) = self.atoms.next().unwrap();
        let (s, len) = escaped(std::str::from_utf8(&self.cooked[s as usize..e as usize]).unwrap());
        (s, len, self.a.spans[i].start)
    }
}
