use oxc_simd::{Avx512, Vec256, Vec512, cpu_version};

use crate::pipeline::source::Source;

use super::{BRACKET_BYTES, avx2};

/// First byte at or after i that is one of needles, or src.len().
#[cpu_version(Avx512)]
#[inline]
pub fn find_avx512<const K: usize>(
    src: Source,
    mut i: usize,
    needles: [u8; K],
    cpu: Avx512,
) -> usize {
    let n = src.len();
    // Most finds hit within a few bytes, where a 32-byte load splits a cache line less often.
    if i < n {
        let m = avx2::any_of(Vec256::read_unaligned(src.window(i), cpu.avx2()), needles).movemask();
        let m = if n - i < 32 { m & ((1u32 << (n - i)) - 1) } else { m };
        if m != 0 {
            return i + m.trailing_zeros() as usize;
        }
        i += 32;
    }
    while i + 64 <= n {
        let m = any_of(Vec512::read_unaligned(src.window(i), cpu), needles);
        if m != 0 {
            return i + m.trailing_zeros() as usize;
        }
        i += 64;
    }
    if i < n {
        // The last window reaches into the padding, so its bits past n are dropped.
        let m =
            any_of(Vec512::read_unaligned(src.window(i), cpu), needles) & ((1u64 << (n - i)) - 1);
        if m != 0 {
            return i + m.trailing_zeros() as usize;
        }
    }
    n
}

/// Bits of the 64 bytes at `base` that are brackets (`(){}[]`): bit `i` for byte `base + i`.
#[cpu_version(Avx512)]
#[inline]
pub fn bracket_bits_avx512(src: &[u8], base: usize, cpu: Avx512) -> u64 {
    any_of(Vec512::read_unaligned(src[base..].first_chunk().unwrap(), cpu), BRACKET_BYTES)
}

/// Compares go to port 5 only, so a pair of needles differing in one bit is one compare.
#[cpu_version(Avx512)]
#[inline(always)]
fn any_of<const N: usize>(v: Vec512, needles: [u8; N]) -> u64 {
    let mut m = 0;
    let mut j = 0;
    while j < N {
        let (a, b) = (needles[j], needles.get(j + 1).copied().unwrap_or(needles[j]));
        if (a ^ b).count_ones() == 1 {
            m |= (v & !(a ^ b)).eq_u8(a & b);
        } else {
            m |= v.eq_u8(a) | v.eq_u8(b);
        }
        j += 2;
    }
    m
}
