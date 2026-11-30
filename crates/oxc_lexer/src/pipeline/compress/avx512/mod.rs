use oxc_simd::{Avx512, Vec512, VecData512, cpu_version};

use crate::pipeline::{bitmap::Bitmap, kinds::Kinds};

/// Bytes 0 to 63: each byte's position in a block.
static POSITIONS: VecData512 = {
    let mut bytes = [0u8; 64];
    let mut i = 0;
    while i < 64 {
        bytes[i] = i as u8;
        i += 1;
    }
    VecData512::from_bytes(bytes)
};

/// Stage the token starts and kinds of blocks `b0..b1`, at most 64 a block; returns the count.
///
/// Each block's kinds and positions are compressed by its token-start mask with `vpcompressb`,
/// where the AVX2 kernel looks up a shuffle for each 8 bits of the mask.
/// The positions are compressed as bytes, then widened to `u32`s, 16 at a time.
/// Most blocks have at most 32 tokens, so the last 32 are only widened if needed.
#[cpu_version(Avx512)]
#[inline(never)]
pub(super) fn compress_blocks_avx512(
    token_start: Bitmap,
    kinds: Kinds,
    b0: usize,
    b1: usize,
    starts: &mut [u32],
    stage_kinds: &mut [u8],
    cpu: Avx512,
) -> usize {
    // Blocks b0..b1 must be in both handles, with 64 stage slots for each.
    assert!(b1 <= token_start.len().min(kinds.len() / 64));
    assert!(b0 <= b1 && b1 - b0 <= starts.len().min(stage_kinds.len()) / 64);
    let (st, kind) = (token_start.as_ptr(), kinds.as_ptr());
    let (starts, stage_kinds) = (starts.as_mut_ptr(), stage_kinds.as_mut_ptr());
    let positions = POSITIONS.read(cpu);

    let mut m = 0usize;
    for b in b0..b1 {
        // SAFETY: block b is in both handles, and m <= 64 * (b - b0) leaves it 64 stage slots.
        // Each store below writes at most 64 bytes of kinds, or 64 `u32`s of positions, from m.
        unsafe {
            let mword = *st.add(b);
            if mword == 0 {
                continue;
            }
            let count = mword.count_ones() as usize;

            let block_kinds = Vec512::load_unaligned(kind.add(b * 64), cpu);
            block_kinds.compress_u8(mword).store_unaligned(stage_kinds.add(m));

            let offsets = positions.compress_u8(mword);
            let base = Vec512::splat_u32((b * 64) as u32, cpu);
            let out = starts.add(m).cast::<u8>();
            offsets.widen_u8_to_u32::<0>().add_u32(base).store_unaligned(out);
            offsets.widen_u8_to_u32::<1>().add_u32(base).store_unaligned(out.add(64));
            if count > 32 {
                offsets.widen_u8_to_u32::<2>().add_u32(base).store_unaligned(out.add(128));
                offsets.widen_u8_to_u32::<3>().add_u32(base).store_unaligned(out.add(192));
            }

            m += count;
        }
    }
    m
}
