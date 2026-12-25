//! The ends of what tokens open, from depth and level alone.
//!
//! `key[j]` is the depth in front of token `j`, times 16, plus how tightly the token holds to what stands before it: 0 closes
//! the frame, 1 ends a statement, 2 is a comma, 3 to 14 are operators, 15 is anything else. What token `i` opens (an operand
//! to its right, a bracket, a statement, a chain of members) ends at the first later token whose key is not above a bound.
//! Differences of bytes stay right across the wrap as long as the depth changes by less than 8 inside the window.
use crate::simd::*;

pub const K: usize = 12;

/// Distances from 1 to `K`; 0 where the end is farther away. `lim` holds `bound + 1`.
#[inline(always)]
pub unsafe fn ends<const K: usize>(key: *const u8, lim: V) -> V {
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
}
