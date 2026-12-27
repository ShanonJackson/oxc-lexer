//! `kseq <out prefix> <files>`: the steps of `rk` as they would be if the jump looked at two events at once (`pair codes`), for `dispatch16`.
//! One file per N, the number of (step, place, next event) that have a step of their own. Chosen on the first half of the files.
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
            all.push((id, places.get(&tab).copied().unwrap_or(99), a, b, next));
        }
    }
    let is = |id: u16, list: &[&str]| list.iter().any(|x| step_names[id as usize].starts_with(x));
    let closer = |id: u16| is(id, &["close", "body_end"]);
    // What can follow a closer whatever is around it
    let generic = |id: u16| is(id, &["semicolon", "close", "call_open", "index_open", "dot", "infix", "question", "assign", "tagged"]);
    // Steps that are not about an event of their own cannot be aimed at
    let inner = |id: u16| is(id, &["unwind", "body_end", "enter", "leave", "done", "other", "declarator_rare", "member_rare", "assign_rare_x"]);
    let key = |x: &(u16, u8, u8, u8, u8)| (x.0, if closer(x.0) { 99 } else { x.1 }, x.3);
    let half = all.len() / 2;
    let mut count = HashMap::<(u16, u8, u8), u64>::new();
    for i in 0..half - 1 {
        let (x, y) = (&all[i], &all[i + 1]);
        if inner(x.0) { continue }
        if x.4 == 1 && !inner(y.0) && (!closer(x.0) || generic(y.0)) { *count.entry(key(x)).or_default() += 1 }
    }
    let mut top: Vec<_> = count.iter().map(|(k, v)| (*v, *k)).collect();
    top.sort_by(|a, b| b.cmp(a));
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
            if !inner(x.0) {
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
            let l = dense.len() as u16;
            let d = *dense.entry(x).or_insert(l);
            bytes.extend(d.to_le_bytes());
        }
        let per = (all.len() - half) as f64 / second as f64;
        std::fs::write(format!("{out}.{n}.u16"), &bytes).unwrap();
        println!("{n:4} pairs: {} sorts, second half {second} jumps, {per:.4} steps per jump, {:.4} jumps per token", dense.len(), r.len() as f64 / total as f64);
    }
}
