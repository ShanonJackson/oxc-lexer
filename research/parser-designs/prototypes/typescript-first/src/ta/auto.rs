//! A parser for TypeScript and JSX that takes one table step per token.
//!
//! The driver of `../../vpa/src/pda/auto.rs` behind another pre-pass. The passes:
//!
//! 1. `classes`: the class of each token by its kind and its neighbours; brackets and JSX elements counted. SIMD.
//! 2. `words`: contextual keywords, one by one (`words.rs`).
//! 3. `turns`: tokens that depend on line breaks.
//! 4. `angles`: which `<` opens a type list. `arrows`: which `(` the parameters of an arrow function or function type.
//! 5. `frames`: from the right, what only the pre-pass can bracket: `? :`, `case :`, the type behind `as`, the heads of
//!    functions and classes, the type behind `extends`, the return types of arrow functions.
//! 6. `cut`, `automaton`: the automaton over up to eight streams, whose states in front of the cuts are worked out first.
//! 7. `split`, `ends`, `far`: roles, keys, and where the right side of everything ends.
//! 8. `looks`: what the grammar marks (`looks.rs`).
//!
//! Whatever is refused has to be parsed again by recursive descent. Errors in the input are not looked for.
use super::classes::*;
use super::cut::Resets;
use super::r#gen::{ASI, Automaton, CHECK, GRAMMAR, LOOSE, automaton};
use super::kernels;
use super::read::Ast;
use crate::kinds as k;
use crate::angles::ASK;
use crate::roles as r;
use crate::simd::*;
use crate::tape::{Out, Tape};
use oxc_span::Span;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
pub struct Stop(pub usize, pub &'static str);

pub const STREAMS: usize = 8;
pub const MAX_TOKENS: usize = 1 << 19;
const ROOM: usize = MAX_TOKENS + 4096;

// Everything the hot loops touch lies at a fixed distance from one address.
/// Bytes of stack per stream: a state per depth.
pub const SLOT: usize = 448;
pub const SLOTS: usize = 0;
/// Classes.
pub const C: usize = 4096 + 64;
/// Depth behind the token.
pub const D: usize = C + ROOM + 64 * 5;
/// Two bytes per token: raw role, and level | (14 - bound) << 4.
pub const R: usize = (D + ROOM + 64 * 5) & !63;
/// The highest key that does not end what a token opens, plus one.
const L: usize = R + 2 * ROOM + 64 * 5;
const KEYS: usize = L + ROOM + 64 * 5;
const SPAN: usize = KEYS + ROOM + 64 * 5;
pub const TABLE: usize = (SPAN + ROOM + 4095) & !4095;
const HUGE: usize = 1 << 21;

/// Real brackets may nest this deep, with type lists `MAX_LISTS`, with all other frames `MAX_FRAMES`: depths are compared as
/// signed bytes, and a search that finds nothing would leave the lanes.
const MAX_DEPTH: u8 = 100;
const MAX_LISTS: u8 = 110;
pub(super) const MAX_FRAMES: u8 = 120;
/// So few tokens are read one by one without looking for one that fixes the state.
const NEAR: usize = 4;
/// The distances `ends` finds.
pub const K: usize = 12;

/// A state is kept as the distance of its row in cache lines.
pub const ROW: usize = COLS / 8;
const _: () = assert!(COLS.is_multiple_of(8) && ROW % 2 == 1);
/// The raw role of what cannot stand where it does.
const NO: u8 = 255;

pub struct Machine {
    pub a: Automaton,
    /// By state and class: state of this frame, state of the frame a bracket opens, raw role and level.
    pub table: Vec<u64>,
    /// By raw role: the role, the highest level that ends its right side, why it needs a look, and the raw role without that.
    pub role: [u8; 256],
    pub bound: [u8; 256],
    pub why: [u8; 256],
    pub plain: [u8; 256],
    /// The first raw role with a reason.
    pub special: u8,
    /// A raw role for each role.
    pub raw: [u8; 256],
    pub resets: Resets,
}

/// `bound` for roles whose right side ends by the token's own level.
pub const OWN: u8 = 255;

pub fn machine() -> &'static Machine {
    static M: OnceLock<Machine> = OnceLock::new();
    M.get_or_init(|| {
        let mut a = automaton(GRAMMAR);
        // Behind the end of a file another one may follow.
        for row in &mut a.steps {
            let e = &mut row[EOF as usize];
            if e.role != r::ERROR {
                e.next = a.start;
            }
        }
        // `<` at the start of a line may go on with what stands there if that is no type.
        for row in &mut a.steps {
            for c in [LA, LA0, LAG, JLT] {
                row[c as usize].why |= if row[c as usize].why & ASI != 0 { CHECK } else { 0 };
            }
        }
        let a = a;
        assert!(a.steps.len() * ROW <= 1 << 16, "{} states", a.steps.len());
        let kind = |class: u8, role: u8| (role, if role == r::BIN { OWN } else { bound(class, role) });
        let mut raws: Vec<((u8, u8), u8)> = Vec::new();
        for row in &a.steps {
            for (class, e) in row.iter().enumerate().filter(|(_, e)| e.role != r::ERROR) {
                raws.push((kind(class as u8, e.role), e.why));
                raws.push((kind(class as u8, e.role), 0));
            }
        }
        // Set by a second look only
        let late = [
            r::GET, r::SET, r::META, r::IMPORT_CALL, r::DO_WHILE, r::SEMI, r::ARRAY_TGT, r::OBJECT_TGT, r::REST, r::DEFAULT, r::TMAPPED,
        ];
        raws.extend(late.map(|x| ((x, bound(BAD, x)), 0)));
        raws.sort_by_key(|x| (x.1 != 0, *x));
        raws.dedup();
        if raws.len() >= NO as usize {
            let list: Vec<_> = raws.iter().map(|x| format!("{} {} {}", r::NAMES[x.0.0 as usize], x.0.1, x.1)).collect();
            panic!("{} raw roles: {}", raws.len(), list.join(", "));
        }
        let find = |x: ((u8, u8), u8)| raws.iter().position(|y| *y == x).unwrap() as u8;
        let mut m = Machine {
            table: vec![0; a.steps.len() * COLS],
            role: [r::ERROR; 256],
            bound: [0; 256],
            why: [0; 256],
            plain: [NO; 256],
            special: raws.iter().position(|y| y.1 != 0).unwrap() as u8,
            raw: [NO; 256],
            resets: Resets::new(&a, ROW as u16),
            a,
        };
        for (i, &(x, why)) in raws.iter().enumerate() {
            (m.role[i], m.bound[i], m.why[i], m.plain[i]) = (x.0, x.1, why, find((x, 0)));
            if why == 0 && m.raw[x.0 as usize] == NO {
                m.raw[x.0 as usize] = i as u8;
            }
        }
        for (s, row) in m.a.steps.iter().enumerate() {
            for (class, e) in row.iter().enumerate() {
                let class = class as u8;
                let (here, below) = if e.opens { (e.cont, e.next) } else { (e.next, 0) };
                let (raw, x4) = if e.role == r::ERROR {
                    (NO, 0)
                } else {
                    // What closes a frame does so also behind a missing statement.
                    let new = e.why & (ASI | LOOSE) != 0 && level(class, e.role, e.variant) != 0;
                    let level = if new { 1 } else { level(class, e.role, e.variant) };
                    (find((kind(class, e.role), e.why)), level | (14 - bound(class, e.role)) << 4)
                };
                m.table[s * COLS + class as usize] =
                    here as u64 * ROW as u64 | (below as u64 * ROW as u64) << 16 | (raw as u64) << 32 | (x4 as u64) << 40;
            }
        }
        m
    })
}

unsafe extern "C" {
    fn madvise(addr: *mut u8, len: usize, advice: i32) -> i32;
}
/// Memory that is zero at first and lies on huge pages if the system has some.
struct Block(*mut u8, usize);
impl Block {
    fn new(size: usize) -> Self {
        let size = size.next_multiple_of(HUGE);
        let layout = std::alloc::Layout::from_size_align(size, HUGE).unwrap();
        // SAFETY: the layout is not empty; advice on memory of one's own changes no contents.
        unsafe {
            let p = std::alloc::alloc_zeroed(layout);
            assert!(!p.is_null());
            madvise(p, size, 14);
            Self(p, size)
        }
    }
}
impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: allocated in `new` with the same layout.
        unsafe { std::alloc::dealloc(self.0, std::alloc::Layout::from_size_align(self.1, HUGE).unwrap()) }
    }
}

/// Closers of the brackets that are longer than a span can say, see `Ast::closer`.
#[derive(Default)]
pub struct Far {
    pub mask: Vec<u64>,
    pub rank: Vec<u32>,
    pub to: Vec<u32>,
}

/// Masks of a file, 64 tokens each.
#[derive(Default)]
struct Masks {
    look: Vec<u64>,
    less: Vec<u64>,
    turn: Vec<u64>,
    arrow: Vec<u64>,
    event: Vec<u64>,
    open: Vec<u64>,
    close: Vec<u64>,
    none: Vec<u64>,
}

pub struct Ta {
    hot: Block,
    pub m: &'static Machine,
    pub far: Far,
    masks: Masks,
    list: Vec<u32>,
    pub(super) marks: Vec<u32>,
    found: Vec<(u32, u32)>,
    pairs: Vec<(u32, u32)>,
    slots: [u32; 256],
    /// The stacks the streams started with.
    starts: [[u16; 144]; STREAMS],
    /// Streams that had to run again, since the start.
    pub repeated: usize,
    pub looked: usize,
    pub why: Option<Stop>,
    cap: usize,
    count: usize,
}

/// Lanes of the current file.
#[derive(Clone, Copy)]
pub(super) struct Lanes {
    /// Kinds, classes, depth behind each token. All are readable 64 bytes in front of the first one.
    pub k: *const u8,
    pub c: *mut u8,
    pub s: *mut u8,
    pub n: usize,
    /// Words of 64 tokens that hold the tokens and one more.
    pub words: usize,
}

/// Counts events for src/bin/tacount.rs, if built with the feature `count`.
macro_rules! count {
    ($name:expr, $x:expr) => {
        #[cfg(feature = "count")]
        {
            *crate::vt::COUNTS.lock().unwrap().entry(($name, $x as u32)).or_default() += 1;
        }
    };
}
macro_rules! at { ($p:expr, $i:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) } } }; }
macro_rules! put { ($p:expr, $i:expr, $v:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) = $v } } }; }
pub(super) use {at, count, put};

pub const PASSES: [&str; 12] =
    ["classes", "words", "turns", "angles", "arrows", "frames", "cut", "automaton", "split", "ends", "far", "looks"];

/// What a name becomes by the token behind it, by kind from `RBrace` on.
static NEXT: [u8; 16] = {
    let mut t = [0; 16];
    t[(k::Colon - k::RBrace) as usize] = IDC;
    t[(k::Arrow - k::RBrace) as usize] = IDA;
    t[(k::LParen - k::RBrace) as usize] = IDP;
    t[(k::Lt - k::RBrace) as usize] = IDP;
    t
};
/// Whether a list that a token follows is one in any case, by its kind.
static SURE: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = (crate::angles::FOLLOW[i] == 1) as u8;
        i += 1;
    }
    t
};
/// All bits of the bytes of `x` in `from..=to`.
#[inline(always)]
fn within(x: V, from: u8, to: u8) -> V {
    let y = sub(x, b(from));
    eq(min(y, b(to - from)), y)
}
/// Whether a class is in a set, for 32 tokens.
#[inline(always)]
pub(super) fn is_in(set: &[u8; 16], c: V) -> V {
    let r = rect(set, &HALVES, c);
    xor(eq(r, zero()), b(0xFF))
}

/// Whether nothing or one blank stands between tokens `j` and `j + 1`.
#[inline(always)]
pub(super) unsafe fn close(t: &Tape, j: usize) -> bool {
    unsafe {
        // The end of one and the start of the next lie next to each other.
        let p = t.spans.as_ptr().add(j).cast::<u8>().add(4).cast::<u64>().read_unaligned();
        let (end, start) = (p as u32, (p >> 32) as u32);
        start.wrapping_sub(end) <= (*t.src.as_ptr().add(end as usize) == b' ') as u32
    }
}
/// Whether a line ends between tokens `j` and `j + 1`.
#[inline(always)]
pub(super) unsafe fn breaks(t: &Tape, j: usize) -> bool {
    const { assert!(std::mem::offset_of!(Span, start) == 0 && std::mem::offset_of!(Span, end) == 4 && size_of::<Span>() == 8) };
    unsafe {
        // The end of one and the start of the next lie next to each other.
        let p = t.spans.as_ptr().add(j).cast::<u8>().add(4).cast::<u64>().read_unaligned();
        let (end, start) = (p as u32 as usize, (p >> 32) as usize);
        let gap = start.wrapping_sub(end);
        let text = t.src.as_ptr().add(end).cast::<u64>().read_unaligned();
        let x = text ^ 0x0A0A_0A0A_0A0A_0A0A;
        let hit = x.wrapping_sub(0x0101_0101_0101_0101) & !x & 0x8080_8080_8080_8080;
        let found = ((hit.trailing_zeros() / 8) as usize) < gap.min(8);
        let plain = (gap == 0) | (gap == 1) & (text as u8 == b' ');
        if unlikely(!(found | plain)) {
            return breaks_slow(t, j + 1);
        }
        found
    }
}
#[inline(never)]
fn breaks_slow(t: &Tape, i: usize) -> bool {
    let (a, e) = (t.spans[i - 1].end as usize, t.spans[i].start as usize);
    let s = &t.src[a..e];
    s.iter().enumerate().any(|(j, &c)| c == b'\n' || c == b'\r' || (c == 0xE2 && s[j + 1] == 0x80 && matches!(s[j + 2], 0xA8 | 0xA9)))
}

impl Default for Ta {
    fn default() -> Self {
        let m = machine();
        let hot = Block::new(TABLE + m.table.len() * 8);
        // SAFETY: the table fits behind the lanes.
        unsafe { hot.0.add(TABLE).cast::<u64>().copy_from_nonoverlapping(m.table.as_ptr(), m.table.len()) };
        Self {
            hot,
            m,
            far: Far::default(),
            masks: Masks::default(),
            list: Vec::new(),
            marks: Vec::new(),
            found: Vec::new(),
            pairs: Vec::new(),
            slots: [0; 256],
            starts: [[0; 144]; STREAMS],
            repeated: 0,
            looked: 0,
            why: None,
            cap: 0,
            count: 0,
        }
    }
}

impl Ta {
    pub fn reserve(&mut self, n: usize) {
        if self.cap > n {
            return;
        }
        self.cap = n + 1;
        let words = n / 64 + 4;
        let m = &mut self.masks;
        for v in [&mut m.look, &mut m.less, &mut m.turn, &mut m.arrow, &mut m.event, &mut m.open, &mut m.close, &mut m.none, &mut self.far.mask] {
            v.resize(words, 0);
        }
        self.far.rank.resize(words, 0);
        for v in [&mut self.list, &mut self.marks, &mut self.far.to] {
            v.resize(n + 144, 0);
        }
        self.pairs.resize(n + 1, (0, 0));
    }
    /// First entry of the table that some parse has overwritten, for tests.
    pub fn damaged(&self) -> Option<usize> {
        // SAFETY: the table fits behind the lanes.
        let now = unsafe { std::slice::from_raw_parts(self.hot.0.add(TABLE).cast::<u64>(), self.m.table.len()) };
        (0..now.len()).find(|&i| now[i] != self.m.table[i])
    }
    /// The tree of the last file that was accepted.
    pub fn ast<'a>(&'a self, t: &'a Tape<'a>, role: *const u8) -> Ast<'a> {
        let h = self.hot.0;
        // SAFETY: inside the block.
        unsafe { Ast { t, m: self.m, role, class: h.add(C), depth: h.add(D), key: h.add(KEYS), span: h.add(SPAN), far: &self.far } }
    }

    // ---- 1. classes and depth

    #[inline(never)]
    unsafe fn classes(&mut self, l: Lanes, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let (mut run, mut deepest) = (zero(), zero());
            for w in 0..l.words {
                let (mut look, mut less, mut turn, mut arrow, mut event) = (0u64, 0u64, 0u64, 0u64, 0u64);
                for half in 0..2 {
                    let i = w * 64 + half * 32;
                    let x = ld(l.k.add(i));
                    let xb = ldu(l.k.add(i).sub(1));
                    let xa = ldu(l.k.add(i + 1));
                    let mut c = lut_kind(&KC, x);

                    // Closers, separators, `=` and comparisons show that most of the words before them are names.
                    let openers = eq(and(xa, b(0x39)), b(0x20));
                    let ended = andnot(openers, within(xa, k::RBrace, k::EqEqEq));
                    let tight = andnot(eq(xa, b(k::Lt)), ended);
                    let paren = eq(xa, b(k::LParen));
                    // Words from `LOOK` on have the top bit.
                    let name = and(tight, or(c, within(c, FN, EXTENDS)));
                    let name = or(name, and(paren, within(c, STATIC, ASYNC)));
                    c = sel(c, b(ID), name);
                    // Words behind a dot are names of members.
                    let dot = or(eq(xb, b(k::Dot)), eq(xb, b(k::OptionalChain)));
                    c = sel(c, b(PRIV), and(or(x, eq(c, b(ID))), dot));
                    // Names by what follows
                    let xaa = ldu(l.k.add(i + 2));
                    let next = lut_low(&NEXT, sub(xa, b(k::RBrace)));
                    let next = or(next, and(and(eq(xa, b(k::Question)), eq(xaa, b(k::Colon))), b(IDC)));
                    c = sel(c, next, and(within(c, ID, FROM), gt(next, zero())));

                    // `[]`, `[a: T]`, `[a in T]`
                    let nameish = or(eq(xa, b(k::Ident)), eq(max(xa, b(k::KwLet)), xa));
                    let more = or(
                        and(eq(xa, b(k::RBracket)), b(LBE - LB)),
                        and(nameish, or(and(eq(xaa, b(k::Colon)), b(LBI - LB)), and(eq(xaa, b(k::KwIn)), b(LBM - LB)))),
                    );
                    c = add(c, and(eq(x, b(k::LBracket)), more));
                    // `a?: T`, `a?)`
                    c = sel(c, b(QM), and(eq(x, b(k::Question)), tight));
                    if t.jsx {
                        c = sel(c, b(JCL), and(eq(x, b(k::JsxLt)), eq(xa, b(k::Slash))));
                    }
                    sv(l.c.add(i), c);

                    let closes = and(gt(b(COLC), c), gt(c, zero()));
                    let opens = and(gt(c, b(LP - 1)), gt(b(QUES), c));
                    let d = sum(sub(closes, opens), &mut run);
                    deepest = max(deepest, d);
                    sv(l.s.add(i), d);

                    let arrows = eq(x, b(k::Arrow));
                    let call = eq(xb, b(k::RParen));
                    let shift = half * 32;
                    look |= (bits(c) as u64) << shift;
                    less |= (bits(eq(x, b(k::Lt))) as u64) << shift;
                    turn |= (bits(andnot(ended, is_in(&TURN, and(c, b(127))))) as u64) << shift;
                    arrow |= (bits(and(arrows, call)) as u64) << shift;
                    event |= (bits(or(within(c, QUES, CASE), andnot(call, arrows))) as u64) << shift;
                }
                *self.masks.look.get_unchecked_mut(w) = look;
                *self.masks.less.get_unchecked_mut(w) = less;
                *self.masks.turn.get_unchecked_mut(w) = turn;
                *self.masks.arrow.get_unchecked_mut(w) = arrow;
                *self.masks.event.get_unchecked_mut(w) = event;
            }
            put!(l.c.sub(1), 0, SEMI);
            put!(l.c.sub(2), 0, SEMI);
            // A closer too many shows as a depth of 255.
            if mask(eq(max(deepest, b(MAX_DEPTH)), deepest)) != 0 || at!(l.s, l.n - 1) != 0 {
                return Err(Stop(0, "brackets"));
            }
            for j in 0..4 {
                sv(l.s.add(l.n + 32 * j), zero());
                sv(l.c.add(l.n + 32 * j), zero());
            }
            let keep = (1u64 << (l.n % 64)) - 1;
            let m = &mut self.masks;
            for v in [&mut m.look, &mut m.less, &mut m.turn, &mut m.arrow, &mut m.event] {
                v[l.words - 1] &= keep;
            }
            Ok(())
        }
    }

    // ---- 2. contextual keywords

    #[inline(never)]
    unsafe fn words(&mut self, l: Lanes, t: &Tape) {
        unsafe {
            let list = self.list.as_mut_ptr();
            let count = flatten_sparse(&self.masks.look[..l.words], list);
            let events = self.masks.event.as_mut_ptr();
            for e in 0..count {
                let i = at!(list, e) as usize;
                count!("word", at!(l.k, i));
                let group = at!(l.c, i);
                let mut c = super::words::quick(&l, t, i, group);
                if unlikely(c >= LOOK) {
                    // A word before this one may have settled it.
                    if group < LOOK {
                        continue;
                    }
                    count!("word slow", at!(l.k, i));
                    c = super::words::resolve(&l, t, i);
                }
                put!(l.c, i, c);
                *events.add(i / 64) |= ((c == ASTYPE) as u64) << (i % 64);
            }
        }
    }

    // ---- 3. line breaks

    /// `return`, `yield` and `[`, where hardly ever a line breaks; and the few that need more than that.
    #[inline(never)]
    unsafe fn turns(&mut self, l: Lanes, t: &Tape) {
        unsafe {
            let list = self.list.as_mut_ptr();
            // Nothing stands in front of the first token.
            let first = at!(l.c, 0);
            self.masks.turn[0] &= !((first == LB || first == INCDEC) as u64);
            let count = flatten_sparse(&self.masks.turn[..l.words], list);
            for e in 0..count {
                let i = at!(list, e) as usize;
                let c = at!(l.c, i);
                count!("turn", c);
                // Behind the token, for `[` in front of it
                if likely(close(t, i - (c == LB) as usize) & (c < INCDEC)) {
                    continue;
                }
                Self::turn(&l, t, i, c);
            }
        }
    }
    #[inline(never)]
    unsafe fn turn(l: &Lanes, t: &Tape, i: usize, c: u8) {
        unsafe {
            let nl = breaks(t, i - (c == LB || c == INCDEC) as usize);
            let new = match c {
                RETURN => RET0,
                YIELD => YIELD0,
                LB => LB0,
                INCDEC => INC0,
                _ => {
                    if !nl && at!(l.c, i + 1) >= ID && at!(l.c, i + 1) <= FROM {
                        put!(l.c, i + 1, LBL);
                    }
                    c
                }
            };
            put!(l.c, i, if nl { new } else { c });
        }
    }

    // ---- 4. type lists

    #[inline(never)]
    unsafe fn angles(&mut self, l: Lanes, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let list = self.list.as_mut_ptr();
            let count = flatten_sparse(&self.masks.less[..l.words], list);
            // Pairs go over the list from the front, which has been read by then.
            let mut pairs = 0;
            // Nothing is compared with what follows a list: `<A><B>x`.
            let mut last = 0;
            // The place behind the last list
            let mut after = 0;
            for e in 0..count {
                let i = at!(list, e) as usize;
                let mut c = Self::closer(&l, i);
                if unlikely(c == ASK) {
                    self.found.clear();
                    c = crate::angles::at(t, i, if i < last { i } else { after }, &mut self.found);
                    count!("angle slow", 0);
                    for &(j, _) in self.found.iter().filter(|x| x.1 == 0) {
                        put!(l.c, j as usize, if at!(l.k, j as usize + 1) == k::Gt { ID } else { MOD });
                    }
                }
                if c == 0 {
                    continue;
                }
                // Inside of a list not everything is a type: `{ [a<b>-1]: c }`.
                let next = at!(l.k, c + 1);
                if next == k::Gt {
                    // Another list may end behind this one: the innermost one that has not ended.
                    let mut e = pairs;
                    while e > 0 && at!(self.pairs.as_ptr(), e - 1).1 as usize <= c {
                        e -= 1;
                    }
                    let inside = e > 0 && at!(self.pairs.as_ptr(), e - 1).1 as usize == c + 1;
                    if unlikely(!inside) && !crate::angles::accept(t, i, c, after) {
                        continue;
                    }
                } else if unlikely(SURE[next as usize] == 0) && !crate::angles::accept(t, i, c, after) {
                    continue;
                }
                last = last.max(c);
                after = last + 1;
                put!(self.pairs.as_mut_ptr(), pairs, (i as u32, c as u32));
                pairs += 1;
            }
            if pairs == 0 {
                return Ok(());
            }
            for e in 0..pairs {
                let (o, c) = at!(self.pairs.as_ptr(), e);
                // Behind a type, a list on a new line starts another signature or statement.
                let new = o > 0 && !close(t, o as usize - 1) && breaks(t, o as usize - 1);
                put!(l.c, o as usize, if new { LA0 } else { LA });
                put!(l.c, c as usize, RA);
            }
            // The lists are brackets from here on.
            let (mut run, mut deepest) = (zero(), zero());
            for j in 0..l.words * 2 {
                let (c, p) = (ld(l.c.add(32 * j)), l.s.add(32 * j));
                let opens = or(eq(c, b(LA)), eq(c, b(LA0)));
                let d = add(ld(p), sum(sub(eq(c, b(RA)), opens), &mut run));
                deepest = max(deepest, d);
                sv(p, d);
            }
            if mask(eq(max(deepest, b(MAX_LISTS)), deepest)) != 0 {
                return Err(Stop(0, "type lists too deep"));
            }
            Ok(())
        }
    }
    /// The closer of the list that `<` at `i` would open, going by the tokens outside of all brackets inside of it: 0 if it is
    /// none, `ASK` if it takes a closer look.
    #[inline(always)]
    unsafe fn closer(l: &Lanes, i: usize) -> usize {
        unsafe {
            let d = b(at!(l.s, i));
            let mut run = zero();
            let mut mods = 0;
            let mut j = i + 1;
            loop {
                let same = eq(ld(l.s.add(j).sub(1)), d);
                let (x, c) = (ld(l.k.add(j)), ld(l.c.add(j)));
                let (less, more) = (eq(x, b(k::Lt)), eq(x, b(k::Gt)));
                let plain = or(andnot(eq(x, b(k::RegExp)), is_in(&IN_LIST, c)), or(less, more));
                // -1 for each `<`, 1 for each `>`
                let depth = sum(and(same, sub(less, more)), &mut run);
                let end = mask(and(same, eq(depth, b(1))));
                let bad = mask(andnot(plain, same));
                let before = end ^ end.wrapping_sub(1);
                if likely(bad & before == 0) {
                    // `const T`, `in T`
                    mods |= mask(and(same, or(eq(c, b(VAR)), eq(c, b(IN))))) & before;
                    if likely(end != 0) {
                        let c = j + end.trailing_zeros() as usize;
                        if unlikely(mods != 0) {
                            return Self::modifiers(l, i, c);
                        }
                        return if c == i + 1 { 0 } else { c };
                    }
                    j += 32;
                    if j > l.n {
                        return 0;
                    }
                    continue;
                }
                let x = at!(l.c, j + bad.trailing_zeros() as usize);
                return if matches!(x, QUES | QM | COLON | ADD) { ASK } else { 0 };
            }
        }
    }
    /// `const`, `in` and `out` in front of type parameters. If all of them stand where a parameter starts, it is a list; if one
    /// does not, such as in `a < b in c > d` or in front of the next statement, it is none.
    #[cold]
    unsafe fn modifiers(l: &Lanes, i: usize, c: usize) -> usize {
        unsafe {
            let d = at!(l.s, i);
            let here = |j: &usize| at!(l.s, j - 1) == d && matches!(at!(l.c, *j), VAR | IN);
            if !(i + 1..c).filter(here).all(|j| matches!(at!(l.k, j - 1), k::Lt | k::Comma | k::KwConst | k::KwIn | k::KwOut)) {
                return 0;
            }
            for j in (i + 1..c).filter(here) {
                put!(l.c, j, if c == i + 2 { ID } else { MOD });
            }
            c
        }
    }
    // ---- 5. arrow functions

    /// `) =>`: marks what opens the parameters. Those that may have a return type go to the other events.
    #[inline(never)]
    unsafe fn arrows(&mut self, l: Lanes) {
        unsafe {
            let list = self.list.as_mut_ptr();
            let count = flatten_sparse(&self.masks.arrow[..l.words], list);
            let events = self.masks.event.as_mut_ptr();
            for e in 0..count {
                let i = at!(list, e) as usize;
                let o = opener_from(l.s, 0, i - 1, at!(l.s, i - 1)).unwrap_or(0);
                super::frames::params(&l, o);
                let (p, q) = (*l.c.add(o).sub(1), *l.c.add(o).sub(2));
                // The last two: `(a): keyof (B | C) => d`, `(a): typeof import("b") => c`
                let typed = matches!(p, COLON | BOR | BAND | DOT | IS | TOPW | IMPORT) && q != IDC && q != QM;
                *events.add(i / 64) |= (typed as u64) << (i % 64);
            }
        }
    }

    // ---- 6. the automaton

    /// Runs the automaton over `n` tokens.
    #[inline(always)]
    unsafe fn run(&mut self, n: usize, mark: &mut dyn FnMut(usize)) {
        unsafe {
            let hot = self.hot.0;
            *hot.add(SLOTS).cast::<u16>() = self.m.a.start * ROW as u16;
            // Another stream saves less with each that is there, and costs a cut of some 500 cycles.
            let streams = match n {
                0..200 => 1,
                200..600 => 2,
                600..2000 => 4,
                2000..6000 => 6,
                _ => 8,
            };
            let each = n / streams / 4 * 4;
            for j in 1..streams {
                self.resolve((j - 1) * each, j * each, j);
            }
            mark(7);
            let mut from = [0usize; STREAMS];
            for (j, p) in from.iter_mut().enumerate().take(streams) {
                *p = j * each;
            }
            kernels::RUN[streams - 1](hot, &from, each / 4);
            self.check(streams, each);
            for i in streams * each..n {
                kernels::one(hot, streams - 1, i);
            }
            mark(8);
        }
    }

    /// Fills the stack of stream `j` with what a run from the start would have there in front of token `p`. The stack of
    /// the stream before it, which starts at token `last`, is known.
    #[inline(always)]
    unsafe fn resolve(&mut self, last: usize, p: usize, j: usize) {
        unsafe {
            let hot = self.hot.0;
            let (cl, dl) = (hot.add(C), hot.add(D));
            let slots = hot.add(SLOTS + j * SLOT).cast::<u16>();
            let known = hot.add(SLOTS + (j - 1) * SLOT).cast::<u16>();
            let table = hot.add(TABLE).cast::<u64>();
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
                let q = self.walk(cl, dl, table, s, from, o, d as u8);
                let e = *table.add(q * 8 + at!(cl, o) as usize);
                *slots.add(d) = e as u16;
                s = (e >> 16) as u16 as usize;
                from = o + 1;
            }
            *slots.add(deep) = self.walk(cl, dl, table, s, from, p, deep as u8) as u16;
            let mut at = 0;
            while at <= deep {
                sv(self.starts.as_mut_ptr().add(j).cast::<u8>().add(2 * at), ld(slots.add(at).cast()));
                at += 16;
            }
        }
    }

    /// The state in front of token `to` if it is `s` in front of token `from`; both stand at depth `d` of one bracket.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn walk(&self, cl: *const u8, dl: *const u8, table: *const u64, s: usize, from: usize, to: usize, d: u8) -> usize {
        unsafe {
            let resets = &self.m.resets;
            let mut id = *resets.of.get_unchecked(s / ROW) as usize;
            let (mut i, mut s) = (from, s);
            // Behind the last token that fixes the state it is known.
            while to - i > NEAR && id != 0 {
                let reset = resets.tables.get_unchecked(id);
                id = reset.none as usize;
                let mut end = to;
                while end > i {
                    let v = ld(cl.add(end).sub(32));
                    let front = ld(cl.add(end).sub(33));
                    // A bracket stands at the same depth, but the frame does not go on behind it.
                    let same = and(eq(ld(dl.add(end).sub(33)), b(d)), eq(ld(dl.add(end).sub(32)), b(d)));
                    let closer = or(eq(front, b(RC)), eq(front, b(RP)));
                    let row = lut16(&HALVES, and(_mm256_srli_epi16::<4>(v), b(15)));
                    let set = or(lut16(&reset.alone, v), and(lut16(&reset.behind, v), closer));
                    let m = mask(andnot(eq(and(set, row), zero()), same));
                    if m != 0 {
                        let j = end as isize - 1 - m.leading_zeros() as isize;
                        if j >= i as isize {
                            let x = at!(cl, j as usize) as usize;
                            i = j as usize + 1;
                            s = *reset.to.get_unchecked(x) as usize;
                            id = *reset.then.get_unchecked(x) as usize;
                        }
                        break;
                    }
                    end = end.saturating_sub(32);
                }
            }
            while i < to {
                s = *table.add(s * 8 + at!(cl, i) as usize) as u16 as usize;
                i = if at!(dl, i) > d { behind(dl, i + 1, d) } else { i + 1 };
            }
            s
        }
    }

    /// Whether each stream ended with the stack that the next one started with; if not, that one runs again from there. So
    /// nothing depends on `resolve` being right.
    #[inline(never)]
    unsafe fn check(&mut self, streams: usize, each: usize) {
        unsafe {
            let hot = self.hot.0;
            for j in 1..streams {
                let deep = at!(hot, D + j * each - 1) as usize;
                let end = hot.add(SLOTS + (j - 1) * SLOT);
                let start = self.starts.as_ptr().add(j).cast::<u8>();
                let mut at = 0;
                let mut same = true;
                while at < 2 * (deep + 1) {
                    let m = mask(eq(ld(end.add(at)), ld(start.add(at))));
                    let left = 2 * (deep + 1) - at;
                    same &= (!m).trailing_zeros() as usize >= left.min(32);
                    at += 32;
                }
                if unlikely(!same) {
                    self.repeated += 1;
                    hot.add(SLOTS + j * SLOT).copy_from_nonoverlapping(end, 2 * (deep + 1));
                    for i in j * each..(j + 1) * each {
                        kernels::one(hot, j, i);
                    }
                }
            }
        }
    }

    // ---- 7. roles, keys, ends

    /// Splits what the automaton wrote into roles, keys and limits, and settles the marked ones.
    #[inline(never)]
    unsafe fn split(&mut self, l: Lanes, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        unsafe {
            const HIGH: [u8; 16] = [0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 240];
            const TOP: [u8; 16] = [15, 31, 47, 63, 79, 95, 111, 127, 143, 159, 175, 191, 207, 223, 239, 255];
            const EVEN: [u8; 16] = [0, 2, 4, 6, 8, 10, 12, 14, 1, 3, 5, 7, 9, 11, 13, 15];
            let hot = self.hot.0;
            let (key, role) = (hot.add(KEYS), out.role.as_mut_ptr());
            let special = b(self.m.special);
            let mut deepest = zero();
            let halves = row(EVEN.as_ptr());
            // Behind the end the lane still holds something older.
            for j in 0..4 {
                sv(hot.add(R + 2 * (l.n + 1) + 32 * j), zero());
            }
            for w in 0..l.words {
                let (mut open, mut close, mut event) = (0u64, 0u64, 0u64);
                for half in 0..2 {
                    let i = 64 * w + 32 * half;
                    let p = hot.add(R + 2 * i);
                    let (r0, r1) = (shuf(ld(p), halves), shuf(ld(p.add(32)), halves));
                    let r = _mm256_permute4x64_epi64::<0xD8>(_mm256_unpacklo_epi64(r0, r1));
                    let x = _mm256_permute4x64_epi64::<0xD8>(_mm256_unpackhi_epi64(r0, r1));
                    let (front, behind) = (ld(l.s.add(i).sub(1)), ld(l.s.add(i)));
                    let c = ld(l.c.add(i));
                    deepest = max(deepest, behind);
                    // The head of `class {` is empty, which is the only such bracket.
                    let behind = max(behind, and(add(front, b(1)), eq(c, b(CLASS))));
                    sv(role.add(i), r);
                    sv(key.add(i), or(lut16(&HIGH, front), and(x, b(15))));
                    sv(hot.add(L + i), sub(lut16(&TOP, behind), and(_mm256_srli_epi16::<4>(x), b(15))));
                    let opens = or(and(gt(c, b(LP - 1)), gt(b(COLF), c)), eq(c, b(CASE)));
                    let closes = and(gt(b(LP), c), gt(c, zero()));
                    open |= (bits(opens) as u64) << (32 * half);
                    close |= (bits(closes) as u64) << (32 * half);
                    event |= (bits(eq(max(r, special), r)) as u64) << (32 * half);
                }
                *self.masks.open.get_unchecked_mut(w) = open;
                *self.masks.close.get_unchecked_mut(w) = close;
                *self.masks.event.get_unchecked_mut(w) = event;
            }
            // The frames of the pre-pass have added to what `classes` has checked.
            if mask(gt(zero(), deepest)) != 0 || mask(gt(deepest, b(127 - 7))) != 0 {
                return Err(Stop(0, "too deep"));
            }
            if l.n % 64 != 63 {
                self.masks.event[l.words - 1] &= (2u64 << (l.n % 64)) - 1;
            }
            let list = self.list.as_mut_ptr();
            let count = flatten_sparse(&self.masks.event[..l.words], list);
            let marks = self.marks.as_mut_ptr();
            let mut kept = 0;
            for e in 0..count {
                let i = at!(list, e) as usize;
                let raw = at!(role, i) as usize;
                if unlikely(raw == NO as usize) {
                    return Err(Stop(i, "no such step"));
                }
                put!(role, i, self.m.plain[raw]);
                let why = self.m.why[raw];
                let mut late = why & (CHECK | LOOSE);
                if why & ASI != 0 {
                    // `get x` looks like two names.
                    let two = i > 0 && self.m.role[at!(role, i - 1) as usize] == r::KEY;
                    if unlikely(two || i == 0 || !breaks(t, i - 1)) {
                        late |= ASI;
                    }
                }
                put!(marks, kept, i as u32 | (late as u32) << 28);
                kept += (late != 0) as usize;
            }
            self.count = kept;
            let end = (l.n + 1).next_multiple_of(32);
            for j in 0..5 {
                sv(key.add(end + 32 * j), zero());
                sv(l.s.add(end + 32 * j), zero());
            }
            Ok(())
        }
    }

    /// Distances to the ends of what the tokens open.
    #[inline(never)]
    unsafe fn ends(&mut self, l: Lanes) {
        unsafe {
            let hot = self.hot.0;
            let (key, span) = (hot.add(KEYS), hot.add(SPAN));
            for w in 0..l.words {
                let mut none = 0u64;
                for half in 0..2 {
                    let i = 64 * w + 32 * half;
                    // Differences of keys are right unless the depth rises by 8 inside the window. It rises by one per
                    // token at most, so that shows as a rise of 6 at a distance of 10.
                    let rise = mask(gt(sub(ld(l.s.add(i + 10)), ld(l.s.add(i))), b(5)));
                    let d = ends::<K>(key.add(i), ld(hot.add(L + i)));
                    sv(span.add(i), d);
                    let mut far = bits(eq(d, zero()));
                    if unlikely(rise != 0) {
                        far = steep(l.s, key, hot.add(L), span, i);
                    }
                    none |= (far as u64) << (32 * half);
                }
                *self.masks.none.get_unchecked_mut(w) = none;
            }
        }
    }

    /// Closers of the brackets that are longer than a span can say.
    #[inline(never)]
    unsafe fn far(&mut self, l: Lanes) {
        unsafe {
            let m = &self.masks;
            let (masks, rank) = (self.far.mask.as_mut_ptr(), self.far.rank.as_mut_ptr());
            let list = self.list.as_mut_ptr();
            let (mut before, mut carry, mut total) = (0u64, false, 0u32);
            let mut out = list;
            for w in 0..l.words {
                let (open, close, none) = (*m.open.get_unchecked(w), *m.close.get_unchecked(w), *m.none.get_unchecked(w));
                // Behind an opener with a span, a carry runs to the next bracket. If that is a closer, the pair is done.
                let near = open & !none;
                let run = !(open | close);
                let start = near << 1 | before >> 63;
                before = near;
                let (sum, c1) = start.overflowing_add(run);
                let (sum, c2) = sum.overflowing_add(carry as u64);
                carry = c1 | c2;
                let mut m = close & !(sum & !run) | open & none;
                *masks.add(w) = m;
                *rank.add(w) = total;
                total += m.count_ones();
                let at = (64 * w) as u32;
                let end = out.add(m.count_ones() as usize);
                loop {
                    // Eight at once are enough for 87 of 100 words; four would be for 45.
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
            // Every event leaves its number at the depth of its frame and writes its position for the one it finds there. A
            // closer finds its opener that way. What an opener finds is a closer, whose place nobody reads. The last token
            // of a type behind `as` may close two frames at once; the bracket is the inner one.
            self.slots = [self.far.to.len() as u32 - 1; 256];
            let slots = self.slots.as_mut_ptr();
            let to = self.far.to.as_mut_ptr();
            for e in 0..total {
                let i = *list.add(e as usize) as usize;
                let q = l.s.add(i);
                let front = *q.sub(1);
                let slot = slots.add((front - (*q < front) as u8) as usize);
                *to.add(*slot as usize) = i as u32;
                *slot = e;
            }
        }
    }

    // ---- all

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_timed(t, out, &mut |_| {})
    }

    #[inline(always)]
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        assert!(t.kinds.len() >= t.n + 8 && t.spans.len() >= t.n + 8 && out.role.len() >= t.n + 64);
        if t.n >= MAX_TOKENS {
            return Err(Stop(0, "too long"));
        }
        if !t.module {
            return Err(Stop(0, "script"));
        }
        if t.n == 0 {
            return Ok(());
        }
        self.reserve(t.n);
        // SAFETY: the lanes have room for `MAX_TOKENS`, the lists for a position per token.
        unsafe {
            let l = Lanes { k: t.padded_kinds(), c: self.hot.0.add(C), s: self.hot.0.add(D), n: t.n, words: t.n / 64 + 1 };
            mark(0);
            self.classes(l, t)?;
            mark(1);
            self.words(l, t);
            mark(2);
            self.turns(l, t);
            mark(3);
            self.angles(l, t)?;
            mark(4);
            self.arrows(l);
            mark(5);
            let count = flatten_sparse(&self.masks.event[..l.words], self.list.as_mut_ptr());
            super::frames::frames(&l, t, &self.list[..count])?;
            mark(6);
            self.run(t.n + 1, mark);
            self.split(l, t, out)?;
            mark(9);
            self.ends(l);
            mark(10);
            self.far(l);
            mark(11);
            self.looked += self.count;
            if self.count != 0 {
                super::looks::looks(&self.ast(t, out.role.as_ptr()), self.hot.0.add(KEYS), out.role.as_mut_ptr(), &self.marks[..self.count])?;
            }
            mark(12);
        }
        Ok(())
    }

    /// Rewrites raw roles as roles and adds the links that recursive descent stores, for comparisons.
    pub fn finish(&mut self, t: &Tape, out: &mut Out) {
        let mut links = vec![0u32; t.n];
        {
            let a = self.ast(t, out.role.as_ptr());
            for (i, link) in links.iter_mut().enumerate() {
                if r::LEAN_LINK[a.role(i) as usize] {
                    *link = a.link(i) as u32;
                }
            }
        }
        for i in 0..t.n {
            out.role[i] = self.m.role[out.role[i] as usize];
            out.link[i] = links[i];
        }
    }
}

/// Ends of everything as a next-smaller-value problem in one byte per token, see ../../vpa/src/cascade.rs. `lim` holds the
/// highest key that ends what a token opens, plus one.
#[inline(always)]
unsafe fn ends<const K: usize>(key: *const u8, lim: V) -> V {
    unsafe {
        let mut best = zero();
        let mut k = K;
        while k > 0 {
            // `lim - key` is positive where the token at distance `k` ends it.
            let t = _mm256_sub_epi8(lim, ld(key.add(k)));
            best = _mm256_max_epi8(best, _mm256_sign_epi8(b((K + 1 - k) as u8), t));
            k -= 1;
        }
        // 0 stays 0, K + 1 - k becomes k
        let far = eq(best, zero());
        andnot(far, sub(b((K + 1) as u8), best))
    }
}

/// `ends` by hand, where nesting gets much deeper within a few tokens. Returns which tokens stay without a span.
#[cold]
#[inline(never)]
unsafe fn steep(depth: *const u8, key: *const u8, limits: *const u8, span: *mut u8, i: usize) -> u32 {
    unsafe {
        let mut none = 0;
        for a in i..i + 32 {
            let d = at!(depth, a);
            // The limit is 16 times the depth plus 15 minus something below 16.
            let bound = at!(limits, a).wrapping_sub(d << 4);
            let end = (1..=K).find(|&j| {
                let front = at!(depth, a + j - 1);
                front < d || front == d && at!(key, a + j) & 15 < bound
            });
            *span.add(a) = end.unwrap_or(0) as u8;
            none |= (end.is_none() as u32) << (a - i);
        }
        none
    }
}

/// The nearest token in `from..i` in front of which the depth is `d` or less.
#[inline(always)]
pub(super) unsafe fn opener_from(depth: *const u8, from: usize, i: usize, d: u8) -> Option<usize> {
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
/// One past the first token from `i` on behind which the depth is `d` or less.
#[inline(always)]
pub(super) unsafe fn behind(depth: *const u8, mut i: usize, d: u8) -> usize {
    unsafe {
        loop {
            let v = ld(depth.add(i));
            let m = mask(eq(min(v, b(d)), v));
            if likely(m != 0) {
                return i + m.trailing_zeros() as usize + 1;
            }
            i += 32;
        }
    }
}
