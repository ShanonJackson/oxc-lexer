//! `evpairs <files>`: pairs of adjacent events in what `ri` jumps on. SAVE=<file> writes them by frequency; PAIRS=<file> N=<n>
//! simulates jumps on the first n of them, else on all.
use lab::input::{collect, load};
use lab::parsers::{Parser, all};
use lab::predict::Model;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::HashMap;

fn env(n: &str, d: usize) -> usize { std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d) }
fn main() {
    let every = env("EVERY", 8);
    let mut tokens = Tokens::new();
    let mut ri = lab::ri::Ri::default();
    let mut rd = all().into_iter().find(|p| p.name() == "rd").unwrap();
    let list: Vec<usize> = std::env::var("PAIRS").ok().map(|f| std::fs::read_to_string(f).unwrap().lines().filter_map(|l| {
        let mut w = l.split_whitespace();
        Some(usize::from_str_radix(w.next()?, 16).ok()? << 8 | usize::from_str_radix(w.next()?, 16).ok()?)
    }).collect()).unwrap_or_default();
    let ns: Vec<usize> = if list.is_empty() { vec![0, 65536] } else { vec![0, 20, 40, 60, 80, 100, 130, 160, 200, 300] };
    let sets: Vec<Vec<bool>> = ns.iter().map(|&n| {
        let mut t = vec![list.is_empty() && n > 0; 65536];
        for &x in list.iter().take(n) { t[x] = true }
        t
    }).collect();
    let mut m: Vec<[Model; 2]> = ns.iter().map(|_| [Model::new(false), Model::new(true)]).collect();
    let mut miss = vec![[0u64; 2]; ns.len()];
    let mut jumps = vec![0u64; ns.len()];
    let mut used = HashMap::<usize, u64>::new();
    let mut single = vec![0u64; 256];
    let mut total = 0u64;
    for f in collect(std::env::args().skip(1)).iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut z = Out::with_len(t.n);
        if t.n < 8 || !rd.parse(&t, &mut z) { continue }
        ri.trace.clear();
        assert!(ri.parse(&t, &mut z).is_ok());
        total += t.n as u64;
        let tr = &ri.trace;
        for x in tr { single[x.1 as u8 as usize] += 1 }
        for (d, set) in sets.iter().enumerate() {
            let (mut i, mut at) = (0, 0x1000u64);
            while i < tr.len() {
                let mut s = 0x100 + tr[i].1 as u8 as usize;
                let mut k = 1;
                if i + 1 < tr.len() && tr[i + 1].0 == tr[i].0 + 1 {
                    let pair = (tr[i].1 as u8 as usize) << 8 | tr[i + 1].1 as u8 as usize;
                    if set[pair] {
                        s = 0x10000 + pair;
                        k = 2;
                        if d + 1 == sets.len() { *used.entry(pair).or_default() += 1 }
                    }
                }
                let to = 0x10_0000 + ((s as u64).wrapping_mul(0x9E3779B97F4A7C15) >> 44 << 5);
                jumps[d] += 1;
                for w in 0..2 { miss[d][w] += m[d][w].jump(at, to) as u64 }
                at = to + 0x33;
                i += k;
            }
        }
    }
    let p = |x: u64| 100.0 * x as f64 / total as f64;
    println!("{total} tokens");
    for (d, n) in ns.iter().enumerate() { println!("{n:6} pairs: jumps {:6.2}  mispredicted glc {:5.2} big {:5.2}", p(jumps[d]), p(miss[d][0]), p(miss[d][1])) }
    let mut o: Vec<usize> = (0..256).collect();
    o.sort_by_key(|&r| std::cmp::Reverse(single[r]));
    println!("{}", o.iter().take(56).map(|&r| format!("{r:02x} {:.2}", p(single[r]))).collect::<Vec<_>>().join(", "));
    let mut v: Vec<_> = used.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    if let Ok(f) = std::env::var("SAVE") {
        std::fs::write(f, v.iter().map(|(x, k)| format!("{:02x} {:02x} {k}\n", x >> 8, x & 255)).collect::<String>()).unwrap();
    }
    println!("{}", v.iter().take(100).map(|(x, k)| format!("{:02x}{:02x} {:.2}", x >> 8, x & 255, p(*k))).collect::<Vec<_>>().join(", "));
}
