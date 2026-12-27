//! Right sides of operators, 32 tokens at a time.
//!
//! `key[j]` is the depth in front of token `j`, times 16, plus how tightly it holds to what stands before it: 0 for a
//! closer, 1 at the end of a statement, 2 for a comma, then operators by precedence, 15 for whatever ends nothing. What
//! token `i` opens (an operand to its right, a bracket) ends at the first later token with `key <= bound`. For the next
//! `REACH` tokens that takes three instructions each, for all 32 tokens at once and whatever they are: no list of
//! operators, no branch. Differences of keys are taken in one byte; they are right as long as the depth does not rise
//! by eight within the reach.
use super::classes::*;
use super::fast::{Masks, find};
use super::post::BOUND;
use super::{L, Stop};
use crate::simd::*;

pub const REACH: usize = 12;

/// Level by class for 0..32, minus one so that `bound - key >= 0` becomes `> 0`; larger classes have 15 - 1.
/// `=` and `=>` get a level of their own, 3, although they end nothing in a valid program.
static LEVEL4: [u8; 32] = {
    let mut t = [14u8; 32];
    let v = [
        (EOF, 1), (RP, 0), (RB, 0), (RC, 0), (TT, 0), (COLC, 0), (SEMI, 1), (TM, 1), (COMMA, 2), (EQ, 3), (ASOP, 3), (ARROW, 3), (QUES, 3),
        (OROR, 4), (NULLISH, 4), (ANDAND, 5), (BOR, 6), (XOR, 7), (BAND, 8), (EQL, 9), (REL, 10), (INSTOF, 10), (IN, 10), (SHIFT, 11), (ADD, 12),
        (STAR, 13), (MUL, 13), (POW, 14),
    ];
    let mut i = 0;
    while i < v.len() {
        t[v[i].0 as usize] = (v[i].1 as u8).wrapping_sub(1);
        i += 1;
    }
    t
};
/// Highest level that ends the right side, by class for 0..32. Openers end at their closer: 0.
static BOUND4: [u8; 32] = {
    let mut t = [0u8; 32];
    let v = [
        (COLC, 2), (EQ, 2), (ASOP, 2), (ARROW, 2), (OROR, 4), (NULLISH, 4), (ANDAND, 5), (BOR, 6), (XOR, 7), (BAND, 8), (EQL, 9), (REL, 10),
        (INSTOF, 10), (IN, 10), (SHIFT, 11), (ADD, 12), (STAR, 13), (MUL, 13), (POW, 13), (UNOP, 14), (KWOP, 14),
    ];
    let mut i = 0;
    while i < v.len() {
        t[v[i].0 as usize] = v[i].1;
        i += 1;
    }
    t
};

/// `t[x]` for `x < 32`; larger ones read the last entry.
#[inline(always)]
unsafe fn lut32(t: &[u8; 32], x: V) -> V {
    unsafe {
        let x = min(x, b(31));
        sel(shuf(row(t.as_ptr()), x), shuf(row(t.as_ptr().add(16)), x), up::<3>(x))
    }
}
#[inline(always)]
unsafe fn shl4(v: V) -> V {
    unsafe { and(_mm256_slli_epi16::<4>(v), b(0xF0)) }
}

/// The key of one token.
#[inline(always)]
pub fn key(front: u8, class: u8) -> u8 {
    (front << 4).wrapping_add(LEVEL4[class.min(31) as usize])
}

/// # Safety
/// Classes and depths are final, also for the padding behind the last token.
#[inline(never)]
pub unsafe fn keys(l: L) {
    unsafe {
        let mut i = 0;
        while i < l.n + 64 {
            let front = ld(l.d.add(i).sub(1));
            sv(l.k.add(i), add(shl4(front), lut32(&LEVEL4, ld(l.c.add(i)))));
            i += 32;
        }
    }
}

/// All links to a token within reach: right sides, and brackets both ways. What is left goes to `m.none`, one bitmap
/// for operators and one for brackets.
///
/// # Safety
/// `keys` ran, `m.op` holds the operators.
#[inline(never)]
pub unsafe fn near(l: L, m: &mut Masks) -> Result<(), Stop> {
    unsafe {
        let words = l.n / 64 + 1;
        let iota = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
        );
        let mut at = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
        let eight = _mm256_set1_epi32(8);
        let mut wrong = zero();
        for w in 0..words {
            let (mut none, mut open, mut far_close) = (0u64, 0u64, 0u64);
            for half in 0..2 {
                let i = w * 64 + half * 32;
                let shift = half * 32;
                let c = ld(l.c.add(i));
                let (front, behind) = (ld(l.d.add(i).sub(1)), ld(l.d.add(i)));
                let bound = lut32(&BOUND4, c);
                let lim = or(shl4(behind), bound);
                let (mut best, mut back) = (zero(), zero());
                let same = add(behind, b(1));
                let mut k = REACH;
                while k > 0 {
                    // Positive where the token at distance `k` ends it.
                    let t = sub(lim, ld(l.k.add(i + k)));
                    best = _mm256_max_epi8(best, _mm256_sign_epi8(b((REACH + 1 - k) as u8), t));
                    // ... where the token at distance `k` to the left stands no deeper than what follows this one.
                    let t = sub(same, ld(l.d.add(i).sub(1 + k)));
                    back = _mm256_max_epi8(back, _mm256_sign_epi8(b((REACH + 1 - k) as u8), t));
                    k -= 1;
                }
                let far = eq(best, zero());
                let mut span = andnot(far, sub(b(REACH as u8 + 1), best));
                let mut f = mask(far);
                let rise = mask(gt(sub(ld(l.d.add(i + 10)), behind), b(5)));
                if unlikely(rise != 0) {
                    (span, f) = steep(&l, i);
                }
                none |= (f as u64) << shift;
                // `=` and `=>` cannot stand behind a tighter operator.
                let to = add(span, iota);
                let end = sel(shuf(c, to), shuf(ld(l.c.add(i + 16)), to), up::<3>(to));
                let end = sub(end, b(EQ));
                let end = eq(min(end, b(ARROW - EQ)), end);
                wrong = or(wrong, and(end, gt(bound, b(3))));

                let close = gt(front, behind);
                far_close |= (mask(and(close, eq(back, zero()))) as u64) << shift;
                open |= (mask(gt(behind, front)) as u64) << shift;
                // Closers link to their openers, the `:` of a conditional to the end of its right side.
                let span = sel(span, sub(back, b(REACH as u8 + 1)), andnot(eq(c, b(COLC)), close));

                let p = l.link.add(i);
                let hi = _mm256_extracti128_si256::<1>(span);
                let lo = _mm256_castsi256_si128(span);
                for (q, part) in [lo, _mm_srli_si128::<8>(lo), hi, _mm_srli_si128::<8>(hi)].into_iter().enumerate() {
                    _mm256_storeu_si256(p.add(q * 8).cast(), _mm256_add_epi32(at, _mm256_cvtepi8_epi32(part)));
                    at = _mm256_add_epi32(at, eight);
                }
            }
            *m.none.get_unchecked_mut(w) = none & *m.op.get_unchecked(w);
            *m.br.get_unchecked_mut(w) = none & open | far_close;
        }
        // Behind the last token there may be an older file.
        let keep = (1u64 << (l.n % 64)) - 1;
        m.br[words - 1] &= keep;
        if mask(wrong) != 0 { Err(Stop(0, "assignment or arrow behind an operator")) } else { Ok(()) }
    }
}

/// The remaining brackets.
///
/// # Safety
/// `near` ran.
#[inline(never)]
pub unsafe fn far_brackets(l: L, m: &mut Masks) {
    unsafe {
        let list = m.list.as_mut_ptr();
        let count = flatten_sparse(&m.br[..l.n / 64 + 1], list);
        // The opener of the frame at each depth. Openers write a link to the frame around them, which its closer
        // overwrites; closers leave a slot nobody reads.
        let mut open = [l.n as u32 + 32; 260];
        let open = open.as_mut_ptr();
        for e in 0..count {
            let i = *list.add(e) as usize;
            let d = *l.d.add(i).sub(1) as usize;
            let o = *open.add(d);
            let p = l.link.add(i);
            *p = std::hint::select_unpredictable(*l.c.add(i) == COLC, *p, o);
            *l.link.add(o as usize) = i as u32;
            *open.add(d + 1) = i as u32;
        }
    }
}

/// The operators whose right side ends out of reach.
///
/// # Safety
/// `near` ran, brackets have their links.
#[inline(never)]
pub unsafe fn far_operators(l: L, m: &mut Masks) -> Result<(), Stop> {
    unsafe {
        let words = l.n / 64 + 1;
        let mut bad = false;
        let list = m.list.as_mut_ptr();
        for e in 0..flatten_sparse(&m.none[..words], list) {
            let i = *list.add(e) as usize;
            let bound = BOUND[*l.c.add(i) as usize];
            let q = find(l, i + REACH + 1, *l.d.add(i), bound);
            *l.link.add(i) = q as u32;
            bad |= bound > COMMA && (*l.c.add(q)).wrapping_sub(EQ) <= ARROW - EQ;
        }
        if bad { Err(Stop(0, "assignment or arrow behind an operator")) } else { Ok(()) }
    }
}

/// By hand, where nesting gets much deeper within a few tokens.
#[cold]
#[inline(never)]
unsafe fn steep(l: &L, i: usize) -> (V, u32) {
    unsafe {
        let mut span = [0u8; 32];
        let mut none = 0;
        for a in 0..32 {
            let d = *l.d.add(i + a);
            let bound = BOUND4[(*l.c.add(i + a)).min(31) as usize];
            let end = (1..=REACH).find(|&k| {
                let front = *l.d.add(i + a + k - 1);
                front < d || front == d && LEVEL4[(*l.c.add(i + a + k)).min(31) as usize].wrapping_add(1) <= bound
            });
            span[a] = end.unwrap_or(0) as u8;
            none |= (end.is_none() as u32) << a;
        }
        (ld(span.as_ptr()), none)
    }
}
