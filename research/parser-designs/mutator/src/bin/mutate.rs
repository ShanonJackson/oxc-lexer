//! `mutate <parser> <seconds> <seed> <file or directory>...`: mutants of statements cut from these files and of the cases in
//! cases/*.txt; compares the parser's verdict and tree with recursive descent and with oxc_parser. MODE=js|jsx|ts|tsx|dts.
//! WALK=1 continues from accepted mutants (a random walk through the accepted set).
//! SWAP=1: most mutants are programs with a balanced piece of another one in them (`mutate` alone rarely combines whole constructs).
//! Environment: MAX (tokens per seed, 60), PER_FILE (6), FILES (400), SHOW (40), REF=rd|oxc|both, NOOXC=1.
use std::collections::HashMap;
use std::time::Instant;

use mutator::*;

fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|c| c.parse().ok()).unwrap_or(default)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let secs: f64 = a[2].parse().unwrap();
    let mut rng = Rng(a.get(3).and_then(|s| s.parse::<u64>().ok()).unwrap_or(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut p = parsers().into_iter().find(|p| p.name() == a[1]).expect("unknown parser");
    p.reserve(SIZE);
    let mut h = Harness::default();
    let mut texts = Texts::default();
    let m = mode();
    // SAFETY: nothing else runs yet.
    unsafe { std::env::set_var("EXT", if m.ts { "ts" } else { "js" }) };
    let mut files = automaton::input::collect(a.iter().skip(4).cloned());
    files.retain(|f| match (f.contains(".d."), f.ends_with(".tsx")) {
        (true, _) => m.dts,
        (_, true) => m.ts && m.jsx,
        _ => !m.dts && (!m.ts || !m.jsx),
    });
    for i in (1..files.len()).rev() {
        let j = rng.below(i + 1);
        files.swap(i, j);
    }
    files.truncate(env("FILES", 400));
    let start = Instant::now();
    let mut seeds = seeds(&mut h, files, env("MAX", 60), env("PER_FILE", 6), &mut rng, &mut texts);
    let from_corpus = seeds.len();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/cases");
    let mut hand = 0;
    if let Ok(d) = std::fs::read_dir(dir) {
        for f in d {
            for line in std::fs::read_to_string(f.unwrap().path()).unwrap().lines() {
                let line = line.replace("\\n", "\n");
                if line.trim().is_empty() || line.starts_with("//#") {
                    continue;
                }
                for module in [false, true] {
                    if let Some(x) = split(&mut h, &line, module, &mut texts) {
                        seeds.push((x, module));
                        hand += 1;
                    }
                }
            }
        }
    }
    let more = [TOKENS, if m.ts { TYPES } else { &[] }, if m.ts { TYPES } else { &[] }, if m.jsx { TAGS } else { &[] }];
    let pool: Vec<u32> = more.iter().copied().flatten().map(|t| texts.add(t)).collect();
    let simple: Vec<u32> = ["a", "1", ";"].iter().map(|t| texts.add(t)).collect();
    println!("{from_corpus} seeds from the corpus, {hand} by hand ({:.1} s)", start.elapsed().as_secs_f64());

    let use_oxc = env("NOOXC", 0) == 0;
    let walk = env("WALK", 0) != 0;
    let swap = env("SWAP", 0) != 0;
    let class = classes(&texts);
    let (mut tried, mut lexed, mut rd_bad, mut oxc_bad, mut both_ok, mut took, mut refused_valid) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut false_accepts = [0usize; 4];
    let mut found: HashMap<(usize, String), (usize, String, String)> = HashMap::new();
    let mut bytes = Vec::new();
    let mut current = seeds.clone();
    let start = Instant::now();
    watchdog();
    'outer: loop {
        for at in 0..current.len() {
            if tried % 256 == 0 && start.elapsed().as_secs_f64() > secs {
                break 'outer;
            }
            let donor = rng.below(current.len());
            let q = if swap && rng.chance(80) {
                let q = recombine(&current[at].0, &current[donor].0, &class, &mut rng);
                if rng.chance(15) { mutate(&q, &current[at].0, &pool, &mut rng) } else { q }
            } else {
                mutate(&current[at].0, &current[donor].0, &pool, &mut rng)
            };
            let module = current[at].1;
            tried += 1;
            if q.is_empty() || q.len() > 400 {
                continue;
            }
            render(&q, &texts, &mut bytes);
            if !h.lex(&bytes, module) {
                continue;
            }
            lexed += 1;
            let rd = h.rd().is_ok();
            rd_bad += !rd as usize;
            let v = h.run_on_garbage(p.as_mut(), rng.next());
            took += v as usize;
            let oxc = if use_oxc { h.oxc().is_none() } else { rd };
            oxc_bad += !oxc as usize;
            both_ok += (rd && oxc) as usize;
            refused_valid += (rd && oxc && !v) as usize;
            if v && rd && oxc && walk && q.len() <= 120 {
                current[at] = (q.clone(), module);
            }
            // One in 16 refusals of valid programs is worth a look.
            if !v && !(rd && oxc && tried % 16 == 0) {
                continue;
            }
            let kind = if !v {
                3
            } else if !rd {
                0
            } else if !oxc {
                1
            } else if h.difference(p.as_ref()).is_some() {
                2
            } else {
                continue;
            };
            false_accepts[kind] += 1;
            if found.len() < 3000 {
                let mut bad = |q: &Prog| {
                    render(q, &texts, &mut bytes);
                    if !h.lex(&bytes, module) || h.run_on_garbage(p.as_mut(), 0x5DEE_CE66_D1CE_4E5B) == (kind == 3) {
                        return false;
                    }
                    let rd = h.rd().is_ok();
                    match kind {
                        0 => !rd,
                        1 => rd && h.oxc().is_some(),
                        3 => rd && h.oxc().is_none(),
                        _ => rd && h.difference(p.as_ref()).is_some() && h.oxc().is_none(),
                    }
                };
                let m = minimise(&q, &simple, &mut bad);
                let text = show(&m, &texts);
                render(&m, &texts, &mut bytes);
                h.lex(&bytes, module);
                let why = h.oxc().unwrap_or_else(|| "accepted by oxc".into());
                let e = found.entry((kind, text)).or_insert((0, why, if module { "module".into() } else { "script".into() }));
                e.0 += 1;
            }
        }
        if walk {
            // Restart a part of the walkers, so that the population stays near real code.
            for at in 0..current.len() {
                if rng.chance(2) {
                    current[at] = seeds[at].clone();
                }
            }
        }
    }
    println!(
        "{tried} mutants, {lexed} without lexer errors, {rd_bad} refused by rd, {oxc_bad} refused by oxc_parser, {both_ok} valid; {} accepts {took}, refuses {refused_valid} valid",
        a[1]
    );
    println!("accepted by {} but not by rd: {}; not by oxc_parser only: {}; other tree: {}", a[1], false_accepts[0], false_accepts[1], false_accepts[2]);
    let mut v: Vec<_> = found.into_iter().collect();
    v.sort_by_key(|((c, t), n)| (*c, std::cmp::Reverse(n.0), t.len()));
    let show = env("SHOW", 40);
    for c in 0..4 {
        println!("--- {}", ["rd refuses", "only oxc_parser refuses", "different tree", "valid but refused"][c]);
        for ((_, text), (n, why, m)) in v.iter().filter(|((k, _), _)| *k == c).take(show) {
            println!("{n:>6} {m} {text}    [{why}]");
        }
    }
}
