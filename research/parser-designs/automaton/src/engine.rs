//! A parser without a parser: every token takes one step of a table, eight places of the file at a time.
//!
//! 1. `scan`: a class per token, refined by its neighbours and by line breaks so that one table step can decide its role,
//!    and the bracket depth, with `? :` and `case :` counted as brackets. SIMD.
//!
//! The rest goes through the file in chunks that stay in the near caches:
//!
//! 2. `run`: the automaton generated from `vpa/grammar.txt`. Its stack is an array indexed by depth, so opening, closing and
//!    everything else are the same few instructions. A step waits for the one before it; the time that costs is used by
//!    cutting the chunk into streams of equal length and stepping them in turn. `resolve` finds the state in front of each
//!    cut exactly, nothing is guessed.
//! 3. `split`: roles, keys, limits; tokens that need a line break in front of them get it checked.
//! 4. `ends`: where the right side of everything ends, from depth and level alone. SIMD.
//! 5. `far`: closers of long brackets.
//!
//! 6. `looks`: at the end, the tokens the grammar marked as needing more than a finite memory.
//!
//! Whatever is refused here is parsed again by recursive descent, which either knows better or has the error message.
use crate::auto::{MAX_DEPTH, Stop, accessor, breaks, typed};
use crate::kinds as k;
use crate::read::{Ast, behind, opener};
use crate::roles::*;
use crate::scan::Scan;
use crate::simd::*;
use crate::spans::{Far, K as WINDOW};
use crate::tape::{Out, Tape};
use crate::vpa::classes as c;
use crate::vpa::cut::{Fixed, VARIES};
use crate::vpa::r#gen::{ASI, CHECK, ERROR as NO_STEP, GRAMMAR, JOIN, SPECIAL, automaton};
use std::arch::asm;
use std::sync::OnceLock;

pub const STREAMS: usize = 8;
/// Tokens per stream in a full chunk: an odd number of cache lines, so that the streams spread over the sets of the first cache.
const EACH: usize = if cfg!(feature = "tiny") { 64 } else { 65 * 64 };
const STEP: usize = STREAMS * EACH;
/// `ends` and `far` stay this far behind, because they look ahead.
const LAG: usize = 64;
/// A cut may lie this many tokens away from where it would divide the chunk evenly.
const NEAR: usize = 32;
const ROOM: usize = STEP + 64 * 5;

// Everything the hot loops touch for a chunk lies at a fixed distance from one address.
/// Bytes of stack per stream: a state per depth.
const SLOT: usize = 448;
/// Two bytes per token of the chunk: raw role, and level | (14 - bound) << 4.
const R: usize = 4096 + 64;
/// The highest key that does not end what a token opens, plus one. The last `LAG` ones of the chunk before stand in front.
const L: usize = R + 2 * ROOM + 64 * 6;
const TABLE: usize = (L + ROOM + 64 * 3).next_multiple_of(4096);

/// A state is kept as the distance of its row in cache lines. A row is one line longer than it has entries: at a distance of
/// 1 KB a column would find its entries of all rows in 4 of the 64 sets of the first cache.
const ROW: usize = c::COLS / 8 + 1;
/// Two of the entries a row has to spare: a step that leads nowhere, and which of the `resets` its state has.
const STAY: usize = c::COLS;
const RESETS: usize = c::COLS + 1;
/// States that have a row. All others lead to the error state: they are the last ones in the order of use.
pub const ROWS: usize = (1 << 16) / ROW;
/// The states by use, most used first, as `bin/order` found them for a grammar with as many states.
const ORDER: &str = include_str!("vpa/order.txt");

const MAX_TOKENS: usize = 1 << 23;
/// Bytes between the lanes of the file, not a multiple of 4096 so that they do not compete for the same cache sets.
const STRIDE: usize = MAX_TOKENS + 64 * 37;
const FRONT: usize = 64;
const BACK: usize = 256;

/// What a class fixes the state to, wherever a frame can get to from some state.
#[repr(align(64))]
struct Reset {
    cols: [u8; 16],
    rows: [u8; 16],
    to: [u16; c::COLS],
}

struct Machine {
    /// By state and class: state of this frame, state of the frame a bracket opens, role and level.
    table: Vec<u64>,
    start: [u16; 2],
    /// Role and reasons of the raw roles from `SPECIAL` on.
    special: [(u8, u8); 128],
    resets: Vec<Reset>,
}

fn machine() -> &'static Machine {
    static M: OnceLock<Machine> = OnceLock::new();
    M.get_or_init(|| {
        let mut a = automaton(GRAMMAR);
        a.repeat();
        let n = a.steps.len();
        let mut order: Vec<usize> = ORDER.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        if order.first() != Some(&n) {
            order = vec![0];
        }
        order[0] = 0;
        let mut seen = vec![false; n];
        order.iter().for_each(|&s| seen[s] = true);
        order.extend((0..n).filter(|&s| !seen[s]));
        a = a.reorder(&order);
        let rows = n.min(ROWS);
        let row = |s: u16| if (s as usize) < rows { s * ROW as u16 } else { 0 };
        let mut special = [(ERROR, 0); 128];
        special[..a.special.len()].copy_from_slice(&a.special);
        let mut table = vec![0u64; rows * ROW * 8];
        for s in 0..rows {
            for x in 0..c::COLS {
                let e = a.steps[s][x];
                let (here, below) = if c::OPENERS.contains(&(x as u8)) { (e.cont, e.next) } else { (e.next, 0) };
                let role = match e.role {
                    NO_STEP => {
                        table[s * ROW * 8 + x] = (NO_STEP as u64) << 32;
                        continue;
                    }
                    r if r >= SPECIAL as u16 => special[(r - SPECIAL as u16) as usize].0,
                    r => r as u8,
                };
                // Without a row there is no way on. Openers fail at what they lead to.
                let level = c::level(x as u8, role) | (14 - c::bound(x as u8, role)) << 4;
                table[s * ROW * 8 + x] = row(here) as u64 | (row(below) as u64) << 16 | (e.role as u64) << 32 | (level as u64) << 40;
            }
        }
        // Behind an error nothing is a step.
        table[..c::COLS].fill((NO_STEP as u64) << 32);
        let fixed = Fixed::new(&a);
        let resets = fixed
            .tables
            .iter()
            .map(|t| {
                let mut r = Reset { cols: [0; 16], rows: [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0], to: [0; c::COLS] };
                for x in 0..c::COLS {
                    if t[x] < VARIES {
                        r.cols[x % 16] |= 1 << (x / 16);
                        r.to[x] = row(t[x]);
                    }
                }
                r
            })
            .collect();
        for s in 0..rows {
            table[s * ROW * 8 + STAY] = row(s as u16) as u64;
            table[s * ROW * 8 + RESETS] = fixed.of[s] as u64;
        }
        Machine { table, start: a.starts.map(row), special, resets }
    })
}

/// Asks for huge pages, which only Linux has to be asked for.
#[cfg(target_os = "linux")]
fn huge(p: *mut u8, size: usize) {
    unsafe extern "C" {
        fn madvise(addr: *mut u8, len: usize, advice: i32) -> i32;
    }
    // SAFETY: advice changes no contents.
    unsafe {
        madvise(p, size, 14);
    }
}
#[cfg(not(target_os = "linux"))]
fn huge(_: *mut u8, _: usize) {}

const HUGE: usize = 1 << 21;
/// Memory that is zero at first and lies on huge pages if the system has some.
struct Block(*mut u8, usize);
impl Block {
    fn new(size: usize) -> Self {
        let size = size.next_multiple_of(HUGE);
        let layout = std::alloc::Layout::from_size_align(size, HUGE).unwrap();
        // SAFETY: the layout is not empty.
        let p = unsafe { std::alloc::alloc_zeroed(layout) };
        assert!(!p.is_null());
        huge(p, size);
        Self(p, size)
    }
}
impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: allocated in `new` with the same layout.
        unsafe { std::alloc::dealloc(self.0, std::alloc::Layout::from_size_align(self.1, HUGE).unwrap()) }
    }
}

/// What goes from chunk to chunk.
struct State {
    /// Entries of the list of long brackets so far.
    far: u32,
    before: u64,
    carry: bool,
    /// Tokens for `looks`.
    later: usize,
    /// JavaScript: parameter lists minus the bodies behind them; the last roles.
    lack: i64,
    last: V,
}

pub struct Engine {
    /// Stacks, the windows of the chunk, the table.
    hot: Block,
    /// Class, depth behind, key and span of every token of the file.
    out: Block,
    m: &'static Machine,
    far: Far,
    list: Vec<u32>,
    later: Vec<u32>,
    /// Per 32 tokens of the chunk, `LAG` more in front: opening and closing brackets, the last tokens of two brackets at once,
    /// tokens without a span; and per 64 tokens those `split` has to look at.
    open: [u32; ROOM / 32],
    close: [u32; ROOM / 32],
    two: [u32; ROOM / 32],
    none: [u32; ROOM / 32],
    marks: [u64; ROOM / 64],
    /// By depth, the number of the last bracket there, see `long`.
    slots: [u32; 256],
    pub scan: Scan,
    pub why: Option<Stop>,
    /// 0 for the usual choice.
    pub streams: usize,
    /// For tests: cuts lie where they divide a chunk evenly, however short it is.
    pub exact: bool,
    /// Whether to look up the closers of long brackets ahead of time.
    pub far_too: bool,
    pub fell_back: bool,
}

macro_rules! at { ($p:expr, $i:expr) => { *$p.add($i) }; }

impl Default for Engine {
    fn default() -> Self {
        let m = machine();
        let hot = Block::new(TABLE + m.table.len() * 8);
        // SAFETY: the table fits behind the windows.
        unsafe { hot.0.add(TABLE).cast::<u64>().copy_from_nonoverlapping(m.table.as_ptr(), m.table.len()) };
        Self {
            hot,
            out: Block::new(FRONT + 4 * STRIDE + BACK),
            m,
            far: Far::default(),
            list: vec![0; ROOM + 64],
            later: Vec::new(),
            open: [0; ROOM / 32],
            close: [0; ROOM / 32],
            two: [0; ROOM / 32],
            none: [0; ROOM / 32],
            marks: [0; ROOM / 64],
            slots: [0; 256],
            scan: Scan::default(),
            why: None,
            streams: std::env::var("STREAMS").ok().and_then(|s| s.parse().ok()).map_or(0, |s: usize| s.min(STREAMS)),
            exact: false,
            far_too: true,
            fell_back: false,
        }
    }
}

pub const PASSES: [&str; 7] = ["scan", "cuts", "automaton", "split", "ends", "far", "looks"];

impl Engine {
    pub fn reserve(&mut self, n: usize) {
        if self.later.len() < n + 128 {
            self.later.resize(n + 128, 0);
        }
        self.far.reserve(n + 128);
    }
    fn class(&self) -> *mut u8 {
        // SAFETY: inside the block, as all below.
        unsafe { self.out.0.add(FRONT) }
    }
    fn depth(&self) -> *mut u8 {
        unsafe { self.out.0.add(FRONT + STRIDE) }
    }
    fn key(&self) -> *mut u8 {
        unsafe { self.out.0.add(FRONT + 2 * STRIDE) }
    }
    fn span(&self) -> *mut u8 {
        unsafe { self.out.0.add(FRONT + 3 * STRIDE) }
    }
    /// The tree of the last file that was accepted.
    pub fn ast<'a>(&'a self, t: &'a Tape<'a>, role: *const u8) -> Ast<'a> {
        Ast { t, role, depth: self.depth(), key: self.key(), span: self.span(), far: if self.far_too { Some(&self.far) } else { None } }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_timed(t, out, &mut |_| {})
    }
    #[inline(always)]
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        if t.ts { self.go::<true>(t, out, mark) } else { self.go::<false>(t, out, mark) }
    }
    fn go<const TS: bool>(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        assert!(t.kinds.len() >= t.n + 8 && t.spans.len() >= t.n + 8 && out.role.len() >= t.n + 64);
        if t.n >= MAX_TOKENS {
            return Err(Stop(0, "too many tokens"));
        }
        self.reserve(t.n);
        // SAFETY: the lanes have room for `MAX_TOKENS` tokens and `BACK` more, the lists for a position per token, the
        // windows for a chunk.
        unsafe {
            mark(0);
            self.scan.run(t, self.class(), self.depth())?;
            mark(1);
            let hot = self.hot.0;
            *hot.cast::<u16>() = self.m.start[!t.module as usize];
            let mut s = self.begin();
            let all = t.n + 1;
            let mut base = 0;
            loop {
                let to = all.min(base + STEP);
                self.run(base, to - base, to == all, mark);
                if to == all {
                    // Behind the end the window still has something older.
                    for j in 0..5 {
                        sv(hot.add(R + 2 * (to - base) + 32 * j), zero());
                    }
                }
                self.split::<TS>(t, out, base, to, &mut s)?;
                mark(4);
                self.links::<TS>(base, to, to == all, &mut s, mark);
                if to == all {
                    break;
                }
                base = to;
            }
            if !TS && s.lack != 0 {
                return Err(Stop(0, "a function without a body"));
            }
            let role = out.role.as_mut_ptr();
            for i in std::iter::once(0).chain(t.eofs.iter().map(|&e| e as usize + 1)) {
                if t.kinds[i] == k::Hashbang {
                    *role.add(i) = HASHBANG;
                }
            }
            // Before the looks, which read patterns again and may then see an operator where the automaton saw type arguments.
            crate::looks::alone(&self.scan.words, &self.ast(t, role))?;
            if s.later != 0 {
                let mut later = std::mem::take(&mut self.later);
                let r = crate::looks::looks(&self.ast(t, role), self.class(), out, &mut later[..s.later]);
                self.later = later;
                r?;
            }
            mark(7);
        }
        Ok(())
    }

    fn begin(&mut self) -> State {
        self.slots = [self.far.to.len() as u32 - 1; 256];
        State { far: 0, before: 0, carry: false, later: 0, lack: 0, last: zero() }
    }

    /// `ends` and `long` for the tokens `base..to`, except for the last ones, which wait for the next chunk.
    #[inline(always)]
    unsafe fn links<const TS: bool>(&mut self, base: usize, to: usize, last: bool, s: &mut State, mark: &mut dyn FnMut(usize)) {
        unsafe {
            let (from, upto) = (base.saturating_sub(LAG), if last { to } else { to - LAG });
            self.ends(base, from, upto);
            mark(5);
            if self.far_too {
                self.long::<TS>(base, from, upto, s);
            }
            mark(6);
            if !last {
                let limits = self.hot.0.add(L);
                for j in 0..LAG / 32 {
                    sv(limits.sub(LAG).add(32 * j), ld(limits.add(STEP - LAG + 32 * j)));
                }
                for lane in [&mut self.open, &mut self.close, &mut self.two] {
                    lane.copy_within(STEP / 32..STEP / 32 + LAG / 32, 0);
                }
            }
        }
    }

    /// Runs the automaton over `n` tokens from token `base` on. The stack of the first stream is filled.
    #[inline(always)]
    unsafe fn run(&mut self, base: usize, n: usize, last: bool, mark: &mut dyn FnMut(usize)) {
        unsafe {
            let hot = self.hot.0;
            let streams = if self.streams != 0 {
                self.streams.min(if self.exact { n } else { n / (4 * NEAR) }).max(1)
            } else {
                // Another stream saves less with each that is there, and costs a cut.
                match n {
                    0..200 => 1,
                    200..500 => 2,
                    500..1500 => 4,
                    1500..3000 => 6,
                    _ => 8,
                }
            };
            let mut at = [0; STREAMS + 1];
            self.cuts(base, n, streams, &mut at);
            mark(2);
            let lanes = self.class().add(base);
            let kernel = KERNELS[streams - 1];
            // Streams that are done go on where the next one began, and write the same once more.
            let most = (0..streams).map(|j| at[j + 1] - at[j]).max().unwrap_or(0).next_multiple_of(4);
            if last {
                kernel(hot, lanes, hot.add(R), &at, most);
            } else {
                // The next chunk goes on with the stack of the last stream as it is at the end of this one.
                let (from, own) = (at[streams - 1], n - at[streams - 1]);
                let first = own.min(most) / 4 * 4;
                kernel(hot, lanes, hot.add(R), &at, first);
                let stack = hot.add((streams - 1) * SLOT).cast::<[u8; SLOT]>().read_unaligned();
                kernel(hot, lanes.add(first), hot.add(R + 2 * first), &at, most - first);
                hot.cast::<[u8; SLOT]>().write_unaligned(stack);
                for q in from + first..n {
                    one(hot, lanes, 0, q);
                }
            }
            mark(3);
        }
    }

    /// Where each of the streams begins, seen from token `base`, and its stack.
    #[inline(never)]
    unsafe fn cuts(&mut self, base: usize, n: usize, streams: usize, at: &mut [usize; STREAMS + 1]) {
        unsafe {
            for j in 1..streams {
                let mid = base + j * n / streams;
                let p = if unlikely(self.exact) { mid } else { self.choose(mid) };
                self.resolve(base + at[j - 1], p, j);
                at[j] = p - base;
            }
            at[streams] = n;
        }
    }

    /// The best place for a cut near token `mid`: where few brackets are open, behind a semicolon if there is one.
    #[inline(always)]
    unsafe fn choose(&self, mid: usize) -> usize {
        unsafe {
            let (cl, dl) = (self.class().add(mid - NEAR), self.depth().add(mid - NEAR));
            let (x, y) = (ld(dl), ld(dl.add(32)));
            let low = b(least(min(x, y)));
            let both = |x: V, y: V| mask(x) as u64 | (mask(y) as u64) << 32;
            let all = both(eq(x, low), eq(y, low));
            let good = all & both(eq(ld(cl), b(c::SEMI)), eq(ld(cl.add(32)), b(c::SEMI)));
            let all = if good != 0 { good } else { all };
            let right = all >> 32;
            let i = if right != 0 { 32 + right.trailing_zeros() } else { 63 - all.leading_zeros() };
            mid - NEAR + i as usize + 1
        }
    }

    /// Fills the stack of stream `j` with what a run from the start would have there in front of token `p`. The stack of
    /// the stream before it, which starts at token `last`, is known.
    #[inline(always)]
    unsafe fn resolve(&self, last: usize, p: usize, j: usize) {
        unsafe {
            let hot = self.hot.0;
            let (cl, dl) = (self.class(), self.depth());
            let slots = hot.add(j * SLOT).cast::<u16>();
            let known = hot.add((j - 1) * SLOT).cast::<u16>();
            let table = hot.add(TABLE).cast::<u64>();
            // The openers between the cuts whose brackets are open in front of `p`.
            let mut openers = [std::mem::MaybeUninit::<usize>::uninit(); 256];
            let openers = openers.as_mut_ptr().cast::<usize>();
            let deep = at!(dl.add(p).sub(1), 0) as usize;
            let (mut low, mut i) = (deep, p);
            while low > 0 {
                match opener_from(dl, last, i, low as u8 - 1) {
                    Some(o) => i = o,
                    None => break,
                }
                low -= 1;
                *openers.add(low) = i;
            }
            // The brackets around those were open at the last cut as well. The innermost of them goes on behind the closer
            // that comes back to it.
            sv(slots.cast(), ld(known.cast()));
            if unlikely(low > 16) {
                slots.copy_from_nonoverlapping(known, low);
            }
            let mut s = at!(known, low) as usize;
            let mut from = last;
            if at!(dl.add(last).sub(1), 0) as usize != low {
                from = behind(dl, last, low as u8);
            }
            for d in low..deep {
                let o = *openers.add(d);
                let q = self.walk(cl, dl, table, s, from, o, d as u8);
                let e = *table.add(q * 8 + at!(cl, o) as usize);
                *slots.add(d) = e as u16;
                s = (e >> 16) as u16 as usize;
                from = o + 1;
            }
            *slots.add(deep) = self.walk(cl, dl, table, s, from, p, deep as u8) as u16;
        }
    }

    /// The state in front of token `to` if it is `s` in front of token `from`; both stand at depth `d` of one bracket.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn walk(&self, cl: *const u8, dl: *const u8, table: *const u64, s: usize, from: usize, to: usize, d: u8) -> usize {
        unsafe {
            let reset = self.m.resets.get_unchecked(*table.add(s * 8 + RESETS) as usize);
            // The tokens of this frame in the block in front of `end`, which is behind token `from`.
            let frame = |end: usize| {
                let old = (from + 32).saturating_sub(end);
                mask(eq(ld(dl.add(end).sub(33)), b(d))) as u64 & ((!0u32 as u64) << old)
            };
            // Behind the last token that fixes the state it is known.
            let (mut end, mut s) = (to, s);
            let mut m;
            loop {
                m = frame(end);
                let hits = m & !mask(eq(rect(&reset.cols, &reset.rows, ld(cl.add(end).sub(32))), zero())) as u64;
                if likely(hits != 0) {
                    let j = 63 - hits.leading_zeros();
                    s = *reset.to.get_unchecked(at!(cl.add(end).sub(32), j as usize) as usize) as usize;
                    m &= !1 << j;
                    break;
                }
                if end <= from + 32 {
                    break;
                }
                end -= 32;
            }
            loop {
                while m != 0 {
                    for _ in 0..4 {
                        let x = at!(cl.add(end).sub(32), m.trailing_zeros() as usize & 63) as usize;
                        let x = if m == 0 { STAY } else { x };
                        s = *table.add(s * 8 + x) as u16 as usize;
                        m &= m.wrapping_sub(1);
                    }
                }
                if likely(end >= to) {
                    return s;
                }
                // `to` is some blocks away from `end`.
                end += 32;
                m = frame(end);
            }
        }
    }

    /// Splits what the automaton wrote for the tokens `base..to` into roles, keys and limits, settles the marked ones and leaves
    /// those that need a second look in `later`.
    #[inline(never)]
    unsafe fn split<const TS: bool>(&mut self, t: &Tape, out: &mut Out, base: usize, to: usize, s: &mut State) -> Result<(), Stop> {
        unsafe {
            let hot = self.hot.0;
            let (depth, key, role) = (self.depth(), self.key(), out.role.as_mut_ptr());
            let kinds = t.padded_kinds();
            let (mut odd, mut lack, mut last) = (zero(), zero(), s.last);
            let words = (to - base).div_ceil(64);
            for w in 0..words {
                let mut m = 0u64;
                for half in 0..2 {
                    let i = base + 64 * w + 32 * half;
                    let v = self.lanes(hot, depth, key, i, i - base);
                    sv(role.add(i), v);
                    // What only one of the languages has: a reserved word as a name got past the scan of TypeScript, and in
                    // JavaScript there are neither types nor functions without a body.
                    if TS {
                        let x = ld(kinds.add(i));
                        let y = sub(x, b(k::KwBreak));
                        let word = eq(min(y, b(k::KwWith - k::KwBreak)), y);
                        let name = and(or(word, or(eq(x, b(k::KwAwait)), eq(x, b(k::KwYield)))), or(eq(v, b(REF)), eq(v, b(BIND))));
                        let fine = or(eq(x, b(k::KwConst)), eq(x, b(k::KwVoid)));
                        let op = or(or(eq(x, b(k::KwKeyof)), eq(x, b(k::KwUnique))), or(eq(x, b(k::KwInfer)), eq(x, b(k::KwReadonly))));
                        let ty = and(or(andnot(fine, word), op), eq(v, b(TREF)));
                        odd = or(odd, or(name, ty));
                    } else {
                        let y = sub(v, b(TREF));
                        odd = or(odd, eq(min(y, b(TCOND_C_X - TREF)), y));
                        let body = andnot(eq(prev1(v, last), b(ARROW)), eq(v, b(FNBODY)));
                        lack = add(lack, sub(body, eq(v, b(PARAMS))));
                        last = v;
                    }
                    m |= (mask(eq(max(v, b(SPECIAL)), v)) as u64) << (half * 32);
                }
                *self.marks.get_unchecked_mut(w) = m;
                if !TS && w % 32 == 31 {
                    s.lack += signed_sum(lack);
                    lack = zero();
                }
            }
            s.last = last;
            if unlikely(mask(odd) != 0) {
                return Err(Stop(base, if TS { "a reserved word as a name" } else { "only in TypeScript" }));
            }
            s.lack += signed_sum(lack);
            // What stands behind the end of file is none of its tokens.
            if to % 64 != base % 64 {
                *self.marks.get_unchecked_mut(words - 1) &= (1 << ((to - base) % 64)) - 1;
            }
            let list = self.list.as_mut_ptr();
            let count = flatten_sparse(self.marks.get_unchecked(..words), list);
            let later = self.later.as_mut_ptr();
            let mut rest = s.later;
            for e in 0..count {
                let i = base + at!(list, e) as usize;
                let raw = at!(role, i);
                let (x, why) = *self.m.special.get_unchecked((raw - SPECIAL) as usize);
                if unlikely(x == ERROR) {
                    return Err(Stop(i, "no such step"));
                }
                *role.add(i) = x;
                *later.add(rest) = i as u32;
                rest += (why & CHECK != 0) as usize;
                if TS {
                    let bad = match x {
                        REF | BIND => matches!(t.kinds[i], k::KwBreak..=k::KwWith | k::KwAwait | k::KwYield),
                        TREF => {
                            matches!(t.kinds[i], k::KwBreak..=k::KwWith | k::KwKeyof | k::KwUnique | k::KwInfer | k::KwReadonly)
                                && !matches!(t.kinds[i], k::KwConst | k::KwVoid)
                        }
                        _ => false,
                    };
                    if unlikely(bad) {
                        return Err(Stop(i, "a reserved word as a name"));
                    }
                } else {
                    if unlikely((TREF..=TCOND_C_X).contains(&x)) {
                        return Err(Stop(i, "only in TypeScript"));
                    }
                    s.lack += (x == PARAMS) as i64;
                }
                // Nothing is asked of the first token.
                let nl = breaks(t, i - (i != 0) as usize);
                // It ends the statement before it.
                let k = *key.add(i);
                *key.add(i) = if why & ASI != 0 { k & 0xF0 | 1 } else { k };
                let goes_on = t.kinds[i].wrapping_sub(k::KwIn) <= k::KwInstanceof - k::KwIn;
                let odd = (t.kinds[i] == k::KwFrom) | (t.kinds[i] == k::Lt) | goes_on | (at!(role, i - (i != 0) as usize) == KEY);
                if unlikely(whole((why & JOIN != 0) & nl | (why & ASI != 0) & (!nl | odd))) {
                    if why & JOIN != 0 && nl {
                        return Err(Stop(i, "a line break"));
                    }
                    if at!(role, i - 1) == KEY {
                        match accessor(t, depth, role, i) {
                            Some(true) => {
                                *key.add(i) = k;
                                continue;
                            }
                            Some(false) => return Err(Stop(i, "get or set and a name")),
                            None => {}
                        }
                    } else if goes_on && !typed(role, depth, i) || t.kinds[i] == k::Lt && matches!(t.kinds[i - 1], k::PlusPlus | k::MinusMinus) {
                        // `class { a = b \n in: c }`, `a++ \n <b>() => c`: the operator, not the name of the next member or a list of types.
                        return Err(Stop(i, "an operator at the start of a line"));
                    }
                    // `export {} \n from` goes on with a source.
                    if t.kinds[i] == k::KwFrom
                        && at!(role, i - 1) == CLOSE
                        && opener(depth, i - 1, at!(depth, i - 1)).is_some_and(|o| at!(role, o) == EXPORT_SPECS)
                    {
                        return Err(Stop(i, "from behind a list"));
                    }
                    if !nl {
                        return Err(Stop(i, "no line break"));
                    }
                }
            }
            s.later = rest;
            Ok(())
        }
    }

    /// Keys, limits and brackets of 32 tokens from `i` on, which is token `at` of the chunk. Returns their roles.
    #[inline(always)]
    unsafe fn lanes(&mut self, hot: *mut u8, depth: *const u8, key: *mut u8, i: usize, at: usize) -> V {
        unsafe {
            const HIGH: [u8; 16] = [0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 240];
            const TOP: [u8; 16] = [15, 31, 47, 63, 79, 95, 111, 127, 143, 159, 175, 191, 207, 223, 239, 255];
            const HALVES: [u8; 16] = [0, 2, 4, 6, 8, 10, 12, 14, 1, 3, 5, 7, 9, 11, 13, 15];
            let (low, halves) = (b(15), row(HALVES.as_ptr()));
            let p = hot.add(R + 2 * at);
            let (x, y) = (shuf(ld(p), halves), shuf(ld(p.add(32)), halves));
            let v = _mm256_permute4x64_epi64::<0xD8>(_mm256_unpacklo_epi64(x, y));
            let x = _mm256_permute4x64_epi64::<0xD8>(_mm256_unpackhi_epi64(x, y));
            let (front, behind) = (ld(depth.add(i).sub(1)), ld(depth.add(i)));
            sv(key.add(i), or(lut16(&HIGH, and(front, low)), and(x, low)));
            sv(hot.add(L + at), sub(lut16(&TOP, and(behind, low)), and(_mm256_srli_epi16::<4>(x), low)));
            let step = sub(behind, front);
            let w = (LAG + at) / 32;
            *self.open.get_unchecked_mut(w) = mask(eq(step, b(1)));
            *self.close.get_unchecked_mut(w) = mask(step);
            *self.two.get_unchecked_mut(w) = mask(gt(b(255), step));
            v
        }
    }

    /// Distances to the ends of what the tokens `from..to` open.
    #[inline(never)]
    unsafe fn ends(&mut self, base: usize, from: usize, to: usize) {
        unsafe {
            let (depth, key, span) = (self.depth(), self.key(), self.span());
            let limits = self.hot.0.add(L);
            let shift = (from + LAG - base) / 32;
            for w in shift..shift + (to - from).div_ceil(32) {
                let i = base + 32 * w - LAG;
                let limit = limits.offset(i as isize - base as isize);
                // Differences of keys are right unless the depth rises by 8 inside the window. It rises by one per token at
                // most, so that shows as a rise of 6 at a distance of 10.
                let rise = mask(gt(sub(ld(depth.add(i + 10)), ld(depth.add(i))), b(5)));
                let d = crate::cascade::ends::<WINDOW>(key.add(i), ld(limit));
                sv(span.add(i), d);
                *self.none.get_unchecked_mut(w) = mask(eq(d, zero()));
                if unlikely(rise != 0) {
                    *self.none.get_unchecked_mut(w) = steep(depth, key, limit, span, i);
                }
            }
        }
    }

    /// Closers of the brackets in `from..to` that are longer than a span can say. `from` is a multiple of 64 like `base`.
    #[inline(never)]
    unsafe fn long<const TS: bool>(&mut self, base: usize, from: usize, to: usize, s: &mut State) {
        unsafe {
            let depth = self.depth();
            let words = (to - from).div_ceil(64);
            // Where the masks of `from` lie.
            let shift = (from + LAG - base) / 64;
            let (mask, rank) = (self.far.mask.as_mut_ptr(), self.far.rank.as_mut_ptr());
            let (mut before, mut carry, mut total) = (s.before, s.carry, s.far);
            let list = self.list.as_mut_ptr();
            let mut out = list;
            let pair = |p: &[u32], w: usize| p.as_ptr().add(2 * w).cast::<u64>().read_unaligned();
            for w in 0..words {
                let (open, close, none) = (pair(&self.open, shift + w), pair(&self.close, shift + w), pair(&self.none, shift + w));
                // Behind an opener with a span, a carry runs to the next bracket. If that is a closer, the pair is done.
                let near = open & !none;
                let run = !(open | close);
                let start = near << 1 | before >> 63;
                before = near;
                let (sum, c1) = start.overflowing_add(run);
                let (sum, c2) = sum.overflowing_add(carry as u64);
                carry = c1 | c2;
                let mut m = close & !(sum & !run) | open & none;
                if TS {
                    // The last token of a type behind `:` or `as` ends that as well as its own bracket.
                    m |= pair(&self.two, shift + w);
                }
                *mask.add(from / 64 + w) = m;
                *rank.add(from / 64 + w) = total;
                total += m.count_ones();
                let at = (from + 64 * w) as u32;
                let end = out.add(m.count_ones() as usize);
                loop {
                    for j in 0..8 {
                        // Volatile keeps the stores scalar.
                        out.add(j).write_volatile(at + m.trailing_zeros());
                        m &= m.wrapping_sub(1);
                    }
                    out = out.add(8);
                    if likely(out >= end) {
                        break;
                    }
                }
                out = end;
            }
            (s.before, s.carry) = (before, carry);
            // Every event leaves its number at the depth of its frame and writes its position for the one it finds there. A
            // closer finds its opener that way. What an opener finds is a closer, whose place nobody reads.
            let slots = self.slots.as_mut_ptr();
            let to = self.far.to.as_mut_ptr();
            for e in s.far as usize..total as usize {
                let i = *list.add(e - s.far as usize) as usize;
                let (front, behind) = (at!(depth.add(i).sub(1), 0), at!(depth, i));
                let slot = slots.add(front.min(behind) as usize);
                if TS {
                    // The same for the inner one of two brackets that end here. For others that is the same place, or the one
                    // of the bracket around it, whose closer comes later and writes again.
                    let inner = slots.add(front.saturating_sub(1).max(front.min(behind)) as usize);
                    *to.add(*inner as usize) = i as u32;
                    let outer = *slot;
                    *inner = e as u32;
                    *to.add(outer as usize) = i as u32;
                    // `x extends infer y extends infer z extends (a)`
                    if unlikely(front > behind.saturating_add(2)) {
                        for d in behind + 1..front - 1 {
                            *to.add(at!(slots, d as usize) as usize) = i as u32;
                            *slots.add(d as usize) = e as u32;
                        }
                    }
                } else {
                    *to.add(*slot as usize) = i as u32;
                }
                *slot = e as u32;
            }
            s.far = total;
        }
    }

    /// `parse`, and recursive descent for what that refuses. The error is the token it stopped at.
    pub fn parse_all(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        self.fell_back = self.parse(t, out).is_err();
        if self.fell_back { self.fall_back(t, out) } else { Ok(()) }
    }

    /// The same lanes by recursive descent.
    #[cold]
    #[inline(never)]
    pub fn fall_back(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        if !t.eofs.is_empty() || t.n >= MAX_TOKENS || crate::mend::too_deep(t) {
            return Err(0); // one file at a time
        }
        self.reserve(t.n);
        // SAFETY: as in `go`.
        unsafe {
            let hot = self.hot.0;
            let mut levels = vec![0; t.n + 1];
            crate::mend::lanes(t, out, self.depth(), &mut levels)?;
            let (depth, key) = (self.depth(), self.key());
            depth.add(t.n).write_bytes(0, BACK);
            let role = out.role.as_mut_ptr();
            let mut s = self.begin();
            let all = t.n + 1;
            let mut base = 0;
            loop {
                let to = all.min(base + STEP);
                hot.add(R).write_bytes(0, 2 * ROOM);
                for i in base..to {
                    *hot.add(R + 2 * (i - base)) = if i < t.n { at!(role, i) } else { EMPTY };
                    *hot.add(R + 2 * (i - base) + 1) = levels[i];
                }
                for w in 0..(to - base).div_ceil(32) {
                    self.lanes(hot, depth, key, base + 32 * w, 32 * w);
                }
                self.links::<true>(base, to, to == all, &mut s, &mut |_| {});
                if to == all {
                    break;
                }
                base = to;
            }
            let span = self.span();
            for i in 0..t.n {
                // `await a ** b`: the level of `**` is also that of bodies, which end nothing here. `-1[]` is a list of -1.
                if matches!(out.role[i], PREFIX | AWAIT) || out.role[i] == UNARY && out.link[i] as usize == i + 2 {
                    let d = out.link[i] as usize - i;
                    *span.add(i) = if d <= WINDOW { d as u8 } else { 0 };
                }
            }
        }
        Ok(())
    }

    /// For people: the classes of the last file.
    pub fn classes(&self, n: usize) -> &[u8] {
        // SAFETY: inside the block.
        unsafe { std::slice::from_raw_parts(self.class(), n) }
    }
    /// For tests: the lanes role, depth, key and span of the last file.
    pub fn snapshot(&self, out: &Out, n: usize) -> [Vec<u8>; 4] {
        // SAFETY: inside the block.
        let lane = |p: *mut u8| unsafe { std::slice::from_raw_parts(p, n).to_vec() };
        [out.role[..n].to_vec(), lane(self.depth()), lane(self.key()), lane(self.span())]
    }
}

/// The nearest token in `from..i` in front of which the depth is `d` or less.
#[inline(always)]
unsafe fn opener_from(depth: *const u8, from: usize, i: usize, d: u8) -> Option<usize> {
    unsafe {
        let mut end = i;
        while end > from {
            let v = ld(depth.add(end).sub(33));
            let m = mask(eq(min(v, b(d)), v));
            if m != 0 {
                let back = m.leading_zeros() as usize + 1;
                return if back <= end - from { Some(end - back) } else { None };
            }
            end = end.saturating_sub(32);
        }
        None
    }
}

/// `ends` by hand, where nesting gets much deeper within a few tokens. Returns which tokens stay without a span.
#[cold]
#[inline(never)]
unsafe fn steep(depth: *const u8, key: *const u8, limits: *const u8, span: *mut u8, i: usize) -> u32 {
    unsafe {
        let mut none = 0;
        for a in 0..32 {
            let d = at!(depth, i + a);
            // The limit is 16 times the depth plus 15 minus something below 16.
            let bound = at!(limits, a).wrapping_sub(d << 4);
            let end = (1..=WINDOW).find(|&j| {
                let front = at!(depth, i + a + j - 1);
                front < d || front == d && at!(key, i + a + j) & 15 < bound
            });
            *span.add(i + a) = end.unwrap_or(0) as u8;
            none |= (end.is_none() as u32) << a;
        }
        none
    }
}

/// One step. The frame's state and the token's class give the role, the state that goes on in this frame and, if the token
/// opens one, the state of the frame below. All tokens write both; what is not needed is overwritten unseen.
/// `b` is the start of the windows, `p` the class of the chunk's first token.
#[inline(always)]
unsafe fn one(b: *mut u8, p: *const u8, stream: usize, q: usize) {
    unsafe {
        let d = *p.add(q + STRIDE).sub(1) as usize;
        let x = *p.add(q) as usize;
        let slot = b.add(stream * SLOT + 2 * d);
        let s = slot.cast::<u16>().read_unaligned() as usize;
        let e = *b.add(TABLE).cast::<u64>().add(8 * s + x);
        slot.cast::<u32>().write_unaligned(e as u32);
        b.add(R + 2 * q).cast::<u16>().write_unaligned((e >> 32) as u16);
    }
}
/// Two steps of stream `J`, whose tokens lie `o` behind those of the first; roles are stored together. `p` and `r` point to the
/// class and the role of the first stream's next token, `U` tokens are done since then.
#[inline(always)]
unsafe fn two<const J: usize, const U: usize>(b: *mut u8, p: *const u8, r: *mut u8, o: usize) {
    unsafe {
        asm!(
            "movzx {d:e}, byte ptr [{p} + {o} + {d0}]",
            "movzx {c:e}, byte ptr [{p} + {o} + {c0}]",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "movzx {d:e}, byte ptr [{p} + {o} + {d0} + 1]",
            "movzx {c:e}, byte ptr [{p} + {o} + {c0} + 1]",
            "shr {s:r}, 32",
            "movzx {x:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{x}]",
            "mov {x:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {x:e}",
            "shr {x:r}, 16",
            "mov {x:x}, {s:x}",
            "mov dword ptr [{r} + 2*{o} + {r0}], {x:e}",
            b = in(reg) b, p = in(reg) p, r = in(reg) r, o = in(reg) o,
            d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            d0 = const STRIDE + U - 1, c0 = const U, sm = const J * SLOT, r0 = const 2 * U, tm = const TABLE,
            options(nostack)
        );
    }
}
/// `two` for the first stream.
#[inline(always)]
unsafe fn first<const U: usize>(b: *mut u8, p: *const u8, r: *mut u8) {
    unsafe {
        asm!(
            "movzx {d:e}, byte ptr [{p} + {d0}]",
            "movzx {c:e}, byte ptr [{p} + {c0}]",
            "movzx {s:e}, word ptr [{b} + 2*{d}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d}], {s:e}",
            "movzx {d:e}, byte ptr [{p} + {d0} + 1]",
            "movzx {c:e}, byte ptr [{p} + {c0} + 1]",
            "shr {s:r}, 32",
            "movzx {x:e}, word ptr [{b} + 2*{d}]",
            "lea {c:e}, [{c} + 8*{x}]",
            "mov {x:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d}], {x:e}",
            "shr {x:r}, 16",
            "mov {x:x}, {s:x}",
            "mov dword ptr [{r} + {r0}], {x:e}",
            b = in(reg) b, p = in(reg) p, r = in(reg) r,
            d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            d0 = const STRIDE + U - 1, c0 = const U, r0 = const 2 * U, tm = const TABLE,
            options(nostack)
        );
    }
}
/// `n` steps in each of the streams, which begin at `at`.
macro_rules! streams {
    ($name:ident $($j:literal)*) => {
        #[inline(never)]
        unsafe fn $name(b: *mut u8, p: *const u8, r: *mut u8, at: &[usize; STREAMS + 1], n: usize) {
            unsafe {
                let (mut p, mut r) = (p, r);
                let end = p.add(n);
                #[allow(unused_variables)]
                let at = *at;
                while p != end {
                    first::<0>(b, p, r);
                    $(two::<$j, 0>(b, p, r, at[$j]);)*
                    first::<2>(b, p, r);
                    $(two::<$j, 2>(b, p, r, at[$j]);)*
                    p = p.add(4);
                    r = r.add(8);
                }
            }
        }
    };
}
streams!(run1);
streams!(run2 1);
streams!(run3 1 2);
streams!(run4 1 2 3);
streams!(run5 1 2 3 4);
streams!(run6 1 2 3 4 5);
streams!(run7 1 2 3 4 5 6);
streams!(run8 1 2 3 4 5 6 7);
type Kernel = unsafe fn(*mut u8, *const u8, *mut u8, &[usize; STREAMS + 1], usize);
static KERNELS: [Kernel; STREAMS] = [run1, run2, run3, run4, run5, run6, run7, run8];

const _: () = assert!(STREAMS * SLOT <= 4096 && SLOT >= 2 * (MAX_DEPTH as usize + 8));
