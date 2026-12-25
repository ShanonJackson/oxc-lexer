//! Ends of everything as a next-smaller-value problem in one byte per token.
//!
//! `key[j] = depth in front of j * 16 + level`, `bound[i] = depth behind i * 16 + loosest level that does not
//! end what i opens`. The end is the first `j > i` with `key[j] <= bound[i]`; differences of bytes stay right
//! across the wrap as long as the depth changes by less than 8 inside the window. For 32 tokens at a time the
//! distance to the end is `max over k of sign(K + 1 - k)`, three instructions per offset `k`, whatever the
//! tokens are: no list of events, no branch.
use crate::simd::*;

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

/// The same with a blend instead of sign and maximum: two instructions per offset where blends are cheap.
#[inline(always)]
pub unsafe fn ends_blend<const K: usize>(key: *const u8, lim: V) -> V {
    unsafe {
        let mut best = zero();
        let mut k = K;
        let lim = sub(lim, b(1));
        while k > 0 {
            // `bound - key` is negative where the token at distance `k` does not end it.
            let t = _mm256_sub_epi8(lim, ld(key.add(k)));
            best = _mm256_blendv_epi8(b(k as u8), best, t);
            k -= 1;
        }
        best
    }
}
