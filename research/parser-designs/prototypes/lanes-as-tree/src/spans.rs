//! The ends of everything, from depth and level alone.
//!
//! `key[j]` is the depth in front of token `j`, times 16, plus how tightly the token holds to what stands before
//! it: 0 closes the frame, 1 ends a statement, 2 is a comma, 3 to 14 are operators, 15 is anything else.
//! What token `i` opens (an operand to its right, a bracket, a statement, a chain of members) ends at the first
//! later token with `key <= bound`. `span[i]` is the distance to it, 0 if it is more than `K` tokens away.
use crate::cascade::ends;
use crate::simd::*;
use crate::skel2_tables::cls;

pub const K: usize = 12;

/// Level by class minus `EOF`, for 0..32; higher ones are 15.
pub static LEVEL: [u8; 32] = {
    let mut t = [15; 32];
    let v = [1, 0, 0, 0, 0, 0, 1, 1, 2, 3, 3, 3, 3, 4, 4, 5, 6, 7, 8, 9, 10, 10, 11, 12, 13, 13, 14];
    let mut i = 0;
    while i < v.len() {
        t[i] = v[i];
        i += 1;
    }
    t
};
/// What the bound plus one falls short of 15, by class; classes from 32 on have 15.
pub static SHORT: [u8; 32] = {
    use cls::*;
    let mut t = [0; 32];
    let v = [
        (LP, 0), (LB, 0), (LC, 0), (TH, 0), (CASE, 0), (QUES, 0), (SEMI, 1), (TM, 1), (COLON, 2), (COMMA, 2), (EQ, 2), (ASOP, 2),
        (ARROW, 2), (OROR, 4), (NULLISH, 4), (ANDAND, 5), (BOR, 6), (XOR, 7), (BAND, 8), (EQL, 9), (REL, 10), (IN, 10), (SHIFT, 11),
        (ADD, 12), (STAR, 13), (MUL, 13), (POW, 13),
    ];
    let mut i = 0;
    while i < v.len() {
        t[v[i].0 as usize] = 14 - v[i].1;
        i += 1;
    }
    t
};

#[derive(Clone, Copy)]
pub struct Lanes {
    /// Class of each token.
    pub class: *const u8,
    /// Class minus `EOF`, 0 where a statement ends in front of the token, 128 and up for what ends nothing.
    pub level: *const u8,
    /// Depth behind each token, readable at -1.
    pub depth: *const u8,
    pub key: *mut u8,
    pub span: *mut u8,
    pub n: usize,
}

#[inline(always)]
unsafe fn shl4(v: V) -> V {
    unsafe { _mm256_and_si256(_mm256_slli_epi16::<4>(v), b(0xF0)) }
}

/// Tokens handled at a time: small enough for the first cache, large enough that the keys have left the store
/// buffer when the shifted loads want them.
const CHUNK: usize = 1024;

/// Fills `key` and `span`. All lanes need 96 readable and writable tokens behind the last one.
#[inline(never)]
pub unsafe fn spans(l: Lanes) {
    unsafe {
        let (l0, l1) = (row(LEVEL.as_ptr()), row(LEVEL.as_ptr().add(16)));
        let (s0, s1) = (row(SHORT.as_ptr()), row(SHORT.as_ptr().add(16)));
        let mut done = 0;
        let mut i = 0;
        while i < l.n {
            let to = (i + CHUNK).min(l.n);
            while done < to + 32 {
                let v = min(ld(l.level.add(done)), b(31));
                let four = sel(shuf(l0, v), shuf(l1, v), up::<3>(v));
                sv(l.key.add(done), or(shl4(ld(l.depth.add(done).sub(1))), four));
                done += 32;
            }
            while i < to {
                let depth = ld(l.depth.add(i));
                // Classes from 32 on get their top bit set, which makes the shuffles give 0.
                let c = adds(ld(l.class.add(i)), b(96));
                let short = sel(shuf(s0, c), shuf(s1, c), up::<3>(c));
                let lim = sub(or(shl4(depth), b(15)), short);
                // Differences of keys are right unless the depth rises by 8 inside the window. It rises by one per
                // token at most, so that shows as a rise of 6 at a distance of 10.
                let rise = mask(gt(sub(ld(l.depth.add(i + 10)), depth), b(5)));
                sv(l.span.add(i), ends::<K>(l.key.add(i), lim));
                if unlikely(rise != 0) {
                    steep(&l, i);
                }
                i += 32;
            }
        }
    }
}

/// The same by hand, where nesting gets much deeper within a few tokens.
#[cold]
#[inline(never)]
unsafe fn steep(l: &Lanes, i: usize) {
    unsafe {
        let level = |j: usize| LEVEL[(*l.level.add(j)).min(31) as usize];
        for a in i..i + 32 {
            let d = *l.depth.add(a);
            let c = *l.class.add(a) as usize;
            let lim = 15 - if c < 32 { SHORT[c] } else { 0 };
            let end = (1..=K).find(|&k| {
                let at = *l.depth.add(a + k - 1);
                at < d || at == d && level(a + k) < lim
            });
            *l.span.add(a) = end.unwrap_or(0) as u8;
        }
    }
}

/// Closers of the openers whose bracket is longer than `K` tokens, in the order of the openers.
///
/// Such an opener is a set bit of `mask`; `rank` counts the bits of all words before, so the closer of opener `i` is
/// `to[rank[i / 64] + popcount(mask[i / 64] below i % 64)]`.
#[derive(Default)]
pub struct Far {
    pub mask: Vec<u64>,
    pub rank: Vec<u32>,
    pub to: Vec<u32>,
    events: Vec<u64>,
    list: Vec<u32>,
}

impl Far {
    pub fn reserve(&mut self, n: usize) {
        let words = n / 64 + 2;
        if self.mask.len() < words {
            self.mask.resize(words, 0);
            self.rank.resize(words, 0);
            self.events.resize(words, 0);
            self.to.resize(n + 64, 0);
            self.list.resize(n + 64, 0);
        }
    }

    /// The closer of an opener without a span.
    #[inline(always)]
    pub fn closer(&self, i: usize) -> usize {
        let below = self.mask[i / 64] & ((1 << (i % 64)) - 1);
        self.to[self.rank[i / 64] as usize + below.count_ones() as usize] as usize
    }

    /// From right to left with one slot per depth: every event leaves its position there and takes what the nearest one
    /// to its right left. An opener finds its closer that way; what a closer finds is written and overwritten.
    #[inline(never)]
    pub unsafe fn fill(&mut self, l: Lanes) {
        unsafe {
            let words = l.n.div_ceil(64);
            let (mut before, mut carry, mut total) = (0u64, false, 0u32);
            for w in 0..words {
                let (mut open, mut close, mut none) = (0u64, 0u64, 0u64);
                for half in 0..2 {
                    let i = w * 64 + half * 32;
                    let front = ld(l.depth.add(i).sub(1));
                    let behind = ld(l.depth.add(i));
                    // Not a comparison: depths go beyond 127.
                    let step = sub(behind, front);
                    open |= (mask(eq(step, b(1))) as u64) << (half * 32);
                    close |= (mask(step) as u64) << (half * 32);
                    none |= (mask(eq(ld(l.span.add(i)), zero())) as u64) << (half * 32);
                }
                // Behind an opener with a span, a carry runs to the next bracket. If that is a closer, the pair is done.
                let near = open & !none;
                let run = !(open | close);
                let start = near << 1 | before >> 63;
                before = near;
                let (sum, c1) = start.overflowing_add(run);
                let (sum, c2) = sum.overflowing_add(carry as u64);
                carry = c1 | c2;
                let far = open & none;
                *self.mask.get_unchecked_mut(w) = far;
                *self.rank.get_unchecked_mut(w) = total;
                total += far.count_ones();
                *self.events.get_unchecked_mut(w) = close & !(sum & !run) | far;
            }
            let count = flatten_sparse(&self.events[..words], self.list.as_mut_ptr());
            let mut next = [l.n as u32; 256];
            let next = next.as_mut_ptr();
            let list = self.list.as_ptr();
            let to = self.to.as_mut_ptr();
            let mut free = total as usize;
            let mut e = count;
            while e > 0 {
                e -= 1;
                let i = *list.add(e) as usize;
                let p = l.depth.add(i);
                let (behind, front) = (*p, *p.sub(1));
                let slot = next.add(behind.min(front) as usize);
                *to.add(free) = *slot;
                free -= (behind > front) as usize;
                *slot = i as u32;
            }
            // The entries were written one place too high, so that place 0 can take what the last closers find.
            self.to.copy_within(1..total as usize + 1, 0);
        }
    }
}
