//! How often tokens need more than a table step: by role and reason, per 1000 tokens.
use lab::auto::Auto;
use lab::corp::read;
use lab::input::collect;
use lab::roles::NAMES;
use std::collections::BTreeMap;
fn main() {
    let mut auto = Auto::default();
    let mut m: BTreeMap<(u8, u8), usize> = BTreeMap::new();
    let mut n = 0;
    for p in collect(std::env::args().skip(1)) {
        if let Some(t) = read(&mut auto, &p, 0, usize::MAX) {
            n += t.raw.len();
            for r in t.raw {
                if (160..255).contains(&r) {
                    *m.entry(auto.machine().special[(r - 160) as usize]).or_default() += 1;
                }
            }
        }
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("{n} tokens, {:.2} special ones per 1000", v.iter().map(|x| x.1).sum::<usize>() as f64 * 1e3 / n as f64);
    for ((r, why), c) in v {
        println!("{:<16} {} {} {:.3}", NAMES[r as usize], if why & 1 != 0 { "asi" } else { "" }, if why & 2 != 0 { "check" } else { "" }, c as f64 * 1e3 / n as f64);
    }
}
