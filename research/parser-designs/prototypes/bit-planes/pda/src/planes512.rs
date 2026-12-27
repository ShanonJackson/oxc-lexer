//! Planes of 512 tokens with AVX-512 (BW, VBMI, VBMI2, BITALG, VPOPCNTDQ) and GFNI. The compiler merges the logic into
//! `vpternlog`. Same interface as `planes256`.
use crate::simd::{V, max};
use core::arch::x86_64::*;

pub type W = __m512i;
pub const WIDE: usize = 512;
pub const WORDS: usize = 8;
/// Depth behind the last token of a block, in every byte.
pub type Run = W;
#[inline(always)]
pub fn run0() -> Run {
    unsafe { _mm512_setzero_si512() }
}

#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct P(pub W);
impl core::ops::BitAnd for P {
    type Output = P;
    #[inline(always)]
    fn bitand(self, o: P) -> P {
        unsafe { P(_mm512_and_si512(self.0, o.0)) }
    }
}
impl core::ops::BitOr for P {
    type Output = P;
    #[inline(always)]
    fn bitor(self, o: P) -> P {
        unsafe { P(_mm512_or_si512(self.0, o.0)) }
    }
}
impl core::ops::BitXor for P {
    type Output = P;
    #[inline(always)]
    fn bitxor(self, o: P) -> P {
        unsafe { P(_mm512_xor_si512(self.0, o.0)) }
    }
}
impl core::ops::Not for P {
    type Output = P;
    #[inline(always)]
    fn not(self) -> P {
        unsafe { P(_mm512_xor_si512(self.0, ones())) }
    }
}
#[inline(always)]
fn ones() -> W {
    unsafe { _mm512_set1_epi64(-1) }
}

impl P {
    #[inline(always)]
    pub fn none() -> P {
        P(run0())
    }
    #[inline(always)]
    pub fn any(self) -> bool {
        unsafe { _mm512_test_epi64_mask(self.0, self.0) != 0 }
    }
    #[inline(always)]
    pub unsafe fn load(p: *const u64) -> P {
        unsafe { P(_mm512_loadu_si512(p.cast())) }
    }
    #[inline(always)]
    pub unsafe fn store(self, p: *mut u64) {
        unsafe { _mm512_storeu_si512(p.cast(), self.0) }
    }
    #[inline(always)]
    pub fn first() -> P {
        unsafe { P(_mm512_set_epi64(0, 0, 0, 0, 0, 0, 0, 1)) }
    }
    /// Tokens 0 to `n` of a block.
    pub fn upto(n: usize) -> P {
        let w: [u64; WORDS] = core::array::from_fn(|w| if n >= w * 64 + 63 { !0 } else if n < w * 64 { 0 } else { (2 << (n - w * 64)) - 1 });
        unsafe { P::load(w.as_ptr()) }
    }
    #[inline(always)]
    pub fn last() -> P {
        unsafe { P(_mm512_set_epi64(i64::MIN, 0, 0, 0, 0, 0, 0, 0)) }
    }
    #[inline(always)]
    pub fn next(self, before: &mut P) -> P {
        unsafe {
            let r = _mm512_shldi_epi64::<1>(self.0, _mm512_alignr_epi64::<7>(self.0, before.0));
            *before = self;
            P(r)
        }
    }
    #[inline(always)]
    pub fn next2(self, before: &mut P) -> P {
        unsafe {
            let r = _mm512_shldi_epi64::<2>(self.0, _mm512_alignr_epi64::<7>(self.0, before.0));
            *before = self;
            P(r)
        }
    }
    #[inline(always)]
    pub fn back(self, after: V) -> P {
        unsafe { P(_mm512_shrdi_epi64::<1>(self.0, _mm512_alignr_epi64::<1>(_mm512_castsi256_si512(after), self.0))) }
    }
    #[inline(always)]
    pub fn fill(self, others: P, carry: &mut u32) -> P {
        others & !P(add512(self.0, (self | others).0, carry))
    }
}

/// 512-bit sum with carry in and out.
#[inline(always)]
pub fn add512(a: W, c: W, carry: &mut u32) -> W {
    unsafe {
        let s = _mm512_add_epi64(a, c);
        let g = _mm512_cmplt_epu64_mask(s, a) as u32;
        let p = _mm512_cmpeq_epi64_mask(s, ones()) as u32;
        let x = 2 * g + *carry + p;
        *carry = x >> 8;
        _mm512_mask_sub_epi64(s, (x ^ p) as u8, s, ones())
    }
}

/// Transposes an 8x8 matrix of words, one row per register.
#[inline(always)]
unsafe fn words(r: [W; 8]) -> [W; 8] {
    unsafe {
        let t0 = _mm512_unpacklo_epi64(r[0], r[1]);
        let t1 = _mm512_unpackhi_epi64(r[0], r[1]);
        let t2 = _mm512_unpacklo_epi64(r[2], r[3]);
        let t3 = _mm512_unpackhi_epi64(r[2], r[3]);
        let t4 = _mm512_unpacklo_epi64(r[4], r[5]);
        let t5 = _mm512_unpackhi_epi64(r[4], r[5]);
        let t6 = _mm512_unpacklo_epi64(r[6], r[7]);
        let t7 = _mm512_unpackhi_epi64(r[6], r[7]);
        let u0 = _mm512_shuffle_i64x2::<0x88>(t0, t2);
        let u1 = _mm512_shuffle_i64x2::<0x88>(t1, t3);
        let u2 = _mm512_shuffle_i64x2::<0xDD>(t0, t2);
        let u3 = _mm512_shuffle_i64x2::<0xDD>(t1, t3);
        let u4 = _mm512_shuffle_i64x2::<0x88>(t4, t6);
        let u5 = _mm512_shuffle_i64x2::<0x88>(t5, t7);
        let u6 = _mm512_shuffle_i64x2::<0xDD>(t4, t6);
        let u7 = _mm512_shuffle_i64x2::<0xDD>(t5, t7);
        [
            _mm512_shuffle_i64x2::<0x88>(u0, u4),
            _mm512_shuffle_i64x2::<0x88>(u1, u5),
            _mm512_shuffle_i64x2::<0x88>(u2, u6),
            _mm512_shuffle_i64x2::<0x88>(u3, u7),
            _mm512_shuffle_i64x2::<0xDD>(u0, u4),
            _mm512_shuffle_i64x2::<0xDD>(u1, u5),
            _mm512_shuffle_i64x2::<0xDD>(u2, u6),
            _mm512_shuffle_i64x2::<0xDD>(u3, u7),
        ]
    }
}

const fn table(kind: u8) -> [u8; 64] {
    let mut t = [0; 64];
    let mut i = 0;
    while i < 64 {
        let (g, r) = (i / 8, i % 8);
        t[i] = match kind {
            // Byte `r` of every word `g`
            0 => (8 * r + g) as u8,
            // The same with the order inside a word turned round
            1 => (8 * (7 - r) + g) as u8,
            // Byte `g` of word 0, eight times
            2 => g as u8,
            // Bits up to and including `r`
            3 => ((2u32 << r) - 1) as u8,
            // First byte of the own word
            4 => (8 * (g % 2)) as u8,
            // Last byte of word `r`
            _ => (8 * r + 7) as u8,
        };
        i += 1;
    }
    t
}
static GATHER: [u8; 64] = table(0);
static GATHER_TURNED: [u8; 64] = table(1);
static GROUP: [u8; 64] = table(2);
static UP_TO: [u8; 64] = table(3);
static LOWEST: [u8; 64] = table(4);
static LAST: [u8; 64] = table(5);
static BELOW: [u64; 8] = [0, 0xFF, 0xFFFF, 0xFF_FFFF, 0xFFFF_FFFF, 0xFF_FFFF_FFFF, 0xFFFF_FFFF_FFFF, 0xFF_FFFF_FFFF_FFFF];

#[inline(always)]
unsafe fn ld64(p: &[u8; 64]) -> W {
    unsafe { _mm512_loadu_si512(p.as_ptr().cast()) }
}

/// Eight planes of 512 bytes.
#[inline(always)]
pub unsafe fn s2p(p: *const u8) -> [W; 8] {
    unsafe {
        // As data: byte `q` picks column `q` of a word taken as a matrix; row 0 ends up in the top bit.
        let pick = _mm512_set1_epi64(0x8040_2010_0804_0201_u64 as i64);
        // As a matrix: turns the bits of every byte round.
        let turn = _mm512_set1_epi64(0x8040_2010_0804_0201_u64 as i64);
        let gather = ld64(&GATHER);
        let r = core::array::from_fn(|j| {
            let x = _mm512_loadu_si512(p.add(64 * j).cast());
            let x = _mm512_gf2p8affine_epi64_epi8::<0>(pick, x);
            let x = _mm512_gf2p8affine_epi64_epi8::<0>(x, turn);
            _mm512_permutexvar_epi8(gather, x)
        });
        words(r)
    }
}

/// Inverse of `s2p`.
#[inline(always)]
pub unsafe fn p2s(r: [W; 8], out: *mut u8, _f: impl Fn(V, V) -> V) {
    unsafe {
        let pick = _mm512_set1_epi64(0x8040_2010_0804_0201_u64 as i64);
        let gather = ld64(&GATHER_TURNED);
        for (j, x) in words(r).into_iter().enumerate() {
            let x = _mm512_gf2p8affine_epi64_epi8::<0>(pick, _mm512_permutexvar_epi8(gather, x));
            _mm512_storeu_si512(out.add(64 * j).cast(), x);
        }
    }
}

/// Depth behind each of 512 tokens as bytes, from opener and closer planes in memory. Returns the greatest depths.
#[inline(always)]
pub unsafe fn depth_bytes(open: *const u64, close: *const u64, out: *mut u8, run: &mut Run) -> V {
    unsafe {
        let (group, up_to, lowest) = (ld64(&GROUP), ld64(&UP_TO), ld64(&LOWEST));
        let below = _mm512_loadu_si512(BELOW.as_ptr().cast());
        let end = _mm512_set1_epi8(63);
        let mut deepest = run0();
        for j in 0..8 {
            let o = _mm512_set1_epi64(*open.add(j) as i64);
            let c = _mm512_set1_epi64(*close.add(j) as i64);
            // Counted from the start of the own group of eight, and up to there
            let near = |x: W| _mm512_popcnt_epi8(_mm512_and_si512(_mm512_shuffle_epi8(x, group_in_lane(group)), up_to));
            let far = |x: W| _mm512_popcnt_epi64(_mm512_and_si512(x, below));
            let base = _mm512_shuffle_epi8(_mm512_sub_epi8(far(o), far(c)), lowest);
            let d = _mm512_add_epi8(_mm512_add_epi8(*run, base), _mm512_sub_epi8(near(o), near(c)));
            *run = _mm512_permutexvar_epi8(end, d);
            deepest = _mm512_max_epu8(deepest, d);
            _mm512_storeu_si512(out.add(64 * j).cast(), d);
        }
        max(_mm512_castsi512_si256(deepest), _mm512_extracti64x4_epi64::<1>(deepest))
    }
}
/// Every lane holds the same two words, so that a shuffle inside lanes reaches all bytes.
#[inline(always)]
fn group_in_lane(group: W) -> W {
    group
}

/// Bit `t` is the bit of token `t + 1` in a mask in memory.
#[inline(always)]
pub unsafe fn next_bits(p: *const u8) -> P {
    unsafe { P(_mm512_shrdi_epi64::<1>(_mm512_loadu_si512(p.cast()), _mm512_loadu_si512(p.add(8).cast()))) }
}

/// Sums of the bytes up to and including each one, continued from `run`.
#[inline(always)]
pub unsafe fn sum512(x: W, run: &mut W) -> W {
    unsafe {
        let x = _mm512_add_epi8(x, _mm512_slli_epi64::<8>(x));
        let x = _mm512_add_epi8(x, _mm512_slli_epi64::<16>(x));
        let x = _mm512_add_epi8(x, _mm512_slli_epi64::<32>(x));
        // The last byte of each word is its total. Every word gets those of the words before it and adds them up.
        let totals = _mm512_permutexvar_epi8(ld64(&LAST), x);
        let before = _mm512_and_si512(totals, _mm512_loadu_si512(BELOW.as_ptr().cast()));
        let base = _mm512_shuffle_epi8(_mm512_sad_epu8(before, run0()), ld64(&LOWEST));
        let d = _mm512_add_epi8(_mm512_add_epi8(x, base), *run);
        *run = _mm512_permutexvar_epi8(_mm512_set1_epi8(63), d);
        d
    }
}

/// Seven planes of codes back to bytes. Where the eighth is not set, `delta` has the change of the depth by the low four
/// bits; writes the depth behind each token, continued from `run`.
#[inline(always)]
pub unsafe fn p2depth(r: [W; 8], code: *mut u8, depth: *mut u8, delta: &[u8; 16], run: &mut Run, deepest: &mut V) {
    unsafe {
        let pick = _mm512_set1_epi64(0x8040_2010_0804_0201_u64 as i64);
        let gather = ld64(&GATHER_TURNED);
        let t = _mm512_broadcast_i32x4(_mm_loadu_si128(delta.as_ptr().cast()));
        let mut top = run0();
        for (j, x) in words(r).into_iter().enumerate() {
            let x = _mm512_gf2p8affine_epi64_epi8::<0>(pick, _mm512_permutexvar_epi8(gather, x));
            _mm512_storeu_si512(code.add(64 * j).cast(), _mm512_and_si512(x, _mm512_set1_epi8(0x7F)));
            let d = sum512(_mm512_shuffle_epi8(t, x), run);
            top = _mm512_max_epu8(top, d);
            _mm512_storeu_si512(depth.add(64 * j).cast(), d);
        }
        *deepest = max(*deepest, max(_mm512_castsi512_si256(top), _mm512_extracti64x4_epi64::<1>(top)));
    }
}

/// Checks against a naive version, for the tests.
pub fn check() {
    let mut seed = 12345u64;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..200 {
        let bytes: [u8; 512] = core::array::from_fn(|_| rnd() as u8);
        // SAFETY: arrays of the right sizes.
        unsafe {
            let r = s2p(bytes.as_ptr());
            for (q, v) in r.iter().enumerate() {
                let mut w = [0u64; 8];
                P(*v).store(w.as_mut_ptr());
                for t in 0..512 {
                    assert_eq!(w[t / 64] >> (t % 64) & 1, (bytes[t] >> q & 1) as u64, "s2p {q} {t}");
                }
            }
            let mut back = [0u8; 512];
            p2s(r, back.as_mut_ptr(), |a, _| a);
            assert_eq!(bytes, back, "p2s");
            let o: [u64; 8] = core::array::from_fn(|_| rnd() & rnd());
            let c: [u64; 8] = core::array::from_fn(|j| rnd() & rnd() & !o[j]);
            let mut d = [0u8; 512];
            let mut run = _mm512_set1_epi8(100);
            depth_bytes(o.as_ptr(), c.as_ptr(), d.as_mut_ptr(), &mut run);
            let mut x = 100u8;
            for t in 0..512 {
                x = x.wrapping_add((o[t / 64] >> (t % 64) & 1) as u8).wrapping_sub((c[t / 64] >> (t % 64) & 1) as u8);
                assert_eq!(d[t], x, "depth {t}");
            }
            let (a, b): ([u64; 8], [u64; 8]) = (core::array::from_fn(|_| if rnd() % 3 == 0 { !0 } else { rnd() }), core::array::from_fn(|_| if rnd() % 3 == 0 { 0 } else { rnd() }));
            let mut carry = (rnd() & 1) as u32;
            let mut slow = carry as u128;
            let mut s = [0u64; 8];
            P(add512(P::load(a.as_ptr()).0, P::load(b.as_ptr()).0, &mut carry)).store(s.as_mut_ptr());
            for j in 0..8 {
                slow += a[j] as u128 + b[j] as u128;
                assert_eq!(s[j], slow as u64, "sum");
                slow >>= 64;
            }
            assert_eq!(carry as u128, slow);
            // Neighbours
            let (mut w1, mut w2) = (P::load(b.as_ptr()), P::load(b.as_ptr()));
            let x = P::load(a.as_ptr());
            let (mut n1, mut n2, mut n3) = ([0u64; 8], [0u64; 8], [0u64; 8]);
            x.next(&mut w1).store(n1.as_mut_ptr());
            x.next2(&mut w2).store(n2.as_mut_ptr());
            x.back(_mm256_set1_epi64x(1)).store(n3.as_mut_ptr());
            let bit = |t: isize| if t < 0 { b[7] >> (64 + t) & 1 } else if t >= 512 { 1 } else { a[t as usize / 64] >> (t % 64) & 1 };
            for t in 0..512isize {
                let at = |v: &[u64; 8]| v[t as usize / 64] >> (t % 64) & 1;
                assert_eq!((at(&n1), at(&n2), at(&n3)), (bit(t - 1), bit(t - 2), bit(t + 1)), "{t}");
            }
        }
    }
}

/// `p2depth` with the depths in two places.
#[inline(always)]
pub unsafe fn p2depth2(r: [W; 8], code: *mut u8, depth: *mut u8, depth2: *mut u8, delta: &[u8; 16], run: &mut Run, deepest: &mut V) {
    unsafe {
        let pick = _mm512_set1_epi64(0x8040_2010_0804_0201_u64 as i64);
        let gather = ld64(&GATHER_TURNED);
        let t = _mm512_broadcast_i32x4(_mm_loadu_si128(delta.as_ptr().cast()));
        let mut top = run0();
        for (j, x) in words(r).into_iter().enumerate() {
            let x = _mm512_gf2p8affine_epi64_epi8::<0>(pick, _mm512_permutexvar_epi8(gather, x));
            _mm512_storeu_si512(code.add(64 * j).cast(), _mm512_and_si512(x, _mm512_set1_epi8(0x7F)));
            let d = sum512(_mm512_shuffle_epi8(t, x), run);
            top = _mm512_max_epu8(top, d);
            _mm512_storeu_si512(depth.add(64 * j).cast(), d);
            _mm512_storeu_si512(depth2.add(64 * j).cast(), d);
        }
        *deepest = max(*deepest, max(_mm512_castsi512_si256(top), _mm512_extracti64x4_epi64::<1>(top)));
    }
}
