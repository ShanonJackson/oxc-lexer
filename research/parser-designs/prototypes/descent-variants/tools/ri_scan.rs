    /// Classes, near ends, flat brackets, events. Each step runs over a chunk before the next one starts.
    #[inline(never)]
    unsafe fn scan(&mut self) {
        unsafe {
            let (k, n, role, link, code) = (self.k, self.n, self.role, self.link, self.code);
            let k32: *const V = std::hint::black_box(CONSTS.0.as_ptr().cast());
            macro_rules! m { ($i:ident) => { _mm256_load_si256(k32.add(k32::$i)) }; }
            let mask_out = self.masks.as_mut_ptr();
            let rank_out = self.ranks.as_mut_ptr();
            let first_out = self.events.as_mut_ptr();
            let mut out = first_out;
            #[repr(align(64))]
            struct Lane([u8; TEMP]);
            let (mut key, mut lim, mut near) = (Lane([0; TEMP]), Lane([0; TEMP]), Lane([0; TEMP]));
            let (key, lim, near) = (key.0.as_mut_ptr(), lim.0.as_mut_ptr(), near.0.as_mut_ptr());
            let mut bad = zero();
            let mut raw_before = b(c::SEMI);
            let mut before = b(c::SEMI);
            let mut run = zero();
            let (mut a, mut i) = (0, 0);
            while i <= n {
                let from = i;
                let to = (i + CHUNK).min((n + 64) & !63);

                // The class of each token by its kind; what follows a dot is a name. Kinds are below 96 or 128 to 175.
                {
                    let r = RC.as_ptr();
                    let t: [V; 9] = [row(r), row(r.add(16)), row(r.add(32)), row(r.add(48)), row(r.add(64)), row(r.add(80)), row(r.add(128)), row(r.add(144)), row(r.add(160))];
                    let mut a = a;
                    while a < to + 32 {
                        let x = ld(k.add(a));
                        let lo = and(x, m!(LOW4));
                        let (b4, b5, b6) = (up::<3>(x), up::<2>(x), up::<1>(x));
                        let low = sel(sel(sel(shuf(t[0], lo), shuf(t[1], lo), b4), sel(shuf(t[2], lo), shuf(t[3], lo), b4), b5), sel(shuf(t[4], lo), shuf(t[5], lo), b4), b6);
                        let high = sel(sel(shuf(t[6], lo), shuf(t[7], lo), b4), shuf(t[8], lo), b5);
                        let v = sel(low, high, x);
                        let before = ld(k.add(a).sub(1));
                        let dot = eq(before, m!(DOT));
                        let y = and(x, m!(NOT16));
                        let name = or(or(eq(y, m!(IDENT)), eq(y, m!(PRIVATE))), x);
                        bad = or(bad, andnot(name, dot));
                        let v = sel(v, m!(NAME), and(or(dot, eq(before, m!(QDOT))), name));
                        sv(code.add(a), v);
                        a += 32;
                    }
                }

                // Whether an operand ends in front of the token, depth, level, role
                {
                    let mut delta = [0u8; 16];
                    // Depth counts down, 16 a level.
                    delta[..4].fill(0u8.wrapping_sub(16));
                    delta[6..10].fill(16);
                    let mut keep = [0u8; 16];
                    keep[..4].fill(E);
                    let (delta, keep) = (std::hint::black_box(delta), std::hint::black_box(keep));
                    let (delta, keep) = (row(delta.as_ptr()), row(keep.as_ptr()));
                    let (e0, e1) = (row(ENDS.as_ptr()), row(ENDS.as_ptr().add(16)));
                    let (u0, u1) = (row(UNTIL.as_ptr()), row(UNTIL.as_ptr().add(16)));
                    while a < to + 32 {
                        let r = ld(code.add(a));
                        // `++` ends an operand if one ends in front of it.
                        let r1 = or(r, and(and(eq(r, m!(INC)), prev1(r, raw_before)), m!(TOP)));
                        raw_before = r;
                        let ended = and(prev1(r1, before), m!(TOP));
                        before = r1;
                        let x = and(r, m!(LOW7));
                        let v = or(x, ended);
                        // Without an operand in front, `+` and `-` are prefix operators.
                        let flip = and(eq(v, m!(PLUS)), m!(TO_UNOP));
                        let (v, x) = (add(v, flip), add(x, flip));
                        sv(code.add(a), v);
                        let low = adds(x, m!(SAT16));
                        let step = shuf(delta, low);
                        let d = sum(step, &mut run);
                        // Behind the last token there is less room in the caller's lane.
                        sv(role.add(a.min(n + 32)), or(x, and(v, shuf(keep, low))));
                        let at = adds(x, m!(SAT32));
                        let half = up::<3>(at);
                        // What starts a statement or an operand right behind an operand ends everything. A brace does not: it may
                        // be the body of a function.
                        let y = add(v, m!(START));
                        let starts = and(eq(min(y, m!(STARTS)), y), m!(LEVEL1));
                        let level = or(sel(shuf(e0, at), shuf(e1, at), half), starts);
                        sv(key.add(a - from), add(sub(d, step), level));
                        sv(lim.add(a - from), sub(sel(shuf(u0, at), shuf(u1, at), half), d));
                        a += 32;
                    }
                }

                // The distance of the end, up to `K`, as a position within 64 tokens; far ends are the token itself.
                {
                    let mut ends = [0u8; 16];
                    for j in 1..=K {
                        ends[K + 1 - j] = j as u8;
                    }
                    let ends = std::hint::black_box(ends);
                    let ends = row(ends.as_ptr());
                    let of: [V; K + 1] = std::array::from_fn(|j| b((K + 1 - j) as u8));
                    let mut i = 0;
                    while i < to - from {
                        macro_rules! half { ($i:expr, $ramp:ident) => {{
                            let l = ld(lim.add($i));
                            let mut best = zero();
                            let mut j = K;
                            while j > 0 {
                                // Positive where the token at distance `j` ends it
                                best = _mm256_max_epi8(best, _mm256_sign_epi8(of[j], add(l, ld(key.add($i + j)))));
                                j -= 1;
                            }
                            sv(near.add($i), add(shuf(ends, best), m!($ramp)));
                        }}; }
                        half!(i, RAMP0);
                        half!(i + 32, RAMP1);
                        i += 64;
                    }
                }

                // What is settled
                while i < to {
                    let (mut seen, mut opened, mut closed, mut kinds, mut ended, mut comma) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
                    macro_rules! half { ($at:expr, $ramp:ident) => {{
                        let v = ld(code.add(i + $at));
                        let far = eq(ld(near.add(i - from + $at)), m!($ramp));
                        let y = sub(v, m!(LEAF));
                        let leaf = eq(min(y, m!(LEAFS)), y);
                        let y = sub(v, m!(INFIX));
                        let op = or(eq(min(y, m!(INFIXES)), y), eq(v, m!(UNOP)));
                        let done = or(or(leaf, eq(v, m!(DOTTED))), andnot(far, op));
                        let y = and(v, m!(BIT0));
                        seen |= (mask(done) as u64) << $at;
                        opened |= (mask(eq(y, m!(ZERO))) as u64) << $at;
                        closed |= (mask(eq(y, m!(CLOSER))) as u64) << $at;
                        kinds |= (mask(up::<7>(v)) as u64) << $at;
                        ended |= (mask(v) as u64) << $at;
                        comma |= (mask(eq(v, m!(COMMA))) as u64) << $at;
                    }}; }
                    half!(0, RAMP0);
                    half!(32, RAMP1);
                    // Brackets with nothing but settled tokens inside, in calls and arrays also commas: a carry from behind the
                    // opener runs to the first event, which has to be the closer.
                    let list = opened & (ended ^ kinds);
                    let thru = seen | comma;
                    let start = opened << 1;
                    let stop = ((list << 1).wrapping_add(thru) & !thru) | (((opened & !list) << 1).wrapping_add(seen) & !seen);
                    let good = closed & (ended | start & (list & ended) << 1);
                    let fits = _pext_u64(good, stop) & !(_pext_u64(kinds, stop) ^ _pext_u64(kinds << 1, start));
                    let flat_open = _pdep_u64(fits, start) >> 1;
                    let flat_close = _pdep_u64(fits, stop);
                    let inside = flat_close.wrapping_sub(flat_open) & comma;
                    let events = !(seen | flat_open | flat_close | inside);
                    let w = i / 64;
                    *mask_out.add(w) = events;
                    let to32 = near.add(i - from);
                    let base = _mm256_set1_epi32(i as i32);
                    for g in 0..8 {
                        let v = _mm256_cvtepu8_epi32(_mm_loadl_epi64(to32.add(g * 8).cast()));
                        _mm256_storeu_si256(link.add(i + g * 8).cast(), _mm256_add_epi32(v, base));
                    }
                    let (mut o, mut e) = (flat_open, flat_close);
                    let here = link.add(i);
                    // Without a pair left this writes behind the 64, where the next round writes again.
                    if likely(i + 64 <= n) {
                        for _ in 0..5 {
                            let (x, y) = (_tzcnt_u64(o) as usize, _tzcnt_u64(e) as usize);
                            *here.add(x) = (i + y) as u32;
                            *here.add(y) = (i + x) as u32;
                            o = _blsr_u64(o);
                            e = _blsr_u64(e);
                        }
                    }
                    while unlikely(e != 0) {
                        let (x, y) = (_tzcnt_u64(o) as usize, _tzcnt_u64(e) as usize);
                        *here.add(x) = (i + y) as u32;
                        *here.add(y) = (i + x) as u32;
                        o = _blsr_u64(o);
                        e = _blsr_u64(e);
                    }
                    i += 64;
                }

                // The events as a list: `position << 8 | class`
                let mut j = from;
                while j < to {
                    let m64 = *mask_out.add(j / 64);
                    *rank_out.add(j / 64) = out.offset_from(first_out) as u32;
                    let base = _mm256_set1_epi32((j << 8) as i32);
                    macro_rules! eight { ($g:expr, $v:expr) => {{
                        let bits = (if $g == 0 { m64 << 4 } else { m64 >> (8 * $g - 4) & 0xFF0 }) as usize & 0xFF0;
                        let v = _mm_shuffle_epi8($v, _mm_load_si128(PACK.0.as_ptr().cast::<u8>().add(bits).cast()));
                        _mm256_storeu_si256(out.cast(), _mm256_add_epi32(_mm256_cvtepu16_epi32(v), base));
                        out = out.add(bits.count_ones() as usize);
                    }}; }
                    macro_rules! half { ($at:expr, $ramp:ident, $g:expr) => {{
                        let v = ld(code.add(j + $at));
                        let (l, h) = (_mm256_unpacklo_epi8(v, m!($ramp)), _mm256_unpackhi_epi8(v, m!($ramp)));
                        eight!($g, _mm256_castsi256_si128(l));
                        eight!($g + 1, _mm256_castsi256_si128(h));
                        eight!($g + 2, _mm256_extracti128_si256::<1>(l));
                        eight!($g + 3, _mm256_extracti128_si256::<1>(h));
                    }}; }
                    half!(0, RAMP0, 0);
                    half!(32, RAMP1, 4);
                    j += 64;
                }
                sv(key, ld(key.add(to - from)));
                sv(lim, ld(lim.add(to - from)));
            }
            if unlikely(mask(bad) != 0) {
                let at = (1..=n).find(|&i| *k.add(i - 1) == Dot && *code.add(i) & !E != c::NAME).unwrap_or(n);
                self.fail(at);
            }
        }
    }
