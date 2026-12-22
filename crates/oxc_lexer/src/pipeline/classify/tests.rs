use std::{cell::Cell, iter};

use oxc_simd::{DynCpu, test_cpus};

use crate::{
    PAD,
    options::LexOptions,
    pipeline::{bitmap::Bitmaps, kinds::Kinds, source::Source},
};

use super::{Planes, classify, generic::classify_generic};

#[test_cpus]
fn classify_matches_generic(cpu: DynCpu) {
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    // Memory with what the case before left there
    let (mut bitmaps, mut kinds) = (vec![], vec![]);
    for case in 0..2000u32 {
        let n = (xorshift(&mut s) % 300) as usize;
        // Every byte value, so control chars and non-ASCII bytes are covered as well as ASCII
        let mut src: Vec<u8> = iter::repeat_with(|| xorshift(&mut s) as u8).take(n).collect();
        if case.is_multiple_of(2) {
            for b in &mut src {
                *b &= 0x7F;
            }
        }
        src.resize(n + PAD, 0);
        let source = Source::new(&src, n);
        let count = source.block_count();
        for (ts, jsx) in [(false, false), (false, true), (true, false), (true, true)] {
            let options = LexOptions { ts, jsx, ..LexOptions::default() };
            let simd = output(classify(source, &options, &mut bitmaps, &mut kinds, cpu));

            let (mut bitmaps, mut kinds) = (vec![], vec![]);
            let mut planes = Planes::new(count, &mut bitmaps, &mut kinds);
            let blocks = &source.padded().as_chunks::<64>().0[..count];
            classify_generic(&options, blocks, &mut planes);
            // SAFETY: classify_generic filled in the blocks of the source.
            let generic = output(unsafe { planes.share(n) });
            assert_eq!(simd, generic, "case {case}, ts {ts}, jsx {jsx}");
        }
    }
}

/// All blocks of the bitmaps, and all kinds.
fn output((bitmaps, kinds): (Bitmaps, Kinds)) -> ([Vec<u64>; 8], Vec<u8>) {
    let Bitmaps { token_start, word, keyword_initial, op_char, digit, dot, misc, opener } = bitmaps;
    let blocks = [token_start, word, keyword_initial, op_char, digit, dot, misc, opener]
        .map(|bitmap| bitmap.blocks(0, bitmap.len()).iter().map(Cell::get).collect());
    (blocks, (0..kinds.len()).map(|i| kinds.get(i)).collect())
}

fn xorshift(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}
