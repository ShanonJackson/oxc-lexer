//! How much of the automaton's table real files use. `hot <path>...`; TOP=<n> lists the busiest states.
use lab::auto::{Auto, entries, path};
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes::{CLASSES, COLS};
use oxc_lexer::Tokens;
use std::collections::HashMap;

fn main() {
    let mut auto = Auto::default();
    let mut all: HashMap<u32, u64> = HashMap::new();
    let mut total = 0u64;
    let (mut files, mut sums) = (0usize, [0usize; 6]);
    for p in collect(std::env::args().skip(1)) {
        let input = load(&p);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if auto.parse(&t, &mut out).is_err() {
            continue;
        }
        let v = entries(&auto, t.n);
        total += v.len() as u64;
        let mut one: HashMap<u32, u64> = HashMap::new();
        for e in &v {
            *one.entry(*e).or_default() += 1;
        }
        for (e, n) in &one {
            *all.entry(*e).or_default() += n;
        }
        if t.n > 3000 {
            files += 1;
            for (x, share) in [(0, 0.9), (1, 0.99), (2, 1.0)] {
                let (e, l) = cover(&one, share);
                sums[x] += e;
                sums[x + 3] += l;
            }
        }
    }
    let f = files.max(1);
    println!("{files} files over 3000 tokens: on average 90% of steps in {} entries ({} lines), 99% in {} ({}), all in {} ({})", sums[0] / f, sums[3] / f, sums[1] / f, sums[4] / f, sums[2] / f, sums[5] / f);
    for share in [0.5, 0.9, 0.99, 0.999, 1.0] {
        let (e, l) = cover(&all, share);
        println!("all files: {share} of steps in {e} entries, {l} cache lines");
    }
    let top: usize = std::env::var("TOP").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut states: HashMap<u32, u64> = HashMap::new();
    let mut classes: HashMap<u32, u64> = HashMap::new();
    for (e, n) in &all {
        *states.entry(e / COLS as u32).or_default() += n;
        *classes.entry(e % COLS as u32).or_default() += n;
    }
    let mut v: Vec<_> = states.iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("{} states used, half of the steps in {}", v.len(), {
        let (mut sum, mut k) = (0, 0);
        while sum * 2 < total {
            sum += v[k].1;
            k += 1;
        }
        k
    });
    let name = |x: u32| CLASSES.iter().find(|c| c.1 as u32 == x).map_or("?", |c| c.0);
    for (s, n) in v.iter().take(top) {
        let mut row: Vec<_> = all.iter().filter(|e| e.0 / COLS as u32 == **s).collect();
        row.sort_by_key(|x| std::cmp::Reverse(x.1));
        let row: Vec<_> = row.iter().take(9).map(|e| format!("{} {:.1}", name(e.0 % COLS as u32), *e.1 as f64 * 1000.0 / total as f64)).collect();
        println!("{s:>5} {:6.1}  {:<40} {}", **n as f64 * 1000.0 / total as f64, path(&auto, **s as usize).chars().rev().take(40).collect::<String>().chars().rev().collect::<String>(), row.join(", "));
    }
    if top > 0 {
        let mut v: Vec<_> = classes.iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!("per 1000 tokens: {}", v.iter().map(|(x, n)| format!("{} {:.1}", name(**x), **n as f64 * 1000.0 / total as f64)).collect::<Vec<_>>().join(", "));
    }
}

/// Entries, and cache lines, that hold `share` of the steps.
fn cover(m: &HashMap<u32, u64>, share: f64) -> (usize, usize) {
    let count = |m: &HashMap<u32, u64>| {
        let mut v: Vec<u64> = m.values().copied().collect();
        v.sort_by_key(|x| std::cmp::Reverse(*x));
        let total: u64 = v.iter().sum();
        let (mut sum, mut k) = (0, 0);
        while (sum as f64) < share * total as f64 && k < v.len() {
            sum += v[k];
            k += 1;
        }
        k
    };
    let mut lines: HashMap<u32, u64> = HashMap::new();
    for (e, n) in m {
        *lines.entry(e / 8).or_default() += n;
    }
    (count(m), count(&lines))
}
