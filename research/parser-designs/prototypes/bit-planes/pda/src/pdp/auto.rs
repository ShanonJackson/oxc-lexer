//! A parser that takes one table step per token.
//!
//! The file goes through in chunks that stay in the first two caches. For each chunk:
//!
//! 1. `classify`: the column of each token, which is the lexer's kind except where the neighbours decide, and the depth
//!    of brackets, `? :` and `case :` counted as such. SIMD.
//! 2. `settle`: the few tokens that depend on line breaks, and the `(` of arrow functions.
//! 3. `run`: the automaton. The chunk is cut into eight streams of equal length that take turns, so that the waiting of
//!    one is the work of the others. `resolve` finds the states in front of each cut exactly; nothing is guessed.
//! 4. `split`: roles and keys. `ends`: where the right side of everything ends. SIMD.
//! 5. `far`: the closers of long brackets.
//!
//! What the grammar marks as needing more than a finite memory per bracket is looked at in the end, see `looks.rs`.
//! Whatever is refused here has to be parsed again by recursive descent, which knows better or has the error message.
use super::classes::{CLASS_OF, COLUMNS, EOF, bound, col, level};
use super::cut::{ALWAYS, HIGH, ROWS, Resets};
use super::r#gen::{ASI, Automaton, CHECK, GRAMMAR, LOOSE, SPECIAL, automaton};
use super::kernels;
use crate::kinds as k;
use crate::read::{Ast, opener};
use crate::roles::*;
use crate::planes::WIDE;
use crate::simd::*;
use crate::spans::Far;
use crate::tape::{Out, Tape};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
pub struct Stop(pub usize, pub &'static str);

pub const STREAMS: usize = 8;
/// Tokens per stream in a full chunk: an odd number of cache lines, so that the streams spread over the sets of the first cache.
pub const EACH: usize = 65 * 64;
pub const STEP: usize = STREAMS * EACH;
/// Tokens classified ahead of the automaton: parameters of an arrow function may be this long.
const AHEAD: usize = 4096;
/// What is kept of the chunk before.
const KEEP: usize = 64;
const ROOM: usize = KEEP + STEP + AHEAD + 128 + WIDE;
/// `ends` and `far` stay this far behind, because they look ahead.
const LAG: usize = 64;

// Everything the hot loops touch lies at a fixed distance from one address.
/// Bytes of stack per stream: a state per depth.
pub const SLOT: usize = 448;
pub const SLOTS: usize = 0;
/// Columns.
pub const C: usize = 4096 + KEEP;
/// Depth behind the token.
pub const D: usize = C + ROOM + 64 * 5;
/// Two bytes per token: raw role, and level | (14 - bound) << 4.
pub const R: usize = (D + ROOM + 64 * 5) & !63;
/// The highest key that does not end what a token opens, plus one.
const L: usize = R + 2 * ROOM + 64 * 5;
pub const TABLE: usize = (L + ROOM + 4095) & !4095;
const HUGE: usize = 1 << 21;

const MAX_DEPTH: u8 = 120;
/// So few tokens are read one by one without looking for one that fixes the state.
const NEAR: usize = 4;
pub const MAX_TOKENS: usize = 1 << 23;
/// The lanes that are handed out: depth, key, span.
const STRIDE: usize = MAX_TOKENS + 64 * 37;
const FRONT: usize = 64;
const BACK: usize = 256;

/// A state is kept as the distance of its row in cache lines.
pub const ROW: usize = COLUMNS / 8;

pub struct Machine {
    pub a: Automaton,
    /// By state and column: state of this frame, state of the frame a bracket opens, role and level.
    pub table: Vec<u64>,
    /// Role and reasons of the raw roles from `SPECIAL` on.
    pub special: [(u8, u8); 96],
    pub resets: Resets,
}

pub fn machine() -> &'static Machine {
    static M: OnceLock<Machine> = OnceLock::new();
    M.get_or_init(|| {
        let mut a = automaton(GRAMMAR);
        // Behind the end of a file another one may follow.
        for row in &mut a.steps {
            let e = &mut row[EOF as usize];
            if e.role != ERROR {
                e.next = a.start;
            }
        }
        let a = a;
        assert!(a.steps.len() * ROW <= 1 << 16, "{} states", a.steps.len());
        let mut special = [(ERROR, 0); 96];
        special[..a.special.len()].copy_from_slice(&a.special);
        let mut table = vec![0u64; a.steps.len() * COLUMNS];
        for (s, row) in a.steps.iter().enumerate() {
            for x in 0..COLUMNS {
                let class = CLASS_OF[x];
                let e = row[class as usize];
                let (here, below) = if e.opens { (e.cont, e.next) } else { (e.next, 0) };
                let (role, why) = if e.role >= SPECIAL { special[(e.role - SPECIAL) as usize] } else { (e.role, 0) };
                let level = |r| if why & ASI != 0 { 1 } else { level(class, r) };
                let x4 = if role == ERROR { 0 } else { level(role) | (14 - bound(class, role)) << 4 };
                table[s * COLUMNS + x] =
                    here as u64 * ROW as u64 | (below as u64 * ROW as u64) << 16 | (e.role as u64) << 32 | (x4 as u64) << 40;
            }
        }
        let resets = Resets::new(&a, ROW as u16);
        Machine { special, resets, table, a }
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

/// What a run over a file carries from chunk to chunk.
struct State {
    planes: super::planep::State,
    /// Tokens classified, with depth and column.
    seen: usize,
    /// Words of `Self::words` that are done.
    word: usize,
    words: usize,
    marks: usize,
    /// Brackets without a span so far.
    far: u32,
    before: u64,
    carry: bool,
}

pub struct Pda {
    hot: Block,
    out: Block,
    pub m: &'static Machine,
    far: Far,
    list: Vec<u32>,
    gaps: Vec<u64>,
    /// Contextual words, `break` and `continue`, in order.
    words: Vec<u32>,
    marks: Vec<u32>,
    /// Blocks at the top of a module.
    blocks: Vec<u32>,
    /// Per 32 tokens of the chunk: events for `settle`; opening and closing brackets, tokens without a span.
    events: [u32; ROOM / 32 + 2],
    /// Per 64 tokens: `)` in front of `=>`; words that may be names.
    params: [u64; ROOM / 64 + 16],
    maybe: [u64; ROOM / 64 + 16],
    open: [u32; ROOM / 32 + 4],
    close: [u32; ROOM / 32 + 4],
    none: [u32; ROOM / 32 + 4],
    /// By depth, the number of the last event there, see `far`.
    slots: [u32; 256],
    /// The stacks the streams started with.
    starts: [[u16; 144]; STREAMS],
    /// Streams that had to run again.
    pub repeated: usize,
    pub why: Option<Stop>,
    pub streams: usize,
    /// Tokens that `split`, `ends` and `far` take at a time, a multiple of 64.
    pub piece: usize,
    /// Cache lines of the table asked for before a file, as offsets.
    pub fetch: Vec<u32>,
    /// One index register per stream in full chunks, too.
    pub eight: bool,
}

macro_rules! at { ($p:expr, $i:expr) => { *$p.add($i) }; }

impl Default for Pda {
    fn default() -> Self {
        let m = machine();
        let hot = Block::new(TABLE + m.table.len() * 8);
        // SAFETY: the table fits behind the lanes.
        unsafe { hot.0.add(TABLE).cast::<u64>().copy_from_nonoverlapping(m.table.as_ptr(), m.table.len()) };
        let streams = std::env::var("STREAMS").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        Self {
            hot,
            out: Block::new(FRONT + 3 * STRIDE + BACK),
            m,
            far: Far::default(),
            list: vec![0; ROOM + 64],
            gaps: vec![0; ROOM + 64],
            words: Vec::new(),
            marks: Vec::new(),
            blocks: Vec::new(),
            events: [0; ROOM / 32 + 2],
            params: [0; ROOM / 64 + 16],
            maybe: [0; ROOM / 64 + 16],
            open: [0; ROOM / 32 + 4],
            close: [0; ROOM / 32 + 4],
            none: [0; ROOM / 32 + 4],
            slots: [0; 256],
            starts: [[0; 144]; STREAMS],
            repeated: 0,
            why: None,
            streams,
            piece: STEP,
            fetch: Vec::new(),
            eight: false,
        }
    }
}

impl Pda {
    pub fn reserve(&mut self, n: usize) {
        if self.words.len() < n + 64 {
            self.words.resize(n + 64, 0);
            self.marks.resize(n + 64, 0);
        }
        self.far.reserve(n + 128);
    }
    fn depth(&self) -> *mut u8 {
        // SAFETY: inside the block.
        unsafe { self.out.0.add(FRONT) }
    }
    fn key(&self) -> *mut u8 {
        // SAFETY: inside the block.
        unsafe { self.out.0.add(FRONT + STRIDE) }
    }
    fn span(&self) -> *mut u8 {
        // SAFETY: inside the block.
        unsafe { self.out.0.add(FRONT + 2 * STRIDE) }
    }
    /// The columns of a whole file, for tools. Overwrites depths with the same depths.
    pub fn columns(&mut self, t: &Tape) -> Vec<u8> {
        let mut v = Vec::new();
        // SAFETY: the window holds the chunk.
        self.chunks(t, false, &mut |hot, n| v.extend_from_slice(unsafe { std::slice::from_raw_parts(hot.add(C), n) }));
        v
    }
    /// Calls `f` for each chunk with something that finds the states at the cuts, and with the number of tokens.
    pub fn chunk_cuts(&mut self, t: &Tape, f: &mut dyn FnMut(&mut dyn FnMut(), usize)) {
        let me: *mut Self = self;
        // SAFETY: only read there while it is called.
        self.chunks(t, true, &mut |_, n| f(&mut || unsafe { (*me).cuts(STREAMS, EACH) }, n));
    }
    /// Calls `f` with the windows and the number of tokens of each chunk; if `run`, when the stacks of all streams of a full
    /// chunk are ready, and the automaton runs afterwards.
    pub fn chunks(&mut self, t: &Tape, run: bool, f: &mut dyn FnMut(*mut u8, usize)) {
        let all = t.n + 1;
        self.reserve(t.n);
        // SAFETY: as in `parse_timed`.
        unsafe {
            let mut s = State { planes: super::planep::State::start(), seen: 0, word: 0, words: 0, marks: 0, far: 0, before: 0, carry: false };
            let hot = self.hot.0;
            *hot.add(SLOTS).cast::<u16>() = self.m.a.start * ROW as u16;
            *hot.add(D).sub(1) = 0;
            let mut base = 0;
            loop {
                let to = all.min(base + STEP);
                let want = all.min(to + AHEAD);
                if s.seen < want {
                    let blocks = (want - s.seen).div_ceil(WIDE) * (WIDE / 32);
                    self.classify(t, base, s.seen, blocks, &mut s);
                    self.settle(t, base, s.seen, blocks, &mut s).unwrap();
                    s.seen += 32 * blocks;
                }
                let c = hot.add(C);
                while s.word < s.words && self.words[s.word] as usize <= to {
                    let i = self.words[s.word] as usize;
                    Self::word(t, t.padded_kinds(), c.add(i - base), i);
                    s.word += 1;
                }
                if run && to - base == STEP {
                    self.cuts(STREAMS, EACH);
                }
                f(hot, to - base);
                if run {
                    self.run(to - base, &mut |_| {});
                }
                if to == all {
                    return;
                }
                for lane in [C, D] {
                    for j in 0..KEEP + s.seen - to {
                        *hot.add(lane + j).sub(KEEP) = *hot.add(lane + STEP + j).sub(KEEP);
                    }
                }
                base = to;
            }
        }
    }
    /// The tree of the last file that was accepted.
    pub fn ast<'a>(&'a self, t: &'a Tape<'a>, role: *const u8) -> Ast<'a> {
        Ast { t, role, depth: self.depth(), key: self.key(), span: self.span(), far: &self.far }
    }

    /// Columns and depths of `blocks` times 32 tokens from token `from` on; the chunk begins at token `base`.
    #[inline(always)]
    unsafe fn classify(&mut self, t: &Tape, base: usize, from: usize, blocks: usize, s: &mut State) {
        unsafe {
            let hot = self.hot.0;
            let lanes = super::planep::Lanes {
                code: hot.add(C + from - base),
                depth: hot.add(D + from - base),
                depth2: self.depth().add(from),
                params: self.params.as_mut_ptr(),
                words: self.maybe.as_mut_ptr(),
            };
            let kinds = t.padded_kinds();
            super::planep::planes(kinds, t.lines(), t.n, from, from + 32 * blocks, lanes, &mut s.planes);
            if from == 0 && at!(kinds, 0) == k::Hashbang {
                *hot.add(C) = col::HASHBANG;
            }
        }
    }

    /// The parentheses in front of `=>`, and a list of the words that may be names.
    #[inline(never)]
    unsafe fn settle(&mut self, _: &Tape, base: usize, from: usize, blocks: usize, s: &mut State) -> Result<(), Stop> {
        unsafe {
            let (hot, depth) = (self.hot.0, self.depth());
            let words = self.words.as_mut_ptr();
            if s.planes.bad() {
                return Err(Stop(base, "kinds"));
            }
            let mut count = s.words;
            for w in 0..blocks / 2 {
                let mut m = at!(self.params.as_ptr(), w);
                while m != 0 {
                    let close = from + 64 * w + m.trailing_zeros() as usize;
                    m &= m - 1;
                    let Some(o) = opener(depth, close, at!(depth, close)) else { continue };
                    if unlikely(o < base) {
                        return Err(Stop(o, "long parameters"));
                    }
                    let p = hot.add(C + o - base);
                    if *p == k::LParen {
                        *p = col::LPA;
                    }
                }
                let mut m = at!(self.maybe.as_ptr(), w);
                while m != 0 {
                    *words.add(count) = (from + 64 * w) as u32 + m.trailing_zeros();
                    count += 1;
                    m &= m - 1;
                }
            }
            s.words = count;
            Ok(())
        }
    }

    /// `async`, `of` and `as` may be names themselves.
    #[inline(never)]
    unsafe fn word(t: &Tape, kinds: *const u8, c: *mut u8, i: usize) {
        unsafe {
            let (x, before, behind) = (at!(kinds, i), at!(kinds.add(i).sub(1), 0), at!(kinds, i + 1));
            match x {
                // `for (x of (..))`
                k::KwOf if matches!(before, k::Ident | k::IdentEscaped | k::RBracket | k::RBrace | k::RParen) => return,
                k::KwAs => {
                    // In lists of imports and exports only: `{ a as b, c as d }`, and not in `[a, typeof as in b]`.
                    let named = |x: u8| matches!(x, k::Ident | k::IdentEscaped | k::String | k::StringCooked) || x >= 128;
                    let list = i > 1 && matches!(at!(kinds.add(i).sub(2), 0), k::LBrace | k::Comma);
                    let ends = matches!(at!(kinds, i + 2), k::Comma | k::RBrace);
                    if list && named(before) && named(behind) && (ends || !matches!(behind, k::KwIn | k::KwInstanceof)) {
                        *c.sub(1) = col::IDAS;
                        return;
                    }
                }
                k::KwAsync => {
                    const FN: u8 = super::classes::code(k::KwFunction);
                    let member = matches!(before, k::LBrace | k::Comma | k::Semi | k::RBrace | k::KwStatic);
                    let own = !t.line(i + 1)
                        && match at!(c, 1) {
                            FN | col::IDA | col::LPA | col::IDP | k::String | k::Number | k::PrivateIdent => true,
                            k::LBracket | k::Star => member,
                            _ => member && behind >= 128 && at!(kinds, i + 2) == k::LParen,
                        };
                    if own {
                        return;
                    }
                }
                _ => {}
            }
            *c = match behind {
                k::Colon => col::IDC,
                k::Arrow => col::IDA,
                k::LParen => col::IDP,
                _ if x == k::KwAsync => k::Ident,
                _ => super::classes::code(x),
            };
        }
    }

    /// Runs the automaton over `n` tokens from the start of the chunk. The stack of the first stream is filled.
    #[inline(always)]
    unsafe fn run(&mut self, n: usize, mark: &mut dyn FnMut(usize)) {
        unsafe {
            let hot = self.hot.0;
            let streams = if self.streams != 0 {
                self.streams.min(n / 8).max(1)
            } else {
                // Another stream saves less with each that is there, and costs a cut of some 500 cycles.
                match n {
                    0..200 => 1,
                    200..600 => 2,
                    600..2000 => 4,
                    2000..6000 => 6,
                    _ => 8,
                }
            };
            let each = if n == STEP && streams == STREAMS { EACH } else { n / streams / 4 * 4 };
            self.cuts(streams, each);
            mark(3);
            for &o in &self.fetch[..self.fetch.len().min(n / 16)] {
                _mm_prefetch::<_MM_HINT_T0>(hot.add(TABLE + o as usize).cast());
            }
            if n == STEP && streams == STREAMS && !self.eight {
                kernels::full(hot);
                self.check(streams, each);
            } else {
                let mut from = [0usize; STREAMS];
                for (j, p) in from.iter_mut().enumerate().take(streams) {
                    *p = j * each;
                }
                kernels::RUN[streams - 1](hot, &from, each / 4);
                self.check(streams, each);
                for i in streams * each..n {
                    kernels::one(hot, streams - 1, i);
                }
            }
            // The next chunk goes on with the stack of the last stream.
            if streams > 1 {
                hot.add(SLOTS).copy_from_nonoverlapping(hot.add(SLOTS + (streams - 1) * SLOT), SLOT);
            }
            mark(4);
        }
    }

    #[inline(never)]
    unsafe fn cuts(&mut self, streams: usize, each: usize) {
        unsafe {
            for j in 1..streams {
                self.resolve((j - 1) * each, j * each, j);
            }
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
                    let dots = or(eq(front, b(k::Dot)), eq(front, b(k::OptionalChain)));
                    let closer = or(eq(front, b(k::RBrace)), eq(front, b(k::RParen)));
                    let (low, high) = (and(v, b(15)), and(_mm256_srli_epi16::<4>(v), b(15)));
                    let set = and(and(lut16(&reset.high, low), lut16(&HIGH, high)), or(closer, b(ALWAYS)));
                    let set = or(and(lut16(&reset.low, low), lut16(&ROWS, high)), set);
                    let m = mask(andnot(or(eq(set, zero()), dots), same));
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

    /// Splits what the automaton wrote for tokens `from..to` into roles, keys and limits, and settles the marked ones.
    #[inline(never)]
    unsafe fn split(&mut self, t: &Tape, out: &mut Out, base: usize, from: usize, to: usize, s: &mut State) -> Result<(), Stop> {
        unsafe {
            const HIGH: [u8; 16] = [0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 240];
            const TOP: [u8; 16] = [15, 31, 47, 63, 79, 95, 111, 127, 143, 159, 175, 191, 207, 223, 239, 255];
            const HALVES: [u8; 16] = [0, 2, 4, 6, 8, 10, 12, 14, 1, 3, 5, 7, 9, 11, 13, 15];
            let hot = self.hot.0;
            let (depth, key, role) = (self.depth(), self.key(), out.role.as_mut_ptr());
            let blocks = (to - from).div_ceil(32);
            let halves = row(HALVES.as_ptr());
            // Blocks since the start of the chunk.
            let shift = (from - base) / 32;
            for w in 0..blocks {
                let i = from + 32 * w;
                let p = hot.add(R + 64 * (shift + w));
                let (r0, r1) = (shuf(ld(p), halves), shuf(ld(p.add(32)), halves));
                let r = _mm256_permute4x64_epi64::<0xD8>(_mm256_unpacklo_epi64(r0, r1));
                let x = _mm256_permute4x64_epi64::<0xD8>(_mm256_unpackhi_epi64(r0, r1));
                let (front, behind) = (ld(depth.add(i).sub(1)), ld(depth.add(i)));
                sv(role.add(i), r);
                sv(key.add(i), or(lut16(&HIGH, front), and(x, b(15))));
                sv(hot.add(L + 32 * (shift + w)), sub(lut16(&TOP, behind), and(_mm256_srli_epi16::<4>(x), b(15))));
                *self.open.get_unchecked_mut(LAG / 32 + shift + w) = mask(gt(behind, front));
                *self.close.get_unchecked_mut(LAG / 32 + shift + w) = mask(gt(front, behind));
                *self.events.get_unchecked_mut(w) = mask(eq(max(r, b(SPECIAL)), r));
            }
            // Behind the end the lane still holds something older.
            if to % 32 != 0 {
                *self.events.get_unchecked_mut(blocks - 1) &= (1 << (to % 32)) - 1;
            }
            *self.events.get_unchecked_mut(blocks) = 0;
            *self.open.get_unchecked_mut(LAG / 32 + shift + blocks) = 0;
            *self.close.get_unchecked_mut(LAG / 32 + shift + blocks) = 0;
            let list = self.list.as_mut_ptr();
            let count = flatten_pairs(&self.events[..blocks.next_multiple_of(2)], list);
            let mut marks = s.marks;
            for e in 0..count {
                let i = from + at!(list, e) as usize;
                let raw = at!(role, i);
                let (x, why) = *self.m.special.get_unchecked((raw - SPECIAL) as usize);
                if unlikely(x == ERROR) {
                    return Err(Stop(i, "no such step"));
                }
                *role.add(i) = x;
                let mut late = why & (CHECK | LOOSE);
                // At the top of a module `import` and `export` need no look.
                let top = ((x == IMPORT) | (x == EXPORT)) & t.module & (*depth.add(i).sub(1) == 0);
                late &= !(top as u8 * CHECK);
                if why & ASI != 0 {
                    let kept = i > 0 && at!(role, i - 1) == KEY;
                    // `get x` looks like two names.
                    if unlikely(kept || i == 0 || !t.line(i)) {
                        late |= ASI;
                    }
                }
                *self.marks.as_mut_ptr().add(marks) = i as u32 | (late as u32) << 28;
                marks += (late != 0) as usize;
            }
            s.marks = marks;
            if t.module { self.top(role, from, to) } else { Ok(()) }
        }
    }

    /// At the top of a module there is no `return`. Neither is one in the blocks there, which are left for later.
    #[inline(never)]
    unsafe fn top(&mut self, role: *const u8, from: usize, to: usize) -> Result<(), Stop> {
        unsafe {
            let depth = self.depth();
            for w in 0..(to - from).div_ceil(32) {
                let i = from + 32 * w;
                let r = ld(role.add(i));
                let kind = or(eq(r, b(RETURN)), or(eq(r, b(BLOCK)), eq(r, b(SWITCH_BODY))));
                let mut m = mask(and(kind, eq(ld(depth.add(i).sub(1)), zero())));
                while m != 0 {
                    let j = i + m.trailing_zeros() as usize;
                    m &= m - 1;
                    if j >= to {
                        break;
                    }
                    if at!(role, j) == RETURN {
                        return Err(Stop(j, "return outside of a function"));
                    }
                    self.blocks.push(j as u32);
                }
            }
            Ok(())
        }
    }

    /// Distances to the ends of what tokens `from..to` open.
    #[inline(never)]
    unsafe fn ends(&mut self, base: usize, from: usize, to: usize) {
        unsafe {
            let hot = self.hot.0;
            let (depth, key, span) = (self.depth(), self.key(), self.span());
            let limits = hot.add(L);
            let shift = (from + LAG - base) / 32;
            for w in shift..shift + (to - from).div_ceil(32) {
                let i = base + 32 * w - LAG;
                let limit = ld(limits.offset(i as isize - base as isize));
                // Differences of keys are right unless the depth rises by 8 inside the window. It rises by one per
                // token at most, so that shows as a rise of 6 at a distance of 10.
                let rise = mask(gt(sub(ld(depth.add(i + 10)), ld(depth.add(i))), b(5)));
                let d = crate::cascade::ends::<{ crate::spans::K }>(key.add(i), limit);
                sv(span.add(i), d);
                *self.none.get_unchecked_mut(w) = mask(eq(d, zero()));
                if unlikely(rise != 0) {
                    *self.none.get_unchecked_mut(w) = steep(depth, key, limits.offset(i as isize - base as isize), span, i);
                }
            }
        }
    }

    /// Closers of the brackets in `from..to` that are longer than a span can say. Both are multiples of 64, the last one
    /// apart.
    #[inline(never)]
    unsafe fn far(&mut self, base: usize, from: usize, to: usize, s: &mut State) {
        unsafe {
            let depth = self.depth();
            let words = (to - from).div_ceil(64);
            // Where the masks of `from` lie.
            let shift = (from + LAG - base) / 64;
            let (mask, rank) = (self.far.mask.as_mut_ptr(), self.far.rank.as_mut_ptr());
            let list = self.list.as_mut_ptr();
            let (mut before, mut carry, mut total) = (s.before, s.carry, s.far);
            let pair = |p: &[u32], w: usize| p.as_ptr().add(2 * w).cast::<u64>().read_unaligned();
            let mut out = list;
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
                *mask.add(from / 64 + w) = m;
                *rank.add(from / 64 + w) = total;
                total += m.count_ones();
                let at = (from + 64 * w) as u32;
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
            (s.before, s.carry) = (before, carry);
            // Every event leaves its number at the depth of its frame and writes its position for the one it finds there. A
            // closer finds its opener that way. What an opener finds is a closer, whose place nobody reads.
            let slots = self.slots.as_mut_ptr();
            let to = self.far.to.as_mut_ptr();
            for e in s.far as usize..total as usize {
                let i = *list.add(e - s.far as usize) as usize;
                let q = depth.add(i);
                let slot = slots.add((*q).min(*q.sub(1)) as usize);
                *to.add(*slot as usize) = i as u32;
                *slot = e as u32;
            }
            s.far = total;
        }
    }

    #[inline(never)]
    fn looks(&mut self, t: &Tape, out: &mut Out, count: usize) -> Result<(), Stop> {
        if count == 0 && self.blocks.is_empty() {
            return Ok(());
        }
        let mut marks = std::mem::take(&mut self.marks);
        let r = super::looks::looks(&self.ast(t, out.role.as_ptr()), self.key(), out, &mut marks[..count], &self.blocks);
        self.marks = marks;
        r
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_timed(t, out, &mut |_| {})
    }

    #[inline(always)]
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        let all = t.n + 1;
        assert!(all < MAX_TOKENS && t.kinds.len() >= t.n + 8 && t.spans.len() >= t.n + 8 && out.role.len() >= t.n + 64);
        self.reserve(t.n);
        // SAFETY: windows and lanes have room for what the loop bounds allow, the lists for a position per token.
        unsafe {
            mark(0);
            let hot = self.hot.0;
            let (depth, key) = (self.depth(), self.key());
            *hot.add(SLOTS).cast::<u16>() = self.m.a.start * ROW as u16;
            *hot.add(D).sub(1) = 0;
            self.slots = [self.far.to.len() as u32 - 1; 256];
            self.blocks.clear();
            let mut s = State { planes: super::planep::State::start(), seen: 0, word: 0, words: 0, marks: 0, far: 0, before: 0, carry: false };
            let mut base = 0;
            loop {
                let to = all.min(base + STEP);
                let want = all.min(to + AHEAD);
                if s.seen < want {
                    let blocks = (want - s.seen).div_ceil(WIDE) * (WIDE / 32);
                    self.classify(t, base, s.seen, blocks, &mut s);
                    mark(1);
                    if mask(eq(min(s.planes.deepest, b(MAX_DEPTH)), s.planes.deepest)) != !0 {
                        return Err(Stop(base, "depth"));
                    }
                    self.settle(t, base, s.seen, blocks, &mut s)?;
                    s.seen += 32 * blocks;
                }
                while s.word < s.words && at!(self.words.as_ptr(), s.word) as usize <= to {
                    let i = at!(self.words.as_ptr(), s.word) as usize;
                    Self::word(t, t.padded_kinds(), hot.add(C + i - base), i);
                    s.word += 1;
                }
                mark(2);
                let last = to == all;
                self.run(to - base, mark);
                if last {
                    // Behind the end the lanes still hold something older.
                    for j in 0..4 {
                        sv(hot.add(R + 2 * (to - base) + 32 * j), zero());
                    }
                }
                // Piece by piece, so that what one pass writes is still in the first cache for the next.
                let mut p = base;
                while p < to {
                    let q = to.min(p + self.piece);
                    let end = last && q == to;
                    self.split(t, out, base, p, q, &mut s)?;
                    if end {
                        if at!(depth, t.n) != 0 {
                            return Err(Stop(t.n, "brackets"));
                        }
                        let end = all.next_multiple_of(32);
                        for j in 0..5 {
                            sv(depth.add(end + 32 * j), zero());
                            sv(key.add(end + 32 * j), zero());
                        }
                    }
                    mark(5);
                    let (from, upto) = (p.saturating_sub(LAG), if end { all } else { q - LAG });
                    self.ends(base, from, upto);
                    mark(6);
                    self.far(base, from, upto, &mut s);
                    mark(7);
                    p = q;
                }
                if last {
                    break;
                }
                // What was read ahead moves to the front.
                for lane in [C, D] {
                    let mut j = 0;
                    while j < KEEP + s.seen - to {
                        sv(hot.add(lane - KEEP + j), ld(hot.add(lane - KEEP + STEP + j)));
                        j += 32;
                    }
                }
                for j in 0..LAG / 32 {
                    sv(hot.add(L - LAG + 32 * j), ld(hot.add(L + STEP - LAG + 32 * j)));
                }
                for lane in [&mut self.open, &mut self.close] {
                    lane.copy_within(STEP / 32..STEP / 32 + LAG / 32, 0);
                }
                base = to;
            }
            self.looks(t, out, s.marks)?;
            mark(8);
        }
        Ok(())
    }
}
pub const PASSES: [&str; 8] = ["classify", "settle", "cut", "automaton", "split", "ends", "far", "looks"];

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
/// One past the first token from `i` on behind which the depth is `d` or less.
#[inline(always)]
unsafe fn behind(depth: *const u8, mut i: usize, d: u8) -> usize {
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
            let end = (1..=crate::spans::K).find(|&j| {
                let front = at!(depth, i + a + j - 1);
                front < d || front == d && at!(key, i + a + j) & 15 < bound
            });
            *span.add(i + a) = end.unwrap_or(0) as u8;
            none |= (end.is_none() as u32) << a;
        }
        none
    }
}

/// Positions of the set bits. The number of masks is even.
#[inline(always)]
unsafe fn flatten_pairs(masks: &[u32], out: *mut u32) -> usize {
    unsafe {
        let mut p = out;
        for w in 0..masks.len() / 2 {
            let base = (w * 64) as u32;
            let mut m = masks.as_ptr().add(2 * w).cast::<u64>().read_unaligned();
            let end = p.add(m.count_ones() as usize);
            loop {
                for j in 0..4 {
                    // Volatile keeps the four stores scalar.
                    p.add(j).write_volatile(base + m.trailing_zeros());
                    m &= m.wrapping_sub(1);
                }
                p = p.add(4);
                if likely(p >= end) {
                    break;
                }
            }
            p = end;
        }
        p.offset_from(out) as usize
    }
}
