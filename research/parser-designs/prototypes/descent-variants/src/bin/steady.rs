//! `steady <file or directory>...`: what parsers cost when nothing is mispredicted and everything is cached. Each parser runs REPS (60) times
//! over the same file without a break; the minimum counts. ONLY=..., CORE (3), LOW/HIGH (tokens) and EVERY pick files.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::parsers::all;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let reps = env("REPS", 60);
    let (low, high) = (env("LOW", 0), env("HIGH", usize::MAX));
    let mut parsers = all();
    let mut sum = vec![(0f64, 0f64); parsers.len()];
    let (mut files, mut total) = (0, 0);
    let list: Vec<_> = collect(std::env::args().skip(1)).into_iter().collect();
    for path in list.iter().step_by(env("EVERY", 1)) {
        let input = load(path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < low || t.n > high {
            continue;
        }
        let mut out = Out::with_len(t.n);
        for (p, s) in parsers.iter_mut().zip(&mut sum) {
            let (mut best, mut first) = (u64::MAX, 0);
            for r in 0..reps {
                let t0 = tick();
                std::hint::black_box(p.parse(&t, &mut out));
                let d = tick() - t0;
                best = best.min(d);
                if r == 0 {
                    first = d;
                }
            }
            s.0 += best as f64 * ratio;
            s.1 += first as f64 * ratio;
        }
        files += 1;
        total += t.n;
    }
    println!("{files} files, {total} tokens; cycles per token, best and first run");
    for (p, s) in parsers.iter().zip(&sum) {
        println!("{:<8} {:>7.2} {:>7.2}", p.name(), s.0 / total as f64, s.1 / total as f64);
    }
}
