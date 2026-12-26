//! A parser without a parser: every token takes one step of a table, eight places of the file at a time.
//!
//! 1. `scan`: a class per token, refined by its neighbours and by line breaks so that one table step can decide its role,
//!    and the bracket depth, with `? :` and `case :` counted as brackets. SIMD.
//! 2. `run`: the automaton generated from `vpa/grammar.txt`. Its stack is an array indexed by depth, so opening, closing
//!    and everything else are the same few instructions. A step waits for the one before it; the time that costs is
//!    used by cutting the file into streams of equal length and stepping them in turn. `resolve` finds the state in
//!    front of each cut exactly, nothing is guessed.
//! 3. `marks`: splits off the roles; tokens that need a line break in front of them get it checked.
//! 4. `ends`: where the right side of everything ends, from depth and level alone. SIMD.
//! 5. `far`: closers of long brackets.
//! 6. `looks`: tokens the grammar marked as needing more than a finite memory.
//!
//! Whatever is refused here is parsed again by recursive descent, which either knows better or has the error message.
use crate::kinds as k;
use crate::lean::breaks as breaks_slow;
use crate::read::{Ast, behind, opener};
use crate::roles::*;
use crate::simd::*;
use crate::spans::{Far, Lanes};
use crate::tape::{Out, Tape};
use crate::vpa::classes as c;
use crate::vpa::cut::Resets;
use crate::scan::Scan;
use crate::vpa::r#gen::{ASI, Automaton, CHECK, ERROR as NO_STEP, GRAMMAR, JOIN, SPECIAL, automaton};
use oxc_span::Span;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
pub struct Stop(pub usize, pub &'static str);

const FRONT: usize = 64;
const BACK: usize = 256;
pub const MAX_DEPTH: u8 = 200;
const MAX_TOKENS: usize = 1 << 23;
/// Bytes between two lanes, not a multiple of 4096 so that they do not compete for the same cache sets.
const STRIDE: usize = MAX_TOKENS + 64 * 37;
/// Everything the hot loops touch lies at a fixed distance from one address.
pub const SLOTS: usize = 0;
/// Bytes of stack per stream: a state per depth.
pub const SLOT: usize = 448;
pub const STREAMS: usize = 8;
pub const TABLE: usize = 4096;
const MAX_STATES: usize = 8192;
/// A state is kept as the distance of its row in units of 16 entries.
const UNIT: usize = 16;
const ROW: usize = c::COLS / UNIT;
const LANE0: usize = TABLE + MAX_STATES * c::COLS * 8 + FRONT;
/// Class.
pub const C: usize = LANE0;
/// Depth behind the token.
pub const D: usize = LANE0 + STRIDE;
/// Two bytes per token: raw role, and level | (14 - bound) << 4.
pub const R: usize = LANE0 + 2 * STRIDE;
const KEYS: usize = LANE0 + 4 * STRIDE;
const SPAN: usize = LANE0 + 5 * STRIDE;
/// Class and depth in front of the token, for some of the kernels.
pub const CD: usize = LANE0 + 6 * STRIDE;
const LANES: usize = 8;
const SIZE: usize = LANE0 + LANES * STRIDE + BACK;
/// Tokens handled at a time where a pass reads what it wrote: small enough for the first cache, large enough that
/// stores have left the store buffer when they are read again.
const CHUNK: usize = 1024;

/// What a class fixes the state to, wherever in one kind of bracket it stands.
struct Reset {
    /// Bit `class / 16` of entry `class % 16`.
    cols: [u8; 16],
    to: [u16; 128],
}

/// The states by use, most used first, as `bin/order` found them for a grammar with as many states.
const ORDER: &str = include_str!("vpa/order.txt");
/// Where a state's row starts, in units. With 1 KB for every row, a class would find its entries of all rows in 4 of
/// the 64 sets of the first cache. So the most used rows come first and lie one unit further apart.
#[derive(Clone, Copy)]
struct Rows {
    apart: usize,
}
impl Rows {
    fn new(states: usize, hot: usize) -> Self {
        assert!(states * ROW <= 1 << 16, "{states} states");
        Self { apart: hot.min((1 << 16) - states * ROW) }
    }
    fn at(self, state: u16) -> u16 {
        (state as usize * ROW + self.apart.min(state as usize)) as u16
    }
    #[inline(always)]
    fn state(self, at: u16) -> usize {
        let at = at as usize;
        if at < self.apart * (ROW + 1) { at / (ROW + 1) } else { (at - self.apart) / ROW }
    }
}

struct Machine {
    a: Automaton,
    rows: Rows,
    /// By row and class: state of this frame, state of the frame a bracket opens, role and level.
    table: Vec<u64>,
    /// Role and reasons of the raw roles from `SPECIAL` on.
    special: [(u8, u8); 128],
    /// By the state a bracket's body starts in.
    resets: Vec<Option<Box<Reset>>>,
}

fn machine() -> &'static Machine {
    static M: OnceLock<Machine> = OnceLock::new();
    M.get_or_init(|| {
        let mut a = automaton(GRAMMAR);
        a.repeat();
        let n = a.steps.len();
        let mut order: Vec<usize> = ORDER.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        // Without a list for this very grammar everything works as well, only slower.
        let hot = if order.first() == Some(&n) && std::env::var("NATURAL").is_err() { order.len() - 1 } else { 0 };
        order[0] = 0;
        order.truncate(hot + 1);
        let mut seen = vec![false; n];
        order.iter().for_each(|&s| seen[s] = true);
        order.extend((0..n).filter(|&s| !seen[s]));
        a = a.reorder(&order);
        let rows = Rows::new(n, hot + 1);
        let mut special = [(ERROR, 0); 128];
        special[..a.special.len()].copy_from_slice(&a.special);
        let mut table = vec![0u64; rows.at(n as u16 - 1) as usize * UNIT + c::COLS];
        for (s, row) in a.steps.iter().enumerate() {
            for (x, e) in row.iter().enumerate() {
                let opener = c::OPENERS.contains(&(x as u8));
                let (here, below) = if opener { (e.cont, e.next) } else { (e.next, 0) };
                let role = match e.role {
                    NO_STEP => ERROR,
                    r if r >= SPECIAL as u16 => special[(r - SPECIAL as u16) as usize].0,
                    r => r as u8,
                };
                let x4 = if role == ERROR { 0 } else { c::level(x as u8, role) | (14 - c::bound(x as u8, role)) << 4 };
                table[rows.at(s as u16) as usize * UNIT + x] = rows.at(here) as u64
                    | (rows.at(below) as u64) << 16
                    | (e.role as u64) << 32
                    | (x4 as u64) << 40;
            }
        }
        let resets = Resets::new(&a);
        let resets = (0..a.steps.len())
            .map(|s| {
                resets.0[s].as_ref()?;
                let mut r = Box::new(Reset { cols: [0; 16], to: [0; 128] });
                for x in 0..c::COLS as u8 {
                    if let Some(q) = resets.get(s as u16, x) {
                        r.cols[x as usize % 16] |= 1 << (x / 16);
                        r.to[x as usize] = rows.at(q);
                    }
                }
                Some(r)
            })
            .collect();
        Machine { special, resets, table, rows, a }
    })
}

struct Arena(*mut u8);
impl Arena {
    fn layout() -> std::alloc::Layout {
        std::alloc::Layout::from_size_align(SIZE, 4096).unwrap()
    }
}
impl Default for Arena {
    fn default() -> Self {
        // SAFETY: the layout is not empty; the table fits in front of the lanes.
        unsafe {
            let p = std::alloc::alloc_zeroed(Self::layout());
            assert!(!p.is_null());
            let t = &machine().table;
            p.add(TABLE).cast::<u64>().copy_from_nonoverlapping(t.as_ptr(), t.len());
            Self(p)
        }
    }
}
impl Drop for Arena {
    fn drop(&mut self) {
        // SAFETY: allocated in `default` with the same layout.
        unsafe { std::alloc::dealloc(self.0, Self::layout()) }
    }
}

pub struct Auto {
    arena: Arena,
    m: &'static Machine,
    far: Far,
    /// Positions: of line breaks and marks, and of what is left for later.
    list: Vec<u32>,
    later: Vec<u32>,
    bits: Vec<u64>,
    pub why: Option<Stop>,
    streams: usize,
    pub kernel: u8,
    /// Whether to look up the closers of long brackets ahead of time.
    pub far_too: bool,
    has_far: bool,
    module: bool,
    scan: Scan,
    /// Whether recursive descent had to read the last file.
    pub fell_back: bool,
}
impl Default for Auto {
    fn default() -> Self {
        let streams = std::env::var("STREAMS").ok().and_then(|s| s.parse().ok()).map_or(0, |s: usize| s.min(STREAMS));
        Self { arena: Arena::default(), m: machine(), far: Far::default(), list: Vec::new(), later: Vec::new(), bits: Vec::new(), why: None, streams, kernel: 0, far_too: true, has_far: false, module: false, scan: Scan::default(), fell_back: false }
    }
}

macro_rules! at { ($p:expr, $i:expr) => { *$p.add($i) }; }

/// Rows for a set of classes given as `Reset::cols`.
static ROWS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];

/// 1 for bytes that end a line.
static NEWLINE: [u8; 256] = {
    let mut t = [0; 256];
    t[b'\n' as usize] = 1;
    t[b'\r' as usize] = 1;
    t
};
/// Whether a line ends between tokens `j` and `j + 1`.
#[inline(always)]
pub unsafe fn breaks(t: &Tape, j: usize) -> bool {
    const { assert!(std::mem::offset_of!(Span, start) == 0 && std::mem::offset_of!(Span, end) == 4 && size_of::<Span>() == 8) };
    unsafe {
        // The end of one and the start of the next lie next to each other.
        let p = t.spans.as_ptr().add(j).cast::<u8>().add(4).cast::<u64>().read_unaligned();
        let (end, start) = (p as u32, (p >> 32) as u32);
        // No token begins with a line break, so the byte behind the first token says it all if there is but one
        // byte between them, or if it is one.
        let nl = NEWLINE[at!(t.src.as_ptr(), end as usize) as usize];
        if unlikely(!whole(nl != 0 || start.wrapping_sub(end) <= 1)) {
            return breaks_slow(t, j + 1);
        }
        nl != 0
    }
}

impl Auto {
    pub fn reserve(&mut self, n: usize) {
        if self.list.len() < n + 128 {
            self.list.resize(n + 128, 0);
            self.later.resize(n + 128, 0);
            self.bits.resize(n / 64 + 8, 0);
        }
        self.far.reserve(n);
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
        assert!(t.kinds.len() >= t.n + 8 && t.spans.len() >= t.n + 8 && out.role.len() >= t.n + 64);
        if !t.eofs.is_empty() || t.n >= MAX_TOKENS || crate::mend::too_deep(t) {
            return Err(0); // one file at a time
        }
        self.reserve(t.n);
        let base = self.arena.0;
        // SAFETY: as in `parse_timed`.
        unsafe {
            let (r, dl) = (base.add(R), base.add(D));
            let mut levels = vec![0; t.n + 1];
            crate::mend::lanes(t, out, dl, &mut levels)?;
            dl.add(t.n).write_bytes(0, BACK);
            for i in 0..=t.n {
                *r.add(2 * i) = if i < t.n { out.role[i] } else { EMPTY };
                *r.add(2 * i + 1) = levels[i];
            }
            self.ends(t.n);
            for i in 0..t.n {
                // `await a ** b`: the level of `**` is also that of bodies, which end nothing here. `-1[]` is a list of -1.
                if matches!(out.role[i], PREFIX | AWAIT) || out.role[i] == UNARY && out.link[i] as usize == i + 2 {
                    let d = out.link[i] as usize - i;
                    *base.add(SPAN + i) = if d <= WINDOW { d as u8 } else { 0 };
                }
            }
            self.has_far = self.far_too;
            if self.far_too {
                self.long(t.n);
            }
        }
        Ok(())
    }

    /// The tree of the last file that was accepted.
    pub fn ast<'a>(&'a self, t: &'a Tape<'a>, role: *const u8) -> Ast<'a> {
        let b = self.arena.0;
        // SAFETY: inside the arena.
        unsafe { Ast { t, role, depth: b.add(D), key: b.add(KEYS), span: b.add(SPAN), far: if self.has_far { Some(&self.far) } else { None } } }
    }

    unsafe fn scan(&mut self, t: &Tape) -> Result<(), Stop> {
        unsafe {
            self.scan.run(t, self.arena.0.add(C), self.arena.0.add(D))
        }
    }

    /// For benchmarks: number of streams (0 for the usual choice) and kernel; 9 cuts without running.
    pub fn set(&mut self, streams: usize, kernel: u8) {
        self.streams = streams.min(STREAMS);
        self.kernel = kernel;
    }

    /// Runs the automaton over all tokens and the end of file.
    #[inline(never)]
    pub unsafe fn run(&mut self, n: usize) {
        unsafe {
            let b = self.arena.0;
            let all = n + 1;
            let streams = if self.streams != 0 {
                self.streams.min(all / 8).max(1)
            } else {
                match all {
                    0..150 => 1,
                    150..400 => 2,
                    400..1500 => 4,
                    1500..3000 => 6,
                    _ => 8,
                }
            };
            let each = all / streams / 4 * 4;
            let mut from = [0usize; STREAMS];
            let mut bodies = [0u16; 256];
            for (j, p) in from.iter_mut().enumerate().take(streams) {
                *p = j * each;
                self.resolve(j.saturating_sub(1) * each, j * each, j, &mut bodies);
            }
            let count = each / 4;
            if self.kernel == 9 {
                return;
            }
            match streams {
                1 => run1(b, &from, count),
                2 => run2(b, &from, count),
                3 => run3(b, &from, count),
                4 => run4(b, &from, count),
                5 => run5(b, &from, count),
                6 => run6(b, &from, count),
                7 => run7(b, &from, count),
                _ => run8(b, &from, count),
            }
            for i in streams * each..all {
                step(b, b.add(i), b.add(2 * i), streams - 1, 0);
            }
        }
    }

    /// Fills the stack of stream `j` with what a run from the start would have there in front of token `p`. The stack of
    /// the stream before it, which starts at token `last`, is known already; `bodies` are the states its open brackets
    /// began in, by depth.
    #[inline(never)]
    unsafe fn resolve(&self, last: usize, p: usize, j: usize, bodies: &mut [u16; 256]) {
        unsafe {
            let b = self.arena.0;
            let (cl, dl) = (b.add(C), b.add(D));
            let slots = b.add(SLOTS + j * SLOT).cast::<u16>();
            if j == 0 {
                *slots = self.m.rows.at(self.m.a.starts[!self.module as usize]);
                bodies[0] = *slots;
                return;
            }
            let known = b.add(SLOTS + (j - 1) * SLOT).cast::<u16>();
            let table = b.add(TABLE).cast::<u64>();
            // The openers between the cuts whose brackets are open in front of `p`.
            let mut openers = [0usize; 256];
            let deep = at!(dl.add(p).sub(1), 0) as usize;
            let (mut low, mut i) = (deep, p);
            while low > 0 {
                match opener_from(dl, last, i, low as u8 - 1) {
                    Some(o) => i = o,
                    None => break,
                }
                low -= 1;
                openers[low] = i;
            }
            // The brackets around those were open at the last cut as well. The innermost of them goes on behind the
            // closer that comes back to it.
            slots.copy_from_nonoverlapping(known, low);
            let mut s = at!(known, low) as usize;
            let mut from = last;
            if at!(dl.add(last).sub(1), 0) as usize != low {
                from = behind(dl, last, low as u8);
            }
            for d in low..deep {
                let o = openers[d];
                let q = self.walk(cl, dl, table, bodies[d], s, from, o, d as u8);
                let e = *table.add(q * UNIT + at!(cl, o) as usize);
                *slots.add(d) = e as u16;
                bodies[d + 1] = (e >> 16) as u16;
                s = (e >> 16) as u16 as usize;
                from = o + 1;
            }
            *slots.add(deep) = self.walk(cl, dl, table, bodies[deep], s, from, p, deep as u8) as u16;
        }
    }

    /// The state in front of token `to` if it is `s` in front of token `from`; both stand at depth `d` in a bracket
    /// that began in state `body`.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn walk(&self, cl: *const u8, dl: *const u8, table: *const u64, body: u16, s: usize, from: usize, to: usize, d: u8) -> usize {
        unsafe {
            let Some(reset) = &self.m.resets[self.m.rows.state(body)] else { return 0 };
            let (mut i, mut s) = (from, s);
            // Behind the last token that fixes the state it is known.
            let mut end = to;
            while end > from {
                let v = ld(cl.add(end).sub(32));
                let same = eq(ld(dl.add(end).sub(33)), b(d));
                let m = mask(and(same, gt(and(rect(&reset.cols, &ROWS, v), b(127)), zero())));
                if m != 0 {
                    let j = end as isize - 1 - m.leading_zeros() as isize;
                    if j >= from as isize {
                        i = j as usize + 1;
                        s = reset.to[at!(cl, j as usize) as usize] as usize;
                    }
                    break;
                }
                end = end.saturating_sub(32);
            }
            while i < to {
                s = *table.add(s * UNIT + at!(cl, i) as usize) as u16 as usize;
                i = if at!(dl, i) > d { behind(dl, i + 1, d) } else { i + 1 };
            }
            s
        }
    }

    /// Writes the roles and looks at the tokens that begin a statement without a `;` before them. Leaves those that
    /// need a second look in `later` and returns their number.
    #[inline(never)]
    unsafe fn marks<const TS: bool>(&mut self, t: &Tape, out: &mut Out) -> Result<usize, Stop> {
        unsafe {
            let n = t.n;
            let r = self.arena.0.add(R);
            let role = out.role.as_mut_ptr();
            let words = n / 64 + 1;
            let low = _mm256_set1_epi16(0xFF);
            // The lane still has an older file behind this one.
            for j in 0..5 {
                sv(r.add(2 * (n + 1) + 32 * j), zero());
            }
            let kinds = t.padded_kinds();
            // What only one of the languages has: a reserved word as a name got past the scan of TypeScript, and in
            // JavaScript there are neither types nor functions without a body. `lack` has the parameter lists minus
            // the bodies behind them.
            let (mut odd, mut lack, mut sum, mut before) = (zero(), zero(), 0i64, zero());
            for w in 0..words {
                let mut m = 0u64;
                for half in 0..2 {
                    let i = w * 64 + half * 32;
                    let p = r.add(2 * i);
                    let v = _mm256_packus_epi16(and(ld(p), low), and(ld(p.add(32)), low));
                    let v = _mm256_permute4x64_epi64::<0xD8>(v);
                    sv(role.add(i), v);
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
                        let body = andnot(eq(prev1(v, before), b(ARROW)), eq(v, b(FNBODY)));
                        lack = add(lack, sub(body, eq(v, b(PARAMS))));
                        before = v;
                    }
                    m |= (mask(eq(max(v, b(SPECIAL)), v)) as u64) << (half * 32);
                }
                *self.bits.get_unchecked_mut(w) = m;
                if !TS && w % 32 == 31 {
                    sum += signed_sum(lack);
                    lack = zero();
                }
            }
            if unlikely(mask(odd) != 0) {
                return Err(Stop(0, if TS { "a reserved word as a name" } else { "only in TypeScript" }));
            }
            sum += signed_sum(lack);
            let list = self.list.as_mut_ptr();
            let later = self.later.as_mut_ptr();
            let count = flatten_sparse(&self.bits[..words], list);
            let mut rest = 0;
            for e in 0..count {
                let i = at!(list, e) as usize;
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
                    sum += (x == PARAMS) as i64;
                }
                if why & JOIN != 0 && breaks(t, i - 1) {
                    return Err(Stop(i, "a line break"));
                }
                if why & ASI != 0 {
                    if unlikely(at!(role, i - 1) == KEY) {
                        match accessor(t, self.arena.0.add(D), role, i) {
                            Some(true) => continue,
                            Some(false) => return Err(Stop(i, "get or set and a name")),
                            None => {}
                        }
                    } else if unlikely(matches!(t.kinds[i], k::KwIn | k::KwInstanceof) && !typed(role, self.arena.0.add(D), i) || t.kinds[i] == k::Lt && matches!(t.kinds[i - 1], k::PlusPlus | k::MinusMinus)) {
                        // `class { a = b \n in: c }`, `a++ \n <b>() => c`: the operator, not the name of the next member or a list of types.
                        return Err(Stop(i, "an operator at the start of a line"));
                    }
                    // `export {} \n from` goes on with a source.
                    if unlikely(t.kinds[i] == k::KwFrom && at!(role, i - 1) == CLOSE)
                        && opener(self.arena.0.add(D), i - 1, at!(self.arena.0.add(D), i - 1)).is_some_and(|o| at!(role, o) == EXPORT_SPECS)
                    {
                        return Err(Stop(i, "from behind a list"));
                    }
                    if unlikely(!breaks(t, i - 1)) {
                        return Err(Stop(i, "no line break"));
                    }
                    let q = r.add(2 * i + 1);
                    *q = *q & 0xF0 | 1;
                }
            }
            if unlikely(!TS && sum != 0) {
                return Err(Stop(0, "a function without a body"));
            }
            for i in std::iter::once(0).chain(t.eofs.iter().map(|&e| e as usize + 1)) {
                if t.kinds[i] == k::Hashbang {
                    *role.add(i) = HASHBANG;
                }
            }
            Ok(rest)
        }
    }

    #[inline(never)]
    unsafe fn ends(&mut self, n: usize) {
        unsafe {
            let base = self.arena.0;
            let (r, dl, keys, spans) = (base.add(R), base.add(D), base.add(KEYS), base.add(SPAN));
            const HIGH: [u8; 16] = [0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 240];
            const TOP: [u8; 16] = [15, 31, 47, 63, 79, 95, 111, 127, 143, 159, 175, 191, 207, 223, 239, 255];
            let (high, top) = (row(HIGH.as_ptr()), row(TOP.as_ptr()));
            let mut lims = [0u8; CHUNK + 32];
            let lim = lims.as_mut_ptr();
            let mut i = 0;
            let mut done = 0;
            // The lane still has an older file behind this one.
            _mm256_storeu_si256(r.add(2 * n).cast(), zero());
            while i < n {
                let from = i;
                let to = (i + CHUNK).min(n);
                // The 32 limits computed ahead for the last chunk.
                sv(lim, ld(lim.add(CHUNK)));
                while done < to + 32 {
                    let p = r.add(2 * done);
                    let x = _mm256_packus_epi16(_mm256_srli_epi16::<8>(ld(p)), _mm256_srli_epi16::<8>(ld(p.add(32))));
                    let x = _mm256_permute4x64_epi64::<0xD8>(x);
                    sv(keys.add(done), or(shuf(high, and(ld(dl.add(done).sub(1)), b(15))), and(x, b(15))));
                    sv(lim.add(done - from), sub(shuf(top, and(ld(dl.add(done)), b(15))), and(_mm256_srli_epi16::<4>(x), b(15))));
                    done += 32;
                }
                while i < to {
                    // Differences of keys are right unless the depth rises by 8 inside the window. It rises by one per
                    // token at most, so that shows as a rise of 6 at a distance of 10.
                    let rise = mask(gt(sub(ld(dl.add(i + 10)), ld(dl.add(i))), b(5)));
                    sv(spans.add(i), crate::cascade::ends::<WINDOW>(keys.add(i), ld(lim.add(i - from))));
                    if unlikely(rise != 0) {
                        steep(r, dl, spans, i);
                    }
                    i += 32;
                }
            }
        }
    }

    #[inline(never)]
    unsafe fn long(&mut self, n: usize) {
        unsafe {
            let base = self.arena.0;
            self.far.fill(Lanes { depth: base.add(D), span: base.add(SPAN), n });
        }
    }

    #[inline(never)]
    fn looks(&mut self, t: &Tape, out: &mut Out, count: usize) -> Result<(), Stop> {
        if count == 0 {
            return Ok(());
        }
        let mut later = std::mem::take(&mut self.later);
        let r = crate::looks::looks(&self.ast(t, out.role.as_ptr()), self.classes(), out, &mut later[..count]);
        self.later = later;
        r
    }

    pub fn states(&self) -> usize {
        self.m.a.steps.len()
    }
    /// Where the row of a state starts in the table, in bytes.
    pub fn row_at(&self, state: u16) -> usize {
        self.m.rows.at(state) as usize * UNIT * 8
    }
    /// Whether the states stand in the order the generator gave them.
    pub fn natural(&self) -> bool {
        self.m.rows.apart <= 1
    }
    /// For `bin/order`: state, class and depth in front of every token, by the automaton with all its states. `None` if it
    /// refuses the file.
    pub fn replay(&mut self, t: &Tape) -> Option<Vec<(u16, u8, u8)>> {
        self.reserve(t.n);
        self.module = t.module;
        // SAFETY: as in `parse_timed`.
        unsafe { self.scan(t).ok()? };
        let a = &self.m.a;
        let mut slots = [0u16; 256];
        slots[0] = a.starts[!t.module as usize];
        let mut depth = 0usize;
        (0..t.n)
            .map(|i| {
                let (x, d) = self.lanes(i);
                let s = slots[depth];
                let e = a.steps[s as usize][x as usize];
                if e.role == NO_STEP {
                    return None;
                }
                let front = depth as u8;
                if c::OPENERS.contains(&x) {
                    slots[depth] = e.cont;
                    slots[depth + 1] = e.next;
                } else {
                    slots[depth] = e.next;
                }
                depth = d as usize;
                Some((s, x, front))
            })
            .collect()
    }

    /// For `bin/order`: the states a class leads to from `state`: the one behind it, and for an opener the one behind its closer.
    pub fn steps(&self, state: usize, x: u8) -> Option<(u16, Option<u16>)> {
        let e = self.m.a.steps[state][x as usize];
        (e.role != NO_STEP).then(|| (e.next, c::OPENERS.contains(&x).then_some(e.cont)))
    }

    pub fn classes(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(C) }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_timed(t, out, &mut |_| {})
    }

    /// For tests: the lanes role, depth, key and span of the last file, and the closers of long brackets.
    pub fn snapshot(&self, out: &Out, n: usize) -> [Vec<u8>; 4] {
        // SAFETY: inside the arena.
        let lane = |at: usize| unsafe { std::slice::from_raw_parts(self.arena.0.add(at), n).to_vec() };
        [out.role[..n].to_vec(), lane(D), lane(KEYS), lane(SPAN)]
    }

    #[inline(always)]
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        assert!(t.kinds.len() >= t.n + 8 && t.spans.len() >= t.n + 8 && out.role.len() >= t.n + 64);
        if t.n >= MAX_TOKENS {
            return Err(Stop(0, "too many tokens"));
        }
        self.reserve(t.n);
        self.module = t.module;
        // SAFETY: the lanes have room for `MAX_TOKENS` tokens and `BACK` more, the lists for a position per token.
        unsafe {
            mark(0);
            self.scan(t)?;
            mark(1);
            self.run(t.n);
            mark(2);
            let count = if t.ts { self.marks::<true>(t, out)? } else { self.marks::<false>(t, out)? };
            mark(3);
            self.ends(t.n);
            mark(4);
            self.has_far = self.far_too;
            if self.far_too {
                self.long(t.n);
            }
            mark(5);
            // Before the looks, which read patterns again and may then see an operator where the automaton saw type arguments.
            crate::looks::alone(&self.scan.words, &self.ast(t, out.role.as_ptr()))?;
            self.looks(t, out, count)?;
            mark(6);
        }
        Ok(())
    }
}
pub const PASSES: [&str; 6] = ["scan", "automaton", "marks", "ends", "far", "looks"];
/// Ends up to this many tokens away are found by `ends`.
const WINDOW: usize = crate::spans::K;

/// Whether token `i` stands in the body of an interface or an object type, where no expression can go on.
#[cold]
pub unsafe fn typed(role: *const u8, depth: *const u8, i: usize) -> bool {
    unsafe { opener(depth, i, at!(depth, i - 1).wrapping_sub(1)).is_some_and(|o| matches!(at!(role, o), TOBJECT | IFACE_BODY)) }
}

/// Makes `get` or `set` in front of token `i`, which the grammar read as the name of a member, an accessor. `None` if
/// there is no such name; else whether token `i` is the accessor's name, as it has to be even in a line of its own.
#[inline(never)]
pub unsafe fn accessor(t: &Tape, depth: *const u8, role: *mut u8, i: usize) -> Option<bool> {
    unsafe {
        let r = match t.text(i - 1) {
            _ if t.kinds[i - 1] != k::Ident || at!(role, i) == METHOD_STAR => return None,
            "get" => GET,
            "set" => SET,
            _ => return None,
        };
        if at!(role, i) == STATIC && t.kinds[i + 1] == k::LParen {
            *role.add(i) = KEY;
        }
        if !matches!(at!(role, i), KEY | COMPUTED) {
            return Some(false);
        }
        let mut j = i;
        while at!(depth, j) > at!(depth.add(i).sub(1), 0) {
            j += 1;
        }
        *role.add(i - 1) = r;
        // No parameter for one, exactly one and no rest for the other.
        let p = j + 2;
        Some(t.kinds[j + 1] == k::LParen && if r == GET { t.kinds[p] == k::RParen } else { one(t, depth, p) })
    }
}

/// Whether one parameter that is no rest stands between token `p` and the closing parenthesis.
unsafe fn one(t: &Tape, depth: *const u8, mut p: usize) -> bool {
    unsafe {
        let d = at!(depth.add(p).sub(1), 0);
        // Behind decorators: names, calls, groups and type arguments.
        while t.kinds[p] == k::At {
            p += 1;
            loop {
                while at!(depth, p) > d {
                    p += 1;
                }
                p += 1;
                match t.kinds[p] {
                    k::Dot => p += 1,
                    k::LParen | k::Lt => {}
                    _ => break,
                }
            }
        }
        let modifier = matches!(t.kinds[p], k::KwPublic | k::KwPrivate | k::KwProtected | k::KwReadonly | k::KwOverride)
            && !matches!(t.kinds[p + 1], k::RParen | k::Comma | k::Colon | k::Eq);
        if matches!(t.kinds[p], k::RParen | k::Ellipsis | k::KwThis) || modifier {
            return false;
        }
        while at!(depth, p) >= d {
            if at!(depth, p) == d && matches!(t.kinds[p], k::Comma | k::Question) {
                // Nothing behind the comma, no optional parameter.
                if t.kinds[p] == k::Question || t.kinds[p + 1] != k::RParen {
                    return false;
                }
            }
            p += 1;
        }
        // Nor does it have a return type.
        t.kinds[p + 1] != k::Colon
    }
}

/// The nearest token in `from..i` that stands at depth `d` or less.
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
/// `ends` by hand, where nesting gets much deeper within a few tokens.
#[cold]
#[inline(never)]
unsafe fn steep(r: *const u8, dl: *const u8, spans: *mut u8, i: usize) {
    unsafe {
        let level = |j: usize| *r.add(2 * j + 1) & 15;
        for a in i..i + 32 {
            let d = at!(dl, a);
            let bound = 14 - (*r.add(2 * a + 1) >> 4);
            let end = (1..=WINDOW).find(|&k| {
                let front = at!(dl, a + k - 1);
                front < d || front == d && level(a + k) <= bound
            });
            *spans.add(a) = end.unwrap_or(0) as u8;
        }
    }
}

/// The step: the frame's state and the token's class give the role, the state that goes on in this frame and, if the
/// token opens one, the state of the frame below. All tokens write both; what is not needed is overwritten unseen.
/// `q` is the base plus the token's number, `q2` the base plus twice that.
#[inline(always)]
unsafe fn step(b: *mut u8, q: *mut u8, q2: *mut u8, stream: usize, u: usize) {
    unsafe {
        let depth = *q.add(D + u).sub(1) as usize;
        let class = *q.add(C + u) as usize;
        let slot = b.add(SLOTS + stream * SLOT + 2 * depth);
        let state = slot.cast::<u16>().read_unaligned() as usize;
        let e = *b.add(TABLE).cast::<u64>().add(state * UNIT + class);
        slot.cast::<u32>().write_unaligned(e as u32);
        q2.add(R + 2 * u).cast::<u16>().write_unaligned((e >> 32) as u16);
    }
}
macro_rules! streams {
    ($name:ident $($q:ident $j:literal)+) => {
        #[inline(never)]
        unsafe fn $name(b: *mut u8, from: &[usize; STREAMS], count: usize) {
            unsafe {
                $(let mut $q = from[$j];)+
                for _ in 0..count {
                    $(step(b, b.add($q), b.add(2 * $q), $j, 0);)+
                    $(step(b, b.add($q), b.add(2 * $q), $j, 1);)+
                    $(step(b, b.add($q), b.add(2 * $q), $j, 2);)+
                    $(step(b, b.add($q), b.add(2 * $q), $j, 3);)+
                    $($q += 4;)+
                }
            }
        }
    };
}
streams!(run1 q0 0);
streams!(run2 q0 0 q1 1);
streams!(run3 q0 0 q1 1 q2 2);
streams!(run4 q0 0 q1 1 q2 2 q3 3);
streams!(run5 q0 0 q1 1 q2 2 q3 3 q4 4);
streams!(run6 q0 0 q1 1 q2 2 q3 3 q4 4 q5 5);
streams!(run7 q0 0 q1 1 q2 2 q3 3 q4 4 q5 5 q6 6);
streams!(run8 q0 0 q1 1 q2 2 q3 3 q4 4 q5 5 q6 6 q7 7);

const _: () = assert!(SLOTS + STREAMS * SLOT <= TABLE && SLOT >= 2 * (MAX_DEPTH as usize + 8));
const _: () = assert!(c::COLS % UNIT == 0);

/// For analysis: the table entries a file uses, in order, as `state * COLS + class`.
pub fn entries(auto: &Auto, n: usize) -> Vec<u32> {
    let mut slots = [0u16; 256];
    let mut v = Vec::with_capacity(n + 1);
    slots[0] = auto.m.a.starts[!auto.module as usize];
    let b = auto.arena.0;
    for i in 0..=n {
        // SAFETY: inside the arena.
        let (d, x) = unsafe { (*b.add(D + i).sub(1) as usize, *b.add(C + i) as usize) };
        let s = slots[d] as usize;
        let e = auto.m.a.steps[s][x];
        v.push((s * c::COLS + x) as u32);
        if c::OPENERS.contains(&(x as u8)) {
            slots[d] = e.cont;
            slots[d + 1] = e.next;
        } else {
            slots[d] = e.next;
        }
    }
    v
}
pub fn path(auto: &Auto, state: usize) -> &str {
    &auto.m.a.path[state]
}
/// For people: the name of a class.
pub fn classes(x: u8) -> &'static str {
    c::CLASSES.iter().find(|y| y.1 == x).map_or("?", |y| y.0)
}
impl Auto {
    /// For people: class and depth of a token.
    pub fn lanes(&self, i: usize) -> (u8, u8) {
        // SAFETY: inside the arena.
        unsafe { (*self.arena.0.add(C + i), *self.arena.0.add(D + i)) }
    }
}
