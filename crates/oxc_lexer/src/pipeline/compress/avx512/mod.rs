use std::mem::MaybeUninit;

use oxc_simd::{Avx512, Vec512, VecData512, cpu_version};
use oxc_span::Span;

use crate::token::{TRIVIA_MAX, TRIVIA_MIN, tk};

use crate::pipeline::{
    bitmap::{BIT_POSITIONS, Bitmap},
    kinds::Kinds,
    lanes::Lanes,
};

use super::{
    avx2::build_spans_avx2,
    common::{emit_value, invalid_diags},
};

/// Stage the token starts and kinds of blocks `b0..b1`, at most 64 a block; returns the count.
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
    assert!(b1 <= token_start.len().min(kinds.len() / 64));
    assert!(b0 <= b1 && b1 - b0 <= starts.len().min(stage_kinds.len()) / 64);
    let (st, kind) = (token_start.as_ptr(), kinds.as_ptr());
    let (starts, stage_kinds) = (starts.as_mut_ptr(), stage_kinds.as_mut_ptr());
    let positions = BIT_POSITIONS.read(cpu);

    let mut m = 0usize;
    for b in b0..b1 {
        // SAFETY: block b is in both handles, and m <= 64 * (b - b0) leaves it 64 stage slots.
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

/// [`Vec512::permute2_u32`] indices which interleave 2 vectors' low 8 `u32`s, then high 8.
static INTERLEAVE: [VecData512; 2] = {
    let mut halves = [[0u8; 64]; 2];
    let mut half = 0;
    while half < 2 {
        let mut i = 0;
        while i < 8 {
            let a = (half * 8 + i) as u32;
            let pair = [a.to_le_bytes(), (a + 16).to_le_bytes()];
            let mut byte = 0;
            while byte < 8 {
                halves[half][i * 8 + byte] = pair[byte / 4][byte % 4];
                byte += 1;
            }
            i += 1;
        }
        half += 1;
    }
    [VecData512::from_bytes(halves[0]), VecData512::from_bytes(halves[1])]
};

/// Write the kept staged tokens to every slot below the returned count, 64 at a time.
#[cpu_version(Avx512)]
pub(super) fn build_spans_avx512(
    stage_kind: &[u8],
    stage_pos: &[u32],
    spans: &mut [MaybeUninit<Span>],
    sig_kinds: &mut [MaybeUninit<u8>],
    cpu: Avx512,
) -> usize {
    let m = stage_kind.len();
    assert!(stage_pos.len() > m && spans.len().min(sig_kinds.len()) >= m);
    const _: () = assert!(size_of::<Span>() == size_of::<u64>());
    let (sp, out) = (spans.as_mut_ptr().cast::<u64>(), sig_kinds.as_mut_ptr().cast::<u8>());
    let (interleave_lo, interleave_hi) = (INTERLEAVE[0].read(cpu), INTERLEAVE[1].read(cpu));
    let mut w = 0usize;
    let mut j = 0usize;

    while j + 64 <= m {
        // SAFETY: j + 64 <= m keeps the reads below m + 1, and each write from w <= j below m.
        unsafe {
            let kinds = Vec512::load_unaligned(stage_kind.as_ptr().add(j), cpu);
            let trivia = kinds.sub_u8(TRIVIA_MIN).le_u8(TRIVIA_MAX - TRIVIA_MIN);
            let sig = !trivia | kinds.eq_u8(tk!(Hashbang));
            kinds.compress_u8(sig).store_unaligned(out.add(w));

            let pos = stage_pos.as_ptr().add(j);
            let mut at = w;
            for q in 0..4 {
                let starts = Vec512::load_unaligned(pos.add(16 * q).cast::<u8>(), cpu);
                let ends = Vec512::load_unaligned(pos.add(16 * q + 1).cast::<u8>(), cpu);
                for (half, interleave) in [interleave_lo, interleave_hi].into_iter().enumerate() {
                    let keep = (sig >> (16 * q + 8 * half)) as u8;
                    let spans = starts.permute2_u32(interleave, ends).compress_u64(keep);
                    spans.store_unaligned(sp.add(at).cast::<u8>());
                    at += keep.count_ones() as usize;
                }
            }
            w = at;
        }
        j += 64;
    }

    let (kinds, pos) = (&stage_kind[j..], &stage_pos[j..]);
    w + build_spans_avx2(kinds, pos, &mut spans[w..], &mut sig_kinds[w..], cpu.avx2())
}

/// Push the values of the number and escaped identifier tokens, 64 kinds at a time.
#[cpu_version(Avx512)]
pub(super) fn lanes_post_avx512(
    src: &[u8],
    kinds: &[u8],
    spans: &[Span],
    src_len: u32,
    lanes: &mut Lanes,
    cpu: Avx512,
) {
    let m = kinds.len();
    let spans = &spans[..m];
    let mut invalid = 0u64;
    let mut i = 0usize;
    while i < m {
        // The last kinds, padded with Eof, which is neither a value nor invalid.
        let mut tail = [tk!(Eof); 64];
        let window = if m - i >= 64 {
            kinds[i..].first_chunk().unwrap()
        } else {
            tail[..m - i].copy_from_slice(&kinds[i..]);
            &tail
        };
        let v = Vec512::read_unaligned(window, cpu);
        invalid |= v.eq_u8(tk!(Invalid));
        let mut hits = (v.eq_u8(tk!(Number)) | v.eq_u8(tk!(BigInt)))
            | (v.eq_u8(tk!(IdentEscaped)) | v.eq_u8(tk!(PrivateIdentEscaped)));
        while hits != 0 {
            emit_value(src, kinds, spans, i + hits.trailing_zeros() as usize, lanes, cpu);
            hits &= hits - 1;
        }
        i += 64;
    }
    if invalid != 0 {
        invalid_diags(src, kinds, spans, src_len, lanes);
    }
}
