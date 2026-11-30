use oxc_simd::{Avx512, Vec512, VecData512, cpu_version};

use super::{
    Planes,
    generic::{FL_DIGIT, FL_DOT, FL_KWINIT, FL_MISC, FL_OPCH, FL_WORD, FL_WS, cls_table},
    mask_tail,
};

/// 128-entry lookup tables for the ASCII bytes, for [`Vec512::lookup128`].
///
/// Built from the generic kernel's [`cls_table`], so every kernel classifies bytes the same way.
struct Luts512 {
    /// Each ASCII byte's `FL_*` flags. Bytes 0-63, then 64-127.
    flags: [VecData512; 2],
    /// Each ASCII byte's kind. Bytes 0-63, then 64-127.
    kinds: [VecData512; 2],
}

/// Only called at compile time.
const fn luts512(ts: bool) -> Luts512 {
    let table = cls_table(ts);
    let mut flags = [[0u8; 64]; 2];
    let mut kinds = [[0u8; 64]; 2];
    let mut c = 0;
    while c < 128 {
        flags[c / 64][c % 64] = (table[c] >> 8) as u8;
        kinds[c / 64][c % 64] = table[c] as u8;
        c += 1;
    }
    Luts512 {
        flags: [VecData512::from_bytes(flags[0]), VecData512::from_bytes(flags[1])],
        kinds: [VecData512::from_bytes(kinds[0]), VecData512::from_bytes(kinds[1])],
    }
}

static LUTS_JS: Luts512 = luts512(false);
static LUTS_TS: Luts512 = luts512(true);

/// Classification of every non-ASCII byte. [`Vec512::lookup128`] ignores the top bit,
/// so the kernel blends this in for bytes `>= 0x80`.
const NON_ASCII: u16 = non_ascii();

/// Only called at compile time.
///
/// Fails to compile unless every non-ASCII byte has the same classification,
/// which is the same in JS and TS.
const fn non_ascii() -> u16 {
    let (js, ts) = (cls_table(false), cls_table(true));
    let value = js[0x80];
    let mut c = 0x80;
    while c < 256 {
        assert!(js[c] == value && ts[c] == value);
        c += 1;
    }
    value
}

const NON_ASCII_FLAGS: u8 = (NON_ASCII >> 8) as u8;
const NON_ASCII_KIND: u8 = NON_ASCII as u8;

/// Classify each 64-byte block with one 512-bit vector.
///
/// Each byte's flags and kind are a lookup in a 128-entry table ([`Vec512::lookup128`]),
/// with the non-ASCII bytes blended in. Each bitmap is then one test of the flags,
/// which writes the block's 64-bit mask directly. AVX2 needs 2 lookups per nibble table
/// and a compare and a `movemask` per 32 bytes for each of them.
#[cpu_version(Avx512)]
#[inline(never)]
pub(super) fn classify_avx512(ts: bool, src: &[[u8; 64]], n: usize, out: Planes, cpu: Avx512) {
    let luts = if ts { &LUTS_TS } else { &LUTS_JS };
    let (flags_lo, flags_hi) = (luts.flags[0].read(cpu), luts.flags[1].read(cpu));
    let (kinds_lo, kinds_hi) = (luts.kinds[0].read(cpu), luts.kinds[1].read(cpu));

    // Process ceil(n/64) blocks. The last one reads into the zeroed PAD, and is masked below.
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
        kinds: kind,
    } = out;
    let mut cw: u64 = 0;
    let mut cs: u64 = 0;
    for b in 0..nb_ceil {
        let v = Vec512::read_unaligned(&src[b], cpu);
        let non_ascii = v.top_bits();
        let flags = v.lookup128(flags_lo, flags_hi).blend(NON_ASCII_FLAGS, non_ascii);
        v.lookup128(kinds_lo, kinds_hi)
            .blend(NON_ASCII_KIND, non_ascii)
            .write_unaligned(&mut kind[b]);

        let wordm = flags.test_u8(1 << FL_WORD);
        let wsm = flags.test_u8(1 << FL_WS);
        word[b] = wordm;
        digit[b] = flags.test_u8(1 << FL_DIGIT);
        dot[b] = flags.test_u8(1 << FL_DOT);
        opch[b] = flags.test_u8(1 << FL_OPCH);
        kwinit[b] = flags.test_u8(1 << FL_KWINIT);
        misc[b] = flags.test_u8(1 << FL_MISC);

        let wprev = (wordm << 1) | cw;
        let sprev = (wsm << 1) | cs;
        cw = wordm >> 63;
        cs = wsm >> 63;
        // A byte starts a token unless it continues a whitespace or word run
        st[b] = !((wsm & sprev) | (wordm & wprev));
    }
    // Zero PAD bytes classify as token starts, so clear the bits past n in the last block.
    mask_tail([st, word, kwinit, opch, digit, dot, misc], n);
}
