//! [`Vec512`], a 512-bit SIMD vector, which only the [`Avx512`] CPU feature set has.
//!
//! Unlike [`Vec128`] and [`Vec256`], it isn't generic over the CPU type, because no other
//! feature set has 512-bit vectors. Code which uses it is compiled on every platform, like other
//! SIMD code, but [`Avx512`] is uninhabited on platforms other than x86_64, so it never runs there.
//!
//! The methods are the AVX-512 operations which the lexer's kernels use. Where AVX2 returns
//! a vector of `0x00` / `0xFF` bytes, which [`Vec256::movemask`] turns into a bitmask,
//! AVX-512 compares and tests write a mask register directly. These methods return it as a `u64`,
//! where bit N is for byte N. LLVM keeps it in a mask register where it's used as one.
//!
//! Code which uses [`Vec512`] must be compiled with AVX-512 enabled, the same as AVX2 code must
//! be compiled with AVX2 enabled. See [`simd`] module docs.
//!
//! [`Avx512`]: crate::cpu::Avx512
//! [`Vec128`]: super::Vec128
//! [`Vec256`]: super::Vec256
//! [`Vec256::movemask`]: super::Vec256::movemask
//! [`simd`]: super

// These methods must be inlined to get the `target_feature`s of the functions calling them,
// otherwise the intrinsics also can't be inlined into them - 2 function calls for each method
#![expect(clippy::inline_always)]

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

use crate::cpu::Avx512;

use super::VecData512;

#[cfg_attr(target_arch = "x86_64", expect(unused_imports))]
use super::macros::unused;

#[cfg(test)]
mod tests;

/// The platform's SIMD type, which [`Vec512`] wraps.
///
/// [`__m512i`] on x86_64. On other platforms, a [`Vec512`] can never be created,
/// and this is a [`VecData512`], which has the same size and alignment (64 bytes, aligned on 64).
/// So [`Vec512`] has the same layout on every platform.
///
/// [`__m512i`]: https://doc.rust-lang.org/std/arch/x86_64/struct.__m512i.html
type Vec512Inner = cfg_select! {
    target_arch = "x86_64" => __m512i,
    _ => VecData512,
};

/// 512-bit SIMD vector.
///
/// Holds an [`Avx512`], so a vector can only exist if the CPU supports AVX-512.
/// [`Avx512`] is zero-sized, so [`Vec512`] is the same size as the type it wraps.
///
/// [`Avx512`]: crate::cpu::Avx512
#[cfg_attr(not(target_arch = "x86_64"), expect(dead_code))]
#[derive(Clone, Copy)]
#[must_use]
pub struct Vec512 {
    inner: Vec512Inner,
    cpu: Avx512,
}

/// Right-hand side of a [`Vec512`] operation.
///
/// Either another [`Vec512`], or a `u8` which is repeated to fill a [`Vec512`].
pub trait Operand512 {
    /// Convert to a [`Vec512`].
    fn into_vec512(self, cpu: Avx512) -> Vec512;
}

impl Operand512 for Vec512 {
    #[inline(always)]
    fn into_vec512(self, _cpu: Avx512) -> Vec512 {
        self
    }
}

impl Operand512 for u8 {
    #[inline(always)]
    fn into_vec512(self, cpu: Avx512) -> Vec512 {
        Vec512::splat(self, cpu)
    }
}

/// Internal methods and accessors.
impl Vec512 {
    /// Create a [`Vec512`] wrapping `inner`.
    #[cfg_attr(not(target_arch = "x86_64"), expect(dead_code))]
    #[inline(always)]
    fn new(inner: Vec512Inner, cpu: Avx512) -> Self {
        Self { inner, cpu }
    }

    /// Get the `Avx512` token from this [`Vec512`].
    #[inline(always)]
    pub fn cpu(self) -> Avx512 {
        self.cpu
    }
}

/// Creation methods.
impl Vec512 {
    /// Create a [`Vec512`] with all bits zero.
    #[inline(always)]
    pub fn zero(cpu: Avx512) -> Self {
        Self::splat(0, cpu)
    }

    /// Create a [`Vec512`] by repeating `n` 64 times.
    #[inline(always)]
    pub fn splat(n: u8, cpu: Avx512) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Avx512` type guarantees CPU supports AVX-512
                Self::new(unsafe { _mm512_set1_epi8(n.cast_signed()) }, cpu)
            }
            _ => unused!(n, cpu),
        }
    }
}

/// Load / store methods.
impl Vec512 {
    /// Read a [`VecData512`] into a [`Vec512`], with an aligned load.
    #[inline(always)]
    pub fn read(data: &VecData512, cpu: Avx512) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Avx512` type guarantees CPU supports AVX-512.
                // `VecData512` is 64 bytes, aligned on 64, so valid for an aligned 64-byte read.
                Self::new(unsafe { _mm512_load_si512(data.as_ptr().cast()) }, cpu)
            }
            _ => unused!(data, cpu),
        }
    }

    /// Read 64 bytes into a [`Vec512`], with no alignment requirement.
    #[inline(always)]
    pub fn read_unaligned(bytes: &[u8; 64], cpu: Avx512) -> Self {
        // SAFETY: `bytes` is valid for reads of 64 bytes
        unsafe { Self::load_unaligned(bytes.as_ptr(), cpu) }
    }

    /// Load 64 bytes from `ptr` into a [`Vec512`], with no alignment requirement.
    ///
    /// # SAFETY
    ///
    /// `ptr` must be valid for reads of 64 bytes.
    #[inline(always)]
    pub unsafe fn load_unaligned(ptr: *const u8, cpu: Avx512) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Avx512` type guarantees CPU supports AVX-512.
                // Caller guarantees `ptr` is valid for reads of 64 bytes.
                Self::new(unsafe { _mm512_loadu_si512(ptr.cast()) }, cpu)
            }
            _ => unused!(ptr, cpu),
        }
    }

    /// Write this [`Vec512`] to 64 bytes, with no alignment requirement.
    #[inline(always)]
    pub fn write_unaligned(self, dst: &mut [u8; 64]) {
        // SAFETY: `dst` is valid for writes of 64 bytes
        unsafe { self.store_unaligned(dst.as_mut_ptr()) };
    }

    /// Store this [`Vec512`] to 64 bytes at `ptr`, with no alignment requirement.
    ///
    /// # SAFETY
    ///
    /// `ptr` must be valid for writes of 64 bytes.
    #[inline(always)]
    pub unsafe fn store_unaligned(self, ptr: *mut u8) {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512.
                // Caller guarantees `ptr` is valid for writes of 64 bytes.
                unsafe { _mm512_storeu_si512(ptr.cast(), self.inner) };
            }
            _ => {
                unused!(self, ptr);
            }
        }
    }
}

/// Byte arithmetic.
impl Vec512 {
    /// Subtract either another [`Vec512`] or a `u8` from each byte, wrapping on overflow.
    #[inline(always)]
    pub fn sub_u8(self, other: impl Operand512) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                let other = other.into_vec512(self.cpu);
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512, including BW
                Self::new(unsafe { _mm512_sub_epi8(self.inner, other.inner) }, self.cpu)
            }
            _ => unused!(self, other),
        }
    }
}

/// Methods which treat the vector as 16 `u32`s.
impl Vec512 {
    /// Create a [`Vec512`] by repeating `n` 16 times.
    #[inline(always)]
    pub fn splat_u32(n: u32, cpu: Avx512) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Avx512` type guarantees CPU supports AVX-512
                Self::new(unsafe { _mm512_set1_epi32(n.cast_signed()) }, cpu)
            }
            _ => unused!(n, cpu),
        }
    }

    /// Add each `u32` of this [`Vec512`] to the same `u32` of `other`, wrapping on overflow.
    #[inline(always)]
    pub fn add_u32(self, other: Self) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512
                Self::new(unsafe { _mm512_add_epi32(self.inner, other.inner) }, self.cpu)
            }
            _ => unused!(self, other),
        }
    }

    /// Pick 16 `u32`s from this [`Vec512`] and `other`, as one 32-entry table.
    ///
    /// `u32` N of the result is `table[indices[N] & 31]`, where `u32`s 0-15 of the table are
    /// `self`, and 16-31 are `other`. Values can move between any lanes.
    #[inline(always)]
    pub fn permute2_u32(self, indices: Self, other: Self) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512
                let v = unsafe { _mm512_permutex2var_epi32(self.inner, indices.inner, other.inner) };
                Self::new(v, self.cpu)
            }
            _ => unused!(self, indices, other),
        }
    }

    /// Move the `u64`s of this [`Vec512`] whose bit in `mask` is set to the start of the result,
    /// in order. The rest of the result is zero.
    ///
    /// The register form of `vpcompressq`. See [`compress_u8`].
    ///
    /// [`compress_u8`]: Self::compress_u8
    #[inline(always)]
    pub fn compress_u64(self, mask: u8) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512
                Self::new(unsafe { _mm512_maskz_compress_epi64(mask, self.inner) }, self.cpu)
            }
            _ => unused!(self, mask),
        }
    }

    /// Zero-extend 16 bytes of this [`Vec512`] to 16 `u32`s: bytes `16 * Q` to `16 * Q + 15`.
    #[inline(always)]
    pub fn widen_u8_to_u32<const Q: i32>(self) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512.
                // `_mm512_extracti32x4_epi32` checks at compile time that `Q` is 0 to 3.
                let v = unsafe {
                    _mm512_cvtepu8_epi32(_mm512_extracti32x4_epi32::<Q>(self.inner))
                };
                Self::new(v, self.cpu)
            }
            _ => unused!(self),
        }
    }
}

/// Lookup and blend.
impl Vec512 {
    /// Look up each byte of this [`Vec512`] in a 128-entry table: bytes 0-63 are `lo`,
    /// and bytes 64-127 are `hi`.
    ///
    /// For each byte `i`, `result[i]` is `table[self[i] & 0x7F]`.
    /// The top bit of each byte of `self` is ignored, so a byte `>= 0x80` looks up
    /// the same entry as `byte & 0x7F`.
    ///
    /// One instruction (`vpermi2b`, AVX-512 VBMI), where AVX2 needs a lookup for each nibble.
    #[inline(always)]
    pub fn lookup128(self, lo: Self, hi: Self) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512, including VBMI
                Self::new(unsafe { _mm512_permutex2var_epi8(lo.inner, self.inner, hi.inner) }, self.cpu)
            }
            _ => unused!(self, lo, hi),
        }
    }

    /// Move the bytes of this [`Vec512`] whose bit in `mask` is set to the start of the result,
    /// in order. The rest of the result is zero.
    ///
    /// So byte N of the result is the byte at the position of the Nth set bit of `mask`
    /// (counting from 0), for N below `mask.count_ones()`.
    ///
    /// One instruction (`vpcompressb`, AVX-512 VBMI2). The register form,
    /// which is fast on every CPU with it. Storing straight to memory (`vpcompressb` with
    /// a memory operand) is much slower on AMD Zen 4.
    #[inline(always)]
    pub fn compress_u8(self, mask: u64) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512, including VBMI2
                Self::new(unsafe { _mm512_maskz_compress_epi8(mask, self.inner) }, self.cpu)
            }
            _ => unused!(self, mask),
        }
    }

    /// Combine the bytes of this [`Vec512`] and either another [`Vec512`] or a `u8`.
    ///
    /// Byte N of the result comes from `other` if bit N of `mask` is set, otherwise from `self`.
    #[inline(always)]
    pub fn blend(self, other: impl Operand512, mask: u64) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                let other = other.into_vec512(self.cpu);
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512, including BW
                Self::new(unsafe { _mm512_mask_blend_epi8(mask, self.inner, other.inner) }, self.cpu)
            }
            _ => unused!(self, other, mask),
        }
    }
}

/// Methods which produce a mask, with bit N for byte N.
impl Vec512 {
    /// Gather the top bit of each byte of this [`Vec512`] into a 64-bit mask.
    ///
    /// Bit N of the result is the top bit of byte N.
    #[inline(always)]
    pub fn top_bits(self) -> u64 {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512, including BW
                unsafe { _mm512_movepi8_mask(self.inner) }
            }
            _ => unused!(self),
        }
    }

    /// Compare each byte of this [`Vec512`] to either another [`Vec512`] or a `u8`.
    ///
    /// Bit N of the result is set if byte N is equal.
    #[inline(always)]
    pub fn eq_u8(self, other: impl Operand512) -> u64 {
        cfg_select! {
            target_arch = "x86_64" => {
                let other = other.into_vec512(self.cpu);
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512, including BW
                unsafe { _mm512_cmpeq_epi8_mask(self.inner, other.inner) }
            }
            _ => unused!(self, other),
        }
    }

    /// Compare each byte of this [`Vec512`] to either another [`Vec512`] or a `u8`,
    /// as unsigned integers.
    ///
    /// Bit N of the result is set if byte N is less than or equal.
    #[inline(always)]
    pub fn le_u8(self, other: impl Operand512) -> u64 {
        cfg_select! {
            target_arch = "x86_64" => {
                let other = other.into_vec512(self.cpu);
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512, including BW
                unsafe { _mm512_cmple_epu8_mask(self.inner, other.inner) }
            }
            _ => unused!(self, other),
        }
    }

    /// Test each byte of this [`Vec512`] against `bits`.
    ///
    /// Bit N of the result is set if byte N has any of `bits` set.
    #[inline(always)]
    pub fn test_u8(self, bits: impl Operand512) -> u64 {
        cfg_select! {
            target_arch = "x86_64" => {
                let bits = bits.into_vec512(self.cpu);
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512, including BW
                unsafe { _mm512_test_epi8_mask(self.inner, bits.inner) }
            }
            _ => unused!(self, bits),
        }
    }
}
