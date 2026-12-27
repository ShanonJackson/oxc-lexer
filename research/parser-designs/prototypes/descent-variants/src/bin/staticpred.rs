//! `staticpred <u16 sequence>`: how often the next step of the parser is guessed right by a fixed table made from another part of the corpus,
//! with the current step and up to four before it as context, against what a predictor does that remembers the last target.
//! Trains on one half, tests on the other, both ways.
use std::collections::HashMap;

fn main() {
    let f = std::env::args().nth(1).unwrap();
    let b = std::fs::read(f).unwrap();
    let s: Vec<u16> = b.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect();
    let n = s.len();
    let halves = [(&s[..n / 2], &s[n / 2..]), (&s[n / 2..], &s[..n / 2])];
    let key = |s: &[u16], i: usize, k: usize| (0..k).fold(0u64, |a, j| a << 12 | s[i - j] as u64 + 1);
    println!("{} steps", n);
    // Dynamic: last target by site, by site and the step before
    for k in 1..=4 {
        let mut miss = 0u64;
        let mut miss2 = 0u64;
        for (_, test) in halves {
            let mut last: HashMap<u64, u16> = HashMap::new();
            let mut conf: HashMap<u64, (u16, u8)> = HashMap::new();
            for i in 4..test.len() - 1 {
                let c = key(test, i, k);
                let t = test[i + 1];
                if last.insert(c, t) != Some(t) {
                    miss += 1;
                }
                // with two bits of hysteresis
                let e = conf.entry(c).or_insert((t, 0));
                if e.0 != t {
                    miss2 += 1;
                    if e.1 == 0 { *e = (t, 1) } else { e.1 -= 1 }
                } else if e.1 < 3 {
                    e.1 += 1
                }
            }
        }
        println!("last target, {k} steps of context: {:.4}; with hysteresis {:.4}", miss as f64 / n as f64, miss2 as f64 / n as f64);
    }
    // Static
    for limit in [100usize, 300, 1000, 3000, 10000, usize::MAX] {
        let mut line = format!("at most {limit:>8} contexts beyond the first order:");
        for order in 1..=5usize {
            let mut miss = 0u64;
            let mut used = 0;
            for (train, test) in halves {
                let mut count: Vec<HashMap<u64, HashMap<u16, u32>>> = vec![HashMap::new(); order];
                for i in 4..train.len() - 1 {
                    for k in 1..=order {
                        *count[k - 1].entry(key(train, i, k)).or_default().entry(train[i + 1]).or_insert(0) += 1;
                    }
                }
                let best: Vec<HashMap<u64, (u16, u32)>> = count.iter().map(|m| m.iter().map(|(c, t)| (*c, t.iter().map(|(a, b)| (*a, *b)).max_by_key(|x| (x.1, x.0)).unwrap())).collect()).collect();
                // Gain of each longer context over the next shorter one
                let mut pick: Vec<(u32, usize, u64)> = Vec::new();
                for k in 2..=order {
                    for (c, (t, hit)) in &best[k - 1] {
                        let short = c >> 12 & 0;
                        let _ = short;
                        // the shorter context drops the oldest step, which is in the lowest bits
                        let c1 = c >> 12;
                        let (t1, _) = best[k - 2][&c1];
                        if t1 != *t {
                            let other = count[k - 1][c].get(&t1).copied().unwrap_or(0);
                            if hit - other >= 3 {
                                pick.push((hit - other, k, *c));
                            }
                        }
                    }
                }
                pick.sort_unstable_by(|a, b| b.cmp(a));
                pick.truncate(limit);
                used += pick.len();
                let chosen: Vec<HashMap<u64, u16>> = (1..=order).map(|k| pick.iter().filter(|p| p.1 == k).map(|p| (p.2, best[k - 1][&p.2].0)).collect()).collect();
                for i in 4..test.len() - 1 {
                    let mut guess = best[0].get(&key(test, i, 1)).map_or(u16::MAX, |x| x.0);
                    for k in 2..=order {
                        if let Some(t) = chosen[k - 1].get(&key(test, i, k)) {
                            guess = *t;
                        }
                    }
                    if guess != test[i + 1] {
                        miss += 1;
                    }
                }
            }
            line += &format!("  {order}: {:.4} ({})", miss as f64 / n as f64, used / 2);
        }
        println!("{line}");
    }
}
