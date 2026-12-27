//! Planes of 256 tokens with AVX2.
use crate::simd::*;

pub const WIDE: usize = 256;
/// Words of 64 tokens in a register.
pub const WORDS: usize = 4;
/// Depth behind the last token of a block, in every byte.
pub type Run = V;
#[inline(always)]
pub fn run0() -> Run {
    zero()
}

/// A plane with the operators of boolean algebra.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct P(pub V);
impl core::ops::BitAnd for P {
    type Output = P;
    #[inline(always)]
    fn bitand(self, o: P) -> P {
        P(and(self.0, o.0))
    }
}
impl core::ops::BitOr for P {
    type Output = P;
    #[inline(always)]
    fn bitor(self, o: P) -> P {
        P(or(self.0, o.0))
    }
}
impl core::ops::BitXor for P {
    type Output = P;
    #[inline(always)]
    fn bitxor(self, o: P) -> P {
        P(xor(self.0, o.0))
    }
}
impl core::ops::Not for P {
    type Output = P;
    #[inline(always)]
    fn not(self) -> P {
        P(xor(self.0, ones()))
    }
}
impl P {
    #[inline(always)]
    pub fn none() -> P {
        P(zero())
    }
    #[inline(always)]
    pub fn any(self) -> bool {
        unsafe { _mm256_testz_si256(self.0, self.0) == 0 }
    }
    #[inline(always)]
    pub unsafe fn load(p: *const u64) -> P {
        unsafe { P(ldp(p)) }
    }
    #[inline(always)]
    pub unsafe fn store(self, p: *mut u64) {
        unsafe { svp(p, self.0) }
    }
    /// The first token of a block.
    #[inline(always)]
    pub fn first() -> P {
        unsafe { P(_mm256_set_epi64x(0, 0, 0, 1)) }
    }
    /// Tokens 0 to `n` of a block.
    pub fn upto(n: usize) -> P {
        let w: [u64; WORDS] = core::array::from_fn(|w| if n >= w * 64 + 63 { !0 } else if n < w * 64 { 0 } else { (2 << (n - w * 64)) - 1 });
        unsafe { P::load(w.as_ptr()) }
    }
    /// The last token of a block.
    #[inline(always)]
    pub fn last() -> P {
        unsafe { P(_mm256_set_epi64x(i64::MIN, 0, 0, 0)) }
    }
    /// Bit `t` is `self` at `t - 1`; `before` holds the plane of the block in front and is replaced.
    #[inline(always)]
    pub fn next(self, before: &mut P) -> P {
        let r = next1(self.0, before.0);
        *before = self;
        P(r)
    }
    /// Bit `t` is `self` at `t - 2`.
    #[inline(always)]
    pub fn next2(self, before: &mut P) -> P {
        unsafe {
            let mid = _mm256_permute2x128_si256::<0x21>(before.0, self.0);
            let r = or(sll::<2>(self.0), srl::<62>(_mm256_alignr_epi8::<8>(self.0, mid)));
            *before = self;
            P(r)
        }
    }
    /// Bit `t` is `self` at `t + 1`; bit 0 of `after` belongs to the first token behind the block.
    #[inline(always)]
    pub fn back(self, after: V) -> P {
        unsafe {
            let up = _mm256_blend_epi32::<0xC0>(_mm256_permute4x64_epi64::<0b11_11_10_01>(self.0), after);
            P(or(srl::<1>(self.0), sll::<63>(up)))
        }
    }
    /// Of tokens outside `events`: those behind an event with `self` set, up to the next event.
    #[inline(always)]
    pub fn fill(self, others: P, carry: &mut u32) -> P {
        others & !P(add256(self.0, (self | others).0, carry))
    }
}

#[inline(always)]
pub fn ones() -> V {
    unsafe { _mm256_set1_epi8(-1) }
}
#[inline(always)]
pub fn not(a: V) -> V {
    xor(a, ones())
}
#[inline(always)]
pub unsafe fn ldp(p: *const u64) -> V {
    unsafe { _mm256_loadu_si256(p.cast()) }
}
#[inline(always)]
pub unsafe fn svp(p: *mut u64, v: V) {
    unsafe { _mm256_storeu_si256(p.cast(), v) }
}
#[inline(always)]
fn srl<const N: i32>(a: V) -> V {
    unsafe { _mm256_srli_epi64::<N>(a) }
}
#[inline(always)]
fn sll<const N: i32>(a: V) -> V {
    unsafe { _mm256_slli_epi64::<N>(a) }
}

/// `x` moved to the next token; `before` is the same plane of the previous block.
#[inline(always)]
pub fn next1(x: V, before: V) -> V {
    unsafe {
        let mid = _mm256_permute2x128_si256::<0x21>(before, x);
        or(_mm256_add_epi64(x, x), srl::<63>(_mm256_alignr_epi8::<8>(x, mid)))
    }
}
/// Plane at `p` seen from the token behind: bit `t` is the plane at `t - 1`. Reads memory only.
#[inline(always)]
pub unsafe fn at_prev<const N: i32>(p: *const u64) -> V {
    unsafe {
        let x = ldp(p);
        let y = ldp(p.sub(1));
        or(_mm256_sll_epi64(x, _mm_cvtsi32_si128(N)), _mm256_srl_epi64(y, _mm_cvtsi32_si128(64 - N)))
    }
}
/// Bit `t` is the plane at `t + 1`.
#[inline(always)]
pub unsafe fn at_next1(p: *const u64) -> V {
    unsafe { or(srl::<1>(ldp(p)), sll::<63>(ldp(p.add(1)))) }
}

/// Eight planes of 256 bytes by one `movemask` per plane and 32 bytes. `out[k]` is bit `k`.
#[inline(always)]
pub unsafe fn s2p_movemask(p: *const u8, out: *mut u64, stride: usize) {
    unsafe {
        for j in 0..8 {
            let mut x = ld(p.add(32 * j));
            for k in (0..8).rev() {
                out.add(k * stride).cast::<u32>().add(j).write_unaligned(mask(x));
                x = add(x, x);
            }
        }
    }
}

/// Swaps bits between `a` and `b`: those of `a` above `m` with those of `b` in `m`.
macro_rules! swap {
    ($a:expr, $b:expr, $s:literal, $m:expr) => {{
        let t = and(xor(srl::<$s>($a), $b), $m);
        $b = xor($b, t);
        $a = xor($a, sll::<$s>(t));
    }};
}

/// Transposes the 8x8 bit matrices formed by equal byte positions of eight registers.
#[inline(always)]
pub fn ortho(r: &mut [V; 8]) {
    let (m4, m2, m1) = (b(0x0F), b(0x33), b(0x55));
    swap!(r[0], r[4], 4, m4);
    swap!(r[1], r[5], 4, m4);
    swap!(r[2], r[6], 4, m4);
    swap!(r[3], r[7], 4, m4);
    swap!(r[0], r[2], 2, m2);
    swap!(r[1], r[3], 2, m2);
    swap!(r[4], r[6], 2, m2);
    swap!(r[5], r[7], 2, m2);
    swap!(r[0], r[1], 1, m1);
    swap!(r[2], r[3], 1, m1);
    swap!(r[4], r[5], 1, m1);
    swap!(r[6], r[7], 1, m1);
}

/// 8x8 transpose of 16-bit words inside each half.
#[inline(always)]
unsafe fn words(l: [V; 8]) -> [V; 8] {
    unsafe {
        let a0 = _mm256_unpacklo_epi16(l[0], l[1]);
        let a1 = _mm256_unpackhi_epi16(l[0], l[1]);
        let a2 = _mm256_unpacklo_epi16(l[2], l[3]);
        let a3 = _mm256_unpackhi_epi16(l[2], l[3]);
        let a4 = _mm256_unpacklo_epi16(l[4], l[5]);
        let a5 = _mm256_unpackhi_epi16(l[4], l[5]);
        let a6 = _mm256_unpacklo_epi16(l[6], l[7]);
        let a7 = _mm256_unpackhi_epi16(l[6], l[7]);
        let b0 = _mm256_unpacklo_epi32(a0, a2);
        let b1 = _mm256_unpackhi_epi32(a0, a2);
        let b2 = _mm256_unpacklo_epi32(a1, a3);
        let b3 = _mm256_unpackhi_epi32(a1, a3);
        let b4 = _mm256_unpacklo_epi32(a4, a6);
        let b5 = _mm256_unpackhi_epi32(a4, a6);
        let b6 = _mm256_unpacklo_epi32(a5, a7);
        let b7 = _mm256_unpackhi_epi32(a5, a7);
        [
            _mm256_unpacklo_epi64(b0, b4),
            _mm256_unpackhi_epi64(b0, b4),
            _mm256_unpacklo_epi64(b1, b5),
            _mm256_unpackhi_epi64(b1, b5),
            _mm256_unpacklo_epi64(b2, b6),
            _mm256_unpackhi_epi64(b2, b6),
            _mm256_unpacklo_epi64(b3, b7),
            _mm256_unpackhi_epi64(b3, b7),
        ]
    }
}

/// Bytes `8h + r` of a half to position `2r + h`.
static PAIR: [u8; 16] = [0, 8, 1, 9, 2, 10, 3, 11, 4, 12, 5, 13, 6, 14, 7, 15];
/// And back.
static UNPAIR: [u8; 16] = [0, 2, 4, 6, 8, 10, 12, 14, 1, 3, 5, 7, 9, 11, 13, 15];

/// Eight planes of 256 bytes, in registers.
#[inline(always)]
pub unsafe fn s2p(p: *const u8) -> [V; 8] {
    unsafe {
        let pair = row(PAIR.as_ptr());
        let half = |j: usize| {
            let lo = _mm256_castsi128_si256(_mm_loadu_si128(p.add(16 * j).cast()));
            shuf(_mm256_inserti128_si256::<1>(lo, _mm_loadu_si128(p.add(128 + 16 * j).cast())), pair)
        };
        let mut r = words([half(0), half(1), half(2), half(3), half(4), half(5), half(6), half(7)]);
        ortho(&mut r);
        r
    }
}

/// Inverse of `s2p`: 256 bytes from eight planes, combined with what `out` holds by `f`.
#[inline(always)]
pub unsafe fn p2s(mut r: [V; 8], out: *mut u8, f: impl Fn(V, V) -> V) {
    unsafe {
        ortho(&mut r);
        // Word `j` of register `r` holds tokens 16j + r and 16j + 8 + r of its half.
        let w = words(r);
        let un = row(UNPAIR.as_ptr());
        for j in 0..4 {
            let a = shuf(w[2 * j], un);
            let c = shuf(w[2 * j + 1], un);
            let lo = _mm256_permute2x128_si256::<0x20>(a, c);
            let hi = _mm256_permute2x128_si256::<0x31>(a, c);
            let (p, q) = (out.add(32 * j), out.add(128 + 32 * j));
            sv(p, f(lo, ld(p)));
            sv(q, f(hi, ld(q)));
        }
    }
}

/// Parity of all bits up to and including each one, continued from `carry` (zero or all ones), which
/// becomes the parity at the end. Shifts only.
#[inline(always)]
pub fn parity_shift(x: V, carry: &mut V) -> V {
    let x = xor(x, sll::<1>(x));
    let x = xor(x, sll::<2>(x));
    let x = xor(x, sll::<4>(x));
    let x = xor(x, sll::<8>(x));
    let x = xor(x, sll::<16>(x));
    let x = xor(x, sll::<32>(x));
    // The top bit of each word is its total.
    let t = unsafe { _mm256_cmpgt_epi64(zero(), x) };
    parity_words(x, t, carry)
}

/// Continues parities across the four words; `t` holds the total of each word as a mask.
#[inline(always)]
fn parity_words(x: V, t: V, carry: &mut V) -> V {
    unsafe {
        // [c, t0, t1, t2], then prefix over the words.
        let s = _mm256_blend_epi32::<0b11>(_mm256_permute4x64_epi64::<0b10_01_00_11>(t), *carry);
        let s = xor(s, _mm256_slli_si256::<8>(s));
        let s = xor(s, _mm256_permute4x64_epi64::<0b01_01_00_00>(_mm256_blend_epi32::<0b1100>(zero(), s)));
        let y = xor(x, s);
        *carry = _mm256_permute4x64_epi64::<0xFF>(xor(s, t));
        y
    }
}

/// The same with carry-less multiplication.
#[inline]
#[target_feature(enable = "avx2,vpclmulqdq,pclmulqdq")]
pub unsafe fn parity_clmul(x: V, carry: &mut V) -> V {
    let o = _mm256_set1_epi8(-1);
    let a = _mm256_clmulepi64_epi128::<0x00>(x, o);
    let c = _mm256_clmulepi64_epi128::<0x11>(x, o);
    let lo = _mm256_unpacklo_epi64(a, c);
    let hi = _mm256_unpackhi_epi64(a, c);
    parity_words(lo, xor(lo, hi), carry)
}

static CARRIES: [[u64; 4]; 16] = {
    let mut t = [[0u64; 4]; 16];
    let mut i = 0;
    while i < 64 {
        t[i / 4][i % 4] = (i / 4 >> (i % 4) & 1) as u64;
        i += 1;
    }
    t
};

/// 256-bit sum with carry in and out.
#[inline(always)]
pub fn add256(a: V, c: V, carry: &mut u32) -> V {
    unsafe {
        let s = _mm256_add_epi64(a, c);
        let out = or(and(a, c), andnot(s, or(a, c)));
        let g = _mm256_movemask_pd(_mm256_castsi256_pd(out)) as u32;
        let p = _mm256_movemask_pd(_mm256_castsi256_pd(_mm256_cmpeq_epi64(s, ones()))) as u32;
        let x = 2 * g + *carry + p;
        *carry = x >> 4;
        _mm256_add_epi64(s, _mm256_loadu_si256(CARRIES.as_ptr().add(((x ^ p) & 15) as usize).cast()))
    }
}

/// The same over words in memory with the carry flag.
#[inline(always)]
pub unsafe fn add256_scalar(a: *const u64, c: *const u64, out: *mut u64, carry: &mut u8) {
    unsafe {
        for j in 0..4 {
            let mut s = 0;
            *carry = _addcarry_u64(*carry, *a.add(j), *c.add(j), &mut s);
            *out.add(j) = s;
        }
    }
}

static BIT: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
static REP: [u8; 32] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3];

/// 32 mask bytes from 32 bits in memory.
#[inline(always)]
pub unsafe fn spread(p: *const u32) -> V {
    unsafe {
        let x = _mm256_set1_epi32(p.read_unaligned() as i32);
        let bits = row(BIT.as_ptr());
        eq(and(shuf(x, ld(REP.as_ptr())), bits), bits)
    }
}

/// Depth behind each of 256 tokens as bytes, from opener and closer planes in memory.
#[inline(always)]
pub unsafe fn depth_bytes(open: *const u64, close: *const u64, out: *mut u8, run: &mut V) -> V {
    unsafe {
        let mut deepest = zero();
        for j in 0..8 {
            let o = spread(open.cast::<u32>().add(j));
            let c = spread(close.cast::<u32>().add(j));
            let s = sum(sub(c, o), run);
            deepest = max(deepest, s);
            sv(out.add(32 * j), s);
        }
        deepest
    }
}

/// Depth behind each token as seven planes: parity of the toggles of each binary digit.
#[inline(always)]
pub fn depth_planes(open: V, close: V, carry: &mut [V; 7], parity: impl Fn(V, &mut V) -> V) -> [V; 7] {
    let mut d = [zero(); 7];
    let mut t = or(open, close);
    for k in 0..7 {
        d[k] = parity(t, &mut carry[k]);
        // Carry when an opener finds a one, borrow when a closer finds a zero.
        t = and(t, xor(xor(d[k], t), close));
    }
    d
}

/// Bit `t` is the bit of token `t + 1` in a mask in memory.
#[inline(always)]
pub unsafe fn next_bits(p: *const u8) -> P {
    unsafe { P(at_next1(p.cast())) }
}

/// Seven planes of codes back to bytes. Where the eighth is not set, `delta` has the change of the depth by the low four
/// bits; writes the depth behind each token, continued from `run`.
#[inline(always)]
pub unsafe fn p2depth(mut r: [V; 8], code: *mut u8, depth: *mut u8, delta: &[u8; 16], run: &mut Run, deepest: &mut V) {
    unsafe {
        ortho(&mut r);
        let w = words(r);
        let un = row(UNPAIR.as_ptr());
        let t = row(delta.as_ptr());
        let mut hi = [zero(); 4];
        let mut put = |j: usize, x: V| {
            sv(code.add(32 * j), and(x, b(0x7F)));
            let d = sum(shuf(t, x), run);
            *deepest = max(*deepest, d);
            sv(depth.add(32 * j), d);
        };
        for j in 0..4 {
            let a = shuf(w[2 * j], un);
            let c = shuf(w[2 * j + 1], un);
            put(j, _mm256_permute2x128_si256::<0x20>(a, c));
            hi[j] = _mm256_permute2x128_si256::<0x31>(a, c);
        }
        for (j, x) in hi.into_iter().enumerate() {
            put(4 + j, x);
        }
    }
}

/// `p2depth` with the depths in two places.
#[inline(always)]
pub unsafe fn p2depth2(mut r: [V; 8], code: *mut u8, depth: *mut u8, depth2: *mut u8, delta: &[u8; 16], run: &mut Run, deepest: &mut V) {
    unsafe {
        ortho(&mut r);
        let w = words(r);
        let un = row(UNPAIR.as_ptr());
        let t = row(delta.as_ptr());
        let mut hi = [zero(); 4];
        let mut put = |j: usize, x: V| {
            sv(code.add(32 * j), and(x, b(0x7F)));
            let d = sum(shuf(t, x), run);
            *deepest = max(*deepest, d);
            sv(depth.add(32 * j), d);
            sv(depth2.add(32 * j), d);
        };
        for j in 0..4 {
            let a = shuf(w[2 * j], un);
            let c = shuf(w[2 * j + 1], un);
            put(j, _mm256_permute2x128_si256::<0x20>(a, c));
            hi[j] = _mm256_permute2x128_si256::<0x31>(a, c);
        }
        for (j, x) in hi.into_iter().enumerate() {
            put(4 + j, x);
        }
    }
}
