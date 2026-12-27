//! The parser. A run over a file, in chunks of `STEP` entries so that everything stays in the first two caches:
//!
//! * `read`, 4,096 tokens at a time: `classify` looks up what each token is next to its neighbours and whether an operand joins the token behind
//!   it, `settle` corrects what depends on line breaks, `squeeze` drops the joined operands, `depths` sums up the brackets, and the
//!   parentheses in front of each `=>` are found.
//! * `run`: the automaton, eight stretches of the chunk in turns. `cut` finds the states at their beginnings.
//! * `split`: the lanes of the tree from the four bytes each step gives, and the marked entries.
//! * `ends` and `far`: how far everything reaches.
//! * `looks`, at the end: the marked entries again.
use super::columns::*;
use super::columns::{BREAK, CASE, CONTINUE};
use super::cut::{LOWER, Reset, UPPER};
use super::kernels;
use super::made::ROW;
use super::table::{MARKED, NOT};
use super::view::{STARTS, View, token};
use crate::kinds as k;
use crate::pda::auto::{Block, Pages, Pda, Stop, TOO_MANY, behind, breaks, breaks_in, flatten_pairs, opener_from, product};
use crate::pda::r#gen::{ASI, CHECK, LOOSE, SPECIAL};
use crate::read::opener;
use crate::roles::*;
use crate::simd::*;
use crate::spans::Far;
use crate::tape::{Out, Tape, room};

pub const STREAMS: usize = 8;
/// Entries per stream in a full chunk: an odd number of cache lines.
pub const EACH: usize = 33 * 64;
pub const STEP: usize = STREAMS * EACH;
/// Entries made ahead of the automaton: parameters of an arrow function may be this long.
const AHEAD: usize = 2560;
/// Tokens read at a time.
const BATCH: usize = 4096;
const WORDS: usize = BATCH / 64;
/// What is kept of the chunk before.
const KEEP: usize = 64;
const ROOM: usize = KEEP + STEP + AHEAD + BATCH + 128;
/// `ends` and `far` stay this far behind, because they look ahead.
const LAG: usize = 64;
/// Longest distance in the lane `span`. Within 8 entries the depth cannot rise by 8, so that differences of keys are right.
pub const K: usize = 8;

// Everything the hot loops touch lies at a fixed distance from one address.
/// Bytes of stack per stream: a state per depth.
pub const SLOT: usize = 448;
pub const SLOTS: usize = 0;
/// Columns of entries.
pub const C: usize = 4096 + KEEP;
/// Depth behind the entry.
pub const D: usize = C + ROOM + 64 * 5;
/// Four bytes per entry: raw role of the main token; level | (14 - bound) << 4; raw role of the operand; 0.
pub const R: usize = (D + ROOM + 64 * 5) & !63;
/// The highest key that does not end what an entry opens, plus one.
const L: usize = R + 4 * (STEP + 64) + 64 * 7;
/// Columns of the tokens of a batch.
const Q: usize = (L + STEP + 64 * 7) & !63;
const HOT: usize = Q + BATCH + 64;

const MAX_DEPTH: u8 = 120;
/// So few entries are read one by one without looking for one that fixes the state.
const NEAR: usize = 4;
const MAX_TOKENS: usize = 1 << 23;
const STRIDE: usize = MAX_TOKENS + 64 * 37;
const FRONT: usize = 64;
const BACK: usize = 256;
// What `build.rs` made of the grammar, see `made`: `START`, `MAINS`, `OPERANDS` (role and reasons of the raw roles from `SPECIAL` and from
// `MARKED` on), `RESETS_OF`, the table and the resets.
include!(concat!(env!("OUT_DIR"), "/jl.rs"));
static STEPS: &Pages<[u8]> = &Pages(*include_bytes!(concat!(env!("OUT_DIR"), "/jl.steps")));
static RESETS: &Pages<[u8]> = &Pages(*include_bytes!(concat!(env!("OUT_DIR"), "/jl.resets")));
/// By state and column: state of this frame, state of the frame a bracket opens, and the four bytes at `R`.
#[inline(always)]
pub fn steps() -> *const u64 {
    STEPS.0.as_ptr().cast()
}

/// What a run over a file carries from chunk to chunk.
struct State {
    deepest: V,
    /// Tokens read, and the entries made of them.
    tokens: usize,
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
impl State {
    fn new() -> Self {
        State { deepest: zero(), tokens: 0, seen: 0, word: 0, words: 0, marks: 0, far: 0, before: 0, carry: false }
    }
}

pub struct Jl {
    hot: Block,
    out: Block,
    far: Far,
    list: Vec<u32>,
    gaps: Vec<u64>,
    /// Contextual words, in order.
    words: Vec<u32>,
    marks: Vec<u32>,
    /// Entries of blocks at the top of a module.
    blocks: Vec<u32>,
    /// See `View`.
    joined: Vec<u64>,
    rank: Vec<u32>,
    sel: Vec<u32>,
    entries: usize,
    /// Per 64 tokens of the batch: those with an operand joined in front.
    with: [u64; WORDS + 1],
    /// Per 32 tokens of the batch: events for `settle`. Per 32 entries of the chunk: marked ones.
    events: [u32; ROOM / 32 + 2],
    /// Per 32 entries of the chunk: opening and closing brackets, entries without a span.
    open: [u32; ROOM / 32 + 4],
    close: [u32; ROOM / 32 + 4],
    none: [u32; ROOM / 32 + 4],
    slots: [u32; 256],
    starts: [[u16; 144]; STREAMS],
    /// Leaves out the list of far closers.
    pub lazy: bool,
    /// `case` in front of a colon, see `odd`.
    cases: Vec<u32>,
    cased: usize,
    /// Whether the last two tokens that `classify` saw are colons that close nothing.
    last: [bool; 2],
    /// How many tokens `Pda::colons` went back over in this file.
    searched: usize,
    pub repeated: usize,
    pub why: Option<Stop>,
    /// 0 for as many as pay by the number of entries.
    pub streams: usize,
}

macro_rules! at { ($p:expr, $i:expr) => { *$p.add($i) }; }

/// Bits 0 to 4: opens. Bits 5 and 6: closes. By column.
static BRACKETS: ([u8; 16], [u8; 16]) = {
    use main::*;
    assert!(RC == 128 && RP == 129 && RB == 130 && COLC == 135 && LP == 131 && LB == 132 && QUES == 136 && CASE == 32 && LPA == 83);
    assert!(NUMBER[k::LBrace as usize] == 1 && NUMBER[k::TemplateHead as usize] == 64 && NUMBER[k::TemplateHeadCooked as usize] == 65);
    assert!(NUMBER[k::TemplateTail as usize] == 189 && NUMBER[k::TemplateTailCooked as usize] == 190);
    let (cols, mut rows) = product(&[(8, &[3, 4, 8]), (0, &[1]), (2, &[0]), (4, &[0, 1]), (5, &[3]), (8, &[0, 1, 2, 7]), (11, &[13, 14])]);
    // The sorts of operands in front.
    rows[10] = rows[8];
    rows[12] = rows[8];
    (cols, rows)
};
/// What an event becomes without and with a line break behind it, or in front of `=>` and `++`; 255 if it stays. By number.
static BROKEN: [[u8; 2]; 256] = {
    let mut t = [[255; 2]; 256];
    t[NUMBER[k::KwReturn as usize] as usize][1] = RET0;
    t[NUMBER[k::KwThrow as usize] as usize][1] = THROW0;
    t[NUMBER[k::KwYield as usize] as usize][1] = YIELD0;
    t[INC as usize][1] = INC0;
    t[DEC as usize][1] = INC0;
    t[main::ARROW as usize][1] = ARROW0;
    // Here it is not only the break that counts but also whether a name follows.
    t[BREAK as usize][0] = BREAKL;
    t[CONTINUE as usize][0] = CONTINUEL;
    t
};
/// Words that may be names, by number.
static WORD: [bool; 256] = {
    let mut t = [false; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = is_word(i as u8);
        i += 1;
    }
    t
};
/// Positions of the set bits of a byte, for a shuffle that moves those bytes to the front.
static PICK: [[u8; 8]; 256] = {
    let mut t = [[0; 8]; 256];
    let mut i = 0;
    while i < 256 {
        let (mut m, mut j) = (i, 0);
        while m != 0 {
            t[i][j] = (m as u32).trailing_zeros() as u8;
            m &= m - 1;
            j += 1;
        }
        i += 1;
    }
    t
};

/// The entry of token `i`.
#[inline(always)]
unsafe fn entry(joined: *const u64, rank: *const u32, i: usize) -> usize {
    unsafe {
        let below = *joined.add(i / 64) & ((1 << (i % 64)) - 1);
        *rank.add(i / 64) as usize + i % 64 - below.count_ones() as usize
    }
}

impl Default for Jl {
    fn default() -> Self {
        Self {
            hot: Block::new(HOT),
            out: Block::new(FRONT + 5 * STRIDE + BACK),
            far: Far::default(),
            list: vec![0; ROOM + 64],
            gaps: vec![0; ROOM + 64],
            words: Vec::new(),
            marks: Vec::new(),
            blocks: Vec::new(),
            joined: Vec::new(),
            rank: Vec::new(),
            sel: Vec::new(),
            entries: 0,
            with: [0; WORDS + 1],
            events: [0; ROOM / 32 + 2],
            open: [0; ROOM / 32 + 4],
            close: [0; ROOM / 32 + 4],
            none: [0; ROOM / 32 + 4],
            slots: [0; 256],
            starts: [[0; 144]; STREAMS],
            lazy: false,
            cases: vec![0; BATCH + 64],
            cased: 0,
            last: [false; 2],
            searched: 0,
            repeated: 0,
            why: None,
            streams: std::env::var("STREAMS").ok().and_then(|s| s.parse().ok()).unwrap_or(0),
        }
    }
}

impl Jl {
    pub fn reserve(&mut self, n: usize) {
        room(&mut self.words, n + 64);
        room(&mut self.marks, 2 * n + 64);
        room(&mut self.joined, n / 64 + 4);
        room(&mut self.rank, n / 64 + 4);
        room(&mut self.sel, n / 64 + 4);
        self.far.reserve(n + 128);
    }
    /// Lane `j` of the tape: role, operand, depth, key, span.
    fn lane(&self, j: usize) -> *mut u8 {
        // SAFETY: inside the block.
        unsafe { self.out.0.add(FRONT + j * STRIDE) }
    }
    /// The tree of the last file that was accepted.
    pub fn view<'a>(&'a self, t: &'a Tape<'a>) -> View<'a> {
        View {
            t,
            role: self.lane(0),
            operand: self.lane(1),
            depth: self.lane(2),
            key: self.lane(3),
            span: self.lane(4),
            far: if self.lazy { None } else { Some(&self.far) },
            joined: self.joined.as_ptr(),
            rank: self.rank.as_ptr(),
            sel: self.sel.as_ptr(),
            entries: self.entries,
        }
    }

    /// Reads the next tokens and makes entries of them; the chunk begins at entry `base`.
    #[inline(always)]
    unsafe fn read(&mut self, t: &Tape, base: usize, s: &mut State, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        unsafe {
            let (from, old) = (s.tokens, s.seen);
            let count = BATCH.min(t.n + 1 - from);
            let words = count.div_ceil(64);
            self.classify(t, from, words);
            mark(1);
            let arrows = self.settle(t, from, words, s);
            mark(2);
            self.squeeze(base, from, count, words, s);
            self.depths(base, old, s);
            if mask(eq(min(s.deepest, b(MAX_DEPTH)), s.deepest)) != !0 {
                return Err(Stop(from, "depth"));
            }
            if unlikely(self.searched >= TOO_MANY) {
                return Err(Stop(from, "too many searches"));
            }
            let (hot, depth) = (self.hot.0, self.lane(2));
            for j in 0..arrows {
                let close = entry(self.joined.as_ptr(), self.rank.as_ptr(), self.list[j] as usize) - 1;
                let Some(o) = opener(depth, close, at!(depth, close)) else { continue };
                if unlikely(o < base) {
                    return Err(Stop(from, "long parameters"));
                }
                let p = hot.add(C + o - base);
                if *p == main::LP {
                    *p = LPA;
                }
            }
            mark(3);
            Ok(())
        }
    }

    /// Columns of `words` times 64 tokens from token `from` on.
    #[inline(never)]
    unsafe fn classify(&mut self, t: &Tape, from: usize, words: usize) {
        unsafe {
            let own = t.own.as_ptr().add(64);
            let q = self.hot.0.add(Q);
            // Of the two columns in front of `q`, if they are colons: do they close nothing? A name in front adds 32, a literal 64.
            let ends = |q: *const u8| [at!(q.sub(2), 0) % 32 == main::COLON % 32, at!(q.sub(1), 0) % 32 == main::COLON % 32];
            for w in 0..2 * words {
                let i = from + 32 * w;
                let x = ld(own.add(i));
                let xb = ld(own.add(i).sub(1));
                let xbb = ld(own.add(i).sub(2));

                // Operators of one class are one, and the operand in front joins them.
                let main = xor(x, lut16(&SAME, adds(xor(x, b(LIKE)), b(0x70))));
                let sort = and(lut16(&SORTS, adds(xb, b(0x70))), gt(b(main::JOINED), main));
                let v = add(main, sort);

                // The colon of a key, a label or `default` closes nothing.
                let colon = eq(x, b(main::COLC));
                let lead = or(gt(b(main::COLC), xbb), eq(min(xbb, b(ENDS)), xbb));
                let mut free = andnot(xb, and(colon, lead));
                // `xbb` is an end of file if several files stand on one tape.
                let behind = or(eq(xbb, b(EOF)), eq(max(xbb, b(REGEXP)), xbb));
                let odd = or(or(eq(xb, b(main::RB)), eq(xb, b(CASE))), or(eq(xbb, b(main::COLC)), behind));
                let odd = mask(and(odd, colon));
                if unlikely(odd != 0) {
                    let last = if w == 0 { self.last } else { ends(q.add(32 * w)) };
                    free = self.odd(t, i, free, odd, last);
                }
                sv(q.add(32 * w), add(v, and(_mm256_srli_epi16::<4>(free), b(main::COLON - main::COLC))));

                // `return` and its like, which matter if a line ends behind them, and a few others.
                let rules = lut16(&RULES, adds(xor(x, b(16)), b(0x70)));
                let near = gt(add(x, b(127u8.wrapping_sub(DEC))), b(127 - 3));
                *self.events.get_unchecked_mut(w) = mask(or(rules, or(add(rules, rules), near)));
                self.with.as_mut_ptr().cast::<u32>().add(w).write(!mask(eq(sort, zero())));
            }
            for j in 0..self.cased {
                *q.add(self.cases[j] as usize - from) = CASEN;
            }
            self.cased = 0;
            self.last = ends(q.add(64 * words));
            // Whether the last token is the operand of the first one behind it.
            let next = from + 64 * words;
            let yes = sort_of(at!(own, next - 1)) != 0 && joins(alone(at!(own, next)));
            *self.with.get_unchecked_mut(words) = yes as u64;
        }
    }
    /// The colons of `odd` need more than two tokens. `free` says by the sign which ones close nothing.
    #[cold]
    #[inline(never)]
    unsafe fn odd(&mut self, t: &Tape, i: usize, free: V, mut odd: u32, last: [bool; 2]) -> V {
        unsafe {
            let own = t.own.as_ptr().add(64);
            let mut rest = odd;
            let mut first = [0u8; 32];
            while rest != 0 {
                let colon = i + rest.trailing_zeros() as usize;
                rest &= rest - 1;
                // In front of the first token stands padding.
                let (before, last) = (at!(own.add(colon).sub(2), 0), at!(own.add(colon).sub(1), 0));
                if matches!(before, EOF | REGEXP..) && last < 128 {
                    // The second token of a file, or behind a template or a regular expression that ends a statement.
                    first[colon - i] = 0xFF;
                    odd &= !(1 << (colon - i));
                    continue;
                }
                if last == CASE {
                    // `{ case: 1 }`
                    self.cases[self.cased] = colon as u32 - 1;
                    self.cased += 1;
                    if before != main::COLC {
                        odd &= !(1 << (colon - i));
                    }
                }
            }
            or(Pda::colons(t, i, gt(zero(), free), odd, last, &mut self.searched), ld(first.as_ptr()))
        }
    }

    /// Looks at the tokens that depend on line breaks and leaves words that may be names in `words`, and in `list` every
    /// `=>` behind a `)`, whose number is returned. What stands between two tokens says whether a line ends there. In three
    /// rounds, so that the spans and the text are on their way from memory while the others are looked at.
    #[inline(never)]
    unsafe fn settle(&mut self, t: &Tape, from: usize, blocks: usize, s: &mut State) -> usize {
        unsafe {
            let own = t.own.as_ptr().add(64);
            let q = self.hot.0.add(Q);
            let list = self.list.as_mut_ptr();
            let gaps = self.gaps.as_mut_ptr();
            let words = self.words.as_mut_ptr();
            // End of one token and start of the next. Nothing stands in front of the first token, whose line break is none.
            let gap = |i: usize, x: u8| t.spans.as_ptr().add(i - ((x >= 128) & (i != 0)) as usize).cast::<u8>().add(4).cast::<u64>();
            let all = flatten_pairs(&self.events[..2 * blocks], list);
            let mut count = 0;
            let mut w = s.words;
            for e in 0..all {
                let i = from + at!(list, e) as usize;
                let (x, next) = (at!(own, i), at!(own, i + 1));
                *list.add(count) = i as u32;
                // Nothing can be broken off between `return` and `;`, nothing but a label belongs to `break`, and words are looked at later.
                let done = (x < 128) & ((next == main::SEMI) | (next == main::RC)) | (x <= CONTINUE) & (next != IDENT);
                let word = at!(WORD.as_ptr(), x as usize);
                count += !(done | word) as usize;
                *words.add(w) = i as u32;
                w += word as usize;
                _mm_prefetch::<_MM_HINT_T0>(gap(i, x).cast());
            }
            s.words = w;
            for e in 0..count {
                let i = at!(list, e) as usize;
                let p = gap(i, at!(own, i)).read_unaligned();
                *gaps.add(e) = p;
                _mm_prefetch::<_MM_HINT_T0>(t.src.as_ptr().wrapping_add(p as u32 as usize).cast());
            }
            let mut arrows = 0;
            for e in 0..count {
                let i = at!(list, e) as usize;
                let x = at!(own, i);
                let nl = breaks_in(t, at!(gaps, e), i) & ((i != 0) | (x < 128));
                let y = BROKEN[x as usize][nl as usize];
                let p = q.add(i - from);
                *p = if y != 255 { y } else { *p };
                // The list is overwritten behind its reader.
                *list.add(arrows) = i as u32;
                arrows += ((x == main::ARROW) & (at!(own.add(i).sub(1), 0) == main::RP)) as usize;
            }
            arrows
        }
    }

    /// Appends the columns of a batch to those of the entries, without the operands that are part of the next one.
    #[inline(never)]
    unsafe fn squeeze(&mut self, base: usize, from: usize, count: usize, words: usize, s: &mut State) {
        unsafe {
            let hot = self.hot.0;
            let q = hot.add(Q);
            let start = hot.add(C + s.seen - base);
            let mut out = start;
            let first = from / 64;
            let (joined, rank, sel) = (self.joined.as_mut_ptr(), self.rank.as_mut_ptr(), self.sel.as_mut_ptr());
            let upper = _mm_set_epi64x(0x0808_0808_0808_0808, 0);
            let with = self.with.as_ptr();
            for w in 0..words {
                let mut gone = at!(with, w) >> 1 | at!(with, w + 1) << 63;
                if unlikely(64 * w + 64 > count) {
                    // Behind the end of the file.
                    gone |= !0 << (count - 64 * w);
                }
                let seen = s.seen + out.offset_from(start) as usize;
                *joined.add(first + w) = gone;
                *rank.add(first + w) = seen as u32;
                *sel.add(seen.div_ceil(64)) = (first + w) as u32;
                let keep = !gone;
                for j in 0..4 {
                    let x = _mm_loadu_si128(q.add(64 * w + 16 * j).cast());
                    let (l, h) = ((keep >> (16 * j)) as u8, (keep >> (16 * j + 8)) as u8);
                    let pick = _mm_loadl_epi64(PICK.as_ptr().add(l as usize).cast());
                    let pick = _mm_castpd_si128(_mm_loadh_pd(_mm_castsi128_pd(pick), PICK.as_ptr().add(h as usize).cast()));
                    let y = _mm_shuffle_epi8(x, _mm_or_si128(pick, upper));
                    _mm_storel_epi64(out.cast(), y);
                    out = out.add(l.count_ones() as usize);
                    _mm_storeh_pd(out.cast(), _mm_castsi128_pd(y));
                    out = out.add(h.count_ones() as usize);
                }
            }
            s.seen += out.offset_from(start) as usize;
            s.tokens += count;
            *rank.add(first + words) = s.seen as u32;
            // Nothing opens behind the last one.
            sv(out, b(EOF));
        }
    }

    /// Depths behind the entries from `from` on.
    #[inline(never)]
    unsafe fn depths(&mut self, base: usize, from: usize, s: &mut State) {
        unsafe {
            let hot = self.hot.0;
            let depth = self.lane(2);
            let mut run = b(at!(hot, D + from - base - 1));
            let mut deepest = s.deepest;
            let mut i = from;
            while i < s.seen {
                let v = ld(hot.add(C + i - base));
                let set = and(lut16(&BRACKETS.0, and(v, b(15))), lut16(&BRACKETS.1, and(_mm256_srli_epi16::<4>(v), b(15))));
                let delta = or(min(set, b(1)), eq(max(set, b(32)), set));
                let d = sum(delta, &mut run);
                deepest = max(deepest, d);
                // On a common tape a bracket may not stay open where a file ends. Behind the last entry there are others of that kind.
                let open = mask(andnot(eq(d, zero()), eq(v, b(EOF))));
                if open != 0 && open.trailing_zeros() as usize + i < s.seen {
                    deepest = b(!0);
                }
                sv(hot.add(D + i - base), d);
                sv(depth.add(i), d);
                i += 32;
            }
            s.deepest = deepest;
        }
    }

    /// `async`, `of`, `from` and `as` may be names. `c` is the column of token `i`; such a word is an entry of its own.
    #[inline(never)]
    unsafe fn word(t: &Tape, kinds: *const u8, c: *mut u8, i: usize) {
        unsafe {
            let (x, before, behind) = (at!(kinds, i), at!(kinds.add(i).sub(1), 0), at!(kinds, i + 1));
            match x {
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
                        *c.sub(1) = IDAS;
                        return;
                    }
                }
                k::KwAsync => {
                    let member = matches!(before, k::LBrace | k::Comma | k::Semi | k::RBrace | k::KwStatic | k::Eof);
                    let third = at!(kinds, i + 2);
                    let own = !breaks(t, i)
                        && match behind {
                            k::KwFunction | k::String | k::StringCooked | k::Number | k::BigInt | k::PrivateIdent => true,
                            k::Ident | k::IdentEscaped if matches!(third, k::Arrow | k::LParen) => true,
                            k::LParen if at!(c, 1) == LPA => true,
                            k::LBracket | k::Star => member,
                            _ => behind >= 128 && (member && third == k::LParen || third == k::Arrow),
                        };
                    if own {
                        return;
                    }
                }
                _ => {}
            }
            *c = match behind {
                k::Colon => IDC,
                k::Arrow => IDA,
                k::LParen => IDP,
                _ if matches!(x, k::KwOf | k::KwFrom | k::KwAs) => NUMBER[x as usize],
                _ => IDENT,
            };
        }
    }

    /// Runs the automaton over `n` entries from the start of the chunk. The stack of the first stream is filled.
    #[inline(always)]
    unsafe fn run(&mut self, n: usize, mark: &mut dyn FnMut(usize)) {
        unsafe {
            let hot = self.hot.0;
            let streams = if self.streams != 0 {
                self.streams.min(n / 8).max(1)
            } else {
                match n {
                    0..130 => 1,
                    130..400 => 2,
                    400..1300 => 4,
                    1300..4000 => 6,
                    _ => 8,
                }
            };
            let each = if n == STEP && streams == STREAMS { EACH } else { n / streams / 4 * 4 };
            for j in 1..streams {
                self.resolve((j - 1) * each, j * each, j);
            }
            mark(4);
            if n == STEP && streams == STREAMS {
                kernels::full(hot, steps());
                self.check(streams, each);
            } else {
                let mut from = [0usize; STREAMS];
                for (j, p) in from.iter_mut().enumerate().take(streams) {
                    *p = j * each;
                }
                kernels::RUN[streams - 1](hot, steps(), &from, each / 4);
                self.check(streams, each);
                for i in streams * each..n {
                    kernels::one(hot, streams - 1, i);
                }
            }
            // The next chunk goes on with the stack of the last stream.
            if streams > 1 {
                hot.add(SLOTS).copy_from_nonoverlapping(hot.add(SLOTS + (streams - 1) * SLOT), SLOT);
            }
            mark(5);
        }
    }

    /// Fills the stack of stream `j` with what a run from the start would have there in front of entry `p`. The stack of
    /// the stream before it, which starts at entry `last`, is known.
    #[inline(never)]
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

    /// The state in front of entry `to` if it is `s` in front of entry `from`; both stand at depth `d` of one bracket.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn walk(&self, cl: *const u8, dl: *const u8, table: *const u64, s: usize, from: usize, to: usize, d: u8) -> usize {
        unsafe {
            let mut id = *RESETS_OF.get_unchecked(s / ROW) as usize;
            let (mut i, mut s) = (from, s);
            // Behind the last entry that fixes the state it is known.
            while to - i > NEAR && id != 0 {
                let reset = &*RESETS.0.as_ptr().cast::<Reset>().add(id);
                id = reset.none as usize;
                let mut end = to;
                while end > i {
                    let v = ld(cl.add(end).sub(32));
                    // A bracket stands at the same depth, but the frame does not go on behind it.
                    let same = and(eq(ld(dl.add(end).sub(33)), b(d)), eq(ld(dl.add(end).sub(32)), b(d)));
                    let (low, high) = (and(v, b(15)), and(_mm256_srli_epi16::<4>(v), b(15)));
                    let set = or(and(lut16(&reset.low, low), lut16(&LOWER, high)), and(lut16(&reset.high, low), lut16(&UPPER, high)));
                    let m = mask(andnot(eq(set, zero()), same));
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

    /// Whether each stream ended with the stack that the next one started with; if not, that one runs again from there.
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

    /// Splits what the automaton wrote for entries `base..to` into roles, keys and limits, and settles the marked ones.
    #[inline(never)]
    unsafe fn split(&mut self, t: &Tape, base: usize, to: usize, s: &mut State) -> Result<(), Stop> {
        unsafe {
            const HIGH: [u8; 16] = [0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 240];
            const TOP: [u8; 16] = [15, 31, 47, 63, 79, 95, 111, 127, 143, 159, 175, 191, 207, 223, 239, 255];
            const BYTES: [u8; 16] = [0, 4, 8, 12, 1, 5, 9, 13, 2, 6, 10, 14, 3, 7, 11, 15];
            let hot = self.hot.0;
            let (role, operand, depth, key) = (self.lane(0), self.lane(1), self.lane(2), self.lane(3));
            let blocks = (to - base).div_ceil(32);
            let bytes = row(BYTES.as_ptr());
            let order = _mm256_setr_epi32(0, 4, 1, 5, 2, 6, 3, 7);
            for w in 0..blocks {
                let i = base + 32 * w;
                let p = hot.add(R + 128 * w);
                let (r0, r1) = (shuf(ld(p), bytes), shuf(ld(p.add(32)), bytes));
                let (r2, r3) = (shuf(ld(p.add(64)), bytes), shuf(ld(p.add(96)), bytes));
                let (a, c) = (_mm256_unpacklo_epi32(r0, r1), _mm256_unpackhi_epi32(r0, r1));
                let (d, e) = (_mm256_unpacklo_epi32(r2, r3), _mm256_unpackhi_epi32(r2, r3));
                let r = _mm256_permutevar8x32_epi32(_mm256_unpacklo_epi64(a, d), order);
                let x = _mm256_permutevar8x32_epi32(_mm256_unpackhi_epi64(a, d), order);
                let o = _mm256_permutevar8x32_epi32(_mm256_unpacklo_epi64(c, e), order);
                let (front, behind) = (ld(depth.add(i).sub(1)), ld(depth.add(i)));
                sv(role.add(i), r);
                sv(operand.add(i), o);
                sv(key.add(i), or(lut16(&HIGH, front), and(x, b(15))));
                sv(hot.add(L + 32 * w), sub(lut16(&TOP, behind), and(_mm256_srli_epi16::<4>(x), b(15))));
                *self.open.get_unchecked_mut(LAG / 32 + w) = mask(gt(behind, front));
                *self.close.get_unchecked_mut(LAG / 32 + w) = mask(gt(front, behind));
                *self.events.get_unchecked_mut(w) = mask(or(eq(max(r, b(SPECIAL)), r), o));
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
            let kinds = t.padded_kinds();
            let marks = self.marks.as_mut_ptr();
            for j in 0..count {
                let e = base + at!(list, j) as usize;
                let i = token(self.joined.as_ptr(), self.rank.as_ptr(), self.sel.as_ptr(), e);
                let (raw, o) = (at!(role, e), at!(operand, e));
                // Whether token `i` begins a statement without a line break in front of it. `get x` looks like two names.
                let unbroken = |i: usize, kept: bool| kept || i == 0 || !breaks(t, i - 1);
                let mut before = at!(role.add(e).sub(1), 0);
                if o >= MARKED {
                    let (x, why) = *OPERANDS.get_unchecked((o - MARKED) as usize);
                    *operand.add(e) = x | (why & ASI) * STARTS;
                    let first = at!(kinds, i - 1);
                    let own = match first {
                        k::String | k::StringCooked => NOT[0],
                        k::KwNull | k::KwTrue | k::KwFalse => NOT[2],
                        _ => NOT[1],
                    };
                    if unlikely(why & own != 0) {
                        return Err(Stop(i - 1, "no such step"));
                    }
                    let mut late = why & CHECK;
                    if why & ASI != 0 && unlikely(unbroken(i - 1, before == KEY)) {
                        late |= ASI;
                    }
                    *marks.add(s.marks) = (i - 1) as u32 | (late as u32) << 28;
                    s.marks += (late != 0) as usize;
                }
                if raw >= SPECIAL {
                    if o != 0 {
                        before = at!(operand, e) & !STARTS;
                    }
                    let (x, why) = *MAINS.get_unchecked((raw - SPECIAL) as usize);
                    if unlikely(x == ERROR) {
                        return Err(Stop(i, "no such step"));
                    }
                    *role.add(e) = x;
                    let mut late = why & (CHECK | LOOSE);
                    // At the top of a module `import` and `export` need no look.
                    let top = ((x == IMPORT) | (x == EXPORT)) & t.module & (*depth.add(e).sub(1) == 0);
                    late &= !(top as u8 * CHECK);
                    if why & ASI != 0 && unlikely(unbroken(i, before == KEY)) {
                        late |= ASI;
                    }
                    *marks.add(s.marks) = i as u32 | (late as u32) << 28;
                    s.marks += (late != 0) as usize;
                }
            }
            if t.module { self.top(role, base, to) } else { Ok(()) }
        }
    }

    /// At the top of a module there is no `return`. Neither is one in the blocks there, which are left for later.
    #[inline(never)]
    unsafe fn top(&mut self, role: *const u8, from: usize, to: usize) -> Result<(), Stop> {
        unsafe {
            let depth = self.lane(2);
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
                        return Err(Stop(0, "return outside of a function"));
                    }
                    self.blocks.push(j as u32);
                }
            }
            Ok(())
        }
    }

    /// Distances to the ends of what entries `from..to` open.
    #[inline(never)]
    unsafe fn ends(&mut self, base: usize, from: usize, to: usize) {
        unsafe {
            let hot = self.hot.0;
            let (key, span) = (self.lane(3), self.lane(4));
            let limits = hot.add(L);
            let shift = (from + LAG - base) / 32;
            for w in shift..shift + (to - from).div_ceil(32) {
                let i = base + 32 * w - LAG;
                let d = crate::spans::ends::<K>(key.add(i), ld(limits.offset(i as isize - base as isize)));
                sv(span.add(i), d);
                *self.none.get_unchecked_mut(w) = mask(eq(d, zero()));
            }
        }
    }

    /// Closers of the brackets in `from..to` that are longer than a span can say, as in `pda`.
    #[inline(never)]
    unsafe fn far(&mut self, base: usize, from: usize, to: usize, s: &mut State) {
        unsafe {
            let depth = self.lane(2);
            let words = (to - from).div_ceil(64);
            let shift = (from + LAG - base) / 64;
            let (mask, rank) = (self.far.mask.as_mut_ptr(), self.far.rank.as_mut_ptr());
            let list = self.list.as_mut_ptr();
            let (mut before, mut carry, mut total) = (s.before, s.carry, s.far);
            let pair = |p: &[u32], w: usize| p.as_ptr().add(2 * w).cast::<u64>().read_unaligned();
            let mut out = list;
            for w in 0..words {
                let (open, close, none) = (pair(&self.open, shift + w), pair(&self.close, shift + w), pair(&self.none, shift + w));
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
        let r = super::looks::looks(&self.view(t), out, &mut marks[..count], &self.blocks);
        self.marks = marks;
        r
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_timed(t, out, &mut |_| {})
    }

    #[inline(always)]
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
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
            let (depth, key) = (self.lane(2), self.lane(3));
            *hot.add(SLOTS).cast::<u16>() = START;
            *hot.add(D).sub(1) = 0;
            self.slots = [self.far.to.len() as u32 - 1; 256];
            self.blocks.clear();
            self.searched = 0;
            let mut s = State::new();
            let mut base = 0;
            loop {
                while s.seen < base + STEP + AHEAD && s.tokens < all {
                    self.read(t, base, &mut s, mark)?;
                }
                let to = s.seen.min(base + STEP);
                let last = s.tokens == all && to == s.seen;
                while s.word < s.words {
                    let i = at!(self.words.as_ptr(), s.word) as usize;
                    let e = entry(self.joined.as_ptr(), self.rank.as_ptr(), i);
                    if e > to {
                        break;
                    }
                    Self::word(t, t.padded_kinds(), hot.add(C + e - base), i);
                    s.word += 1;
                }
                mark(10);
                self.run(to - base, mark);
                if last {
                    // Behind the end the lanes still hold something older.
                    for j in 0..8 {
                        sv(hot.add(R + 4 * (to - base) + 32 * j), zero());
                    }
                    self.entries = to;
                }
                self.split(t, base, to, &mut s)?;
                if last {
                    if at!(depth, to - 1) != 0 {
                        return Err(Stop(t.n, "brackets"));
                    }
                    let end = to.next_multiple_of(32);
                    for j in 0..5 {
                        sv(depth.add(end + 32 * j), zero());
                        sv(key.add(end + 32 * j), zero());
                    }
                }
                mark(6);
                let (from, upto) = (base.saturating_sub(LAG), if last { to } else { to - LAG });
                self.ends(base, from, upto);
                mark(7);
                if !self.lazy {
                    self.far(base, from, upto, &mut s);
                }
                mark(8);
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
            mark(9);
        }
        Ok(())
    }
}
/// `read` is called several times per chunk; its three passes report each time.
pub const PASSES: [&str; 10] = ["classify", "settle", "squeeze", "cut", "automaton", "split", "ends", "far", "looks", "words"];
