//! [`Vec512`], a 512-bit SIMD vector, which only the [`Avx512`] CPU feature set has.

// Inlined so the intrinsics get the AVX-512 target features of the functions calling them
#![expect(clippy::inline_always)]

use std::ops::BitAnd;

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

use crate::cpu::Avx512;

use super::VecData512;

#[cfg_attr(target_arch = "x86_64", expect(unused_imports))]
use super::macros::unused;

#[cfg(test)]
mod tests;

/// The platform's SIMD type, which [`Vec512`] wraps.
type Vec512Inner = cfg_select! {
    target_arch = "x86_64" => __m512i,
    _ => VecData512,
};

/// 512-bit SIMD vector.
#[cfg_attr(not(target_arch = "x86_64"), expect(dead_code))]
#[derive(Clone, Copy)]
#[must_use]
pub struct Vec512 {
    inner: Vec512Inner,
    cpu: Avx512,
}

/// Right-hand side of a [`Vec512`] operation.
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
                // SAFETY: `Avx512` guarantees AVX-512, and `VecData512` is 64 bytes aligned on 64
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
                // SAFETY: `Avx512` guarantees AVX-512, and the caller that `ptr` is valid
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
                // SAFETY: `Vec512` guarantees AVX-512, and the caller that `ptr` is valid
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

impl<T: Operand512> BitAnd<T> for Vec512 {
    type Output = Self;

    #[inline(always)]
    fn bitand(self, other: T) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                let other = other.into_vec512(self.cpu);
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512
                Self::new(unsafe { _mm512_and_si512(self.inner, other.inner) }, self.cpu)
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

    /// Pick each `u32` from the 32-entry table `self` then `other` by `indices & 31` (`vpermt2d`).
    #[inline(always)]
    pub fn permute2_u32(self, indices: Self, other: Self) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                let (a, b) = (self.inner, other.inner);
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512
                let v = unsafe { _mm512_permutex2var_epi32(a, indices.inner, b) };
                Self::new(v, self.cpu)
            }
            _ => unused!(self, indices, other),
        }
    }

    /// Compress the `u64`s whose bit in `mask` is set to the front, zeroing the rest.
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
                // SAFETY: `Vec512` guarantees AVX-512, and `Q` is checked at compile time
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
    /// Look up each byte, ignoring its top bit, in the 128-entry table `lo` then `hi` (`vpermi2b`).
    #[inline(always)]
    pub fn lookup128(self, lo: Self, hi: Self) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512, including VBMI
                let v = unsafe { _mm512_permutex2var_epi8(lo.inner, self.inner, hi.inner) };
                Self::new(v, self.cpu)
            }
            _ => unused!(self, lo, hi),
        }
    }

    /// Compress the bytes whose bit in `mask` is set to the front, zeroing the rest.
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

    /// Take each byte from `other` where its bit in `mask` is set, otherwise from `self`.
    #[inline(always)]
    pub fn blend(self, other: impl Operand512, mask: u64) -> Self {
        cfg_select! {
            target_arch = "x86_64" => {
                let other = other.into_vec512(self.cpu);
                // SAFETY: `Vec512` type guarantees CPU supports AVX-512, including BW
                let v = unsafe { _mm512_mask_blend_epi8(mask, self.inner, other.inner) };
                Self::new(v, self.cpu)
            }
            _ => unused!(self, other, mask),
        }
    }
}

/// Methods which produce a mask, with bit N for byte N.
impl Vec512 {
    /// Gather the top bit of each byte of this [`Vec512`] into a 64-bit mask.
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

    /// Mask of the bytes which are equal to `other`.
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

    /// Mask of the bytes which are less than or equal to `other`, as unsigned integers.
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

    /// Mask of the bytes which have any of `bits` set.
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
