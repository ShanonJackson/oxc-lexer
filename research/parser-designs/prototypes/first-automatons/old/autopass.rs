//! Best-of-many cycles per token of each pass of `v4` on single files, and what the scan stops for.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::parsers::{Parser, V4};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let reps = env("REPS", 15);
    let mut p = V4::default();
    let passes = p.passes();
    println!("{:<34} {:>7} {}", "file", "tokens", passes.iter().map(|x| format!("{x:>11}")).collect::<String>());
    let mut sum = vec![0f64; passes.len()];
    let mut n_all = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if t.n < 8 || !p.parse(&t, &mut out) {
            continue;
        }
        let mut best = vec![u64::MAX; passes.len()];
        for _ in 0..reps {
            let mut last = 0;
            p.parse_timed(&t, &mut out, &mut |i| {
                let now = tick();
                if i > 0 {
                    best[i - 1] = best[i - 1].min(now - last);
                }
                last = tick();
            });
        }
        let per: Vec<f64> = best.iter().map(|&x| x as f64 * ratio / t.n as f64).collect();
        for (s, x) in sum.iter_mut().zip(&per) {
            *s += x * t.n as f64;
        }
        n_all += t.n;
        println!("{:<34} {:>7} {}", &input.name[..input.name.len().min(34)], t.n, per.iter().map(|x| format!("{x:>11.2}")).collect::<String>());
    }
    println!("{:<34} {:>7} {}", "all", n_all, sum.iter().map(|x| format!("{:>11.2}", x / n_all as f64)).collect::<String>());
}
