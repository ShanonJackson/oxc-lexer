//! A parser that takes one table step per token.
//!
//! The file goes through in chunks that stay in the first two caches. For each chunk:
//!
//! 1. `classify`: the column of each token, which is the lexer's kind except where the neighbours decide, and the depth
//!    of brackets, `? :` and `case :` counted as such. SIMD.
//! 2. `settle`: the few tokens that depend on line breaks, and the `(` of arrow functions.
//! 3. `run`: the automaton. The chunk is cut into eight streams of equal length that take turns, so that the waiting of
//!    one is the work of the others. `resolve` finds the state in front of each cut from the last token that fixes
//!    it. One case is a guess, see `cut`: the end of the stream in front checks it, and a stream that began wrongly is run again.
//! 4. `split`: roles and keys. `ends`: where the right side of everything ends. SIMD.
//! 5. `far`: the closers of long brackets.
//!
//! What the grammar marks as needing more than a finite memory per bracket is looked at in the end, see `looks.rs`.
//! Whatever is refused here has to be parsed again by recursive descent, which knows better or has the error message.
use super::classes::{LAST, col};
use super::cut::{ALWAYS, HIGH, ROWS, Reset};
use super::r#gen::{ASI, CHECK, LOOSE, SPECIAL};
use super::kernels;
use super::made::ROW;
use crate::kinds as k;
use crate::lean::breaks as breaks_slow;
use crate::read::{Ast, opener};
use crate::roles::*;
use crate::simd::*;
use crate::spans::Far;
use crate::tape::{Out, Tape, room};
use oxc_span::Span;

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
/// Column and depth in front, side by side. Its lines never lie in the same set as those of `R` for the same tokens.
pub const P: usize = ((L + ROOM + 64 * 5) & !127) + (R + 64) % 128;
const HOT: usize = P + 2 * ROOM;
const PAGE: usize = 4096;

const MAX_DEPTH: u8 = 120;
/// Tokens that `colons` may go back over, for each token of the file up to there. Real code stays far below one.
const MOST: usize = 8;
/// Added to that.
const MORE: usize = 4096;
/// What `colons` leaves behind if that was not enough.
pub const TOO_MANY: usize = usize::MAX / 2;
/// So few tokens are read one by one without looking for one that fixes the state.
const NEAR: usize = 4;
pub const MAX_TOKENS: usize = 1 << 23;
/// The lanes that are handed out: depth, key, span.
const STRIDE: usize = MAX_TOKENS + 64 * 37;
const FRONT: usize = 64;
const BACK: usize = 256;

// What `build.rs` made of the grammar, see `made`: `START`, `SPECIALS`, `RESETS_OF`, the table and the resets.
include!(concat!(env!("OUT_DIR"), "/pda.rs"));
#[repr(C, align(4096))]
pub struct Pages<B: ?Sized>(pub B);
static STEPS: &Pages<[u8]> = &Pages(*include_bytes!(concat!(env!("OUT_DIR"), "/pda.steps")));
static RESETS: &Pages<[u8]> = &Pages(*include_bytes!(concat!(env!("OUT_DIR"), "/pda.resets")));
/// By state and column: state of this frame, state of the frame a bracket opens, role and level.
#[inline(always)]
pub fn steps() -> *const u64 {
    STEPS.0.as_ptr().cast()
}

/// Memory that is zero at first. It is asked for without an alignment, because then the system hands out zeroed pages as they are touched;
/// with one all of it would be written for every new parser, 40 MB. The bytes that have to be skipped are kept.
pub struct Block(pub *mut u8, usize, std::alloc::Layout);
impl Block {
    pub fn new(size: usize) -> Self {
        let layout = std::alloc::Layout::from_size_align(size + PAGE, 16).unwrap();
        // SAFETY: the layout is not empty.
        let p = unsafe { std::alloc::alloc_zeroed(layout) };
        assert!(!p.is_null());
        let skip = p.align_offset(PAGE);
        // SAFETY: there is a page more than was asked for.
        Self(unsafe { p.add(skip) }, skip, layout)
    }
}
impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: allocated in `new` with this layout.
        unsafe { std::alloc::dealloc(self.0.sub(self.1), self.2) }
    }
}

/// What a run over a file carries from chunk to chunk.
struct State {
    run: V,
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
    /// The `case` among the last 32 tokens
    cases: u32,
}

pub struct Pda {
    hot: Block,
    out: Block,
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
    open: [u32; ROOM / 32 + 4],
    close: [u32; ROOM / 32 + 4],
    none: [u32; ROOM / 32 + 4],
    /// By depth, the number of the last event there, see `far`.
    slots: [u32; 256],
    /// The stacks the streams started with.
    starts: [[u16; 144]; STREAMS],
    /// How many tokens `colons` went back over in this file.
    searched: usize,
    /// Since the start: streams that had to run again, tokens that `looks` had to judge, words that `word` looked at.
    pub repeated: usize,
    pub looked: usize,
    pub worded: usize,
    pub why: Option<Stop>,
    /// 0 for as many as pay by the number of tokens.
    pub streams: usize,
    /// Columns and depths in one lane of pairs.
    pub pairs: bool,
    /// The file has been refused once, and `classify` now asks more about colons and `case`.
    careful: bool,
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
pub static TAILS: [u8; 16] = {
    let mut t = [0; 16];
    t[k::TemplateTail as usize] = 0xFF;
    t[k::RegExp as usize] = 0xFF;
    t[k::TemplateNoSub as usize] = 0xFF;
    assert!(k::TemplateTailCooked % 16 == k::RegExp && k::TemplateNoSubCooked % 16 == k::Number);
    t
};
/// Where a name in front of `:` is a key or a label by the token before it, by kind minus 32 for 32 to 47. A name or literal
/// there ends a statement, like `}`.
pub static LEAD: [u8; 16] = {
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
pub static BEFORE: [u8; 16] = {
    let mut t = [0; 16];
    let on = [k::KwBreak, k::KwContinue, k::KwReturn, k::KwDo, k::KwElse, k::KwNull, k::KwThis, k::KwTrue, k::KwFalse, k::KwDebugger, k::KwYield];
    // The names among the keywords are in with others.
    assert!(k::KwAsync % 16 == k::KwNull % 16 && k::KwOf % 16 == k::KwDo % 16 && k::KwFrom % 16 == k::KwElse % 16 && k::KwAs % 16 == k::KwThis % 16);
    let mut i = 0;
    while i < on.len() {
        t[on[i] as usize % 16] = 0xFF;
        i += 1;
    }
    t
};
/// What follows `case` only if that is a name, and `(`, which follows both, by the low half of the kind minus 32.
static NAMED: [u8; 16] = {
    let mut t = [0; 16];
    let on = [k::LParen, k::Eq, k::Semi, k::Comma, k::RBrace];
    let mut i = 0;
    while i < on.len() {
        t[(on[i] - 32) as usize % 16] = 0xFF;
        i += 1;
    }
    t
};
/// Sets of kinds as products: a kind is in if column and row have a bit in common. Rows are the high halves.
pub const fn product<const N: usize>(rects: &[(u8, &[u8]); N]) -> ([u8; 16], [u8; 16]) {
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
pub static EVENTS: ([u8; 16], [u8; 16]) = {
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
pub const FRONT_OF: u8 = 1;
/// Nothing to look at if `;` or `}` follows.
pub const ALONE: u8 = 2;
/// A word that may be a name.
pub const WORD: u8 = 4;
/// A label may follow.
pub const JUMP: u8 = 8;
pub static WHAT: [u8; 256] = {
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
pub fn gap_of(i: usize, what: u8) -> usize {
    i - ((what & FRONT_OF != 0) & (i != 0)) as usize
}

/// Whether a line ends in the gap whose end and start are `p`, next to token `i`.
#[inline(always)]
pub unsafe fn breaks_in(t: &Tape, p: u64, i: usize) -> bool {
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
pub unsafe fn breaks(t: &Tape, j: usize) -> bool {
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
        let streams = std::env::var("STREAMS").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        Self {
            hot: Block::new(HOT),
            out: Block::new(FRONT + 3 * STRIDE + BACK),
            far: Far::default(),
            list: vec![0; ROOM + 64],
            gaps: vec![0; ROOM + 64],
            words: Vec::new(),
            marks: Vec::new(),
            blocks: Vec::new(),
            events: [0; ROOM / 32 + 2],
            open: [0; ROOM / 32 + 4],
            close: [0; ROOM / 32 + 4],
            none: [0; ROOM / 32 + 4],
            slots: [0; 256],
            starts: [[0; 144]; STREAMS],
            searched: 0,
            repeated: 0,
            looked: 0,
            worded: 0,
            why: None,
            streams,
            pairs: false,
            careful: false,
        }
    }
}

/// 1 for a closing bracket, -1 for an opening one
fn nest(x: u8) -> i32 {
    matches!(x, k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked) as i32
        - matches!(x, k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked) as i32
}

impl Pda {
    pub fn reserve(&mut self, n: usize) {
        room(&mut self.words, n + 64);
        room(&mut self.marks, n + 64);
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
            let mut s = State { run: zero(), deepest: zero(), seen: 0, word: 0, words: 0, marks: 0, far: 0, before: 0, carry: false, cases: 0 };
            let hot = self.hot.0;
            *hot.add(SLOTS).cast::<u16>() = START;
            *hot.add(D).sub(1) = 0;
            let mut base = 0;
            loop {
                let to = all.min(base + STEP);
                let want = all.min(to + AHEAD);
                if s.seen < want {
                    let blocks = (want - s.seen).div_ceil(32);
                    self.classify::<false, false>(t, base, s.seen, blocks, &mut s);
                    self.settle::<false>(t, base, s.seen, blocks, &mut s).unwrap();
                    s.seen += 32 * blocks;
                }
                let c = hot.add(C);
                while s.word < s.words && self.words[s.word] as usize <= to {
                    let i = self.words[s.word] as usize;
                    Self::word::<false>(t, t.padded_kinds(), c.add(i - base), c, i);
                    s.word += 1;
                }
                if run && to - base == STEP {
                    self.cuts(STREAMS, EACH);
                }
                f(hot, to - base);
                if run {
                    self.run::<false>(to - base, &mut |_| {});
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

    /// Columns and depths of `blocks` times 32 tokens from token `from` on; the chunk begins at token `base`. With `CAREFUL` also right for colons and `case`
    /// in rare places, a label in the line behind `a++`, `case a, b:` and methods called `case`, which cost others about 2 %.
    #[inline(never)]
    unsafe fn classify<const PAIRS: bool, const CAREFUL: bool>(&mut self, t: &Tape, base: usize, from: usize, blocks: usize, s: &mut State) {
        unsafe {
            let kinds = t.padded_kinds();
            let hot = self.hot.0;
            let depth = self.depth();
            let (mut run, mut deepest) = (s.run, s.deepest);
            let mut last = b(at!(hot, D + from - base - 1));
            for w in 0..blocks {
                let i = from + 32 * w;
                let x = min(ld(kinds.add(i)), b(LAST));
                let xb = ld(kinds.add(i).sub(1));
                let xbb = ld(kinds.add(i).sub(2));
                let xa = ld(kinds.add(i + 1));
                let mut v = add(x, and(eq(x, b(k::Ident)), lut_low(&NEXT, sub(xa, b(k::LBrace)))));

                // The colon of a key, a label or `default` closes nothing. A name stands in front of it, and something in
                // front of that at which a conditional's middle cannot begin.
                let colon = eq(x, b(k::Colon));
                let other = or(or(gt(xb, b(31)), eq(xb, b(k::TemplateNoSubCooked))), lut16(&TAILS, xb));
                let lead = lut16(&LEAD, adds(max(xbb, b(k::RBrace)), b(80)));
                let mut free = and(andnot(other, lead), colon);
                // `] :`, `: x :`, and `++` and keywords behind which a label or `default` may stand.
                let mut odd = or(eq(xb, b(k::RBracket)), or(eq(xbb, b(k::Colon)), lut16(&BEFORE, xor(xbb, b(128)))));
                if CAREFUL {
                    odd = or(odd, or(eq(xbb, b(k::PlusPlus)), eq(xbb, b(k::MinusMinus))));
                }
                let odd = mask(and(odd, colon));
                if unlikely(odd != 0) {
                    let last = hot.add(C + i - base).sub(2);
                    free = Self::colons(t, i, free, odd, [at!(last, 0) == col::COLON, at!(last, 1) == col::COLON], &mut self.searched);
                }
                let case = eq(x, b(k::KwCase));
                if CAREFUL {
                    // `case a, b:` against `{ a, b: c }`
                    let cases = mask(case);
                    if unlikely((cases | s.cases) != 0) {
                        let listed = mask(and(free, eq(xbb, b(k::Comma))));
                        if listed != 0 {
                            free = Self::listed(kinds, i, free, listed);
                        }
                    }
                    s.cases = cases;
                }
                v = add(v, and(free, b(col::COLON - k::Colon)));

                let low = and(x, b(15));
                let high = and(_mm256_srli_epi16::<4>(x), b(15));
                let set = and(lut16(&BRACKETS.0, low), lut16(&BRACKETS.1, high));
                // `.case`, `case:` and `case(a) {` open nothing.
                let mut named = or(eq(xb, b(k::Dot)), eq(xa, b(k::Colon)));
                if CAREFUL {
                    let doubt = mask(and(case, lut16(&NAMED, sub(xa, b(32)))));
                    if unlikely(doubt != 0) {
                        named = or(named, Self::named(kinds, i, doubt));
                    }
                }
                let named = and(named, case);
                if CAREFUL {
                    // Behind the other `case` stands an expression, so the table must not take these for one of them. `enum` is always a name.
                    v = sel(v, b(k::KwEnum), named);
                }
                let set = andnot(or(free, named), set);
                let delta = or(min(set, b(1)), gt(set, b(15)));
                let d = sum(delta, &mut run);
                // On a common tape a bracket may not stay open where a file ends.
                let open = andnot(eq(d, zero()), eq(x, b(k::Eof)));
                deepest = max(deepest, or(d, open));
                let event = and(lut16(&EVENTS.0, low), lut16(&EVENTS.1, high));
                *self.events.get_unchecked_mut(w) = !mask(eq(event, zero()));

                sv(hot.add(C + i - base), v);
                sv(hot.add(D + i - base), d);
                if PAIRS {
                    let front = _mm256_alignr_epi8::<15>(d, _mm256_permute2x128_si256::<0x21>(last, d));
                    let (x, y) = (_mm256_unpacklo_epi8(v, front), _mm256_unpackhi_epi8(v, front));
                    sv(hot.add(P + 2 * (i - base)), _mm256_permute2x128_si256::<0x20>(x, y));
                    sv(hot.add(P + 2 * (i - base) + 32), _mm256_permute2x128_si256::<0x31>(x, y));
                    last = d;
                }
                sv(depth.add(i), d);
            }
            *self.events.get_unchecked_mut(blocks) = 0;
            s.run = run;
            s.deepest = deepest;
        }
    }

    /// Which of the `case` in `m` are names of methods and fields. The others open a clause.
    #[cold]
    #[inline(never)]
    unsafe fn named(kinds: *const u8, i: usize, mut m: u32) -> V {
        unsafe {
            let mut lane = [0u8; 32];
            while m != 0 {
                let at = m.trailing_zeros() as usize;
                m &= m - 1;
                lane[at] = Self::is_name(kinds, i + at) as u8 * 0xFF;
            }
            ld(lane.as_ptr())
        }
    }
    /// Whether the `case` at `i` is a name, as in `case(a) {`, `case = 1` and `case;`, and does not open a clause, as in `case (a):`.
    unsafe fn is_name(kinds: *const u8, i: usize) -> bool {
        unsafe {
            let mut j = i + 1;
            if at!(kinds, j) != k::LParen {
                return matches!(at!(kinds, j), k::Eq | k::Semi | k::Comma | k::RBrace);
            }
            // Nobody has more parameters than that.
            let end = j + 256;
            let mut open = 0;
            while j < end && at!(kinds, j) != k::Eof {
                open += (at!(kinds, j) == k::LParen) as i32 - (at!(kinds, j) == k::RParen) as i32;
                j += 1;
                if open == 0 {
                    return at!(kinds, j) == k::LBrace;
                }
            }
            false
        }
    }
    /// Takes the colons of `case a, b:` out of `free`. `m` are those behind a comma and one more token. A clause with more than 32 tokens may be missed.
    #[cold]
    #[inline(never)]
    unsafe fn listed(kinds: *const u8, i: usize, free: V, mut m: u32) -> V {
        unsafe {
            let mut lane = [0u8; 32];
            sv(lane.as_mut_ptr(), free);
            while m != 0 {
                let at = m.trailing_zeros() as usize;
                m &= m - 1;
                let mut j = i + at - 2;
                let mut open = 0;
                while j > i.saturating_sub(32) {
                    j -= 1;
                    let x = at!(kinds, j);
                    open += nest(x);
                    if open < 0 || open == 0 && matches!(x, k::Colon | k::Semi) {
                        break;
                    }
                    if open == 0 && x == k::KwCase && !matches!(at!(kinds.add(j).sub(1), 0), k::Dot | k::OptionalChain) && !Self::is_name(kinds, j) {
                        lane[at] = 0;
                        break;
                    }
                }
            }
            ld(lane.as_ptr())
        }
    }

    /// `[key]: value` against `a ? [b] : c`, `case a: label:` against `a ? b ? c : d : e`, `else label:`. Adds the colons
    /// that close nothing to `free`. `last` says it for the two tokens in front of token `i`. Counts in `steps` how far it had to go back, and gives
    /// up with `TOO_MANY` if that is too much.
    #[cold]
    #[inline(never)]
    pub unsafe fn colons(t: &Tape, i: usize, free: V, mut m: u32, last: [bool; 2], steps: &mut usize) -> V {
        unsafe {
            let kinds = t.padded_kinds();
            let mut lane = [0u8; 32];
            sv(lane.as_mut_ptr(), free);
            while m != 0 {
                let at = m.trailing_zeros() as usize;
                m &= m - 1;
                let colon = i + at;
                let mut open = 0;
                if *steps > MOST * colon + MORE {
                    *steps = TOO_MANY;
                    break;
                }
                if at!(kinds, colon - 1) == k::RBracket {
                    // Square brackets match each other whatever stands between them. Mostly nothing else is nested.
                    let v = ld(kinds.add(colon - 1).sub(32));
                    let (o, c) = (mask(eq(v, b(k::LBracket))), mask(eq(v, b(k::RBracket))));
                    let mut j = (colon - 1).wrapping_sub(1 + o.leading_zeros() as usize);
                    if unlikely(o <= c) {
                        j = colon - 1;
                        loop {
                            *steps += 1;
                            open += (at!(kinds, j) == k::RBracket) as i32 - (at!(kinds, j) == k::LBracket) as i32;
                            // More than that many brackets in each other: the file will be refused.
                            if open == 0 || j == 0 || open > MAX_DEPTH as i32 {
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
                    let label = match before {
                        KwBreak | KwContinue | KwReturn | KwDo | KwElse | KwNull | KwThis | KwTrue | KwFalse | KwDebugger => true,
                        // Names, which only the end of a line can separate from another one
                        KwAsync | KwOf | KwFrom | KwAs => true,
                        // `yield` and a label in the next line, against `a ? yield b : c`
                        KwYield => breaks(t, colon - 2),
                        // `a++` and a label in the next line, against `a ? ++b : c`
                        PlusPlus | MinusMinus => {
                            let target = at!(kinds.add(colon).sub(3), 0);
                            matches!(target, Ident | IdentEscaped | PrivateIdent | PrivateIdentEscaped | RParen | RBracket | KwAsync | KwOf | KwFrom | KwAs)
                        }
                        _ => false,
                    };
                    lane[at] = label as u8 * 0xFF;
                    continue;
                }
                // Does the colon before the name belong to a conditional? Then so does this one. A label's does not.
                if if at < 2 { last[at] } else { lane[at - 2] != 0 } {
                    lane[at] = 0xFF;
                    continue;
                }
                let mut pending = 0;
                let mut conditional = false;
                let mut j = colon - 2;
                while j > 0 {
                    j -= 1;
                    *steps += 1;
                    let x = at!(kinds, j);
                    open += nest(x);
                    if open < 0 {
                        break;
                    }
                    if open > 0 {
                        continue;
                    }
                    match x {
                        // More than that many conditionals in each other: the file will be refused.
                        k::Colon if pending == MAX_DEPTH as i32 => {
                            conditional = true;
                            break;
                        }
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

    /// Looks at the tokens that depend on line breaks and leaves those that need more in `words`.
    ///
    /// Spans and text are read here and there only, and in a long file they have left the near caches, so three short loops
    /// ask for them ahead of time.
    #[inline(never)]
    unsafe fn settle<const PAIRS: bool>(&mut self, t: &Tape, base: usize, from: usize, blocks: usize, s: &mut State) -> Result<(), Stop> {
        unsafe {
            const { assert!(std::mem::offset_of!(Span, start) == 0 && std::mem::offset_of!(Span, end) == 4 && size_of::<Span>() == 8) };
            let kinds = t.padded_kinds();
            let hot = self.hot.0;
            let depth = self.depth();
            let list = self.list.as_mut_ptr();
            let gaps = self.gaps.as_mut_ptr();
            let words = self.words.as_mut_ptr();
            let all = flatten_pairs(&self.events[..blocks.next_multiple_of(2)], list);
            let mut count = 0;
            let mut w = s.words;
            for e in 0..all {
                let i = from + at!(list, e) as usize;
                let what = at!(WHAT.as_ptr(), at!(kinds, i) as usize);
                let next = at!(kinds, i + 1);
                *list.add(count) = i as u32;
                // Nothing can be broken off between `return` and `;`.
                let ends = (next == k::Semi) | (next == k::RBrace);
                count += !(ends & (what & ALONE != 0)) as usize;
                *words.add(w) = i as u32;
                w += ((what & WORD != 0) | (what & JUMP != 0) & (next == k::Ident)) as usize;
                _mm_prefetch::<_MM_HINT_T0>(t.spans.as_ptr().add(gap_of(i, what)).cast::<u8>().add(4).cast());
            }
            s.words = w;
            for e in 0..count {
                let i = at!(list, e) as usize;
                let what = at!(WHAT.as_ptr(), at!(kinds, i) as usize);
                // The end of one and the start of the next lie next to each other.
                let p = t.spans.as_ptr().add(gap_of(i, what)).cast::<u8>().add(4).cast::<u64>().read_unaligned();
                *gaps.add(e) = p;
                _mm_prefetch::<_MM_HINT_T0>(t.src.as_ptr().wrapping_add(p as u32 as usize).cast());
            }
            let mut arrows = 0;
            for e in 0..count {
                let i = at!(list, e) as usize;
                let x = at!(kinds, i);
                let nl = breaks_in(t, at!(gaps, e), i) && (i != 0 || at!(WHAT.as_ptr(), x as usize) & FRONT_OF == 0);
                *hot.add(C + i - base) = BROKEN[x as usize][nl as usize];
                if PAIRS {
                    *hot.add(P + 2 * (i - base)) = BROKEN[x as usize][nl as usize];
                }
                // The list is overwritten behind its reader.
                *list.add(arrows) = i as u32;
                arrows += ((x == k::Arrow) & (at!(kinds.add(i).sub(1), 0) == k::RParen)) as usize;
            }
            for e in 0..arrows {
                let close = at!(list, e) as usize - 1;
                let Some(o) = opener(depth, close, at!(depth, close)) else { continue };
                if unlikely(o < base) {
                    return Err(Stop(o, "long parameters"));
                }
                let p = hot.add(C + o - base);
                if *p == k::LParen {
                    *p = col::LPA;
                    if PAIRS {
                        *hot.add(P + 2 * (o - base)) = col::LPA;
                    }
                }
            }
            Ok(())
        }
    }

    /// The name behind `break` and `continue` is a label; `async`, `of`, `from` and `as` may be names themselves.
    #[inline(never)]
    unsafe fn word<const PAIRS: bool>(t: &Tape, kinds: *const u8, c: *mut u8, first: *mut u8, i: usize) {
        unsafe {
            // `first` is the start of the columns, from which the pairs are at a fixed distance, too.
            let set = |by: isize, x: u8| {
                *c.offset(by) = x;
                if PAIRS {
                    *first.add(P - C).offset(2 * (c.offset_from(first) + by)) = x;
                }
            };
            let (x, before, behind) = (at!(kinds, i), at!(kinds.add(i).sub(1), 0), at!(kinds, i + 1));
            // `break of`, and neither `for (a.break of b)` nor `break continue`.
            let jump = matches!(before, k::KwBreak | k::KwContinue)
                && !matches!(x, k::KwBreak | k::KwContinue)
                && !matches!(at!(kinds.add(i).sub(2), 0), k::Dot | k::OptionalChain);
            if jump && !breaks(t, i - 1) {
                set(0, col::LBL);
                return;
            }
            match x {
                k::KwBreak | k::KwContinue => {
                    if !breaks(t, i) {
                        set(1, col::LBL);
                    }
                    return;
                }
                // `for (x of (..))`
                k::KwOf if behind != k::Colon && matches!(before, k::Ident | k::IdentEscaped | k::RBracket | k::RBrace | k::RParen) => return,
                // `export {} from`, where no semicolon can be missing
                k::KwFrom if behind != k::Colon && before == k::RBrace => return,
                k::KwAs => {
                    // In lists of imports and exports only: `{ a as b, c as d }`, and not in `[a, typeof as in b]`.
                    let named = |x: u8| matches!(x, k::Ident | k::IdentEscaped | k::String | k::StringCooked) || x >= 128;
                    let list = i > 1 && matches!(at!(kinds.add(i).sub(2), 0), k::LBrace | k::Comma);
                    let ends = matches!(at!(kinds, i + 2), k::Comma | k::RBrace);
                    if list && named(before) && named(behind) && (ends || !matches!(behind, k::KwIn | k::KwInstanceof)) {
                        set(-1, col::IDAS);
                        return;
                    }
                }
                k::KwAsync => {
                    let member = matches!(before, k::LBrace | k::Comma | k::Semi | k::RBrace | k::KwStatic);
                    // A name that is looked at after this one, or a word of the language as the name of a method.
                    let word = behind >= 128 || behind == k::IdentEscaped;
                    let own = !breaks(t, i)
                        && match at!(c, 1) {
                            k::KwFunction | col::IDA | col::LPA | col::IDP | k::String | k::StringCooked | k::Number | k::BigInt | k::PrivateIdent | k::PrivateIdentEscaped => true,
                            k::LBracket | k::Star => member,
                            _ => word && (member && at!(kinds, i + 2) == k::LParen || at!(kinds, i + 2) == k::Arrow),
                        };
                    if own {
                        return;
                    }
                }
                _ => {}
            }
            let plain = if matches!(x, k::KwOf | k::KwFrom | k::KwAs) { x } else { k::Ident };
            let x = match behind {
                k::Colon => col::IDC,
                k::Arrow => col::IDA,
                k::LParen => col::IDP,
                _ => plain,
            };
            set(0, x);
        }
    }

    /// Runs the automaton over `n` tokens from the start of the chunk. The stack of the first stream is filled.
    #[inline(always)]
    unsafe fn run<const PAIRS: bool>(&mut self, n: usize, mark: &mut dyn FnMut(usize)) {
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
            if n == STEP && streams == STREAMS {
                if PAIRS { kernels::full_pairs(hot, steps()) } else { kernels::full(hot, steps()) }
                self.check(streams, each);
            } else {
                let mut from = [0usize; STREAMS];
                for (j, p) in from.iter_mut().enumerate().take(streams) {
                    *p = j * each;
                }
                let kernels = if PAIRS { &kernels::RUN_PAIRS } else { &kernels::RUN };
                kernels[streams - 1](hot, steps(), &from, each / 4);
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
            let table = steps();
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
            let mut id = *RESETS_OF.get_unchecked(s / ROW) as usize;
            let (mut i, mut s) = (from, s);
            // Behind the last token that fixes the state it is known.
            while to - i > NEAR && id != 0 {
                let reset = &*RESETS.0.as_ptr().cast::<Reset>().add(id);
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

    /// Splits what the automaton wrote for tokens `base..to` into roles, keys and limits, and settles the marked ones.
    #[inline(never)]
    unsafe fn split(&mut self, t: &Tape, out: &mut Out, base: usize, to: usize, s: &mut State) -> Result<(), Stop> {
        unsafe {
            const HIGH: [u8; 16] = [0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 240];
            const TOP: [u8; 16] = [15, 31, 47, 63, 79, 95, 111, 127, 143, 159, 175, 191, 207, 223, 239, 255];
            const HALVES: [u8; 16] = [0, 2, 4, 6, 8, 10, 12, 14, 1, 3, 5, 7, 9, 11, 13, 15];
            let hot = self.hot.0;
            let (depth, key, role) = (self.depth(), self.key(), out.role.as_mut_ptr());
            let blocks = (to - base).div_ceil(32);
            let halves = row(HALVES.as_ptr());
            for w in 0..blocks {
                let i = base + 32 * w;
                let p = hot.add(R + 64 * w);
                let (r0, r1) = (shuf(ld(p), halves), shuf(ld(p.add(32)), halves));
                let r = _mm256_permute4x64_epi64::<0xD8>(_mm256_unpacklo_epi64(r0, r1));
                let x = _mm256_permute4x64_epi64::<0xD8>(_mm256_unpackhi_epi64(r0, r1));
                let (front, behind) = (ld(depth.add(i).sub(1)), ld(depth.add(i)));
                sv(role.add(i), r);
                sv(key.add(i), or(lut16(&HIGH, front), and(x, b(15))));
                sv(hot.add(L + 32 * w), sub(lut16(&TOP, behind), and(_mm256_srli_epi16::<4>(x), b(15))));
                *self.open.get_unchecked_mut(LAG / 32 + w) = mask(gt(behind, front));
                *self.close.get_unchecked_mut(LAG / 32 + w) = mask(gt(front, behind));
                *self.events.get_unchecked_mut(w) = mask(eq(max(r, b(SPECIAL)), r));
            }
            // Behind the end the lane still holds something older.
            if to % 32 != 0 {
                *self.events.get_unchecked_mut(blocks - 1) &= (1 << (to % 32)) - 1;
            }
            *self.events.get_unchecked_mut(blocks) = 0;
            *self.open.get_unchecked_mut(LAG / 32 + blocks) = 0;
            *self.close.get_unchecked_mut(LAG / 32 + blocks) = 0;
            let list = self.list.as_mut_ptr();
            let count = flatten_pairs(&self.events[..blocks.next_multiple_of(2)], list);
            let mut marks = s.marks;
            for e in 0..count {
                let i = base + at!(list, e) as usize;
                let raw = at!(role, i);
                let (x, why) = *SPECIALS.get_unchecked((raw - SPECIAL) as usize);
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
                    if unlikely(kept || i == 0 || !breaks(t, i - 1)) {
                        late |= ASI;
                    }
                }
                *self.marks.as_mut_ptr().add(marks) = i as u32 | (late as u32) << 28;
                marks += (late != 0) as usize;
            }
            s.marks = marks;
            if t.module { self.top(role, base, to) } else { Ok(()) }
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
                let d = crate::spans::ends::<{ crate::spans::K }>(key.add(i), limit);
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

    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        self.careful = false;
        let first = self.once(t, out, mark);
        if likely(first.is_ok()) {
            return first;
        }
        self.careful = true;
        self.once(t, out, mark)
    }
    #[inline(always)]
    fn once(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        if self.pairs { self.go::<true>(t, out, mark) } else { self.go::<false>(t, out, mark) }
    }
    fn go<const PAIRS: bool>(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        let all = t.n + 1;
        assert!(t.kinds.len() >= t.n + 8 && t.spans.len() >= t.n + 8 && out.role.len() >= t.n + 64);
        if all >= MAX_TOKENS {
            return Err(Stop(0, "too long"));
        }
        self.reserve(t.n);
        // SAFETY: windows and lanes have room for what the loop bounds allow, the lists for a position per token.
        unsafe {
            mark(0);
            let hot = self.hot.0;
            let (depth, key) = (self.depth(), self.key());
            *hot.add(SLOTS).cast::<u16>() = START;
            *hot.add(D).sub(1) = 0;
            self.slots = [self.far.to.len() as u32 - 1; 256];
            self.blocks.clear();
            self.searched = 0;
            let mut s = State { run: zero(), deepest: zero(), seen: 0, word: 0, words: 0, marks: 0, far: 0, before: 0, carry: false, cases: 0 };
            let mut base = 0;
            loop {
                let to = all.min(base + STEP);
                let want = all.min(to + AHEAD);
                if s.seen < want {
                    let blocks = (want - s.seen).div_ceil(32);
                    if unlikely(self.careful) {
                        self.classify::<PAIRS, true>(t, base, s.seen, blocks, &mut s)
                    } else {
                        self.classify::<PAIRS, false>(t, base, s.seen, blocks, &mut s)
                    }
                    mark(1);
                    if mask(eq(min(s.deepest, b(MAX_DEPTH)), s.deepest)) != !0 {
                        return Err(Stop(base, "depth"));
                    }
                    if unlikely(self.searched >= TOO_MANY) {
                        return Err(Stop(base, "too many searches"));
                    }
                    self.settle::<PAIRS>(t, base, s.seen, blocks, &mut s)?;
                    s.seen += 32 * blocks;
                }
                while s.word < s.words && at!(self.words.as_ptr(), s.word) as usize <= to {
                    let i = at!(self.words.as_ptr(), s.word) as usize;
                    Self::word::<PAIRS>(t, t.padded_kinds(), hot.add(C + i - base), hot.add(C), i);
                    s.word += 1;
                }
                mark(2);
                let last = to == all;
                self.run::<PAIRS>(to - base, mark);
                if last {
                    // Behind the end the lanes still hold something older.
                    for j in 0..4 {
                        sv(hot.add(R + 2 * (to - base) + 32 * j), zero());
                    }
                }
                self.split(t, out, base, to, &mut s)?;
                if last {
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
                let (from, upto) = (base.saturating_sub(LAG), if last { all } else { to - LAG });
                self.ends(base, from, upto);
                mark(6);
                self.far(base, from, upto, &mut s);
                mark(7);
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
                if PAIRS {
                    let mut j = 0;
                    while j < 2 * (s.seen - to) {
                        sv(hot.add(P + j), ld(hot.add(P + 2 * STEP + j)));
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
            self.looked += s.marks;
            self.worded += s.words;
            self.looks(t, out, s.marks)?;
            mark(8);
        }
        Ok(())
    }
}
pub const PASSES: [&str; 8] = ["classify", "settle", "cut", "automaton", "split", "ends", "far", "looks"];

/// The nearest token in `from..i` in front of which the depth is `d` or less.
#[inline(always)]
pub unsafe fn opener_from(depth: *const u8, from: usize, i: usize, d: u8) -> Option<usize> {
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
pub unsafe fn behind(depth: *const u8, mut i: usize, d: u8) -> usize {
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
pub unsafe fn flatten_pairs(masks: &[u32], out: *mut u32) -> usize {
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
