//! Five lint rules over both formats, with the logic of oxlint's rules at default options:
//! no-debugger, eqeqeq, no-empty, no-unused-labels, no-dupe-keys.
//!
//! `R` selects rules at compile time, so a rule on its own pays only for itself.
//! [`tape`] scans the lanes, [`ast`] is one visitor, [`nodes`] runs over the node table that
//! oxc_semantic builds and oxlint uses.
use super::build::name_hash;
use crate::kinds as k;
use crate::roles::*;
use super::scope::{scan, set};
use super::values::Values;
use super::view::Ast;
use oxc_ast::AstKind;
use oxc_ast::ast::*;
use oxc_ast_visit::{VisitJs, walk_js};
use oxc_lexer::Tokens;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use std::arch::x86_64::*;
use std::borrow::Cow;

pub const DEBUGGER_RULE: u32 = 1;
pub const EQEQEQ_RULE: u32 = 2;
pub const EMPTY_RULE: u32 = 4;
pub const LABELS_RULE: u32 = 8;
pub const KEYS_RULE: u32 = 16;
pub const ALL: u32 = 31;

#[derive(Default)]
pub struct Linter {
    /// Byte offset and rule of every finding.
    pub found: Vec<(u32, u32)>,
    keys: Keys<'static>,
}
impl Linter {
    /// Does not depend on the order of the findings.
    pub fn digest(&self) -> u64 {
        self.found.iter().map(|&(p, r)| p as u64 * 64 + r as u64).sum::<u64>() + ((self.found.len() as u64) << 48)
    }
}

// ---- duplicate keys ----

struct Key<'a> {
    hash: u32,
    /// Number of the object literal it stands in.
    object: u32,
    get: bool,
    set: bool,
    name: Cow<'a, [u8]>,
}
/// All keys of a file, in one hash table with the object as part of the key.
#[derive(Default)]
pub(crate) struct Keys<'a> {
    table: Vec<u32>,
    list: Vec<Key<'a>>,
}
impl<'a> Keys<'a> {
    /// Keeps the memory, but nothing of the old lifetime.
    pub(crate) fn recycle<'b>(self) -> Keys<'b> {
        let mut table = self.table;
        table.truncate(1 << 10);
        table.fill(0);
        table.resize(1 << 10, 0);
        let mut list = self.list;
        list.clear();
        Keys { table, list: list.into_iter().map(|_| unreachable!()).collect() }
    }
    #[inline(always)]
    fn slot(hash: u32, object: u32) -> usize {
        ((hash ^ object.wrapping_mul(0x9E37_79B9)) as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93) as usize >> 20
    }
    /// Defines a key; whether that repeats an earlier definition.
    #[inline(always)]
    pub(crate) fn define(&mut self, object: u32, hash: u32, name: Cow<'a, [u8]>, get: bool, set: bool) -> bool {
        let mut at = Self::slot(hash, object);
        loop {
            at &= self.table.len() - 1;
            let e = self.table[at];
            if e == 0 {
                self.table[at] = self.list.len() as u32 + 1;
                self.list.push(Key { hash, object, get, set, name });
                if self.list.len() * 2 > self.table.len() {
                    self.grow();
                }
                return false;
            }
            let x = &mut self.list[e as usize - 1];
            if x.hash == hash && x.object == object && x.name == name {
                let again = get & x.get | set & x.set;
                x.get |= get;
                x.set |= set;
                return again;
            }
            at += 1;
        }
    }
    #[cold]
    #[inline(never)]
    fn grow(&mut self) {
        let size = self.table.len() * 2;
        self.table.clear();
        self.table.resize(size, 0);
        for (i, x) in self.list.iter().enumerate() {
            let mut at = Self::slot(x.hash, x.object) & (size - 1);
            while self.table[at] != 0 {
                at = (at + 1) & (size - 1);
            }
            self.table[at] = i as u32 + 1;
        }
    }
}

/// Between two braces without a token between them, a slash can only start a comment.
#[inline(always)]
fn has_comment(src: &[u8], s: u32, e: u32) -> bool {
    src[s as usize..e as usize].contains(&b'/')
}

// ---- tape ----

const KEY_ROLES: [[u8; 16]; 2] = set(&[OBJECT, KEY, SHORT, COMPUTED, OBJECT_BIND, OBJECT_TGT, CLASS_BODY, EXPORT_SPECS, ATTRS]);

struct Label {
    token: usize,
    end: usize,
    used: bool,
}

pub fn tape<'t, const R: u32>(l: &mut Linter, a: &Ast<'t>, t: &'t Tokens) {
    let found = &mut l.found;
    found.clear();
    let mut values = Values::new(a, t);
    let mut labels: Vec<Label> = Vec::new();
    let mut keys = if R & KEYS_RULE != 0 { std::mem::take(&mut l.keys).recycle() } else { Keys::default() };
    // The object literal whose frame has this depth, 0 for any other bracket.
    let mut object = [0u32; 257];
    let mut objects = 0;
    assert!(a.raw.len() >= a.n + 33 && a.kinds.len() >= a.n + 33);
    let bits = |m: __m256i| unsafe { _mm256_movemask_epi8(m) as u32 };
    let mut at = 0;
    while at < a.n {
        // SAFETY: both lanes have at least 33 readable bytes from `at` on, see above.
        let (r, kd, next) = unsafe {
            (_mm256_loadu_si256(a.raw.as_ptr().add(at).cast()), _mm256_loadu_si256(a.kinds.as_ptr().add(at).cast()), _mm256_loadu_si256(a.kinds.as_ptr().add(at + 1).cast()))
        };
        let is = |v: __m256i, x: u8| unsafe { _mm256_cmpeq_epi8(v, _mm256_set1_epi8(x as i8)) };
        let or = |x, y| unsafe { _mm256_or_si256(x, y) };
        if R & DEBUGGER_RULE != 0 {
            let mut m = bits(is(r, DEBUGGER));
            while m != 0 {
                found.push((a.spans[at + m.trailing_zeros() as usize].start, DEBUGGER_RULE));
                m &= m - 1;
            }
        }
        if R & EQEQEQ_RULE != 0 {
            let mut m = bits(or(is(kd, k::EqEq), is(kd, k::BangEq)));
            while m != 0 {
                found.push((a.spans[at + m.trailing_zeros() as usize].start, EQEQEQ_RULE));
                m &= m - 1;
            }
        }
        if R & EMPTY_RULE != 0 {
            let blocks = or(is(r, BLOCK), is(r, SWITCH_BODY));
            let mut m = bits(unsafe { _mm256_and_si256(blocks, is(next, k::RBrace)) });
            while m != 0 {
                let i = at + m.trailing_zeros() as usize;
                m &= m - 1;
                if a.raw[i] == SWITCH_BODY || !has_comment(a.src, a.spans[i].end, a.spans[i + 1].start) {
                    found.push((a.spans[i].start, EMPTY_RULE));
                }
            }
        }
        if R & LABELS_RULE != 0 {
            let mut m = bits(is(r, LABEL));
            while m != 0 {
                let i = at + m.trailing_zeros() as usize;
                m &= m - 1;
                if i < a.n {
                    label(a, &mut values, &mut labels, i, found);
                }
            }
        }
        if R & KEYS_RULE != 0 {
            // SAFETY: as above.
            let mut m = unsafe { scan(a.raw.as_ptr(), at, &KEY_ROLES) };
            while m != 0 {
                let i = at + m.trailing_zeros() as usize;
                m &= m - 1;
                let f = a.frame(i) as usize;
                let role = a.raw[i];
                if role != KEY && role != SHORT && role != COMPUTED {
                    objects += (role == OBJECT) as u32;
                    object[f + 1] = if role == OBJECT { objects } else { 0 };
                    continue;
                }
                let o = object[f];
                if o == 0 || i >= a.n {
                    continue;
                }
                let mut name = i;
                if role == COMPUTED {
                    if a.link(i) != i + 2 || a.role(i + 1) != LIT {
                        continue;
                    }
                    name = i + 1;
                }
                let before = a.role(i - 1);
                let text = values.name(a, name);
                if role == KEY && text.len() == 9 && a.role(i + 1) == PROP_COLON && *text == *b"__proto__" {
                    continue;
                }
                // Reported at the key, without the brackets.
                if keys.define(o, hash(&text), text, before != SET, before != GET) {
                    found.push((a.spans[name].start, KEYS_RULE));
                }
            }
        }
        at += 32;
    }
    for x in labels.into_iter().filter(|x| !x.used) {
        found.push((a.spans[x.token].start, LABELS_RULE));
    }
    if R & KEYS_RULE != 0 {
        l.keys = keys.recycle();
    }
}
#[inline(always)]
pub(crate) fn hash(name: &[u8]) -> u32 {
    if name.is_empty() {
        return 0;
    }
    // Decoded names need not have anything behind them: what is not used of a short one is read from elsewhere.
    static ELSEWHERE: [u8; 4] = [0; 4];
    let wide = std::hint::select_unpredictable(name.len() < 4, ELSEWHERE.as_ptr(), name.as_ptr());
    // SAFETY: the name is not empty, and `wide` has four bytes if the name has not.
    unsafe { name_hash(name.as_ptr(), wide, name.len()) }
}
/// A label is defined in front of a `:` and used behind `break` or `continue`.
#[cold]
#[inline(never)]
fn label<'t>(a: &Ast<'t>, values: &mut Values<'t>, labels: &mut Vec<Label>, i: usize, found: &mut Vec<(u32, u32)>) {
    while labels.last().is_some_and(|x| x.end <= i) {
        let x = labels.pop().unwrap();
        if !x.used {
            found.push((a.spans[x.token].start, LABELS_RULE));
        }
    }
    if a.role(i + 1) == LABEL_COLON {
        labels.push(Label { token: i, end: a.stmt_end(i + 2), used: false });
        return;
    }
    let name = values.name(a, i);
    if let Some(x) = labels.iter_mut().rev().find(|x| values.name(a, x.token) == name) {
        x.used = true;
    }
}

// ---- AST ----

/// The first such byte from `p` on that does not stand in a comment.
#[inline(always)]
fn behind(src: &[u8], mut p: usize, is: impl Fn(u8) -> bool) -> usize {
    while !is(src[p]) {
        p += match &src[p..p + 2] {
            b"//" => line_end(&src[p..]),
            b"/*" => src[p + 2..].windows(2).position(|w| w == b"*/").unwrap() + 4,
            _ => 1,
        };
    }
    p
}
#[cold]
fn line_end(src: &[u8]) -> usize {
    (0..src.len())
        .find(|&i| matches!(src[i], b'\n' | b'\r') || src[i..].starts_with("\u{2028}".as_bytes()) || src[i..].starts_with("\u{2029}".as_bytes()))
        .unwrap_or(src.len())
}

struct Open<'a> {
    name: Ident<'a>,
    span: Span,
    used: bool,
}
struct Rules<'l, 'a, const R: u32> {
    src: &'a [u8],
    found: &'l mut Vec<(u32, u32)>,
    keys: Keys<'a>,
    objects: u32,
    labels: Vec<Open<'a>>,
}
impl<'a, const R: u32> Rules<'_, 'a, R> {
    #[inline(always)]
    fn binary(&mut self, x: &BinaryExpression<'a>) {
        if matches!(x.operator, BinaryOperator::Equality | BinaryOperator::Inequality) {
            // The AST does not say where the operator stands.
            let p = behind(self.src, x.left.span().end as usize, |c| matches!(c, b'=' | b'!'));
            self.found.push((p as u32, EQEQEQ_RULE));
        }
    }
    #[inline(always)]
    fn block(&mut self, x: &BlockStatement<'a>) {
        if x.body.is_empty() && !has_comment(self.src, x.span.start, x.span.end) {
            self.found.push((x.span.start, EMPTY_RULE));
        }
    }
    #[inline(always)]
    fn switch(&mut self, x: &SwitchStatement<'a>) {
        if x.cases.is_empty() {
            // Same place as on the tape, the brace.
            let p = behind(self.src, x.discriminant.span().end as usize, |c| c == b'{');
            self.found.push((p as u32, EMPTY_RULE));
        }
    }
    fn label_open(&mut self, x: &LabeledStatement<'a>) {
        self.labels.push(Open { name: x.label.name, span: x.span, used: false });
    }
    fn label_close(&mut self) {
        let x = self.labels.pop().unwrap();
        if !x.used {
            self.found.push((x.span.start, LABELS_RULE));
        }
    }
    #[inline(always)]
    fn jump(&mut self, label: &Option<LabelIdentifier<'a>>) {
        if let Some(l) = label
            && let Some(x) = self.labels.iter_mut().rev().find(|x| x.name == l.name)
        {
            x.used = true;
        }
    }
    #[inline(always)]
    fn object(&mut self, x: &ObjectExpression<'a>) {
        if x.properties.len() <= 1 {
            return;
        }
        self.objects += 1;
        for p in &x.properties {
            let (key, get, set, value) = match p {
                ObjectPropertyKind::ObjectProperty(p) => (&p.key, true, true, !p.key.is_computed() && !p.shorthand),
                ObjectPropertyKind::MethodProperty(p) => (&p.key, p.kind != ObjectMethodKind::Set, p.kind != ObjectMethodKind::Get, false),
                ObjectPropertyKind::SpreadProperty(_) => continue,
            };
            let own = |s: String| {
                let h = parts(Ident::from(s.as_str())).2;
                (h, Cow::Owned(s.into_bytes()))
            };
            let (hash, name): (u32, Cow<'a, [u8]>) = match key {
                PropertyKey::StaticIdentifier(k) => (parts(k.name).2, Cow::Borrowed(k.name.as_str().as_bytes())),
                PropertyKey::StaticStringLiteral(k) | PropertyKey::StringLiteral(k) => match k.value.as_str() {
                    Some(s) => (parts(Ident::from(s)).2, Cow::Borrowed(s.as_bytes())),
                    None => own(k.value.display().to_string()),
                },
                PropertyKey::StaticNumericLiteral(k) | PropertyKey::NumericLiteral(k) => {
                    // The same short cut as for the tape.
                    let raw = k.raw.as_ref().unwrap().as_str();
                    let b = raw.as_bytes();
                    if b.len() < 16 && b.iter().all(u8::is_ascii_digit) && (b[0] != b'0' || b.len() == 1) {
                        (parts(Ident::from(raw)).2, Cow::Borrowed(b))
                    } else {
                        use oxc_syntax::number::ToJsString;
                        own(k.value.to_js_string())
                    }
                }
                PropertyKey::BooleanLiteral(k) => own(k.as_str().to_string()),
                k => match k.static_name() {
                    Some(n) => own(n.as_js_str().display().to_string()),
                    None => continue,
                },
            };
            if value && name.len() == 9 && *name == *b"__proto__" {
                continue;
            }
            if self.keys.define(self.objects, hash, name, get, set) {
                self.found.push((key.span().start, KEYS_RULE));
            }
        }
    }
}
/// Pointer, length and hash of a name.
#[inline(always)]
fn parts(n: Ident) -> (u64, u32, u32) {
    // SAFETY: plain data of the same size; the layout is checked by the tests of the builder.
    unsafe { std::mem::transmute(n) }
}
impl<'a, const R: u32> VisitJs<'a> for Rules<'_, 'a, R> {
    fn visit_debugger_statement(&mut self, x: &DebuggerStatement) {
        if R & DEBUGGER_RULE != 0 {
            self.found.push((x.span.start, DEBUGGER_RULE));
        }
    }
    fn visit_binary_expression(&mut self, x: &BinaryExpression<'a>) {
        if R & EQEQEQ_RULE != 0 {
            self.binary(x);
        }
        walk_js::walk_binary_expression(self, x);
    }
    fn visit_block_statement(&mut self, x: &BlockStatement<'a>) {
        if R & EMPTY_RULE != 0 {
            self.block(x);
        }
        walk_js::walk_block_statement(self, x);
    }
    fn visit_switch_statement(&mut self, x: &SwitchStatement<'a>) {
        if R & EMPTY_RULE != 0 {
            self.switch(x);
        }
        walk_js::walk_switch_statement(self, x);
    }
    fn visit_labeled_statement(&mut self, x: &LabeledStatement<'a>) {
        if R & LABELS_RULE != 0 {
            self.label_open(x);
        }
        walk_js::walk_labeled_statement(self, x);
        if R & LABELS_RULE != 0 {
            self.label_close();
        }
    }
    fn visit_break_statement(&mut self, x: &BreakStatement<'a>) {
        if R & LABELS_RULE != 0 {
            self.jump(&x.label);
        }
    }
    fn visit_continue_statement(&mut self, x: &ContinueStatement<'a>) {
        if R & LABELS_RULE != 0 {
            self.jump(&x.label);
        }
    }
    fn visit_object_expression(&mut self, x: &ObjectExpression<'a>) {
        if R & KEYS_RULE != 0 {
            self.object(x);
        }
        walk_js::walk_object_expression(self, x);
    }
}
fn rules<'l, 'a, const R: u32>(found: &'l mut Vec<(u32, u32)>, keys: &mut Keys<'static>, src: &'a str) -> Rules<'l, 'a, R> {
    found.clear();
    let keys = if R & KEYS_RULE != 0 { std::mem::take(keys).recycle() } else { Keys::default() };
    Rules { src: src.as_bytes(), found, keys, objects: 0, labels: Vec::new() }
}
pub fn ast<const R: u32>(l: &mut Linter, p: &Program) {
    let mut v = rules::<R>(&mut l.found, &mut l.keys, p.source_text);
    v.visit_statements(&p.body);
    if R & KEYS_RULE != 0 {
        l.keys = v.keys.recycle();
    }
}
/// Like oxlint, but with all rules in one loop: goes over the nodes in tree order.
pub fn nodes<const R: u32>(l: &mut Linter, s: &Semantic) {
    let mut v = rules::<R>(&mut l.found, &mut l.keys, s.source_text());
    for n in s.nodes().iter() {
        match n.kind() {
            AstKind::DebuggerStatement(x) if R & DEBUGGER_RULE != 0 => v.found.push((x.span.start, DEBUGGER_RULE)),
            AstKind::BinaryExpression(x) if R & EQEQEQ_RULE != 0 => v.binary(x),
            AstKind::BlockStatement(x) if R & EMPTY_RULE != 0 => v.block(x),
            AstKind::SwitchStatement(x) if R & EMPTY_RULE != 0 => v.switch(x),
            AstKind::ObjectExpression(x) if R & KEYS_RULE != 0 => v.object(x),
            AstKind::LabeledStatement(x) if R & LABELS_RULE != 0 => {
                while v.labels.last().is_some_and(|o| o.span.end <= x.span.start) {
                    v.label_close();
                }
                v.label_open(x);
            }
            AstKind::BreakStatement(x) if R & LABELS_RULE != 0 => v.jump(&x.label),
            AstKind::ContinueStatement(x) if R & LABELS_RULE != 0 => v.jump(&x.label),
            _ => {}
        }
    }
    while !v.labels.is_empty() {
        v.label_close();
    }
    if R & KEYS_RULE != 0 {
        l.keys = v.keys.recycle();
    }
}
