//! The dictionary as a direct-mapped table: how often does a word of unseen code miss, with a table that is fixed and
//! with one that learns? `sim <rule file> <test>... -- <training roots>...`
use lab::auto::Auto;
use lab::corp::{Text, read, sample};
use lab::cutrule::*;
use lab::input::collect;
use std::collections::HashMap;
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = |n: &str, d: f64| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let at = args.iter().position(|a| a == "--").unwrap();
    let rule = Rule::read(&args[0]);
    let train = sample(&args[at + 1..], env("LIMIT", 20000.0) as usize, |_| false);
    let mut map: HashMap<(u64, u16), u32> = HashMap::new();
    for f in &train {
        let mut i = 0;
        while i < f.class.len() {
            let (l, ok) = rule.len(&f.class, i);
            if ok { *map.entry((key(&f.class, i, l), f.state[i] * 12)).or_default() += 1; }
            i += l;
        }
    }
    let mut v: Vec<(u32, (u64, u16))> = map.into_iter().map(|(k, n)| (n, k)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    println!("training {} tokens, {} pairs of word and state", train.iter().map(|f| f.class.len()).sum::<usize>(), v.len());
    drop(train);
    let mut auto = Auto::default();
    let mut paths = collect(args[1..at].iter().cloned());
    paths.sort();
    let part = env("PART", 1.0) as usize;
    let test: Vec<Text> = paths.iter().step_by(part).filter_map(|p| read(&mut auto, p, 0, usize::MAX)).collect();
    let toks: usize = test.iter().map(|f| f.class.len()).sum();
    println!("test {toks} tokens in {} files", test.len());
    for bits in [11, 12, 13, 14, 15] {
        let mut table = vec![(0u64, 0u16); 1 << bits];
        let mut placed = 0;
        for (_, (k, s)) in &v {
            let e = &mut table[slot(*s, *k, bits)];
            if e.0 == 0 { *e = (*k, *s); placed += 1; }
        }
        for learn in [false, true] {
            let mut t = table.clone();
            let (mut steps, mut lost, mut lost_tokens, mut never) = (0usize, 0usize, 0usize, 0usize);
            for f in &test {
                let mut i = 0;
                while i < f.class.len() {
                    let (l, ok) = rule.len(&f.class, i);
                    let (k, s) = (key(&f.class, i, l), f.state[i] * 12);
                    let e = &mut t[slot(s, k, bits)];
                    if *e != (k, s) || !ok {
                        lost += 1;
                        lost_tokens += l;
                        never += !ok as usize;
                        if learn && ok { *e = (k, s); }
                    }
                    i += l;
                    steps += 1;
                }
            }
            println!("{:>6} slots, {placed:>6} filled, {}: {:.3} tokens a step, {:.3}% of steps missed ({:.3}% never fit), {:.2} misses and {:.2} tokens in them per 1000 tokens",
                1 << bits, if learn { "learning" } else { "fixed   " }, toks as f64 / steps as f64, 100.0 * lost as f64 / steps as f64, 100.0 * never as f64 / steps as f64,
                1e3 * lost as f64 / toks as f64, 1e3 * lost_tokens as f64 / toks as f64);
        }
    }
}
