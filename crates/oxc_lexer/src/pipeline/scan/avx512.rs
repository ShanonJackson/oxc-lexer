use oxc_simd::{Avx512, Vec512, cpu_version};

use crate::pipeline::{bytes::is_ls_ps_tail, source::Source};

use super::common::first_license_at;

/// Bits below `k`, of a 64-byte window.
#[inline(always)]
fn window_bits(k: usize) -> u64 {
    if k >= 64 { u64::MAX } else { (1u64 << k) - 1 }
}

/// [`first_license_at`] for a 64-byte window's `@` mask.
#[cpu_version(Avx512)]
#[inline(always)]
fn license_in(src: Source, i: usize, at: u64, cpu: Avx512) -> Option<u32> {
    let cpu = cpu.avx2();
    first_license_at(src, i, at as u32, cpu)
        .or_else(|| first_license_at(src, i + 32, (at >> 32) as u32, cpu))
}

#[cpu_version(Avx512)]
pub fn scan_block_comment_avx512(
    src: Source,
    mut i: usize,
    cpu: Avx512,
) -> (usize, bool, Option<u32>) {
    let n = src.len();
    let mut saw_nl = false;
    let mut license_at = None;
    while i < n {
        let v = Vec512::read_unaligned(src.window(i), cpu);
        let vn = Vec512::read_unaligned(src.window(i + 1), cpu);
        let term = v.eq_u8(b'*') & vn.eq_u8(b'/');
        let nl = if saw_nl { 0 } else { v.eq_u8(b'\n') | v.eq_u8(b'\r') };
        let at = if license_at.is_none() { v.eq_u8(b'@') } else { 0 };
        if term != 0 {
            let j = term.trailing_zeros() as usize;
            // A star at or past n is in the padding, so no comment ends in this window.
            if i + j < n {
                let body = window_bits(j);
                saw_nl |= (nl & body) != 0;
                if license_at.is_none() && at & body != 0 {
                    license_at = license_in(src, i, at & body, cpu);
                }
                return (i + j + 1, saw_nl, license_at);
            }
        }
        saw_nl |= (nl & window_bits(n - i)) != 0;
        if license_at.is_none() && at != 0 {
            license_at = license_in(src, i, at & window_bits(n - i), cpu);
        }
        i += 64;
    }
    (n, saw_nl, license_at)
}

#[cpu_version(Avx512)]
pub fn scan_line_comment_avx512(src: Source, mut i: usize, cpu: Avx512) -> (usize, Option<u32>) {
    let n = src.len();
    let mut license_at = None;
    while i < n {
        let v = Vec512::read_unaligned(src.window(i), cpu);
        let mut term = v.eq_u8(b'\n') | v.eq_u8(b'\r') | v.eq_u8(0xE2);
        let at = v.eq_u8(b'@');
        while term != 0 {
            let t = term.trailing_zeros() as usize;
            // A terminator at or past n is in the padding, so the comment runs to n.
            if i + t >= n {
                break;
            }
            if src[i + t] == 0xE2 && !is_ls_ps_tail(src[i + t + 1], src[i + t + 2], cpu) {
                term &= term - 1;
                continue;
            }
            if license_at.is_none() && at & window_bits(t) != 0 {
                license_at = license_in(src, i, at & window_bits(t), cpu);
            }
            return (i + t, license_at);
        }
        if license_at.is_none() && at != 0 {
            license_at = license_in(src, i, at & window_bits(n - i), cpu);
        }
        i += 64;
    }
    (n, license_at)
}
