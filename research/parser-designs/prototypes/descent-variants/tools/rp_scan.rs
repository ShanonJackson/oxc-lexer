    /// Role bytes, names behind a dot recognised, and for every token which event follows if it starts a simple operand.
    #[inline(never)]
    unsafe fn lanes(k: *const u8, role: *mut u8, info: *mut u16, n: usize) {
        unsafe {
            let b = crate::simd::b;
            // The first `n` tokens of the next block in front of those of this one
            let join = |x: V, y: V| _mm256_permute2x128_si256::<0x21>(x, y);
            // What the next event is, for a token that an operand is due behind
            let next = |x: &Raw, y: &Raw| or(x.here, and(x.leaf, _mm256_alignr_epi8::<1>(join(x.behind, y.behind), x.behind)));
            // The code of each token as an event
            let code = |x: &Raw, next0: V, next1: V| {
                let y = _mm256_alignr_epi8::<1>(join(next0, next1), next0);
                _mm256_max_epu8(x.role, and(x.row, or(y, b(0xF0))))
            };
            let read = |i: usize| Self::raw(k.add(if i < n + 96 { i } else { n + 96 }));
            let (mut r0, mut r1, mut r2) = (read(0), read(32), read(64));
            let mut n1 = next(&r1, &r2);
            let mut c0 = code(&r0, next(&r0, &r1), n1);
            let mut i = 0;
            while i < n + 8 {
                let r3 = read(i + 96);
                let n2 = next(&r2, &r3);
                let c1 = code(&r1, n1, n2);
                sv(role.add(i), r0.role);

                let far = join(r0.role, r1.role);
                let one = eq(_mm256_alignr_epi8::<2>(far, r0.role), b(DOT_NAME));
                let two = and(one, eq(_mm256_alignr_epi8::<4>(far, r0.role), b(DOT_NAME)));
                let far = join(c0, c1);
                let after = sel(sel(_mm256_alignr_epi8::<1>(far, c0), _mm256_alignr_epi8::<3>(far, c0), one), _mm256_alignr_epi8::<5>(far, c0), two);
                let act = sel(c0, after, r0.leaf);
                // 2, 6 or 10: the length of the operand above the bit for `SELF`
                let hops = add(one, two);
                let hops = add(hops, hops);
                let len = sub(b(2), add(hops, hops));
                let high = sub(and(r0.leaf, len), eq(r0.leaf, zero()));
                let (lo, hi) = (_mm256_unpacklo_epi8(act, high), _mm256_unpackhi_epi8(act, high));
                sv(info.add(i).cast(), _mm256_permute2x128_si256::<0x20>(lo, hi));
                sv(info.add(i + 16).cast(), _mm256_permute2x128_si256::<0x31>(lo, hi));

                (r0, r1, r2, n1, c0) = (r1, r2, r3, n2, c1);
                i += 32;
            }
            for j in 0..32 {
                *role.add(n + j) = Eof;
            }
        }
    }
    #[inline(always)]
    unsafe fn raw(k: *const u8) -> Raw {
        use crate::simd::{b, shuf};
        unsafe {
            let row = |t: &'static [u8; 16]| _mm256_broadcastsi128_si256(_mm_loadu_si128(t.as_ptr().cast()));
            let x = ld(k);
            let before = ld(k.sub(1));
            let lo = and(x, b(15));
            // Two sets of kinds, by nibbles
            let sets = and(shuf(row(&SETS_LO), lo), shuf(row(&SETS_HI), and(_mm256_srli_epi16::<4>(x), b(15))));
            let name = gt(and(sets, b(IS_NAME)), zero());
            let (dot, qdot) = (eq(before, b(Dot)), eq(before, b(OptionalChain)));
            let named = and(or(dot, qdot), name);
            // 255 behind `.`, 254 behind `?.`
            let role = add(or(x, named), and(qdot, name));
            let leaf = or(gt(and(sets, b(IS_LEAF)), zero()), named);
            // Kinds 32..48 have a place in the tables, `=` is mixed in
            let at = _mm256_adds_epu8(sub(x, b(LBrace)), b(0x70));
            let is = eq(x, b(Eq));
            let keyword = and(eq(shuf(row(&KEYWORDS), lo), x), shuf(row(&KEYWORD_CODES), lo));
            Raw {
                role,
                leaf,
                row: or(shuf(row(&ROWS), at), and(is, b(0xFF))),
                behind: or(shuf(row(&BEHIND), at), and(is, b(X_EQ))),
                here: or(or(shuf(row(&HERE), at), and(is, b(RETURN_))), keyword),
            }
        }
    }
