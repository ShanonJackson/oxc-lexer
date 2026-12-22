use oxc_simd::{Cpu, DynCpu, cpu_multiversion};

use crate::options::LexOptions;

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

/// The bitmaps and kinds classify fills in, before the later stages share them.
pub(super) struct Planes<'a> {
    pub token_start: &'a mut [u64],
    pub word: &'a mut [u64],
    pub keyword_initial: &'a mut [u64],
    pub op_char: &'a mut [u64],
    pub digit: &'a mut [u64],
    pub dot: &'a mut [u64],
    pub misc: &'a mut [u64],
    pub opener: &'a mut [u64],
    pub kinds: &'a mut [[u8; 64]],
}

impl<'a> Planes<'a> {
    /// The planes for a source of block_count blocks, in memory which grows when it's too small.
    pub fn new(block_count: usize, bitmaps: &'a mut Vec<u64>, kinds: &'a mut Vec<u8>) -> Self {
        let blocks = block_count + SPARE_BLOCKS;
        // The bitmaps are an odd multiple of 512 bytes apart. So the same block of all 8 is in
        // different sets of an L1 cache with ways of 4096 bytes. It often has only 8 ways, so they
        // could evict each other if they shared one, as they do when each starts at a page.
        let stride = (blocks.div_ceil(64) | 1) * 64;
        if bitmaps.len() < stride * 8 {
            bitmaps.resize(stride * 8, 0);
        }
        if kinds.len() < blocks * 64 {
            kinds.resize(blocks * 64, 0);
        }
        let mut bitmaps = bitmaps.chunks_exact_mut(stride);
        let mut next = || bitmaps.next().unwrap();
        Self {
            token_start: next(),
            word: next(),
            keyword_initial: next(),
            op_char: next(),
            digit: next(),
            dot: next(),
            misc: next(),
            opener: next(),
            kinds: kinds.as_chunks_mut().0,
        }
    }

    /// Let the later stages share what classify filled in.
    pub fn share(self) -> (Bitmaps<'a>, Kinds<'a>) {
        let bitmaps = Bitmaps {
            token_start: Bitmap::new(self.token_start),
            word: Bitmap::new(self.word),
            keyword_initial: Bitmap::new(self.keyword_initial),
            op_char: Bitmap::new(self.op_char),
            digit: Bitmap::new(self.digit),
            dot: Bitmap::new(self.dot),
            misc: Bitmap::new(self.misc),
            opener: Bitmap::new(self.opener),
        };
        // SAFETY: zeroed is Eof, and classify and the stages write only declared kinds.
        (bitmaps, unsafe { Kinds::new(self.kinds.as_flattened_mut()) })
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

    #[inline(always)]
    fn clear_block(&mut self, block_idx: usize) {
        let all = [
            &mut *self.token_start,
            &mut *self.word,
            &mut *self.keyword_initial,
            &mut *self.op_char,
            &mut *self.digit,
            &mut *self.dot,
            &mut *self.misc,
            &mut *self.opener,
        ];
        for plane in all {
            plane[block_idx] = 0;
        }
    }
}

/// Clear the bits at and past n in the last block, which a kernel fills from the padding.
#[inline(always)]
fn mask_tail(planes: [&mut [u64]; 8], n: usize) {
    let rem = n & 63;
    if rem != 0 {
        let keep = (1u64 << rem) - 1;
        for plane in planes {
            plane[n >> 6] &= keep;
        }
    }
}

#[cpu_multiversion]
#[inline(always)]
pub(super) fn classify(src: Source, options: &LexOptions, planes: &mut Planes, cpu: impl Cpu) {
    planes.clear_block(src.block_count());
    let (blocks, _) = src.padded().as_chunks::<64>();
    match DynCpu::from(cpu) {
        DynCpu::Avx2(cpu) => classify_avx2(options, blocks, src.len(), planes, cpu),
        DynCpu::Neon(cpu) => classify_neon(options, blocks, src.len(), planes, cpu),
        DynCpu::Simd128(cpu) => classify_simd128(options, blocks, src.len(), planes, cpu),
        DynCpu::Generic(_) => classify_generic(options, blocks, src.len(), planes),
    }
}
