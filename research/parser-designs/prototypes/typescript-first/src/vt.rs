//! Skeleton parser for TypeScript and JSX: skel3.rs with types. Second design.
//!
//! What types change:
//! 0. `prepare`: `<` is a bracket if the tokens behind it read as a list of types (angles.rs), and words
//!    like `type`, `readonly`, `as` are words or operators by their neighbours. After that brackets are
//!    brackets and classes are classes.
//! 1. `scan`: `? :` is no bracket any more, since `) :` can announce a return type.
//! 2. `claims`: `extends`, `?` and `case` find their colons, from the right to the left; `as` and
//!    declarations mark what follows them as a type.
//! 3. `regions`: every colon left over marks what follows as a type if its frame says so. Where the type
//!    ends is one search in the level lane; the openers in it are marked in the same step.
//! 4. `openers`: as in skel3.rs, with the mark as one more bit of the table index.
//! 5. `roles`: names in type contexts are types. The context lane carries the marks.
use crate::kinds as k;
use crate::roles::*;
use crate::simd::*;
pub use crate::skel::Stop;
use crate::skel_tables::{op, st};
use crate::tape::{Out, Tape};
use crate::vt_tables::*;

/// Tokens before position 0 and after the last one that the lanes may be read at.
const FRONT: usize = 64;
const BACK: usize = 160;
/// Deeper files go to the fallback: depths are bytes.
const MAX_DEPTH: u8 = 120;

const STRIDE: usize = (1 << 23) + 64 * 37;
const MAX_TOKENS: usize = 1 << 23;
/// Offsets of token 0 of each lane from the arena's start.
const C: usize = FRONT;
const LV: usize = STRIDE + FRONT;
const S: usize = 2 * STRIDE + FRONT;
const VAL: usize = 3 * STRIDE + FRONT;
const CC: usize = 4 * STRIDE + FRONT;
const LANES: usize = 5;

/// Address space for the lanes; pages are only backed once touched.
struct Arena(*mut u8);
impl Arena {
    fn layout() -> std::alloc::Layout {
        std::alloc::Layout::from_size_align(LANES * STRIDE + FRONT + BACK, 4096).unwrap()
    }
}
impl Default for Arena {
    fn default() -> Self {
        // SAFETY: the layout is not empty.
        let p = unsafe { std::alloc::alloc_zeroed(Self::layout()) };
        assert!(!p.is_null());
        Self(p)
    }
}
impl Drop for Arena {
    fn drop(&mut self) {
        // SAFETY: allocated in `default` with the same layout.
        unsafe { std::alloc::dealloc(self.0, Self::layout()) }
    }
}

/// All tables behind one pointer.
#[repr(C)]
struct Tables {
    open: [u32; 256],
    closes: [u64; 128],
    ki: [u32; 256],
    la: [u32; 256],
    bound: [u8; 256],
    t: [u8; T_LEN],
}
fn tables() -> &'static Tables {
    static TABLES: std::sync::OnceLock<Box<Tables>> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| Box::new(Tables { open: OPEN, closes: CLOSES, ki: KI, la: LA, bound: BOUND, t: **T }))
}

#[derive(Default)]
struct Masks {
    look: Vec<u64>,
    less: Vec<u64>,
    br: Vec<u64>,
    ev: Vec<u64>,
    /// Colons.
    col: Vec<u64>,
    /// What ends a type of one token, two tokens behind the colon.
    short: Vec<u64>,
    /// `:` or an optional mark behind a keyword.
    named: Vec<u64>,
    claim: Vec<u64>,
    op: Vec<u64>,
    kw: Vec<u64>,
}

pub struct Vt {
    arena: Arena,
    m: Masks,
    list: Vec<u32>,
    /// Every `<`, and their number.
    less: Vec<u32>,
    lists: usize,
    patch: Vec<u32>,
    /// Operators found to be prefix ones after the masks were made.
    late: Vec<u32>,
    found: Vec<(u32, u32)>,
    /// Type lists that start a member: `<` right behind a finished one on a new line.
    fresh: Vec<u32>,
    /// `++` right behind `break`.
    prefix: Vec<u32>,
    /// What starts a new line behind `break`.
    ended: Vec<u32>,
    /// Conditionals as (`extends` or `?`, `?`, `:`).
    conds: Vec<(u32, u32, u32)>,
    /// `extends` behind `infer`.
    infers: Vec<u32>,
    tables: &'static Tables,
    pub cap: usize,
}
impl Default for Vt {
    fn default() -> Self {
        Self {
            arena: Arena::default(),
            m: Masks::default(),
            list: Vec::new(),
            less: Vec::new(),
            lists: 0,
            patch: Vec::new(),
            late: Vec::new(),
            found: Vec::new(),
            fresh: Vec::new(),
            prefix: Vec::new(),
            ended: Vec::new(),
            conds: Vec::new(),
            infers: Vec::new(),
            tables: tables(),
            cap: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct L {
    /// The arena; hot loops address all lanes from here.
    b: *mut u8,
    k: *const u8,
    c: *mut u8,
    lv: *mut u8,
    s: *mut u8,
    val: *mut u8,
    cc: *mut u8,
    role: *mut u8,
    link: *mut u32,
    list: *mut u32,
    /// Per depth: context of the open frame, shifted to its place in the table index.
    ctxs: *mut u32,
    n: usize,
    words: usize,
    jsx: bool,
}

/// How often things happen; only with `--features count`.
#[cfg(feature = "count")]
pub static COUNTS: std::sync::Mutex<std::collections::BTreeMap<(&str, u32), u64>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
macro_rules! count {
    ($name:expr, $x:expr) => {
        #[cfg(feature = "count")]
        {
            *COUNTS.lock().unwrap().entry(($name, $x as u32)).or_default() += 1;
        }
    };
}
macro_rules! at { ($p:expr, $i:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) } } }; }
macro_rules! put { ($p:expr, $i:expr, $v:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) = $v } } }; }

pub const PASSES: [&str; 11] = ["prepare", "angles", "scan", "brackets", "claims", "regions", "openers", "roles", "operators", "marks", "patches"];
/// Where the bits for the marks around an opener stand in the context lane, and by how much they move into the table
/// index: 0 none, 3 behind a colon, 2 for sure, 1 both.
const MARKS: u8 = cx::MAY | cx::SURE;
const MARK_SHIFT: u32 = 12;

/// Whom an event is for.
const NOBODY: u8 = 0;
const OPENERS: u8 = 1;
const CLAIMS: u8 = 2;

const fn nameish(x: u8) -> bool {
    x == k::Ident || x == k::IdentEscaped || x >= k::KwLet && x <= k::KwUsing
}
const fn number(x: u8) -> bool {
    matches!(x, k::Number | k::BigInt | k::Decimal | k::Float | k::Binary | k::Octal | k::Hex)
}
const fn string(x: u8) -> bool {
    matches!(x, k::String | k::StringCooked)
}
#[inline(always)]
fn strings(x: V) -> V {
    or(eq(x, b(k::String)), eq(x, b(k::StringCooked)))
}
/// Whether a token can start a type.
const fn type_start(x: u8) -> bool {
    nameish(x)
        || number(x)
        || string(x)
        || matches!(
            x,
            k::KwVoid | k::KwConst | k::KwNull | k::KwTrue | k::KwFalse | k::KwThis | k::KwTypeof | k::KwNew | k::KwImport | k::LBrace | k::LBracket
                | k::LParen | k::Lt | k::Pipe | k::Amp | k::Minus | k::TemplateNoSub | k::TemplateNoSubCooked | k::TemplateHead | k::TemplateHeadCooked
        )
}
/// Whether a token can be the name of a member, or start one behind a modifier.
const fn member_name(x: u8) -> bool {
    matches!(x, k::Ident | k::IdentEscaped | k::PrivateIdent | k::PrivateIdentEscaped | k::LBracket | k::Star)
        || number(x)
        || string(x)
        || x >= 128 && !matches!(x, k::KwIn | k::KwInstanceof | k::KwExtends | k::KwOf)
}

impl Vt {
    pub fn reserve(&mut self, n: usize) {
        if n <= self.cap && self.cap != 0 {
            return;
        }
        let m = &mut self.m;
        for v in [&mut m.look, &mut m.less, &mut m.br, &mut m.ev, &mut m.col, &mut m.short, &mut m.named, &mut m.claim, &mut m.op, &mut m.kw] {
            v.clear();
            v.resize(n / 64 + 4, 0);
        }
        self.list.clear();
        self.list.resize(n + 144, 0);
        self.less.clear();
        self.less.resize(n + 8, 0);
        self.cap = n;
    }

    /// Depth of every token, `? :` counted as brackets. Part of the tree.
    pub fn depth(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(S) }
    }
    /// Where searches stop. Part of the tree.
    pub fn levels(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(LV) }
    }

    fn lanes(&mut self, t: &Tape, out: &mut Out, ctxs: *mut u32) -> L {
        assert!(t.kinds.len() >= t.n + 8 && out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        let b = self.arena.0;
        // SAFETY: all offsets are inside the arena.
        unsafe {
            L {
                b,
                k: t.padded_kinds(),
                c: b.add(C),
                lv: b.add(LV),
                s: b.add(S),
                val: b.add(VAL),
                cc: b.add(CC),
                role: out.role.as_mut_ptr(),
                link: out.link.as_mut_ptr(),
                list: self.list.as_mut_ptr(),
                ctxs,
                n: t.n,
                words: t.n / 64 + 1,
                jsx: t.jsx,
            }
        }
    }

    /// `parse`, calling `mark` before the first and after every pass.
    #[inline(always)]
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        if t.n > MAX_TOKENS {
            return Err(Stop::Fallback(0, "size"));
        }
        if !t.module {
            return Err(Stop::Fallback(0, "script"));
        }
        self.reserve(t.n);
        self.patch.clear();
        self.late.clear();
        self.fresh.clear();
        self.prefix.clear();
        self.ended.clear();
        self.conds.clear();
        self.infers.clear();
        let mut ctxs = [0u32; 260];
        let l = self.lanes(t, out, ctxs.as_mut_ptr());
        unsafe {
            mark(0);
            self.prepare(l, t);
            mark(1);
            self.angles(l, t);
            mark(2);
            self.scan(l, t)?;
            mark(3);
            self.brackets(l);
            mark(4);
            self.claims(l, t)?;
            mark(5);
            self.regions(l);
            mark(6);
            self.openers(l, t)?;
            self.raises(l);
            mark(7);
            self.roles(l, t)?;
            mark(8);
            self.operators(l);
            mark(9);
            self.marks(l, t)?;
            mark(10);
            self.patches(t, out)?;
            mark(11);
            Ok(())
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_timed(t, out, &mut |_| ())
    }

    // ---- 0. words

    /// Classes by kind, then a look around every word that is not always one thing.
    #[inline(never)]
    unsafe fn prepare(&mut self, l: L, t: &Tape) {
        unsafe {
            for w in 0..l.words {
                let mut look = 0u64;
                let mut less = 0u64;
                for half in 0..2 {
                    let i = w * 64 + half * 32;
                    let x = ld(l.k.add(i));
                    let xb = ldu(l.k.add(i).sub(1));
                    let xa = ldu(l.k.add(i + 1));
                    let mut c = lut_kind(&KC, x);
                    let words = gt(c, b(cls::LOOK - 1));
                    // `from "a"`, `import "a"`
                    let source = strings(xa);
                    let importing = eq(xb, b(k::KwImport));
                    c = sel(c, b(cls::FROMC), and(eq(x, b(k::KwFrom)), source));
                    c = sel(c, b(cls::SRC), and(strings(x), or(eq(xb, b(k::KwFrom)), importing)));

                    // The commonest uses of the words. Closers, separators, `=` and comparisons show that most of
                    // them are names; `void` is a type in front of these and `{`.
                    let brace = eq(xa, b(k::LBrace));
                    let from = sub(xa, b(k::RBrace));
                    let within = eq(min(from, b(k::EqEqEq - k::RBrace)), from);
                    let openers = eq(and(xa, b(0x39)), b(0x20));
                    let name = and(andnot(openers, within), eq(c, b(cls::LOOK)));
                    let name = or(name, and(brace, eq(x, b(k::KwVoid))));
                    // `import {`, `import *`, `import "a"`, `import type {`
                    let names = or(brace, eq(xa, b(k::Star)));
                    let typed = and(eq(xa, b(k::KwType)), eq(ldu(l.k.add(i + 2)), b(k::LBrace)));
                    let import = and(eq(x, b(k::KwImport)), or(or(names, source), typed));
                    let only = and(and(eq(x, b(k::KwType)), importing), names);
                    let bound = or(or(eq(xa, b(k::Ident)), eq(xa, b(k::LBracket))), brace);
                    let bind = and(eq(x, b(k::KwLet)), bound);
                    let new = or(
                        or(and(name, b(cls::ID)), and(import, b(cls::IMPORT))),
                        or(and(only, b(cls::TONLY)), and(bind, b(cls::VAR))),
                    );
                    let settled = or(or(name, import), or(only, bind));
                    c = sel(c, new, settled);
                    look |= (bits(andnot(settled, words)) as u64) << (half * 32);
                    less |= (bits(eq(x, b(k::Lt))) as u64) << (half * 32);
                    if l.jsx {
                        c = sel(c, b(cls::JCL), and(eq(x, b(k::JsxLt)), eq(xa, b(k::Slash))));
                    }
                    sv(l.c.add(i), c);
                    sv(l.role.add(i), zero());
                }
                *self.m.look.get_unchecked_mut(w) = look;
                *self.m.less.get_unchecked_mut(w) = less;
                *self.m.ev.get_unchecked_mut(w) = 0;
                *self.m.claim.get_unchecked_mut(w) = 0;
            }
            let keep = (1u64 << (l.n % 64)) - 1;
            self.m.look[l.words - 1] &= keep;
            self.lists = flatten_sparse(&self.m.less[..l.words], self.less.as_mut_ptr());
            let count = flatten_sparse(&self.m.look[..l.words], l.list);
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let kind = at!(l.k, i);
                count!("look", kind);
                if matches!(kind, k::KwBreak | k::KwContinue | k::KwDebugger) {
                    self.jump(&l, t, i, kind);
                    continue;
                }
                let (c, whom) = self.resolve(&l, t, i, kind);
                put!(l.c, i, c);
                *self.m.ev.get_unchecked_mut(i / 64) |= ((whom & 1) as u64) << (i % 64);
                *self.m.claim.get_unchecked_mut(i / 64) |= ((whom >> 1) as u64) << (i % 64);
            }
        }
    }

    /// `break`, `continue`, `debugger`: a label on the same line, or something new on the next one.
    unsafe fn jump(&mut self, l: &L, t: &Tape, i: usize, kind: u8) {
        unsafe {
            put!(l.c, i, if kind == k::KwBreak { cls::BREAK } else if kind == k::KwContinue { cls::CONTINUE } else { cls::DEBUGGER });
            let n = at!(l.k, i + 1);
            if matches!(n, k::PlusPlus | k::MinusMinus) {
                self.prefix.push(i as u32 + 1);
            } else if (member_name(n) || number(n) || string(n)) && !matches!(n, k::LBracket | k::Star) {
                if Self::newline(t, i + 1) {
                    self.ended.push(i as u32 + 1);
                } else if nameish(n) && kind != k::KwDebugger {
                    put!(l.role, i + 1, LABEL);
                }
            }
        }
    }

    /// Class of a contextual word, and who has to visit it.
    #[inline]
    unsafe fn resolve(&mut self, l: &L, t: &Tape, i: usize, kind: u8) -> (u8, u8) {
        unsafe {
            let at = |j: usize| at!(l.k, j);
            let back = |j: usize| *l.k.add(i).sub(j);
            let (p, n) = (back(1), at(i + 1));
            const NAME: (u8, u8) = (cls::ID, NOBODY);
            // Names behind dots, and what a word before this one has settled
            if matches!(p, k::Dot | k::OptionalChain | k::At) && kind != k::At || at!(l.c, i) == cls::ID || at!(l.role, i) != 0 {
                return NAME;
            }
            // Statements start behind these or on a new line.
            let stmt = || matches!(p, k::Semi | k::LBrace | k::RBrace | k::KwExport | k::KwDeclare | k::KwDefault) || Self::newline(t, i);
            let modifier = |yes: bool| {
                // `readonly in: T`
                let odd = matches!(n, k::KwIn | k::KwInstanceof | k::KwExtends | k::KwOf)
                    && matches!(at(i + 2), k::Colon | k::Question | k::LParen | k::Eq | k::Semi | k::Lt | k::Bang);
                if !yes && !odd {
                    return NAME;
                }
                // `readonly delete: T`, but `declare class`, `abstract new () => T`
                if n >= k::KwBreak && n <= k::KwYield && !matches!(kind, k::KwDeclare | k::KwAbstract) {
                    put!(l.c, i + 1, cls::ID);
                }
                put!(l.role, i, MOD);
                (cls::MODC, NOBODY)
            };
            match kind {
                k::KwCase => {
                    let name = matches!(n, k::Eq | k::Colon | k::Comma | k::RBrace | k::RParen | k::Semi | k::Dot | k::Question);
                    if name { NAME } else { (cls::CASE, CLAIMS) }
                }
                k::KwClass => {
                    // `import { class as a }`
                    if n == k::KwAs && (nameish(at(i + 2)) || string(at(i + 2))) { NAME } else { (cls::CLASS, OPENERS) }
                }
                k::KwEnum => {
                    if !nameish(n) {
                        return NAME;
                    }
                    if p == k::KwConst {
                        put!(l.c, i - 1, cls::MODC);
                        put!(l.role, i - 1, MOD);
                    }
                    (cls::DECL, CLAIMS)
                }
                k::KwAs | k::KwSatisfies => {
                    if kind == k::KwAs {
                        if p == k::Star && (nameish(n) || n >= k::KwBreak || string(n)) {
                            // `import * as a`, `export * as a`
                            let typed = back(2) == k::KwType;
                            let first = back(2 + typed as usize);
                            if !matches!(first, k::KwImport | k::KwExport | k::Comma) {
                                return NAME;
                            }
                            put!(l.role, i - 1, STAR);
                            if first == k::Comma {
                                put!(l.role, i - 2, SEP);
                            }
                            return Self::renamed(l, i, first != k::KwExport, false);
                        }
                        if p == k::KwExport && n == k::KwNamespace {
                            // `export as namespace a`
                            self.patch.push(i as u32 - 1);
                            return NAME;
                        }
                        if matches!(at(i + 2), k::Comma | k::RBrace) && matches!(back(2), k::LBrace | k::Comma | k::KwType) {
                            if let Some(import) = Self::specifiers(l, i) {
                                return Self::renamed(l, i, import, true);
                            }
                        }
                    }
                    let operand = crate::angles::operand(p) || p == k::JsxTagEnd || p == k::KwConst && at(i - 2) == k::KwAs || p == k::KwVoid;
                    if !(operand && type_start(n)) {
                        return NAME;
                    }
                    // On a new line only `[K in T as U]` goes on.
                    if Self::newline(t, i) && !Self::mapped_key(l, i) {
                        return NAME;
                    }
                    if n == k::KwConst {
                        put!(l.c, i + 1, cls::ID);
                    }
                    (cls::REL, CLAIMS)
                }
                k::At => (cls::AT, OPENERS),
                // `for await`, or the name of a member
                k::KwLet => if nameish(n) || matches!(n, k::LBrace | k::LBracket) { (cls::VAR, NOBODY) } else { NAME },
                k::KwImport => {
                    match n {
                        k::Colon | k::Question => return NAME,
                        k::LParen | k::Dot | k::Lt => return (cls::IMPORT, OPENERS),
                        // `import a, { b } from "c"`, `import a = b`
                        _ if nameish(n) => match at(i + 2) {
                            k::Comma => put!(l.role, i + 2, SEP),
                            k::Eq => self.patch.push(i as u32),
                            _ if n == k::KwType && at(i + 3) == k::Eq => self.patch.push(i as u32),
                            _ => {}
                        },
                        _ => {}
                    }
                    (cls::IMPORT, NOBODY)
                }
                k::KwAwait if n == k::Eq => NAME,
                k::KwAwait => (cls::AWAIT, (p == k::KwFor || matches!(n, k::LParen | k::Lt)) as u8 * OPENERS),
                k::KwDefault => {
                    if p == k::KwExport {
                        put!(l.role, i, EXPORT_DEFAULT);
                        return (cls::DEFAULT, NOBODY);
                    }
                    if n == k::KwAs {
                        return NAME;
                    }
                    (cls::DEFAULT, if n == k::Colon { CLAIMS } else { OPENERS })
                }
                // `import a from "b" with { type: "json" }`
                k::KwWith => {
                    if string(p) && matches!(back(2), k::KwFrom | k::KwImport) {
                        let mut j = i - 2;
                        while j > 0 && !matches!(at(j), k::KwImport | k::KwExport) {
                            j -= 1;
                        }
                        self.patch.push(j as u32);
                    }
                    (cls::WITH, NOBODY)
                }
                k::KwUsing => {
                    // `using a = b`, `await using a = b`, `for (using a of b)`
                    let yes = nameish(n)
                        && n != k::KwOf
                        && (p == k::KwAwait || p == k::LParen && matches!(at(i - 2), k::KwFor | k::KwAwait) || stmt())
                        && !Self::newline(t, i + 1);
                    if yes && p == k::KwAwait {
                        put!(l.c, i - 1, cls::MODC);
                        put!(l.role, i - 1, MOD);
                    }
                    if yes { (cls::VAR, NOBODY) } else { NAME }
                }
                k::KwVoid => {
                    let operator = match n {
                        k::LBracket => at(i + 2) != k::RBracket,
                        k::LParen | k::KwThis | k::KwNew | k::KwAwait | k::KwAsync | k::KwImport | k::KwFunction | k::KwTypeof | k::KwVoid | k::KwDelete
                        | k::KwNull | k::KwTrue | k::KwFalse | k::Bang | k::Plus | k::Minus | k::Tilde | k::PlusPlus | k::MinusMinus | k::TemplateNoSub
                        | k::TemplateHead | k::TemplateNoSubCooked | k::TemplateHeadCooked | k::PrivateIdent => true,
                        n => nameish(n) || number(n) || string(n),
                    };
                    if operator && !(matches!(p, k::Colon | k::Arrow | k::Pipe) && Self::newline(t, i + 1)) { (cls::UNOP, NOBODY) } else { NAME }
                }
                k::KwType => {
                    let m = at(i + 2);
                    let name = nameish(n) || string(n) || n == k::KwDefault;
                    match p {
                        k::KwImport => {
                            let only = matches!(n, k::LBrace | k::Star) || nameish(n) && (n != k::KwFrom || matches!(m, k::KwFrom | k::Eq));
                            return if only { (cls::TONLY, NOBODY) } else { NAME };
                        }
                        k::KwExport if matches!(n, k::LBrace | k::Star) => {
                            if n == k::Star {
                                put!(l.role, i + 1, STAR);
                            }
                            return (cls::TONLYE, NOBODY);
                        }
                        // `import { type a, type as as b }`
                        k::LBrace | k::Comma if name || n == k::KwAs => {
                            let only = match n {
                                k::KwAs if m == k::KwAs => !matches!(at(i + 3), k::Comma | k::RBrace),
                                k::KwAs => matches!(m, k::Comma | k::RBrace),
                                _ => matches!(m, k::Comma | k::RBrace | k::KwAs),
                            };
                            if only {
                                if n == k::KwAs || n >= k::KwBreak && n <= k::KwYield {
                                    put!(l.c, i + 1, cls::ID);
                                }
                                return (cls::TONLY, NOBODY);
                            }
                        }
                        _ => {}
                    }
                    let yes = nameish(n) && matches!(m, k::Eq | k::Lt) && stmt() && !Self::newline(t, i + 1);
                    if yes { (cls::DECL, CLAIMS) } else { NAME }
                }
                k::KwInterface => {
                    let yes = nameish(n) && matches!(at(i + 2), k::LBrace | k::Lt | k::KwExtends) && stmt();
                    if yes { (cls::DECL, CLAIMS) } else { NAME }
                }
                // `module "a" with { type: "b" }` is for the fallback.
                k::KwNamespace | k::KwModule => {
                    let yes = (nameish(n) && matches!(at(i + 2), k::LBrace | k::Dot) || string(n)) && stmt() && !Self::newline(t, i + 1);
                    if yes { (cls::DECL, CLAIMS) } else { NAME }
                }
                k::KwGlobal => if n == k::LBrace && stmt() { (cls::DECL, CLAIMS) } else { NAME },
                k::KwReadonly => {
                    let m = at(i + 2);
                    let yes = member_name(n) && !Self::newline(t, i + 1);
                    match p {
                        k::Colon | k::Pipe | k::Amp | k::Arrow | k::Eq | k::KwExtends | k::KwAs | k::KwSatisfies | k::KwIs | k::Ellipsis | k::Question | k::KwKeyof
                        | k::KwIn => (cls::TOPC, NOBODY),
                        k::LParen | k::Comma | k::LBracket | k::Lt | k::KwReadonly => {
                            // A parameter property or the operator on array types
                            if nameish(n) && matches!(m, k::Colon | k::Question | k::Eq | k::Comma | k::RParen) {
                                put!(l.role, i, MOD);
                                (cls::MODC, NOBODY)
                            } else if type_start(n) {
                                (cls::TOPC, NOBODY)
                            } else {
                                NAME
                            }
                        }
                        _ => modifier(yes),
                    }
                }
                k::KwDeclare | k::KwAbstract | k::KwPublic | k::KwPrivate | k::KwProtected | k::KwOverride | k::KwAccessor => {
                    modifier(member_name(n) && !(n == k::KwAs && type_start(at(i + 2))) && !Self::newline(t, i + 1))
                }
                k::KwOut => modifier(nameish(n) && !matches!(n, k::KwAs | k::KwSatisfies) && matches!(p, k::Lt | k::Comma | k::KwIn)),
                k::KwKeyof => {
                    let yes = nameish(n) || matches!(n, k::LParen | k::KwTypeof | k::KwThis | k::KwImport | k::LBrace | k::LBracket);
                    let operand = matches!(
                        p,
                        k::Eq | k::Colon | k::Pipe | k::Amp | k::Lt | k::LParen | k::LBracket | k::Comma | k::Question | k::Arrow | k::KwExtends | k::KwIn | k::KwAs
                            | k::KwSatisfies | k::KwIs | k::KwReadonly | k::KwKeyof | k::Ellipsis | k::TemplateHead | k::TemplateHeadCooked
                            | k::TemplateMiddle | k::TemplateMiddleCooked
                    );
                    if yes && operand { (cls::TOPC, NOBODY) } else { NAME }
                }
                k::KwInfer => {
                    if !nameish(n) {
                        return NAME;
                    }
                    put!(l.role, i + 1, BIND);
                    (cls::INFER, NOBODY)
                }
                k::KwUnique => if n == k::KwSymbol { (cls::TOPC, NOBODY) } else { NAME },
                k::KwAsserts => {
                    let yes = (nameish(n) && n != k::KwIs || n == k::KwThis) && matches!(p, k::Colon | k::Arrow);
                    if yes { (cls::ASSERTC, CLAIMS) } else { NAME }
                }
                k::KwIs => {
                    let yes = (nameish(p) || p == k::KwThis) && matches!(at(i - 2), k::Colon | k::Arrow | k::KwAsserts) && type_start(n);
                    if yes { (cls::ISC, CLAIMS) } else { NAME }
                }
                k::KwImplements => {
                    let yes = nameish(n) && (crate::angles::operand(p) || p == k::KwClass);
                    if yes { (cls::IMPL, CLAIMS) } else { NAME }
                }
                _ => NAME,
            }
        }
    }

    /// The names around `as` in an import or export.
    unsafe fn renamed(l: &L, i: usize, import: bool, old: bool) -> (u8, u8) {
        unsafe {
            if old {
                put!(l.role, i - 1, if import { IMPORTED } else { REF });
                put!(l.c, i - 1, cls::ID);
            }
            put!(l.role, i + 1, if import { BIND } else { EXPORTED });
            put!(l.c, i + 1, cls::ID);
            (cls::ASC, NOBODY)
        }
    }

    /// Whether `as` at `i` stands in the braces of an import (true) or export (false).
    unsafe fn specifiers(l: &L, i: usize) -> Option<bool> {
        unsafe {
            let mut j = i;
            loop {
                j -= 1;
                let c = at!(l.k, j);
                if c == k::LBrace {
                    break;
                }
                if j == 0 || !(nameish(c) || string(c) || c >= k::KwBreak || c == k::Comma) {
                    return None;
                }
            }
            let mut p = *l.k.add(j).sub(1);
            if p == k::KwType {
                p = *l.k.add(j).sub(2);
            }
            match p {
                k::KwImport => Some(true),
                k::KwExport => Some(false),
                k::Comma if matches!(*l.k.add(j).sub(3), k::KwImport | k::KwType) => Some(true),
                _ => None,
            }
        }
    }

    /// Whether token `i` stands in the brackets of `[K in T as U]`.
    #[cold]
    unsafe fn mapped_key(l: &L, i: usize) -> bool {
        unsafe {
            let (mut j, mut inner) = (i, 0);
            while j > 0 {
                j -= 1;
                match at!(l.k, j) {
                    k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked => inner += 1,
                    c @ (k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked) => {
                        if inner == 0 {
                            return c == k::LBracket && at!(l.k, j + 2) == k::KwIn;
                        }
                        inner -= 1;
                    }
                    k::Semi if inner == 0 => return false,
                    _ => {}
                }
            }
            false
        }
    }

    // ---- 1. type lists

    #[inline(never)]
    unsafe fn angles(&mut self, l: L, t: &Tape) {
        unsafe {
            // Nothing is compared with what follows a list: `<A><B>x`.
            let mut after = 0;
            for e in 0..self.lists {
                let i = *self.less.get_unchecked(e) as usize;
                if i < after {
                    continue;
                }
                let mut pairs = [(0u32, 0u32); 8];
                let mut c = crate::angles::names(l.k, l.c, i, &mut pairs);
                count!("angle", c.min(2));
                if c == 0 {
                    continue;
                }
                if c != crate::angles::ASK {
                    if !crate::angles::accept(t, i, c, after) {
                        continue;
                    }
                    for &(o, c) in &pairs {
                        if c == 0 {
                            break;
                        }
                        self.pair(&l, t, o as usize, c as usize);
                    }
                    after = c + 1;
                    continue;
                }
                self.found.clear();
                c = crate::angles::at(t, i, after, &mut self.found);
                if c == 0 {
                    continue;
                }
                after = c + 1;
                for e in 0..self.found.len() {
                    let (o, c) = (self.found[e].0 as usize, self.found[e].1 as usize);
                    if c == 0 {
                        let assertion = at!(l.k, o) == k::KwConst && at!(l.k, o + 1) == k::Gt;
                        put!(l.c, o, if assertion { cls::ID } else { cls::MODC });
                        if !assertion {
                            put!(l.role, o, MOD);
                        }
                        continue;
                    }
                    self.pair(&l, t, o, c);
                }
            }
        }
    }

    #[inline(always)]
    unsafe fn pair(&mut self, l: &L, t: &Tape, o: usize, c: usize) {
        unsafe {
            put!(l.c, o, cls::LA);
            put!(l.c, c, cls::RB);
            // A call signature without a semicolon before it
            if at!(l.k, c + 1) == k::LParen && o > 0 && t.spans.get_unchecked(o - 1).end != t.spans.get_unchecked(o).start {
                let p = at!(l.k, o - 1);
                if (crate::angles::operand(p) || p == k::KwVoid) && Self::newline(t, o) {
                    self.fresh.push(o as u32);
                }
            }
        }
    }

    // ---- 2. lanes

    /// States, depth and levels of every token. Depth counts brackets only.
    #[inline(never)]
    unsafe fn scan(&mut self, l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            for lane in [l.c, l.val] {
                put!(lane.sub(1), 0, cls::SEMI);
                put!(lane.sub(2), 0, cls::SEMI);
            }
            let mut run = zero();
            let mut deepest = zero();
            let mut q_before = b(props(cls::SEMI));
            let mut c_before = b(cls::SEMI);
            // Everything that ends at the second token behind it needs no visit. Brackets overwrite this.
            let eight = _mm256_set1_epi32(8);
            let mut ahead = _mm256_setr_epi32(2, 3, 4, 5, 6, 7, 8, 9);
            for w in 0..l.words {
                let mut m_br = 0u64;
                let mut m_ev = *self.m.ev.get_unchecked(w);
                let mut m_claim = *self.m.claim.get_unchecked(w);
                let mut m_col = 0u64;
                let mut m_short = 0u64;
                let mut m_named = 0u64;
                for half in 0..2 {
                    let i = w * 64 + half * 32;
                    let x = ld(l.k.add(i));
                    let xb = ldu(l.k.add(i).sub(1));
                    let xa = ldu(l.k.add(i + 1));
                    let mut c = ld(l.c.add(i));
                    let cn = ldu(l.c.add(i + 1));
                    for j in 0..4 {
                        _mm256_storeu_si256(l.link.add(i + j * 8).cast(), ahead);
                        ahead = _mm256_add_epi32(ahead, eight);
                    }
                    // Words are names of members after a dot. Keywords as keys wait for `regions`.
                    let dot = or(eq(xb, b(k::Dot)), eq(xb, b(k::OptionalChain)));
                    c = sel(c, b(cls::PRIV), and(or(x, eq(c, b(cls::ID))), dot));
                    c = sub(c, and(eq(c, b(cls::FN)), eq(xa, b(k::Star))));
                    let mut q = rect(&COL, &ROW, c);
                    let mut qp = prev1(q, q_before);
                    let bangs = and(eq(x, b(k::Bang)), gt(and(qp, b(prop::ENDER)), zero()));
                    if unlikely(mask(bangs) != 0) {
                        (c, q) = Self::bangs(&l, t, i, c, q, mask(bangs));
                        qp = prev1(q, q_before);
                    }
                    q_before = q;
                    // `a?: T`, `a?)`
                    let marks = and(eq(c, b(cls::QUES)), lut_low(&MARKED, cn));
                    c = add(c, and(marks, b(cls::OPTQ - cls::QUES)));

                    // States
                    let is_name = eq(and(c, b(0xFC)), b(cls::ID));
                    let mut v = sel(c, lut16(&NAME_STATE, and(qp, b(15))), is_name);
                    let after_operand = gt(and(qp, b(prop::ENDER)), zero());
                    v = sel(v, b(sx::VALUE), and(after_operand, eq(c, b(cls::INCDEC))));
                    v = add(v, and(marks, b(sx::KEYEND - cls::OPTQ)));
                    let prefix = eq(and(qp, b(prop::ENDER | prop::OPEN_END)), zero());
                    c = sel(c, b(cls::UNOP), and(prefix, eq(c, b(cls::ADD))));

                    let delta = lut_low(core::mem::transmute::<&[i8; 16], &[u8; 16]>(&DELTA), c);
                    let s = sum(delta, &mut run);
                    deepest = max(deepest, s);

                    // Where searches stop
                    let far = gt(c, b(cls::POW));
                    let mut lv = add(sub(c, b(cls::EOF)), and(far, b(lev::FAR)));
                    let bars = eq(or(c, b(cls::BOR ^ cls::BAND)), b(cls::BAND));
                    lv = add(lv, and(bars, b(BAR)));
                    // Behind nothing complete it leads a list of types.
                    c = sel(c, b(cls::LEAD), and(prefix, bars));
                    let starts = or(and(far, gt(b(cls::EXTENDS), c)), eq(c, b(cls::LC)));
                    lv = sel(lv, b(lev::GAP), and(starts, andnot(qp, after_operand)));

                    sv(l.c.add(i), c);
                    sv(l.lv.add(i), lv);
                    sv(l.s.add(i), s);
                    sv(l.val.add(i), v);
                    sv(l.cc.add(i), zero());

                    // Openers, functions and the words that need the frame. Most exports do not.
                    let odd = or(eq(xa, b(k::Eq)), eq(xa, b(k::Star)));
                    let exports = and(odd, eq(c, b(cls::EXPORT)));
                    let colons = eq(c, b(cls::COLON));
                    let returns = and(colons, eq(xb, b(k::RParen)));
                    // A colon, one operand and something that ends the type
                    let (c1, c2) = prev12(c, c_before);
                    c_before = c;
                    let short = and(and(eq(c2, b(cls::COLON)), up::<6>(qp)), eq(min(lv, b(lev::GAP)), lv));
                    // Keywords as names: `delete: T`, `in?: T`
                    let named = and(andnot(eq(and(c1, b(0xFC)), b(cls::ID)), xb), or(colons, marks));
                    m_short |= (bits(short) as u64) << (half * 32);
                    m_named |= (bits(named) as u64) << (half * 32);
                    let ev = or(gt(and(q, b(prop::EVENT)), zero()), or(exports, returns));
                    let claims = or(eq(c, b(cls::QUES)), eq(c, b(cls::EXTENDS)));
                    m_br |= (bits(up::<7>(delta)) as u64) << (half * 32);
                    m_ev |= (bits(ev) as u64) << (half * 32);
                    m_col |= (bits(colons) as u64) << (half * 32);
                    m_claim |= (bits(claims) as u64) << (half * 32);
                }
                *self.m.br.get_unchecked_mut(w) = m_br;
                *self.m.ev.get_unchecked_mut(w) = m_ev;
                *self.m.col.get_unchecked_mut(w) = m_col;
                *self.m.short.get_unchecked_mut(w) = m_short;
                *self.m.named.get_unchecked_mut(w) = m_named;
                *self.m.claim.get_unchecked_mut(w) = m_claim;
            }
            if mask(gt(b(MAX_DEPTH), deepest)) != !0 || at!(l.s, l.n - 1) != 0 {
                return Err(Stop::Fallback(0, "brackets"));
            }
            // Reads past the end find depth 0, a boundary, and no token.
            for j in 0..96 {
                put!(l.s, l.n + j, 0);
                put!(l.lv, l.n + j, 0);
                put!(l.c, l.n + j, cls::EOF);
            }
            let keep = (1u64 << (l.n % 64)) - 1;
            let m = &mut self.m;
            m.short[l.words] = 0;
            for m in [&mut m.br, &mut m.ev, &mut m.col, &mut m.named, &mut m.claim] {
                m[l.words - 1] &= keep;
            }
            for &i in &self.fresh {
                put!(l.lv, i as usize, lev::GAP);
            }
            for &i in &self.prefix {
                put!(l.role, i as usize, PREFIX);
                self.late.push(i);
                Self::boundary(&l, i as usize);
            }
            for &i in &self.ended {
                Self::boundary(&l, i as usize);
            }
            Ok(())
        }
    }

    /// `a!`: an operator behind its operand, unless a line break ends the statement before it.
    #[cold]
    #[inline(never)]
    unsafe fn bangs(l: &L, t: &Tape, i: usize, c: V, q: V, m: u32) -> (V, V) {
        unsafe {
            let (mut cs, mut qs) = ([0u8; 32], [0u8; 32]);
            sv(cs.as_mut_ptr(), c);
            sv(qs.as_mut_ptr(), q);
            let mut left = m;
            while left != 0 {
                let mut j = left.trailing_zeros() as usize;
                left &= left - 1;
                let start = match at!(l.k, i + j - 1) {
                    k::RParen => Self::head(l, i + j - 1),
                    // `{ .. } !a`
                    k::RBrace => {
                        let n = at!(l.k, i + j + 1);
                        n == k::LParen || n == k::KwFunction || type_start(n) && !matches!(n, k::Lt | k::Pipe | k::Amp | k::KwAs | k::KwSatisfies)
                    }
                    _ => false,
                };
                if start || Self::newline(t, i + j) {
                    continue;
                }
                while j < 32 && at!(l.k, i + j) == k::Bang {
                    cs[j] = cls::BANGP;
                    qs[j] = props(cls::BANGP);
                    // `take` corrects `a ? b! : c`.
                    put!(l.role, i + j, if at!(l.k, i + j + 1) == k::Colon { DEFINITE } else { NONNULL });
                    j += 1;
                }
            }
            (ld(cs.as_ptr()), ld(qs.as_ptr()))
        }
    }

    /// Whether the parenthesis that closes at `j` is the head of a statement: `if (a) !b`.
    unsafe fn head(l: &L, mut j: usize) -> bool {
        unsafe {
            let mut inner = 0;
            loop {
                match at!(l.k, j) {
                    k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked => inner += 1,
                    k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked => inner -= 1,
                    _ => {}
                }
                if inner == 0 || j == 0 {
                    break;
                }
                j -= 1;
            }
            let (p, pp) = (*l.k.add(j).sub(1), *l.k.add(j).sub(2));
            let word = matches!(p, k::KwIf | k::KwWhile | k::KwFor | k::KwWith) || p == k::KwAwait && pp == k::KwFor;
            word && !matches!(pp, k::Dot | k::OptionalChain)
        }
    }

    // ---- 3. brackets

    /// Links openers and closers. `open[d]` is the opener of the frame at depth `d`. Every event
    /// writes both a real and a stale link; a stale one is overwritten when its closer comes.
    #[inline(never)]
    unsafe fn brackets(&mut self, l: L) {
        unsafe {
            let count = flatten(&self.m.br[..l.words], l.list);
            let mut open = [(l.n + 32) as u32; 260];
            let open = open.as_mut_ptr();
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let outer = *l.b.add(i).add(S - 1) as usize;
                let o = at!(open, outer);
                put!(l.link, i, o);
                put!(l.link, o as usize, i as u32);
                // An opener's own depth; for a closer a slot nobody reads before it is set again.
                put!(open, outer + 1, i as u32);
            }
        }
    }

    // ---- 4. colons that are taken, types that are announced

    /// Conditionals and `case` take their colons, from the right, so that everything to the right of a `?`
    /// has found its own already. `as`, `is` and declarations mark types.
    #[inline(never)]
    unsafe fn claims(&mut self, l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let count = flatten_sparse(&self.m.claim[..l.words], l.list);
            for e in (0..count).rev() {
                let i = at!(l.list, e) as usize;
                let d = at!(l.s, i);
                let class = at!(l.c, i);
                count!("claim", class);
                match class {
                    cls::QUES => self.conditional(&l, t, i)?,
                    cls::EXTENDS => {
                        if matches!(at!(l.k, i + 1), k::Question | k::Colon) {
                            Self::key(&l, i);
                        } else if *l.k.add(i).sub(2) == k::KwInfer {
                            self.infers.push(i as u32);
                        } else {
                            self.conditional_type(&l, i);
                        }
                    }
                    cls::REL => {
                        // `as`, `satisfies`
                        put!(l.role, i, TAS);
                        let e = Self::type_end(&l, i + 1, d);
                        put!(l.link, i, e as u32);
                        Self::region(&l, i, e, d);
                    }
                    cls::DECL => self.declaration(&l, i, d)?,
                    cls::CASE => {
                        if at!(l.c, i + 1) == cls::LP && !Self::in_switch(&l, i, d) {
                            Self::as_name(&l, i);
                            continue;
                        }
                        let colon = Self::colon(&l, i + 1, d, true, 0);
                        if colon >= l.n {
                            return Err(Stop::Fallback(i as u32, "case without a colon"));
                        }
                        put!(l.role, i, CASE);
                        put!(l.link, i, colon as u32);
                        Self::boundary(&l, i);
                        Self::clause(&l, colon);
                    }
                    cls::DEFAULT => {
                        if Self::in_switch(&l, i, d) {
                            put!(l.role, i, DEFAULT_CASE);
                            Self::boundary(&l, i);
                            Self::clause(&l, i + 1);
                        } else {
                            Self::as_name(&l, i);
                        }
                    }
                    cls::ISC => {
                        put!(l.role, i, TIS);
                        if at!(l.c, i - 1) == cls::ID {
                            put!(l.role, i - 1, REF);
                        }
                        put!(l.link, i, Self::type_end(&l, i + 1, d) as u32);
                    }
                    cls::ASSERTC => {
                        put!(l.role, i, TASSERTS);
                        if at!(l.c, i + 1) == cls::ID {
                            put!(l.role, i + 1, REF);
                        }
                    }
                    cls::IMPL => {
                        put!(l.role, i, IMPLEMENTS);
                        let body = Self::find_class(&l, i, d, cls::LC, l.n);
                        if body >= l.n {
                            return Err(Stop::Fallback(i as u32, "implements"));
                        }
                        Self::region(&l, i, body, d);
                    }
                    // A name after all
                    _ => {}
                }
            }
            for e in 0..self.infers.len() {
                // `A extends infer B extends C ? D : E`: the first `extends` has taken the `?`.
                let i = self.infers[e] as usize;
                self.conditional_type(&l, i);
            }
            Ok(())
        }
    }

    /// The colon of `case` or `default`.
    unsafe fn clause(l: &L, colon: usize) {
        unsafe {
            put!(l.role, colon, CASE_COLON);
            if at!(l.c, colon - 1) == cls::BANGP {
                put!(l.role, colon - 1, NONNULL);
            }
            put!(l.c, colon, cls::EOF);
            put!(l.val, colon, sx::STMT);
        }
    }

    /// `A extends B ? C : D`, if there is a `?`. It has its colon already.
    unsafe fn conditional_type(&mut self, l: &L, i: usize) {
        unsafe {
            let q = Self::type_end(l, i + 1, at!(l.s, i));
            if at!(l.c, q) != cls::QUES {
                return;
            }
            let colon = at!(l.link, q) as usize;
            put!(l.role, i, TEXTENDS);
            put!(l.link, i, q as u32);
            put!(l.role, colon, alias::TCOND_C);
            self.conds.push((i as u32, q as u32, colon as u32));
        }
    }

    /// `a ? b : c`
    unsafe fn conditional(&mut self, l: &L, t: &Tape, i: usize) -> Result<(), Stop> {
        unsafe {
            let d = at!(l.s, i);
            if matches!(at!(l.k, i + 1), k::LParen | k::Lt) && Self::member_mark(l, t, i, d) {
                // `name?(a): b` of a type or class, until the opener loop finds otherwise
                if at!(l.c, i - 1) != cls::ID && at!(l.k, i - 1) >= 128 {
                    Self::as_name(l, i - 1);
                }
                put!(l.c, i, cls::OPTQ);
                put!(l.val, i, sx::KEYEND);
                return Ok(());
            }
            let colon = Self::colon(l, i + 1, d, true, 0);
            if colon >= l.n {
                return Err(Stop::Fallback(i as u32, "conditional without a colon"));
            }
            Self::take(l, i, colon);
            self.late.push(colon as u32);
            self.conds.push((i as u32, i as u32, colon as u32));
            Ok(())
        }
    }

    unsafe fn take(l: &L, i: usize, colon: usize) {
        unsafe {
            put!(l.role, i, COND_Q);
            put!(l.link, i, colon as u32);
            put!(l.role, colon, COND_C);
            if at!(l.c, colon - 1) == cls::BANGP {
                put!(l.role, colon - 1, NONNULL);
            }
            put!(l.c, colon, cls::EOF);
            put!(l.val, colon, sx::EXPR);
        }
    }

    /// Whether `?` at `i`, in front of `(` or `<`, seems to mark a member as optional: a name before it that
    /// starts a member.
    unsafe fn member_mark(l: &L, t: &Tape, i: usize, d: u8) -> bool {
        unsafe {
            let mut j = i - 1;
            if at!(l.c, j) == cls::RB {
                j = at!(l.link, j) as usize;
            } else if !(at!(l.c, j) & 0xFC == cls::ID || at!(l.k, j) >= 128) {
                return false;
            }
            let (p, c) = (*l.k.add(j).sub(1), *l.c.add(j).sub(1));
            match p {
                k::LBrace | k::Semi | k::RBrace => true,
                k::Comma => d > 0 && at!(l.k, Self::enclosing(l, j, d)) == k::LBrace,
                _ if matches!(c, cls::MODC | cls::STATIC | cls::ASYNC) => true,
                _ => (crate::angles::operand(p) || p == k::KwVoid) && Self::newline(t, j),
            }
        }
    }

    /// The opener of the frame at depth `d > 0` that token `i` is in.
    unsafe fn enclosing(l: &L, i: usize, d: u8) -> usize {
        unsafe {
            let mut j = i;
            loop {
                // Tokens j - 32 .. j, with 64 readable bytes in front of token 0
                let m = mask(gt(b(d), ld(l.s.add(j).sub(33))));
                if m != 0 {
                    return (j + 31).saturating_sub(32 + m.leading_zeros() as usize);
                }
                if j < 32 {
                    return 0;
                }
                j -= 32;
            }
        }
    }

    unsafe fn in_switch(l: &L, i: usize, d: u8) -> bool {
        unsafe {
            if d == 0 {
                return false;
            }
            let o = Self::enclosing(l, i, d);
            if o < 2 || at!(l.c, o) != cls::LC || at!(l.c, o - 1) != cls::RP {
                return false;
            }
            let head = at!(l.link, o - 1) as usize;
            head > 0 && at!(l.c, head - 1) == cls::SWITCH
        }
    }

    /// Where the type that starts at `start`, in the frame at depth `d`, ends.
    unsafe fn type_end(l: &L, start: usize, d: u8) -> usize {
        unsafe {
            let q = Self::find(*l, start, d, lev::GAP);
            if at!(l.c, q) & !1 == cls::ARROW { Self::type_end_from(l, start, q, d) } else { q }
        }
    }

    /// The same, given the first token `q` that may end it.
    #[inline(never)]
    unsafe fn type_end_from(l: &L, start: usize, mut q: usize, d: u8) -> usize {
        unsafe {
            count!("type_end", at!(l.c, q));
            loop {
                match at!(l.c, q) {
                    cls::ARROW => {
                        // `(params) =>`, unless the parenthesis belongs to `import(..)`
                        if q == start || at!(l.c, q - 1) != cls::RP {
                            return q;
                        }
                        let o = at!(l.link, q - 1) as usize;
                        let inside = o > start
                            && !matches!(at!(l.c, o - 1), cls::BOR | cls::BAND | cls::LEAD | cls::ARROW | cls::NEW | cls::TOPC | cls::ISC | cls::QUES | cls::COLON | cls::EOF | cls::EXTENDS)
                            && at!(l.k, o - 1) != k::Gt;
                        if inside || !Self::parameters(l, o) {
                            return q;
                        }
                    }
                    // A conditional type that has its colon
                    cls::QUES if at!(l.role, at!(l.link, q) as usize) == alias::TCOND_C => q = at!(l.link, q) as usize,
                    _ => return q,
                }
                q = Self::find(*l, q + 1, d, lev::GAP);
            }
        }
    }

    /// Whether the parenthesis at `o`, with `=>` behind it, holds parameters rather than a type.
    unsafe fn parameters(l: &L, o: usize) -> bool {
        unsafe {
            if o > 0 && (at!(l.c, o - 1) == cls::NEW || at!(l.k, o - 1) == k::Gt) {
                return true;
            }
            let ends = |j: usize| matches!(at!(l.c, j), cls::COLON | cls::COMMA | cls::OPTQ | cls::EQ | cls::RP);
            match at!(l.c, o + 1) {
                cls::RP | cls::SPREAD => true,
                cls::LB | cls::LC => ends(at!(l.link, o + 1) as usize + 1),
                cls::ID | cls::THIS | cls::AWAIT => ends(o + 2),
                _ => false,
            }
        }
    }

    /// The colon that a `?` or `case` in front of `j` takes, or `n`.
    /// `values`: functions may announce return types in between.
    unsafe fn colon(l: &L, mut j: usize, d: u8, values: bool, nested: usize) -> usize {
        unsafe {
            loop {
                j = Self::find(*l, j, d, cls::QUES - cls::EOF);
                match at!(l.c, j) {
                    cls::QUES => {
                        if at!(l.role, j) == 0 {
                            return l.n;
                        }
                        j = at!(l.link, j) as usize;
                    }
                    cls::COLON => {
                        if values && at!(l.c, j - 1) == cls::RP {
                            let e = Self::type_end(l, j + 1, d);
                            let open = at!(l.link, j - 1) as usize;
                            let mut h = open.max(1) - 1;
                            if at!(l.c, h) == cls::RB && at!(l.k, h) == k::Gt {
                                h = (at!(l.link, h) as usize).max(1) - 1;
                            }
                            let before = |back: usize| at!(l.c, h.saturating_sub(back));
                            if before(0) & !1 == cls::FN || before(1) & !1 == cls::FN || before(2) == cls::FNG {
                                // `a ? function (b): c {} : d`
                                j = e;
                                continue;
                            }
                            if at!(l.c, e) == cls::ARROW && !matches!(before(0), cls::ID | cls::PRIV | cls::RP | cls::RB) && nested < 50 {
                                let sure = matches!(at!(l.c, open + 1), cls::RP | cls::SPREAD) || matches!(at!(l.c, open + 2), cls::COLON | cls::OPTQ);
                                if sure && before(0) != cls::ASYNC {
                                    j = e;
                                    continue;
                                }
                                // `a ? (b): c => d : e`: a return type, if another colon follows
                                let c = Self::colon(l, e + 1, d, values, nested + 1);
                                if c < l.n {
                                    return c;
                                }
                            }
                        }
                        return j;
                    }
                    cls::EQ | cls::ASOP | cls::ARROW => {}
                    _ => return l.n,
                }
                j += 1;
            }
        }
    }

    /// First token of class `c` in the frame at depth `d` among `j..end`; `end` or something behind it if there is none.
    unsafe fn find_class(l: &L, mut j: usize, d: u8, c: u8, end: usize) -> usize {
        unsafe {
            while j < end {
                let m = mask(and(eq(b(d), ld(l.s.add(j).sub(1))), eq(b(c), ld(l.c.add(j)))));
                if m != 0 {
                    return j + m.trailing_zeros() as usize;
                }
                j += 32;
            }
            end
        }
    }

    /// `type A = B`, `interface A {`, `enum A {`, `namespace A {`
    #[inline(never)]
    unsafe fn declaration(&mut self, l: &L, i: usize, d: u8) -> Result<(), Stop> {
        unsafe {
            let mut j = i + 2;
            let skip = |j: usize| if at!(l.c, j) == cls::LA { at!(l.link, j) as usize + 1 } else { j };
            // The class of these words is no start of a statement for the role pass.
            Self::boundary(l, i);
            if at!(l.c, i + 1) & 0xFC == cls::ID && at!(l.c, i + 1) != cls::STR {
                put!(l.role, i + 1, BIND);
            }
            match at!(l.k, i) {
                k::KwType => {
                    put!(l.role, i, TYPE_DECL);
                    put!(l.val, i + 1, sx::TNAME);
                    j = skip(j);
                    if at!(l.c, j) != cls::EQ {
                        return Err(Stop::Fallback(i as u32, "type"));
                    }
                    put!(l.role, j, TASSIGN);
                    let e = Self::type_end(l, j + 1, d);
                    put!(l.link, j, e as u32);
                    // From the name on, so that type parameters are in it
                    Self::region(l, i + 1, e, d);
                }
                k::KwInterface => {
                    put!(l.role, i, INTERFACE);
                    put!(l.val, i + 1, sx::TNAME);
                    j = skip(j);
                    let body = Self::find_class(l, j, d, cls::LC, l.n);
                    if body >= l.n {
                        return Err(Stop::Fallback(i as u32, "interface"));
                    }
                    if at!(l.c, j) == cls::EXTENDS {
                        put!(l.role, j, EXTENDS);
                        put!(l.link, j, body as u32);
                    }
                    if body > i + 2 {
                        Self::region(l, i + 1, body, d);
                    }
                    put!(l.val, body - 1, sx::PIFACE);
                }
                k::KwEnum => {
                    put!(l.role, i, ENUM);
                    put!(l.val, i + 1, sx::PENUM);
                }
                k::KwGlobal => {
                    put!(l.role, i, NAMESPACE);
                    put!(l.val, i, sx::PNS);
                }
                _ => {
                    put!(l.role, i, NAMESPACE);
                    if at!(l.c, i + 1) == cls::STR {
                        put!(l.val, i, cls::UNOP);
                        if at!(l.c, j) == cls::WITH {
                            return Err(Stop::Fallback(i as u32, "module attributes"));
                        }
                    }
                    while at!(l.c, j) == cls::DOT {
                        j += 2;
                    }
                    if at!(l.c, j) == cls::LC {
                        put!(l.val, j - 1, sx::PNS);
                    }
                }
            }
            Ok(())
        }
    }

    // ---- 5. type regions

    /// The tokens behind `i` up to `e` are a type in the frame at depth `d`, whatever the frame is.
    unsafe fn region(l: &L, i: usize, e: usize, d: u8) {
        unsafe {
            *l.cc.add(i) = (*l.cc.add(i)).wrapping_add(cx::SURE);
            *l.cc.add(e - 1) = (*l.cc.add(e - 1)).wrapping_sub(cx::SURE);
            Self::paint(l, i + 1, e, d, cx::SURE);
        }
    }

    /// Takes `mark` off everything inside the brackets that start in `j..e` in the frame at depth `d`, so that it holds for
    /// tokens of that frame only.
    #[inline(always)]
    unsafe fn paint(l: &L, mut j: usize, e: usize, d: u8, mark: u8) {
        unsafe {
            while j < e {
                let p = l.b.add(j);
                let (s, c) = (ld(p.add(S - 1)), ld(p.add(C)));
                let opens = and(eq(s, b(d)), gt(b(cls::EOF), c));
                let closes = and(eq(s, b(d + 1)), and(gt(c, b(cls::EOF)), gt(b(cls::COLON), c)));
                let x = sub(and(closes, b(mark)), and(opens, b(mark)));
                let x = and(x, ld(FIRST.as_ptr().add(32 - (e - j).min(32))));
                sv(p.add(CC), add(ld(p.add(CC)), x));
                j += 32;
            }
        }
    }

    /// Every colon that nobody has claimed announces a type, if its frame is of that kind. One behind `)`
    /// always does.
    #[inline(never)]
    unsafe fn regions(&mut self, l: L) {
        unsafe {
            // The role pass sees types of one token by itself.
            for w in 0..l.words {
                let short = &self.m.short;
                let short = *short.get_unchecked(w) >> 2 | *short.get_unchecked(w + 1) << 62;
                let col = self.m.col.get_unchecked_mut(w);
                *col = *col & !short | *self.m.named.get_unchecked(w);
            }
            let count = flatten_sparse(&self.m.col[..l.words], l.list);
            // From the right, so that keywords as names stand where they stop a search from the left.
            for e in (0..count).rev() {
                let i = at!(l.list, e) as usize;
                let p = l.b.add(i);
                let class = *p.add(C);
                if unlikely(*l.k.add(i).sub(1) >= k::KwBreak) && matches!(class, cls::COLON | cls::OPTQ) {
                    // Keywords as names: `delete: T`, `in?: T`
                    Self::key(&{ l }, i - 1);
                }
                if unlikely(class != cls::COLON) {
                    continue;
                }
                let here = _mm256_set1_epi8(*p.add(S) as i8);
                let same = eq(here, ld(p.add(S)));
                let lv = ld(p.add(LV + 1));
                let stop = mask(and(eq(min(lv, b(lev::GAP)), lv), same));
                let n = stop.trailing_zeros() as usize;
                let mut q = i + 1 + n;
                let mark = cx::MAY << (*p.add(C - 1) == cls::RP) as u8;
                // `=>` of a function type, `?` of a conditional type
                if unlikely(stop == 0 || at!(l.c, q) & !1 == cls::ARROW) {
                    q = Self::long(&{ l }, i, q, stop, mark);
                } else {
                    let opens = mask(and(same, gt(b(cls::EOF), ld(p.add(C + 1)))));
                    if opens & !(!0 << n) != 0 {
                        Self::paint(&{ l }, i + 1, q, *p.add(S), mark);
                    }
                }
                put!(l.link, i, q as u32);
                *p.add(CC) = (*p.add(CC)).wrapping_add(mark);
                let last = l.b.add(q).add(CC - 1);
                *last = (*last).wrapping_sub(mark);
            }
        }
    }

    /// A type that the first look has not found the end of.
    #[inline(never)]
    unsafe fn long(l: &L, i: usize, mut q: usize, stop: u32, mark: u8) -> usize {
        unsafe {
            let d = at!(l.s, i);
            if stop == 0 {
                q = Self::far(l, i + 1, d, lev::GAP);
            }
            q = Self::type_end_from(l, i + 1, q, d);
            Self::paint(l, i + 1, q, d, mark);
            q
        }
    }

    /// The word `j` in front of a colon that belongs to no conditional is a name.
    #[inline(never)]
    unsafe fn key(l: &L, j: usize) {
        unsafe {
            let c = at!(l.c, j);
            // `(this: T)`
            if c & 0xFC != cls::ID && !(c == cls::THIS && *l.k.add(j).sub(1) == k::LParen) {
                Self::as_name(l, j);
                if props(*l.c.add(j).sub(1)) & prop::ENDER != 0 {
                    // The next member, without a semicolon
                    put!(l.lv, j, lev::GAP);
                }
            }
        }
    }

    /// Takes the region of colon `i` back.
    unsafe fn unmark(l: &L, i: usize) {
        unsafe {
            if at!(l.cc, i) == 0 {
                // A type of one token
                return;
            }
            let e = at!(l.link, i) as usize;
            let sure = (*l.c.add(i).sub(1) == cls::RP) as usize;
            let mark = cx::MAY << sure;
            *l.cc.add(i) = (*l.cc.add(i)).wrapping_sub(mark);
            *l.cc.add(e - 1) = (*l.cc.add(e - 1)).wrapping_add(mark);
            Self::paint(l, i + 1, e, at!(l.s, i), mark.wrapping_neg());
        }
    }

    /// The colon at `i` belongs to a label.
    #[cold]
    unsafe fn label(l: &L, i: usize) {
        unsafe {
            Self::unmark(l, i);
            put!(l.role, i - 1, LABEL);
            put!(l.role, i, LABEL_COLON);
            put!(l.c, i, cls::EOF);
            put!(l.lv, i, lev::NONE);
            put!(l.val, i, sx::STMT);
        }
    }

    /// The type regions at depth `d` that token `i` is in end before it after all: a member or statement
    /// without a semicolon.
    #[cold]
    unsafe fn cut(l: &L, i: usize, d: u8) -> bool {
        unsafe {
            let mut any = false;
            let mut j = i;
            while j > 0 {
                j -= 1;
                let c = at!(l.c, j);
                let sure = match c {
                    cls::RP | cls::RB | cls::RC | cls::TT => {
                        j = at!(l.link, j) as usize;
                        continue;
                    }
                    cls::LP | cls::LB | cls::LC | cls::TH | cls::LA | cls::SEMI => break,
                    cls::COLON => *l.c.add(j).sub(1) == cls::RP,
                    cls::REL | cls::EQ if matches!(at!(l.role, j), TAS | TASSIGN) => true,
                    cls::ISC => {
                        put!(l.link, j, i as u32);
                        continue;
                    }
                    _ => continue,
                };
                let e = at!(l.link, j) as usize;
                if e <= i {
                    break;
                }
                let mark = cx::MAY << sure as u8;
                *l.cc.add(e - 1) = (*l.cc.add(e - 1)).wrapping_add(mark);
                *l.cc.add(i - 1) = (*l.cc.add(i - 1)).wrapping_sub(mark);
                Self::paint(l, i, e, d, mark.wrapping_neg());
                put!(l.link, j, i as u32);
                any = true;
            }
            if any {
                put!(l.val, i - 1, sx::PDECO);
                Self::boundary(l, i);
            }
            any
        }
    }

    // ---- 6. frames

    #[inline(never)]
    unsafe fn openers(&mut self, l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let count = flatten(&self.m.ev[..l.words], l.list);
            let tb = self.tables;
            put!(l.ctxs, 0, (cx::STMT as u32) << 7);
            let mut fits = !0u64;
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let here = l.b.add(i);
                let c = *here.add(C) as usize;
                count!("event", c);
                if unlikely(c > cls::LA as usize) {
                    self.word(&{ l }, t, i, c as u8)?;
                    continue;
                }
                let q = at!(l.link, i) as usize;
                let there = l.b.add(q);
                let d = *here.add(S - 1) as usize;
                let mut ctx = at!(l.ctxs, d);
                let mut marks = *here.add(CC);
                // The last token of what this opens and the one behind it.
                let tail = there.add(C).cast::<u16>().read_unaligned() as usize;
                let idx = *tb.ki.get_unchecked(at!(l.k, i) as usize)
                    + *tb.la.get_unchecked(tail >> 8)
                    + (((marks & MARKS) as u32) << MARK_SHIFT)
                    + ctx
                    + *here.add(VAL - 1) as u32;
                let mut o = *tb.t.get_unchecked(idx as usize & (T_LEN - 1));
                if unlikely(o >= op3::RARE) {
                    o = self.rare(&{ l }, t, i, q, o, d)?;
                    ctx = at!(l.ctxs, d);
                    marks = *here.add(CC);
                }
                fits &= *tb.closes.get_unchecked(c) >> (tail & 63);
                let row = *tb.open.get_unchecked(o as usize);
                put!(l.role, i, row as u8);
                // What was put there in advance is higher.
                let v = there.add(VAL);
                *v = (*v).max((row >> 8) as u8);
                let inner = row >> 16 & 0xF80;
                put!(l.ctxs, d + 1, inner);
                // Differences, so that a running sum gives every token its context.
                let step = (inner.wrapping_sub(ctx) >> 7) as u8;
                *here.add(CC) = marks.wrapping_add(step);
                *there.add(CC) = (*there.add(CC)).wrapping_sub(step);
            }
            if fits & 1 == 0 {
                return Err(Stop::Fallback(0, "bracket kinds"));
            }
            Ok(())
        }
    }

    /// The context of the opener `i` before the loop gets to it, `REGION` in types.
    unsafe fn context(l: &L, i: usize, d: usize) -> u8 {
        unsafe {
            let ctx = (at!(l.ctxs, d) >> 7) as u8;
            match at!(l.cc, i) & MARKS {
                0 => ctx,
                MARKS if cx::plain_colons(ctx) => ctx,
                _ => cx::REGION,
            }
        }
    }

    /// Looks an opener up once more, after something around it has changed.
    unsafe fn again(&mut self, l: &L, t: &Tape, i: usize, q: usize, d: usize) -> Result<u8, Stop> {
        unsafe {
            let marks = ((at!(l.cc, i) & MARKS) as u32) << MARK_SHIFT;
            let idx = KI[at!(l.k, i) as usize] + LA[at!(l.c, q + 1) as usize] + at!(l.ctxs, d) + marks + *l.val.add(i).sub(1) as u32;
            let o = self.tables.t[idx as usize];
            if o >= op3::RARE { self.rare(l, t, i, q, o, d) } else { Ok(o) }
        }
    }

    #[inline(never)]
    fn newline(t: &Tape, i: usize) -> bool {
        count!("newline", 0);
        if i == 0 {
            return true;
        }
        let a = t.spans[i - 1].end as usize;
        let e = t.spans[i].start as usize;
        let s = &t.src[a..e];
        s.iter().enumerate().any(|(j, &c)| {
            c == b'\n' || c == b'\r' || (c == 0xE2 && s.get(j + 1) == Some(&0x80) && matches!(s.get(j + 2), Some(0xA8 | 0xA9)))
        })
    }
    /// What the older rules make of a state.
    fn state(l: &L, j: usize) -> u8 {
        let p = canon(at!(l.val, j));
        match p {
            st2::PBODYD | st2::PBODYE | st2::PBODYM | st2::PCLSD | st2::PCLSE | st2::BANG | st2::TNAME | st::BODYD | st::BODYM => st::VALUE,
            st2::AT => st::BIN,
            p => p,
        }
    }
    /// Whether a member can start right of a token that leaves state `p`.
    fn member_start(ctx: u8, p: u8) -> bool {
        if ctx == cx::CLASS || ctx == cx::MEMBERS {
            matches!(
                p,
                st::OPEN | st::COMMA | st::SEMI | st::STMT | st::MEMBER | st::STATIC | st::ASYNC | st::VALUE | st::N1 | st::N2 | st::KEYEND | st2::MOD
            )
        } else {
            matches!(p, st::OPEN | st::COMMA | st::ASYNC) || (ctx == cx::OBJECT && matches!(p, st::N1 | st::N2))
        }
    }
    fn statement_start(ctx: u8, p: u8) -> bool {
        (ctx == cx::STMT || ctx == cx::SWITCH)
            && matches!(
                p,
                st::OPEN | st::SEMI | st::STMT | st::COLON | st::EXPORT | st::EXPDEF | st::VALUE | st::N1 | st::N2 | st::NSTAR | st::DWEND | st::ARROWEND
                    | st2::MOD | st::BINDEND
            )
    }
    /// Makes token `i` end whatever is open to its left.
    unsafe fn boundary(l: &L, i: usize) {
        unsafe {
            put!(l.lv, i, 0);
        }
    }
    unsafe fn as_name(l: &L, i: usize) {
        unsafe {
            put!(l.c, i, cls::ID);
            // The level of a gap stays.
            if at!(l.lv, i) != lev::GAP {
                put!(l.lv, i, cls::ID - cls::EOF + lev::FAR);
            }
            put!(l.val, i, name_state(*l.c.add(i).sub(1)));
        }
    }

    /// The opener table asked for a look around.
    #[inline(never)]
    unsafe fn rare(&mut self, l: &L, t: &Tape, i: usize, q: usize, o: u8, d: usize) -> Result<u8, Stop> {
        unsafe {
            const OLD: u8 = op3::RARE.wrapping_sub(op::RARE);
            const R_CLASS: u8 = op::R_CLASS + OLD;
            const R_COMMA: u8 = op::R_COMMA + OLD;
            const R_TGT_ARR: u8 = op::R_TGT_ARR + OLD;
            const R_TGT_OBJ: u8 = op::R_TGT_OBJ + OLD;
            const R_NSTAR: u8 = op::R_NSTAR + OLD;
            const R_STAR: u8 = op::R_STAR + OLD;
            const R_GETSET: u8 = op::R_GETSET + OLD;
            const R_KWNAME: u8 = op::R_KWNAME + OLD;
            const R_FORHEAD: u8 = op::R_FORHEAD + OLD;
            count!("rare", o);
            let adjacent = || t.spans.get_unchecked(i - 1).end == t.spans.get_unchecked(i).start;
            if o == op3::R_TBR && i > 0 && adjacent() {
                return Ok(if at!(l.c, i + 1) == cls::RB { op3::TARR } else { op3::TIDX });
            }
            if o == op3::R_TFN {
                // The region ends here if the arrow is that of an arrow function.
                return Ok(if at!(l.cc, q) == 0 { op3::TGROUP } else { op3::TFN });
            }
            let ctx = Self::context(l, i, d);
            match o {
                op3::R_LABEL => {
                    // `a: {`, `a: for (`, but `let a: {`, `let a = 1, b: {`
                    let mut colon = i - 1;
                    while colon > 0 && at!(l.c, colon) != cls::COLON {
                        colon -= 1;
                    }
                    if colon + 1 < i || Self::named(l, colon) {
                        Self::label(l, colon);
                        return self.again(l, t, i, q, d);
                    }
                    Ok(op3::TOBJ)
                }
                op3::R_LATE => {
                    // `a ? (b) : c` at the start of a statement
                    if at!(l.c, i - 1) != cls::OPTQ {
                        return Err(Stop::Fallback(i as u32, "opener behind a key"));
                    }
                    put!(l.c, i - 1, cls::QUES);
                    let colon = Self::colon(l, i, d as u8, true, 0);
                    if colon >= l.n {
                        return Err(Stop::Fallback(i as u32, "conditional without a colon"));
                    }
                    Self::unmark(l, colon);
                    Self::take(l, i - 1, colon);
                    self.late.push(colon as u32);
                    put!(l.val, i - 1, cls::QUES);
                    self.conds.push((i as u32 - 1, i as u32 - 1, colon as u32));
                    self.again(l, t, i, q, d)
                }
                op3::R_FNKEY => Err(Stop::Fallback(i as u32, "function key")),
                op3::R_TUPLE => {
                    // `[a: T, b?: U, ...c: V[]]`
                    let inner = at!(l.s, i);
                    let mut j = i + 1;
                    while j < q {
                        j += (at!(l.c, j) == cls::SPREAD) as usize;
                        let e = j + 1 + (at!(l.c, j + 1) == cls::OPTQ) as usize;
                        if at!(l.c, e) == cls::COLON && (at!(l.c, j) & 0xFC == cls::ID || at!(l.k, j) >= 128) {
                            put!(l.role, j, KEY);
                            j = at!(l.link, e) as usize;
                        }
                        j = Self::find_class(l, j, inner, cls::COMMA, q) + 1;
                    }
                    Ok(op3::TTUPLE)
                }
                op3::R_LA => {
                    if ctx == cx::JSX {
                        return Ok(op3::TARGS);
                    }
                    // `<T>(a: T) => b`, `<T>(a): b => c` against `<T>a`
                    if at!(l.c, q + 1) == cls::LP {
                        let e = at!(l.link, q + 1) as usize + 1;
                        if matches!(at!(l.c, e), cls::ARROW | cls::COLON) {
                            return Ok(op3::TPAR_T);
                        }
                    }
                    // The name of its operand is no member.
                    if at!(l.c, q + 1) == cls::ID {
                        put!(l.val, q + 1, sx::VALUE);
                    }
                    Ok(op3::TASSERT)
                }
                op3::R_TBR | op3::R_CUT => {
                    if !Self::newline(t, i) {
                        return match (o, at!(l.c, i + 1)) {
                            (op3::R_CUT, _) => Err(Stop::Fallback(i as u32, "bracket behind a type")),
                            (_, cls::RB) => Ok(op3::TARR),
                            _ => Ok(op3::TIDX),
                        };
                    }
                    // The line break ends the type: a new member or statement
                    if !Self::cut(l, i, d as u8) {
                        return Err(Stop::Fallback(i as u32, "bracket on a new line behind a type"));
                    }
                    self.again(l, t, i, q, d)
                }
                op3::R_INDEX => {
                    if at!(l.c, i - 1) == cls::ID && at!(l.role, i - 1) == 0 && !Self::newline(t, i) {
                        // `get [key]()`
                        let text = t.text(i - 1);
                        if text == "get" || text == "set" {
                            put!(l.role, i - 1, if text == "get" { GET } else { SET });
                        }
                    }
                    if at!(l.c, i + 1) == cls::ID && at!(l.c, i + 2) == cls::COLON {
                        return Ok(op3::INDEXSIG);
                    }
                    if ctx == cx::MEMBERS && at!(l.c, i + 1) == cls::ID && at!(l.c, i + 2) == cls::IN {
                        // `{ -readonly [K in T]-?: U }`: the frame is a mapped type.
                        let mut open = i - 1;
                        while at!(l.c, open) != cls::LC {
                            if open == 0 || !matches!(at!(l.c, open), cls::MODC | cls::UNOP | cls::ADD) {
                                return Err(Stop::Fallback(i as u32, "mapped type"));
                            }
                            put!(l.role, open, MOD);
                            open -= 1;
                        }
                        put!(l.role, open, TMAPPED);
                        let close = at!(l.link, open) as usize;
                        let step = cx::MAPPED.wrapping_sub(cx::MEMBERS);
                        *l.cc.add(open) = (*l.cc.add(open)).wrapping_add(step);
                        *l.cc.add(close) = (*l.cc.add(close)).wrapping_sub(step);
                        put!(l.ctxs, d, (cx::MAPPED as u32) << 7);
                        if matches!(at!(l.c, q + 1), cls::ADD | cls::UNOP) {
                            put!(l.role, q + 1, MOD);
                        }
                        // `[K in T as U]`
                        let mut j = Self::find_class(l, i + 3, at!(l.s, i), cls::REL, q);
                        while j < q {
                            if at!(l.role, j) == TAS {
                                put!(l.role, j, MAP_AS);
                            }
                            j = Self::find_class(l, j + 1, at!(l.s, i), cls::REL, q);
                        }
                        return Ok(op3::MAPK);
                    }
                    Ok(op::COMPUTED)
                }
                R_CLASS => {
                    if Self::newline(t, i) && (ctx == cx::STMT || ctx == cx::SWITCH) {
                        Self::boundary(l, i);
                        return Ok(op::BLOCK);
                    }
                    if at!(l.c, i - 1) == cls::RP && (ctx == cx::OBJECT || ctx == cx::CLASS) {
                        let o = at!(l.link, i - 1) as usize;
                        if at!(l.k, o - 1) >= 128
                            && Self::member_start(ctx, canon(*l.val.add(o).sub(2)))
                            && (o + 1..i - 1).all(|j| at!(l.c, j) > cls::TT)
                        {
                            Self::as_name(l, o - 1);
                            put!(l.role, o - 1, KEY);
                            put!(l.role, o, PARAMS);
                            put!(l.cc, o, cx::PARAMS.wrapping_sub(ctx));
                            put!(l.cc, i - 1, ctx.wrapping_sub(cx::PARAMS));
                            return Ok(op::FNB_M);
                        }
                    }
                    Err(Stop::Fallback(i as u32, "brace after a value"))
                }
                R_COMMA => {
                    if at!(l.role, i - 1) == SEP {
                        // `import a, { b } from "c"`
                        return Ok(op::ISPECS);
                    }
                    if at!(l.c, q + 1) != cls::EQ {
                        return Ok(op::OBJECT);
                    }
                    // `var a, [b] = c` against `a, [b] = c`
                    let array = at!(l.c, i) == cls::LB;
                    if Self::declared(l, i - 1, d as u8) {
                        return Ok(if array { op::ARRBIND } else { op::OBJBIND });
                    }
                    self.patch.push(i as u32);
                    Ok(if array { op::ARRTGT } else { op::OBJTGT })
                }
                R_TGT_ARR => {
                    self.patch.push(i as u32);
                    Ok(op::ARRTGT)
                }
                R_TGT_OBJ => {
                    self.patch.push(i as u32);
                    Ok(op::OBJTGT)
                }
                R_NSTAR => {
                    // `*name(` in an object or class: a generator method or a product
                    if Self::member_start(ctx, canon(*l.val.offset(i as isize - 3))) || Self::state(l, i - 3) == st::VALUE && ctx == cx::CLASS {
                        put!(l.role, i - 2, METHOD_STAR);
                        put!(l.val, i - 2, sx::MSTAR);
                        return Ok(if at!(l.c, i) == cls::LA { op3::TPAR_K } else { op::PARAMS_M });
                    }
                    Ok(if at!(l.c, i) == cls::LA { op3::TARGS } else { op::CALL })
                }
                R_STAR => {
                    if Self::member_start(ctx, canon(*l.val.offset(i as isize - 2))) || Self::state(l, i - 2) == st::VALUE && ctx == cx::CLASS {
                        put!(l.role, i - 1, METHOD_STAR);
                        put!(l.val, i - 1, sx::MSTAR);
                        return Ok(op::COMPUTED);
                    }
                    Ok(op::ARRAY)
                }
                R_GETSET => {
                    // `get [key]() {`
                    if ctx == cx::CLASS {
                        return self.rare(l, t, i, q, op3::R_INDEX, d);
                    }
                    let text = t.text(i - 1);
                    if text != "get" && text != "set" {
                        return Err(Stop::Fallback(i as u32, "bracket after a member name"));
                    }
                    put!(l.role, i - 1, if text == "get" { GET } else { SET });
                    Ok(op::COMPUTED)
                }
                R_KWNAME => {
                    // `delete(key) {` in a class or object
                    if at!(l.k, i - 1) >= 128 && Self::member_start(ctx, Self::state(l, i.wrapping_sub(2))) {
                        Self::as_name(l, i - 1);
                        put!(l.role, i - 1, KEY);
                        return Ok(if at!(l.c, i) == cls::LA {
                            op3::TPAR_K
                        } else if ctx == cx::MEMBERS {
                            op3::SIGNATURE
                        } else {
                            op::PARAMS_M
                        });
                    }
                    if at!(l.c, i) == cls::LA {
                        return self.rare(l, t, i, q, op3::R_LA, d);
                    }
                    let la = (LA[at!(l.c, q + 1) as usize] >> 12) as u8;
                    let o = crate::skel_tables::open_role(0, la, cx::old(cx::LIST), Self::state(l, i - 1));
                    if o >= op::RARE { Err(Stop::Fallback(i as u32, "keyword before a parenthesis")) } else { Ok(o) }
                }
                R_FORHEAD => {
                    let inner = at!(l.s, i);
                    let mut j = i + 1;
                    if at!(l.c, j) == cls::VAR {
                        j += 1;
                        j = if at!(l.c, j) <= cls::TH { at!(l.link, j) as usize + 1 } else { j + 1 };
                    } else {
                        // `a.b[c] of`: stop at anything a target cannot contain
                        loop {
                            match at!(l.c, j) {
                                cls::LB | cls::LC | cls::LP => j = at!(l.link, j) as usize + 1,
                                cls::ID if j > i + 1 && at!(l.k, j) == k::KwOf && !matches!(at!(l.c, j - 1), cls::DOT | cls::QDOT) => break,
                                cls::ID | cls::DOT | cls::QDOT | cls::PRIV | cls::THIS | cls::SUPER | cls::BANGP => j += 1,
                                _ => break,
                            }
                        }
                    }
                    let of = at!(l.k, j) == k::KwOf && at!(l.c, j) == cls::ID;
                    if of || at!(l.c, j) == cls::IN {
                        put!(l.role, j, if of { FOR_OF } else { FOR_IN });
                        put!(l.val, j, sx::EXPR);
                        // From here on a separator that ends whatever is left of it.
                        put!(l.c, j, cls::EOF);
                        put!(l.link, j, q as u32);
                        put!(l.lv, j, 0);
                        if matches!(at!(l.c, i + 1), cls::LB | cls::LC) && at!(l.link, i + 1) as usize + 1 == j {
                            put!(l.val, i, sx::TGTHEAD);
                        }
                        return Ok(op::FORHEAD);
                    }
                    // The two semicolons separate without ending statements.
                    for _ in 0..2 {
                        j = Self::find_class(l, j, inner, cls::SEMI, q);
                        if j >= q {
                            return Err(Stop::Fallback(i as u32, "for head"));
                        }
                        put!(l.role, j, FOR_SEMI);
                        put!(l.c, j, cls::TM);
                        j += 1;
                    }
                    Ok(op::FORHEAD)
                }
                _ => Err(Stop::Fallback(i as u32, "opener")),
            }
        }
    }

    /// Whether the colon at `i` stands behind the first name of a statement.
    unsafe fn named(l: &L, i: usize) -> bool {
        unsafe {
            let start = matches!(*l.val.add(i).sub(1), sx::N1 | sx::N1B | sx::N2) && at!(l.c, i - 1) == cls::ID;
            start && *l.c.add(i).sub(2) != cls::COMMA
        }
    }

    /// Whether what stands in front of the separator or start `i` in the frame at depth `d` belongs to a
    /// declaration: `var a, b`.
    unsafe fn declared(l: &L, i: usize, d: u8) -> bool {
        unsafe {
            let mut j = i as isize;
            loop {
                // Tokens j - 32 .. j
                let p = l.b.offset(j - 32);
                let front = ld(p.add(S - 1));
                let same = eq(front, b(d));
                let lv = ld(p.add(LV));
                let c = ld(p.add(C));
                // The colon of a conditional ends nothing here; its level is that of the others.
                let ends = eq(min(lv, b(lev::COMMA)), lv);
                let stops = mask(or(and(same, or(ends, eq(c, b(cls::VAR)))), gt(b(d), front)));
                if stops == 0 {
                    j -= 32;
                    if j <= 0 {
                        return false;
                    }
                    continue;
                }
                let at = j - 1 - stops.leading_zeros() as isize;
                if at < 0 {
                    return false;
                }
                let at = at as usize;
                match at!(l.c, at) {
                    cls::VAR => return true,
                    cls::EOF if matches!(at!(l.role, at), COND_C | alias::TCOND_C) => j = at as isize,
                    cls::COMMA if at!(l.s, at) == d && at!(l.lv, at) != 0 => {
                        if at!(l.role, at) == DSEP {
                            return true;
                        }
                        j = at as isize;
                    }
                    _ => return false,
                }
            }
        }
    }

    /// What stands between the openers and depends on the frame: functions, return types, words.
    #[inline(never)]
    unsafe fn word(&mut self, l: &L, t: &Tape, i: usize, class: u8) -> Result<(), Stop> {
        unsafe {
            if class == cls::EOF {
                return Ok(());
            }
            if class == cls::COLON {
                // Behind a return type stands what stood behind the parameters.
                let state = match *l.val.add(i).sub(1) {
                    sx::BODYD => sx::PBODYD,
                    sx::BODYE => sx::PBODYE,
                    sx::BODYM => sx::PBODYM,
                    _ => return Ok(()),
                };
                let v = l.val.add(at!(l.link, i) as usize).sub(1);
                *v = (*v).max(state);
                return Ok(());
            }
            let d = *l.s.add(i).sub(1) as usize;
            let ctx = (at!(l.ctxs, d) >> 7) as u8;
            let raw_before = *l.val.add(i).sub(1);
            if class == cls::FN {
                let o = self.tables.t[((6 << 14) + ((ctx as u32) << 7) + raw_before as u32) as usize];
                if o >= op3::RARE {
                    if o == op3::R_FNKEY {
                        // `{ function(a) {} }`
                        Self::as_name(l, i);
                        put!(l.role, i, KEY);
                        return Ok(());
                    }
                    return Err(Stop::Fallback(i as u32, "function"));
                }
                // The state goes to the name, or to the token itself.
                let name = i + (at!(l.c, i + 1) > cls::LA) as usize;
                let row = OPEN[o as usize];
                put!(l.link, i, name as u32);
                put!(l.role, i, row as u8);
                put!(l.val, name, (row >> 8) as u8);
                return Ok(());
            }
            self.keyword(l, t, i, d, ctx)
        }
    }

    /// Contextual and rare keywords, visited in token order between the openers.
    #[inline(never)]
    unsafe fn keyword(&mut self, l: &L, t: &Tape, i: usize, d: usize, ctx: u8) -> Result<(), Stop> {
        unsafe {
            let next = at!(l.c, i + 1);
            let raw_before = *l.val.add(i).sub(1);
            let before = Self::state(l, i.wrapping_sub(1));
            let class = at!(l.c, i);
            count!("word", class);
            const ENDS_NAME: [u8; 11] = [
                cls::LP, cls::EQ, cls::SEMI, cls::RC, cls::COMMA, cls::COLON, cls::OPTQ, cls::QUES, cls::LA, cls::BANGP, cls::RP,
            ];
            // `a: import("b").C`
            if class == cls::IMPORT && next == cls::LP && Self::context(l, i + 1, d) & 0xF8 == cx::TYPE {
                put!(l.role, i, TIMPORT);
                put!(l.val, i, cls::DOT);
                return Ok(());
            }
            // Names of attributes and of members of types
            if ctx == cx::JSX
                || ctx == cx::MEMBERS && class != cls::ID
                || ctx == cx::ENUM && next != cls::DOT && matches!(before, st::OPEN | st::COMMA)
            {
                Self::as_name(l, i);
                return Ok(());
            }
            // `class() {}` in a class
            let word = at!(l.k, i);
            if matches!(ctx, cx::OBJECT | cx::CLASS)
                && matches!(next, cls::LP | cls::LA)
                && word >= k::KwBreak
                && word <= k::KwYield
                && class != cls::ID
                && Self::member_start(ctx, before)
            {
                Self::as_name(l, i);
                put!(l.role, i, KEY);
                return Ok(());
            }
            match class {
                cls::ID => {}
                cls::AT => {
                    // `@(a)`, `@a.b(c)`
                    let mut j = if next == cls::LP { at!(l.link, i + 1) as usize + 1 } else { i + 2 };
                    loop {
                        match at!(l.c, j) {
                            cls::DOT => j += 2,
                            cls::LP | cls::LA => j = at!(l.link, j) as usize + 1,
                            _ => break,
                        }
                    }
                    put!(l.role, i, DECORATOR);
                    put!(l.link, i, j as u32);
                    // What follows stands where the decorator does.
                    let first = matches!(ctx, cx::CLASS | cx::PARAMS) || Self::statement_start(ctx, before);
                    put!(l.val, j - 1, if first { sx::PDECO } else { sx::PDECX });
                }
                cls::CLASS => {
                    let decl = Self::statement_start(ctx, before);
                    let mut j = i + 1;
                    if at!(l.c, j) == cls::ID {
                        put!(l.val, j, sx::TNAME);
                        j += 1;
                    }
                    if at!(l.c, j) == cls::LA {
                        j = at!(l.link, j) as usize + 1;
                    }
                    let extends = j;
                    let mut body = j;
                    if at!(l.c, j) != cls::LC {
                        loop {
                            body = Self::find_class(l, body, d as u8, cls::LC, l.n);
                            if body >= l.n {
                                return Err(Stop::Fallback(i as u32, "class without a body"));
                            }
                            if at!(l.lv, body) == lev::GAP {
                                break;
                            }
                            body = at!(l.link, body) as usize + 1;
                        }
                    }
                    put!(l.role, i, if decl { CLASS_DECL } else { CLASS_EXPR });
                    put!(l.link, i, at!(l.link, body) + 1);
                    put!(l.val, body - 1, if decl { sx::PCLSD } else { sx::PCLSE });
                    if at!(l.c, extends) == cls::EXTENDS {
                        let e = Self::find_class(l, extends, d as u8, cls::IMPL, body).min(body);
                        put!(l.link, extends, e as u32);
                    }
                }
                cls::FNG => {
                    let decl = Self::statement_start(ctx, before);
                    let state = if decl { sx::FND } else { sx::FNE };
                    let named = at!(l.c, i + 2) > cls::LA;
                    put!(l.role, i, if decl { FN_DECL } else { FN_EXPR });
                    put!(l.role, i + 1, FN_STAR);
                    put!(l.val, i + 1, state);
                    if named {
                        put!(l.val, i + 2, state);
                    }
                    put!(l.link, i, (i + 1 + named as usize) as u32);
                }
                cls::DO if next == cls::LP && matches!(ctx, cx::OBJECT | cx::CLASS) => {
                    if !Self::member_start(ctx, before) {
                        return Err(Stop::Fallback(i as u32, "do"));
                    }
                    Self::as_name(l, i);
                    put!(l.role, i, KEY);
                }
                cls::DO => {
                    let w = if next == cls::LC { at!(l.link, i + 1) as usize + 1 } else { Self::skip_statement(l, i + 1, 0) };
                    if at!(l.c, w) != cls::WHILE {
                        return Err(Stop::Fallback(w as u32, "do without while"));
                    }
                    put!(l.role, w, DO_WHILE);
                    put!(l.c, w, cls::DWHILE);
                    Self::boundary(l, w);
                    // The next statement may start right behind its parenthesis, but this is no empty one.
                    let e = at!(l.link, w + 1) as usize + 1;
                    if at!(l.c, e) == cls::SEMI {
                        put!(l.role, e, SEMI);
                    }
                }
                cls::ASYNC if matches!(*l.c.add(i).sub(1), cls::FN) || *l.c.add(i).sub(2) == cls::FNG => {
                    // The name of a function; its state has been set with the function's.
                    put!(l.c, i, cls::ID);
                }
                cls::ASYNC => {
                    let line = Self::newline(t, i + 1);
                    let member = matches!(ctx, cx::OBJECT | cx::CLASS) && Self::member_start(ctx, before);
                    // `async (a): T => b`, `async <T>(a) => b`
                    let arrow = || {
                        let p = if next == cls::LA { at!(l.link, i + 1) as usize + 1 } else { i + 1 };
                        at!(l.c, p) == cls::LP && matches!(at!(l.c, at!(l.link, p) as usize + 1), cls::ARROW | cls::COLON)
                    };
                    if !line && (next == cls::FN || next == cls::FNG) {
                        put!(l.val, i, raw_before);
                    } else if !line && next == cls::ID && at!(l.c, i + 2) == cls::ARROW {
                        put!(l.val, i, sx::EXPR);
                    } else if !line && !member && matches!(next, cls::LP | cls::LA) && arrow() {
                    } else if member && !line && !ENDS_NAME.contains(&next) {
                    } else {
                        Self::as_name(l, i);
                    }
                }
                cls::STATIC => {
                    let modifier = ctx == cx::CLASS && Self::member_start(ctx, before) && !ENDS_NAME.contains(&next);
                    let word = at!(l.k, i + 1);
                    if !modifier {
                        Self::as_name(l, i);
                    } else if word >= k::KwBreak && word <= k::KwYield {
                        Self::as_name(l, i + 1);
                    }
                }
                cls::IMPORT => match next {
                    cls::LP => {
                        put!(l.role, i, IMPORT_CALL);
                        put!(l.val, i, sx::VALUE);
                    }
                    cls::DOT => {
                        put!(l.role, i, META);
                        put!(l.val, i, sx::VALUE);
                    }
                    _ => {}
                },
                cls::EXPORT => match at!(l.k, i + 1) {
                    k::Eq => put!(l.role, i + 1, EXPORT_EQ),
                    k::Star => put!(l.role, i + 1, STAR),
                    _ => {}
                },
                cls::DEFAULT => {
                    if matches!(next, cls::COMMA | cls::RC) && ctx == cx::SPECS {
                        // `export { default } from "a"`
                        Self::as_name(l, i);
                    } else if matches!(ctx, cx::OBJECT | cx::CLASS) && Self::member_start(ctx, before) && matches!(next, cls::LP | cls::LA)
                        || ctx == cx::CLASS && Self::member_start(ctx, before) && ENDS_NAME.contains(&next)
                    {
                        // `{ default() {} }`, `class { default = 1 }`
                        Self::as_name(l, i);
                        put!(l.role, i, KEY);
                    } else {
                        return Err(Stop::Fallback(i as u32, "default"));
                    }
                }
                cls::AWAIT => {
                    if *l.c.add(i).sub(1) == cls::FOR {
                        put!(l.role, i, FOR_AWAIT);
                        put!(l.val, i, cls::FOR);
                    }
                }
                cls::YIELD => {
                    if next == cls::STAR {
                        put!(l.role, i + 1, YIELD_STAR);
                        put!(l.val, i + 1, sx::EXPR);
                    } else if (next <= cls::LA || next >= cls::UNOP && next <= cls::INCDEC) && Self::newline(t, i + 1) {
                        Self::boundary(l, i + 1);
                        put!(l.val, i, sx::STMT);
                    } else {
                        // A name behind it is no binding.
                        put!(l.val, i, sx::EXPR);
                    }
                }
                _ => return Err(Stop::Fallback(i as u32, "keyword")),
            }
            Ok(())
        }
    }

    /// The middle of a conditional is a frame of its own, and so is what stands behind `extends`.
    #[inline(never)]
    unsafe fn raises(&mut self, l: L) {
        unsafe {
            for &(e, q, colon) in &self.conds {
                let (e, q, colon) = (e as usize, q as usize, colon as usize);
                if e != q {
                    put!(l.lv, e, lev::TARROW);
                    Self::raise(&l, e, q);
                    put!(l.lv, q, 0);
                } else {
                    Self::raise(&l, q, colon);
                }
            }
        }
    }

    /// Adds one to the depth of tokens `j..end`.
    unsafe fn raise(l: &L, mut j: usize, end: usize) {
        static ONES: [u8; 64] = {
            let mut t = [0; 64];
            let mut i = 0;
            while i < 32 {
                t[i] = 1;
                i += 1;
            }
            t
        };
        unsafe {
            while j < end {
                let left = (end - j).min(32);
                let p = l.s.add(j);
                sv(p, add(ld(p), ld(ONES.as_ptr().add(32 - left))));
                j += 32;
            }
        }
    }
    /// End of the statement at `j`, before any roles are known. Only for `do` without braces.
    unsafe fn skip_statement(l: &L, mut j: usize, nested: usize) -> usize {
        unsafe {
            if nested > 50 {
                return l.n;
            }
            let link = |j: usize| at!(l.link, j) as usize;
            match at!(l.c, j) {
                cls::LC => link(j) + 1,
                cls::IF => {
                    let e = Self::skip_statement(l, link(j + 1) + 1, nested + 1);
                    if at!(l.c, e) == cls::ELSE { Self::skip_statement(l, e + 1, nested + 1) } else { e }
                }
                cls::FOR | cls::WHILE | cls::WITH => {
                    let open = j + 1 + (at!(l.c, j + 1) == cls::AWAIT) as usize;
                    Self::skip_statement(l, link(open) + 1, nested + 1)
                }
                cls::SWITCH => link(link(j + 1) + 1) + 1,
                cls::TRY => {
                    let mut e = link(j + 1) + 1;
                    if at!(l.c, e) == cls::CATCH {
                        e = if at!(l.c, e + 1) == cls::LP { link(link(e + 1) + 1) + 1 } else { link(e + 1) + 1 };
                    }
                    if at!(l.c, e) == cls::FINALLY { link(e + 1) + 1 } else { e }
                }
                cls::DO => {
                    let w = Self::skip_statement(l, j + 1, nested + 1);
                    let e = link(w + 1) + 1;
                    e + (at!(l.c, e) == cls::SEMI) as usize
                }
                _ => loop {
                    match at!(l.c, j) {
                        cls::SEMI => return j + 1,
                        cls::EOF | cls::RC | cls::WHILE => return j,
                        cls::LP..=cls::LA => j = link(j) + 1,
                        _ => j += 1,
                    }
                },
            }
        }
    }

    // ---- 7. roles

    /// Everything that is not a bracket, 32 tokens at a time.
    ///
    /// The role of a token is its class, unless one of eight conditions holds that the class waits for (`WHEN`). Names are
    /// keys or bound by the state in front of them and the frame.
    #[inline(never)]
    unsafe fn roles(&mut self, l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let mut run = b(cx::STMT);
            let mut before = zero();
            let mut colon_before = zero();
            for w in 0..l.words {
                let mut m_op = 0u64;
                let mut m_kw = 0u64;
                for half in 0..2 {
                    let i = w * 64 + half * 32;
                    let start = run;
                    loop {
                        let here = l.b.add(i);
                        let c = ld(here.add(C));
                        let cp = ld(here.add(C - 1));
                        let p = ld(here.add(VAL - 1));
                        // Context in front of the token: a closer sees the frame it closes.
                        run = start;
                        let v = sum(ld(here.add(CC - 1)), &mut run);
                        let f = lut32(&FRAME, v);
                        let g = lut32(&FRAME2, v);
                        let high = and(_mm256_srli_epi16::<4>(c), b(15));
                        let mut when = and(lut16(&WHEN_COL, c), lut16(&WHEN_ROW, high));
                        let mut work = and(lut16(&WORK_COL, c), lut16(&WORK_ROW, high));

                        // A colon behind `)` announces a return type, others a type if the frame says so. The token behind
                        // it is one even if nobody has marked it.
                        let place = or(and(g, b(when::FRAMES)), and(eq(cp, b(cls::RP)), b(when::COLON)));
                        let colon = and(up::<5>(and(when, place)), b(0x80));
                        let announced = _mm256_srli_epi16::<4>(prev1(colon, colon_before));
                        let kind = or(and(_mm256_srli_epi16::<3>(v), b(15)), announced);
                        let types = lut16(&TYPED, kind);
                        let side = xor(rect(&SIDE_COL, &SIDE_ROW, p), b(side::FLIP));
                        let s = and(side, lut16(&PASS, kind));

                        // Names by their place
                        let cn = ld(here.add(C + 1));
                        let key = add(lut16(&PLACE, and(s, f)), and(f, lut_low(&ALONE, cn)));
                        let parameter = and(andnot(types, eq(cn, b(cls::ARROW))), b(alias::BIND));
                        let name = and(or(key, parameter), eq(and(c, b(0xFC)), b(cls::ID)));

                        // Classes that mean something else here
                        let facts = or(andnot(b(side::PLACES), s), place);
                        let usual = eq(and(when, facts), zero());
                        let mut r = max(add(c, andnot(usual, b(when::MORE))), name);
                        r = sel(r, b(TQUERY), and(eq(r, b(alias::TNEG)), eq(ld(l.k.add(i)), b(k::KwTypeof))));

                        // `=` behind a binding, a key or a type
                        let marked = and(types, b(work::COLON | work::BARS));
                        let known = or(name, marked);
                        let known_before = prev1(known, before);
                        let declared = or(known_before, eq(or(p, b(1)), b(sx::KEYEND)));
                        r = sel(r, add(and(g, b(frame::KIND)), b(alias::INIT)), and(declared, eq(c, b(cls::EQ))));

                        let mut operand = c;
                        if l.jsx {
                            let tags = eq(and(v, b(cx::FRAME)), b(cx::JSX));
                            if bits(tags) != 0 {
                                r = Self::tags(r, ld(l.k.add(i)), c, ld(l.k.add(i).sub(1)), tags);
                                when = andnot(tags, when);
                                work = andnot(tags, work);
                                operand = or(c, tags);
                            }
                        }
                        // What earlier passes decided stands.
                        let lane = ld(l.role.add(i));
                        let open = eq(lane, zero());
                        r = sel(lane, r, open);

                        // Two operands in a row: a statement ended without a semicolon, or a modifier.
                        let word = eq(cp, b(cls::ID));
                        let starts = andnot(gt(c, b(cls::AT)), and(and(side, work), b(work::STARTS | work::SIGN)));
                        let lines = or(g, andnot(word, up::<1>(g)));
                        let ends = ends_mask(andnot(eq(cp, b(cls::INCDEC)), and(lines, up::<1>(starts))));
                        // In types only `get` and `set` are left to see.
                        let settled = andnot(eq(known_before, b(alias::KEY | work::COLON | work::BARS)), types);
                        let gap = andnot(settled, andnot(ends, starts));
                        // `a: b` as a statement: a label, or a type behind `let a = 1, b`
                        let label = and(andnot(known_before, and(and(work, g), word)), b(work::COLON));
                        let mut gaps = 0;
                        let odd = or(gap, label);
                        if unlikely(_mm256_testz_si256(odd, odd) == 0) {
                            if mask(label) != 0 && Self::labels(&l, i, mask(label))? {
                                continue;
                            }
                            gaps = mask(gt(gap, zero()));
                        }
                        before = known;
                        colon_before = colon;
                        sv(l.role.add(i), r);

                        // Levels that depend on the frame: colons that nobody claimed end nothing, `|` and `&` are operators.
                        let lvp = here.add(LV);
                        let mut lv = xor(ld(lvp), andnot(marked, and(work, b(work::COLON | work::BARS))));
                        lv = sel(lv, b(lev::TARROW), eq(r, b(TARROW)));
                        lv = andnot(or(ends, eq(p, b(cls::SRC))), lv);
                        sv(lvp, lv);
                        if unlikely(gaps != 0) {
                            self.gaps(&l, t, i, gaps)?;
                        }

                        // Work for the scalar passes
                        let n = sub(operand, b(cls::EQ));
                        let infix = andnot(eq(c, b(cls::QUES)), eq(min(n, b(cls::AWAIT - cls::EQ)), n));
                        let ops = or(infix, up::<4>(and(andnot(usual, when), open)));
                        let words = or(up::<4>(work), and(usual, up::<5>(work)));
                        m_op |= (bits(ops) as u64) << (half * 32);
                        m_kw |= (bits(words) as u64) << (half * 32);
                        break;
                    }
                }
                *self.m.op.get_unchecked_mut(w) = m_op;
                *self.m.kw.get_unchecked_mut(w) = m_kw;
            }
            let keep = (1u64 << (l.n % 64)) - 1;
            for m in [&mut self.m.op, &mut self.m.kw] {
                m[l.words - 1] &= keep;
            }
            for j in 0..32 {
                put!(l.role, l.n + j, NONE);
            }
            Ok(())
        }
    }

    /// Colons behind the first name of a statement. True if something had to be changed.
    #[cold]
    #[inline(never)]
    unsafe fn labels(l: &L, i: usize, mut m: u32) -> Result<bool, Stop> {
        unsafe {
            let mut any = false;
            while m != 0 {
                let j = i + m.trailing_zeros() as usize;
                m &= m - 1;
                if at!(l.c, j) != cls::COLON || j < 2 && at!(l.c, j - 1) != cls::ID || *l.c.add(j).sub(2) == cls::COMMA {
                    continue;
                }
                let d = at!(l.s, j);
                for e in j + 1..at!(l.link, j) as usize {
                    if at!(l.c, e) <= cls::LA && *l.s.add(e).sub(1) == d {
                        return Err(Stop::Fallback(j as u32, "label in front of an expression"));
                    }
                }
                Self::label(l, j);
                any = true;
            }
            Ok(any)
        }
    }

    /// Roles of what stands directly in an element: its tags and children.
    #[inline(never)]
    unsafe fn tags(r: V, x: V, c: V, xb: V, tags: V) -> V {
        unsafe {
            let word = or(x, or(eq(x, b(k::Ident)), eq(x, b(k::IdentEscaped))));
            let first = or(eq(xb, b(k::JsxLt)), eq(xb, b(k::Slash)));
            let part = or(eq(xb, b(k::Dot)), eq(xb, b(k::Colon)));
            let mut t = sel(r, sel(sel(b(JSX_ATTR), b(JSX_NAME), first), b(NAME), part), word);
            t = sel(t, b(JSX_EQ), eq(c, b(cls::EQ)));
            t = sel(t, b(JSX_GT), eq(c, b(cls::REL)));
            t = sel(t, b(JSX_SLASH), eq(c, b(cls::MUL)));
            t = sel(t, b(JSX_COLON), eq(c, b(cls::COLON)));
            t = sel(t, b(JSX_TEXT), eq(c, b(cls::JTEXT)));
            t = sel(t, b(JSX_CLOSE_LT), eq(c, b(cls::JCL)));
            sel(r, t, tags)
        }
    }

    /// Tokens that start something right after a finished operand, where that may be a modifier.
    #[inline(never)]
    unsafe fn gaps(&mut self, l: &L, t: &Tape, i: usize, mut m: u32) -> Result<(), Stop> {
        unsafe {
            while m != 0 {
                let j = i + m.trailing_zeros() as usize;
                m &= m - 1;
                if j >= l.n {
                    break;
                }
                let c = at!(l.c, j);
                let prev = *l.c.offset(j as isize - 1);
                count!("gap", prev);
                count!("gappair", (at!(l.k, j - 1) as u32) << 8 | at!(l.k, j) as u32);
                if c == cls::ADD {
                    // `} -1 !== a && b()`: the class was chosen before `}` was known to end a block
                    put!(l.c, j, cls::UNOP);
                    put!(l.lv, j, cls::UNOP - cls::EOF + lev::FAR);
                    if at!(l.role, j) == cls::ADD {
                        put!(l.role, j, UNARY);
                    }
                    continue;
                }
                if prev == cls::INCDEC {
                    // `a ++ b`: postfix, or prefix on a new line, or prefix after a block
                    let operand = side_of(*l.val.offset(j as isize - 2)) & side::DONE != 0;
                    if !operand {
                        continue;
                    }
                    if Self::newline(t, j - 1) {
                        put!(l.role, j - 1, PREFIX);
                        self.late.push(j as u32 - 1);
                        Self::boundary(l, j - 1);
                        continue;
                    }
                } else if prev == cls::ID && matches!(NORM[at!(l.role, j - 1) as usize], KEY | SHORT) {
                    // `get name`; a class field without a semicolon needs a newline
                    let text = t.text(j - 1);
                    if (text == "get" || text == "set") && !Self::newline(t, j) {
                        put!(l.role, j - 1, if text == "get" { GET } else { SET });
                        continue;
                    }
                }
                if Self::newline(t, j) {
                    Self::boundary(l, j);
                }
            }
            Ok(())
        }
    }

    // ---- 8. right sides
    /// First token from `j` in the frame at depth `d` whose level is at most `bound`.
    #[inline(always)]
    unsafe fn find(l: L, j: usize, d: u8, bound: u8) -> usize {
        unsafe {
            // Depth in front of a token: the frame it belongs to.
            let p = l.b.add(j);
            let same = eq(b(d), ld(p.add(S - 1)));
            let lv = ld(p.add(LV));
            let m = mask(and(eq(min(lv, b(bound)), lv), same));
            if likely(m != 0) { j + m.trailing_zeros() as usize } else { Self::far(&{ l }, j, d, bound) }
        }
    }
    /// `find` beyond the first 32 tokens, stepping over brackets.
    #[cold]
    #[inline(never)]
    unsafe fn far(l: &L, mut j: usize, d: u8, bound: u8) -> usize {
        unsafe {
            count!("far", 0);
            loop {
                let same = eq(b(d), ld(l.s.add(j).sub(1)));
                let lv = ld(l.lv.add(j));
                let m = mask(and(eq(min(lv, b(bound)), lv), same));
                if m != 0 {
                    return j + m.trailing_zeros() as usize;
                }
                // Everything behind the last token of the frame is inside what that token opens.
                let last = j + 31 - mask(same).leading_zeros() as usize;
                j = if at!(l.s, last) > d { at!(l.link, last) as usize + 1 } else { j + 32 };
            }
        }
    }
    /// Right sides of operators, assignments, arrows and conditionals: up to the next operator that
    /// binds no tighter.
    #[inline(never)]
    unsafe fn operators(&mut self, l: L) {
        unsafe {
            let count = flatten_sparse(&self.m.op[..l.words], l.list);
            let bound = self.tables.bound.as_ptr();
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                count!("operator", at!(l.role, i));
                let q = Self::find(l, i + 1, *l.b.add(i).add(S), at!(bound, at!(l.role, i) as usize));
                put!(l.link, i, q as u32);
            }
            for &i in &self.late {
                let i = i as usize;
                let q = Self::find(l, i + 1, at!(l.s, i), at!(bound, at!(l.role, i) as usize));
                put!(l.link, i, q as u32);
            }
        }
    }

    // ---- 9. single statements

    #[inline(never)]
    unsafe fn marks(&mut self, l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let count = flatten_sparse(&self.m.kw[..l.words], l.list);
            let spans = t.spans.as_ptr();
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let c = at!(l.c, i);
                count!("mark", c);
                match c {
                    cls::RETURN | cls::THROW => {
                        // A line break ends `return`.
                        if unlikely((*spans.add(i + 1)).start - (*spans.add(i)).end > 1) && Self::newline(t, i + 1) {
                            if c == cls::THROW || matches!(at!(l.c, i + 1), cls::LC | cls::FN | cls::FNG | cls::CLASS | cls::ASYNC) {
                                return Err(Stop::Fallback(i as u32, "line break after return"));
                            }
                            if at!(l.c, i + 1) >= cls::ARROW || at!(l.c, i + 1) <= cls::LA {
                                Self::boundary(&{ l }, i + 1);
                            }
                        }
                    }
                    cls::COMMA => {
                        if at!(l.role, i) == cls::COMMA && Self::declared(&{ l }, i, at!(l.s, i)) {
                            // It separates declarators.
                            put!(l.role, i, DSEP);
                            if NORM[at!(l.role, i + 1) as usize] == REF {
                                put!(l.role, i + 1, BIND);
                                if at!(l.role, i + 2) == ASSIGN {
                                    put!(l.role, i + 2, INIT);
                                }
                            }
                        }
                    }
                    _ => Self::rare_mark(&{ l }, i, c),
                }
            }
            Ok(())
        }
    }
    #[inline(never)]
    unsafe fn rare_mark(l: &L, i: usize, c: u8) {
        unsafe {
            match c {
                cls::NEW => {
                    if at!(l.c, i + 1) == cls::DOT {
                        put!(l.role, i, META);
                    } else {
                        Self::callee(l, i + 1);
                    }
                }
                cls::DWHILE => {
                    let e = at!(l.link, i + 1) as usize + 1;
                    if at!(l.c, e) == cls::SEMI {
                        put!(l.role, e, SEMI);
                    }
                }
                cls::YIELD => {
                    let q = Self::find(*l, i + 1, at!(l.s, i), lev::COMMA);
                    put!(l.link, i, q as u32);
                }
                _ => {}
            }
        }
    }
    /// The callee of `new` is a member chain; the first call after it is `new`'s own.
    unsafe fn callee(l: &L, mut j: usize) -> usize {
        unsafe {
            let link = |j: usize| at!(l.link, j) as usize;
            match at!(l.c, j) {
                cls::NEW => j = Self::callee(l, j + 1),
                cls::FN | cls::FNG => {
                    // [*] [name] ( params ) { body }
                    while at!(l.role, j) != FNBODY {
                        j = if at!(l.c, j) <= cls::LA { link(j) + 1 } else { j + 1 };
                    }
                    j = link(j) + 1;
                }
                cls::CLASS => {
                    while at!(l.role, j) != CLASS_BODY {
                        j = if at!(l.c, j) <= cls::LA { link(j) + 1 } else { j + 1 };
                    }
                    j = link(j) + 1;
                }
                cls::LP..=cls::LA => j = link(j) + 1,
                _ => j += 1,
            }
            loop {
                match at!(l.c, j) {
                    cls::DOT => j += 2,
                    cls::TPL | cls::BANGP => j += 1,
                    cls::LB | cls::TH | cls::LA => j = link(j) + 1,
                    cls::LP => {
                        put!(l.role, j, NEWARGS);
                        return link(j) + 1;
                    }
                    _ => return j,
                }
            }
        }
    }
    /// Assignment patterns and module declarations go through the recursive descent routines.
    unsafe fn patches(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        if t.kinds[0] == k::Hashbang {
            out.role[0] = HASHBANG;
        }
        for &i in &self.patch {
            crate::rdtl::patch(t, out, i as usize).map_err(|e| Stop::Fallback(e as u32, "patch"))?;
        }
        Ok(())
    }
}

/// `FIRST[32 - n..]` has `n` full bytes and then zeros.
static FIRST: [u8; 64] = {
    let mut t = [0; 64];
    let mut i = 0;
    while i < 32 {
        t[i] = 0xFF;
        i += 1;
    }
    t
};

/// Bytes with the top bit set as full bytes.
#[inline(always)]
fn ends_mask(x: V) -> V {
    gt(zero(), x)
}

