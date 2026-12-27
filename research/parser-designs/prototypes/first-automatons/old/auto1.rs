//! A parser without a parser: every token takes one step of a table, several places of the file at a time.
//!
//! 1. `scan`: a class per token, refined by its neighbours so that one table step can decide its role, and the bracket
//!    depth, `? :` and `case :` counted as brackets. SIMD.
//! 2. `run`: the automaton generated from `vpa/grammar.txt`. Its stack is an array indexed by depth, so opening, closing
//!    and everything else are the same few instructions. A step waits for the one before it; the time that costs is
//!    used by cutting the file into streams of equal length and stepping them in turn. `resolve` finds the state in
//!    front of each cut exactly, nothing is guessed.
//! 3. `spans`: where the right side of everything ends, from depth and class alone. SIMD.
//! 4. `far`: closers of long brackets.
//! 5. `looks`: tokens the grammar marked as needing more than a finite memory.
use crate::kinds as k;
use crate::roles::*;
use crate::simd::*;
use crate::tape::{Out, Tape};
use crate::vpa::classes as c;
use crate::vpa::cut::Resets;
use crate::vpa::r#gen::{Automaton, GRAMMAR, automaton};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
pub struct Stop(pub usize, pub &'static str);

pub const FRONT: usize = 64;
pub const BACK: usize = 256;
const MAX_DEPTH: u8 = 120;
const MAX_TOKENS: usize = 1 << 23;
/// Bytes between two lanes, not a multiple of 4096 so that they do not compete for the same cache sets.
const STRIDE: usize = MAX_TOKENS + 64 * 37;
/// Everything the hot loops touch lies at a fixed distance from one address.
const SLOTS: usize = 0;
/// Bytes of stack per stream: a state per depth.
const SLOT: usize = 320;
const STREAMS: usize = 8;
const TABLE: usize = 4096;
const MAX_STATES: usize = 1600;
const LANE0: usize = TABLE + MAX_STATES * c::COLS * 8 + FRONT;
pub const C: usize = LANE0;
pub const D: usize = LANE0 + STRIDE;
pub const R: usize = LANE0 + 2 * STRIDE;
const LANES: usize = 3;
const SIZE: usize = LANE0 + LANES * STRIDE + BACK;

pub struct Machine {
    pub a: Automaton,
    /// By state and class: state of this frame, state of the frame a bracket opens, role.
    pub table: Vec<u64>,
    /// By the state a bracket body starts in: the state behind any `;` and behind any `,` of that body, 0 if it varies.
    pub semi: Vec<u16>,
    pub comma: Vec<u16>,
}

pub fn machine() -> &'static Machine {
    static M: OnceLock<Machine> = OnceLock::new();
    M.get_or_init(|| {
        let a = automaton(GRAMMAR);
        assert!(a.steps.len() <= MAX_STATES);
        let cols = c::COLS as u64;
        let mut table = vec![0u64; a.steps.len() * c::COLS];
        for (s, row) in a.steps.iter().enumerate() {
            for (x, e) in row.iter().enumerate() {
                let opener = (c::LP as usize..=c::CASE as usize).contains(&x) || x == c::QUES as usize;
                let (here, below) = if opener { (e.cont, e.next) } else { (e.next, 0) };
                table[s * c::COLS + x] = here as u64 * cols | (below as u64 * cols) << 16 | (e.role as u64) << 32;
            }
        }
        let resets = Resets::new(&a);
        let of = |x: u8| (0..a.steps.len()).map(|s| resets.get(s as u16, x).unwrap_or(0) * c::COLS as u16).collect();
        Machine { semi: of(c::SEMI), comma: of(c::COMMA), table, a }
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
    pub why: Option<Stop>,
    pub streams: usize,
}
impl Default for Auto {
    fn default() -> Self {
        Self { arena: Arena::default(), m: machine(), why: None, streams: std::env::var("STREAMS").ok().and_then(|s| s.parse().ok()).unwrap_or(0) }
    }
}

macro_rules! at { ($p:expr, $i:expr) => { *$p.add($i) }; }

/// What a name becomes by the token behind it: 1 in front of `:`, 2 `=>`, 3 `(`. By kind minus `LBrace`.
static NEXT: [u8; 16] = {
    let mut t = [0; 16];
    t[(k::Colon - k::LBrace) as usize] = c::IDC - c::ID;
    t[(k::Arrow - k::LBrace) as usize] = c::IDA - c::ID;
    t[(k::LParen - k::LBrace) as usize] = c::IDP - c::ID;
    t
};
/// Classes that end an operand, a statement or a member, or begin a list: a name behind them and in front of `:` is a
/// key or a label.
static LEAD: ([u8; 16], [u8; 16]) = {
    let mut cols = [0; 16];
    let mut rows = [0; 16];
    let on = [
        c::EOF, c::RP, c::RB, c::RC, c::TT, c::SEMI, c::COMMA, c::LC, c::ID, c::IDC, c::IDA, c::IDP, c::OF, c::SN, c::THIS, c::LIT, c::TPL,
        c::PRIV, c::ELSE, c::DO,
    ];
    let mut i = 0;
    while i < on.len() {
        cols[(on[i] & 15) as usize] |= 1 << (on[i] >> 4);
        i += 1;
    }
    while i > 0 {
        i -= 1;
        rows[(on[i] >> 4) as usize] = 1 << (on[i] >> 4);
    }
    (cols, rows)
};

/// Tokens scanned before their arrows are looked at, and so on: small enough for the first cache, large enough that
/// stores have left the store buffer when they are read again.
const CHUNK: usize = 1024;

impl Auto {
    pub fn classes(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(C) }
    }
    pub fn depth(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(D) }
    }
    pub fn raw(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(R) }
    }

    #[inline(never)]
    pub unsafe fn scan(&mut self, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let n = t.n;
            let kinds = t.padded_kinds();
            let (cl, dl) = (self.arena.0.add(C), self.arena.0.add(D));
            *cl.sub(1) = c::SEMI;
            *cl.sub(2) = c::SEMI;
            *dl.sub(1) = 0;
            let mut run = zero();
            let mut deepest = zero();
            let mut c_before = b(c::SEMI);
            let mut arrows = [0u32; CHUNK / 32];
            let mut i = 0;
            // One token more than there are, so that the lanes end in one of class EOF.
            while i <= n {
                let from = i;
                while i <= n && i < from + CHUNK {
                    let x = ld(kinds.add(i));
                    let xb = ld(kinds.add(i).sub(1));
                    let xa = ld(kinds.add(i + 1));
                    let mut v = lut_kind(&c::KC, x);
                    // Keywords (top bit set) are names behind a dot and as keys. `{default: 1}` may be a switch clause.
                    let dot = or(eq(xb, b(k::Dot)), eq(xb, b(k::OptionalChain)));
                    let lead = or(eq(xb, b(k::Comma)), andnot(eq(x, b(k::KwDefault)), eq(xb, b(k::LBrace))));
                    let name = and(x, or(dot, and(lead, eq(xa, b(k::Colon)))));
                    v = sel(v, b(c::ID), name);
                    // Words that need more than that.
                    let usual = or(eq(xa, b(k::Ident)), or(eq(xa, b(k::LBrace)), eq(xa, b(k::LBracket))));
                    let word = or(or(eq(v, b(c::STATIC)), eq(v, b(c::ASYNC))), or(eq(v, b(c::IMPORT)), andnot(usual, eq(x, b(k::KwLet)))));
                    let word = or(word, or(eq(v, b(c::OF)), and(eq(v, b(c::CASE)), eq(xa, b(k::LParen)))));
                    let word = mask(word);
                    if unlikely(word != 0) {
                        v = Self::words(t, kinds, i, v, word);
                    }
                    let next = lut_low(&NEXT, sub(xa, b(k::LBrace)));
                    v = add(v, and(eq(v, b(c::ID)), next));

                    // The colon of a key, a label or `default` closes nothing.
                    let colon = eq(v, b(c::COLC));
                    let (p, pp) = prev12(v, c_before);
                    c_before = v;
                    let key = or(eq(p, b(c::IDC)), eq(p, b(c::SN)));
                    let free = and(key, gt(rect(&LEAD.0, &LEAD.1, pp), zero()));
                    let mut free = and(colon, or(free, eq(p, b(c::DEFAULT))));
                    let odd = mask(and(colon, or(eq(p, b(c::RB)), and(key, eq(pp, b(c::COLC))))));
                    if unlikely(odd != 0) {
                        free = Self::colons(kinds, i, free, odd);
                    }
                    v = add(v, and(free, b(c::COLON - c::COLC)));
                    // `c_before` keeps the unrefined colons; what is asked about them is decided by hand.

                    let w = sub(v, b(1));
                    let closer = eq(min(w, b(c::COLC - 1)), w);
                    let w = sub(v, b(c::LP));
                    let opener = or(eq(min(w, b(c::CASE - c::LP)), w), eq(v, b(c::QUES)));
                    let d = sum(sub(closer, opener), &mut run);
                    deepest = max(deepest, d);
                    sv(cl.add(i), v);
                    sv(dl.add(i), d);
                    arrows[(i - from) / 32] = mask(and(eq(x, b(k::RParen)), eq(xa, b(k::Arrow))));
                    i += 32;
                }
                for (w, m) in arrows[..(i - from) / 32].iter().enumerate() {
                    let mut m = *m;
                    while m != 0 {
                        let close = from + w * 32 + m.trailing_zeros() as usize;
                        m &= m - 1;
                        Self::arrow(t, cl, dl, close);
                    }
                }
            }
            if mask(gt(b(MAX_DEPTH), deepest)) != !0 || at!(dl, n) != 0 {
                return Err(Stop(0, "brackets"));
            }
            for j in 0..BACK / 32 - 3 {
                sv(cl.add(n + 1 + j * 32), zero());
                sv(dl.add(n + 1 + j * 32), zero());
            }
            Ok(())
        }
    }

    /// The parameters of an arrow function end at `close`: marks their opener, and `async` in front of it.
    #[inline(always)]
    unsafe fn arrow(t: &Tape, cl: *mut u8, dl: *mut u8, close: usize) {
        unsafe {
            let Some(o) = Self::opener(dl, close, at!(dl, close)) else { return };
            if at!(cl, o) == c::LP {
                *cl.add(o) = c::LPA;
                if o > 0 && t.kinds[o - 1] == k::KwAsync && at!(cl, o - 1) == c::IDP && !newline(t, o) {
                    *cl.add(o - 1) = c::ASYNC;
                }
            }
        }
    }

    /// The nearest token before `i` that stands at depth `d` or less: the opener if `d` is the depth in front of it.
    #[inline(always)]
    unsafe fn opener(dl: *const u8, i: usize, d: u8) -> Option<usize> {
        unsafe {
            // Depth in front of token j is `dl[j - 1]`.
            let mut end = i;
            loop {
                let v = ld(dl.add(end).sub(33));
                let m = mask(eq(min(v, b(d)), v));
                if likely(m != 0) {
                    let j = end as isize - 1 - m.leading_zeros() as isize;
                    return if j < 0 { None } else { Some(j as usize) };
                }
                if end < 32 {
                    return None;
                }
                end -= 32;
            }
        }
    }

    /// `async`, `static`, `let`, `import`, `of` and `case (`.
    #[inline(never)]
    unsafe fn words(t: &Tape, kinds: *const u8, i: usize, v: V, mut m: u32) -> V {
        unsafe {
            let mut lane = [0u8; 32];
            sv(lane.as_mut_ptr(), v);
            while m != 0 {
                let j = m.trailing_zeros() as usize;
                m &= m - 1;
                let at = i + j;
                let (before, x, a) = (*kinds.add(at).sub(1), *kinds.add(at), *kinds.add(at + 1));
                let identish = |x: u8| {
                    matches!(x, k::Ident | k::IdentEscaped | k::KwLet | k::KwStatic | k::KwAsync | k::KwAwait | k::KwOf | k::KwFrom | k::KwAs | k::KwYield | k::KwAccessor | k::KwUsing)
                };
                lane[j] = match x {
                    k::KwLet if !identish(a) => c::ID,
                    k::KwStatic if matches!(a, k::LParen | k::Eq | k::Semi | k::RBrace | k::Comma | k::Colon | k::Eof) => c::ID,
                    k::KwImport => match a {
                        k::LParen => c::IMPC,
                        k::Dot => c::IMPM,
                        _ => c::IMPORT,
                    },
                    k::KwAsync => {
                        // `async (` is a call until an arrow shows up behind the parenthesis.
                        let member = matches!(before, k::LBrace | k::Comma | k::Semi | k::RBrace | k::KwStatic);
                        let modifier = a == k::KwFunction
                            || identish(a) && *kinds.add(at + 2) == k::Arrow
                            || matches!(a, k::Ident | k::IdentEscaped | k::String | k::StringCooked | k::Number | k::PrivateIdent | k::PrivateIdentEscaped)
                            || member && (matches!(a, k::Star | k::LBracket) || a >= 128);
                        if modifier && !newline(t, at + 1) { c::ASYNC } else { c::ID }
                    }
                    // In front of `:` and `=>` it is a name like any other.
                    k::KwOf if matches!(a, k::Colon | k::Arrow) => c::ID,
                    // A method of that name: its parenthesis is followed by a brace.
                    k::KwCase if matches!(before, k::LBrace | k::RBrace | k::Semi | k::Comma) => {
                        let (mut e, mut open) = (at + 1, 0i32);
                        loop {
                            let x = *kinds.add(e);
                            open += matches!(x, k::LParen) as i32 - matches!(x, k::RParen) as i32;
                            e += 1;
                            if open == 0 || x == k::Eof {
                                break;
                            }
                        }
                        if *kinds.add(e) == k::LBrace { c::ID } else { c::CASE }
                    }
                    _ => lane[j],
                };
            }
            ld(lane.as_ptr())
        }
    }

    /// `[key]: value` against `a ? [b] : c`, `case a: label:` against `a ? b ? c : d : e`. Adds what closes nothing to
    /// `free`.
    #[cold]
    #[inline(never)]
    unsafe fn colons(kinds: *const u8, i: usize, free: V, mut m: u32) -> V {
        unsafe {
            let mut lane = [0u8; 32];
            sv(lane.as_mut_ptr(), free);
            let kind = |j: usize| *kinds.add(j);
            let is_open = |x: u8| matches!(x, k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked);
            let is_close = |x: u8| matches!(x, k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked);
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
                        lane[at] = 0xFF;
                    }
                } else {
                    // Is the colon before the name one of a conditional?
                    let (mut pending, mut open, mut conditional) = (0, 0i32, false);
                    let mut j = colon - 2;
                    while j > 0 {
                        j -= 1;
                        let x = kind(j);
                        if is_close(x) {
                            open += 1;
                        } else if is_open(x) {
                            open -= 1;
                            if open < 0 {
                                break;
                            }
                        } else if open == 0 {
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
                    }
                    if !conditional {
                        lane[at] = 0xFF;
                    }
                }
            }
            ld(lane.as_ptr())
        }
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
            for (j, p) in from.iter_mut().enumerate().take(streams) {
                *p = j * each;
                self.resolve(j * each, j);
            }
            let count = each / 4;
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
                step(b, b.add(i), streams - 1, 0);
            }
        }
    }

    /// Fills the stack of stream `j` with what a run from the start would have there in front of token `p`.
    #[inline(never)]
    unsafe fn resolve(&self, p: usize, j: usize) {
        unsafe {
            let b = self.arena.0;
            let (cl, dl) = (b.add(C), b.add(D));
            let slots = b.add(SLOTS + j * SLOT).cast::<u16>();
            let table = b.add(TABLE).cast::<u64>();
            let mut openers = [0usize; 256];
            let mut d = at!(dl.sub(1), p) as usize;
            let deep = d;
            let mut i = p;
            while d > 0 {
                d -= 1;
                i = Self::opener(dl, i, d as u8).unwrap_or(0);
                openers[d] = i;
            }
            let mut s = self.m.a.start as usize * c::COLS;
            let mut from = 0;
            for (d, &o) in openers[..deep].iter().enumerate() {
                let q = self.walk(cl, dl, table, s, from, o, d as u8);
                let e = *table.add(q + at!(cl, o) as usize);
                *slots.add(d) = e as u16;
                s = (e >> 16) as u16 as usize;
                from = o + 1;
            }
            *slots.add(deep) = self.walk(cl, dl, table, s, from, p, deep as u8) as u16;
        }
    }

    /// The state in front of token `to` of a body that starts at token `from` in state `s`; both stand at depth `d`.
    #[inline(always)]
    unsafe fn walk(&self, cl: *const u8, dl: *const u8, table: *const u64, s: usize, from: usize, to: usize, d: u8) -> usize {
        unsafe {
            let (semi, comma) = (self.m.semi[s / c::COLS], self.m.comma[s / c::COLS]);
            let (mut i, mut s) = (from, s);
            // Behind the last `;` or `,` of the body the state is known.
            let (x, y) = (b(if semi != 0 { c::SEMI } else { 255 }), b(if comma != 0 { c::COMMA } else { 255 }));
            let mut end = to;
            while end > from {
                let v = ld(cl.add(end).sub(32));
                let same = eq(ld(dl.add(end).sub(33)), b(d));
                let m = mask(and(same, or(eq(v, x), eq(v, y))));
                if m != 0 {
                    let j = end as isize - 1 - m.leading_zeros() as isize;
                    if j >= from as isize {
                        i = j as usize + 1;
                        s = if at!(cl, j as usize) == c::SEMI { semi } else { comma } as usize;
                    }
                    break;
                }
                end = end.saturating_sub(32);
            }
            while i < to {
                s = *table.add(s + at!(cl, i) as usize) as u16 as usize;
                if at!(dl, i) > d {
                    // Past the closer.
                    loop {
                        let v = ld(dl.add(i + 1));
                        let m = mask(eq(min(v, b(d)), v));
                        if likely(m != 0) {
                            i += 1 + m.trailing_zeros() as usize;
                            break;
                        }
                        i += 32;
                    }
                }
                i += 1;
            }
            s
        }
    }
}

/// A line terminator between tokens `i - 1` and `i`.
pub fn newline(t: &Tape, i: usize) -> bool {
    if i == 0 || i >= t.n {
        return true;
    }
    let (a, e) = (t.spans[i - 1].end as usize, t.spans[i].start as usize);
    let s = &t.src[a..e];
    s.iter().enumerate().any(|(j, &x)| x == b'\n' || x == b'\r' || (x == 0xE2 && s[j + 1] == 0x80 && matches!(s[j + 2], 0xA8 | 0xA9)))
}

/// The step: the frame's state and the token's class give the role, the state that goes on in this frame and, if the
/// token opens one, the state of the frame below. All tokens write both; what is not needed is overwritten unseen.
#[inline(always)]
unsafe fn step(b: *mut u8, q: *mut u8, stream: usize, u: usize) {
    unsafe {
        let depth = *q.add(D + u).sub(1) as usize;
        let class = *q.add(C + u) as usize;
        let slot = b.add(SLOTS + stream * SLOT + 2 * depth);
        let state = slot.cast::<u16>().read_unaligned() as usize;
        let e = *b.add(TABLE).cast::<u64>().add(state + class);
        slot.cast::<u32>().write_unaligned(e as u32);
        *q.add(R + u) = (e >> 32) as u8;
    }
}
macro_rules! streams {
    ($name:ident $($q:ident $j:literal)+) => {
        #[inline(never)]
        unsafe fn $name(b: *mut u8, from: &[usize; STREAMS], count: usize) {
            unsafe {
                $(let mut $q = b.add(from[$j]);)+
                for _ in 0..count {
                    $(step(b, $q, $j, 0);)+
                    $(step(b, $q, $j, 1);)+
                    $(step(b, $q, $j, 2);)+
                    $(step(b, $q, $j, 3);)+
                    $($q = $q.add(4);)+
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
impl Auto {
    /// For tests and timings of the first two passes.
    pub fn roles(&mut self, t: &Tape, _out: &mut Out) -> Result<(), Stop> {
        assert!(t.n < MAX_TOKENS && t.kinds.len() >= t.n + 8);
        // SAFETY: the lanes have room for `MAX_TOKENS` tokens and `BACK` more.
        unsafe {
            self.scan(t)?;
            self.run(t.n);
        }
        Ok(())
    }
}
const _: () = assert!(SLOTS + STREAMS * SLOT <= TABLE && SLOT >= 2 * (MAX_DEPTH as usize + 8));
const _: u8 = ERROR;
