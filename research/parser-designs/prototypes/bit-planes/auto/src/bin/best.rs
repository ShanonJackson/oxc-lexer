//! `best <path>...`: cycles per token of each parser and each of its passes, best of ROUNDS (9) runs per file.
//! Caches are as warm as one file allows and the branch predictor has seen it: fine for comparing variants of a pass
//! under noise, not for comparing designs (see `project`). ONLY picks parsers, MIN_TOKENS/MAX_TOKENS files.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::parsers::all;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|c| c.parse().ok()).unwrap_or(default)
}
fn main() {
    pin(env("CORE", 2));
    let ratio = core_per_tsc();
    let rounds = env("ROUNDS", 9);
    let sizes = env("MIN_TOKENS", 0)..=env("MAX_TOKENS", usize::MAX);
    let mut parsers = all();
    let mut sums = vec![vec![0f64; 16]; parsers.len()];
    let mut whole = vec![0f64; parsers.len()];
    let (mut total, mut files) = (0usize, 0usize);
    for p in collect(std::env::args().skip(1)) {
        let input = load(&p);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        if !sizes.contains(&t.n) || t.n < 8 {
            continue;
        }
        let mut out = Out::with_len(t.n);
        let mut best = vec![[f64::MAX; 16]; parsers.len()];
        let mut least = vec![f64::MAX; parsers.len()];
        let mut ok = true;
        for _ in 0..rounds {
            for (x, p) in parsers.iter_mut().enumerate() {
                p.reserve(t.n);
                let from = tick();
                ok &= p.parse(&t, &mut out);
                least[x] = least[x].min((tick() - from) as f64);
                let mut last = 0;
                let b = &mut best[x];
                p.parse_timed(&t, &mut out, &mut |i| {
                    let now = tick();
                    if i > 0 {
                        b[i - 1] = b[i - 1].min((now - last) as f64);
                    }
                    last = tick();
                });
            }
        }
        if !ok {
            println!("refused: {p}");
            continue;
        }
        files += 1;
        total += t.n;
        for x in 0..parsers.len() {
            whole[x] += least[x];
            for i in 0..16 {
                if best[x][i] != f64::MAX {
                    sums[x][i] += best[x][i];
                }
            }
        }
    }
    println!("{files} files, {total} tokens, cycles per token, best of {rounds}");
    for (x, p) in parsers.iter().enumerate() {
        let list: Vec<String> = p.passes().iter().enumerate().map(|(i, n)| format!("{n} {:.2}", sums[x][i] * ratio / total as f64)).collect();
        println!("{:6} {:6.2}   {}", p.name(), whole[x] * ratio / total as f64, list.join(", "));
    }
}
