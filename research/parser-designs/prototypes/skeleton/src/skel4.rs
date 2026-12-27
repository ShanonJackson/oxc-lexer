//! Skeleton parser: the same tree as `rd`, without descending.
//!
//! 1. `scan`: per-token byte lanes in SIMD, among them the bracket depth.
//! 2. `brackets`: closers find their opener in an array indexed by depth, which replaces the stack
//!    and with it every branch.
//! 3. `openers`: one table lookup per opener decides what the bracket is; its closer inherits
//!    the state the next token sees.
//! 4. `roles`: with frames known, every other token's role is a function of its neighbours.
//! 5. `ends`, `functions`, `statements`, `operators`: where right sides end, from the same array
//!    filled from the right, and for operators from a search in the depth lane.
use crate::kinds as k;
use crate::roles::*;
use crate::simd::*;
use crate::skel_tables::{cx, op, st};
use crate::skel2_tables::*;
use crate::tape::{Out, Tape};
pub use crate::skel::Stop;

/// Tokens before position 0 and after the last one that the lanes may be read at.
const FRONT: usize = 64;
const BACK: usize = 1024;
/// Words of 64 tokens that go through the passes together.
pub const WORDS: usize = 16;
/// Stand-ins for closers not seen yet: two tokens per depth, this far behind the last token.
const DUMMY: usize = 256;
/// Deeper files go to the fallback: depths are bytes.
const MAX_DEPTH: u8 = 120;

/// Bytes between two lanes of the arena: enough for the longest input, and not a multiple of 4096 so
/// that lanes do not compete for the same cache sets.
const STRIDE: usize = (1 << 23) + 64 * 53;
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
    closes: [u64; 96],
    ki: [u16; 96],
    la: [u16; 256],
    bound: [u8; 96],
    t: [u8; T_LEN],
}
fn tables() -> &'static Tables {
    static TABLES: std::sync::OnceLock<Box<Tables>> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| Box::new(Tables { open: OPEN, closes: CLOSES, ki: KI, la: LA, bound: BOUND, t: **T }))
}

pub struct Skel4 {
    arena: Arena,
    m_br: Vec<u64>,
    m_ev: Vec<u64>,
    m_fn: Vec<u64>,
    m_op: Vec<u64>,
    m_kw: Vec<u64>,
    list: Vec<u32>,
    patch: Vec<u32>,
    /// Work whose end lies beyond what is scanned: operators, statements, classes.
    late_op: Vec<u32>,
    late_kw: Vec<u32>,
    late_class: Vec<(u32, u32)>,
    tables: &'static Tables,
    carry: Box<Carry>,
    /// Words per block.
    pub block: usize,
    pub cap: usize,
}
/// What the passes hand from block to block.
#[repr(C, align(64))]
struct Carry {
    run: V,
    deepest: V,
    c_before: V,
    q_before: V,
    v_before: V,
    ctx_run: V,
    r_before: V,
    /// Opener of the open frame at each depth.
    open: [u32; 264],
    /// `open` as it was before the last block.
    saved: [u32; 136],
    ctxs: [u32; 264],
    fits: u64,
    /// Tokens scanned so far.
    frontier: usize,
    /// Tokens whose openers are resolved.
    done: usize,
}
impl Default for Skel4 {
    fn default() -> Self {
        Self {
            arena: Arena::default(),
            m_br: Vec::new(),
            m_ev: Vec::new(),
            m_fn: Vec::new(),
            m_op: Vec::new(),
            m_kw: Vec::new(),
            list: Vec::new(),
            patch: Vec::new(),
            late_op: Vec::new(),
            late_kw: Vec::new(),
            late_class: Vec::new(),
            tables: tables(),
            // SAFETY: plain data.
            carry: Box::new(unsafe { std::mem::zeroed() }),
            block: WORDS,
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
    n: usize,
    words: usize,
    /// Tokens with final roles and levels.
    frontier: usize,
}

macro_rules! at { ($p:expr, $i:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) } } }; }
macro_rules! put { ($p:expr, $i:expr, $v:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) = $v } } }; }

pub const PASSES: [&str; 7] = ["scan", "brackets", "openers", "roles", "operators", "marks", "patches"];

impl Skel4 {
    pub fn reserve(&mut self, n: usize) {
        if n <= self.cap && self.cap != 0 {
            return;
        }
        for v in [&mut self.m_br, &mut self.m_ev, &mut self.m_fn, &mut self.m_op, &mut self.m_kw] {
            v.clear();
            v.resize(n / 64 + 4, 0);
        }
        self.list.clear();
        self.list.resize(n + 144, 0);
        self.cap = n;
    }

    /// Depth of every token, `? :` and `case :` counted as brackets. Part of the tree.
    pub fn depth(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(S) }
    }
    /// Classes less `EOF`, zero where a missing semicolon ends a statement. Part of the tree.
    pub fn levels(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(LV) }
    }

    fn lanes(&mut self, t: &Tape, out: &mut Out) -> L {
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
                n: t.n,
                words: t.n / 64 + 1,
                frontier: 0,
            }
        }
    }

    /// `parse`, calling `mark` before the first and after every pass.
    #[inline(always)]
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        match self.run(t, out, self.block, mark) {
            Err(Stop::Fallback(_, "far")) => self.run(t, out, usize::MAX / 2, mark),
            r => r,
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_timed(t, out, &mut |_| ())
    }

    fn run(&mut self, t: &Tape, out: &mut Out, block: usize, _mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        if t.n > MAX_TOKENS {
            return Err(Stop::Fallback(0, "size"));
        }
        self.reserve(t.n);
        self.patch.clear();
        self.late_op.clear();
        self.late_kw.clear();
        self.late_class.clear();
        let l = self.lanes(t, out);
        unsafe {
            for lane in [l.c, l.val] {
                put!(lane.sub(1), 0, cls::SEMI);
                put!(lane.sub(2), 0, cls::SEMI);
            }
            let k = &mut *self.carry;
            k.run = zero();
            k.deepest = zero();
            k.c_before = b(cls::SEMI);
            k.q_before = b(props(cls::SEMI));
            k.v_before = b(cls::SEMI);
            k.ctx_run = b(cx::STMT);
            k.r_before = zero();
            k.open.fill((l.n + 32) as u32);
            k.ctxs.fill(0);
            k.ctxs[0] = (cx::STMT as u32) << 7;
            k.fits = !0;
            k.frontier = 0;
            k.done = 0;
            // An opener looks at its closer, an operator at the tokens to its right, so each stage stays
            // one block behind the one before it.
            let (mut a, mut b, mut c) = (0, 0, 0);
            let next = |x: usize| l.words.min(x.saturating_add(block));
            while c < l.words {
                while b < next(next(c)) {
                    while a < next(next(b)) {
                        self.scan(l, a, next(a))?;
                        self.brackets(l, a, next(a))?;
                        a = next(a);
                    }
                    self.openers(l, t, b, next(b))?;
                    self.roles(l, t, b, next(b))?;
                    b = next(b);
                }
                self.operators(l, c, next(c));
                self.marks(l, t, c, next(c))?;
                c = next(c);
            }
            if self.carry.fits & 1 == 0 {
                return Err(Stop::Fallback(0, "bracket kinds"));
            }
            self.late(l, t)?;
            self.patches(t, out)?;
            Ok(())
        }
    }

    /// Classes, states and depth of every token. Depth counts `? :` and `case :` as brackets.
    #[inline(never)]
    unsafe fn scan(&mut self, l: L, from: usize, to: usize) -> Result<(), Stop> {
        unsafe {
            let Carry { mut run, mut deepest, mut c_before, mut q_before, mut v_before, .. } = *self.carry;
            for w in from..to {
                let mut m_br = 0u64;
                let mut m_ev = 0u64;
                let mut m_fn = 0u64;
                for half in 0..2 {
                    let i = w * 64 + half * 32;
                    let x = ld(l.k.add(i));
                    let xb = ld(l.k.add(i).sub(1));
                    let xa = ld(l.k.add(i + 1));
                    let mut c = lut_kind(&KC, x);
                    // Keywords (top bit set) are names after a dot and as keys. `{default: 1}` may be a
                    // switch clause.
                    let dot = or(eq(xb, b(k::Dot)), eq(xb, b(k::OptionalChain)));
                    let lead = or(eq(xb, b(k::Comma)), andnot(eq(x, b(k::KwDefault)), eq(xb, b(k::LBrace))));
                    let name = or(dot, and(lead, eq(xa, b(k::Colon))));
                    c = sel(c, b(cls::ID), and(x, name));
                    c = sub(c, and(eq(c, b(cls::FN)), eq(xa, b(k::Star))));
                    let usual = or(eq(xa, b(k::Ident)), or(eq(xa, b(k::LBrace)), eq(xa, b(k::LBracket))));
                    let odd = mask(andnot(usual, eq(x, b(k::KwLet))));
                    if unlikely(odd != 0) {
                        c = Self::lets(&l, i, c, odd);
                    }

                    let (p, pp) = prev12(c, c_before);
                    c_before = c;
                    let q = rect(&COL, &ROW, c);
                    let qp = prev1(q, q_before);
                    q_before = q;

                    // States
                    let is_name = eq(and(c, b(0xFC)), b(cls::ID));
                    let mut v = sel(c, xor(and(qp, b(15)), b(prop::NAME_STATE)), is_name);
                    let after_operand = gt(and(qp, b(prop::ENDER)), zero());
                    v = sel(v, b(sx::VALUE), and(after_operand, eq(c, b(cls::INCDEC))));
                    let vp = prev1(v, v_before);
                    v_before = v;
                    let prefix = eq(and(qp, b(prop::ENDER | prop::INCDEC)), zero());
                    c = sel(c, b(cls::UNOP), and(prefix, eq(c, b(cls::ADD))));

                    // The colon of a key, a label or `default` closes nothing.
                    let colon = eq(c, b(cls::COLON));
                    let mut closing = andnot(gt(vp, b(prop::NAME_STATE)), colon);
                    let odd = mask(and(closing, or(eq(p, b(cls::RB)), eq(pp, b(cls::COLON)))));
                    if unlikely(odd != 0) {
                        closing = Self::colons(&l, i, closing, odd);
                    }
                    let delta = sub(lut_low(core::mem::transmute::<&[i8; 16], &[u8; 16]>(&DELTA), c), eq(c, b(cls::QUES)));
                    let delta = add(delta, closing);
                    let s = sum(delta, &mut run);
                    deepest = max(deepest, s);
                    // Colons of keys and labels end nothing.
                    let lv = or(sub(c, b(cls::EOF)), andnot(closing, colon));

                    sv(l.c.add(i), c);
                    sv(l.lv.add(i), lv);
                    sv(l.s.add(i), s);
                    sv(l.val.add(i), v);
                    sv(l.cc.add(i), zero());
                    sv(l.role.add(i), zero());
                    m_br |= (!mask(eq(delta, zero())) as u64) << (half * 32);
                    m_ev |= (mask(gt(and(q, b(prop::EVENT)), zero())) as u64) << (half * 32);
                    m_fn |= (mask(eq(or(c, b(1)), b(cls::FNG))) as u64) << (half * 32);
                }
                *self.m_br.get_unchecked_mut(w) = m_br;
                *self.m_ev.get_unchecked_mut(w) = m_ev;
                *self.m_fn.get_unchecked_mut(w) = m_fn;
            }
            if mask(gt(b(MAX_DEPTH), deepest)) != !0 {
                return Err(Stop::Fallback(0, "brackets"));
            }
            let k = &mut *self.carry;
            k.run = run;
            k.deepest = deepest;
            k.c_before = c_before;
            k.q_before = q_before;
            k.v_before = v_before;
            if to < l.words {
                k.frontier = to * 64;
                // The token behind the block may decide what a bracket at its end was.
                put!(l.c, to * 64, KC[at!(l.k, to * 64) as usize]);
                return Ok(());
            }
            k.frontier = l.n;
            if at!(l.s, l.n - 1) != 0 {
                return Err(Stop::Fallback(0, "brackets"));
            }
            // Reads past the end find depth 0, a boundary, and no token.
            for j in 0..96 {
                put!(l.s, l.n + j, 0);
                put!(l.lv, l.n + j, 0);
                put!(l.c, l.n + j, cls::EOF);
            }
            let keep = (1u64 << (l.n % 64)) - 1;
            for m in [&mut self.m_br, &mut self.m_ev, &mut self.m_fn] {
                m[l.words - 1] &= keep;
            }
            Ok(())
        }
    }

    /// `let` as a name.
    #[cold]
    #[inline(never)]
    unsafe fn lets(l: &L, i: usize, c: V, mut m: u32) -> V {
        unsafe {
            let mut v = [0u8; 32];
            sv(v.as_mut_ptr(), c);
            while m != 0 {
                let j = m.trailing_zeros() as usize;
                m &= m - 1;
                let a = at!(l.k, i + j + 1);
                if !(a == k::IdentEscaped || matches!(a, k::KwStatic | k::KwAsync | k::KwAwait | k::KwOf | k::KwFrom | k::KwAs | k::KwYield)) {
                    v[j] = cls::ID;
                }
            }
            ld(v.as_ptr())
        }
    }

    /// `[key]: value` against `a ? [b] : c`, `case a: label:` against `a ? b ? c : d : e`.
    /// Takes the colons that close nothing out of `closing`.
    #[cold]
    #[inline(never)]
    unsafe fn colons(l: &L, i: usize, closing: V, mut m: u32) -> V {
        unsafe {
            let mut keep = [0u8; 32];
            sv(keep.as_mut_ptr(), closing);
            let kind = |j: usize| at!(l.k, j);
            let is_open = |c: u8| matches!(c, k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked);
            let is_close = |c: u8| matches!(c, k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked);
            while m != 0 {
                let at = m.trailing_zeros() as usize;
                m &= m - 1;
                let colon = i + at;
                if kind(colon - 1) == k::RBracket {
                    let mut j = colon - 1;
                    let mut open = 0i32;
                    loop {
                        open += is_close(kind(j)) as i32 - is_open(kind(j)) as i32;
                        if open == 0 || j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if j > 0 && matches!(kind(j - 1), k::LBrace | k::Comma) {
                        keep[at] = 0;
                    }
                } else {
                    // Is the colon before the name one of a conditional?
                    let mut pending = 0;
                    let mut open = 0i32;
                    let mut conditional = false;
                    let mut j = colon - 2;
                    while j > 0 {
                        j -= 1;
                        let c = kind(j);
                        if is_close(c) {
                            open += 1;
                        } else if is_open(c) {
                            open -= 1;
                            if open < 0 {
                                break;
                            }
                        } else if open == 0 {
                            match c {
                                k::Colon => pending += 1,
                                k::Question if pending == 0 => {
                                    conditional = true;
                                    break;
                                }
                                k::Question => pending -= 1,
                                k::Semi | k::KwCase | k::KwDefault | k::Comma => break,
                                _ => {}
                            }
                        }
                    }
                    if !conditional {
                        keep[at] = 0;
                    }
                }
            }
            ld(keep.as_ptr())
        }
    }

    /// Links openers and closers. `open[d]` is the opener of the frame at depth `d`. Every event
    /// writes both a real and a stale link; a stale one is overwritten when its closer comes.
    #[inline(never)]
    unsafe fn brackets(&mut self, l: L, from: usize, to: usize) -> Result<(), Stop> {
        unsafe {
            let k = &mut *self.carry;
            let before = if from == 0 { 0 } else { *l.b.add(from * 64).add(S - 1) as usize };
            for j in 0..17 {
                sv(k.saved.as_mut_ptr().add(j * 8).cast(), ld(k.open.as_ptr().add(j * 8).cast()));
            }
            let count = flatten_at(&self.m_br[from..to], from, l.list);
            let open = k.open.as_mut_ptr();
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let outer = *l.b.add(i).add(S - 1) as usize;
                let o = at!(open, outer);
                put!(l.link, i, o);
                put!(l.link, o as usize, i as u32);
                // An opener's own depth; for a closer a slot nobody reads before it is set again.
                put!(open, outer + 1, i as u32);
            }
            // A function's state goes to its name, or to the token itself.
            let fns = flatten_sparse_at(&self.m_fn[from..to], from, l.list);
            for e in 0..fns {
                let i = at!(l.list, e) as usize;
                put!(l.link, i, (i + (at!(l.k, i + 1) != crate::kinds::LParen) as usize) as u32);
            }
            // Frames from earlier blocks that close in this one, innermost first.
            let dummy = l.n + DUMMY;
            for d in (1..=before).rev() {
                let o = k.saved[d] as usize;
                let q = at!(l.link, o) as usize;
                // Still open: the stand-in from the last block, or the last opener inside.
                if q >= l.n || !matches!(at!(l.c, q), cls::RP..=cls::COLON) {
                    break;
                }
                if o >= k.done {
                    continue;
                }
                let stand = dummy + 2 * d;
                if at!(l.c, q) != at!(l.c, stand) {
                    return Err(Stop::Fallback(q as u32, "bracket kinds"));
                }
                put!(l.val, q, at!(l.val, stand));
                put!(l.cc, q, at!(l.cc, stand));
                // The opener was resolved as if nothing special followed.
                if LA[KC[at!(l.k, q + 1) as usize] as usize] != 0 && !matches!(at!(l.role, o), CALL | INDEX | COND_Q | CASE | BLOCK | FNBODY | CLASS_BODY | SWITCH_BODY | HEAD | PARAMS) {
                    return Err(Stop::Fallback(q as u32, "far"));
                }
            }
            if to < l.words {
                for d in 1..=*l.b.add(to * 64).add(S - 1) as usize {
                    let o = k.open[d] as usize;
                    let stand = dummy + 2 * d;
                    put!(l.link, o, stand as u32);
                    put!(l.c, stand, CLOSER[at!(l.c, o) as usize & 31]);
                    put!(l.c, stand + 1, cls::EOF);
                }
            }
            Ok(())
        }
    }

    #[inline(never)]
    unsafe fn openers(&mut self, l: L, t: &Tape, from: usize, to: usize) -> Result<(), Stop> {
        unsafe {
            let count = flatten_at(&self.m_ev[from..to], from, l.list);
            let tb = self.tables;
            // Context of the frame at each depth, shifted to its place in the table index.
            let ctxs = self.carry.ctxs.as_mut_ptr();
            let mut fits = self.carry.fits;
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let here = l.b.add(i);
                let c = *here.add(C) as usize;
                // Keywords have no link yet; the mask keeps what is read for them inside the arena.
                let q = at!(l.link, i) as usize & (MAX_TOKENS - 1);
                let there = l.b.add(q);
                let d = *here.add(S - 1) as usize;
                let ctx = at!(ctxs, d);
                // The closer and what follows it.
                let tail = there.add(C).cast::<u16>().read_unaligned() as usize;
                let idx = *tb.ki.get_unchecked(c) as usize
                    + *tb.la.get_unchecked(tail >> 8) as usize
                    + ctx as usize
                    + *here.add(VAL - 1) as usize;
                let mut o = *tb.t.get_unchecked(idx);
                if unlikely(o.wrapping_sub(op::RARE) < 16) {
                    let copy = l;
                    if o == op::R_KW {
                        self.keyword(&copy, t, i, d, (ctx >> 7) as u8)?;
                        continue;
                    }
                    o = self.rare(&copy, t, i, q, o, (ctx >> 7) as u8)?;
                }
                fits &= *tb.closes.get_unchecked(c) >> (tail & 63);
                let row = *tb.open.get_unchecked(o as usize);
                put!(l.role, i, row as u8);
                *there.add(VAL) = (row >> 8) as u8;
                put!(ctxs, d + 1, row >> 16);
                // Differences, so that a running sum gives every token its context.
                let step = ((row >> 16).wrapping_sub(ctx) >> 7) as u8;
                *here.add(CC) = step;
                *there.add(CC) = step.wrapping_neg();
            }
            self.carry.fits = fits;
            self.carry.done = (to * 64).min(l.n);
            Ok(())
        }
    }

    #[inline(never)]
    fn newline(t: &Tape, i: usize) -> bool {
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

    /// Whether a member can start right of a token that leaves state `p`.
    fn member_start(ctx: u8, p: u8) -> bool {
        if ctx == cx::CLASS {
            matches!(p, st::OPEN | st::SEMI | st::STMT | st::MEMBER | st::STATIC | st::ASYNC | st::VALUE | st::N1 | st::N2 | st::KEYEND)
        } else {
            matches!(p, st::OPEN | st::COMMA | st::ASYNC) || (ctx == cx::OBJECT && matches!(p, st::N1 | st::N2))
        }
    }

    fn statement_start(ctx: u8, p: u8) -> bool {
        (ctx == cx::STMT || ctx == cx::SWITCH)
            && matches!(
                p,
                st::OPEN | st::SEMI | st::STMT | st::COLON | st::EXPORT | st::EXPDEF | st::VALUE | st::N1 | st::N2 | st::DWEND | st::ARROWEND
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
            put!(l.lv, i, cls::ID - cls::EOF);
            put!(l.val, i, prop::NAME_STATE ^ (props(*l.c.add(i).sub(1)) & 15));
        }
    }

    /// The opener table asked for a look around.
    #[inline(never)]
    unsafe fn rare(&mut self, l: &L, t: &Tape, i: usize, q: usize, o: u8, ctx: u8) -> Result<u8, Stop> {
        unsafe {
            let state = |j: usize| canon(*l.val.offset(j as isize));
            match o {
                op::R_CLASS => {
                    // `class A extends b.c(d) {`
                    let mut j = i - 1;
                    for _ in 0..64 {
                        let c = at!(l.c, j);
                        match c {
                            cls::CLASS => {
                                let decl = Self::statement_start(ctx, canon(*l.val.add(j).sub(1)));
                                put!(l.role, j, if decl { CLASS_DECL } else { CLASS_EXPR });
                                put!(l.link, j, q as u32 + 1);
                                if q >= l.n {
                                    self.late_class.push((j as u32, i as u32));
                                }
                                return Ok(if decl { op::CLASS_D } else { op::CLASS_E });
                            }
                            cls::EXTENDS => put!(l.link, j, i as u32),
                            cls::RP | cls::RB | cls::RC | cls::TT => j = at!(l.link, j) as usize,
                            cls::SEMI | cls::LP | cls::LB | cls::LC | cls::TH | cls::EOF => break,
                            _ => {}
                        }
                        if j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if Self::newline(t, i) && (ctx == cx::STMT || ctx == cx::SWITCH) {
                        Self::boundary(l, i);
                        return Ok(op::BLOCK);
                    }
                    Err(Stop::Fallback(i as u32, "brace after a value"))
                }
                op2::R_CASE => {
                    if ctx == cx::SWITCH && Self::newline(t, i) {
                        Self::boundary(l, i);
                        return Ok(op::CASE);
                    }
                    Err(Stop::Fallback(i as u32, "case"))
                }
                op::R_COMMA => {
                    // `var a, [b] = c` against `a, [b] = c`
                    let mut j = i - 1;
                    let array = at!(l.c, i) == cls::LB;
                    loop {
                        match at!(l.c, j) {
                            cls::VAR => return Ok(if array { op::ARRBIND } else { op::OBJBIND }),
                            cls::RP | cls::RB | cls::RC | cls::TT => j = at!(l.link, j) as usize,
                            cls::SEMI | cls::LP | cls::LB | cls::LC | cls::EOF | cls::ELSE | cls::DO | cls::RETURN | cls::IF => break,
                            _ => {}
                        }
                        if j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    self.patch.push(i as u32);
                    Ok(if array { op::ARRTGT } else { op::OBJTGT })
                }
                op::R_TGT_ARR => {
                    self.patch.push(i as u32);
                    Ok(op::ARRTGT)
                }
                op::R_TGT_OBJ => {
                    self.patch.push(i as u32);
                    Ok(op::OBJTGT)
                }
                op::R_NSTAR => {
                    // `*name(` in an object or class: a generator method or a product
                    if Self::member_start(ctx, state(i - 3)) {
                        put!(l.role, i - 2, METHOD_STAR);
                        put!(l.val, i - 2, sx::MSTAR);
                        return Ok(op::PARAMS_M);
                    }
                    Ok(op::CALL)
                }
                op::R_STAR => {
                    if Self::member_start(ctx, state(i - 2)) {
                        put!(l.role, i - 1, METHOD_STAR);
                        put!(l.val, i - 1, sx::MSTAR);
                        return Ok(op::COMPUTED);
                    }
                    Ok(op::ARRAY)
                }
                op::R_GETSET => {
                    // `get [key]() {`
                    let text = t.text(i - 1);
                    if text != "get" && text != "set" {
                        return Err(Stop::Fallback(i as u32, "bracket after a member name"));
                    }
                    put!(l.role, i - 1, if text == "get" { GET } else { SET });
                    Ok(op::COMPUTED)
                }
                op::R_KWNAME => {
                    // `delete(key) {` in a class or object
                    if at!(l.k, i - 1) >= 128 && Self::member_start(ctx, state(i - 2)) {
                        Self::as_name(l, i - 1);
                        put!(l.role, i - 1, KEY);
                        return Ok(op::PARAMS_M);
                    }
                    let la = (LA[at!(l.c, q + 1) as usize] >> 11) as u8;
                    let o = crate::skel_tables::open_role(0, la, cx::LIST, state(i - 1));
                    if o >= op::RARE { Err(Stop::Fallback(i as u32, "keyword before a parenthesis")) } else { Ok(o) }
                }
                op::R_FORHEAD => {
                    if q >= l.n {
                        return Err(Stop::Fallback(i as u32, "far"));
                    }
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
                                cls::ID | cls::DOT | cls::QDOT | cls::PRIV | cls::THIS | cls::SUPER => j += 1,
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
                        j = Self::find_class(l, j, inner, cls::SEMI);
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

    /// First token of class `c` in the frame at depth `d`, from `j` on, or the end of the file.
    unsafe fn find_class(l: &L, mut j: usize, d: u8, c: u8) -> usize {
        unsafe {
            while j < l.n {
                let m = mask(and(eq(b(d), ld(l.s.add(j).sub(1))), eq(b(c), ld(l.c.add(j)))));
                if m != 0 {
                    return j + m.trailing_zeros() as usize;
                }
                j += 32;
            }
            l.n
        }
    }

    /// Contextual and rare keywords, visited in token order between the openers.
    #[inline(never)]
    unsafe fn keyword(&mut self, l: &L, t: &Tape, i: usize, d: usize, ctx: u8) -> Result<(), Stop> {
        unsafe {
            let next = at!(l.c, i + 1);
            let raw_before = *l.val.add(i).sub(1);
            let before = canon(raw_before);
            const ENDS_NAME: [u8; 6] = [cls::LP, cls::EQ, cls::SEMI, cls::RC, cls::COMMA, cls::COLON];
            match at!(l.c, i) {
                cls::FNG => {
                    let decl = Self::statement_start(ctx, before);
                    let state = if decl { sx::FND } else { sx::FNE };
                    let named = at!(l.c, i + 2) != cls::LP;
                    put!(l.role, i, if decl { FN_DECL } else { FN_EXPR });
                    put!(l.role, i + 1, FN_STAR);
                    put!(l.val, i + 1, state);
                    if named {
                        put!(l.val, i + 2, state);
                    }
                    put!(l.link, i, (i + 1 + named as usize) as u32);
                }
                cls::DO => {
                    let w = if next == cls::LC { at!(l.link, i + 1) as usize + 1 } else { self.skip_statement(l, i + 1, 0) };
                    if w >= self.carry.frontier && self.carry.frontier < l.n {
                        return Err(Stop::Fallback(w as u32, "far"));
                    }
                    if at!(l.c, w) != cls::WHILE {
                        return Err(Stop::Fallback(w as u32, "do without while"));
                    }
                    put!(l.role, w, DO_WHILE);
                    put!(l.c, w, cls::DWHILE);
                }
                cls::ASYNC => {
                    let line = Self::newline(t, i + 1);
                    if next == cls::LP && at!(l.link, i + 1) as usize >= l.n {
                        return Err(Stop::Fallback(i as u32, "far"));
                    }
                    let member = matches!(ctx, cx::OBJECT | cx::CLASS) && Self::member_start(ctx, before);
                    if !line && (next == cls::FN || next == cls::FNG) {
                        put!(l.val, i, raw_before);
                    } else if !line && next == cls::ID && at!(l.c, i + 2) == cls::ARROW {
                        put!(l.val, i, sx::EXPR);
                    } else if !line && !member && next == cls::LP && at!(l.c, at!(l.link, i + 1) as usize + 1) == cls::ARROW {
                    } else if member && !line && !ENDS_NAME.contains(&next) {
                    } else {
                        Self::as_name(l, i);
                    }
                }
                cls::STATIC => {
                    if !(ctx == cx::CLASS && Self::member_start(ctx, before) && !ENDS_NAME.contains(&next)) {
                        Self::as_name(l, i);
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
                    _ => self.patch.push(i as u32),
                },
                cls::EXPORT => {
                    if matches!(next, cls::LC | cls::STAR) {
                        self.patch.push(i as u32);
                    }
                }
                cls::DEFAULT => {
                    if before == st::EXPORT {
                        put!(l.role, i, EXPORT_DEFAULT);
                    } else if next == cls::COLON && ctx == cx::SWITCH {
                        if before != st::OPEN && before != st::STMT {
                            if !Self::newline(t, i) {
                                return Err(Stop::Fallback(i as u32, "default"));
                            }
                            Self::boundary(l, i);
                        }
                        put!(l.role, i, DEFAULT_CASE);
                        put!(l.role, i + 1, CASE_COLON);
                        put!(l.val, i + 1, sx::STMT);
                    } else if next == cls::COLON {
                        Self::as_name(l, i);
                        put!(l.role, i, KEY);
                    } else if at!(l.k, i + 1) == k::KwAs || *l.k.add(i).sub(1) == k::KwAs {
                        // `export { default as a, b as default }`
                        Self::as_name(l, i);
                    } else {
                        return Err(Stop::Fallback(i as u32, "default"));
                    }
                }
                cls::AWAIT => {
                    if *l.c.add(i).sub(1) == cls::FOR {
                        put!(l.role, i, FOR_AWAIT);
                        put!(l.val, i, cls::FOR);
                        put!(l.c, i - 1, cls::FORAWAIT);
                    } else if !(t.module || Self::inside(l, i, d, cls::ASYNC)) {
                        return Err(Stop::Fallback(i as u32, "await as a name"));
                    }
                }
                cls::YIELD => {
                    if !Self::inside(l, i, d, cls::STAR) {
                        return Err(Stop::Fallback(i as u32, "yield as a name"));
                    }
                    if next == cls::STAR {
                        put!(l.role, i + 1, YIELD_STAR);
                        put!(l.val, i + 1, sx::EXPR);
                    }
                }
                _ => return Err(Stop::Fallback(i as u32, "keyword")),
            }
            Ok(())
        }
    }

    /// End of the statement at `j`, before any roles are known. Only for `do` without braces.
    unsafe fn skip_statement(&self, l: &L, mut j: usize, nested: usize) -> usize {
        unsafe {
            if nested > 50 || j >= self.carry.frontier {
                return l.n;
            }
            let link = |j: usize| at!(l.link, j) as usize;
            match at!(l.c, j) {
                cls::LC => link(j) + 1,
                cls::IF => {
                    let e = self.skip_statement(l, link(j + 1) + 1, nested + 1);
                    if at!(l.c, e) == cls::ELSE { self.skip_statement(l, e + 1, nested + 1) } else { e }
                }
                cls::FOR | cls::WHILE | cls::WITH => {
                    let open = j + 1 + (at!(l.c, j + 1) == cls::AWAIT) as usize;
                    self.skip_statement(l, link(open) + 1, nested + 1)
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
                    let w = self.skip_statement(l, j + 1, nested + 1);
                    let e = link(w + 1) + 1;
                    e + (at!(l.c, e) == cls::SEMI) as usize
                }
                _ => loop {
                    if j >= self.carry.frontier {
                        return l.n;
                    }
                    match at!(l.c, j) {
                        cls::SEMI => return j + 1,
                        cls::EOF | cls::RC | cls::WHILE => return j,
                        cls::LP..=cls::TH => j = link(j) + 1,
                        _ => j += 1,
                    }
                },
            }
        }
    }

    /// Whether the function around token `i` is async (`mark` = `ASYNC`) or a generator (`STAR`).
    unsafe fn inside(l: &L, i: usize, d: usize, mark: u8) -> bool {
        unsafe {
            let is_mark = |j: usize| at!(l.c, j) == mark;
            // An arrow without braces shares the frame.
            let arrow = |a: usize| -> bool {
                let head = if at!(l.c, a - 1) == cls::RP { at!(l.link, a - 1) as usize } else { a - 1 };
                head > 0 && is_mark(head - 1)
            };
            let mut j = i;
            let mut comma = false;
            let mut depth = d;
            while j > 0 {
                j -= 1;
                let c = at!(l.c, j);
                match c {
                    cls::RP | cls::RB | cls::RC | cls::TT => {
                        j = at!(l.link, j) as usize;
                        continue;
                    }
                    cls::ARROW if !comma => return arrow(j),
                    cls::SEMI | cls::COMMA => comma = true,
                    _ => {}
                }
                if (at!(l.s, j) as usize) != depth || *l.s.offset(j as isize - 1) as usize != depth - 1 {
                    continue;
                }
                // `j` opens the frame.
                depth -= 1;
                comma = false;
                let r = at!(l.role, j);
                if r == FNBODY {
                    if at!(l.c, j - 1) == cls::ARROW {
                        return arrow(j - 1);
                    }
                    let params = at!(l.link, j - 1) as usize;
                    // `async function* name(`, `async *[key](`, `static async name(`
                    let mut j = params - 1;
                    if at!(l.c, j) == cls::RB {
                        j = at!(l.link, j) as usize - 1;
                    } else if !matches!(at!(l.c, j), cls::STAR | cls::FN | cls::FNG) {
                        j -= 1;
                    }
                    for _ in 0..3 {
                        if is_mark(j) {
                            return true;
                        }
                        if !matches!(at!(l.c, j), cls::STAR | cls::FN | cls::FNG) || j == 0 {
                            return false;
                        }
                        j -= 1;
                    }
                    return false;
                }
                if matches!(r, PARAMS | ARROW_PARAMS | CLASS_BODY | STATIC_BLOCK) {
                    return false;
                }
                if depth == 0 {
                    return false;
                }
            }
            false
        }
    }

    /// Everything that is not a bracket, 32 tokens at a time.
    #[inline(never)]
    unsafe fn roles(&mut self, l: L, t: &Tape, from: usize, to: usize) -> Result<(), Stop> {
        unsafe {
            let mut run = self.carry.ctx_run;
            let mut r_before = self.carry.r_before;
            for w in from..to {
                let mut m_op = 0u64;
                let mut m_kw = 0u64;
                for half in 0..2 {
                    let i = w * 64 + half * 32;
                    let c = ld(l.c.add(i));
                    let cn = ld(l.c.add(i + 1));
                    let p = ld(l.val.add(i).sub(1));
                    // Context in front of the token: a closer sees the frame it closes.
                    let ctx = sum(ld(l.cc.add(i).sub(1)), &mut run);
                    let side = lut96(&SIDE, p);
                    let here = and(side, lut16(&FRAME, ctx));

                    // Names
                    let mut nr = sel(c, b(NAME), eq(or(p, b(1)), b(cls::QDOT)));
                    nr = sel(b(KEY), nr, eq(and(here, b(pos::KEYS)), zero()));
                    let unbound = eq(and(here, b(pos::BINDS)), zero());
                    nr = sel(b(BIND), nr, andnot(eq(cn, b(cls::ARROW)), unbound));
                    let short = eq(and(here, lut_low(&ALONE, cn)), b(pos::KEYP));
                    nr = sel(nr, sub(b(SHORT), eq(ctx, b(cx::OBJBIND))), short);
                    let mut r = sel(c, nr, eq(and(c, b(0xFC)), b(cls::ID)));

                    // Operators whose meaning depends on an operand to the left
                    let done = up::<1>(side);
                    r = sel(r, b(PREFIX), andnot(done, eq(c, b(cls::INCDEC))));
                    r = sel(r, b(TAGGED), and(done, eq(c, b(cls::TPL))));

                    // Separators, by frame
                    r = sel(r, lut16(&COMMA_ROLE, ctx), eq(c, b(cls::COMMA)));
                    r = sel(r, lut16(&SPREAD_ROLE, ctx), eq(c, b(cls::SPREAD)));
                    r = sel(r, lut16(&COLON_ROLE, ctx), eq(c, b(cls::COLON)));
                    r = sel(r, b(EMPTY), and(side, eq(c, b(cls::SEMI))));

                    // What the opener loop decided stands.
                    r = max(r, ld(l.role.add(i)));

                    // `=` behind a binding or key
                    let rp = prev1(r, r_before);
                    r_before = r;
                    let declared = or(and(gt(rp, b(BIND - 1)), gt(b(SHORT_BIND + 1), rp)), eq(or(p, b(1)), b(sx::KEYEND)));
                    r = sel(r, lut16(&INIT_ROLE, ctx), and(declared, eq(c, b(cls::EQ))));
                    sv(l.role.add(i), r);

                    // Two operands in a row: a statement ended without a semicolon, or a modifier.
                    let low = gt(b(cls::LBL), c);
                    let start = and(gt(c, b(cls::POW)), low);
                    let gap = mask(or(and(start, done), andnot(done, eq(c, b(cls::ADD)))));
                    if unlikely(gap != 0) {
                        self.gaps(&l, t, i, gap)?;
                    }

                    // Work for the scalar passes
                    let infix = andnot(eq(c, b(cls::QUES)), and(gt(c, b(cls::COMMA)), gt(b(cls::STATIC), c)));
                    let ops = or(infix, or(eq(r, b(PREFIX)), eq(r, b(COND_C))));
                    let kws = or(
                        and(gt(c, b(cls::DO)), gt(b(cls::BREAK), c)),
                        or(or(eq(c, b(cls::NEW)), eq(c, b(cls::DWHILE))), or(eq(c, b(cls::YIELD)), eq(r, b(LABEL_COLON)))),
                    );
                    m_op |= (mask(ops) as u64) << (half * 32);
                    m_kw |= (mask(kws) as u64) << (half * 32);
                }
                *self.m_op.get_unchecked_mut(w) = m_op;
                *self.m_kw.get_unchecked_mut(w) = m_kw;
            }
            self.carry.ctx_run = run;
            self.carry.r_before = r_before;
            if to < l.words {
                return Ok(());
            }
            let keep = (1u64 << (l.n % 64)) - 1;
            for m in [&mut self.m_op, &mut self.m_kw] {
                m[l.words - 1] &= keep;
            }
            for j in 0..32 {
                put!(l.role, l.n + j, NONE);
            }
            Ok(())
        }
    }

    /// Tokens that start something right after a finished operand.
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
                if c == cls::ADD {
                    // `} -1 !== a && b()`: the class was chosen before `}` was known to end a block
                    put!(l.c, j, cls::UNOP);
                    put!(l.lv, j, cls::UNOP - cls::EOF);
                    put!(l.role, j, UNARY);
                    continue;
                }
                if c == cls::TPL {
                    continue;
                }
                if prev == cls::INCDEC {
                    // `a ++ b`: postfix, or prefix on a new line, or prefix after a block
                    let before = canon(*l.val.offset(j as isize - 2));
                    let operand = SIDE[*l.val.offset(j as isize - 2) as usize] & pos::DONE != 0;
                    if !operand {
                        let _ = before;
                        continue;
                    }
                    if Self::newline(t, j - 1) {
                        put!(l.role, j - 1, PREFIX);
                        Self::boundary(l, j - 1);
                        continue;
                    }
                } else if prev == cls::ID && matches!(at!(l.role, j - 1), KEY | SHORT) {
                    // `get name`; a class field without a semicolon needs a newline
                    let text = t.text(j - 1);
                    if text == "get" || text == "set" {
                        put!(l.role, j - 1, if text == "get" { GET } else { SET });
                        continue;
                    }
                } else if matches!(prev, cls::BREAK | cls::CONTINUE) && c == cls::ID && !Self::newline(t, j) {
                    put!(l.role, j, LABEL);
                    continue;
                }
                if !Self::newline(t, j) {
                    // Left to the patches: `import a from "b"`
                    continue;
                }
                Self::boundary(l, j);
            }
            Ok(())
        }
    }

    /// First token from `j` in the frame at depth `d` whose class is at most `bound`.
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

    /// `find` beyond the first 32 tokens, stepping over brackets. Past the last token if the end is not
    /// scanned yet.
    #[cold]
    #[inline(never)]
    unsafe fn far(l: &L, mut j: usize, d: u8, bound: u8) -> usize {
        unsafe {
            let frontier = l.frontier;
            loop {
                if j + 32 > frontier && frontier < l.n {
                    return usize::MAX;
                }
                let same = eq(b(d), ld(l.s.add(j).sub(1)));
                let lv = ld(l.lv.add(j));
                let m = mask(and(eq(min(lv, b(bound)), lv), same));
                if m != 0 {
                    return j + m.trailing_zeros() as usize;
                }
                // Everything behind the last token of the frame is inside what that token opens.
                let last = j + 31 - mask(same).leading_zeros() as usize;
                let c = at!(l.c, last);
                j = if c <= cls::CASE || c == cls::QUES { at!(l.link, last) as usize + 1 } else { j + 32 };
            }
        }
    }

    /// Right sides of operators, assignments, arrows and conditionals: up to the next operator that
    /// binds no tighter.
    #[inline(never)]
    unsafe fn operators(&mut self, mut l: L, from: usize, to: usize) {
        unsafe {
            l.frontier = self.carry.done;
            let count = flatten_sparse_at(&self.m_op[from..to], from, l.list);
            let bound = self.tables.bound.as_ptr();
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let p = l.b.add(i);
                let q = Self::find(l, i + 1, *p.add(S), at!(bound, *p.add(C) as usize));
                put!(l.link, i, q as u32);
                if unlikely(q == usize::MAX) {
                    self.late_op.push(i as u32);
                }
            }
        }
    }

    /// What is left to do for single statements.
    #[inline(never)]
    unsafe fn marks(&mut self, mut l: L, t: &Tape, from: usize, to: usize) -> Result<(), Stop> {
        unsafe {
            l.frontier = self.carry.done;
            let count = flatten_sparse_at(&self.m_kw[from..to], from, l.list);
            self.mark_list(l, t, count)
        }
    }

    /// What had to wait for the end of the file.
    #[cold]
    #[inline(never)]
    unsafe fn late(&mut self, mut l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            l.frontier = l.n;
            for &(j, i) in &self.late_class {
                put!(l.link, j as usize, at!(l.link, i as usize) + 1);
            }
            let bound = self.tables.bound.as_ptr();
            for &i in &self.late_op {
                let i = i as usize;
                let q = Self::find(l, i + 1, at!(l.s, i), at!(bound, at!(l.c, i) as usize));
                put!(l.link, i, q as u32);
            }
            let late = std::mem::take(&mut self.late_kw);
            for (e, &i) in late.iter().enumerate() {
                put!(l.list, e, i);
            }
            let r = self.mark_list(l, t, late.len());
            self.late_kw = late;
            r
        }
    }

    #[inline(always)]
    unsafe fn mark_list(&mut self, l: L, t: &Tape, count: usize) -> Result<(), Stop> {
        unsafe {
            let spans = t.spans.as_ptr();
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let p = l.b.add(i);
                let c = *p.add(C);
                if unlikely(c.wrapping_sub(cls::VAR) > cls::THROW - cls::VAR) {
                    if !Self::rare_mark(&{ l }, i, c) {
                        self.late_kw.push(i as u32);
                    }
                    continue;
                }
                let d = *p.add(S);
                let q = Self::find(l, i + 1, d, cls::COMMA - cls::EOF);
                if unlikely(q == usize::MAX) {
                    self.late_kw.push(i as u32);
                    continue;
                }
                if unlikely((*spans.add(i + 1)).start - (*spans.add(i)).end > 1 && c != cls::VAR) && Self::newline(t, i + 1) {
                    // A line break ends `return`.
                    if c == cls::THROW || matches!(at!(l.c, i + 1), cls::LC | cls::FN | cls::FNG | cls::CLASS | cls::ASYNC) {
                        return Err(Stop::Fallback(i as u32, "line break after return"));
                    }
                }
                if unlikely(*l.b.add(q + C) == cls::COMMA) && c == cls::VAR {
                    if !Self::declarators(&{ l }, q, d) {
                        self.late_kw.push(i as u32);
                    }
                }
            }
            Ok(())
        }
    }

    /// The commas of a declaration separate declarators.
    #[inline(never)]
    unsafe fn declarators(l: &L, mut q: usize, d: u8) -> bool {
        unsafe {
            while at!(l.c, q) == cls::COMMA {
                if q + 3 > l.frontier && l.frontier < l.n {
                    return false;
                }
                put!(l.role, q, DSEP);
                if NORM[at!(l.role, q + 1) as usize] == REF {
                    put!(l.role, q + 1, BIND);
                    if at!(l.role, q + 2) == ASSIGN {
                        put!(l.role, q + 2, INIT);
                    }
                }
                q = Self::find(*l, q + 1, d, cls::COMMA - cls::EOF);
                if q == usize::MAX {
                    return false;
                }
            }
            true
        }
    }

    #[inline(never)]
    unsafe fn rare_mark(l: &L, i: usize, c: u8) -> bool {
        unsafe {
            match c {
                cls::NEW => {
                    if at!(l.c, i + 1) == cls::DOT {
                        put!(l.role, i, META);
                    } else {
                        return Self::callee(l, i + 1) != usize::MAX;
                    }
                }
                cls::DWHILE => {
                    let e = at!(l.link, i + 1) as usize + 1;
                    if e >= l.frontier && l.frontier < l.n {
                        return false;
                    }
                    if at!(l.c, e) == cls::SEMI {
                        put!(l.role, e, SEMI);
                    }
                }
                cls::YIELD => {
                    let q = Self::find(*l, i + 1, at!(l.s, i), cls::COMMA - cls::EOF);
                    if q == usize::MAX {
                        return false;
                    }
                    put!(l.link, i, q as u32);
                }
                cls::COLON => put!(l.role, i - 1, LABEL),
                _ => {}
            }
            true
        }
    }

    /// The callee of `new` is a member chain; the first call after it is `new`'s own.
    unsafe fn callee(l: &L, mut j: usize) -> usize {
        unsafe {
            let link = |j: usize| at!(l.link, j) as usize;
            let end = if l.frontier < l.n { l.frontier } else { usize::MAX };
            if j >= end {
                return usize::MAX;
            }
            match at!(l.c, j) {
                cls::NEW => j = Self::callee(l, j + 1),
                cls::FN | cls::FNG => {
                    // [*] [name] ( params ) { body }
                    while at!(l.c, j) != cls::LP {
                        j += 1;
                    }
                    if link(j) + 1 >= end {
                        return usize::MAX;
                    }
                    j = link(link(j) + 1) + 1;
                }
                cls::CLASS => {
                    while at!(l.role, j) != CLASS_BODY {
                        j = if at!(l.c, j) <= cls::TH { link(j) + 1 } else { j + 1 };
                        if j >= end {
                            return usize::MAX;
                        }
                    }
                    j = link(j) + 1;
                }
                cls::LP..=cls::TH => j = link(j) + 1,
                _ => j += 1,
            }
            loop {
                if j >= end {
                    return usize::MAX;
                }
                match at!(l.c, j) {
                    cls::DOT => j += 2,
                    cls::TPL => j += 1,
                    cls::LB | cls::TH => j = link(j) + 1,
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
        for &i in &self.patch {
            crate::rd::patch(t, out, i as usize).map_err(|e| Stop::Fallback(e as u32, "patch"))?;
        }
        Ok(())
    }
}

/// The class that closes an opener class, by its low five bits.
static CLOSER: [u8; 32] = {
    let mut t = [cls::ERR; 32];
    t[cls::LP as usize] = cls::RP;
    t[cls::LB as usize] = cls::RB;
    t[cls::LC as usize] = cls::RC;
    t[cls::TH as usize] = cls::TT;
    t[cls::CASE as usize] = cls::COLON;
    t[cls::QUES as usize] = cls::COLON;
    t
};
