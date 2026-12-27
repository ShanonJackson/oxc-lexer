//! `project` with tighter pairing, for comparing variants of one parser: files are taken in groups of about
//! 300,000 tokens, each parser runs over the group (lex, parse, next file) before the next group starts, and
//! the order of the parsers rotates. Ratios are taken per round against the first parser.
//! `duel <file or directory>...`; ROUNDS (15), CORE (3), MIN_BYTES, MAX_BYTES, ONLY=a,b, PASSES=1.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{Input, collect, load};
use lab::parsers::all;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|c| c.parse().ok()).unwrap_or(default)
}

fn main() {
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let rounds = env("ROUNDS", 15);
    let sizes = env("MIN_BYTES", 0)..=env("MAX_BYTES", usize::MAX);
    let with_passes = env("PASSES", 0) != 0;
    let mut parsers = all();
    let mut tokens = Tokens::new();
    let mut groups: Vec<Vec<Input>> = vec![Vec::new()];
    let (mut total, mut max, mut fill, mut files) = (0usize, 0usize, 0usize, 0usize);
    let mut refused = vec![0usize; parsers.len()];
    for n in collect(std::env::args().skip(1)) {
        if !sizes.contains(&(std::fs::metadata(&n).unwrap().len() as usize)) {
            continue;
        }
        let input = load(&n);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < 8 {
            continue;
        }
        let mut o = Out::with_len(t.n);
        let mut ok = true;
        for (p, r) in parsers.iter_mut().zip(&mut refused) {
            p.prepare(&t, &mut o);
            if !p.parse(&t, &mut o) {
                *r += 1;
                ok = false;
            }
        }
        if ok {
            total += t.n;
            files += 1;
            max = max.max(t.n);
            if fill > 300_000 {
                groups.push(Vec::new());
                fill = 0;
            }
            fill += t.n;
            groups.last_mut().unwrap().push(input);
        }
    }
    let mut out = Out::with_len(max);
    for p in &mut parsers {
        p.reserve(max);
    }
    let count = parsers.len();
    let mut samples = vec![Vec::new(); count];
    for round in 0..rounds {
        let mut cycles = vec![0u64; count];
        for (g, group) in groups.iter().enumerate() {
            for turn in 0..count {
                let at = (turn + g + round) % count;
                let p = &mut parsers[at];
                for input in group {
                    lex(input, &mut tokens);
                    let pad = pad_kinds(&tokens);
                    let t = tape(input, &tokens, &pad);
                    p.prepare(&t, &mut out);
                    let t0 = tick();
                    std::hint::black_box(p.parse(&t, &mut out));
                    cycles[at] += tick() - t0;
                }
            }
        }
        for (s, c) in samples.iter_mut().zip(&cycles) {
            s.push(*c);
        }
    }
    let per = |x: f64| x * ratio / total as f64;
    println!("{files} files, {total} tokens, refused {refused:?}");
    println!("{:<8} {:>8} {:>8}   {:>24} {:>24}", "", "cyc/tok", "min", "time vs first (10%-90%)", "vs previous (10%-90%)");
    let quant = |a: &Vec<u64>, b: &Vec<u64>| {
        let mut q: Vec<f64> = a.iter().zip(b).map(|(a, b)| *b as f64 / *a as f64).collect();
        q.sort_by(f64::total_cmp);
        format!("{:.3} ({:.3}-{:.3})", q[q.len() / 2], q[q.len() / 10], q[q.len() - 1 - q.len() / 10])
    };
    for at in 0..count {
        let mut v = samples[at].clone();
        v.sort();
        let first = quant(&samples[0], &samples[at]);
        let prev = if at > 0 { quant(&samples[at - 1], &samples[at]) } else { String::new() };
        println!("{:<8} {:>8.2} {:>8.2}   {first:>24} {prev:>24}", parsers[at].name(), per(v[v.len() / 2] as f64), per(v[0] as f64));
    }
    // SERIES=1: every round, to see drifts.
    let series = env("SERIES", 0) != 0;
    if series {
        for (p, s) in parsers.iter().zip(&samples) {
            println!("{:<8} by round: {}", p.name(), s.iter().map(|&c| format!("{:.2}", per(c as f64))).collect::<Vec<_>>().join(" "));
        }
    }
    if !with_passes {
        return;
    }
    // Per pass, all parsers interleaved the same way.
    let mut sums: Vec<Vec<Vec<u64>>> = parsers.iter().map(|p| vec![Vec::new(); p.passes().len()]).collect();
    for round in 0..rounds.min(9) {
        let mut now: Vec<Vec<u64>> = parsers.iter().map(|p| vec![0; p.passes().len()]).collect();
        for (g, group) in groups.iter().enumerate() {
            for turn in 0..count {
                let at = (turn + g + round) % count;
                if parsers[at].passes().is_empty() {
                    continue;
                }
                for input in group {
                    lex(input, &mut tokens);
                    let pad = pad_kinds(&tokens);
                    let t = tape(input, &tokens, &pad);
                    let mut last = 0;
                    let sum = &mut now[at];
                    parsers[at].prepare(&t, &mut out);
                    parsers[at].parse_timed(&t, &mut out, &mut |i| {
                        let x = tick();
                        if i > 0 {
                            sum[i - 1] += x - last;
                        }
                        last = tick();
                    });
                }
            }
        }
        for (s, n) in sums.iter_mut().zip(now) {
            for (s, n) in s.iter_mut().zip(n) {
                s.push(n);
            }
        }
    }
    for (p, s) in parsers.iter().zip(&mut sums) {
        if s.is_empty() {
            continue;
        }
        if series {
            let all: Vec<_> = (0..s[0].len()).map(|r| format!("{:.2}", per(s.iter().map(|v| v[r]).sum::<u64>() as f64))).collect();
            println!("{:<8} sum of the passes by round: {}", p.name(), all.join(" "));
        }
        let v: Vec<String> = p.passes().iter().zip(s).map(|(n, v)| { v.sort(); format!("{n} {:.2}", per(v[v.len() / 2] as f64)) }).collect();
        println!("{:<8} {}", p.name(), v.join("  "));
    }
}
