//! `files <file or directory>...`: whole files through v5, rdt and oxc_parser, with all links and lanes. EXT=ts for TypeScript.
//! SHOW=<n> examples per kind (3); SECONDS=<n> stops early.
use generator::check::{Check, Lang, watch};
use std::collections::BTreeMap;

fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    let seconds: f64 = std::env::var("SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(55.0);
    watch(30);
    let mut found: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
    let mut checks: BTreeMap<String, Check> = BTreeMap::new();
    let (mut files, mut tokens, mut valid, mut both) = (0, 0, 0, 0);
    let start = std::time::Instant::now();
    let mut left = 0;
    for path in automaton::input::collect(std::env::args().skip(1)) {
        if start.elapsed().as_secs_f64() > seconds {
            left += 1;
            continue;
        }
        let x = automaton::input::load(&path);
        let lang = Lang { ts: x.ts, jsx: x.jsx, dts: x.dts, module: x.module };
        let c = checks.entry(lang.name()).or_insert_with(|| Check::new(lang));
        // Real files are nested deeper than damaged ones may be.
        c.limit = 10_000;
        for f in c.all(&x.bytes[..x.len]) {
            let e = found.entry(f.key).or_default();
            e.0 += 1;
            if e.1.len() < show {
                e.1.push(format!("{path}: {}", f.detail.chars().take(200).collect::<String>()));
            }
        }
        files += 1;
        tokens += c.text.n;
        valid += c.last.0 as usize;
        both += (c.last.0 && c.last.2) as usize;
        if c.last.0 && !c.last.2 {
            let e = found.entry("only oxc refuses".to_string()).or_default();
            e.0 += 1;
            if e.1.len() < show {
                e.1.push(format!("{path}: {}", c.ask_oxc().err().unwrap_or_default()));
            }
        }
    }
    println!("{files} files, {tokens} tokens; rdt accepts {valid}, rdt and oxc {both}; {left} files left out for time");
    for (k, (n, list)) in found {
        println!("{n:>6} {k}");
        for l in list {
            println!("         {l}");
        }
    }
}
