use std::mem::MaybeUninit;

use oxc_simd::{Cpu, DynCpu, cpu_multiversion};

use crate::{options::LexOptions, token::tk};

use crate::pipeline::{
    bitmap::{Bitmap, Bitmaps, SPARE_BLOCKS},
    kinds::Kinds,
    source::Source,
};

mod avx2;
mod generic;
mod luts;
mod neon;
mod punct;
mod simd128;

#[cfg(test)]
mod tests;

use avx2::classify_avx2;
use generic::classify_generic;
use neon::classify_neon;
use simd128::classify_simd128;

/// How many blocks of Eof the kinds have past the last one of the source. `carve` has handles which
/// reach two past it.
const SPARE_KINDS: usize = 2;

/// The bitmaps and kinds as the kernels fill them in, before the later stages share them.
struct Planes<'a> {
    token_start: &'a mut [MaybeUninit<u64>],
    word: &'a mut [MaybeUninit<u64>],
    keyword_initial: &'a mut [MaybeUninit<u64>],
    op_char: &'a mut [MaybeUninit<u64>],
    digit: &'a mut [MaybeUninit<u64>],
    dot: &'a mut [MaybeUninit<u64>],
    misc: &'a mut [MaybeUninit<u64>],
    opener: &'a mut [MaybeUninit<u64>],
    kinds: &'a mut [[MaybeUninit<u8>; 64]],
}

impl<'a> Planes<'a> {
    /// The planes for a source of block_count blocks, in memory which grows when it's too small.
    #[inline(always)]
    fn new(block_count: usize, bitmaps: &'a mut Vec<u64>, kinds: &'a mut Vec<u8>) -> Self {
        let blocks = block_count + SPARE_BLOCKS;
        // The bitmaps are an odd multiple of 512 bytes apart. So the same block of all 8 is in
        // different sets of an L1 cache with ways of 4096 bytes. It often has only 8 ways, so they
        // could evict each other if they shared one, as they do when each starts at a page.
        let stride = (blocks.div_ceil(64) | 1) * 64;
        // The memory isn't cleared, as all of it is written to before share.
        bitmaps.clear();
        bitmaps.reserve(stride * 8);
        kinds.clear();
        kinds.reserve((block_count + SPARE_KINDS) * 64);
        let mut bitmaps = bitmaps.spare_capacity_mut().chunks_exact_mut(stride);
        let mut next = || &mut bitmaps.next().unwrap()[..blocks];
        Self {
            token_start: next(),
            word: next(),
            keyword_initial: next(),
            op_char: next(),
            digit: next(),
            dot: next(),
            misc: next(),
            opener: next(),
            kinds: &mut kinds.spare_capacity_mut().as_chunks_mut().0[..block_count + SPARE_KINDS],
        }
    }

    /// The first count blocks of each plane, checked once.
    #[inline(always)]
    fn first(&mut self, count: usize) -> Planes<'_> {
        Planes {
            token_start: &mut self.token_start[..count],
            word: &mut self.word[..count],
            keyword_initial: &mut self.keyword_initial[..count],
            op_char: &mut self.op_char[..count],
            digit: &mut self.digit[..count],
            dot: &mut self.dot[..count],
            misc: &mut self.misc[..count],
            opener: &mut self.opener[..count],
            kinds: &mut self.kinds[..count],
        }
    }

    /// Fill in the spare blocks, and let the later stages share the planes of a source of n bytes.
    ///
    /// # Safety
    ///
    /// A kernel must have filled in all other blocks, with declared TokenKinds.
    #[inline(always)]
    unsafe fn share(self, n: usize) -> (Bitmaps<'a>, Kinds<'a>) {
        let bitmap = |blocks: &'a mut [MaybeUninit<u64>]| {
            *blocks.last_chunk_mut().unwrap() = [MaybeUninit::new(0); SPARE_BLOCKS];
            // SAFETY: a kernel filled in the blocks before the spare ones.
            let blocks = unsafe { blocks.assume_init_mut() };
            // The kernel classified the padding in the last block too. A zero byte starts a token.
            blocks[n / 64] &= (1 << (n % 64)) - 1;
            Bitmap::new(blocks)
        };
        let bitmaps = Bitmaps {
            token_start: bitmap(self.token_start),
            word: bitmap(self.word),
            keyword_initial: bitmap(self.keyword_initial),
            op_char: bitmap(self.op_char),
            digit: bitmap(self.digit),
            dot: bitmap(self.dot),
            misc: bitmap(self.misc),
            opener: bitmap(self.opener),
        };
        *self.kinds.last_chunk_mut().unwrap() = [[MaybeUninit::new(tk!(Eof)); 64]; SPARE_KINDS];
        // SAFETY: a kernel filled in the blocks before the spare ones, with declared kinds, and the
        // later stages only write declared ones.
        let kinds = unsafe { Kinds::new(self.kinds.as_flattened_mut().assume_init_mut()) };
        (bitmaps, kinds)
    }
}

/// Fill in the bitmaps and the kinds of the source, in memory which is reused from lex to lex.
#[cpu_multiversion]
#[inline(always)]
pub(super) fn classify<'a>(
    src: Source,
    options: &LexOptions,
    bitmaps: &'a mut Vec<u64>,
    kinds: &'a mut Vec<u8>,
    cpu: impl Cpu,
) -> (Bitmaps<'a>, Kinds<'a>) {
    // The last block may reach up to 63 bytes into the padding.
    let blocks = &src.padded().as_chunks::<64>().0[..src.block_count()];
    let mut planes = Planes::new(blocks.len(), bitmaps, kinds);
    match DynCpu::from(cpu) {
        DynCpu::Avx2(cpu) => classify_avx2(options, blocks, &mut planes, cpu),
        DynCpu::Neon(cpu) => classify_neon(options, blocks, &mut planes, cpu),
        DynCpu::Simd128(cpu) => classify_simd128(options, blocks, &mut planes, cpu),
        DynCpu::Generic(_) => classify_generic(options, blocks, &mut planes),
    }
    // SAFETY: the kernels fill in every plane for each of the blocks, which the planes were made for.
    unsafe { planes.share(src.len()) }
}
