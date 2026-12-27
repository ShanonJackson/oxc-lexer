//! Cost of the parts of the scan (needs feature `split`): `project` runs over all files, or loops with REPS over each.
//! ONLY=v4k picks the parser.
use lab::clock::{core_per_tsc, pin};
use lab::input::{collect, load};
use lab::parsers::all;
use lab::tape::{Out, lex, pad_kinds, tape};
use std::sync::atomic::Ordering::Relaxed;
fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let (reps, rounds) = (env("REPS", 1), env("ROUNDS", 5));
    let warm = std::env::var("WARM").unwrap_or_default();
    let mut parsers = all();
    let sizes = env("MIN_BYTES", 0)..=env("MAX_BYTES", usize::MAX);
    let inputs: Vec<_> = collect(std::env::args().skip(1)).iter().filter(|p| sizes.contains(&(std::fs::metadata(p).unwrap().len() as usize))).map(|p| load(p)).collect();
    let parts = || -> Vec<u64> { lab::autok::PART.iter().zip(&lab::autop::PART).map(|(x, y)| x.load(Relaxed) + y.load(Relaxed)).collect() };
    let mut tokens = oxc_lexer::Tokens::new();
    let max = inputs.iter().map(|i| { lex(i, &mut tokens); tokens.token_count() }).max().unwrap();
    let mut out = Out::with_len(max);
    for p in &mut parsers {
        let mut all: Vec<Vec<f64>> = vec![Vec::new(); 4];
        for _ in 0..rounds {
            let mut n = 0;
            let mut sums = [0u64; 4];
            for input in &inputs {
                lex(input, &mut tokens);
                let pad = pad_kinds(input, &tokens);
                let t = tape(input, &tokens, &pad);
                match warm.as_str() {
                    // Everything the parser needs once more in the caches, nothing learned.
                    "touch" => {
                        for i in (0..t.n).step_by(64) {
                            // SAFETY: inside the lanes.
                            unsafe { std::hint::black_box((*t.padded_kinds().add(i), t.kinds[i], t.spans[i], out.role[i])) };
                        }
                    }
                    // Learned as well.
                    "run" => {
                        p.parse(&t, &mut out);
                    }
                    _ => {}
                }
                let before = parts();
                for _ in 0..reps {
                    p.parse(&t, &mut out);
                    n += t.n;
                }
                for (s, (x, y)) in sums.iter_mut().zip(parts().iter().zip(&before)) {
                    *s += x - y;
                }
            }
            for (j, v) in all.iter_mut().enumerate() {
                v.push(sums[j] as f64 * ratio / n as f64);
            }
        }
        for v in &mut all {
            v.sort_by(f64::total_cmp);
        }
        println!("{:<5} {}", p.name(), all.iter().map(|v| format!("{:>7.2}", v[v.len() / 2])).collect::<String>());
    }
}
