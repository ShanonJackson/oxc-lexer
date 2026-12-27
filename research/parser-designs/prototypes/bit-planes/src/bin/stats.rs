//! Statistics behind the design: which brackets are leaves, how high frames are, how far operators reach.
use lab::input::{collect, load};
use lab::parsers::{Parser, V3};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::BTreeMap;

fn main() {
    let mut p = V3::default();
    let mut total = 0usize;
    let mut openers = 0usize;
    let mut leaf = 0usize;
    let mut by: BTreeMap<(&'static str, bool), usize> = BTreeMap::new();
    let mut height_hist = [0usize; 40];
    let mut leaf_len = [0usize; 40];
    let mut opd: BTreeMap<&'static str, [usize; 9]> = BTreeMap::new();
    let mut words = 0usize;
    let mut words_ev = [0usize; 65];
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < 8 { continue; }
        let mut o = Out::with_len(t.n);
        if !p.parse(&t, &mut o) { continue; }
        let depth = p.lanes().unwrap().0;
        let s = |i: usize| unsafe { *depth.add(i) } as i32;
        let before = |i: usize| unsafe { *depth.offset(i as isize - 1) } as i32;
        total += t.n;
        words += t.n / 64 + 1;
        let mut stack: Vec<(usize, usize, usize)> = Vec::new(); // opener, height of children, events inside
        let mut evw = 0;
        for i in 0..t.n {
            if i % 64 == 0 { words_ev[evw] += 1; evw = 0; }
            let d = s(i) - before(i);
            if d != 0 { evw += 1; }
            if d > 0 {
                openers += 1;
                stack.push((i, 0, 0));
            } else if d < 0 {
                let (op, h, _) = stack.pop().unwrap();
                let isleaf = h == 0;
                leaf += isleaf as usize;
                *by.entry((NAMES[NORM[o.role[op] as usize] as usize], isleaf)).or_default() += 1;
                height_hist[(h + 1).min(39)] += 1;
                if isleaf { leaf_len[(i - op).min(39)] += 1; }
                if let Some(x) = stack.last_mut() { x.1 = x.1.max(h + 1); x.2 += 1; }
            }
            let r = NORM[o.role[i] as usize];
            if matches!(r, BIN | ASSIGN | INIT | DEFAULT | FIELD | ARROW | UNARY | PREFIX | COND_C | YIELD | AWAIT) {
                let q = o.link[i] as usize;
                let e = opd.entry(NAMES[r as usize]).or_default();
                e[0] += 1;
                let dist = q - i;
                // all brackets inside the right side are leaves?
                let flat = (i + 1..q).all(|j| s(j) - before(i + 1) <= 1);
                let nobr = (i + 1..q).all(|j| s(j) == before(i + 1));
                if dist == 2 { e[1] += 1; }
                if dist == 3 { e[2] += 1; }
                if dist == 4 { e[3] += 1; }
                if nobr { e[4] += 1; }
                if nobr && dist <= 8 { e[5] += 1; }
                if flat { e[6] += 1; }
                if flat && dist <= 16 { e[7] += 1; }
                if dist > 32 { e[8] += 1; }
            }
        }
    }
    let pct = |x: usize, y: usize| 100.0 * x as f64 / y.max(1) as f64;
    println!("tokens {total}, openers {:.2}% of tokens, leaf {:.1}% of openers", pct(openers, total), pct(leaf, openers));
    println!("by role (per 1000 tokens, leaf / not leaf):");
    let mut names: Vec<&str> = by.keys().map(|k| k.0).collect();
    names.dedup();
    names.sort_by_key(|n| std::cmp::Reverse(by.get(&(*n, true)).unwrap_or(&0) + by.get(&(*n, false)).unwrap_or(&0)));
    for n in names {
        println!("   {n:<14} {:>7.2} {:>7.2}", 10.0 * pct(*by.get(&(n, true)).unwrap_or(&0), total), 10.0 * pct(*by.get(&(n, false)).unwrap_or(&0), total));
    }
    println!("height of frame, cumulative %: {}", (1..12).map(|h| format!("{h}:{:.1}", pct(height_hist[1..=h].iter().sum(), openers))).collect::<Vec<_>>().join(" "));
    println!("leaf length, cumulative % of leaves: {}", (1..20).map(|h| format!("{h}:{:.1}", pct(leaf_len[1..=h].iter().sum(), leaf))).collect::<Vec<_>>().join(" "));
    println!("operators per 1000 tokens; % with distance 2, 3, 4; no brackets inside, same and <= 8; only leaves inside, same and <= 16; > 32");
    let mut all = [0usize; 9];
    for (n, e) in &opd {
        for k in 0..9 { all[k] += e[k]; }
        println!("   {n:<10} {:>7.2} | {:>5.1} {:>5.1} {:>5.1} | {:>5.1} {:>5.1} | {:>5.1} {:>5.1} | {:>5.1}", 10.0 * pct(e[0], total), pct(e[1], e[0]), pct(e[2], e[0]), pct(e[3], e[0]), pct(e[4], e[0]), pct(e[5], e[0]), pct(e[6], e[0]), pct(e[7], e[0]), pct(e[8], e[0]));
    }
    let e = all;
    println!("   {:<10} {:>7.2} | {:>5.1} {:>5.1} {:>5.1} | {:>5.1} {:>5.1} | {:>5.1} {:>5.1} | {:>5.1}", "all", 10.0 * pct(e[0], total), pct(e[1], e[0]), pct(e[2], e[0]), pct(e[3], e[0]), pct(e[4], e[0]), pct(e[5], e[0]), pct(e[6], e[0]), pct(e[7], e[0]), pct(e[8], e[0]));
    let _ = words;
}
