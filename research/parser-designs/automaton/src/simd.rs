//! Thin AVX2 vocabulary. Lanes hold one byte per token; masks are 0 or 0xFF bytes.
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
    unsafe { _mm256_loadu_si256(p.cast()) }
}
#[inline(always)]
pub unsafe fn sv(p: *mut u8, v: V) {
    unsafe { _mm256_storeu_si256(p.cast(), v) }
}
#[inline(always)]
pub fn zero() -> V {
    unsafe { _mm256_setzero_si256() }
}
#[inline(always)]
pub fn b(x: u8) -> V {
    unsafe { _mm256_set1_epi8(x as i8) }
}
#[inline(always)]
pub fn eq(a: V, c: V) -> V {
    unsafe { _mm256_cmpeq_epi8(a, c) }
}
/// Signed `a > c`.
#[inline(always)]
pub fn gt(a: V, c: V) -> V {
    unsafe { _mm256_cmpgt_epi8(a, c) }
}
/// Unsigned `a > c`, for depths.
#[inline(always)]
pub fn above(a: V, c: V) -> V {
    unsafe { _mm256_xor_si256(_mm256_cmpeq_epi8(_mm256_max_epu8(a, c), c), _mm256_set1_epi8(-1)) }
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
pub fn xor(a: V, c: V) -> V {
    unsafe { _mm256_xor_si256(a, c) }
}
/// `!a & c`
#[inline(always)]
pub fn andnot(a: V, c: V) -> V {
    unsafe { _mm256_andnot_si256(a, c) }
}
#[inline(always)]
pub fn add(a: V, c: V) -> V {
    unsafe { _mm256_add_epi8(a, c) }
}
#[inline(always)]
pub fn sub(a: V, c: V) -> V {
    unsafe { _mm256_sub_epi8(a, c) }
}
#[inline(always)]
pub fn max(a: V, c: V) -> V {
    unsafe { _mm256_max_epu8(a, c) }
}
#[inline(always)]
pub fn min(a: V, c: V) -> V {
    unsafe { _mm256_min_epu8(a, c) }
}
/// Unsigned saturating sum.
#[inline(always)]
pub fn adds(a: V, c: V) -> V {
    unsafe { _mm256_adds_epu8(a, c) }
}
/// Bits of each byte moved up by `N`; only the top bit of a byte is meaningful afterwards.
#[inline(always)]
pub fn up<const N: i32>(a: V) -> V {
    unsafe { _mm256_slli_epi16::<N>(a) }
}
/// `m ? c : a` by the top bit of each byte of `m`.
///
/// That is `vpblendvb`, but a loop full of it takes the clock of a Xeon (Cascade Lake) from 3.4 to 2.9 GHz, until 0.7 ms behind it. Four plain instructions do not.
/// Zen keeps its clock and does the blend in one step: there the feature `blend` may be a little faster.
#[inline(always)]
pub fn sel(a: V, c: V, m: V) -> V {
    unsafe {
        if cfg!(feature = "blend") {
            return _mm256_blendv_epi8(a, c, m);
        }
        let mut m = _mm256_cmpgt_epi8(_mm256_setzero_si256(), m);
        // Without this LLVM makes a blend of it again.
        std::arch::asm!("/* {0} */", inout(ymm_reg) m, options(pure, nomem, nostack, preserves_flags));
        _mm256_or_si256(_mm256_and_si256(m, c), _mm256_andnot_si256(m, a))
    }
}
#[inline(always)]
pub fn mask(v: V) -> u32 {
    unsafe { _mm256_movemask_epi8(v) as u32 }
}
#[inline(always)]
pub unsafe fn row(t: *const u8) -> V {
    unsafe { _mm256_broadcastsi128_si256(_mm_loadu_si128(t.cast())) }
}
#[inline(always)]
pub fn shuf(t: V, x: V) -> V {
    unsafe { _mm256_shuffle_epi8(t, x) }
}
/// `t[x]` for `x < 16`; bits 4 to 6 of `x` are ignored, bit 7 gives zero.
#[inline(always)]
pub fn lut16(t: &[u8; 16], x: V) -> V {
    unsafe { shuf(row(t.as_ptr()), x) }
}
/// `t[x]` for `x < 16`, zero for larger bytes.
#[inline(always)]
pub fn lut_low(t: &[u8; 16], x: V) -> V {
    lut16(t, adds(x, b(0x70)))
}
/// `cols[x & 15] & rows[x >> 4]` for `x < 128`.
#[inline(always)]
pub fn rect(cols: &[u8; 16], rows: &[u8; 16], x: V) -> V {
    unsafe { and(lut16(cols, x), lut16(rows, and(_mm256_srli_epi16::<4>(x), b(15)))) }
}
#[inline(always)]
pub fn lut96(t: &[u8; 96], x: V) -> V {
    unsafe {
        let p = t.as_ptr();
        let b4 = up::<3>(x);
        let b5 = up::<2>(x);
        let b6 = up::<1>(x);
        let a = sel(shuf(row(p), x), shuf(row(p.add(16)), x), b4);
        let c = sel(shuf(row(p.add(32)), x), shuf(row(p.add(48)), x), b4);
        let d = sel(shuf(row(p.add(64)), x), shuf(row(p.add(80)), x), b4);
        sel(sel(a, c, b5), d, b6)
    }
}
/// Token kinds use 0..96 and 128..208.
#[inline(always)]
pub fn lut_kind(t: &[u8; 256], x: V) -> V {
    unsafe {
        let p = t.as_ptr();
        let lo = and(x, b(15));
        let b4 = up::<3>(x);
        let b5 = up::<2>(x);
        let b6 = up::<1>(x);
        macro_rules! r { ($i:expr) => { shuf(row(p.add($i * 16)), lo) }; }
        let a = sel(r!(0), r!(1), b4);
        let c = sel(r!(2), r!(3), b4);
        let d = sel(r!(4), r!(5), b4);
        let low = sel(sel(a, c, b5), d, b6);
        let e = sel(r!(8), r!(9), b4);
        let f = sel(r!(10), r!(11), b4);
        let high = sel(sel(e, f, b5), r!(12), b6);
        sel(low, high, x)
    }
}
/// `v` moved up by one and by two tokens, filled from the block before it.
#[inline(always)]
pub fn prev12(v: V, before: V) -> (V, V) {
    unsafe {
        let mid = _mm256_permute2x128_si256::<0x21>(before, v);
        (_mm256_alignr_epi8::<15>(v, mid), _mm256_alignr_epi8::<14>(v, mid))
    }
}
#[inline(always)]
pub fn prev1(v: V, before: V) -> V {
    unsafe { _mm256_alignr_epi8::<15>(v, _mm256_permute2x128_si256::<0x21>(before, v)) }
}
/// The least byte.
#[inline(always)]
pub fn least(v: V) -> u8 {
    unsafe {
        let x = _mm_min_epu8(_mm256_castsi256_si128(v), _mm256_extracti128_si256::<1>(v));
        let x = _mm_min_epu8(x, _mm_srli_epi16::<8>(x));
        _mm_cvtsi128_si32(_mm_minpos_epu16(x)) as u8
    }
}
/// Sum of the bytes, as signed numbers.
#[inline(always)]
pub fn signed_sum(v: V) -> i64 {
    unsafe {
        let s = _mm256_sad_epu8(_mm256_xor_si256(v, _mm256_set1_epi8(-128)), _mm256_setzero_si256());
        let s = _mm_add_epi64(_mm256_castsi256_si128(s), _mm256_extracti128_si256::<1>(s));
        _mm_cvtsi128_si64(s) + _mm_extract_epi64::<1>(s) - 32 * 128
    }
}
/// Running sum of the bytes of `x`, continued from `run` (its last sum in every byte).
#[inline(always)]
pub fn sum(x: V, run: &mut V) -> V {
    unsafe {
        let x = add(x, _mm256_slli_si256::<1>(x));
        let x = add(x, _mm256_slli_si256::<2>(x));
        let x = add(x, _mm256_slli_si256::<4>(x));
        let x = add(x, _mm256_slli_si256::<8>(x));
        let c = shuf(_mm256_permute2x128_si256::<0x08>(x, x), b(15));
        let x = add(add(x, c), *run);
        *run = shuf(_mm256_permute4x64_epi64::<0xFF>(x), b(7));
        x
    }
}

/// The same value, but the compiler does not see where it came from: a condition made of several parts stays one branch
/// instead of one branch per part.
#[inline(always)]
pub fn whole(x: bool) -> bool {
    let mut x = x as u32;
    // SAFETY: does nothing.
    unsafe { std::arch::asm!("/* {0:e} */", inout(reg) x, options(pure, nomem, nostack, preserves_flags)) };
    x != 0
}

/// Positions of the set bits of a byte, and their number.
static BITS: [[u8; 8]; 256] = {
    let mut t = [[0u8; 8]; 256];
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
static ONES: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = (i as u32).count_ones() as u8;
        i += 1;
    }
    t
};

/// Writes the positions of the set bits of `masks`, offset by 64 per word, and returns their
/// number. May write up to 64 entries more than that. No branch depends on the masks.
#[cfg(not(target_feature = "avx512vbmi2"))]
#[inline(always)]
pub unsafe fn flatten(masks: &[u64], out: *mut u32) -> usize {
    unsafe {
        let mut p = out;
        let mut base = zero();
        let eight = _mm256_set1_epi32(8);
        for m in masks {
            let m = std::ptr::from_ref(m).cast::<u8>();
            for j in 0..8 {
                let byte = *m.add(j) as usize;
                let at = _mm256_cvtepu8_epi32(_mm_loadl_epi64(BITS.as_ptr().add(byte).cast()));
                _mm256_storeu_si256(p.cast(), _mm256_add_epi32(at, base));
                base = _mm256_add_epi32(base, eight);
                p = p.add(*ONES.get_unchecked(byte) as usize);
            }
        }
        p.offset_from(out) as usize
    }
}

#[cfg(target_feature = "avx512vbmi2")]
#[inline(always)]
pub unsafe fn flatten(masks: &[u64], out: *mut u32) -> usize {
    unsafe {
        let mut p = out;
        let id: [u8; 64] = core::array::from_fn(|i| i as u8);
        let id = _mm512_loadu_si512(id.as_ptr().cast());
        for (w, &m) in masks.iter().enumerate() {
            let at = _mm512_maskz_compress_epi8(m, id);
            let base = _mm512_set1_epi32((w * 64) as i32);
            let count = m.count_ones() as usize;
            _mm512_storeu_si512(p.cast(), _mm512_add_epi32(base, _mm512_cvtepu8_epi32(_mm512_castsi512_si128(at))));
            _mm512_storeu_si512(p.add(16).cast(), _mm512_add_epi32(base, _mm512_cvtepu8_epi32(_mm512_extracti32x4_epi32::<1>(at))));
            if unlikely(count > 32) {
                _mm512_storeu_si512(p.add(32).cast(), _mm512_add_epi32(base, _mm512_cvtepu8_epi32(_mm512_extracti32x4_epi32::<2>(at))));
                _mm512_storeu_si512(p.add(48).cast(), _mm512_add_epi32(base, _mm512_cvtepu8_epi32(_mm512_extracti32x4_epi32::<3>(at))));
            }
            p = p.add(count);
        }
        p.offset_from(out) as usize
    }
}

/// `flatten` for masks with few bits set.
#[inline(always)]
pub unsafe fn flatten_sparse(masks: &[u64], out: *mut u32) -> usize {
    unsafe {
        let mut p = out;
        for (w, &m) in masks.iter().enumerate() {
            let base = (w * 64) as u32;
            let mut m = m;
            let mut q = p;
            let end = p.add(m.count_ones() as usize);
            loop {
                for j in 0..4 {
                    // Volatile keeps the four stores scalar.
                    q.add(j).write_volatile(base + m.trailing_zeros());
                    m &= m.wrapping_sub(1);
                }
                q = q.add(4);
                if likely(q >= end) {
                    break;
                }
            }
            p = end;
        }
        p.offset_from(out) as usize
    }
}
/// `lut_kind` for the kinds a JavaScript file can have, 0..96 and 128..176, and for 255.
#[inline(always)]
pub fn lut_js(t: &[u8; 256], x: V) -> V {
    unsafe {
        let p = t.as_ptr();
        let lo = and(x, b(15));
        let b4 = up::<3>(x);
        let b5 = up::<2>(x);
        let b6 = up::<1>(x);
        macro_rules! r { ($i:expr) => { shuf(row(p.add($i * 16)), lo) }; }
        let a = sel(r!(0), r!(1), b4);
        let c = sel(r!(2), r!(3), b4);
        let d = sel(r!(4), r!(5), b4);
        let low = sel(sel(a, c, b5), d, b6);
        let high = sel(sel(r!(8), r!(9), b4), r!(10), b5);
        sel(low, high, x)
    }
}
