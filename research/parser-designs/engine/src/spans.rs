//! Closers of long brackets.
use crate::simd::*;

/// Ends up to this many tokens away are found without a list.
pub const K: usize = 12;

#[derive(Clone, Copy)]
pub struct Lanes {
    /// Depth behind each token, readable at -1.
    pub depth: *const u8,
    pub span: *const u8,
    pub n: usize,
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
                let (mut open, mut close, mut none, mut two) = (0u64, 0u64, 0u64, 0u64);
                for half in 0..2 {
                    let i = w * 64 + half * 32;
                    let front = ld(l.depth.add(i).sub(1));
                    let behind = ld(l.depth.add(i));
                    let step = sub(behind, front);
                    open |= (mask(eq(step, b(1))) as u64) << (half * 32);
                    close |= (mask(step) as u64) << (half * 32);
                    // The last token of a type behind `:` or `as` ends that as well as its own bracket.
                    two |= (mask(gt(b(255), step)) as u64) << (half * 32);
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
                *self.events.get_unchecked_mut(w) = close & !(sum & !run) | far | two;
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
                *next.add(front.saturating_sub(1).max(behind.min(front)) as usize) = i as u32;
                // `x extends infer y extends infer z extends (a)`
                if unlikely(front > behind.saturating_add(2)) {
                    for d in behind + 1..front - 1 {
                        *next.add(d as usize) = i as u32;
                    }
                }
            }
            // The entries were written one place too high, so that place 0 can take what the last closers find.
            self.to.copy_within(1..total as usize + 1, 0);
        }
    }
}
