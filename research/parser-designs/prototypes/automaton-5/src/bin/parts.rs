//! Cycles per token of the parts of the scan: `parts <path>...`, built with `--features parts`.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::scan::{LAPS, LAST, Scan};
use lab::tape::{lex, pad_kinds, tape};
use std::sync::atomic::Ordering::Relaxed;
const NAMES: [&str; 16] = ["(between)", "classify", "lines", "flatten", "lists", "words", "asks", "returns", "casts", "arrows", "deepest", "later", "l-sort", "l-plain", "w-quick", "f-bits"];
fn main() {
    pin(2);
    let ratio = core_per_tsc();
    let min: usize = std::env::var("MIN_BYTES").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let max: usize = std::env::var("MAX_BYTES").ok().and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
    let inputs: Vec<_> = collect(std::env::args().skip(1)).iter().map(|p| load(p)).filter(|i| (min..=max).contains(&i.len)).collect();
    let warm = std::env::var("WARM").is_ok();
    let mut scan = Scan::default();
    let mut lanes: Vec<u8> = vec![0; 4_000_000];
    let mut rounds: Vec<[u64; 16]> = Vec::new();
    let mut n = 0;
    let mut tokens = oxc_lexer::Tokens::new();
    // What the clock itself costs.
    let own = (0..1000).map(|_| { let a = tick(); tick() - a }).min().unwrap();
    for _ in 0..9 {
        for l in &LAPS { l.store(0, Relaxed); }
        n = 0;
        let mut laps = 0u64;
        for input in &inputs {
            lex(input, &mut tokens);
            let pad = pad_kinds(&tokens);
            let t = tape(input, &tokens, &pad);
            n += t.n;
            laps += (t.n as u64 + 1).div_ceil(1024);
            // SAFETY: room enough for files below 1.9 million tokens.
            unsafe {
                if warm {
                    let keep: [u64; 16] = std::array::from_fn(|i| LAPS[i].load(Relaxed));
                    for _ in 0..3 {
                        let _ = scan.run(&t, lanes.as_mut_ptr().add(64), lanes.as_mut_ptr().add(2_000_064));
                    }
                    for (l, k) in LAPS.iter().zip(keep) { l.store(k, Relaxed); }
                }
                LAST.store(tick(), Relaxed);
                let _ = scan.run(&t, lanes.as_mut_ptr().add(64), lanes.as_mut_ptr().add(2_000_064));
            }
        }
        rounds.push(std::array::from_fn(|i| LAPS[i].load(Relaxed) - own * if i < 4 || i == 15 { laps } else { inputs.len() as u64 }));
    }
    println!("{} files, {n} tokens; clock {own}", inputs.len());
    let mut sum = 0.0;
    for (i, name) in NAMES.iter().enumerate() {
        let mut v: Vec<u64> = rounds.iter().map(|r| r[i]).collect();
        v.sort_unstable();
        let x = v[4] as f64 * ratio / n as f64;
        sum += x;
        println!("  {name:<10} {x:6.2}");
    }
    println!("  sum        {sum:6.2}");
}
