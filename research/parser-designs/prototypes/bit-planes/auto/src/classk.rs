//! The first pass of the automaton parser as kernels of their own, to compare ways to do it: kinds in, codes (see
//! `codes`), depths and a mask of tokens to look at out.
use crate::codes as q;
use crate::kinds as k;
use crate::simd::*;

/// What goes from chunk to chunk.
#[derive(Clone, Copy)]
pub struct State {
    pub run: V,
    pub deepest: V,
    pub worst: V,
    pub before: V,
}
impl State {
    pub fn start() -> Self {
        Self { run: zero(), deepest: zero(), worst: zero(), before: b(q::SEMI) }
    }
}
/// Places to write to.
#[derive(Clone, Copy)]
pub struct Lanes {
    pub code: *mut u8,
    pub depth: *mut u8,
    pub look: *mut u32,
}

pub type Colons = unsafe fn(*const u8, usize, V, u32) -> V;

/// One block of 32 tokens. Returns false, with nothing written, if some colon needs a closer look and `SLOW` is not set.
#[inline(always)]
unsafe fn block<const SLOW: bool, const NEAR: bool>(kinds: *const u8, i: usize, w: usize, to: Lanes, s: &mut State, colons: Colons) -> bool {
    unsafe {
        let x = ld(kinds.add(i));
        let xb = ld(kinds.add(i).sub(1));
        let xa = ld(kinds.add(i + 1));
        // Keywords (top bit set) are names behind a dot and as keys. `{default: 1}` may be a switch clause.
        let dot = or(eq(xb, b(k::Dot)), eq(xb, b(k::OptionalChain)));
        let lead = or(eq(xb, b(k::Comma)), andnot(eq(x, b(k::KwDefault)), eq(xb, b(k::LBrace))));
        let name = or(or(dot, eq(x, b(k::KwAs))), and(lead, eq(xa, b(k::Colon))));
        let name = and(gt(zero(), x), name);
        // `Ident` is 1.
        let v = sub(andnot(name, x), name);

        let lo = and(v, b(15));
        let hi = and(_mm256_srli_epi16::<4>(v), b(15));
        let sets = |s: &q::Sets| and(lut16(&s.0, lo), lut16(&s.1, hi));

        // The colon of a key, a label or `default` closes nothing.
        let colon = eq(x, b(k::Colon));
        let around = sets(&q::AROUND);
        let (p, pp) = prev12(around, s.before);
        let key = and(p, b(q::KEY));
        let free = or(min(key, and(pp, b(q::LEAD))), and(p, b(q::DEFAULT)));
        let mut free = andnot(eq(free, zero()), colon);
        let odd = or(eq(xb, b(k::RBracket)), and(key, eq(ld(kinds.add(i).sub(2)), b(k::Colon))));
        if SLOW {
            let m = mask(andnot(eq(odd, zero()), colon));
            free = match near(kinds, i, m) {
                Some(more) if NEAR => or(free, more),
                _ => colons(kinds, i, free, m),
            };
        } else if unlikely(_mm256_testz_si256(colon, odd) == 0) {
            return false;
        }
        s.before = around;
        s.worst = max(s.worst, x);

        let id = eq(v, b(k::Ident));
        let next = lut_low(&q::NEXT, sub(xa, b(k::LBrace)));
        let v = add(v, and(id, next));
        let v = add(v, and(free, b(q::COLON.wrapping_sub(q::code(k::Colon)))));
        sv(to.code.add(i), sub(v, lut16(&q::OFF, hi)));

        let nest = sets(&q::NEST);
        let delta = add(lut16(&q::ONE, nest), gt(nest, b(15)));
        let d = sum(sub(delta, free), &mut s.run);
        s.deepest = max(s.deepest, d);
        sv(to.depth.add(i), d);
        *to.look.add(w) = !mask(eq(sets(&q::EVENT), zero()));
        true
    }
}

/// Brackets proper: openers in bits 0 to 2, closers in bits 4 to 6.
static PAIRS: q::Sets = q::sets(&[
    &[k::TemplateHead],
    &[k::TemplateHeadCooked],
    &[k::LBrace, k::LParen, k::LBracket],
    &[],
    &[k::TemplateTail],
    &[k::TemplateTailCooked],
    &[k::RBrace, k::RParen, k::RBracket],
]);

/// Which of the colons `m`, all behind `]` or behind a key and another colon, close nothing, if the bracket in front is
/// short; the rest is left to `colons`. `[key]: value` is a key, `a ? b[c] : d` is not: the token in front of `[` tells.
#[inline(always)]
unsafe fn near(kinds: *const u8, i: usize, mut m: u32) -> Option<V> {
    unsafe {
        let mut free = 0u32;
        loop {
            let at = m.trailing_zeros() as usize;
            // The `]` if that is what it is.
            let close = i + at - 1;
            // The 32 tokens in front of it, and the depth behind each of them.
            let front = kinds.add(close).sub(32);
            let v = ld(front);
            let nest = and(lut16(&PAIRS.0, and(v, b(15))), lut16(&PAIRS.1, and(_mm256_srli_epi16::<4>(v), b(15))));
            let mut run = zero();
            let d = sum(add(lut16(&q::ONE, nest), gt(nest, b(15))), &mut run);
            // The bracket opens behind the last token with a smaller depth than the last of all.
            let outside = mask(gt(run, d));
            let j = front.add(32 - outside.leading_zeros() as usize);
            if *kinds.add(close) != k::RBracket || outside == 0 {
                return None;
            }
            free |= (matches!(*j.sub(1), k::LBrace | k::Comma) as u32) << at;
            m &= m - 1;
            if m == 0 {
                break;
            }
        }
        static BIT: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
        static REP: [u8; 32] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3];
        let bits = row(BIT.as_ptr());
        Some(eq(and(shuf(_mm256_set1_epi32(free as i32), ld(REP.as_ptr())), bits), bits))
    }
}

#[inline(never)]
#[cold]
unsafe fn slow_block<const NEAR: bool>(kinds: *const u8, i: usize, w: usize, to: Lanes, s: &mut State, colons: Colons) {
    unsafe {
        block::<true, NEAR>(kinds, i, w, to, s, colons);
    }
}

/// `blocks` times 32 tokens from token `from` on. `CHECK` false leaves out the closer look, for timing only.
#[inline(never)]
pub unsafe fn bytes<const CHECK: bool, const NEAR: bool>(kinds: *const u8, from: usize, blocks: usize, to: Lanes, state: &mut State, colons: Colons) {
    unsafe {
        let mut s = *state;
        let mut w = 0;
        while w < blocks {
            while w < blocks && block::<false, NEAR>(kinds, from + 32 * w, w, to, &mut s, colons) {
                w += 1;
            }
            if w < blocks {
                if CHECK {
                    *state = s;
                    slow_block::<NEAR>(kinds, from + 32 * w, w, to, state, colons);
                    s = *state;
                }
                w += 1;
            }
        }
        *state = s;
    }
}
