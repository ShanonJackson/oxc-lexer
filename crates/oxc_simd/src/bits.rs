//! Scalar bit operations which need a CPU feature set.

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{_pdep_u64, _pext_u64};

use crate::{cpu::Avx512, cpu_version};

/// Gather `x`'s bits at `mask`'s set bits to the low bits (`pext`); slow on Zen 1/2, so AVX-512 only.
#[cpu_version(Avx512)]
#[expect(clippy::inline_always, reason = "one instruction")]
#[inline(always)]
pub fn pext_u64(x: u64, mask: u64, _cpu: Avx512) -> u64 {
    cfg_select! {
        // SAFETY: `Avx512`'s features include BMI2
        target_arch = "x86_64" => unsafe { _pext_u64(x, mask) },
        _ => {
            let _ = (x, mask);
            unreachable!()
        }
    }
}

/// Scatter the low bits of `x` to the set bits of `mask` (`pdep`). See [`pext_u64`].
#[cpu_version(Avx512)]
#[expect(clippy::inline_always, reason = "one instruction")]
#[inline(always)]
pub fn pdep_u64(x: u64, mask: u64, _cpu: Avx512) -> u64 {
    cfg_select! {
        // SAFETY: `Avx512`'s features include BMI2
        target_arch = "x86_64" => unsafe { _pdep_u64(x, mask) },
        _ => {
            let _ = (x, mask);
            unreachable!()
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{cpu::Avx512, test_cpus};

    use super::{pdep_u64, pext_u64};

    #[test_cpus]
    fn pext_pdep(cpu: Avx512) {
        let mut s = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..1000 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let (x, mask) = (s, s.rotate_left(17) & s.rotate_left(31));
            let bits: Vec<u64> = (0..64).filter(|i| (mask >> i) & 1 == 1).collect();
            let expected: u64 = bits.iter().enumerate().map(|(k, &i)| ((x >> i) & 1) << k).sum();
            assert_eq!(pext_u64(x, mask, cpu), expected);
            let deposited: u64 = bits.iter().enumerate().map(|(k, &i)| ((x >> k) & 1) << i).sum();
            assert_eq!(pdep_u64(x, mask, cpu), deposited);
        }
    }
}
