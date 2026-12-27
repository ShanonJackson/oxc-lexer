//! `kseq2 <out prefix> <files>`: like `kseq`, but only pairs that a cheap first pass can see: at most one token between the two events, the
//! first event of one of ROWS classes, the second (with or without an operand in front) of one of COLS.
use lab::input::{collect, load};
use lab::rk::Rk;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::HashMap;

fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(1usize);
    let ns: Vec<usize> = std::env::var("N").unwrap_or("0 30 60 100 150 250 400".into()).split_whitespace().map(|x| x.parse().unwrap()).collect();
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap();
    // address of a step relative to main -> name
    let names: HashMap<i64, String> = std::fs::read_to_string(std::env::var("NAMES").unwrap()).unwrap().lines().map(|l| {
        let (a, b) = l.split_once(' ').unwrap();
        (i64::from_str_radix(a, 16).unwrap(), b.to_string())
    }).collect();
    let base = main as fn() as usize as i64;
    let mut tokens = Tokens::new();
    let mut rk = Rk::default();
    // (step, place, event, next event, how far the next step is)
    let mut all: Vec<(u16, u8, u8, u8, u8)> = Vec::new();
    let rows: usize = std::env::var("ROWS").ok().and_then(|c| c.parse().ok()).unwrap_or(8);
    let cols: usize = std::env::var("COLS").ok().and_then(|c| c.parse().ok()).unwrap_or(16);
    let reach: u32 = std::env::var("REACH").ok().and_then(|c| c.parse().ok()).unwrap_or(2);
    let mut steps = HashMap::<usize, u16>::new();
    let mut step_names = Vec::<String>::new();
    let places: HashMap<usize, u8> = Rk::places().into_iter().enumerate().map(|(i, x)| (x.0, i as u8)).collect();
    let mut total = 0;
    for f in collect(args).iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut z = Out::with_len(t.n);
        rk.trace.clear();
        assert!(rk.parse(&t, &mut z).is_ok());
        total += t.n;
        let e = rk.events();
        let tr = &rk.trace;
        for i in 0..tr.len() {
            let (step, tab, ev) = tr[i];
            let id = *steps.entry(step).or_insert_with(|| {
                step_names.push(names.get(&(step as i64 - base)).cloned().unwrap_or("?".into()));
                step_names.len() as u16 - 1
            });
            let ev = ev as usize;
            let next = tr.get(i + 1).map_or(9, |n| (n.2 as usize).wrapping_sub(ev).min(9) as u8);
            let (a, b) = if ev + 1 < e.len() { (e[ev], e[ev + 1]) } else { (0, 0) };
            // 100 is added if the pair cannot be seen
            let far = if ev + 1 < e.len() && rk.at(ev + 1) - rk.at(ev) <= reach { 0 } else { 100 };
            all.push((id, places.get(&tab).copied().unwrap_or(99), a, b, next + far));
        }
    }
    // CLONES=1: every step in as many copies as there are places or steps before it, for `dispatch16`
    if std::env::var("CLONES").is_ok() {
        let max = 2000;
        for (name, how) in [("step", 0), ("place", 1), ("prev", 2), ("place_prev", 3), ("event", 4), ("place_next", 5)] {
            let mut count = HashMap::<u64, u64>::new();
            let key = |i: usize| {
                let (x, before) = (&all[i], &all[i.max(1) - 1]);
                x.0 as u64 | match how {
                    0 => 0,
                    1 => (x.1 as u64 + 1) << 16,
                    2 => (before.0 as u64 + 1) << 32,
                    3 => (x.1 as u64 + 1) << 16 | (before.0 as u64 + 1) << 32,
                    4 => (before.2 as u64 + 1) << 32,
                    _ => (x.1 as u64 + 1) << 16 | (all[(i + 1).min(all.len() - 1)].1 as u64 + 1) << 48,
                }
            };
            for i in 0..all.len() {
                *count.entry(key(i)).or_default() += 1;
            }
            let mut top: Vec<_> = count.iter().map(|(k, n)| (*n, *k)).collect();
            top.sort_unstable_by(|a, b| b.cmp(a));
            for many in [150, 300, 1000, max - 100] {
                let ids: HashMap<u64, u16> = top.iter().take(many).enumerate().map(|(i, x)| (x.1, 100 + i as u16)).collect();
                let bytes: Vec<u8> = (0..all.len()).flat_map(|i| ids.get(&key(i)).copied().unwrap_or(all[i].0).to_le_bytes()).collect();
                std::fs::write(format!("{out}.{name}.{many}.u16"), &bytes).unwrap();
                println!("{name} {many}: {} kinds in all, {:.3} covered", top.len(), top.iter().take(many).map(|x| x.0).sum::<u64>() as f64 / all.len() as f64);
                if top.len() <= many { break }
            }
        }
        return;
    }
    let is = |id: u16, list: &[&str]| list.iter().any(|x| step_names[id as usize].starts_with(x));
    let closer = |id: u16| is(id, &["close", "body_end"]);
    // What can follow a closer whatever is around it
    let generic = |id: u16| is(id, &["semicolon", "close", "call_open", "index_open", "dot", "infix", "question", "assign", "tagged"]);
    // Steps that are not about an event of their own cannot be aimed at
    let inner = |id: u16| is(id, &["unwind", "body_end", "enter", "leave", "done", "other", "declarator_rare", "member_rare", "assign_rare_x"]);
    let key = |x: &(u16, u8, u8, u8, u8)| (x.0, if closer(x.0) { 99 } else { x.1 }, x.3);
    let half = all.len() / 2;
    // The classes that a pair code knows, chosen greedily
    let mut mass = HashMap::<(u8, u8), u64>::new();
    for i in 0..half - 1 {
        let (x, y) = (&all[i], &all[i + 1]);
        if !inner(x.0) && x.4 == 1 && !inner(y.0) && (!closer(x.0) || generic(y.0)) { *mass.entry((x.2 & 127, x.3)).or_default() += 1 }
    }
    let (mut rs, mut cs) = (Vec::<u8>::new(), Vec::<u8>::new());
    let value = |rs: &Vec<u8>, cs: &Vec<u8>| mass.iter().filter(|(k, _)| rs.contains(&k.0) && cs.contains(&k.1)).map(|x| *x.1).sum::<u64>();
    // Start with all columns, pick rows, then columns for them, and again
    cs.extend(0..=255u8);
    for _ in 0..4 {
        for (what, n) in [(0, rows), (1, cols)] {
            let mut new = Vec::new();
            for _ in 0..n {
                let best = (0..=255u8).filter(|x| !new.contains(x)).max_by_key(|&x| {
                    let one = vec![x];
                    if what == 0 { value(&one, &cs) } else { value(&rs, &one) }
                }).unwrap();
                new.push(best);
            }
            if what == 0 { rs = new } else { cs = new }
        }
    }
    let list = |v: &str| std::env::var(v).ok().map(|x| x.split_whitespace().map(|x| x.parse().unwrap()).collect::<Vec<u8>>());
    if let Some(x) = list("ROWLIST") { rs = x }
    if let Some(x) = list("COLLIST") { cs = x }
    println!("rows {rs:?} cols {cs:?}: {:.2}% of the steps, all pairs in reach {:.2}%", 100.0 * value(&rs, &cs) as f64 / half as f64, 100.0 * mass.values().sum::<u64>() as f64 / half as f64);
    let seen = |x: &(u16, u8, u8, u8, u8)| x.4 < 100 && rs.contains(&(x.2 & 127)) && cs.contains(&x.3);
    let mut count = HashMap::<(u16, u8, u8), u64>::new();
    for i in 0..half - 1 {
        let (x, y) = (&all[i], &all[i + 1]);
        if inner(x.0) { continue }
        if x.4 == 1 && seen(x) && !inner(y.0) && (!closer(x.0) || generic(y.0)) { *count.entry(key(x)).or_default() += 1 }
    }
    let mut top: Vec<_> = count.iter().map(|(k, v)| (*v, *k)).collect();
    top.sort_by(|a, b| b.cmp(a));
    if std::env::var("LIST").is_ok() {
        let mut names: Vec<_> = places.iter().collect();
        names.sort_by_key(|x| *x.1);
        let place_names: Vec<&str> = Rk::places().into_iter().map(|x| x.1).collect();
        for (n, k) in top.iter().take(180) {
            println!("PAIR {:.3} {} {} {}", 100.0 * *n as f64 / half as f64, step_names[k.0 as usize], place_names.get(k.1 as usize).unwrap_or(&"*"), k.2);
        }
    }
    println!("{total} tokens, {} steps, {} pairs", all.len(), top.len());
    for &n in &ns {
        let set: HashMap<(u16, u8, u8), u16> = top.iter().take(n).enumerate().map(|(i, x)| (x.1, 0x400 + i as u16)).collect();
        let mut r: Vec<u16> = Vec::new();
        let mut mid = 0;
        let mut i = 0;
        while i < all.len() {
            if i >= half && mid == 0 { mid = r.len() }
            let x = &all[i];
            let mut id = x.0;
            let mut take = 1;
            if !inner(x.0) && seen(x) {
                if let Some(&p) = set.get(&key(x)) {
                    id = p;
                    if x.4 == 1 && i + 1 < all.len() && !inner(all[i + 1].0) && (!closer(x.0) || generic(all[i + 1].0)) { take = 2 }
                }
            }
            r.push(id);
            i += take;
        }
        // Dense numbers
        let mut dense = HashMap::<u16, u16>::new();
        let mut bytes = Vec::with_capacity(r.len() * 2);
        let second = r.len() - mid;
        for &x in &r {
            // Pairs get numbers from 1024 on
            let l = dense.len() as u16 + if x >= 0x400 { 1024 } else { 0 };
            let d = *dense.entry(x).or_insert(l);
            bytes.extend(d.to_le_bytes());
        }
        let per = (all.len() - half) as f64 / second as f64;
        std::fs::write(format!("{out}.{n}.u16"), &bytes).unwrap();
        println!("{n:4} pairs: {} sorts, second half {second} jumps, {per:.4} steps per jump, {:.4} jumps per token", dense.len(), r.len() as f64 / total as f64);
    }
}
