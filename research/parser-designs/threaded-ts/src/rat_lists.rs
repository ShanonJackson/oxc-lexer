// Plain lists in one go: whether a list is plain, all of its roles and all of its links come out of a few vector operations, so that
// the only branch asks for the shape of the whole list and none for its length.

/// 0, 1, 2, ... in bytes and in 32-bit lanes.
static STEPS: [u8; 32] = {
    let mut t = [0; 32];
    let mut i = 0;
    while i < 32 {
        t[i] = i as u8;
        i += 1;
    }
    t
};
static STEPS4: [u32; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

impl Rat {
    /// The closest `)` behind token `open`, or 31 tokens further.
    #[inline(always)]
    unsafe fn closer(&self, open: usize) -> usize {
        unsafe { open + 1 + (_mm256_movemask_epi8(eq(ld(self.k.add(open + 1)), crate::simd::b(RParen))) as u32 | 1 << 31).trailing_zeros() as usize }
    }
    /// Whether what follows shows that the `{` behind a parenthesis starts a pattern and not a literal; it has no braces in it then.
    #[inline(always)]
    unsafe fn is_pattern(&self, open: usize) -> bool {
        unsafe {
            let x = ld(self.k.add(open + 1));
            let m = _mm256_movemask_epi8(or(eq(x, crate::simd::b(RBrace)), eq(x, crate::simd::b(LBrace)))) as u32;
            let e = open + 1 + (m | 1 << 31).trailing_zeros() as usize;
            k!(self, e) == RBrace && (k!(self, e + 1) == Colon && self.ts || k!(self, e + 1) == RParen && k!(self, e + 2) == Arrow)
        }
    }
    /// Links of the `len` tokens from `i` on: `more` (one byte for each) plus two behind each token. May write up to seven more.
    #[inline(always)]
    unsafe fn list_links(&self, i: usize, len: usize, more: V) {
        unsafe {
            let base = _mm256_add_epi32(_mm256_set1_epi32(i as i32 + 2), _mm256_loadu_si256(STEPS4.as_ptr().cast()));
            let lo = _mm256_castsi256_si128(more);
            _mm256_storeu_si256(self.link.add(i).cast(), _mm256_add_epi32(base, _mm256_cvtepu8_epi32(lo)));
            if unlikely(len > 8) {
                let bytes: [u8; 32] = core::mem::transmute(more);
                for j in 8..len {
                    *self.link.add(i + j) = (i + j + 2) as u32 + bytes[j] as u32;
                }
            }
        }
    }
    /// The bracket at `open` and the end of the list in it at `e`; a comma in front of that ends there.
    #[inline(always)]
    unsafe fn list_ends(&self, open: usize, e: usize) {
        unsafe {
            *self.link.add(e - 1) = e as u32;
            *self.link.add(open) = e as u32;
            *self.link.add(e) = open as u32;
            *self.role.add(e) = CLOSE;
        }
    }
    /// Names and commas alone between the bracket at `open` and `closer`, at most 31 tokens: writes all roles and links and returns the
    /// position of the closer. 0 for any other list; then nothing is written.
    #[inline(always)]
    unsafe fn names(&self, open: usize, name: u8, closer: u8) -> usize {
        unsafe {
            let b = crate::simd::b;
            let i = open + 1;
            let odd = _mm256_set1_epi16(0xFF00u16 as i16);
            let x = ld(self.k.add(i));
            let good = eq(x, sel(b(Ident), b(Comma), odd));
            let len = (!(_mm256_movemask_epi8(good) as u32)).trailing_zeros() as usize;
            let e = i + len;
            if len == 32 || k!(self, e) != closer || self.known > open {
                return 0;
            }
            let here = _mm256_cmpgt_epi8(b(len as u8), ld(STEPS.as_ptr()));
            let role = self.role.add(i);
            sv(role, sel(ld(role), sel(b(name), b(SEP), odd), here));
            self.list_links(i, len, _mm256_setzero_si256());
            self.list_ends(open, e);
            e
        }
    }
    /// Parameters `a`, `a: T`, `a?: T` with types of one token, at most 31 tokens: writes all roles and links and returns the position of
    /// the parenthesis. 0 for any other list; then nothing is written. The roles must be the usual ones.
    #[inline(always)]
    unsafe fn plain_params(&self, open: usize) -> usize {
        unsafe {
            let b = crate::simd::b;
            let i = open + 1;
            let x = ld(self.k.add(i));
            let close = _mm256_movemask_epi8(eq(x, b(RParen))) as u32;
            let len = close.trailing_zeros();
            let role = self.role.add(i);
            let r = ld(role);
            let before = ld(self.k.add(open));
            let before2 = ld(self.k.add(open).sub(1));
            let begins = |v| or(eq(v, b(Comma)), eq(v, b(LParen)));
            let (start, second) = (begins(before), begins(before2));
            let (colon, mark) = (eq(x, b(Colon)), eq(x, b(Question)));
            let (typed, marked) = (eq(before, b(Colon)), eq(before, b(Question)));
            let name = eq(r, b(REF));
            let one = or(name, or(eq(r, b(LIT)), eq(r, b(THIS))));
            let other = or(or(eq(x, b(Comma)), and(mark, second)), and(colon, or(second, marked)));
            let good = sel(sel(other, one, typed), name, start);
            let bad = !(_mm256_movemask_epi8(good) as u32) & close.wrapping_sub(1) & !close;
            // `(a:)`: the type is missing.
            let open_end = _mm256_movemask_epi8(typed) as u32 & close & close.wrapping_neg();
            if close == 0 || bad | open_end != 0 || self.known > open {
                return 0;
            }
            let e = i + len as usize;
            let new = sel(sel(sel(sel(r, b(BIND), start), b(ANNOT), colon), b(OPT), mark), b(TREF), and(typed, name));
            sv(role, sel(r, new, _mm256_cmpgt_epi8(b(len as u8), ld(STEPS.as_ptr()))));
            // From a comma to the next one: past `a`, and past `?` and `: T` if they are there
            let (x2, x3) = (ld(self.k.add(i + 2)), ld(self.k.add(i + 3)));
            let (c2, m2) = (eq(x2, b(Colon)), eq(x2, b(Question)));
            let more = _mm256_add_epi8(and(m2, b(1)), and(or(c2, and(m2, eq(x3, b(Colon)))), b(2)));
            self.list_links(i, len as usize, more);
            self.list_ends(open, e);
            e
        }
    }
}
