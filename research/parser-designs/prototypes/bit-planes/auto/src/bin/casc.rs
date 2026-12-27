//! Cost and correctness of the compare cascade on the lanes of version 3.
use lab::cascade::*;
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::parsers::{Parser, V3};
use lab::roles::*;
use lab::simd::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

#[inline(never)]
unsafe fn run<const K: usize, const BLEND: bool>(key: *const u8, lim: *const u8, out: *mut u8, n: usize) {
    unsafe {
        let mut i = 0;
        while i < n {
            let l = ld(lim.add(i));
            sv(out.add(i), if BLEND { ends_blend::<K>(key.add(i), l) } else { ends::<K>(key.add(i), l) });
            i += 32;
        }
    }
}

fn main() {
    pin(3);
    let ratio = core_per_tsc();
    let mut p = V3::default();
    let mut tot = [0f64; 8];
    let mut n_all = 0usize;
    let (mut bad, mut good, mut far) = (0u64, 0u64, 0u64);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if !p.parse(&t, &mut out) {
            continue;
        }
        let (depth, level) = p.lanes().unwrap();
        let n = t.n;
        let mut key = vec![0u8; n + 256];
        let mut lim = vec![0u8; n + 256];
        let is_op = |r: u8| matches!(r, BIN | ASSIGN | INIT | DEFAULT | FIELD | ARROW | COND_C | UNARY | PREFIX | AWAIT);
        // Levels 0 closer, 1 end of statement, 2 comma, 3 assignment and `?`, 4.. operators, 15 anything else
        let lv4 = |c: u8| -> u8 {
            match c {
                0 => 1,
                1..=5 => 0,
                6..=7 => 1,
                8 => 2,
                9..=12 => 3,
                13..=14 => 4,
                15..=19 => c - 10,
                20..=21 => 10,
                22..=23 => c - 11,
                24..=25 => 13,
                26 => 14,
                _ => 15,
            }
        };
        let _ = lv4;
        for i in 0..n {
            let d = unsafe { *depth.add(i).sub(1) };
            let l = unsafe { *level.add(i) };
            key[i] = d.wrapping_mul(16).wrapping_add(if l < 40 { l.min(15) } else { 15 });
        }
        // Bracket test: closers are the first token whose depth in front exceeds the depth behind it.
        for i in 0..n {
            let (a, z) = unsafe { (*depth.add(i).sub(1), *depth.add(i)) };
            key[i] = a.wrapping_mul(16).wrapping_add(if z < a { 0 } else { 15 });
            lim[i] = z.wrapping_mul(16).wrapping_add(1);
        }
        for x in &mut key[n..] {
            *x = 0;
        }
        let mut span = vec![0u8; n + 64];
        let mut best = [u64::MAX; 8];
        for _ in 0..15 {
            macro_rules! m { ($($x:expr, $k:expr, $bl:expr);+) => { $( {
                let t0 = tick();
                unsafe { run::<$k, $bl>(key.as_ptr(), lim.as_ptr(), span.as_mut_ptr(), n) };
                best[$x] = best[$x].min(tick() - t0);
            } )+ } }
            m!(0, 8, false; 1, 8, true; 2, 12, false; 3, 12, true; 4, 16, false; 5, 16, true; 6, 24, false; 7, 24, true);
        }
        for i in 0..n {
            let (a, z) = unsafe { (*depth.add(i).sub(1), *depth.add(i)) };
            if z > a {
                let e = out.link[i] as usize;
                if span[i] == 0 { far += 1; } else if i + span[i] as usize == e { good += 1 } else { bad += 1 }
                if span[i] == 0 && e - i <= 24 { bad += 1 }
            }
        }
        let _ = is_op;
        n_all += n;
        for (a, c) in tot.iter_mut().zip(best) {
            *a += c as f64 * ratio;
        }
    }
    println!("{n_all} tokens; brackets: {good} right, {far} far, {bad} wrong");
    for (x, name) in ["8 sign", "8 blend", "12 sign", "12 blend", "16 sign", "16 blend", "24 sign", "24 blend"].iter().enumerate() {
        println!("K = {name:<9} {:.2} cycles/token", tot[x] / n_all as f64);
    }
}
