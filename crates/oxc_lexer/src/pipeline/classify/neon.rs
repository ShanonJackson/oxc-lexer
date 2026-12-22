use oxc_simd::{Neon, Vec128, Vec256, cpu_version};

use crate::{
    options::LexOptions,
    pipeline::{
        chunk::{mm64_half, mm64_of_halves},
        find::{JSX_OPENERS, OPENERS},
    },
    token::tk,
};

use super::{
    Planes,
    luts::{
        DIGIT_MASK, DOT_MASK, KWINIT_MASK, MERGED_LUTS, VT_FF_MASK, WORD_LUTS, WORD_MASK, WS_MASK,
    },
    mask_tail,
    punct::{PUNCT_HASH_HI_NEON, PUNCT_HASH_KINDS_NEON, PUNCT_HASH_LO},
};

struct Luts {
    wb_lo: Vec128<Neon>,
    wb_hi: Vec128<Neon>,
    mrg_lo: Vec128<Neon>,
    mrg_hi: Vec128<Neon>,
    punct_lo: Vec128<Neon>,
    punct_hi: Vec128<Neon>,
    punct_kinds: Vec256<Neon>,
    openers: Vec128<Neon>,
}

/// One vector per bitmap: either the lanes of 16 bytes, each 0xFF or 0x00 as mm64_half requires,
/// or what mm64_half makes of the lanes of 32 bytes.
struct Masks {
    word: Vec128<Neon>,
    ws: Vec128<Neon>,
    digit: Vec128<Neon>,
    dot: Vec128<Neon>,
    kwinit: Vec128<Neon>,
    opch: Vec128<Neon>,
    misc: Vec128<Neon>,
    opener: Vec128<Neon>,
}

#[cpu_version(Neon)]
#[inline(never)]
pub(super) fn classify_neon(
    options: &LexOptions,
    src: &[[u8; 64]],
    n: usize,
    out: &mut Planes,
    cpu: Neon,
) {
    let mrg_lo = if options.ts { MERGED_LUTS.lo_ts } else { MERGED_LUTS.lo };
    let openers = if options.jsx { JSX_OPENERS.lut } else { OPENERS.lut };
    let l = Luts {
        wb_lo: WORD_LUTS.lo.read(cpu),
        wb_hi: WORD_LUTS.hi.read(cpu),
        mrg_lo: mrg_lo.read(cpu),
        mrg_hi: MERGED_LUTS.hi.read(cpu),
        punct_lo: PUNCT_HASH_LO.read(cpu),
        punct_hi: PUNCT_HASH_HI_NEON.read(cpu),
        punct_kinds: PUNCT_HASH_KINDS_NEON.read(cpu),
        openers: openers.read(cpu),
    };

    let mut cw: u64 = 0;
    let mut cs: u64 = 0;
    let nb_ceil = n.div_ceil(64);
    let (src, out) = (&src[..nb_ceil], out.first(nb_ceil));
    let Planes {
        token_start: st,
        word,
        keyword_initial: kwinit,
        op_char: opch,
        digit,
        dot,
        misc,
        opener,
        kinds: kind,
    } = out;
    for b in 0..nb_ceil {
        // The last block reads up to 63 bytes of PAD past n, masked out below.
        let (h, _) = src[b].as_chunks::<32>();
        let (k, _) = kind[b].as_chunks_mut::<32>();
        let h0 = half(&h[0], &mut k[0], &l, cpu);
        let h1 = half(&h[1], &mut k[1], &l, cpu);

        let wordm = mm64_of_halves(h0.word, h1.word);
        let wsm = mm64_of_halves(h0.ws, h1.ws);
        word[b] = wordm;
        digit[b] = mm64_of_halves(h0.digit, h1.digit);
        dot[b] = mm64_of_halves(h0.dot, h1.dot);
        kwinit[b] = mm64_of_halves(h0.kwinit, h1.kwinit);
        opch[b] = mm64_of_halves(h0.opch, h1.opch);
        misc[b] = mm64_of_halves(h0.misc, h1.misc);
        opener[b] = mm64_of_halves(h0.opener, h1.opener);

        let wprev = (wordm << 1) | cw;
        let sprev = (wsm << 1) | cs;
        cw = wordm >> 63;
        cs = wsm >> 63;
        // A byte starts a token unless it continues a whitespace or word run
        st[b] = !((wsm & sprev) | (wordm & wprev));
    }
    // Zero PAD bytes classify as a token start, which would mint spurious tokens past n.
    mask_tail([st, word, kwinit, opch, digit, dot, misc, opener], n);
}

/// Classify 32 bytes, and fold their lanes before those of the other half of the block need the
/// registers.
#[cpu_version(Neon)]
#[inline(always)]
fn half(src: &[u8; 32], kinds: &mut [u8; 32], l: &Luts, cpu: Neon) -> Masks {
    let (q, _) = src.as_chunks::<16>();
    let (k, _) = kinds.as_chunks_mut::<16>();
    let (c0, kind0) = chunk(Vec128::read_unaligned(&q[0], cpu), l);
    kind0.write_unaligned(&mut k[0]);
    let (c1, kind1) = chunk(Vec128::read_unaligned(&q[1], cpu), l);
    kind1.write_unaligned(&mut k[1]);
    Masks {
        word: mm64_half(c0.word, c1.word),
        ws: mm64_half(c0.ws, c1.ws),
        digit: mm64_half(c0.digit, c1.digit),
        dot: mm64_half(c0.dot, c1.dot),
        kwinit: mm64_half(c0.kwinit, c1.kwinit),
        opch: mm64_half(c0.opch, c1.opch),
        misc: mm64_half(c0.misc, c1.misc),
        opener: mm64_half(c0.opener, c1.opener),
    }
}

/// The lanes and the kinds of 16 bytes.
#[cpu_version(Neon)]
#[inline(always)]
fn chunk(v: Vec128<Neon>, l: &Luts) -> (Masks, Vec128<Neon>) {
    // Mask keeps the index in TBL range; hi has no 8-15 entry, so bytes >= 0x80 give zero.
    let lo = v & 0x0f;
    let hn = v.shr_u8::<4>();
    let tb = l.wb_lo.shuffle_u8s(lo) & l.wb_hi.shuffle_u8s(hn);
    let t = l.mrg_lo.shuffle_u8s(lo) & l.mrg_hi.shuffle_u8s(hn);

    let na = v.test_u8(0x80);
    let word = tb.test_u8(WORD_MASK) | na;
    let ws = tb.test_u8(WS_MASK);
    let digit = tb.test_u8(DIGIT_MASK);
    let misc = v.eq_u8(b'#') | v.eq_u8(b'\\') | na | tb.test_u8(VT_FF_MASK);

    let kind = punct_kinds(lo, hn, l)
        .blend(tk!(Whitespace), ws)
        .blend(tk!(Ident), word)
        .blend(tk!(Number), digit);

    let masks = Masks {
        word,
        ws,
        digit,
        dot: t.test_u8(DOT_MASK),
        kwinit: t.test_u8(KWINIT_MASK),
        // Any set bit above the keyword-start bits implies an operator char
        opch: t.gt_u8(KWINIT_MASK),
        misc,
        opener: l.openers.shuffle_u8s(lo).eq_u8(v),
    };
    (masks, kind)
}

#[cpu_version(Neon)]
#[inline(always)]
fn punct_kinds(lo: Vec128<Neon>, hn: Vec128<Neon>, l: &Luts) -> Vec128<Neon> {
    // `h` is under 32 except for control chars, whose `h` is 0x80 or more.
    // `PUNCT_HASH_KINDS_NEON` holds each kind + 1. Indexing the 32-entry `l.punct_kinds`
    // with 32 or more gives 0, which subtracting 1 wraps round to `Invalid`.
    let h = l.punct_lo.shuffle_u8s(lo) ^ l.punct_hi.shuffle_u8s(hn);
    l.punct_kinds.shuffle_u8s(h).sub_u8(1)
}
