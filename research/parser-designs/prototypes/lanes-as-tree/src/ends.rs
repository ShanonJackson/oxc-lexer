//! What it takes to store every long end: the format with spans keeps the closers of long brackets, and this adds the ends of
//! the right sides of operators that are too far away for the byte `near`. With them [`Ast::link`] never searches, and
//! chains of nested right sides (`a = b = c = …`, `x => y => …`) cost linear time instead of quadratic.
//!
//! Goes over the long tokens from the back. Whatever a search meets on its way has its own end already, so it jumps over it.
use super::types::Lut;
use super::view::{Ast, Far};
use crate::roles::*;
use crate::simd::*;

#[derive(Default)]
pub struct Ends {
    mask: Vec<u64>,
    rank: Vec<u32>,
    to: Vec<u32>,
}

/// Roles that a right side follows.
static OPERATOR: [u8; 160] = {
    let mut t = [0; 160];
    let list = [BIN, ASSIGN, INIT, DEFAULT, FIELD, ARROW, PROP_COLON, COND_C, UNARY, PREFIX, YIELD, AWAIT, SPREAD, REST, SEP, SEQ, DSEP];
    let mut i = 0;
    while i < list.len() {
        t[list[i] as usize] = 128;
        i += 1;
    }
    t
};

impl Ends {
    /// The same tree with all long ends stored.
    pub fn complete<'e>(&'e mut self, a: &Ast<'e>) -> Ast<'e> {
        assert!(super::SPANS && a.near.len() >= a.n + 96 && a.raw.len() >= a.n + 64);
        let words = a.n.div_ceil(64);
        self.mask.clear();
        self.rank.clear();
        let mut count = 0;
        for w in 0..words {
            // SAFETY: whole words of the lanes are readable, see above.
            let m = unsafe {
                let half = |i: usize| mask(and(eq(ld(a.near.as_ptr().add(i)), zero()), Lut::new(ld(a.raw.as_ptr().add(i))).get(&OPERATOR))) as u64;
                half(w * 64) | half(w * 64 + 32) << 32
            } | a.far.mask[w];
            self.mask.push(m);
            self.rank.push(count);
            count += m.count_ones();
        }
        // A search can begin at the token behind the last one, which is in a word of its own if their number is a multiple of 64.
        self.mask.extend([0, 0]);
        self.to.clear();
        self.to.resize(count as usize, 0);
        let (mut k, mut old) = (count as usize, a.far.to.len());
        for w in (0..words).rev() {
            let mut m = self.mask[w];
            while m != 0 {
                let bit = 63 - m.leading_zeros() as usize;
                m ^= 1 << bit;
                k -= 1;
                self.to[k] = if a.far.mask[w] >> bit & 1 != 0 {
                    old -= 1;
                    a.far.to[old]
                } else {
                    self.search(a, w * 64 + bit) as u32
                };
            }
        }
        a.with_far(Far { mask: &self.mask[..words], rank: &self.rank, to: &self.to })
    }

    fn search(&self, a: &Ast, i: usize) -> usize {
        let (d, bound) = (a.frames[i + 1], a.bound(i));
        let mut j = i + 1;
        loop {
            let (f, l) = (&a.frames[j..j + 33], &a.levels[j..j + 32]);
            // SAFETY: the slices have 33 and 32 readable bytes.
            let (same, behind, low) = unsafe {
                let l = and(ld(l.as_ptr()), b(15));
                (mask(eq(ld(f.as_ptr()), b(d))), mask(eq(ld(f.as_ptr().add(1)), b(d))), mask(eq(min(l, b(bound)), l)))
            };
            let (w, s) = (j / 64, j % 64);
            let long = (self.mask[w] >> s | self.mask[w + 1] << 1 << (63 - s)) as u32;
            // The `:` of `? :` stands in the frame it closes, and its right side in ours.
            let m = same & low | (same | behind) & long;
            if m == 0 {
                j += 32;
                continue;
            }
            let t = j + m.trailing_zeros() as usize;
            if (same & low) >> (t - j) & 1 != 0 {
                return t;
            }
            let below = self.mask[t / 64] & ((1 << (t % 64)) - 1);
            let end = self.to[self.rank[t / 64] as usize + below.count_ones() as usize] as usize;
            j = end + (a.frames[t + 1] > d) as usize;
        }
    }
}
