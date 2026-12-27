//! Costs of the bit plane primitives on the tokens of a file, minimum over REPS, in cycles per token.
//! First checks each of them against a naive version.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::load;
use lab::planes::p256::*;
use lab::simd::*;
use lab::tape::{lex, pad_kinds};
use oxc_lexer::Tokens;

fn bits(f: impl Fn(usize) -> bool, n: usize) -> Vec<u64> {
    let mut v = vec![0u64; n / 64 + 16];
    for i in 0..n {
        v[i / 64] |= (f(i) as u64) << (i % 64);
    }
    v
}

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let reps = env("REPS", 200);
    let path = std::env::args().nth(1).unwrap();
    let input = load(&path);
    let mut tokens = Tokens::new();
    lex(&input, &mut tokens);
    let pad = pad_kinds(&tokens);
    let n = (tokens.token_count().min(env("TOKENS", 32768)) / WIDE) * WIDE;
    let blocks = n / WIDE;
    let k = &pad[64..];
    // `(` `[` `{` against `)` `]` `}`; the text is cut, so depths may wrap, alike in all versions.
    let open = bits(|i| matches!(k[i], 32 | 34 | 36), n);
    let close = bits(|i| matches!(k[i], 33 | 35 | 37), n);
    let run: Vec<u64> = open.iter().zip(&close).map(|(a, c)| !(a | c)).collect();
    let mut planes = vec![0u64; 8 * n / 64 + 64];
    let mut planes2 = vec![0u64; 8 * n / 64 + 64];
    let mut bytes = vec![0u8; n + 512];
    let mut bytes2 = vec![0u8; n + 512];
    let mut out = vec![0u64; n / 64 + 64];
    let mut link = vec![0u32; n + 512];
    let zeros = vec![0u8; n + 512];

    // Checks
    unsafe {
        for j in 0..blocks {
            s2p_movemask(k.as_ptr().add(j * WIDE), planes.as_mut_ptr().add(j * 32), 4);
            let r = s2p(k.as_ptr().add(j * WIDE));
            for (q, v) in r.iter().enumerate() {
                svp(planes2.as_mut_ptr().add(j * 32 + q * 4), *v);
            }
            p2s(r, bytes.as_mut_ptr().add(j * WIDE), |a, _| a);
        }
        for i in 0..n {
            for q in 0..8 {
                assert_eq!(planes[i / 256 * 32 + q * 4 + i % 256 / 64] >> (i % 64) & 1, (k[i] >> q & 1) as u64, "s2p_movemask {i} {q}");
            }
            assert_eq!(bytes[i], k[i], "p2s {i}");
        }
        assert_eq!(planes, planes2);
        let naive = {
            let mut p = false;
            bits(|_| false, n).len();
            let mut v = vec![0u64; n / 64 + 16];
            for i in 0..n {
                p ^= open[i / 64] >> (i % 64) & 1 != 0;
                v[i / 64] |= (p as u64) << (i % 64);
            }
            v
        };
        let (mut c1, mut c2) = (zero(), zero());
        for j in 0..blocks {
            let x = ldp(open.as_ptr().add(4 * j));
            let mut a = [0u64; 4];
            svp(a.as_mut_ptr(), parity_shift(x, &mut c1));
            assert_eq!(a, naive[4 * j..4 * j + 4], "parity_shift {j}");
            svp(a.as_mut_ptr(), parity_clmul(x, &mut c2));
            assert_eq!(a, naive[4 * j..4 * j + 4], "parity_clmul {j}");
        }
        let (mut c1, mut c2) = (0u32, 0u8);
        let mut before = zero();
        for j in 0..blocks {
            let mut a = [0u64; 4];
            let mut c = [0u64; 4];
            svp(a.as_mut_ptr(), add256(ldp(open.as_ptr().add(4 * j)), ldp(run.as_ptr().add(4 * j)), &mut c1));
            add256_scalar(open.as_ptr().add(4 * j), run.as_ptr().add(4 * j), c.as_mut_ptr(), &mut c2);
            assert_eq!((a, c1), (c, c2 as u32), "add256 {j}");
            let x = ldp(open.as_ptr().add(4 * j));
            svp(a.as_mut_ptr(), next1(x, before));
            before = x;
            for i in 0..256 {
                let t = j * 256 + i;
                let want = t > 0 && open[(t - 1) / 64] >> ((t - 1) % 64) & 1 != 0;
                assert_eq!(a[i / 64] >> (i % 64) & 1 != 0, want, "next1 {t}");
            }
        }
        let mut run_v = zero();
        let mut carry = [zero(); 7];
        for j in 0..blocks {
            depth_bytes(open.as_ptr().add(4 * j), close.as_ptr().add(4 * j), bytes.as_mut_ptr().add(j * WIDE), &mut run_v);
            let d = depth_planes(ldp(open.as_ptr().add(4 * j)), ldp(close.as_ptr().add(4 * j)), &mut carry, |x, c| parity_clmul(x, c));
            p2s([d[0], d[1], d[2], d[3], d[4], d[5], d[6], zero()], bytes2.as_mut_ptr().add(j * WIDE), |a, _| a);
        }
        for i in 0..n {
            assert_eq!(bytes[i] & 127, bytes2[i], "depth {i}");
        }
    }

    let mut rows: Vec<(&str, f64)> = Vec::new();
    macro_rules! time {
        ($name:expr, $body:expr) => {{
            let mut best = u64::MAX;
            for _ in 0..reps {
                let t0 = tick();
                #[allow(unused_unsafe)]
                unsafe { $body };
                best = best.min(tick() - t0);
            }
            rows.push(($name, best as f64 * ratio / n as f64));
        }};
    }
    let (kp, pl, by, by2, op, cp, rp, ou, li, ze) = (
        k.as_ptr(), planes.as_mut_ptr(), bytes.as_mut_ptr(), bytes2.as_mut_ptr(), open.as_ptr(), close.as_ptr(), run.as_ptr(), out.as_mut_ptr(), link.as_mut_ptr(), zeros.as_ptr(),
    );
    // Each kernel in its own function, so that none is hoisted into or fused with another.
    #[inline(never)]
    unsafe fn k_movemask(k: *const u8, o: *mut u64, blocks: usize) {
        unsafe { for j in 0..blocks { s2p_movemask(k.add(j * WIDE), o.add(j * 32), 4); } }
    }
    #[inline(never)]
    unsafe fn k_s2p(k: *const u8, o: *mut u64, blocks: usize) {
        unsafe { for j in 0..blocks { for (q, v) in s2p(k.add(j * WIDE)).iter().enumerate() { svp(o.add(j * 32 + q * 4), *v); } } }
    }
    #[inline(never)]
    unsafe fn k_p2s(p: *const u64, o: *mut u8, blocks: usize) {
        unsafe { for j in 0..blocks { p2s(core::array::from_fn(|q| ldp(p.add(j * 32 + q * 4))), o.add(j * WIDE), |a, _| a); } }
    }
    #[inline(never)]
    unsafe fn k_p2s_or(p: *const u64, o: *mut u8, blocks: usize) {
        unsafe { for j in 0..blocks { p2s(core::array::from_fn(|q| ldp(p.add(j * 32 + q * 4))), o.add(j * WIDE), or); } }
    }
    #[inline(never)]
    unsafe fn k_p2s4(p: *const u64, o: *mut u8, blocks: usize) {
        unsafe { for j in 0..blocks { p2s(core::array::from_fn(|q| if q < 4 { ldp(p.add(j * 32 + q * 4)) } else { zero() }), o.add(j * WIDE), |a, _| a); } }
    }
    #[inline(never)]
    unsafe fn k_parity_shift(p: *const u64, o: *mut u64, blocks: usize) {
        unsafe { let mut c = zero(); for j in 0..blocks { svp(o.add(4 * j), parity_shift(ldp(p.add(4 * j)), &mut c)); } }
    }
    #[inline(never)]
    #[target_feature(enable = "avx2,vpclmulqdq,pclmulqdq")]
    unsafe fn k_parity_clmul(p: *const u64, o: *mut u64, blocks: usize) {
        unsafe { let mut c = zero(); for j in 0..blocks { svp(o.add(4 * j), parity_clmul(ldp(p.add(4 * j)), &mut c)); } }
    }
    #[inline(never)]
    unsafe fn k_add(p: *const u64, r: *const u64, o: *mut u64, blocks: usize) {
        unsafe { let mut c = 0; for j in 0..blocks { svp(o.add(4 * j), add256(ldp(p.add(4 * j)), ldp(r.add(4 * j)), &mut c)); } }
    }
    #[inline(never)]
    unsafe fn k_adc(p: *const u64, r: *const u64, o: *mut u64, blocks: usize) {
        unsafe { let mut c = 0; for j in 0..blocks { add256_scalar(p.add(4 * j), r.add(4 * j), o.add(4 * j), &mut c); } }
    }
    #[inline(never)]
    unsafe fn k_next1(p: *const u64, o: *mut u64, blocks: usize) {
        unsafe { let mut c = zero(); for j in 0..blocks { let x = ldp(p.add(4 * j)); svp(o.add(4 * j), next1(x, c)); c = x; } }
    }
    #[inline(never)]
    unsafe fn k_depth_bytes(p: *const u64, r: *const u64, o: *mut u8, blocks: usize) -> u32 {
        unsafe { let mut c = zero(); let mut m = zero(); for j in 0..blocks { m = max(m, depth_bytes(p.add(4 * j), r.add(4 * j), o.add(WIDE * j), &mut c)); } mask(m) }
    }
    #[inline(never)]
    #[target_feature(enable = "avx2,vpclmulqdq,pclmulqdq")]
    unsafe fn k_depth_planes(p: *const u64, r: *const u64, o: *mut u8, blocks: usize) {
        unsafe {
            let mut c = [zero(); 7];
            for j in 0..blocks {
                let d = depth_planes(ldp(p.add(4 * j)), ldp(r.add(4 * j)), &mut c, |x, c| parity_clmul(x, c));
                p2s([d[0], d[1], d[2], d[3], d[4], d[5], d[6], zero()], o.add(WIDE * j), |a, _| a);
            }
        }
    }
    #[inline(never)]
    unsafe fn k_widen(d: *const u8, o: *mut u32, n: usize) {
        unsafe {
            let mut at = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
            let eight = _mm256_set1_epi32(8);
            let mut i = 0;
            while i < n {
                let x = _mm256_cvtepi8_epi32(_mm_loadl_epi64(d.add(i).cast()));
                _mm256_storeu_si256(o.add(i).cast(), _mm256_add_epi32(x, at));
                at = _mm256_add_epi32(at, eight);
                i += 8;
            }
        }
    }
    #[inline(never)]
    unsafe fn k_flatten(m: &[u64], o: *mut u32) -> usize { unsafe { flatten(m, o) } }
    #[inline(never)]
    unsafe fn k_flatten_sparse(m: &[u64], o: *mut u32) -> usize { unsafe { flatten_sparse(m, o) } }
    #[inline(never)]
    unsafe fn k_lut_kind(k: *const u8, o: *mut u8, n: usize) {
        unsafe { let mut i = 0; while i < n { sv(o.add(i), lut_kind(&lab::skel2_tables::KC, ld(k.add(i)))); i += 32; } }
    }
    #[inline(never)]
    unsafe fn k_sum(k: *const u8, o: *mut u8, n: usize) {
        unsafe { let mut r = zero(); let mut i = 0; while i < n { sv(o.add(i), sum(ld(k.add(i)), &mut r)); i += 32; } }
    }
    let events: Vec<u64> = open.iter().zip(&close).map(|(a, c)| a | c).take(n / 64).collect();
    let sparse: Vec<u64> = bits(|i| k[i] == 34, n).into_iter().take(n / 64).collect();
    let count = events.iter().map(|m| m.count_ones()).sum::<u32>() as f64 / n as f64;
    let count2 = sparse.iter().map(|m| m.count_ones()).sum::<u32>() as f64 / n as f64;
    time!("s2p by movemask, to memory", k_movemask(kp, pl, blocks));
    time!("s2p by shuffles, to memory", k_s2p(kp, pl, blocks));
    time!("p2s, 8 planes", k_p2s(pl, by, blocks));
    time!("p2s, 8 planes, or into lane", k_p2s_or(pl, by, blocks));
    time!("p2s, 4 planes", k_p2s4(pl, by, blocks));
    time!("parity by shifts, 1 plane", k_parity_shift(op, ou, blocks));
    time!("parity by clmul, 1 plane", k_parity_clmul(op, ou, blocks));
    time!("add256 vector", k_add(op, rp, ou, blocks));
    time!("add256 adc", k_adc(op, rp, ou, blocks));
    time!("next1 in registers", k_next1(op, ou, blocks));
    time!("depth: planes to byte lane", std::hint::black_box(k_depth_bytes(op, cp, by2, blocks)));
    time!("depth: 7 planes, then p2s", k_depth_planes(op, cp, by2, blocks));
    time!("v3 lut_kind", k_lut_kind(kp, by, n));
    time!("v3 byte prefix sum", k_sum(kp, by, n));
    time!("widen byte distances to links", k_widen(ze, li, n));
    time!("flatten brackets", std::hint::black_box(k_flatten(&events, li)));
    time!("flatten_sparse brackets", std::hint::black_box(k_flatten_sparse(&events, li)));
    time!("flatten_sparse (", std::hint::black_box(k_flatten_sparse(&sparse, li)));
    println!("{} tokens of {}, {:.3} brackets and {:.3} `(` per token", n, input.name, count, count2);
    for (name, c) in rows {
        println!("{name:<34} {c:>7.3} cycles/token {:>8.1} per 256", c * 256.0);
    }
}
