//! The few vector operations of the first pass. Lanes hold one byte per token; masks are 0 or 0xFF bytes.
pub use core::arch::x86_64::*;
use std::hint::cold_path;

pub type V = __m256i;

#[inline(always)]
pub fn likely(c: bool) -> bool {
    if !c {
        cold_path();
    }
    c
}
#[inline(always)]
pub fn unlikely(c: bool) -> bool {
    if c {
        cold_path();
    }
    c
}
#[inline(always)]
pub unsafe fn ld(p: *const u8) -> V {
    _mm256_loadu_si256(p.cast())
}
#[inline(always)]
pub unsafe fn sv(p: *mut u8, v: V) {
    _mm256_storeu_si256(p.cast(), v)
}
#[inline(always)]
pub fn b(x: u8) -> V {
    unsafe { _mm256_set1_epi8(x as i8) }
}
#[inline(always)]
pub fn eq(a: V, c: V) -> V {
    unsafe { _mm256_cmpeq_epi8(a, c) }
}
#[inline(always)]
pub fn gt(a: V, c: V) -> V {
    unsafe { _mm256_cmpgt_epi8(a, c) }
}
#[inline(always)]
pub fn or(a: V, c: V) -> V {
    unsafe { _mm256_or_si256(a, c) }
}
#[inline(always)]
pub fn and(a: V, c: V) -> V {
    unsafe { _mm256_and_si256(a, c) }
}
#[inline(always)]
pub fn sub(a: V, c: V) -> V {
    unsafe { _mm256_sub_epi8(a, c) }
}
#[inline(always)]
pub fn min(a: V, c: V) -> V {
    unsafe { _mm256_min_epu8(a, c) }
}
/// Bit `7 - N` of every byte in the place that `sel` looks at.
#[inline(always)]
fn up<const N: i32>(a: V) -> V {
    unsafe { _mm256_slli_epi16::<N>(a) }
}
/// `c` where the highest bit of `m` is set, else `a`.
#[inline(always)]
pub fn sel(a: V, c: V, m: V) -> V {
    unsafe { _mm256_blendv_epi8(a, c, m) }
}
#[inline(always)]
unsafe fn row(t: *const u8) -> V {
    _mm256_broadcastsi128_si256(_mm_loadu_si128(t.cast()))
}
/// `t[x]` for kinds of tokens, which are 0 to 95 and 128 to 207. `JS`: a JavaScript file has none from 176 on but 255.
#[inline(always)]
pub fn lut<const JS: bool>(t: &[u8; 256], x: V) -> V {
    unsafe {
        let p = t.as_ptr();
        let lo = and(x, b(15));
        let r = |i: usize| _mm256_shuffle_epi8(row(p.add(i * 16)), lo);
        let (b4, b5, b6) = (up::<3>(x), up::<2>(x), up::<1>(x));
        let low = sel(sel(sel(r(0), r(1), b4), sel(r(2), r(3), b4), b5), sel(r(4), r(5), b4), b6);
        let high = sel(r(8), r(9), b4);
        let high = if JS { sel(high, r(10), b5) } else { sel(sel(high, sel(r(10), r(11), b4), b5), r(12), b6) };
        sel(low, high, x)
    }
}
