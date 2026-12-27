//! Skeleton parser, seventh version: `skel6` with its loops reworked one at a time.
//!
//! Class numbers come from a search (`solver/`) that makes every set the parser asks for a rectangle
//! over (high nibble, low nibble), so eight sets cost two shuffles and an `and`:
//! - `scan` decides by eight pair rules at once what a token is next to its left neighbour. A rule that
//!   holds flips one bit of the class.
//! - `roles` adds instead of selecting: class + bits of the pair + code of the frame. The codes come from
//!   a second search and are unambiguous; `NORM6` turns the sum into the canonical role.
//! - one lane serves as class and as level.
use crate::gen6::*;
use crate::roles as canon;
use crate::simd::*;
use crate::skel_tables::{cx, op, st};
use crate::skel6_tables::*;
use crate::tape::{Out, Tape};
use crate::kinds as k;
pub use crate::skel::Stop;

const FRONT: usize = 64;
const BACK: usize = 160;
const MAX_DEPTH: u8 = 250;
const STRIDE: usize = (1 << 23) + 64 * 37;
const MAX_TOKENS: usize = 1 << 23;
const C: usize = FRONT;
const S: usize = STRIDE + FRONT;
const VAL: usize = 2 * STRIDE + FRONT;
const CC: usize = 3 * STRIDE + FRONT;
const LANES: usize = 4;
/// Bit masks over tokens behind the lanes.
const MASKS: usize = LANES * STRIDE + FRONT + BACK;
const MASK_STRIDE: usize = (MAX_TOKENS / 8) + 64 * 5;

struct Arena(*mut u8);
impl Arena {
    fn layout() -> std::alloc::Layout {
        std::alloc::Layout::from_size_align(ARENA, 4096).unwrap()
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

#[repr(C)]
struct Tables {
    open: [u64; 256],
    /// By class: the classes that may close it (bits 0 to 15), and its place in the opener table << 16.
    kinds: [u32; 128],
    la: [u16; 256],
    bound: [u8; 256],
    t: [u8; T_LEN],
}
fn tables() -> &'static Tables {
    static TABLES: std::sync::OnceLock<Box<Tables>> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| {
        let kinds = std::array::from_fn(|c| CLOSES6[c] as u16 as u32 | (KI6[c] as u32) << 16);
        // Bit 7 marks what needs a look around.
        let t = std::array::from_fn(|i| if T6[i].wrapping_sub(op::RARE) < 16 || T6[i] == op::ERR { T6[i] | 128 } else { T6[i] });
        Box::new(Tables { open: OPEN6, kinds, la: LA6, bound: BOUND6, t })
    })
}

/// Bit masks over tokens, one word per 64.
const OP: usize = 0;
const EV: usize = 1;
const VARS: usize = 2;
const MARK: usize = 3;
const COUNT: usize = 4;
/// Lowest depth in every 64 tokens.
const LOW: usize = MASKS + COUNT * MASK_STRIDE;
/// Of the frame at each depth: context, shifted to its place in the table index, and additive code << 16.
const CTXS: usize = LOW + MAX_TOKENS / 64 + 192;
/// Openers of a block, where they close, and which of them close more than 32 tokens away.
const EVENTS: usize = CTXS + 4 * 288;
const CLOSERS: usize = EVENTS + 4 * (MAX_BLOCK + 64);
const FARS: usize = CLOSERS + 4 * (MAX_BLOCK + 64);
const ARENA: usize = FARS + 4 * (MAX_BLOCK + 64);

pub struct Skel7 {
    arena: Arena,
    list: Vec<u32>,
    patch: Vec<u32>,
    /// The `while` of every `do`.
    late: Vec<u32>,
    /// Operators whose right side, and `new` whose callee, ends in a later block.
    ahead: Vec<u32>,
    /// Tokens per block for the passes behind the scan, a multiple of 64 and more than `LAG`.
    pub block: usize,
    fixed: Vec<u8>,
    tables: &'static Tables,
    pub cap: usize,
    /// Tokens visited one by one in this file, so that rare constructs cannot make it slow.
    steps: usize,
    /// Files that needed `normalize`.
    pub slow: usize,
    /// Simulation of a lexer that delivers classes instead of kinds: `classify` has filled the lane.
    pub given: bool,
}
impl Default for Skel7 {
    fn default() -> Self {
        Self {
            arena: Arena::default(),
            list: Vec::new(),
            patch: Vec::new(),
            late: Vec::new(),
            ahead: Vec::new(),
            block: 4096,
            fixed: Vec::new(),
            tables: tables(),
            cap: 0,
            steps: 0,
            slow: 0,
            given: false,
        }
    }
}

#[derive(Clone, Copy)]
struct L {
    b: *mut u8,
    k: *const u8,
    c: *mut u8,
    s: *mut u8,
    val: *mut u8,
    cc: *mut u8,
    role: *mut u8,
    link: *mut u32,
    list: *mut u32,
    /// Where the second half of the list starts.
    half: usize,
    n: usize,
    words: usize,
}

impl L {
    #[inline(always)]
    unsafe fn mask(&self, m: usize) -> &'static [u64] {
        // SAFETY: inside the arena; nothing writes masks after the scan.
        unsafe { std::slice::from_raw_parts(self.b.add(MASKS + m * MASK_STRIDE).cast(), self.words) }
    }
}

macro_rules! at { ($p:expr, $i:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) } } }; }
macro_rules! put { ($p:expr, $i:expr, $v:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) = $v } } }; }

pub const PASSES: [&str; 10] = ["scan", "flat", "openers", "roles", "flat", "operators", "vars", "marks", "rest", "patches"];

/// Most tokens the passes behind the scan take at a time.
const MAX_BLOCK: usize = 1 << 13;
/// Tokens the loops of the scan take at a time.
const BLOCK: usize = 1024;

/// Tokens by which a pass stays behind the one before it.
const LAG: usize = 64;

/// What the later passes carry from block to block.
struct Flow {
    fits: u32,
    /// Code of the frame, and pair code of the last token.
    run: V,
    before: V,
}

/// What `scan_pairs` carries from block to block: the pair rules' view of the last token.
#[derive(Clone, Copy)]
struct Pairs {
    p: V,
    h: V,
    odd: V,
}
#[derive(Clone, Copy)]
struct Depth {
    run: V,
    deepest: V,
    colons: u32,
    /// Steps of `labels`.
    steps: usize,
}

/// Stored role of a comma that no bracket explains.
const STATEMENT_COMMA: u8 = c6::COMMA;
const _: () = assert!(NORM6[STATEMENT_COMMA as usize] == canon::SEQ);

/// Classes that make a line break after `return` matter.
static AFTER_RETURN: [bool; 256] = {
    let mut t = [false; 256];
    let set = [c6::LC, c6::FN, c6::FND, c6::CLASS, c6::ASYNC];
    let mut i = 0;
    while i < set.len() {
        t[set[i] as usize] = true;
        i += 1;
    }
    t
};

/// How often things happen, with feature `count` only.
pub static COUNTS: [std::sync::atomic::AtomicU64; 1024] = [const { std::sync::atomic::AtomicU64::new(0) }; 1024];
#[inline(always)]
fn note(i: usize) {
    if cfg!(feature = "count") {
        COUNTS[i].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Time stamps, with feature `count` only.
#[inline(always)]
fn now() -> u64 {
    if cfg!(feature = "count") { unsafe { core::arch::x86_64::_rdtsc() } } else { 0 }
}
#[inline(always)]
fn spent(i: usize, from: u64) {
    if cfg!(feature = "count") {
        COUNTS[i].fetch_add(now() - from, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Whether an operand is finished behind a token that leaves state `p`.
fn done(p: u8) -> bool {
    L_COL[(p & 15) as usize] & L_ROW[(p >> 4) as usize] & set::DONE != 0
}
/// Whether a token of class `c` cannot follow a finished operand in the same statement.
fn starts(c: u8) -> bool {
    Q_COL[(c & 15) as usize] & Q_ROW[(c >> 4) as usize] & set::DONE != 0
}

/// Result of a search that needs tokens other passes have not finished.
const AHEAD: usize = u32::MAX as usize;
/// Result of `callee` for more than fifty `new` in a row.
const NESTED: usize = AHEAD - 1;

/// `.` and `?.` by their low half.
static DOTS: [u8; 16] = {
    let mut t = [0xFF; 16];
    t[k::Dot as usize & 15] = k::Dot;
    t[k::OptionalChain as usize & 15] = k::OptionalChain;
    t
};
const _: () = assert!(k::Dot < 128 && k::OptionalChain < 128 && k::KwBreak == 128 && k::KwYield + 1 == k::KwLet);

/// Reason to give up on the fast path and look at every kind again.
const ODD: &str = "odd tokens";

/// Unsigned `x < y`.
#[inline(always)]
fn lt_u(x: V, y: V) -> V {
    unsafe { gt(xor(y, b(0x80)), xor(x, b(0x80))) }
}
#[inline(always)]
fn high(x: V) -> V {
    unsafe { and(_mm256_srli_epi16::<4>(x), b(15)) }
}
/// Eight sets of classes at once.
#[inline(always)]
fn sets(cols: &[u8; 16], rows: &[u8; 16], x: V, hi: V) -> V {
    and(lut16(cols, x), lut16(rows, hi))
}
/// `KC6[x]` for rows 0, 2 to 5 and 8 to 10, else 0.
#[inline(always)]
fn classes(x: V) -> V {
    unsafe {
        let p = KC6.as_ptr();
        let (b4, b5, b6) = (up::<3>(x), up::<2>(x), up::<1>(x));
        macro_rules! r { ($i:expr, $x:expr) => { shuf(row(p.add($i * 16)), $x) }; }
        let a = sel(r!(2, x), r!(3, x), b4);
        let c = sel(r!(4, x), r!(5, x), b4);
        let low = sel(sel(r!(0, _mm256_adds_epu8(x, b(0x70))), a, b5), c, b6);
        let y = _mm256_adds_epu8(xor(x, b(0x80)), b(0x50));
        let high = sel(sel(r!(8, y), r!(9, y), b4), r!(10, y), b5);
        or(low, high)
    }
}

impl Skel7 {
    pub fn reserve(&mut self, n: usize) {
        if n <= self.cap && self.cap != 0 {
            return;
        }
        self.list.clear();
        self.list.resize(2 * n + 288, 0);
        self.cap = n;
    }

    /// Brings the lanes a parse of `n` tokens writes into the cache; for experiments. Without `all` only those
    /// that are no output.
    pub fn touch(&mut self, n: usize, out: &mut Out, all: bool) {
        unsafe {
            let mut sum = 0u32;
            let mut lines = |p: *const u8, bytes: usize| {
                for i in (0..bytes).step_by(64) {
                    sum = sum.wrapping_add(p.add(i).read_volatile() as u32);
                }
            };
            let b0 = self.arena.0;
            for m in 0..COUNT {
                lines(b0.add(MASKS + m * MASK_STRIDE), n / 8 + 8);
            }
            lines(b0.add(VAL), n);
            lines(b0.add(CC), n);
            if all {
                lines(b0.add(C), n);
                lines(b0.add(S), n);
                lines(out.role.as_ptr(), n);
                lines(out.link.as_ptr().cast(), 4 * n);
            }
            std::hint::black_box(sum);
        }
    }

    /// Fills the class lane; see `given`.
    pub fn classify(&mut self, t: &Tape, out: &mut Out) {
        self.reserve(t.n);
        let l = self.lanes(t, out);
        // SAFETY: the lanes have room for all tokens.
        unsafe { Self::scan_classes(l, 0, l.words * 64, [b(!0), zero()]) };
    }

    /// Steps of searches that have a budget, in the last file.
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// Operators that had to wait for the end of the last file; for experiments.
    pub fn waiting(&self) -> &[u32] {
        &self.ahead
    }
    pub fn depth(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(S) }
    }
    pub fn levels(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(C) }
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
                s: b.add(S),
                val: b.add(VAL),
                cc: b.add(CC),
                role: out.role.as_mut_ptr(),
                link: out.link.as_mut_ptr(),
                list: self.list.as_mut_ptr(),
                half: self.list.len() / 2,
                n: t.n,
                words: t.n / 64 + 1,
            }
        }
    }

    #[inline(always)]
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        if t.n.wrapping_sub(1) >= MAX_TOKENS {
            return if t.n == 0 { Ok(()) } else { Err(Stop::Fallback(0, "size")) };
        }
        self.reserve(t.n);
        let l = self.lanes(t, out);
        mark(0);
        let r = unsafe { self.passes::<false>(l, t, mark) };
        if r.is_err() {
            Self::clear(l);
        }
        match r {
            Err(Stop::Fallback(_, ODD)) => {}
            Err(e) => return Err(e),
            Ok(()) => {
                unsafe { self.patches(t, out)? };
                mark(10);
                return Ok(());
            }
        }
        unsafe {
            let l = self.normalize(t, l)?;
            self.passes::<true>(l, t, &mut |_| ()).inspect_err(|_| Self::clear(l))?;
            self.patches(t, out)
        }
    }

    /// The lane of frame codes is zero between parses: `roles` clears what it reads. After an error this does.
    #[cold]
    fn clear(l: L) {
        // SAFETY: the lane has room for this many tokens; the closers of an unfinished parse lie among them.
        unsafe { std::ptr::write_bytes(l.cc.sub(1), 0, l.n + 160) }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_timed(t, out, &mut |_| ())
    }

    #[inline(always)]
    unsafe fn passes<const SLOW: bool>(&mut self, l: L, t: &Tape, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        unsafe {
            self.steps = 0;
            self.patch.clear();
            self.late.clear();
            self.ahead.clear();
            self.scan::<SLOW>(l)?;
            mark(1);
            // The other passes take a block at a time, so that its lanes stay in the L1 cache. Each lags a little
            // behind the one before, as far as that one may still touch tokens to its left.
            let end = l.words * 64;
            let mut flow = Flow { fits: !0, run: zero(), before: zero() };
            *l.b.add(CTXS).cast::<u32>() = (cx::STMT as u32) << 7;
            let (mut o, mut r, mut p) = (0, 0, 0);
            while p < end {
                let lag = |to: usize| if to == end { end } else { to - LAG };
                let to = end.min(o + self.block);
                let count = Self::flat::<12>(l.mask(EV), o, to, l.b.add(EVENTS).cast());
                mark(2);
                self.openers(l, t, count, &mut flow)?;
                mark(3);
                o = to;
                let to = lag(o);
                self.roles(l, t, r, to, &mut flow)?;
                mark(4);
                r = to;
                let to = lag(r);
                let count = Self::flat::<12>(l.mask(OP), p, to, l.list);
                mark(5);
                self.operators(l, count, r);
                if self.steps > l.n + 1000 {
                    return Err(Stop::Fallback(p as u32, "too many steps"));
                }
                mark(6);
                let (commas, marks) = Self::sort_marks(l, p, to);
                self.declarations(l, commas);
                mark(7);
                self.marks(l, t, marks, o, r)?;
                mark(8);
                p = to;
            }
            if flow.fits & 1 == 0 {
                return Err(Stop::Fallback(0, "bracket kinds"));
            }
            self.rest(l)?;
            mark(9);
            Ok(())
        }
    }

    /// Positions of the bits of a mask among tokens `from..to`.
    #[inline(never)]
    unsafe fn flat<const N: usize>(mask: &[u64], from: usize, to: usize, list: *mut u32) -> usize {
        unsafe { flatten_batch_at::<N>(&mask[from / 64..to / 64], from / 64, list) }
    }

    /// Classes, states, first half of the roles and depth of every token. Depth counts `? :` and
    /// `case :` as brackets.
    ///
    /// Three short loops over blocks that stay in the L1 cache. In one loop an iteration would be a chain of
    /// some 55 cycles, and the scheduler has no room for enough of them at a time.
    #[inline(never)]
    unsafe fn scan<const SLOW: bool>(&mut self, l: L) -> Result<(), Stop> {
        unsafe {
            for lane in [l.c, l.val] {
                put!(lane.sub(1), 0, c6::SEMI);
                put!(lane.sub(2), 0, c6::SEMI);
            }
            let mut known = [b(!0), zero()];
            let mut pairs = Pairs { p: b(P_COL[(c6::SEMI & 15) as usize] & P_ROW[(c6::SEMI >> 4) as usize]), h: zero(), odd: zero() };
            let mut depth = Depth { run: zero(), deepest: zero(), colons: 0, steps: 0 };
            let end = l.words * 64;
            let mut i = 0;
            while i < end {
                let to = end.min(i + BLOCK);
                if SLOW || !self.given {
                    known = Self::scan_classes(l, i, to, known);
                }
                pairs = Self::scan_pairs::<SLOW>(l, i, to, pairs)?;
                depth = Self::scan_depth::<SLOW>(l, i, to, depth);
                i = to;
            }
            if depth.steps > l.n + 1000 {
                return Err(Stop::Fallback(0, ODD));
            }
            // `let` as a name: something behind it that is neither a name nor a pattern.
            if !SLOW && _mm256_testz_si256(pairs.odd, b(bit::F)) == 0 {
                return Err(Stop::Fallback(0, ODD));
            }
            if mask(eq(known[0], zero())) | mask(known[1]) != 0 {
                return Err(Stop::Fallback(0, if SLOW { "unknown token" } else { ODD }));
            }
            if mask(eq(max(b(MAX_DEPTH), depth.deepest), b(MAX_DEPTH))) != !0 || at!(l.s, l.n - 1) != 0 {
                return Err(Stop::Fallback(0, if SLOW { "brackets" } else { ODD }));
            }
            // Reads past the end find depth 0, a boundary, and no token.
            for j in 0..96 {
                put!(l.s, l.n + j, 0);
                put!(l.c, l.n + j, c6::EOF);
            }
            let keep = (1u64 << (l.n % 64)) - 1;
            for m in 0..COUNT {
                *l.b.add(MASKS + m * MASK_STRIDE).cast::<u64>().add(l.words - 1) &= keep;
            }
            Ok(())
        }
    }

    /// Kinds to classes. Looks out for kinds without a class, for keywords behind a dot, which the lexer only takes
    /// for names if nothing is between them, and for keywords that name a field: `delete = 1`.
    #[inline(always)]
    unsafe fn scan_classes(l: L, mut i: usize, to: usize, [mut known, mut dotted]: [V; 2]) -> [V; 2] {
        unsafe {
            while i < to {
                let x = ld(l.k.add(i));
                let c = classes(x);
                known = min(known, c);
                let left = ld(l.k.add(i).sub(1));
                dotted = or(dotted, and(x, eq(left, shuf(row(DOTS.as_ptr()), left))));
                // (Signed: the reserved words are the lowest numbers.)
                dotted = or(dotted, and(eq(x, b(k::Eq)), gt(b(k::KwLet), left)));
                sv(l.b.add(i).add(C), c);
                i += 32;
            }
            [known, dotted]
        }
    }

    /// What a token is next to its left neighbour.
    #[inline(always)]
    unsafe fn scan_pairs<const SLOW: bool>(l: L, mut i: usize, to: usize, st: Pairs) -> Result<Pairs, Stop> {
        unsafe {
            const FLIP_STATE: u8 = bit::A | bit::B | bit::C | bit::D | bit::E | bit::I;
            const FLIP_ROLE: u8 = bit::C | bit::E | bit::I;
            let Pairs { p: mut p_before, h: mut h_before, mut odd } = st;
            while i < to {
                let lanes = l.b.add(i);
                let masks = l.b.add(MASKS + i / 8);
                let mut c = ld(lanes.add(C));
                let mut hi = high(c);
                let mut p = sets(&P_COL, &P_ROW, c, hi);
                // Pair rules: what the left neighbour allows and the token itself is.
                let mut h = and(prev1(p, p_before), sets(&R_COL, &R_ROW, c, hi));
                let mut more = zero();
                if !SLOW && unlikely(_mm256_testz_si256(h, b(bit::R)) == 0) {
                    let mut hits = mask(up::<{ 7 - bit::R.trailing_zeros() as i32 }>(h));
                    more = Self::computed(l, i, &mut hits);
                    if unlikely(hits != 0) {
                        let (also, renamed);
                        (c, also, renamed) = Self::colons(&{ l }, i, c, hits)?;
                        more = or(more, also);
                        hi = high(c);
                        p = sets(&P_COL, &P_ROW, c, hi);
                        if renamed {
                            p_before = b(P_COL[(c6::ID & 15) as usize] & P_ROW[(c6::ID >> 4) as usize]);
                        }
                        h = and(prev1(p, p_before), sets(&R_COL, &R_ROW, c, hi));
                    }
                }
                p_before = p;
                odd = or(odd, h);
                // What depends on a rule that held for the left neighbour.
                let own = sets(&W_COL, &W_ROW, c, hi);
                let mut flips = or(or(h, more), and(prev1(h, h_before), own));
                h_before = h;
                if SLOW {
                    // `normalize` has decided about every colon.
                    flips = andnot(or(eq(c, b(c6::COLON)), eq(c, b(c6::KCOLON))), flips);
                }
                let v = xor(c, and(flips, b(FLIP_STATE)));
                let mut r = xor(c, and(flips, b(FLIP_ROLE)));
                if SLOW {
                    r = sel(r, b(c6::COLON), eq(c, b(c6::KCOLON)));
                }
                sv(lanes.add(C), v);
                sv(lanes.add(VAL), v);
                sv(l.role.add(i), r);
                // Operators lie between `?` and 64.
                let ops = or(gt(add(c, b(0x40)), b(0x40 + c6::QUES)), eq(v, b(c6::COLON)));
                macro_rules! store { ($m:expr, $v:expr) => { masks.add($m * MASK_STRIDE).cast::<u32>().write_unaligned($v) }; }
                store!(OP, mask(ops));
                // Brackets, `?`, `case`, and keywords that need a look around.
                store!(EV, mask(or(own, or(gt(c, b(OPEN_MIN - 1)), eq(c, b(c6::QUES))))));
                store!(MARK, mask(up::<MARK_UP>(own)));
                i += 32;
            }
            Ok(Pairs { p: p_before, h: h_before, odd })
        }
    }

    /// Depth behind every token.
    #[inline(always)]
    unsafe fn scan_depth<const SLOW: bool>(l: L, mut i: usize, to: usize, st: Depth) -> Depth {
        unsafe {
            let Depth { mut run, mut deepest, colons: mut colons_before, mut steps } = st;
            while i < to {
                let mut low = b(!0);
                for i in [i, i + 32] {
                    let lanes = l.b.add(i);
                    let masks = l.b.add(MASKS + i / 8);
                    let v = ld(lanes.add(C));
                    let openers = gt(v, b(OPEN_MIN - 1));
                    let delta = sub(lut_low(&DELTA6, v), openers);
                    let mut s = sum(delta, &mut run);
                    deepest = max(deepest, s);
                    sv(lanes.add(S), s);
                    let closers = mask(delta);
                    if !SLOW {
                        // `case a: label:` against `a ? b ? c : d : e`
                        let colons = *masks.add(OP * MASK_STRIDE).cast::<u32>() & closers;
                        let twice = colons & (colons << 2 | colons_before >> 30);
                        colons_before = colons;
                        if unlikely(twice != 0) {
                            let (labels, walked) = Self::labels(&{ l }, i, twice, steps);
                            steps = walked;
                            run = add(run, b(labels));
                            s = ld(lanes.add(S));
                        }
                    }
                    low = min(low, s);
                }
                let low = _mm_min_epu8(_mm256_castsi256_si128(low), _mm256_extracti128_si256::<1>(low));
                let low = _mm_minpos_epu16(_mm_min_epu8(low, _mm_srli_epi16::<8>(low)));
                *l.b.add(LOW + i / 64) = _mm_cvtsi128_si32(low) as u8;
                i += 64;
            }
            Depth { run, deepest, colons: colons_before, steps }
        }
    }

    /// Colons that follow a colon and one token: either both close, or the second is behind a label and closes
    /// nothing. Repairs the lanes of this block and returns how much deeper its end is.
    #[cold]
    #[inline(never)]
    unsafe fn labels(l: &L, i: usize, mut hits: u32, mut steps: usize) -> (u8, usize) {
        unsafe {
            let mut deeper = 0;
            // Past its budget the result does not matter; `normalize` will do it with a stack.
            while hits != 0 && steps <= l.n + 1000 {
                let at = hits.trailing_zeros() as usize;
                hits &= hits - 1;
                let kind = |j: usize| at!(l.k, j);
                // Is the colon before the name one of a conditional?
                let mut pending = 0;
                let mut open = 0i32;
                let mut conditional = false;
                let mut j = i + at - 2;
                // Behind a label there is none, and nothing to look for.
                while j > 0 && at!(l.c, i + at - 2) != c6::KCOLON {
                    j -= 1;
                    steps += 1;
                    match kind(j) {
                        k::RParen | k::RBracket | k::RBrace | k::TemplateTail => open += 1,
                        k::LParen | k::LBracket | k::LBrace | k::TemplateHead => {
                            open -= 1;
                            if open < 0 {
                                break;
                            }
                        }
                        _ if open != 0 => {}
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
                if !conditional {
                    put!(l.c, i + at, c6::KCOLON);
                    put!(l.val, i + at, c6::KCOLON);
                    for j in i + at..i + 32 {
                        put!(l.s, j, at!(l.s, j).wrapping_add(1));
                    }
                    deeper += 1;
                    for m in [OP] {
                        Self::unmark(l, m, i + at);
                    }
                }
            }
            (deeper, steps)
        }
    }

    unsafe fn unmark(l: &L, m: usize, i: usize) {
        unsafe { *l.b.add(MASKS + m * MASK_STRIDE + i / 8) &= !(1 << (i % 8)) }
    }

    /// Colons behind `]`: `{[key]: value` against `a ? [b] : c`. Takes those it can decide out of `hits` and
    /// returns the flips for the ones that close nothing.
    #[inline(always)]
    unsafe fn computed(l: L, i: usize, hits: &mut u32) -> V {
        unsafe {
            let mut keys = 0u32;
            let mut m = *hits;
            while m != 0 {
                let at = m.trailing_zeros() as usize;
                m &= m - 1;
                // The 32 tokens up to the one in front of the colon.
                let from = l.b.add(i + at).sub(32);
                let c = ld(from.add(C));
                let opens = eq(max(min(c, b(c6::LB)), b(c6::LP)), c);
                let closes = eq(max(min(c, b(c6::TT)), b(c6::RP)), c);
                // How many brackets are open between a token and the colon: zero at the one that fits.
                let x = sub(closes, opens);
                let x = add(x, _mm256_srli_si256::<1>(x));
                let x = add(x, _mm256_srli_si256::<2>(x));
                let x = add(x, _mm256_srli_si256::<4>(x));
                let x = add(x, _mm256_srli_si256::<8>(x));
                let x = add(x, shuf(_mm256_permute2x128_si256::<0x81>(x, x), zero()));
                let open = mask(eq(x, zero()));
                let decided = (open != 0) & (*from.add(C + 31) == c6::RB);
                let j = 31usize.wrapping_sub(open.leading_zeros() as usize) & 31;
                let left = *from.add(C).add(j).sub(1);
                let key = decided & ((left == c6::LC) | (left == c6::COMMA));
                *hits &= !((decided as u32) << at);
                keys |= (key as u32) << at;
            }
            // One byte per bit.
            let bits = _mm256_shuffle_epi8(_mm256_set1_epi32(keys as i32), _mm256_setr_epi8(
                0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3,
            ));
            let one = _mm256_set1_epi64x(0x8040_2010_0804_0201_u64 as i64);
            and(eq(and(bits, one), one), b(bit::A))
        }
    }

    /// Colons behind `]` and behind keywords. A keyword that is a key becomes a name. Returns the classes,
    /// the flips for colons that close nothing, and whether the last token of the group before became a name.
    #[cold]
    #[inline(never)]
    unsafe fn colons(l: &L, i: usize, c: V, mut hits: u32) -> Result<(V, V, bool), Stop> {
        unsafe {
            let mut class = [0u8; 32];
            let mut more = [0u8; 32];
            let mut renamed = false;
            sv(class.as_mut_ptr(), c);
            let kind = |j: usize| at!(l.k, j);
            while hits != 0 {
                let at = hits.trailing_zeros() as usize;
                hits &= hits - 1;
                let colon = i + at;
                if colon >= l.n || colon < 2 {
                    continue;
                }
                let before = kind(colon - 1);
                if before == k::RBracket {
                    // `{[key]: value` against `a ? [b] : c`
                    let mut j = colon - 1;
                    let mut open = 0i32;
                    loop {
                        let c = kind(j);
                        open += matches!(c, k::RParen | k::RBracket | k::RBrace | k::TemplateTail) as i32
                            - matches!(c, k::LParen | k::LBracket | k::LBrace | k::TemplateHead) as i32;
                        if open == 0 || j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if j > 0 && matches!(kind(j - 1), k::LBrace | k::Comma) {
                        more[at] = bit::A;
                    }
                } else if before >= 128 && matches!(kind(colon - 2), k::LBrace | k::Comma) {
                    if at > 0 {
                        class[at - 1] = c6::ID;
                    } else {
                        // The keyword is in the block before this one.
                        if before == k::KwCase {
                            return Err(Stop::Fallback(colon as u32, ODD));
                        }
                        Self::as_name(l, colon - 1);
                        for m in 0..COUNT {
                            Self::unmark(l, m, colon - 1);
                        }
                        more[at] = bit::A;
                        renamed = true;
                    }
                }
            }
            Ok((ld(class.as_ptr()), ld(more.as_ptr()), renamed))
        }
    }

    /// Rewrites the kinds so that the scan needs no exceptions: escaped names, keywords as names and,
    /// with a stack, every colon.
    #[cold]
    #[inline(never)]
    unsafe fn normalize(&mut self, t: &Tape, mut l: L) -> Result<L, Stop> {
        use k::*;
        self.slow += 1;
        let n = t.n;
        self.fixed.clear();
        self.fixed.extend_from_slice(&t.pad[..n + 192]);
        let f = &mut self.fixed[64..];
        let mut stack: Vec<u8> = Vec::new();
        for i in 0..n {
            let mut x = match f[i] {
                IdentEscaped | KwAccessor | KwUsing => Ident,
                PrivateIdentEscaped => PrivateIdent,
                StringCooked => String,
                Decimal | Float | Binary | Octal | Hex => Number,
                TemplateNoSubCooked => TemplateNoSub,
                TemplateHeadCooked => TemplateHead,
                TemplateMiddleCooked => TemplateMiddle,
                TemplateTailCooked => TemplateTail,
                x => x,
            };
            let before = if i > 0 { f[i - 1] } else { Semi };
            let next = f[i + 1];
            if x >= 128 && (matches!(before, Dot | OptionalChain) || matches!(before, LBrace | Comma) && next == Colon && x != KwDefault) {
                x = Ident;
            }
            if x == KwDefault && next == Colon && matches!(before, LBrace | Comma) && stack.last() != Some(&KwSwitch) {
                x = Ident;
            }
            if (KwBreak..KwLet).contains(&x) && next == Eq || x == KwClass && matches!(next, Semi | LParen | RBrace) {
                x = Ident;
            }
            if matches!(x, KwLet | KwVar | KwConst) && !matches!(next, Ident | LBrace | LBracket) {
                if matches!(next, IdentEscaped | KwLet | KwStatic | KwAsync | KwAwait | KwOf | KwFrom | KwAs | KwYield) {
                    f[i + 1] = if matches!(next, KwOf | KwFrom | KwAs) { next } else { Ident };
                } else {
                    x = Ident;
                }
            }
            match x {
                LParen | LBracket | TemplateHead | Question | KwCase => stack.push(x),
                // A brace behind `switch (...)` opens clauses.
                LBrace => {
                    let mut j = i;
                    let mut open = 0i32;
                    let mut clauses = false;
                    if i > 0 && f[i - 1] == RParen {
                        while j > 0 {
                            j -= 1;
                            open += matches!(f[j], RParen | RBracket | RBrace) as i32 - matches!(f[j], LParen | LBracket | LBrace) as i32;
                            if open == 0 {
                                clauses = j > 0 && f[j - 1] == KwSwitch;
                                break;
                            }
                        }
                    }
                    stack.push(if clauses { KwSwitch } else { LBrace });
                }
                RParen | RBracket | RBrace | TemplateTail => {
                    let open = stack.pop();
                    let fits = match x {
                        RParen => open == Some(LParen),
                        RBracket => open == Some(LBracket),
                        RBrace => matches!(open, Some(LBrace | KwSwitch)),
                        _ => open == Some(TemplateHead),
                    };
                    if !fits {
                        return Err(Stop::Fallback(i as u32, "bracket kinds"));
                    }
                }
                Colon => {
                    if matches!(stack.last(), Some(&(Question | KwCase))) {
                        stack.pop();
                    } else {
                        x = K_COLON;
                    }
                }
                _ => {}
            }
            // What the lookup does not know is an error for the parser, too.
            f[i] = if KNOWN[(x >> 4) as usize] != 0 { At } else { x };
        }
        if stack.is_empty() {
            l.k = f.as_ptr();
            Ok(l)
        } else {
            Err(Stop::Fallback(n as u32, "brackets"))
        }
    }

    /// The token that closes what `i` opens: the first one behind it whose depth is back to that in front of `i`.
    #[inline(always)]
    unsafe fn close(l: L, i: usize) -> usize {
        unsafe {
            let p = l.b.add(i);
            let outer = b(*p.add(S - 1));
            let m = mask(eq(outer, ld(p.add(S + 1))));
            if likely(m != 0) { i + 1 + m.trailing_zeros() as usize } else { Self::far_close(l.b, i) }
        }
    }

    /// `close` for all events of a block. The far ones go to a list first, so that near and far need no branch.
    #[inline(never)]
    unsafe fn closers(b0: *mut u8, count: usize) {
        unsafe {
            let (events, close, far) = (b0.add(EVENTS).cast::<u32>(), b0.add(CLOSERS).cast::<u32>(), b0.add(FARS).cast::<u32>());
            let mut fars = 0;
            for e in 0..count {
                let i = at!(events, e) as usize;
                let p = b0.add(i);
                let m = mask(eq(b(*p.add(S - 1)), ld(p.add(S + 1))));
                put!(close, e, i as u32 + 1 + m.trailing_zeros());
                put!(far, fars, e as u32);
                fars += (m == 0) as usize;
            }
            for f in 0..fars {
                note(621);
                let e = at!(far, f) as usize;
                put!(close, e, Self::beyond(b0, at!(events, e) as usize) as u32);
            }
        }
    }

    /// `close` beyond 32 tokens. The lowest depths of whole blocks lead to the right one.
    #[cold]
    #[inline(never)]
    unsafe fn far_close(lanes: *mut u8, i: usize) -> usize {
        unsafe { Self::beyond(lanes, i) }
    }
    #[inline(always)]
    unsafe fn beyond(lanes: *mut u8, i: usize) -> usize {
        unsafe {
            let outer = b(*lanes.add(i).add(S - 1));
            let near = mask(eq(outer, ld(lanes.add(i + 33).add(S))));
            let mut w = (i + 64) / 64;
            loop {
                let low = ld(lanes.add(LOW + w));
                let m = mask(eq(min(low, outer), low));
                w += m.trailing_zeros() as usize;
                if likely(m != 0) {
                    break;
                }
            }
            let block = lanes.add(w * 64).add(S);
            let m = mask(eq(outer, ld(block))) as u64 | (mask(eq(outer, ld(block.add(32)))) as u64) << 32;
            let far = w * 64 + m.trailing_zeros() as usize;
            if near != 0 { i + 33 + near.trailing_zeros() as usize } else { far }
        }
    }

    #[inline(never)]
    unsafe fn openers(&mut self, l: L, t: &Tape, count: usize, flow: &mut Flow) -> Result<(), Stop> {
        unsafe {
            let clock = now();
            Self::closers(l.b, count);
            spent(500, clock);
            let at = |e: usize| at!(l.b.add(EVENTS).cast::<u32>(), e) as usize;
            let mut e = 0;
            loop {
                let o;
                (e, o) = Self::resolve::<false>(l.b, l.link, l.role, self.tables, e, count, &mut flow.fits, 0);
                if e >= count {
                    return Ok(());
                }
                let i = at(e);
                let d = *l.s.add(i).sub(1) as usize;
                let ctx = (at!(l.b.add(CTXS).cast::<u32>(), d) as u16 >> 7) as u8;
                let clock = now();
                if o == op::R_KW {
                    self.keyword(&{ l }, t, i, d, ctx)?;
                    spent(256 + at!(l.c, i) as usize, clock);
                    e += 1;
                    continue;
                }
                let q = at!(l.b.add(CLOSERS).cast::<u32>(), e) as usize;
                let to = self.rare(&{ l }, t, i, q, o, ctx)?;
                spent(256 + 128 + o as usize, clock);
                (e, _) = Self::resolve::<true>(l.b, l.link, l.role, self.tables, e, e + 1, &mut flow.fits, to);
            }
        }
    }

    /// Openers from event `e` on, until one needs a look around: returns that one and why. With `KNOWN` it
    /// has been found out: `known`.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn resolve<const KNOWN: bool>(b0: *mut u8, link: *mut u32, role: *mut u8, tb: &Tables, mut e: usize, count: usize, fits: &mut u32, known: u8) -> (usize, u8) {
        unsafe {
            let mut fit = *fits;
            while e < count {
                let i = *b0.add(e * 4).add(EVENTS).cast::<u32>() as usize;
                // (For a keyword any token.)
                let q = *b0.add(e * 4).add(CLOSERS).cast::<u32>() as usize;
                let kind = *tb.kinds.get_unchecked(*b0.add(i).add(C) as usize);
                let d = *b0.add(i).add(S - 1) as usize;
                let ctx = *b0.add(d * 4).add(CTXS).cast::<u32>();
                let next = *b0.add(q).add(C + 1) as usize;
                // Only the low half counts.
                let idx = (kind >> 16)
                    .wrapping_add(ctx)
                    .wrapping_add(*tb.la.get_unchecked(next) as u32)
                    .wrapping_add(*b0.add(i).add(VAL - 1) as u32);
                let o = if KNOWN { known } else { *tb.t.get_unchecked(idx as u16 as usize) };
                if !KNOWN && unlikely(o >= 128) {
                    *fits = fit;
                    return (e, o & 127);
                }
                fit &= kind >> (*b0.add(q).add(C) & 31);
                let row = *tb.open.get_unchecked(o as usize);
                put!(link, i, q as u32);
                put!(link, q, i as u32);
                put!(role, i, row as u8);
                *b0.add(q).add(VAL) = (row >> 8) as u8;
                let inner = (row >> 16) as u32;
                *b0.add(d * 4).add(CTXS + 4).cast::<u32>() = inner;
                // Differences, so that a running sum gives every token the code of its frame.
                let step = ((inner >> 16) as u8).wrapping_sub((ctx >> 16) as u8);
                *b0.add(i).add(CC) = step;
                *b0.add(q).add(CC) = step.wrapping_neg();
                e += 1;
            }
            *fits = fit;
            (e, 0)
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
            matches!(p, st::OPEN | st::SEMI | st::STMT | st::MEMBER | st::STATIC | st::ASYNC | st::VALUE | st::N1 | st::N2 | st::KEYEND | st::ARROWEND)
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

    /// Abstract state behind token `j`, which may be -1 or -2.
    unsafe fn state(l: &L, j: isize) -> u8 {
        unsafe { canon6(*l.val.offset(j)) }
    }

    /// Class of a token to the left, where statement starts may be marked already.
    unsafe fn class(l: &L, i: usize) -> u8 {
        let c = at!(l.c, i);
        if c == 0 { at!(l.val, i) } else { c }
    }

    /// Makes token `i` end whatever is open to its left.
    unsafe fn boundary(l: &L, i: usize) {
        put!(l.c, i, 0);
    }

    /// For a token that starts a statement or member and whose role a handler writes, so that `roles` will not look at
    /// it: ends what is left of it if that lacks a semicolon.
    unsafe fn begin(l: &L, t: &Tape, i: usize) -> Result<(), Stop> {
        unsafe {
            if done(*l.val.add(i).sub(1)) {
                if !Self::newline(t, i) {
                    return Err(Stop::Fallback(i as u32, "start behind a value"));
                }
                Self::boundary(l, i);
            }
            Ok(())
        }
    }

    /// State behind a name whose left neighbour has class `left`.
    fn name_state(left: u8) -> u8 {
        let set = P_COL[(left & 15) as usize] & P_ROW[(left >> 4) as usize];
        match left {
            c6::MSTAR => c6::ID_B,
            c6::FN => c6::ID_D,
            c6::FND => c6::ID_DE,
            c6::KCOLON | c6::DCOLON | c6::ADD | c6::PRE => c6::ID,
            c6::ID_A | c6::ID_B | c6::ID_D | c6::ID_DE | c6::SN_A | c6::SN_B | c6::PRIV_A | c6::PRIV_B | c6::POST => c6::ID_A,
            _ => if set & bit::A != 0 { c6::ID_A } else { c6::ID },
        }
    }

    unsafe fn as_name(l: &L, i: usize) {
        unsafe {
            let v = Self::name_state(*l.c.add(i).sub(1));
            put!(l.c, i, v);
            put!(l.val, i, v);
            put!(l.role, i, c6::ID);
            Self::unmark(l, OP, i);
        }
    }

    /// Whether `function` token `f` with the state `before` in front of it declares, written to all that depends on it.
    unsafe fn function(l: &L, f: usize, decl: bool) {
        unsafe {
            let (class, name) = if decl { (c6::FND, c6::ID_DE) } else { (c6::FN, c6::ID_D) };
            put!(l.c, f, class);
            put!(l.val, f, class);
            put!(l.role, f, class);
            if base(at!(l.c, f + 1)) == c6::ID {
                put!(l.val, f + 1, name);
            }
        }
    }

    /// The opener table asked for a look around.
    #[inline(never)]
    unsafe fn rare(&mut self, l: &L, t: &Tape, i: usize, q: usize, o: u8, ctx: u8) -> Result<u8, Stop> {
        unsafe {
            note(o as usize);
            let at = i as isize;
            let closer = |c: u8| matches!(c, c6::RP | c6::RB | c6::RC | c6::TT);
            // These look at up to four tokens in front, which every program has there.
            if i < 4 && (o == op6::R_SWFN || i < 3 && matches!(o, op6::R_GEN | op::R_STAR | op::R_GETSET)) {
                return Err(Stop::Fallback(i as u32, "start of the file"));
            }
            match o {
                op::R_CLASS => {
                    // `class A extends b.c(d) {`
                    let mut j = i - 1;
                    // Classes in the heading.
                    let mut inner = 0;
                    for _ in 0..64 {
                        let c = Self::class(l, j);
                        match c {
                            c6::CLASS | c6::EXTENDS if inner > 0 => inner -= (c == c6::CLASS) as usize,
                            c6::CLASS => {
                                let decl = Self::statement_start(ctx, Self::state(l, j as isize - 1));
                                if decl {
                                    Self::begin(l, t, j)?;
                                }
                                put!(l.role, j, if decl { r6::CLASS_DECL } else { r6::CLASS_EXPR });
                                put!(l.link, j, q as u32 + 1);
                                return Ok(if decl { op::CLASS_D } else { op::CLASS_E });
                            }
                            c6::EXTENDS => put!(l.link, j, i as u32),
                            c if closer(c) => {
                                j = at!(l.link, j) as usize;
                                inner += (at!(l.role, j) == r6::CLASS_BODY) as usize;
                            }
                            c6::SEMI | c6::EOF => break,
                            c if c >= OPEN_MIN => break,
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
                op6::R_APART => {
                    if at!(l.val, i - 1) == c6::POST {
                        let done = done(*l.val.add(i).sub(2));
                        if !done || Self::newline(t, i - 1) {
                            // `++(a).b`
                            put!(l.role, i - 1, r6::PREFIX);
                            put!(l.val, i - 1, c6::SIGN);
                            if done {
                                Self::boundary(l, i - 1);
                            }
                            return self.again(l, t, i, q, ctx, c6::SIGN);
                        }
                    }
                    if !Self::newline(t, i) {
                        return Err(Stop::Fallback(i as u32, "bracket behind something finished"));
                    }
                    Self::boundary(l, i);
                    self.again(l, t, i, q, ctx, c6::SEMI)
                }
                op6::R_CASE => {
                    if ctx == cx::SWITCH && Self::newline(t, i) {
                        Self::boundary(l, i);
                        return Ok(op::CASE);
                    }
                    Err(Stop::Fallback(i as u32, "case"))
                }
                op6::R_SWFN => {
                    // `case 1: function f() {}` and `default: async function() {}`
                    let f = if at!(l.c, i - 1) == c6::FN { i - 1 } else { i - 2 };
                    let b = if at!(l.c, f - 1) == c6::ASYNC { f - 1 } else { f };
                    let left = at!(l.c, b - 1);
                    if base(left) == c6::COLON && at!(l.c, at!(l.link, b - 1) as usize) != c6::QUES {
                        Self::function(l, f, true);
                        return Ok(op::PARAMS_D);
                    }
                    Ok(op::PARAMS_E)
                }
                op6::R_GEN => {
                    let named = at!(l.c, i - 1) != c6::MSTAR;
                    let star = i - 1 - named as usize;
                    if base(at!(l.c, star - 1)) == c6::FN {
                        let f = star - 1;
                        let b = if f > 0 && at!(l.c, f - 1) == c6::ASYNC { f as isize - 1 } else { f as isize };
                        let decl = Self::statement_start(ctx, Self::state(l, b - 1));
                        put!(l.role, f, if decl { c6::FND } else { c6::FN });
                        put!(l.role, star, r6::FN_STAR);
                        put!(l.c, star, c6::KCOLON);
                        // No operator: the search for its right side would run to the end of the frame.
                        Self::unmark(l, OP, star);
                        if named {
                            put!(l.role, i - 1, r6::BIND);
                        }
                        return Ok(if decl { op::PARAMS_D } else { op::PARAMS_E });
                    }
                    if named && at!(l.role, star) != r6::YIELD_STAR && Self::member_start(ctx, Self::state(l, star as isize - 1)) {
                        Self::begin(l, t, star)?;
                        put!(l.role, star, r6::METHOD_STAR);
                        Self::unmark(l, OP, star);
                        put!(l.role, i - 1, r6::KEY);
                        return Ok(op::PARAMS_M);
                    }
                    if named { Ok(op::CALL) } else { Err(Stop::Fallback(i as u32, "star")) }
                }
                op::R_COMMA => {
                    // `var a, [b] = c` against `a, [b] = c`
                    let mut j = i - 1;
                    // Class of the token behind `j`; 0 if that opens a bracket the walk has stepped over.
                    let mut after = c6::COMMA;
                    let array = at!(l.c, i) == c6::LB;
                    loop {
                        // `if (a) {} b, [c] = d`, `var a\n b, [c] = d`
                        let state = at!(l.val, j);
                        if after != 0 && (state == c6::SEMI || done(state) && starts(after)) {
                            break;
                        }
                        after = Self::class(l, j);
                        self.steps += 1;
                        if self.steps > l.n + 1000 {
                            return Err(Stop::Fallback(i as u32, "too many steps"));
                        }
                        match Self::class(l, j) {
                            c6::VAR => return Ok(if array { op::ARRBIND } else { op::OBJBIND }),
                            c if closer(c) => {
                                j = at!(l.link, j) as usize;
                                after = 0;
                            }
                            c6::SEMI | c6::EOF | c6::ELSE | c6::DO | c6::RETURN | c6::IF => break,
                            c if c >= OPEN_MIN && c != c6::TH && c != c6::CASE => break,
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
                op::R_STAR => {
                    if Self::member_start(ctx, Self::state(l, at - 2)) {
                        Self::begin(l, t, i - 1)?;
                        put!(l.role, i - 1, r6::METHOD_STAR);
                        Self::unmark(l, OP, i - 1);
                        return Ok(op::COMPUTED);
                    }
                    Ok(op::ARRAY)
                }
                op::R_GETSET => {
                    // `get [key]() {`
                    let text = t.text(i - 1);
                    if text != "get" && text != "set" {
                        if ctx == cx::CLASS && Self::newline(t, i) {
                            Self::boundary(l, i);
                            return Ok(op::COMPUTED);
                        }
                        return Err(Stop::Fallback(i as u32, "bracket after a member name"));
                    }
                    Self::begin(l, t, i - 1)?;
                    put!(l.role, i - 1, if text == "get" { r6::GET } else { r6::SET });
                    Ok(op::COMPUTED)
                }
                op::R_KWNAME => {
                    if at!(l.val, i - 1) == c6::VAR {
                        return Err(Stop::Fallback(i as u32, ODD));
                    }
                    if i < 3 {
                        return Err(Stop::Fallback(i as u32, "start of the file"));
                    }
                    // `delete(key) {` in a class or object
                    let star = base(at!(l.c, i - 2)) == c6::STAR && Self::member_start(ctx, Self::state(l, at - 3));
                    if at!(l.k, i - 1) >= 128 && (star || Self::member_start(ctx, Self::state(l, at - 2))) {
                        let accessor = match t.text(i - 2) {
                            word @ ("get" | "set") => word,
                            _ => "",
                        };
                        let accessor = if star { "" } else { accessor };
                        if star {
                            Self::begin(l, t, i - 2)?;
                            put!(l.role, i - 2, r6::METHOD_STAR);
                            Self::unmark(l, OP, i - 2);
                        } else if !accessor.is_empty() {
                            Self::begin(l, t, i - 2)?;
                            put!(l.role, i - 2, if accessor == "get" { r6::GET } else { r6::SET });
                        }
                        Self::as_name(l, i - 1);
                        put!(l.role, i - 1, r6::KEY);
                        if !star && accessor.is_empty() {
                            Self::begin(l, t, i - 1)?;
                        }
                        return Ok(op::PARAMS_M);
                    }
                    let la = (LA6[at!(l.c, q + 1) as usize] >> 11) as u8;
                    let o = crate::skel_tables::open_role(0, la, cx::LIST, Self::state(l, at - 1));
                    if o >= op::RARE { Err(Stop::Fallback(i as u32, "keyword before a parenthesis")) } else { Ok(o) }
                }
                op::R_FORHEAD => {
                    let inner = at!(l.s, i);
                    // Two semicolons in the head settle it.
                    let p = l.b.add(i);
                    let semis = mask(and(eq(ld(p.add(C + 1)), b(c6::SEMI)), eq(ld(p.add(S)), b(inner))));
                    let semis = _bzhi_u32(semis, (q - i - 1).min(32) as u32);
                    let second = semis & semis.wrapping_sub(1);
                    if second != 0 {
                        put!(l.role, i + 1 + semis.trailing_zeros() as usize, r6::FOR_SEMI);
                        put!(l.role, i + 1 + second.trailing_zeros() as usize, r6::FOR_SEMI);
                        return Ok(op::FORHEAD);
                    }
                    let link = |j: usize| Self::close(*l, j);
                    let opener = |j: usize| matches!(at!(l.c, j), c6::LP | c6::LB | c6::LC);
                    let mut j = i + 1;
                    if at!(l.c, j) == c6::VAR {
                        j += 1;
                        j = if opener(j) { link(j) + 1 } else { j + 1 };
                    } else {
                        // `a.b[c] of`: stop at anything a target cannot contain
                        loop {
                            match base(at!(l.c, j)) {
                                c6::ID if j > i + 1 && at!(l.k, j) == k::KwOf && !matches!(at!(l.c, j - 1), c6::DOT | c6::QDOT) => break,
                                c6::ID | c6::DOT | c6::QDOT | c6::PRIV | c6::THIS | c6::SUPER => j += 1,
                                _ if opener(j) => j = link(j) + 1,
                                _ => break,
                            }
                        }
                    }
                    let of = at!(l.k, j) == k::KwOf && base(at!(l.c, j)) == c6::ID;
                    if of || at!(l.c, j) == c6::IN {
                        put!(l.role, j, if of { r6::FOR_OF } else { r6::FOR_IN });
                        // From here on a separator that ends whatever is left of it.
                        put!(l.val, j, c6::EQ);
                        put!(l.c, j, 0);
                        put!(l.link, j, q as u32);
                        // The scan took `of` for a name in front of the next token.
                        match at!(l.c, j + 1) {
                            c6::FND if of => Self::function(l, j + 1, false),
                            c6::ADD if of => {
                                for lane in [l.c, l.val, l.role] {
                                    put!(lane, j + 1, c6::SIGN);
                                }
                            }
                            _ => {}
                        }
                        if matches!(at!(l.c, i + 1), c6::LB | c6::LC) && link(i + 1) + 1 == j {
                            put!(l.val, i, c6::TGTHEAD);
                        }
                        return Ok(op::FORHEAD);
                    }
                    for _ in 0..2 {
                        j = Self::find_class(l, j, inner, c6::SEMI);
                        if j >= q {
                            return Err(Stop::Fallback(i as u32, "for head"));
                        }
                        put!(l.role, j, r6::FOR_SEMI);
                        j += 1;
                    }
                    Ok(op::FORHEAD)
                }
                _ => Err(Stop::Fallback(i as u32, "opener")),
            }
        }
    }

    /// What the opener table says if the token in front of `i` left the state `state`.
    unsafe fn again(&mut self, l: &L, t: &Tape, i: usize, q: usize, ctx: u8, state: u8) -> Result<u8, Stop> {
        let kind = (self.tables.kinds[unsafe { Self::class(l, i) } as usize] >> 16) as u16;
        let o = self.tables.t[(kind | self.tables.la[at!(l.c, q + 1) as usize] | (ctx as u16) << 7 | state as u16) as usize];
        if o < 128 { Ok(o) } else { unsafe { self.rare(l, t, i, q, o & 127, ctx) } }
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

    /// Writes the final roles of an import, or of an export with braces or a star. The other passes leave them alone.
    #[inline(never)]
    unsafe fn module_line(l: &L, t: &Tape, i: usize) -> Result<(), Stop> {
        // SAFETY: the lanes have room for all tokens.
        match unsafe { crate::rd6::patch_lanes(t, l.role, l.link, i) } {
            Ok(e) => {
                // `import "a" ⏎ (b)`: what ends the line cannot be called. (Braces say so by themselves.)
                if at!(l.c, e - 1) != c6::SEMI {
                    put!(l.val, e - 1, c6::ARROWEND);
                    if at!(l.c, e) == c6::ADD {
                        for lane in [l.c, l.val, l.role] {
                            put!(lane, e, c6::SIGN);
                        }
                    }
                }
                Ok(())
            }
            Err(at) => Err(Stop::Fallback(at as u32, "import or export")),
        }
    }

    /// Contextual and rare keywords, visited in token order between the openers.
    #[inline(never)]
    unsafe fn keyword(&mut self, l: &L, t: &Tape, i: usize, d: usize, ctx: u8) -> Result<(), Stop> {
        unsafe {
            note(128 + at!(l.c, i) as usize);
            // `export { async, default }`: the module line has given it its role.
            if at!(l.role, i) >= 128 {
                return Ok(());
            }
            let next = base(at!(l.c, i + 1));
            let before = Self::state(l, i as isize - 1);
            const ENDS_NAME: [u8; 6] = [c6::LP, c6::EQ, c6::SEMI, c6::RC, c6::COMMA, c6::COLON];
            if matches!(ctx, cx::OBJECT | cx::CLASS) && matches!(next, c6::LP | c6::EQ | c6::SEMI | c6::RC | c6::COMMA) && Self::member_start(ctx, before) {
                // `do() {}`
                Self::as_name(l, i);
                return Ok(());
            }
            match at!(l.c, i) {
                c6::DO => {
                    let w = if next == c6::LC { Self::close(*l, i + 1) + 1 } else { Self::skip_statement(l, i + 1, 0) };
                    if at!(l.c, w) != c6::WHILE || at!(l.c, w + 1) != c6::LP {
                        return Err(Stop::Fallback(w as u32, "do without while"));
                    }
                    self.late.push(w as u32);
                }
                c6::ASYNC => {
                    let line = Self::newline(t, i + 1);
                    let member = matches!(ctx, cx::OBJECT | cx::CLASS) && Self::member_start(ctx, before);
                    if !line && next == c6::FN {
                        Self::function(l, i + 1, Self::statement_start(ctx, before));
                    } else if !line && next == c6::ID && at!(l.c, i + 2) == c6::ARROW {
                        put!(l.val, i, c6::EQ);
                    } else if !line && !member && next == c6::LP && at!(l.c, Self::close(*l, i + 1) + 1) == c6::ARROW {
                    } else if member && !line && !ENDS_NAME.contains(&next) {
                    } else {
                        Self::as_name(l, i);
                    }
                }
                c6::STATIC => {
                    if !(ctx == cx::CLASS && Self::member_start(ctx, before) && !ENDS_NAME.contains(&next)) {
                        Self::as_name(l, i);
                    }
                }
                c6::IMPORT => match next {
                    c6::LP => {
                        Self::begin(l, t, i)?;
                        put!(l.role, i, r6::IMPORT_CALL);
                        put!(l.val, i, c6::VALUE);
                    }
                    c6::DOT => {
                        Self::begin(l, t, i)?;
                        put!(l.role, i, r6::META);
                        put!(l.val, i, c6::VALUE);
                    }
                    _ => {
                        Self::module_line(l, t, i)?;
                        // The braces of `import a, {` are no object.
                        if at!(l.c, i + 2) == c6::COMMA {
                            put!(l.val, i + 2, c6::IMPORT);
                        }
                    }
                },
                c6::EXPORT => {
                    if matches!(next, c6::LC | c6::STAR) {
                        Self::module_line(l, t, i)?;
                    }
                }
                c6::DEFAULT => {
                    if before == st::EXPORT {
                        put!(l.role, i, r6::EXPORT_DEFAULT);
                    } else if next == c6::COLON && ctx == cx::SWITCH {
                        if before != st::OPEN && before != st::STMT {
                            if !Self::newline(t, i) {
                                return Err(Stop::Fallback(i as u32, "default"));
                            }
                            Self::boundary(l, i);
                        }
                        put!(l.role, i, r6::DEFAULT_CASE);
                        put!(l.role, i + 1, r6::CASE_COLON);
                        put!(l.val, i + 1, c6::SEMI);
                    } else if next == c6::COLON {
                        Self::as_name(l, i);
                        put!(l.role, i, r6::KEY);
                        put!(l.c, i + 1, c6::KCOLON);
                        put!(l.val, i + 1, c6::KCOLON);
                        put!(l.role, i + 1, c6::COLON);
                    } else if ctx == cx::SPECS {
                        // `export { default as a, b as default, default }`: has its role already.
                    } else {
                        return Err(Stop::Fallback(i as u32, "default"));
                    }
                }
                c6::AWAIT => {
                    if *l.c.add(i).sub(1) == c6::FOR {
                        put!(l.role, i, r6::FOR_AWAIT);
                        put!(l.val, i, c6::FOR);
                    } else if !(t.module || self.inside(l, i, d, c6::ASYNC)) {
                        return Err(Stop::Fallback(i as u32, "await as a name"));
                    }
                }
                c6::YIELD => {
                    if !self.inside(l, i, d, c6::STAR) {
                        return Err(Stop::Fallback(i as u32, "yield as a name"));
                    }
                    if !matches!(next, c6::SEMI | c6::RP | c6::RB | c6::RC | c6::TT | c6::TM | c6::COMMA | c6::COLON | c6::EOF) && Self::newline(t, i + 1) {
                        return Err(Stop::Fallback(i as u32, "line break after yield"));
                    }
                    match next {
                        c6::STAR => {
                            put!(l.role, i + 1, r6::YIELD_STAR);
                            put!(l.val, i + 1, c6::EQ);
                        }
                        // The set that adds the code of the frame wants a finished operand on the left.
                        c6::COMMA if frame(ctx) != add::F0 && ctx != CASE_FRAME => put!(l.role, i + 1, r6::SEP),
                        c6::COLON if ctx == cx::COND => put!(l.role, i + 1, r6::COND_C),
                        c6::COLON => put!(l.role, i + 1, r6::CASE_COLON),
                        _ => {}
                    }
                }
                _ => return Err(Stop::Fallback(i as u32, "keyword")),
            }
            Ok(())
        }
    }

    /// End of the statement at `j`, before any roles are known. Only for `do` without braces.
    unsafe fn skip_statement(l: &L, mut j: usize, nested: usize) -> usize {
        unsafe {
            if nested > 50 || j >= l.n {
                return l.n;
            }
            // (What should be a bracket may be something else, and the search then ends anywhere.)
            let link = |j: usize| Self::close(*l, j.min(l.n)).min(l.n);
            match at!(l.c, j) {
                c6::LC => link(j) + 1,
                c6::IF => {
                    let e = Self::skip_statement(l, link(j + 1) + 1, nested + 1);
                    if at!(l.c, e) == c6::ELSE { Self::skip_statement(l, e + 1, nested + 1) } else { e }
                }
                c6::FOR | c6::WHILE | c6::WITH => {
                    let open = j + 1 + (at!(l.c, j + 1) == c6::AWAIT) as usize;
                    Self::skip_statement(l, link(open) + 1, nested + 1)
                }
                c6::SWITCH => link(link(j + 1) + 1) + 1,
                c6::TRY => {
                    let mut e = link(j + 1) + 1;
                    if at!(l.c, e) == c6::CATCH {
                        e = if at!(l.c, e + 1) == c6::LP { link(link(e + 1) + 1) + 1 } else { link(e + 1) + 1 };
                    }
                    if at!(l.c, e) == c6::FINALLY { link(e + 1) + 1 } else { e }
                }
                c6::DO => {
                    let w = Self::skip_statement(l, j + 1, nested + 1);
                    let e = link(w + 1) + 1;
                    e + (at!(l.c, e) == c6::SEMI) as usize
                }
                _ => loop {
                    if j >= l.n {
                        return l.n;
                    }
                    match at!(l.c, j) {
                        c6::SEMI => return j + 1,
                        c6::EOF | c6::RC | c6::WHILE => return j,
                        c if c >= OPEN_MIN && c != c6::CASE => j = link(j) + 1,
                        _ => j += 1,
                    }
                },
            }
        }
    }

    /// The token that opens the frame at depth `d` in which token `j` is.
    unsafe fn opener(l: &L, j: usize, d: u8) -> usize {
        unsafe {
            // It follows the last token that is less deep.
            let less = |p: *const u8| mask(lt_u(ld(p), b(d)));
            let block = l.b.add(S + j / 64 * 64);
            let mut w = j / 64;
            let mut m = (less(block) as u64 | (less(block.add(32)) as u64) << 32) & ((1u64 << (j % 64)) - 1);
            if m == 0 {
                loop {
                    if w == 0 {
                        return 0;
                    }
                    // The lowest depths of up to 32 blocks.
                    let from = w.saturating_sub(32);
                    let blocks = less(l.b.add(LOW + from)) as u64 & ((1u64 << (w - from)) - 1);
                    w = from;
                    if blocks != 0 {
                        w += 63 - blocks.leading_zeros() as usize;
                        break;
                    }
                }
                let block = l.b.add(S + w * 64);
                m = less(block) as u64 | (less(block.add(32)) as u64) << 32;
            }
            w * 64 + 64 - m.leading_zeros() as usize
        }
    }

    /// Whether the function around token `i` is async (`mark` = `ASYNC`) or a generator (`STAR`).
    unsafe fn inside(&mut self, l: &L, i: usize, d: usize, mark: u8) -> bool {
        unsafe {
            // The role of a generator's star is known by the time its body is read; its class is not kept.
            let star = |j: usize| base(Self::class(l, j)) == c6::STAR || at!(l.role, j) == r6::FN_STAR;
            let is_mark = |j: usize| if mark == c6::STAR { star(j) } else { Self::class(l, j) == mark };
            let head_part = |j: usize| star(j) || base(Self::class(l, j)) == c6::FN;
            // An arrow without braces shares the frame.
            let arrow = |a: usize| -> bool {
                if a == 0 {
                    return false;
                }
                let head = if at!(l.c, a - 1) == c6::RP { at!(l.link, a - 1) as usize } else { a - 1 };
                head > 0 && is_mark(head - 1)
            };
            let (mut j, mut depth) = (i, d as u8);
            loop {
                // To the left, up to the token that opens the frame. An arrow counts if nothing has ended in between.
                let mut after = Self::class(l, j);
                let start = loop {
                    if j == 0 {
                        return false;
                    }
                    j -= 1;
                    self.steps += 1;
                    let behind = at!(l.s, j);
                    if behind != depth {
                        // Inside of a conditional.
                        continue;
                    }
                    if *l.s.add(j).sub(1) < depth {
                        break j;
                    }
                    let c = Self::class(l, j);
                    let state = at!(l.val, j);
                    if state == c6::SEMI || matches!(c, c6::SEMI | c6::COMMA) || done(state) && starts(after) {
                        if depth == 0 {
                            return false;
                        }
                        break Self::opener(l, j, depth);
                    }
                    match c {
                        c6::ARROW => return arrow(j),
                        c6::RP | c6::RB | c6::RC | c6::TT => j = at!(l.link, j) as usize,
                        _ => {}
                    }
                    after = Self::class(l, j);
                };
                if self.steps > l.n + 1000 {
                    return false;
                }
                j = start;
                depth -= 1;
                let r = at!(l.role, j);
                if r == r6::FNBODY {
                    if Self::class(l, j - 1) == c6::ARROW {
                        return arrow(j - 1);
                    }
                    let params = at!(l.link, j - 1) as usize;
                    // `async function* name(`, `async *[key](`, `static async name(`
                    let Some(mut j) = params.checked_sub(1) else { return false };
                    if at!(l.c, j) == c6::RB {
                        j = at!(l.link, j) as usize;
                    }
                    if at!(l.c, j) == c6::LB || !head_part(j) {
                        if j == 0 {
                            return false;
                        }
                        j -= 1;
                    }
                    for _ in 0..3 {
                        if is_mark(j) {
                            return true;
                        }
                        if !head_part(j) || j == 0 {
                            return false;
                        }
                        j -= 1;
                    }
                    return false;
                }
                if matches!(r, r6::PARAMS | r6::ARROW_PARAMS | r6::CLASS_BODY | r6::STATIC_BLOCK) {
                    return false;
                }
            }
        }
    }

    /// Everything that is not a bracket, 32 tokens at a time: a sum of class, pair, frame and neighbours.
    #[inline(never)]
    unsafe fn roles(&mut self, l: L, t: &Tape, from: usize, to: usize, flow: &mut Flow) -> Result<(), Stop> {
        unsafe {
            let (mut run, mut before) = (flow.run, flow.before);
            for i in (from..to).step_by(32) {
                let class = ld(l.role.add(i));
                let next = ld(l.c.add(i + 1));
                let left = ld(l.val.add(i).sub(1));
                // Code of the frame in front of the token: a closer sees the frame it closes.
                let frame = sum(ld(l.cc.add(i).sub(1)), &mut run);
                sv(l.cc.add(i).sub(1), zero());
                let here = and(sets(&L_COL, &L_ROW, left, high(left)), sets(&Q_COL, &Q_ROW, class, high(class)));
                let ahead = and(lut_low(&NEXT6, next), or(here, b(!set::S)));
                let code = add(and(here, b(set::V | set::B | set::DOT | set::FRESH | set::DECL)), ahead);
                let apart = eq(and(here, b(set::CTX | set::DECL)), zero());
                let code = add(code, andnot(apart, frame));
                // `=` takes over what makes the name in front of it a binding or a key.
                let name = add(prev1(code, before), b(add::EQ));
                before = code;
                let r = add(add(class, code), and(name, eq(class, b(c6::EQ))));
                sv(l.role.add(i), r);
                // Commas that no bracket explains: of declarations, or operators.
                l.b.add(MASKS + VARS * MASK_STRIDE + i / 8).cast::<u32>().write_unaligned(mask(eq(r, b(STATEMENT_COMMA))));
                // Two operands in a row, or a label.
                let odd = or(and(here, b(set::DONE)), eq(r, b(c6::COLON)));
                if unlikely(_mm256_testz_si256(odd, odd) == 0) {
                    self.gaps(&l, t, i, !mask(eq(odd, zero())))?;
                }
            }
            (flow.run, flow.before) = (run, before);
            if to == l.words * 64 {
                for j in 0..32 {
                    put!(l.role, l.n + j, r6::NONE);
                }
                let keep = (1u64 << (l.n % 64)) - 1;
                *l.b.add(MASKS + VARS * MASK_STRIDE).cast::<u64>().add(l.words - 1) &= keep;
            }
            Ok(())
        }
    }

    /// Tokens that start something right after a finished operand, and colons of labels.
    #[inline(never)]
    unsafe fn gaps(&mut self, l: &L, t: &Tape, i: usize, mut m: u32) -> Result<(), Stop> {
        unsafe {
            while m != 0 {
                let j = i + m.trailing_zeros() as usize;
                m &= m - 1;
                if j >= l.n {
                    break;
                }
                let c = at!(l.role, j);
                note(610);
                note(if c == c6::COLON { 611 } else if c == c6::TPL { 612 } else if j > 0 && at!(l.role, j - 1) == c6::POST { 613 } else if j > 0 && matches!(NORM6[at!(l.role, j - 1) as usize], canon::KEY | canon::SHORT) { 614 } else { 700 + base(at!(l.c, j)) as usize });
                if c == c6::COLON {
                    if j == 0 {
                        return Err(Stop::Fallback(0, "colon"));
                    }
                    put!(l.role, j - 1, r6::LABEL);
                    if matches!(base(at!(l.c, j + 1)), c6::FN | c6::ASYNC) {
                        return Err(Stop::Fallback(j as u32, "labelled function"));
                    }
                    continue;
                }
                if c == c6::TPL {
                    if j > 0 && (at!(l.role, j - 1) == c6::POST || *l.val.add(j).sub(1) == c6::ARROWEND) && Self::newline(t, j) {
                        Self::boundary(l, j);
                    } else {
                        put!(l.role, j, r6::TAGGED);
                    }
                    continue;
                }
                if j == 0 {
                    continue;
                }
                let prev = at!(l.role, j - 1);
                if prev == c6::POST {
                    // `a ++ b`: postfix, or prefix on a new line, or prefix after a block
                    if !done(*l.val.offset(j as isize - 2)) {
                        put!(l.role, j - 1, r6::PREFIX);
                        continue;
                    }
                    if c == c6::SIGN {
                        put!(l.role, j, c6::ADD);
                        put!(l.c, j, c6::ADD);
                        continue;
                    }
                    if Self::newline(t, j - 1) {
                        put!(l.role, j - 1, r6::PREFIX);
                        Self::boundary(l, j - 1);
                        continue;
                    }
                } else if matches!(NORM6[prev as usize], canon::KEY | canon::SHORT) {
                    // `get name`; a class field without a semicolon needs a newline
                    let text = t.text(j - 1);
                    if text == "get" || text == "set" {
                        put!(l.role, j - 1, if text == "get" { r6::GET } else { r6::SET });
                        continue;
                    }
                } else if matches!(prev, c6::BREAK | c6::CONTINUE) && base(at!(l.c, j)) == c6::ID && !Self::newline(t, j) {
                    put!(l.role, j, r6::LABEL);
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

    /// First token from `j` in the frame at depth `d` whose level is at most `bound`, or `AHEAD` if that may lie
    /// beyond token `limit`.
    #[inline(always)]
    unsafe fn find(l: L, j: usize, d: u8, bound: u8, limit: usize, steps: &mut usize) -> usize {
        unsafe {
            // Depth in front of a token: the frame it belongs to.
            let p = l.b.add(j);
            let same = eq(b(d), ld(p.add(S - 1)));
            let lv = ld(p.add(C));
            let m = mask(and(eq(min(lv, b(bound)), lv), same));
            if likely(m != 0) { j + m.trailing_zeros() as usize } else { Self::far(l.b, l.link, j, d as usize | (bound as usize) << 8, limit, steps) }
        }
    }

    /// `find` beyond the first 32 tokens, stepping over brackets.
    #[cold]
    #[inline(never)]
    unsafe fn far(lanes: *const u8, link: *const u32, mut j: usize, what: usize, limit: usize, steps: &mut usize) -> usize {
        unsafe {
            let (d, bound) = (what as u8, (what >> 8) as u8);
            while j + 32 <= limit {
                *steps += 1;
                let same = eq(b(d), ld(lanes.add(j).add(S - 1)));
                let lv = ld(lanes.add(j).add(C));
                let m = mask(and(eq(min(lv, b(bound)), lv), same));
                if m != 0 {
                    return j + m.trailing_zeros() as usize;
                }
                // Everything behind the last token of the frame is inside what that token opens.
                let last = j + 31 - mask(same).leading_zeros() as usize;
                let next = if *lanes.add(last).add(S) > d { at!(link, last) as usize + 1 } else { j + 32 };
                debug_assert!(next > j, "{next} from {j}: token {last} of class {} at depth {d}, bound {bound}, limit {limit}", *lanes.add(last).add(C));
                j = next;
            }
            // What ends the search by the class the scan gave it still does later: classes only change to
            // names and to 0.
            if *lanes.add(j).add(S - 1) == d && *lanes.add(j).add(C) <= bound { j } else { AHEAD }
        }
    }

    /// Right sides of operators, assignments, arrows and conditionals: up to the next operator that
    /// binds no tighter.
    #[inline(never)]
    unsafe fn operators(&mut self, l: L, count: usize, limit: usize) {
        unsafe {
            let bound = &self.tables.bound;
            let (b0, list, role, link) = (l.b, l.list, l.role, l.link);
            let far = b0.add(FARS).cast::<u32>();
            let mut fars = 0;
            for e in 0..count {
                let i = at!(list, e) as usize;
                let r = at!(role, i) as usize;
                // Depth in front of a token: the frame it belongs to.
                let p = b0.add(i);
                let same = eq(b(*p.add(S)), ld(p.add(S)));
                let lv = ld(p.add(C + 1));
                let m = mask(and(eq(min(lv, b(*bound.get_unchecked(r))), lv), same));
                put!(link, i, i as u32 + 1 + m.trailing_zeros());
                put!(far, fars, i as u32);
                fars += (m == 0) as usize;
            }
            for f in 0..fars {
                note(620);
                let i = at!(far, f) as usize;
                let what = *b0.add(i).add(S) as usize | (*bound.get_unchecked(at!(role, i) as usize) as usize) << 8;
                let q = Self::far(b0, link, i + 1, what, limit, &mut self.steps);
                put!(link, i, q as u32);
                if q == AHEAD {
                    self.ahead.push(i as u32);
                }
            }
        }
    }

    /// What had to wait for the end of the file.
    #[inline(never)]
    unsafe fn rest(&mut self, l: L) -> Result<(), Stop> {
        unsafe {
            for &i in &self.ahead {
                let i = i as usize;
                let r = at!(l.role, i);
                if r == r6::NEW {
                    if Self::callee(&{ l }, i + 1, l.n) == NESTED {
                        return Err(Stop::Fallback(i as u32, "nested new"));
                    }
                } else {
                    let bound = if r == r6::PREFIX { c6::POW } else { self.tables.bound[r as usize] };
                    // The end of the file ends every search. (Its lanes are longer than this.)
                    put!(l.link, i, Self::find(l, i + 1, at!(l.s, i), bound, l.n + 64, &mut self.steps) as u32);
                    if self.steps > l.n + 1000 {
                        return Err(Stop::Fallback(i as u32, "too many steps"));
                    }
                }
            }
            for &w in &self.late {
                put!(l.role, w as usize, r6::DO_WHILE);
                // The semicolon behind `do ... while (...)` is no empty statement.
                let e = at!(l.link, w as usize + 1) as usize + 1;
                if at!(l.c, e) == c6::SEMI {
                    put!(l.role, e, r6::SEMI);
                }
            }
            Ok(())
        }
    }

    /// Commas at statement level and keywords that may need a look around, in two lists.
    #[inline(never)]
    unsafe fn sort_marks(l: L, from: usize, to: usize) -> (usize, usize) {
        unsafe {
            let (vars, marks) = (l.mask(VARS).as_ptr(), l.mask(MARK).as_ptr());
            let mut p = l.list;
            for w in from / 64..to / 64 {
                let mut m = at!(vars, w) | at!(marks, w);
                let base = (w * 64) as u32;
                let end = p.add(m.count_ones() as usize);
                let mut q = p;
                loop {
                    for j in 0..4 {
                        // Volatile keeps the four stores scalar.
                        q.add(j).write_volatile(base + m.trailing_zeros());
                        m &= m.wrapping_sub(1);
                    }
                    q = q.add(4);
                    if likely(q >= end) {
                        break;
                    }
                }
                p = end;
            }
            let count = p.offset_from(l.list) as usize;
            // Commas stay in the list, marks go to its second half.
            let other = l.list.add(l.half);
            let (mut commas, mut marks) = (0, 0);
            for e in 0..count {
                note(640);
                let i = at!(l.list, e);
                let r = at!(l.role, i as usize);
                // A line break ends `return`; that only matters before what can also start a statement of
                // another kind.
                let keep = (r != r6::RETURN) | at!(AFTER_RETURN.as_ptr(), at!(l.c, i as usize + 1) as usize);
                let comma = r == STATEMENT_COMMA;
                put!(l.list, commas, i);
                put!(other, marks, i);
                commas += comma as usize;
                marks += (keep & !comma) as usize;
            }
            (commas, marks)
        }
    }

    /// The commas of a declaration separate declarators.
    #[inline(never)]
    unsafe fn declarations(&mut self, l: L, count: usize) {
        unsafe {
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                note(601);
                // Declarations and comma operators mix, so nothing here branches on which it is.
                let declares = Self::declares(&{ l }, i);
                let (name, equals) = (at!(l.role, i + 1), at!(l.role, i + 2));
                let names = declares & (NORM6[name as usize] == canon::REF);
                let starts = names & (NORM6[equals as usize] == canon::ASSIGN);
                put!(l.role, i, std::hint::select_unpredictable(declares, r6::DSEP, STATEMENT_COMMA));
                put!(l.role, i + 1, std::hint::select_unpredictable(names, r6::BIND, name));
                put!(l.role, i + 2, std::hint::select_unpredictable(starts, r6::INIT, equals));
            }
        }
    }

    /// Whether comma `i` separates declarators: behind `var`, `let` or `const`, or behind another such comma.
    #[inline(always)]
    unsafe fn declares(l: &L, i: usize) -> bool {
        unsafe {
            let d = at!(l.s, i);
            let mut end = i;
            loop {
                // The 32 tokens in front of `end`; the front padding ends every search.
                let from = l.b.add(end).sub(32);
                let depth = ld(from.add(S - 1));
                let c = ld(from.add(C));
                let var = eq(ld(from.add(VAL)), b(c6::VAR));
                // A separator, the start of a statement, or the opener of the frame.
                let stop = or(eq(min(c, b(c6::COMMA)), c), var);
                let stop = mask(or(and(stop, eq(depth, b(d))), lt_u(depth, b(d))));
                if likely(stop != 0) {
                    // Without a statement in front the search ends in the padding; then the first token is
                    // neither `var` nor a separator.
                    let j = (end as isize - 1 - stop.leading_zeros() as isize).max(0) as usize;
                    return (*l.b.add(j).add(VAL) == c6::VAR) | (at!(l.role, j) == r6::DSEP);
                }
                note(600);
                // Skip the bracket the window starts in. (The colon of a conditional links forwards.)
                end -= 32;
                let back = mask(eq(ld(from.add(S)), b(d)));
                if *l.b.add(end).add(S - 1) != d && back != 0 {
                    let closer = end + back.trailing_zeros() as usize;
                    end = end.min(at!(l.link, closer) as usize);
                }
            }
        }
    }

    /// What is left to do for single statements.
    #[inline(never)]
    unsafe fn marks(&mut self, l: L, t: &Tape, count: usize, opened: usize, limit: usize) -> Result<(), Stop> {
        unsafe {
            for e in 0..count {
                let i = at!(l.list, l.half + e) as usize;
                let r = at!(l.role, i);
                note(if r == r6::NEW { 630 } else if r == r6::PREFIX { 631 } else if r == r6::RETURN { 632 } else if r == r6::THROW { 633 } else { 634 });
                if r == r6::NEW {
                    if at!(l.c, i + 1) == c6::DOT {
                        put!(l.role, i, r6::META);
                    } else {
                        match Self::callee(&{ l }, i + 1, opened) {
                            AHEAD => self.ahead.push(i as u32),
                            NESTED => return Err(Stop::Fallback(i as u32, "nested new")),
                            _ => {}
                        }
                    }
                } else if r == r6::RETURN || r == r6::THROW {
                    if Self::newline(t, i + 1) {
                        return Err(Stop::Fallback(i as u32, "line break after return"));
                    }
                } else if r == r6::PREFIX {
                    let q = Self::find(l, i + 1, at!(l.s, i), c6::POW, limit, &mut self.steps);
                    put!(l.link, i, q as u32);
                    if q == AHEAD {
                        self.ahead.push(i as u32);
                    }
                }
            }
            Ok(())
        }
    }

    /// The callee of `new` is a member chain; the first call after it is `new`'s own. Returns the end, or `AHEAD`
    /// if that needs openers from `limit` on.
    unsafe fn callee(l: &L, mut j: usize, limit: usize) -> usize {
        unsafe {
            let link = |j: usize| at!(l.link, j) as usize;
            macro_rules! guard { () => { if j >= limit { return AHEAD; } }; }
            guard!();
            // `new new a(b)(c)`: the first call belongs to the last `new`.
            let mut calls = 0;
            while at!(l.c, j) == c6::NEW && at!(l.c, j + 1) != c6::DOT {
                calls += 1;
                j += 1;
                guard!();
                if calls > 50 {
                    return NESTED;
                }
            }
            match base(at!(l.c, j)) {
                // `new.target`
                c6::NEW => j += 3,
                c6::FN => {
                    // [*] [name] ( params ) { body }
                    while at!(l.c, j) != c6::LP {
                        j += 1;
                        guard!();
                    }
                    j = link(j) + 1;
                    guard!();
                    if at!(l.c, j) < OPEN_MIN {
                        return j;
                    }
                    j = link(j) + 1;
                }
                c6::CLASS => {
                    while at!(l.role, j) != r6::CLASS_BODY {
                        j = if at!(l.c, j) >= OPEN_MIN { link(j) + 1 } else { j + 1 };
                        guard!();
                    }
                    j = link(j) + 1;
                }
                c if c >= OPEN_MIN => j = link(j) + 1,
                _ => j += 1,
            }
            loop {
                guard!();
                match at!(l.c, j) {
                    c6::DOT => j += 2,
                    c6::TPL => j += 1,
                    c6::LB | c6::TH => j = link(j) + 1,
                    c6::LP => {
                        put!(l.role, j, r6::NEWARGS);
                        j = link(j) + 1;
                        if calls == 0 {
                            return j;
                        }
                        calls -= 1;
                    }
                    _ => return j,
                }
            }
        }
    }

    /// Assignment patterns and module declarations go through the recursive descent routines.
    unsafe fn patches(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        for &i in &self.patch {
            crate::rd6::patch(t, out, i as usize).map_err(|e| Stop::Fallback(e as u32, "patch"))?;
        }
        Ok(())
    }
}
