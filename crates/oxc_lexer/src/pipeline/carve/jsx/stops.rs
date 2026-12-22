use std::hint::select_unpredictable;

use oxc_simd::{Cpu, cpu_multiversion};

use crate::pipeline::{
    bitmap::Bitmaps,
    find::{ByteSet, find_set, hits64},
    source::Source,
};

use super::super::openers::Openers;

/// What ends a run of JSX text.
const TEXT_BYTES: ByteSet<4> = ByteSet::new([b'<', b'>', b'{', b'}']);

/// How many blocks [`Stops`] works out the stops of at a time. The memory for them is cleared for
/// each source, and a short one, like most JSX components, has no use for that of more blocks.
const CHUNK: usize = 16;

/// JavaScript in a container or a substitution, which stops at openers and braces.
pub(super) const BRACED: usize = 0;

/// A tag, which stops at openers, braces and angle brackets. [`tag_stop_at`] has to skip the ones
/// that mean nothing in a tag.
pub(super) const TAG: usize = 1;

/// Text, which stops at braces and angle brackets.
pub(super) const TEXT: usize = 2;

/// The bytes that mean something in a tag.
const TAG_BYTES: ByteSet<6> = ByteSet::new([b'"', b'\'', b'/', b'<', b'>', b'{']);

/// The first stop of a tag at or after s, which is a stop of [`TAG`] or past the source.
///
/// Only a malformed tag has a backtick or a closing brace that isn't part of an attribute.
#[cpu_multiversion]
#[inline(always)]
pub(super) fn tag_stop_at(src: Source, s: usize, cpu: impl Cpu) -> usize {
    if s < src.len() && matches!(src[s], b'`' | b'}') {
        return find_tag_stop(src, s, cpu);
    }
    s
}

#[cpu_multiversion]
#[cold]
#[inline(never)]
fn find_tag_stop(src: Source, s: usize, cpu: impl Cpu) -> usize {
    find_set(src, s, &TAG_BYTES, [], cpu)
}

/// Finds the next byte each mode of the JSX carve stops at.
///
/// Outside of braces, JavaScript has long runs without a stop, for which there is [`Openers`].
/// Elsewhere the next stop is nearly always in the block of the cursor or in the one after it.
pub(super) struct Stops<'a> {
    src: Source<'a>,
    bitmaps: Bitmaps<'a>,
    openers: Openers<'a>,
    /// For each mode, a bit per stop in the blocks of the current chunk and the first of the next.
    stops: [[u64; CHUNK + 1]; 3],
    /// Which run of [`CHUNK`] blocks is current.
    chunk: usize,
}

impl<'a> Stops<'a> {
    #[cpu_multiversion]
    #[inline(always)]
    pub(super) fn new(src: Source<'a>, bitmaps: &Bitmaps<'a>, cpu: impl Cpu) -> Self {
        Self {
            src,
            bitmaps: *bitmaps,
            openers: Openers::new(bitmaps.opener, cpu),
            stops: [[0; CHUNK + 1]; 3],
            chunk: usize::MAX,
        }
    }

    /// First opener at or after i, or a position past the source if there is none.
    #[cpu_multiversion]
    #[inline(always)]
    pub(super) fn opener(&mut self, i: usize, cpu: impl Cpu) -> usize {
        self.openers.next(i, cpu)
    }

    /// First stop of MODE at or after i, or a position past the source if there is none.
    #[cpu_multiversion]
    #[inline(always)]
    pub(super) fn next<const MODE: usize>(&mut self, i: usize, cpu: impl Cpu) -> usize {
        let block = i / 64;
        if block / CHUNK != self.chunk {
            self.fill(block / CHUNK, cpu);
        }
        let stops = &self.stops[MODE];
        let here = stops[block % CHUNK] & (!0u64 << (i % 64));
        let there = stops[block % CHUNK + 1];
        if (here | there) == 0 {
            return self.later::<MODE>(block + 2, cpu);
        }
        // Which of the two blocks it is in is hard to predict.
        let found_block = block + usize::from(here == 0);
        let bits = select_unpredictable(here != 0, here, there);
        found_block * 64 + bits.trailing_zeros() as usize
    }

    /// First stop of MODE in this block or a later one.
    #[cpu_multiversion]
    #[inline(never)]
    fn later<const MODE: usize>(&mut self, mut block: usize, cpu: impl Cpu) -> usize {
        while block < self.src.block_count() {
            if block / CHUNK != self.chunk {
                self.fill(block / CHUNK, cpu);
            }
            let bits = self.stops[MODE][block % CHUNK];
            if bits != 0 {
                return block * 64 + bits.trailing_zeros() as usize;
            }
            block += 1;
        }
        usize::MAX
    }

    /// Work out the stops of a chunk. As carving clears bits of `op_char` only behind the cursor,
    /// the ones ahead of it are as `classify` left them.
    #[cpu_multiversion]
    #[inline(never)]
    fn fill(&mut self, chunk: usize, cpu: impl Cpu) {
        self.chunk = chunk;
        let first = chunk * CHUNK;
        let count = self.src.block_count().saturating_sub(first).min(CHUNK + 1);
        for stops in &mut self.stops {
            stops[count..].fill(0);
        }
        if count == 0 {
            return;
        }
        let (blocks, _) = self.src.padded().as_chunks::<64>();
        let blocks = &blocks[first..first + count];
        let opener = self.bitmaps.opener.blocks(first, count);
        let op_char = self.bitmaps.op_char.blocks(first, count);
        let [braced, tag, text] = &mut self.stops;
        let (braced, tag, text) = (&mut braced[..count], &mut tag[..count], &mut text[..count]);
        for i in 0..count {
            let brackets = hits64(&blocks[i], &TEXT_BYTES, [], cpu);
            // Of these, only the angle brackets are operator characters.
            braced[i] = opener[i].get() | (brackets & !op_char[i].get());
            tag[i] = opener[i].get() | brackets;
            text[i] = brackets;
        }
    }
}
