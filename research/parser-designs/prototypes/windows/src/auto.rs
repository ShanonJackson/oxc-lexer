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
use crate::vpa::r#gen::{ASI, Automaton, CHECK, GRAMMAR, SPECIAL, automaton};
use oxc_span::Span;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
pub struct Stop(pub usize, pub &'static str);

const FRONT: usize = 64;
const BACK: usize = 256;
const MAX_DEPTH: u8 = 200;
const MAX_TOKENS: usize = 1 << 23;
/// Bytes between two lanes, not a multiple of 4096 so that they do not compete for the same cache sets.
const STRIDE: usize = MAX_TOKENS + 64 * 37;
/// Everything the hot loops touch lies at a fixed distance from one address.
pub const SLOTS: usize = 0;
/// Bytes of stack per stream: a state per depth.
pub const SLOT: usize = 448;
pub const STREAMS: usize = 8;
pub const TABLE: usize = 4096;
const MAX_STATES: usize = 4096;
/// A state is kept as the distance of its row in units of 8 entries.
const ROW: usize = c::COLS / 8;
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
const LANES: usize = 10;
const SIZE: usize = LANE0 + LANES * STRIDE + BACK + wordy::TABLES;

/// Tokens handled at a time where a pass reads what it wrote: small enough for the first cache, large enough that
/// stores have left the store buffer when they are read again.
const CHUNK: usize = 1024;

/// What a class fixes the state to, wherever in one kind of bracket it stands.
struct Reset {
    /// Bit `class / 16` of entry `class % 16`.
    cols: [u8; 16],
    to: [u16; 128],
}

struct Machine {
    a: Automaton,
    /// By state and class: state of this frame, state of the frame a bracket opens, role and level.
    table: Vec<u64>,
    /// Role and reasons of the raw roles from `SPECIAL` on.
    special: [(u8, u8); 96],
    /// By the state a bracket's body starts in.
    resets: Vec<Option<Box<Reset>>>,
}

fn machine() -> &'static Machine {
    static M: OnceLock<Machine> = OnceLock::new();
    M.get_or_init(|| {
        let mut a = automaton(GRAMMAR);
        a.repeat();
        if let Some(order) = wordy::order(a.steps.len()) {
            a = a.reorder(&order);
        }
        assert!(a.steps.len() <= MAX_STATES && a.steps.len() * ROW <= 1 << 16);
        let mut special = [(ERROR, 0); 96];
        special[..a.special.len()].copy_from_slice(&a.special);
        let mut table = vec![0u64; a.steps.len() * c::COLS];
        for (s, row) in a.steps.iter().enumerate() {
            for (x, e) in row.iter().enumerate() {
                let opener = (c::LP..=c::QUES).contains(&(x as u8));
                let (here, below) = if opener { (e.cont, e.next) } else { (e.next, 0) };
                let role = if e.role >= SPECIAL { special[(e.role - SPECIAL) as usize].0 } else { e.role };
                let x4 = if role == ERROR { 0 } else { c::level(x as u8, role) | (14 - c::bound(x as u8, role)) << 4 };
                table[s * c::COLS + x] = (here as u64 * ROW as u64)
                    | (below as u64 * ROW as u64) << 16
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
                        r.to[x as usize] = q * ROW as u16;
                    }
                }
                Some(r)
            })
            .collect();
        Machine { special, resets, table, a }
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

/// What `classify` hands from chunk to chunk.
struct Scan {
    run: V,
    deepest: V,
    before: V,
    /// Per 32 tokens those from `RETURN` to `FROM`.
    lines: [u32; CHUNK / 32 + 1],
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
    /// Whether recursive descent had to read the last file.
    pub fell_back: bool,
    pub words: wordy::Words,
}
impl Default for Auto {
    fn default() -> Self {
        let streams = std::env::var("STREAMS").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        Self { arena: Arena::default(), m: machine(), far: Far::default(), list: Vec::new(), later: Vec::new(), bits: Vec::new(), why: None, streams, kernel: 0, far_too: true, has_far: false, module: false, fell_back: false, words: wordy::Words::default() }
    }
}

macro_rules! at { ($p:expr, $i:expr) => { *$p.add($i) }; }
#[path = "wordy.rs"]
pub mod wordy;

/// What a name becomes by the token behind it. By kind minus `LBrace`.
static NEXT: [u8; 16] = {
    let mut t = [0; 16];
    t[(k::Colon - k::LBrace) as usize] = c::IDC - c::ID;
    t[(k::Arrow - k::LBrace) as usize] = c::IDA - c::ID;
    t[(k::LParen - k::LBrace) as usize] = c::IDP - c::ID;
    t
};
/// Effect on the depth of the classes below 16.
static DELTA: [u8; 16] = {
    let mut t = [0; 16];
    let mut i = c::RP;
    while i <= c::QUES {
        t[i as usize] = if i <= c::COLC { 255 } else { 1 };
        i += 1;
    }
    t
};
/// Classes that end an operand, a statement or a member, or begin a list: a name behind them and in front of `:` is a
/// key or a label.
static LEAD: ([u8; 16], [u8; 16]) = {
    let mut cols = [0; 16];
    let mut rows = [0; 16];
    let on = [
        c::EOF, c::RP, c::RB, c::RC, c::TT, c::SEMI, c::COMMA, c::LC, c::ID, c::IDC, c::IDA, c::IDP, c::OF, c::SN, c::THIS, c::LIT, c::TPL,
        c::PRIV, c::ELSE, c::DO, c::FROM, c::REGEX,
    ];
    let mut i = 0;
    while i < on.len() {
        cols[(on[i] & 15) as usize] |= 1 << (on[i] >> 4);
        rows[(on[i] >> 4) as usize] = 1 << (on[i] >> 4);
        i += 1;
    }
    (cols, rows)
};
/// Rows for a set of classes given as `Reset::cols`.
static ROWS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];

/// What the classes from `RETURN` to `FROM` become by a line break behind them, or in front of `=>` and `++`.
static BROKEN: [[u8; 2]; 16] = [
    [c::RETURN, c::RET0], [c::THROW, c::BAD], [c::ARROW, c::BAD], [c::INCDEC, c::INC0], [c::YIELD, c::YIELD0], [c::BREAK, c::BREAK],
    [c::CONTINUE, c::CONTINUE], [c::ASYNC, c::ASYNC], [c::OF, c::OF], [c::FROM, c::FROM], [0; 2], [0; 2], [0; 2], [0; 2], [0; 2], [0; 2],
];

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

impl Auto {
    pub fn reserve(&mut self, n: usize) {
        if self.list.len() < n + 128 {
            self.list.resize(n + 128, 0);
            self.later.resize(n + 128, 0);
            self.bits.resize(n / 64 + 8, 0);
        }
        self.far.reserve(n);
    }

    /// The tree of the last file that was accepted.
    pub fn ast<'a>(&'a self, t: &'a Tape<'a>, role: *const u8) -> Ast<'a> {
        let b = self.arena.0;
        // SAFETY: inside the arena.
        unsafe { Ast { t, role, depth: b.add(D), key: b.add(KEYS), span: b.add(SPAN), far: if self.has_far { Some(&self.far) } else { None } } }
    }

    unsafe fn scan(&mut self, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let n = t.n;
            let (cl, dl) = (self.arena.0.add(C), self.arena.0.add(D));
            *cl.sub(1) = c::SEMI;
            *cl.sub(2) = c::SEMI;
            *dl.sub(1) = 0;
            let mut s = Scan { run: zero(), deepest: zero(), before: b(c::SEMI), lines: [0; CHUNK / 32 + 1] };
            let mut rest = 0;
            let mut i = 0;
            // One token more than there are, so that the lanes end in one of class EOF.
            while i <= n {
                self.classify(t, i, (n + 1 - i).min(CHUNK).div_ceil(32), &mut s);
                self.settle(t, i, &s.lines, &mut rest);
                i += CHUNK;
            }
            let open = |&e: &u32| at!(dl, e as usize) != 0;
            if mask(eq(min(s.deepest, b(MAX_DEPTH)), s.deepest)) != !0 || at!(dl, n) != 0 || t.eofs.iter().any(open) {
                return Err(Stop(0, "brackets"));
            }
            for e in 0..rest {
                Self::word(t, t.padded_kinds(), cl, at!(self.later.as_ptr(), e) as usize);
            }
            for j in 0..BACK / 32 - 3 {
                sv(cl.add(n + 1 + j * 32), zero());
                sv(dl.add(n + 1 + j * 32), zero());
            }
            Ok(())
        }
    }

    /// Classes and depths of a chunk of `blocks` times 32 tokens from token `from` on.
    #[inline(never)]
    unsafe fn classify(&mut self, t: &Tape, from: usize, blocks: usize, s: &mut Scan) {
        unsafe {
            let kinds = t.padded_kinds();
            let (cl, dl) = (self.arena.0.add(C), self.arena.0.add(D));
            let (mut run, mut deepest, mut before) = (s.run, s.deepest, s.before);
            for w in 0..blocks {
                let i = from + 32 * w;
                let x = ld(kinds.add(i));
                let xb = ld(kinds.add(i).sub(1));
                let xa = ld(kinds.add(i + 1));
                let mut v = lut_js(&c::KC, x);
                // Keywords (top bit set) are names behind a dot and as keys. `{default: 1}` may be a switch clause.
                let dot = or(eq(xb, b(k::Dot)), eq(xb, b(k::OptionalChain)));
                let lead = or(eq(xb, b(k::Comma)), andnot(eq(x, b(k::KwDefault)), eq(xb, b(k::LBrace))));
                let name = and(x, or(dot, and(lead, eq(xa, b(k::Colon)))));
                v = sel(v, b(c::ID), name);
                let next = lut_low(&NEXT, sub(xa, b(k::LBrace)));
                v = add(v, and(eq(v, b(c::ID)), next));

                // The colon of a key, a label or `default` closes nothing.
                let colon = eq(v, b(c::COLC));
                let (p, pp) = prev12(v, before);
                before = v;
                let key = or(eq(p, b(c::IDC)), eq(p, b(c::SN)));
                let free = and(key, gt(rect(&LEAD.0, &LEAD.1, pp), zero()));
                let mut free = and(colon, or(free, eq(p, b(c::DEFAULT))));
                let odd = mask(and(colon, or(eq(p, b(c::RB)), and(key, eq(pp, b(c::COLC))))));
                if unlikely(odd != 0) {
                    free = Self::colons(kinds, i, free, odd);
                }
                v = add(v, and(free, b(c::COLON - c::COLC)));

                let d = sum(lut_low(&DELTA, v), &mut run);
                deepest = max(deepest, d);
                sv(cl.add(i), v);
                sv(dl.add(i), d);
                let line = sub(v, b(c::RETURN));
                s.lines[w] = mask(eq(min(line, b(c::FROM - c::RETURN)), line));
            }
            s.lines[blocks] = 0;
            (s.run, s.deepest, s.before) = (run, deepest, before);
        }
    }

    /// Looks at the tokens of a chunk that depend on line breaks and leaves those that need more in `later`.
    #[inline(never)]
    unsafe fn settle(&mut self, t: &Tape, from: usize, lines: &[u32; CHUNK / 32 + 1], rest: &mut usize) {
        unsafe {
            let kinds = t.padded_kinds();
            let (cl, dl) = (self.arena.0.add(C), self.arena.0.add(D));
            let list = self.list.as_mut_ptr();
            let later = self.later.as_mut_ptr();
            let blocks = (t.n + 1 - from).min(CHUNK).div_ceil(32);
            let count = flatten_pairs(&lines[..blocks + 1], list);
            let mut arrows = 0;
            for e in 0..count {
                let i = from + at!(list, e) as usize;
                let x = at!(cl, i);
                let front = (x == c::ARROW) | (x == c::INCDEC);
                let nl = breaks(t, i.saturating_sub(front as usize));
                *cl.add(i) = BROKEN[(x - c::RETURN) as usize & 15][nl as usize];
                // Few enough to be done one at a time: labels, `async`, `of` and `from`.
                *later.add(*rest) = i as u32;
                *rest += ((x >= c::ASYNC) | (x >= c::BREAK) & (at!(kinds, i + 1) == k::Ident)) as usize;
                // The list is overwritten behind its reader.
                *list.add(arrows) = i as u32;
                arrows += ((x == c::ARROW) & (at!(cl.add(i).sub(1), 0) == c::RP)) as usize;
            }
            for e in 0..arrows {
                let close = at!(list, e) as usize - 1;
                if let Some(o) = opener(dl, close, at!(dl, close)) {
                    *cl.add(o) = if at!(cl, o) == c::LP { c::LPA } else { at!(cl, o) };
                }
            }
        }
    }

    /// The name behind `break` and `continue` is a label; `async`, `of` and `from` may be names themselves.
    #[inline(never)]
    unsafe fn word(t: &Tape, kinds: *const u8, cl: *mut u8, i: usize) {
        unsafe {
            let nl = breaks(t, i);
            let (before, behind) = (at!(cl.add(i).sub(1), 0), at!(cl, i + 1));
            let own = match at!(cl, i) {
                c::OF => matches!(before, c::ID | c::RB | c::RC | c::RP),
                c::FROM => matches!(at!(kinds, i + 1), k::String | k::StringCooked),
                c::ASYNC => {
                    let member = matches!(before, c::LC | c::COMMA | c::SEMI | c::RC | c::STATIC);
                    !nl && match behind {
                        c::FN | c::IDA | c::LPA | c::IDP | c::SN | c::PRIV => true,
                        c::LB | c::STAR => member,
                        _ => member && at!(kinds, i + 1) >= 128 && at!(kinds, i + 2) == k::LParen,
                    }
                }
                _ => {
                    if !nl && behind == c::ID {
                        *cl.add(i + 1) = c::LBL;
                    }
                    return;
                }
            };
            if !own {
                let next = at!(kinds, i + 1).wrapping_sub(k::LBrace) as usize;
                *cl.add(i) = c::ID + if next < 16 { NEXT[next] } else { 0 };
            }
        }
    }

    /// `[key]: value` against `a ? [b] : c`, and `case a: label:` against `a ? b ? c : d : e`. Adds the colons that close
    /// nothing to `free`.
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
                    let mut j = colon - 1;
                    loop {
                        open += nest(at!(kinds, j));
                        if open == 0 || j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if j > 0 && matches!(at!(kinds, j - 1), k::LBrace | k::Comma) {
                        lane[at] = 0xFF;
                    }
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
                if !conditional {
                    lane[at] = 0xFF;
                }
            }
            ld(lane.as_ptr())
        }
    }

    /// For benchmarks: number of streams (0 for the usual choice) and kernel; 9 cuts without running.
    pub fn set(&mut self, streams: usize, kernel: u8) {
        self.streams = streams;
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
            // The kernels count down from one round at least.
            if self.kernel != 0 && count > 0 {
                use crate::kernels::*;
                match self.kernel {
                    1 => TWO[streams - 1](b, &from, count),
                    x => {
                        weave(b, n);
                        if x == 2 { THREE[streams - 1](b, &from, count) } else { FOUR[streams - 1](b, &from, count) }
                    }
                }
            } else { match streams {
                1 => run1(b, &from, count),
                2 => run2(b, &from, count),
                3 => run3(b, &from, count),
                4 => run4(b, &from, count),
                5 => run5(b, &from, count),
                6 => run6(b, &from, count),
                7 => run7(b, &from, count),
                _ => run8(b, &from, count),
            } }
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
                *slots = self.m.a.starts[!self.module as usize] * ROW as u16;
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
                let e = *table.add(q * 8 + at!(cl, o) as usize);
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
            let Some(reset) = &self.m.resets[body as usize / ROW] else { return 0 };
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
                s = *table.add(s * 8 + at!(cl, i) as usize) as u16 as usize;
                i = if at!(dl, i) > d { behind(dl, i + 1, d) } else { i + 1 };
            }
            s
        }
    }

    /// Writes the roles and looks at the tokens that begin a statement without a `;` before them. Leaves those that
    /// need a second look in `later` and returns their number.
    #[inline(never)]
    unsafe fn marks(&mut self, t: &Tape, out: &mut Out) -> Result<usize, Stop> {
        unsafe {
            let n = t.n;
            let r = self.arena.0.add(R);
            let role = out.role.as_mut_ptr();
            let words = n / 64 + 1;
            let low = _mm256_set1_epi16(0xFF);
            for w in 0..words {
                let mut m = 0u64;
                for half in 0..2 {
                    let i = w * 64 + half * 32;
                    let p = r.add(2 * i);
                    let v = _mm256_packus_epi16(and(ld(p), low), and(ld(p.add(32)), low));
                    let v = _mm256_permute4x64_epi64::<0xD8>(v);
                    sv(role.add(i), v);
                    m |= (mask(eq(max(v, b(SPECIAL)), v)) as u64) << (half * 32);
                }
                *self.bits.get_unchecked_mut(w) = m;
            }
            // The lane still has an older file behind this one.
            *self.bits.get_unchecked_mut(words - 1) &= !0 >> (63 - n % 64);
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
                if why & ASI != 0 {
                    if unlikely(at!(role, i - 1) == KEY) {
                        match accessor(t, self.arena.0.add(D), role, i) {
                            Some(true) => continue,
                            Some(false) => return Err(Stop(i, "get or set and a name")),
                            None => {}
                        }
                    }
                    // `export {} \n from` goes on with a source.
                    if unlikely(t.kinds[i] == k::KwFrom && at!(role, i - 1) == CLOSE) {
                        return Err(Stop(i, "from behind a list"));
                    }
                    if unlikely(!breaks(t, i - 1)) {
                        return Err(Stop(i, "no line break"));
                    }
                    let q = r.add(2 * i + 1);
                    *q = *q & 0xF0 | 1;
                }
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
                    sv(keys.add(done), or(shuf(high, ld(dl.add(done).sub(1))), and(x, b(15))));
                    sv(lim.add(done - from), sub(shuf(top, ld(dl.add(done))), and(_mm256_srli_epi16::<4>(x), b(15))));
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
            let null = std::ptr::null();
            self.far.fill(Lanes { class: null, level: null, depth: base.add(D), key: std::ptr::null_mut(), span: base.add(SPAN), n });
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

    /// For analysis: the role the table has for an entry of `entries`.
    pub fn raw(&self, entry: u32) -> u8 {
        self.m.a.steps[entry as usize / c::COLS][entry as usize % c::COLS].role
    }
    pub fn machine(&self) -> &Automaton {
        &self.m.a
    }

    pub fn classes(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(C) }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_timed(t, out, &mut |_| {})
    }

    /// `parse`, and recursive descent for what that refuses. The error is the token it stopped at.
    pub fn parse_all(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        self.why = self.parse(t, out).err();
        self.fell_back = self.why.is_some();
        if self.fell_back { self.fall_back(t, out) } else { Ok(()) }
    }

    /// The same lanes by recursive descent.
    #[cold]
    #[inline(never)]
    pub fn fall_back(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        assert!(t.n < MAX_TOKENS && t.kinds.len() >= t.n + 8 && t.spans.len() >= t.n + 8 && out.role.len() >= t.n + 64);
        if !t.eofs.is_empty() {
            return Err(0); // one file at a time
        }
        self.reserve(t.n);
        let base = self.arena.0;
        // SAFETY: as in `parse_timed`.
        unsafe {
            let (r, dl, marks) = (base.add(R), base.add(D), base.add(SPAN));
            marks.write_bytes(0, t.n + BACK);
            crate::rdm::parse_marking(t, out, marks)?;
            *dl.sub(1) = 0;
            dl.add(t.n).write_bytes(0, BACK);
            let mut depth = 0u8;
            for i in 0..=t.n {
                let role = if i < t.n { NORM[out.role[i] as usize] } else { EMPTY };
                out.role[i] = role;
                let class = match c::KC[t.kinds[i] as usize] {
                    c::COLC if role != COND_C && !(role == CASE_COLON && NORM[out.role[i - 1] as usize] != DEFAULT_CASE) => c::COLON,
                    c::CASE if role != CASE => c::ID,
                    x => x,
                };
                let role = if role == HASHBANG { EMPTY } else { role };
                let level = c::level(class, role);
                let level = if *marks.add(i) != 0 { level.min(1) } else { level };
                match class {
                    c::RP..=c::COLC => depth -= 1,
                    c::LP..=c::QUES if depth == MAX_DEPTH => return Err(i),
                    c::LP..=c::QUES => depth += 1,
                    _ => {}
                }
                *dl.add(i) = depth;
                *r.add(2 * i) = role;
                *r.add(2 * i + 1) = level | (14 - c::bound(class, role)) << 4;
            }
            self.ends(t.n);
            self.has_far = self.far_too;
            if self.far_too {
                self.long(t.n);
            }
        }
        Ok(())
    }

    /// For tests: the lanes role, depth, key and span of the last file, and the closers of long brackets.
    pub fn snapshot(&self, out: &Out, n: usize) -> [Vec<u8>; 4] {
        // SAFETY: inside the arena.
        let lane = |at: usize| unsafe { std::slice::from_raw_parts(self.arena.0.add(at), n).to_vec() };
        [out.role[..n].to_vec(), lane(D), lane(KEYS), lane(SPAN)]
    }

    #[inline(always)]
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        assert!(t.n < MAX_TOKENS && t.kinds.len() >= t.n + 8 && t.spans.len() >= t.n + 8 && out.role.len() >= t.n + 64);
        self.reserve(t.n);
        self.module = t.module;
        // SAFETY: the lanes have room for `MAX_TOKENS` tokens and `BACK` more, the lists for a position per token.
        unsafe {
            mark(0);
            self.scan(t)?;
            mark(1);
            self.run(t.n);
            mark(2);
            let count = self.marks(t, out)?;
            mark(3);
            self.ends(t.n);
            mark(4);
            self.has_far = self.far_too;
            if self.far_too {
                self.long(t.n);
            }
            mark(5);
            self.looks(t, out, count)?;
            mark(6);
        }
        Ok(())
    }
}
pub const PASSES: [&str; 6] = ["scan", "automaton", "marks", "ends", "far", "looks"];
/// Ends up to this many tokens away are found by `ends`.
const WINDOW: usize = crate::spans::K;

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
        if matches!(t.kinds[p], k::RParen | k::Ellipsis) {
            return false;
        }
        while at!(depth, p) >= d {
            if at!(depth, p) == d && t.kinds[p] == k::Comma {
                return t.kinds[p + 1] == k::RParen;
            }
            p += 1;
        }
        true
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

/// `flatten_sparse` for 32-bit masks; an odd one at the end is dropped, so add a zero.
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
        let e = *b.add(TABLE).cast::<u64>().add(state * 8 + class);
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
const _: () = assert!(c::ASYNC - c::RETURN == 7 && c::COLS % 8 == 0);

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
        if (c::LP..=c::QUES).contains(&(x as u8)) {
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
