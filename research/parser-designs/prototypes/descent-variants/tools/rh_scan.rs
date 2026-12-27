    /// Classes, near ends, flat brackets, events.
    #[inline(never)]
    unsafe fn scan(&mut self) {
        unsafe {
            let (k, n, role, link) = (self.k, self.n, self.role, self.link);
            let code = self.lanes.as_mut_ptr();
            let mask_out = self.masks.as_mut_ptr();
            let rank_out = self.ranks.as_mut_ptr();
            let mut out = self.events.as_mut_ptr();
            let first_out = out;
            let mut key = [0u8; TEMP];
            let mut lim = [0u8; TEMP];
            let (key, lim) = (key.as_mut_ptr(), lim.as_mut_ptr());
            let hi = b(0x80);
            let (e0, e1) = (row(ENDS.as_ptr()), row(ENDS.as_ptr().add(16)));
            let (u0, u1) = (row(UNTIL.as_ptr()), row(UNTIL.as_ptr().add(16)));
            let opens = row(OPENS.as_ptr());
            let mut before = b(c::SEMI);
            let mut depth = zero();
            let mut run = zero();
            let (mut a, mut i) = (0, 0);
            let mut dist = [0u8; 64];
            let dist = dist.as_mut_ptr();
            let ramp = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
            let eight = _mm256_set1_epi32(8);
            let mut at = ramp;
            // Position and class of an event: `position << 8 | class`.
            let mut word = zero();
            while i <= n {
                let from = i;
                let to = (i + CHUNK).min((n + 64) & !63);
                while a < to + 32 {
                    let r = Self::classes(k.add(a));
                    // `++` ends an operand if one ends in front of it.
                    let r = or(r, and(and(eq(r, b(c::INCDEC)), prev1(r, before)), hi));
                    let ended = and(prev1(r, before), hi);
                    before = r;
                    let code0 = or(andnot(hi, r), ended);
                    // Without an operand in front, `+` and `-` are prefix operators.
                    let v = add(code0, and(eq(code0, b(c::ADD)), b(c::UNOP - c::ADD)));
                    sv(code.add(a), v);
                    let x = andnot(hi, v);
                    let open = eq(min(x, b(3)), x);
                    let y = sub(x, b(c::RP));
                    let close = eq(min(y, b(3)), y);
                    let d = sum(sub(close, open), &mut run);
                    let front = prev1(d, depth);
                    depth = d;
                    // What starts a statement or an operand right behind an operand ends everything. A brace does not: it may
                    // be the body of a function.
                    let y = sub(v, b(E | c::UNOP));
                    let starts = andnot(eq(v, b(E | c::TPL)), eq(min(y, b(c::EXTENDS - c::UNOP)), y));
                    let at = adds(x, b(96));
                    let half = up::<3>(at);
                    let level = sel(shuf(e0, at), shuf(e1, at), half);
                    let level = sel(level, b(14), starts);
                    let bound = sel(shuf(u0, at), shuf(u1, at), half);
                    sv(key.add(a - from), sub(or(shl4(front), b(15)), level));
                    sv(lim.add(a - from), sub(or(shl4(d), b(13)), bound));
                    let r = add(x, and(eq(x, b(c::CM)), b(SEP - c::CM)));
                    let pick = or(x, and(_mm256_srli_epi16::<5>(v), b(4)));
                    // Behind the last token there is less room in the caller's lane.
                    sv(role.add(a.min(n + 32)), add(r, and(open, shuf(opens, pick))));
                    a += 32;
                }
                while i < to {
                    let (mut seen, mut opened, mut closed, mut kinds, mut ended) = (0u64, 0u64, 0u64, 0u64, 0u64);
                    for half in 0..2 {
                        let i = i + half * 32;
                        let v = ld(code.add(i));
                        let l = ld(lim.add(i - from));
                        let mut best = zero();
                        let mut j = K;
                        while j > 0 {
                            // Positive where the token at distance `j` ends it
                            let t = sub(l, ld(key.add(i - from + j)));
                            best = _mm256_max_epi8(best, _mm256_sign_epi8(b((K + 1 - j) as u8), t));
                            j -= 1;
                        }
                        let far = eq(best, zero());
                        sv(dist.add(half * 32), andnot(far, sub(b((K + 1) as u8), best)));
                        let y = sub(v, b(c::TPL));
                        let leaf = eq(min(y, b(c::THIS - c::TPL)), y);
                        let y = sub(v, b(E | c::OROR));
                        let op = or(eq(min(y, b(c::MUL - c::OROR)), y), eq(v, b(c::UNOP)));
                        let name = and(ld(code.add(i + 1)), b(0x7F));
                        let dot = and(eq(and(v, b(0xFE)), b(E | c::DOT)), eq(name, b(c::NAME)));
                        let name = eq(andnot(hi, v), b(c::NAME));
                        let done = or(or(leaf, andnot(far, op)), or(dot, name));
                        let sh = half * 32;
                        seen |= (mask(done) as u64) << sh;
                        opened |= (mask(eq(and(v, b(0xFE)), hi)) as u64) << sh;
                        closed |= (mask(eq(and(v, b(0x7E)), b(c::RP))) as u64) << sh;
                        kinds |= (mask(up::<7>(v)) as u64) << sh;
                        ended |= (mask(v) as u64) << sh;
                    }
                    // Brackets behind an operand with nothing but settled tokens inside: a carry from behind the opener runs
                    // to the first event, which has to be the closer.
                    let start = opened << 1;
                    let stop = start.wrapping_add(seen) & !seen;
                    let good = closed & (ended | start & !kinds);
                    let fits = _pext_u64(good, stop) & !(_pext_u64(kinds, stop) ^ _pext_u64(kinds << 1, start));
                    let flat_open = _pdep_u64(fits, start) >> 1;
                    let flat_close = _pdep_u64(fits, stop);
                    let events = !seen & !(flat_open | flat_close);
                    let w = i / 64;
                    *mask_out.add(w) = events;
                    *rank_out.add(w) = out.offset_from(first_out) as u32;
                    for g in 0..8 {
                        let to = _mm256_cvtepu8_epi32(_mm_loadl_epi64(dist.add(g * 8).cast()));
                        _mm256_storeu_si256(link.add(i + g * 8).cast(), _mm256_add_epi32(to, at));
                        at = _mm256_add_epi32(at, eight);
                    }
                    let (mut o, mut e) = (flat_open, flat_close);
                    // Without a pair left this writes behind the 64, where the next round writes again.
                    if likely(i + 64 <= n) {
                        for _ in 0..4 {
                            let (x, y) = (i + _tzcnt_u64(o) as usize, i + _tzcnt_u64(e) as usize);
                            *link.add(x) = y as u32;
                            *link.add(y) = x as u32;
                            o = _blsr_u64(o);
                            e = _blsr_u64(e);
                        }
                    }
                    while unlikely(e != 0) {
                        let (x, y) = (i + _tzcnt_u64(o) as usize, i + _tzcnt_u64(e) as usize);
                            *link.add(x) = y as u32;
                            *link.add(y) = x as u32;
                        o = _blsr_u64(o);
                        e = _blsr_u64(e);
                    }
                    let mut m = events;
                    for g in 0..8 {
                        let bits = m as u8 as usize;
                        m >>= 8;
                        let pick = _mm_loadl_epi64(BITS.as_ptr().add(bits).cast());
                        let class = _mm256_cvtepu8_epi32(_mm_shuffle_epi8(_mm_loadl_epi64(code.add(i + g * 8).cast()), pick));
                        let place = _mm256_slli_epi32::<8>(_mm256_cvtepu8_epi32(pick));
                        _mm256_storeu_si256(out.cast(), _mm256_or_si256(class, _mm256_add_epi32(place, word)));
                        word = _mm256_add_epi32(word, _mm256_set1_epi32(8 << 8));
                        out = out.add(bits.count_ones() as usize);
                    }
                    i += 64;
                }
                sv(key, ld(key.add(to - from)));
                sv(lim, ld(lim.add(to - from)));
            }
        }
    }
    #[inline(always)]
    unsafe fn classes(k: *const u8) -> V {
        unsafe {
            let x = ld(k);
            let before = ld(k.sub(1));
            let dot = or(eq(before, b(Dot)), eq(before, b(OptionalChain)));
            // Identifiers and private names, plain or escaped, and keywords
            let y = and(x, b(!16));
            let name = or(or(eq(y, b(Ident)), eq(y, b(PrivateIdent))), x);
            sel(lut_kind(&RC, x), b(E | c::NAME), and(dot, name))
        }
    }
