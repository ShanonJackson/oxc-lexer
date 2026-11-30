//! Tests for [`Vec512`].
//!
//! Each test only runs if the CPU supports AVX-512. Otherwise it passes without checking anything.
//! Each checks the vector operation against the scalar equivalent, for every byte value.

use std::array;

use crate::{
    cpu::Avx512,
    simd::{Vec512, VecData512},
    test_cpus,
};

/// 64 bytes which differ from each other, and cover the whole range 0-255 over 4 calls
/// (`seed` 0 to 3), so each test sees every byte value, in every lane position.
fn bytes(seed: u8) -> [u8; 64] {
    array::from_fn(|i| {
        u8::try_from(i).unwrap().wrapping_mul(4).wrapping_add(seed).wrapping_mul(0x5B)
    })
}

/// Get the bytes of a [`Vec512`].
fn to_bytes(v: Vec512) -> [u8; 64] {
    let mut out = [0; 64];
    v.write_unaligned(&mut out);
    out
}

/// Get a mask with bit N set if `f` is true for byte N.
fn mask_of(bytes: &[u8; 64], f: impl Fn(u8) -> bool) -> u64 {
    bytes.iter().enumerate().fold(0, |mask, (i, &byte)| mask | (u64::from(f(byte)) << i))
}

#[test_cpus]
fn create(cpu: Avx512) {
    assert_eq!(to_bytes(Vec512::zero(cpu)), [0; 64]);
    assert_eq!(to_bytes(Vec512::splat(0xA5, cpu)), [0xA5; 64]);
}

#[test_cpus]
fn read_write(cpu: Avx512) {
    for seed in 0..4 {
        let bytes = bytes(seed);
        assert_eq!(to_bytes(Vec512::read_unaligned(&bytes, cpu)), bytes);
        assert_eq!(to_bytes(Vec512::read(&VecData512::from_bytes(bytes), cpu)), bytes);
        assert_eq!(to_bytes(VecData512::from_bytes(bytes).read(cpu)), bytes);

        // Unaligned, at every offset in a cache line
        let mut buf = [0u8; 128];
        for offset in 0..64 {
            buf[offset..offset + 64].copy_from_slice(&bytes);
            // SAFETY: `buf` has 64 bytes at `offset`
            let v = unsafe { Vec512::load_unaligned(buf.as_ptr().add(offset), cpu) };
            assert_eq!(to_bytes(v), bytes);

            let mut out = [0u8; 128];
            // SAFETY: `out` has 64 bytes at `offset`
            unsafe { v.store_unaligned(out.as_mut_ptr().add(offset)) };
            assert_eq!(out[offset..offset + 64], bytes);
            assert!(out[..offset].iter().chain(&out[offset + 64..]).all(|&b| b == 0));
        }
    }
}

#[test_cpus]
fn lookup128(cpu: Avx512) {
    let table: [u8; 128] = array::from_fn(|i| u8::try_from(i).unwrap().wrapping_mul(37) ^ 0x5A);
    let (lo, hi) = table.split_at(64);
    let lo = Vec512::read_unaligned(lo.try_into().unwrap(), cpu);
    let hi = Vec512::read_unaligned(hi.try_into().unwrap(), cpu);
    for seed in 0..4 {
        let bytes = bytes(seed);
        let looked_up = to_bytes(Vec512::read_unaligned(&bytes, cpu).lookup128(lo, hi));
        // The top bit of the index is ignored
        assert_eq!(looked_up, bytes.map(|b| table[(b & 0x7F) as usize]));
    }
}

#[test_cpus]
fn blend(cpu: Avx512) {
    let a = bytes(0);
    let b = bytes(1);
    for mask in [0, u64::MAX, 0x8000_0000_0000_0001, 0x5555_5555_5555_5555, 0x0123_4567_89AB_CDEF] {
        let expected: [u8; 64] = array::from_fn(|i| if (mask >> i) & 1 == 1 { b[i] } else { a[i] });
        let va = Vec512::read_unaligned(&a, cpu);
        assert_eq!(to_bytes(va.blend(Vec512::read_unaligned(&b, cpu), mask)), expected);

        let expected: [u8; 64] = array::from_fn(|i| if (mask >> i) & 1 == 1 { 0x7E } else { a[i] });
        assert_eq!(to_bytes(va.blend(0x7E, mask)), expected);
    }
}

#[test_cpus]
fn top_bits(cpu: Avx512) {
    for seed in 0..4 {
        let bytes = bytes(seed);
        let v = Vec512::read_unaligned(&bytes, cpu);
        assert_eq!(v.top_bits(), mask_of(&bytes, |b| b >= 0x80));
    }
    assert_eq!(Vec512::splat(0x80, cpu).top_bits(), u64::MAX);
    assert_eq!(Vec512::splat(0x7F, cpu).top_bits(), 0);
}

#[test_cpus]
fn test_u8(cpu: Avx512) {
    for seed in 0..4 {
        let bytes = bytes(seed);
        let v = Vec512::read_unaligned(&bytes, cpu);
        for bits in [0x01, 0x80, 0x0F, 0xE0, 0xFF, 0x00] {
            assert_eq!(v.test_u8(bits), mask_of(&bytes, |b| b & bits != 0));
        }
        let other = bytes.map(|b| b.rotate_left(3));
        let expected: u64 = (0..64).map(|i| u64::from(bytes[i] & other[i] != 0) << i).sum();
        assert_eq!(v.test_u8(Vec512::read_unaligned(&other, cpu)), expected);
    }
}

/// Get the `u32`s of a [`Vec512`].
fn to_u32s(v: Vec512) -> [u32; 16] {
    let bytes = to_bytes(v);
    array::from_fn(|i| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap()))
}

#[test_cpus]
fn u32s(cpu: Avx512) {
    assert_eq!(to_u32s(Vec512::splat_u32(0x8765_4321, cpu)), [0x8765_4321; 16]);

    let a = Vec512::read_unaligned(&bytes(0), cpu);
    let b = Vec512::read_unaligned(&bytes(1), cpu);
    let expected: [u32; 16] = array::from_fn(|i| to_u32s(a)[i].wrapping_add(to_u32s(b)[i]));
    assert_eq!(to_u32s(a.add_u32(b)), expected);
}

#[test_cpus]
fn widen_u8_to_u32(cpu: Avx512) {
    let bytes = bytes(2);
    let v = Vec512::read_unaligned(&bytes, cpu);
    let quarter = |q: usize| -> [u32; 16] { array::from_fn(|i| u32::from(bytes[q * 16 + i])) };
    assert_eq!(to_u32s(v.widen_u8_to_u32::<0>()), quarter(0));
    assert_eq!(to_u32s(v.widen_u8_to_u32::<1>()), quarter(1));
    assert_eq!(to_u32s(v.widen_u8_to_u32::<2>()), quarter(2));
    assert_eq!(to_u32s(v.widen_u8_to_u32::<3>()), quarter(3));
}

#[test_cpus]
fn compress_u8(cpu: Avx512) {
    let bytes = bytes(3);
    let v = Vec512::read_unaligned(&bytes, cpu);
    let mut mask = 0x9E37_79B9_7F4A_7C15u64;
    for _ in 0..200 {
        let mut expected = [0u8; 64];
        let kept = (0..64).filter(|i| (mask >> i) & 1 == 1).map(|i| bytes[i]);
        for (slot, byte) in expected.iter_mut().zip(kept) {
            *slot = byte;
        }
        assert_eq!(to_bytes(v.compress_u8(mask)), expected, "mask {mask:#x}");
        // Next mask: xorshift, with some all-set and all-clear masks too
        mask ^= mask << 13;
        mask ^= mask >> 7;
        mask ^= mask << 17;
    }
    assert_eq!(to_bytes(v.compress_u8(u64::MAX)), bytes);
    assert_eq!(to_bytes(v.compress_u8(0)), [0; 64]);
}

#[test_cpus]
fn sub_u8(cpu: Avx512) {
    let a = bytes(0);
    let b = bytes(1);
    let va = Vec512::read_unaligned(&a, cpu);
    let expected: [u8; 64] = array::from_fn(|i| a[i].wrapping_sub(b[i]));
    assert_eq!(to_bytes(va.sub_u8(Vec512::read_unaligned(&b, cpu))), expected);
    assert_eq!(to_bytes(va.sub_u8(0x81)), a.map(|x| x.wrapping_sub(0x81)));
}

#[test_cpus]
fn compare(cpu: Avx512) {
    for seed in 0..4 {
        let bytes = bytes(seed);
        let v = Vec512::read_unaligned(&bytes, cpu);
        for n in [0x00, 0x01, 0x7F, 0x80, 0xFE, 0xFF, bytes[5]] {
            assert_eq!(v.eq_u8(n), mask_of(&bytes, |b| b == n));
            assert_eq!(v.le_u8(n), mask_of(&bytes, |b| b <= n));
        }
        let other = bytes.map(|b| b.rotate_left(1));
        let vo = Vec512::read_unaligned(&other, cpu);
        let expected: u64 = (0..64).map(|i| u64::from(bytes[i] <= other[i]) << i).sum();
        assert_eq!(v.le_u8(vo), expected);
        assert_eq!(v.eq_u8(v), u64::MAX);
    }
}

#[test_cpus]
fn permute2_u32(cpu: Avx512) {
    let a = Vec512::read_unaligned(&bytes(0), cpu);
    let b = Vec512::read_unaligned(&bytes(1), cpu);
    let table: Vec<u32> = to_u32s(a).into_iter().chain(to_u32s(b)).collect();
    let index_sets: [[u32; 16]; 3] = [
        array::from_fn(|i| u32::try_from(i).unwrap() * 2),
        array::from_fn(|i| 31 - u32::try_from(i).unwrap()),
        array::from_fn(|i| (u32::try_from(i).unwrap() * 7) | 0xFFFF_FF00),
    ];
    for indices in index_sets {
        let iv = Vec512::read_unaligned(
            indices.map(u32::to_le_bytes).as_flattened().try_into().unwrap(),
            cpu,
        );
        let expected: [u32; 16] = array::from_fn(|i| table[(indices[i] & 31) as usize]);
        assert_eq!(to_u32s(a.permute2_u32(iv, b)), expected);
    }
}

#[test_cpus]
fn compress_u64(cpu: Avx512) {
    let v = Vec512::read_unaligned(&bytes(2), cpu);
    let bytes = to_bytes(v);
    let u64s: [u64; 8] =
        array::from_fn(|i| u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap()));
    for mask in 0..=255u8 {
        let mut expected = [0u64; 8];
        let kept = (0..8).filter(|i| (mask >> i) & 1 == 1).map(|i| u64s[i]);
        for (slot, value) in expected.iter_mut().zip(kept) {
            *slot = value;
        }
        let got = to_bytes(v.compress_u64(mask));
        let got: [u64; 8] =
            array::from_fn(|i| u64::from_le_bytes(got[i * 8..i * 8 + 8].try_into().unwrap()));
        assert_eq!(got, expected, "mask {mask:#x}");
    }
}
