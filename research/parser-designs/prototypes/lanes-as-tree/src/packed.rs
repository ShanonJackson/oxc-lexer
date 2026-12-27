//! Experiment: one entry of 16 bytes per token instead of one lane per property.
//!
//! The parser wants lanes, because it works on 32 tokens at once. A consumer that jumps around wants
//! everything about a token in one cache line. [`pack`] makes the entries from the lanes, so its time is
//! what a parser would pay at most. [`query`] is written once for both layouts.
use crate::access::{ARGUMENTS, Answer, CALLEE, FUNCTION};
use crate::index::Functions;
use crate::roles::*;
use crate::view::{Ast, COMMA_LEVEL};
use std::arch::x86_64::*;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
#[repr(C, align(16))]
pub struct Entry {
    pub start: u32,
    pub end: u32,
    pub link: u32,
    /// As the parser stores it, see [`NORM`].
    pub raw: u8,
    pub kind: u8,
    pub frame: u8,
    pub level: u8,
}

/// Writes the entries of all tokens and of up to seven behind the last.
pub fn pack(a: &Ast, out: &mut Vec<Entry>) {
    let n = a.n.next_multiple_of(8);
    out.clear();
    out.reserve(n);
    assert!(a.raw.len() >= n && a.kinds.len() >= n && a.frames.len() >= n && a.levels.len() >= n && a.links.len() >= n);
    let spans = a.spans.len();
    // SAFETY: every lane has `n` elements (the spans are checked below), `out` has room for `n`.
    unsafe {
        let to = out.as_mut_ptr().cast::<__m128i>();
        let byte = |p: *const u8, i: usize| _mm_loadl_epi64(p.add(i).cast());
        let mut i = 0;
        while i + 8 <= spans && i < n {
            let x = _mm_unpacklo_epi8(byte(a.raw.as_ptr(), i), byte(a.kinds.as_ptr(), i));
            let y = _mm_unpacklo_epi8(byte(a.frames.as_ptr(), i), byte(a.levels.as_ptr(), i));
            let meta = [_mm_unpacklo_epi16(x, y), _mm_unpackhi_epi16(x, y)];
            let mut half = 0;
            while half < 2 {
                let at = i + 4 * half;
                let l = _mm_loadu_si128(a.links.as_ptr().add(at).cast());
                let (lo, hi) = (_mm_unpacklo_epi32(l, meta[half]), _mm_unpackhi_epi32(l, meta[half]));
                let s = a.spans.as_ptr().add(at).cast::<__m128i>();
                let (s0, s1) = (_mm_loadu_si128(s), _mm_loadu_si128(s.add(1)));
                _mm_store_si128(to.add(at), _mm_unpacklo_epi64(s0, lo));
                _mm_store_si128(to.add(at + 1), _mm_unpackhi_epi64(s0, lo));
                _mm_store_si128(to.add(at + 2), _mm_unpacklo_epi64(s1, hi));
                _mm_store_si128(to.add(at + 3), _mm_unpackhi_epi64(s1, hi));
                half += 1;
            }
            i += 8;
        }
        out.set_len(i.min(n));
    }
    for i in out.len()..a.n {
        let s = a.spans[i];
        out.push(Entry { start: s.start, end: s.end, link: a.links[i], raw: a.raw[i], kind: a.kinds[i], frame: a.frames[i], level: a.levels[i] });
    }
}

/// What a query needs to know about a token.
pub trait Layout: Copy {
    /// The level of a comma.
    const COMMA: u8;
    /// Whether the link of a comma leads to the next one.
    const SEPARATORS: bool = false;
    /// From a closing bracket to its opener.
    #[inline(always)]
    fn open(self, i: usize) -> usize {
        self.link(i)
    }
    fn role(self, i: usize) -> u8;
    fn link(self, i: usize) -> usize;
    fn start(self, i: usize) -> u32;
    fn end(self, i: usize) -> u32;
    fn frame(self, i: usize) -> u8;
    fn level(self, i: usize) -> u8;
}
impl Layout for &crate::v4::view::Ast<'_> {
    const COMMA: u8 = crate::v4::view::COMMA_LEVEL;
    const SEPARATORS: bool = true;
    #[inline(always)]
    fn open(self, i: usize) -> usize {
        self.open(i)
    }
    #[inline(always)]
    fn role(self, i: usize) -> u8 {
        self.raw[i]
    }
    #[inline(always)]
    fn link(self, i: usize) -> usize {
        self.link(i)
    }
    #[inline(always)]
    fn start(self, i: usize) -> u32 {
        self.spans[i].start
    }
    #[inline(always)]
    fn end(self, i: usize) -> u32 {
        self.spans[i].end
    }
    #[inline(always)]
    fn frame(self, i: usize) -> u8 {
        self.frames[i]
    }
    #[inline(always)]
    fn level(self, i: usize) -> u8 {
        self.levels[i] & 15
    }
}
impl Layout for &Ast<'_> {
    const COMMA: u8 = COMMA_LEVEL;
    #[inline(always)]
    fn role(self, i: usize) -> u8 {
        Ast::role(self, i)
    }
    #[inline(always)]
    fn link(self, i: usize) -> usize {
        Ast::link(self, i)
    }
    #[inline(always)]
    fn start(self, i: usize) -> u32 {
        self.spans[i].start
    }
    #[inline(always)]
    fn end(self, i: usize) -> u32 {
        self.spans[i].end
    }
    #[inline(always)]
    fn frame(self, i: usize) -> u8 {
        self.frames[i]
    }
    #[inline(always)]
    fn level(self, i: usize) -> u8 {
        self.levels[i]
    }
}
impl Layout for &[Entry] {
    const COMMA: u8 = COMMA_LEVEL;
    #[inline(always)]
    fn role(self, i: usize) -> u8 {
        NORM[self[i].raw as usize]
    }
    #[inline(always)]
    fn link(self, i: usize) -> usize {
        self[i].link as usize
    }
    #[inline(always)]
    fn start(self, i: usize) -> u32 {
        self[i].start
    }
    #[inline(always)]
    fn end(self, i: usize) -> u32 {
        self[i].end
    }
    #[inline(always)]
    fn frame(self, i: usize) -> u8 {
        self[i].frame
    }
    #[inline(always)]
    fn level(self, i: usize) -> u8 {
        self[i].level
    }
}

/// The questions of [`crate::access`] about the call at the `(` `i`, without the general functions of
/// [`Ast`]. Functions always come from the index.
#[inline(always)]
pub fn query<L: Layout, const Q: u32>(t: L, f: &Functions, i: usize) -> Answer {
    let mut x = Answer::default();
    if Q & CALLEE != 0 {
        let c = i - 1 - (t.role(i - 1) == QDOT) as usize;
        x.callee = match t.role(c) {
            REF => t.start(c),
            NAME if matches!(t.role(c - 1), DOT | QDOT) && t.role(c.saturating_sub(2)) != META => t.start(c),
            CLOSE => {
                let o = t.open(c);
                if t.role(o) == INDEX { t.start(o + 1) } else { t.end(c) }
            }
            _ => t.end(c),
        };
    }
    if Q & ARGUMENTS != 0 {
        let (mut p, end) = (i + 1, t.link(i));
        while p < end {
            x.arguments += 1;
            x.starts = x.starts.wrapping_add(t.start(p));
            if L::SEPARATORS && p > i + 1 {
                p = t.link(p - 1) + 1;
                continue;
            }
            // Over brackets to the next comma.
            loop {
                let opens = t.frame(p + 1) > t.frame(p);
                p = if opens { t.link(p) } else { p } + 1;
                if t.level(p) <= L::COMMA {
                    break;
                }
            }
            p += 1;
        }
    }
    if Q & FUNCTION != 0 {
        x.function = f.around(i).map_or(0, |b| t.start(b.body as usize));
    }
    x
}
