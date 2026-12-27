//! Loop timing of single files: minimum over REPS, parsers interleaved. Shows best-case throughput with
//! warm caches and a trained branch predictor. For conclusions use `project`.
//! `bench <file or directory>...`; REPS (40), CORE (3), ONLY=rd,v3, PASSES=v3.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::parsers::all;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let reps = env("REPS", 40);
    let which = std::env::var("PASSES").unwrap_or_default();
    let mut parsers = all();
    let names: Vec<_> = parsers.iter().map(|p| p.name()).collect();
    let passes = parsers.iter().find(|p| p.name() == which).map_or(&[][..], |p| p.passes());
    println!("{:<28} {:>8} {}   {}", "file", "tokens", names.iter().map(|n| format!("{n:>7}")).collect::<String>(), passes.iter().map(|p| format!("{p:>10}")).collect::<String>());
    let mut sum = vec![0f64; parsers.len()];
    let mut files = 0.0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if parsers.iter_mut().any(|p| !p.parse(&t, &mut out)) {
            println!("{:<28} refused", input.name);
            continue;
        }
        let mut best = vec![u64::MAX; parsers.len()];
        let mut pass = vec![u64::MAX; passes.len()];
        for _ in 0..reps {
            for (p, b) in parsers.iter_mut().zip(&mut best) {
                let t0 = tick();
                std::hint::black_box(p.parse(&t, &mut out));
                *b = (*b).min(tick() - t0);
            }
            if let Some(p) = parsers.iter_mut().find(|p| p.name() == which) {
                let mut last = 0;
                p.parse_timed(&t, &mut out, &mut |i| {
                    let now = tick();
                    if i > 0 {
                        pass[i - 1] = pass[i - 1].min(now - last);
                    }
                    last = tick();
                });
            }
        }
        let per = |x: u64| x as f64 * ratio / t.n as f64;
        for (s, &b) in sum.iter_mut().zip(&best) {
            *s += per(b).ln();
        }
        files += 1.0;
        println!("{:<28} {:>8} {}   {}", input.name, t.n, best.iter().map(|&b| format!("{:>7.2}", per(b))).collect::<String>(), pass.iter().map(|&p| format!("{:>10.2}", per(p))).collect::<String>());
    }
    println!("{:<28} {:>8} {}", "geomean", "", sum.iter().map(|s| format!("{:>7.2}", (s / files).exp())).collect::<String>());
}
