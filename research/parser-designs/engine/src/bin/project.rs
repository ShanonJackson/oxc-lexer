//! The benchmark that counts: many files, each lexed and then parsed once per round, the way a tool
//! sees a project. Parsing the same small file in a loop lets the branch predictor memorise it, which
//! flatters recursive descent by 2x.
//!
//! `project <file or directory>...`. Rounds over all files alternate between the parsers. Reported:
//! median over rounds of total core cycles / total tokens, and the speed against the first parser as the
//! median of the per-round ratios. Rounds of all parsers alternate, so drift cancels.
//! WARM=mem touches every lane before the clock starts (no cache misses); WARM=run parses the file once
//! untimed first (no cache misses, trained predictor); WARM=code parses the file before it once more, so that only the
//! parser itself is in the caches. They isolate causes; none is a result.
//! BATCH=<tokens> lexes that many tokens of files before they are parsed, as one tape if the parser can (not with SINGLE=1).
//! Environment: ROUNDS (9), CORE (3), MAX_BYTES, MIN_BYTES, ONLY=rd,v2, PASSES=v2 (per-pass cost).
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
    let rounds = env("ROUNDS", 9);
    let sizes = env("MIN_BYTES", 0)..=env("MAX_BYTES", usize::MAX);
    let mut parsers = all();
    let mut inputs: Vec<Input> = Vec::new();
    let mut tokens = Tokens::new();
    let (mut total, mut bytes, mut max) = (0usize, 0usize, 0usize);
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
        // Only files that every parser accepts.
        let mut o = Out::with_len(t.n);
        let mut ok = true;
        for (p, r) in parsers.iter_mut().zip(&mut refused) {
            if !p.parse(&t, &mut o) {
                *r += 1;
                ok = false;
            }
        }
        if ok {
            total += t.n;
            bytes += input.len;
            max = max.max(t.n);
            inputs.push(input);
        }
    }
    println!("{} files, {total} tokens, {bytes} bytes; refused {:?}", inputs.len(), parsers.iter().map(|p| p.name()).zip(&refused).collect::<Vec<_>>());
    let mut out = Out::with_len(max);
    let mut samples = vec![Vec::new(); parsers.len() + 1];
    let count = parsers.len();
    let warm = std::env::var("WARM").unwrap_or_default();
    for p in &mut parsers {
        p.reserve(max);
    }
    // BATCH=<tokens>: files are lexed in groups of about that many tokens; parsers that can take a group as one tape do,
    // the others parse its files one after the other.
    let batch = env("BATCH", 0);
    let single = env("SINGLE", 0) != 0;
    if batch > 0 {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut size = usize::MAX;
        for (i, input) in inputs.iter().enumerate() {
            lex(input, &mut tokens);
            let n = tokens.token_count();
            if size.saturating_add(n) > batch || groups.last().is_some_and(|g| (inputs[g[0]].module, inputs[g[0]].ts, inputs[g[0]].jsx) != (input.module, input.ts, input.jsx)) {
                groups.push(Vec::new());
                size = 0;
            }
            groups.last_mut().unwrap().push(i);
            size += n;
        }
        println!("{} groups", groups.len());
        let most = groups.iter().map(Vec::len).max().unwrap();
        let mut lists: Vec<Tokens> = (0..most).map(|_| Tokens::new()).collect();
        let mut all = lab::tape::Batch::default();
        let mut wide = Out::with_len(max.max(batch) + most);
        for p in &mut parsers {
            p.reserve(max.max(batch) + most);
        }
        // Putting the files of a group on one tape is not in the times: a lexer could write them there. Groups that hold
        // something the automaton refuses are parsed again file by file, and that is.
        let (mut gather, mut apart) = (Vec::new(), vec![0; count]);
        for _ in 0..rounds {
            apart.fill(0);
            for (at, p) in parsers.iter_mut().enumerate() {
                let (mut cycles, mut lexing, mut copies) = (0u64, 0u64, 0u64);
                for g in &groups {
                    let t0 = tick();
                    for (&i, tokens) in g.iter().zip(&mut lists) {
                        lex(&inputs[i], tokens);
                    }
                    lexing += tick() - t0;
                    if p.batch() && !single {
                        let t1 = tick();
                        all.clear(&inputs[g[0]]);
                        for (&i, tokens) in g.iter().zip(&lists) {
                            all.push(&inputs[i], tokens);
                        }
                        let t = all.tape();
                        let t2 = tick();
                        copies += t2 - t1;
                        let ok = p.parse(&t, &mut wide);
                        cycles += tick() - t2;
                        if ok {
                            continue;
                        }
                        apart[at] += 1;
                    }
                    let pads: Vec<Vec<u8>> = lists[..g.len()].iter().map(pad_kinds).collect();
                    for ((&i, tokens), pad) in g.iter().zip(&lists).zip(&pads) {
                        let t = tape(&inputs[i], tokens, pad);
                        let t2 = tick();
                        assert!(std::hint::black_box(p.parse(&t, &mut out)));
                        cycles += tick() - t2;
                    }
                }
                samples[at].push(cycles);
                samples[count].push(lexing);
                if copies != 0 {
                    gather.push(copies);
                }
            }
        }
        gather.sort();
        let copies = gather.get(gather.len() / 2).map_or(0.0, |&c| c as f64 * ratio / total as f64);
        println!("copying files to one tape: {copies:.2} cycles per token, not in the times; groups parsed file by file: {apart:?}");
    }
    for _ in 0..if batch > 0 { 0 } else { rounds } {
        for (at, p) in parsers.iter_mut().enumerate() {
            let (mut cycles, mut lexing) = (0u64, 0u64);
            let mut before: Option<(&Input, Tokens)> = None;
            for input in &inputs {
                let t0 = tick();
                lex(input, &mut tokens);
                let t1 = tick();
                let pad = pad_kinds(&tokens);
                let t = tape(input, &tokens, &pad);
                match warm.as_str() {
                    "mem" => {
                        let mut x = 0u32;
                        for i in (0..t.n).step_by(16) {
                            x = x.wrapping_add(t.kinds[i] as u32 + out.role[i] as u32 + out.link[i]);
                            out.link[i] = x;
                        }
                        std::hint::black_box(x);
                        if let Some((d, l)) = p.lanes() {
                            for i in (0..t.n).step_by(64) {
                                // SAFETY: both lanes cover all tokens.
                                std::hint::black_box(unsafe { *d.add(i) as u32 + *l.add(i) as u32 });
                            }
                        }
                    }
                    "run" => {
                        std::hint::black_box(p.parse(&t, &mut out));
                    }
                    "code" => {
                        if let Some((input, tokens)) = &before {
                            let pad = pad_kinds(tokens);
                            std::hint::black_box(p.parse(&tape(input, tokens, &pad), &mut out));
                        }
                    }
                    _ => {}
                }
                let t2 = tick();
                std::hint::black_box(p.parse(&t, &mut out));
                cycles += tick() - t2;
                lexing += t1 - t0;
                if warm == "code" {
                    let old = before.take().map_or_else(Tokens::new, |b| b.1);
                    before = Some((input, std::mem::replace(&mut tokens, old)));
                }
            }
            samples[at].push(cycles);
            samples[count].push(lexing);
        }
    }
    let per = |x: u64| x as f64 * ratio / total as f64;
    // Paired per round against the first parser: immune to frequency drift, which moves both.
    let speed: Vec<(f64, f64, f64)> = samples
        .iter()
        .take(count)
        .map(|v| {
            let mut q: Vec<f64> = samples[0].iter().zip(v).map(|(a, b)| *a as f64 / *b as f64).collect();
            q.sort_by(f64::total_cmp);
            (q[q.len() / 2], q[q.len() / 10], q[q.len() - 1 - q.len() / 10])
        })
        .collect();
    let r: Vec<_> = samples
        .iter_mut()
        .map(|v| {
            v.sort();
            (per(v[v.len() / 2]), per(v[0]), per(v[v.len() - 1]))
        })
        .collect();
    let names = parsers.iter().map(|p| p.name()).chain(["lexer"]);
    println!("{:<10} {:>8} {:>8} {:>8}   {:>17}   {:>10}", "", "cyc/tok", "min", "max", "speed (10%-90%)", "with lexer");
    for (at, (name, (med, lo, hi))) in names.zip(&r).enumerate() {
        let s = speed.get(at).map_or(String::new(), |(m, a, b)| format!("{m:.2} ({a:.2}-{b:.2})"));
        println!("{name:<10} {med:>8.2} {lo:>8.2} {hi:>8.2}   {s:>17}   {:>10.2}", r[count].0 + if name == "lexer" { 0.0 } else { *med });
    }
    let Ok(which) = std::env::var("PASSES") else { return };
    for p in parsers.iter_mut().filter(|p| which.split(',').any(|w| w == p.name())) {
        let passes = p.passes();
        let mut best = vec![Vec::new(); passes.len()];
        for _ in 0..rounds {
            let mut sum = vec![0u64; passes.len()];
            for input in &inputs {
                lex(input, &mut tokens);
                let pad = pad_kinds(&tokens);
                let t = tape(input, &tokens, &pad);
                let mut last = 0;
                p.parse_timed(&t, &mut out, &mut |i| {
                    let now = tick();
                    if i > 0 {
                        sum[i - 1] += now - last;
                    }
                    last = tick();
                });
            }
            for (b, s) in best.iter_mut().zip(sum) {
                b.push(s);
            }
        }
        println!("passes of {}:", p.name());
        for (name, v) in passes.iter().zip(&mut best) {
            v.sort();
            println!("   {name:<12} {:>6.2}", per(v[v.len() / 2]));
        }
    }
}
