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
use super::classes::{CLASS_OF, COLUMNS, EOF, LAST, bound, col, level};
use super::cut::{ALWAYS, HIGH, ROWS, Resets};
use super::r#gen::{ASI, Automaton, CHECK, GRAMMAR, LOOSE, SPECIAL, automaton};
use super::kernels;
use crate::kinds as k;
use crate::lean::breaks as breaks_slow;
use crate::read::{Ast, opener};
use crate::roles::*;
use crate::simd::*;
use crate::spans::Far;
use crate::tape::{Out, Tape};
use oxc_span::Span;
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
const ROOM: usize = KEEP + STEP + AHEAD + 128;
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
    run: core::arch::x86_64::__m512i,
    deepest: V,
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

/// What a name becomes by the token behind it. By kind minus `LBrace`.
static NEXT: [u8; 16] = {
    let mut t = [0; 16];
    t[(k::Colon - k::LBrace) as usize] = col::IDC - k::Ident;
    t[(k::Arrow - k::LBrace) as usize] = col::IDA - k::Ident;
    t[(k::LParen - k::LBrace) as usize] = col::IDP - k::Ident;
    t
};
/// Among the kinds below 32, those that a `:` can only follow in `? :` and `case :`, by their low half.
static TAILS: [u8; 16] = {
    let mut t = [0; 16];
    t[k::TemplateTail as usize] = 0xFF;
    t[k::RegExp as usize] = 0xFF;
    t[k::TemplateNoSub as usize] = 0xFF;
    assert!(k::TemplateTailCooked % 16 == k::RegExp && k::TemplateNoSubCooked % 16 == k::Number);
    t
};
/// Where a name in front of `:` is a key or a label by the token before it, by kind minus 32 for 32 to 47. A name or literal
/// there ends a statement, like `}`.
static LEAD: [u8; 16] = {
    let mut t = [0xFF; 16];
    let not = [k::Dot, k::Ellipsis, k::Colon, k::Question, k::OptionalChain, k::Nullish, k::NullishEq, k::Arrow, k::LParen, k::LBracket];
    let mut i = 0;
    while i < 8 {
        t[(not[i] - 32) as usize] = 0;
        i += 1;
    }
    t
};
/// Among the keywords, by their low half, some that `label:` or `default:` can follow directly.
static BEFORE: [u8; 16] = {
    let mut t = [0; 16];
    let on = [k::KwBreak, k::KwContinue, k::KwReturn, k::KwDo, k::KwElse, k::KwNull, k::KwThis, k::KwTrue, k::KwFalse, k::KwDebugger];
    let mut i = 0;
    while i < on.len() {
        t[on[i] as usize % 16] = 0xFF;
        i += 1;
    }
    t
};
/// Sets of kinds as products: a kind is in if column and row have a bit in common. Rows are the high halves.
const fn product<const N: usize>(rects: &[(u8, &[u8]); N]) -> ([u8; 16], [u8; 16]) {
    let (mut cols, mut rows) = ([0; 16], [0; 16]);
    let mut r = 0;
    while r < N {
        rows[rects[r].0 as usize] |= 1 << r;
        let mut i = 0;
        while i < rects[r].1.len() {
            cols[rects[r].1[i] as usize] |= 1 << r;
            i += 1;
        }
        r += 1;
    }
    (cols, rows)
}
/// Bits 0 to 3: opens. Bits 4 to 6: closes.
static BRACKETS: ([u8; 16], [u8; 16]) = {
    assert!(k::LBrace == 32 && k::LParen == 34 && k::LBracket == 36 && k::Question == 43 && k::RBrace == 33 && k::RParen == 35);
    assert!(k::RBracket == 37 && k::Colon == 42 && k::KwCase == 129 && k::TemplateHead == 8 && k::TemplateHeadCooked == 20);
    assert!(k::TemplateTail == 10 && k::TemplateTailCooked == 22);
    product(&[(2, &[0, 2, 4, 11]), (0, &[8]), (1, &[4]), (8, &[1]), (2, &[1, 3, 5, 10]), (0, &[10]), (1, &[6])])
};
/// Tokens that `settle` looks at.
static EVENTS: ([u8; 16], [u8; 16]) = {
    assert!(k::IdentEscaped == 17 && k::Arrow == 47 && k::PlusPlus == 59 && k::MinusMinus == 62 && k::KwBreak == 128 && k::KwContinue == 133);
    assert!(k::KwReturn == 152 && k::KwThrow == 156 && k::KwYield == 164 && k::KwAsync == 167 && k::KwOf == 169 && k::KwAs == 171);
    product(&[(1, &[1]), (2, &[15]), (3, &[11, 14]), (8, &[0, 5]), (9, &[8, 12]), (10, &[4, 7, 9, 10, 11, 13])])
};
/// What an event becomes without and with a line break behind it, or in front of `=>` and `++`.
static BROKEN: [[u8; 2]; 256] = {
    let mut t = [[0; 2]; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = [i as u8; 2];
        i += 1;
    }
    t[k::KwReturn as usize][1] = col::RET0;
    t[k::KwThrow as usize][1] = col::THROW0;
    t[k::KwYield as usize][1] = col::YIELD0;
    t[k::PlusPlus as usize][1] = col::INC0;
    t[k::MinusMinus as usize][1] = col::INC0;
    t[k::Arrow as usize][1] = col::ARROW0;
    t
};

/// What `settle` has to know about a kind: 1 if the line break in question lies in front of it.
const FRONT_OF: u8 = 1;
/// Nothing to look at if `;` or `}` follows.
const ALONE: u8 = 2;
/// A word that may be a name.
const WORD: u8 = 4;
/// A label may follow.
const JUMP: u8 = 8;
static WHAT: [u8; 256] = {
    let mut t = [0; 256];
    t[k::Arrow as usize] = FRONT_OF;
    t[k::PlusPlus as usize] = FRONT_OF;
    t[k::MinusMinus as usize] = FRONT_OF;
    t[k::KwReturn as usize] = ALONE;
    t[k::KwThrow as usize] = ALONE;
    t[k::KwYield as usize] = ALONE;
    t[k::KwBreak as usize] = ALONE | JUMP;
    t[k::KwContinue as usize] = ALONE | JUMP;
    let words = [k::IdentEscaped, k::KwAsync, k::KwOf, k::KwFrom, k::KwAs, k::KwAccessor];
    let mut i = 0;
    while i < words.len() {
        t[words[i] as usize] = WORD;
        i += 1;
    }
    t
};

/// The token behind which the gap in question lies: this one or the one before it.
#[inline(always)]
fn gap_of(i: usize, what: u8) -> usize {
    i - ((what & FRONT_OF != 0) & (i != 0)) as usize
}

/// Whether a line ends in the gap whose end and start are `p`, next to token `i`.
#[inline(always)]
unsafe fn breaks_in(t: &Tape, p: u64, i: usize) -> bool {
    unsafe {
        let (end, start) = (p as u32 as usize, (p >> 32) as usize);
        let gap = start.wrapping_sub(end);
        let text = t.src.as_ptr().add(end).cast::<u64>().read_unaligned();
        let x = text ^ 0x0A0A_0A0A_0A0A_0A0A;
        let hit = x.wrapping_sub(0x0101_0101_0101_0101) & !x & 0x8080_8080_8080_8080;
        let found = ((hit.trailing_zeros() / 8) as usize) < gap.min(8);
        let plain = (gap == 0) | (gap == 1) & (text as u8 == b' ');
        if unlikely(!(found | plain)) {
            return breaks_slow(t, i + (t.spans[i].end as usize == end) as usize);
        }
        found
    }
}

/// Whether a line ends between tokens `j` and `j + 1`.
#[inline(always)]
unsafe fn breaks(t: &Tape, j: usize) -> bool {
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
            let mut s = State { run: crate::planes::run0(), deepest: zero(), seen: 0, word: 0, words: 0, marks: 0, far: 0, before: 0, carry: false };
            let hot = self.hot.0;
            *hot.add(SLOTS).cast::<u16>() = self.m.a.start * ROW as u16;
            *hot.add(D).sub(1) = 0;
            let mut base = 0;
            loop {
                let to = all.min(base + STEP);
                let want = all.min(to + AHEAD);
                if s.seen < want {
                    let blocks = (want - s.seen).div_ceil(64) * 2;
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

    /// Columns and depths of `blocks` times 32 tokens from token `from` on; the chunk begins at token `base`. 64 tokens at a
    /// time with AVX-512 (BW, VBMI) and GFNI; line breaks are looked at here, too.
    #[inline(never)]
    unsafe fn classify(&mut self, t: &Tape, base: usize, from: usize, blocks: usize, s: &mut State) {
        use core::arch::x86_64::*;
        const OPEN: u8 = 1;
        const CLOSE: u8 = 2;
        /// Depends on a line break: in front of it below 128, behind it from there on.
        const BREAKS: u8 = 4;
        /// `word` looks at it.
        const MAYBE: u8 = 8;
        /// A `:` behind it closes a conditional or a `case`.
        const TAIL: u8 = 16;
        /// `x :` behind it does.
        const NO_LEAD: u8 = 32;
        /// It takes a closer look at what a `:` behind it, or behind the next token, is.
        const ODD: u8 = 64;
        const ODD2: u8 = 128;
        #[repr(align(64))]
        struct Table<const N: usize>([u8; N]);
        static FLAGS: Table<192> = Table({
            let mut t = [0u8; 192];
            let mut i = 0;
            while i < 192 {
                let x = i as u8;
                let mut f = 0;
                if matches!(x, k::LBrace | k::LParen | k::LBracket | k::Question | k::TemplateHead | k::TemplateHeadCooked | k::KwCase) {
                    f |= OPEN;
                }
                if matches!(x, k::RBrace | k::RParen | k::RBracket | k::Colon | k::TemplateTail | k::TemplateTailCooked) {
                    f |= CLOSE;
                }
                if matches!(x, k::KwReturn | k::KwThrow | k::KwYield | k::PlusPlus | k::MinusMinus | k::Arrow) {
                    f |= BREAKS;
                }
                if matches!(x, k::IdentEscaped | k::KwAsync | k::KwOf | k::KwFrom | k::KwAs | k::KwAccessor | k::KwBreak | k::KwContinue) {
                    f |= MAYBE;
                }
                if matches!(x, 32..128 | k::RegExp | k::TemplateTail | k::TemplateTailCooked | k::TemplateNoSub | k::TemplateNoSubCooked) {
                    f |= TAIL;
                }
                if x > 47 || x > 33 && LEAD[x as usize - 32] == 0 {
                    f |= NO_LEAD;
                }
                if x == k::RBracket {
                    f |= ODD;
                }
                if x == k::Colon || x >= 128 && x < 144 && BEFORE[x as usize % 16] != 0 || matches!(x, k::KwReturn | k::KwNull | k::KwThis | k::KwTrue) {
                    f |= ODD2;
                }
                t[i] = f;
                i += 1;
            }
            t
        });
        /// What a name becomes by the token behind it.
        static NAMES: Table<64> = Table({
            let mut t = [k::Ident; 64];
            t[k::Colon as usize] = col::IDC;
            t[k::Arrow as usize] = col::IDA;
            t[k::LParen as usize] = col::IDP;
            t
        });
        /// By the low six bits, which are different for all of them.
        static AT_END: Table<64> = Table({
            let mut t = [0; 64];
            t[k::KwReturn as usize % 64] = col::RET0;
            t[k::KwThrow as usize % 64] = col::THROW0;
            t[k::KwYield as usize % 64] = col::YIELD0;
            t[k::PlusPlus as usize % 64] = col::INC0;
            t[k::MinusMinus as usize % 64] = col::INC0;
            t[k::Arrow as usize % 64] = col::ARROW0;
            t
        });
        unsafe {
            let kinds = t.padded_kinds();
            let lines = t.lines();
            let hot = self.hot.0;
            let depth = self.depth();
            let ld = |p: *const u8| _mm512_loadu_si512(p.cast());
            let st = |p: *mut u8, v: __m512i| _mm512_storeu_si512(p.cast(), v);
            let b = |x: u8| _mm512_set1_epi8(x as i8);
            let (f0, f1, f2) = (ld(FLAGS.0.as_ptr()), ld(FLAGS.0.as_ptr().add(64)), ld(FLAGS.0.as_ptr().add(128)));
            let (names, at_end) = (ld(NAMES.0.as_ptr()), ld(AT_END.0.as_ptr()));
            // Bit 0 of the output from openers and closers, the others from closers: 1 and -1.
            let up_down = _mm512_set1_epi64(0x0302_0202_0202_0202);
            let flags = |x: __m512i, high: u64| _mm512_mask_permutexvar_epi8(_mm512_permutex2var_epi8(f0, x, f1), high, x, f2);
            let before = _mm512_min_epu8(ld(kinds.add(from).sub(64)), b(LAST));
            let mut last = flags(before, _mm512_movepi8_mask(before));
            let (mut run, mut deepest) = (s.run, crate::planes::run0());
            for w in 0..blocks / 2 {
                let i = from + 64 * w;
                let x = _mm512_min_epu8(ld(kinds.add(i)), b(LAST));
                let xa = ld(kinds.add(i + 1));
                let high = _mm512_movepi8_mask(x);
                let f = flags(x, high);
                let back = _mm512_alignr_epi64::<6>(f, last);
                last = f;
                let (f1, f2) = (_mm512_alignr_epi8::<15>(f, back), _mm512_alignr_epi8::<14>(f, back));

                // The colon of a key, a label or `default` closes nothing.
                let colon = _mm512_cmpeq_epi8_mask(x, b(k::Colon));
                let near = _mm512_ternarylogic_epi64::<0xCA>(b(TAIL | ODD), f1, f2);
                let mut free = _mm512_mask_testn_epi8_mask(colon, near, b(TAIL | NO_LEAD));
                let odd = _mm512_mask_test_epi8_mask(colon, near, b(ODD | ODD2));
                if unlikely(odd != 0) {
                    free = Self::colons64(kinds, i, free, odd);
                }
                let ident = _mm512_cmpeq_epi8_mask(x, b(k::Ident));
                let named = _mm512_mask_cmplt_epu8_mask(ident, xa, b(64));
                let v = _mm512_mask_permutexvar_epi8(x, named, xa, names);
                let v = _mm512_mask_mov_epi8(v, free, b(col::COLON));

                let nl = lines.add(i / 8).cast::<u64>().read_unaligned();
                let after = nl >> 1 | lines.add(i / 8 + 8).cast::<u64>().read_unaligned() << 63;
                let ends = _mm512_mask_test_epi8_mask(high & after | !high & nl, f, b(BREAKS));
                let v = _mm512_mask_permutexvar_epi8(v, ends, x, at_end);

                // `.case` and `case:` open nothing.
                let case = _mm512_cmpeq_epi8_mask(x, b(k::KwCase));
                let word = _mm512_mask_cmpeq_epi8_mask(case, xa, b(k::Colon)) | _mm512_mask_cmpeq_epi8_mask(case, ld(kinds.add(i).sub(1)), b(k::Dot));
                let delta = _mm512_maskz_gf2p8affine_epi64_epi8::<0>(!(free | word), f, up_down);
                let d = crate::planes::p512::sum512(delta, &mut run);
                deepest = _mm512_max_epu8(deepest, d);

                *self.params.get_unchecked_mut(w) = _mm512_mask_cmpeq_epi8_mask(_mm512_cmpeq_epi8_mask(x, b(k::RParen)), xa, b(k::Arrow));
                *self.maybe.get_unchecked_mut(w) = _mm512_test_epi8_mask(f, b(MAYBE));
                st(hot.add(C + i - base), v);
                st(hot.add(D + i - base), d);
                st(depth.add(i), d);
            }
            s.run = run;
            s.deepest = max(s.deepest, max(_mm512_castsi512_si256(deepest), _mm512_extracti64x4_epi64::<1>(deepest)));
        }
    }
    #[cold]
    #[inline(never)]
    unsafe fn colons64(kinds: *const u8, i: usize, free: u64, odd: u64) -> u64 {
        use core::arch::x86_64::*;
        unsafe {
            let half = |h: usize| mask(Self::colons(kinds, i + 32 * h, _mm256_movm_epi8((free >> (32 * h)) as u32), (odd >> (32 * h)) as u32)) as u64;
            half(0) | half(1) << 32
        }
    }

    /// `[key]: value` against `a ? [b] : c`, `case a: label:` against `a ? b ? c : d : e`, `else label:`. Adds the colons
    /// that close nothing to `free`.
    #[cold]
    #[inline(never)]
    unsafe fn colons(kinds: *const u8, i: usize, free: V, mut m: u32) -> V {
        unsafe {
            let mut lane = [0u8; 32];
            sv(lane.as_mut_ptr(), free);
            let nest = |x: u8| {
                matches!(x, k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked) as i32
                    - matches!(x, k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked) as i32
            };
            while m != 0 {
                let at = m.trailing_zeros() as usize;
                m &= m - 1;
                let colon = i + at;
                let mut open = 0;
                if at!(kinds, colon - 1) == k::RBracket {
                    // Square brackets match each other whatever stands between them. Mostly nothing else is nested.
                    let v = ld(kinds.add(colon - 1).sub(32));
                    let (o, c) = (mask(eq(v, b(k::LBracket))), mask(eq(v, b(k::RBracket))));
                    let mut j = (colon - 1).wrapping_sub(1 + o.leading_zeros() as usize);
                    if unlikely(o <= c) {
                        j = colon - 1;
                        loop {
                            open += (at!(kinds, j) == k::RBracket) as i32 - (at!(kinds, j) == k::LBracket) as i32;
                            if open == 0 || j == 0 {
                                break;
                            }
                            j -= 1;
                        }
                    }
                    lane[at] = (j > 0 && matches!(at!(kinds, j - 1), k::LBrace | k::Comma)) as u8 * 0xFF;
                    continue;
                }
                let (x, before) = (at!(kinds, colon - 1), at!(kinds, colon - 2));
                if x == k::KwDefault {
                    lane[at] = 0xFF;
                    continue;
                }
                if matches!(x, 32..128 | k::RegExp | k::TemplateTail | k::TemplateTailCooked | k::TemplateNoSub | k::TemplateNoSubCooked) {
                    continue;
                }
                if before != k::Colon {
                    use k::*;
                    let label = matches!(before, KwBreak | KwContinue | KwReturn | KwDo | KwElse | KwNull | KwThis | KwTrue | KwFalse | KwDebugger);
                    lane[at] = label as u8 * 0xFF;
                    continue;
                }
                // Does the colon before the name belong to a conditional? Then so does this one.
                let mut pending = 0;
                let mut conditional = false;
                let mut j = colon - 2;
                while j > 0 {
                    j -= 1;
                    let x = at!(kinds, j);
                    open += nest(x);
                    if open < 0 {
                        break;
                    }
                    if open > 0 {
                        continue;
                    }
                    match x {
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
                lane[at] = !conditional as u8 * 0xFF;
            }
            ld(lane.as_ptr())
        }
    }

    /// The parentheses in front of `=>`, and a list of the words that may be names.
    #[inline(never)]
    unsafe fn settle(&mut self, _: &Tape, base: usize, from: usize, blocks: usize, s: &mut State) -> Result<(), Stop> {
        unsafe {
            let (hot, depth) = (self.hot.0, self.depth());
            let words = self.words.as_mut_ptr();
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

    /// The name behind `break` and `continue` is a label; `async`, `of`, `from` and `as` may be names themselves.
    #[inline(never)]
    unsafe fn word(t: &Tape, kinds: *const u8, c: *mut u8, i: usize) {
        unsafe {
            let (x, before, behind) = (at!(kinds, i), at!(kinds.add(i).sub(1), 0), at!(kinds, i + 1));
            match x {
                k::KwBreak | k::KwContinue => {
                    if behind == k::Ident && !t.line(i + 1) {
                        *c.add(1) = col::LBL;
                    }
                    return;
                }
                // `for (x of (..))`
                k::KwOf if matches!(before, k::Ident | k::IdentEscaped | k::RBracket | k::RBrace | k::RParen) => return,
                // `export {} from`, where no semicolon can be missing
                k::KwFrom if before == k::RBrace => return,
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
                    let member = matches!(before, k::LBrace | k::Comma | k::Semi | k::RBrace | k::KwStatic);
                    let own = !t.line(i + 1)
                        && match at!(c, 1) {
                            k::KwFunction | col::IDA | col::LPA | col::IDP | k::String | k::StringCooked | k::Number | k::PrivateIdent => true,
                            k::LBracket | k::Star => member,
                            _ => member && behind >= 128 && at!(kinds, i + 2) == k::LParen,
                        };
                    if own {
                        return;
                    }
                }
                _ => {}
            }
            let plain = if matches!(x, k::KwOf | k::KwFrom | k::KwAs) { x } else { k::Ident };
            *c = match behind {
                k::Colon if x == k::IdentEscaped => col::IDC,
                k::Colon => col::CWC,
                k::Arrow => col::IDA,
                k::LParen => col::IDP,
                _ => plain,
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
            let mut s = State { run: crate::planes::run0(), deepest: zero(), seen: 0, word: 0, words: 0, marks: 0, far: 0, before: 0, carry: false };
            let mut base = 0;
            loop {
                let to = all.min(base + STEP);
                let want = all.min(to + AHEAD);
                if s.seen < want {
                    let blocks = (want - s.seen).div_ceil(64) * 2;
                    self.classify(t, base, s.seen, blocks, &mut s);
                    mark(1);
                    if mask(eq(min(s.deepest, b(MAX_DEPTH)), s.deepest)) != !0 {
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
