//! What is missing in a dictionary trained on other packages? `missing <rule file> <entries> <test>... -- <training roots>...`
use lab::auto::Auto;
use lab::corp::{Text, read, sample};
use lab::cutrule::*;
use lab::input::collect;
use lab::vpa::classes::CLASSES;
use std::collections::{HashMap, HashSet};
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let at = args.iter().position(|a| a == "--").unwrap();
    let rule = Rule::read(&args[0]);
    let size: usize = args[1].parse().unwrap();
    let train = sample(&args[at + 1..], 20000, |_| false);
    let mut map: HashMap<(u64, u16), u32> = HashMap::new();
    let mut words: HashMap<u64, u32> = HashMap::new();
    for f in &train {
        let mut i = 0;
        while i < f.class.len() {
            let (l, ok) = rule.len(&f.class, i);
            if ok {
                *map.entry((key(&f.class, i, l), f.state[i])).or_default() += 1;
                *words.entry(key(&f.class, i, l)).or_default() += 1;
            }
            i += l;
        }
    }
    let mut v: Vec<(u32, (u64, u16))> = map.into_iter().map(|(k, n)| (n, k)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    let dict: HashSet<(u64, u16)> = v.iter().take(size).map(|x| x.1).collect();
    let all: HashSet<(u64, u16)> = v.iter().map(|x| x.1).collect();
    drop(train);
    let mut auto = Auto::default();
    let mut paths = collect(args[2..at].iter().cloned());
    paths.sort();
    let test: Vec<Text> = paths.iter().filter_map(|p| read(&mut auto, p, 0, usize::MAX)).collect();
    let toks: usize = test.iter().map(|f| f.class.len()).sum();
    let name = |c: u8| CLASSES.iter().find(|x| x.1 == c).map_or("?", |x| x.0);
    let show = |mut k: u64| {
        let mut s = String::new();
        while k != 0 { s += name(k as u8 & 0x7F); s += " "; k >>= 8; }
        s
    };
    let (mut steps, mut not, mut never, mut unknown) = (0usize, 0usize, 0usize, 0usize);
    let mut miss: HashMap<(u64, u16), usize> = HashMap::new();
    let mut by_file: Vec<(usize, usize, &str)> = Vec::new();
    for f in &test {
        let mut i = 0;
        let mut here = 0;
        while i < f.class.len() {
            let (l, _) = rule.len(&f.class, i);
            let k = (key(&f.class, i, l), f.state[i]);
            steps += 1;
            if !dict.contains(&k) {
                not += 1;
                here += 1;
                never += !all.contains(&k) as usize;
                unknown += !words.contains_key(&k.0) as usize;
                *miss.entry(k).or_default() += 1;
            }
            i += l;
        }
        by_file.push((here, f.class.len(), &f.name));
    }
    println!("{toks} tokens, {steps} steps; not in the best {size}: {:.2}%; pair never seen in training: {:.2}%; word never seen: {:.2}%", 100.0 * not as f64 / steps as f64, 100.0 * never as f64 / steps as f64, 100.0 * unknown as f64 / steps as f64);
    let mut m: Vec<_> = miss.iter().map(|(k, n)| (*n, *k)).collect();
    m.sort_unstable_by(|a, b| b.cmp(a));
    println!("{} different pairs missing", m.len());
    for (n, (k, s)) in m.iter().take(70) {
        println!("{n:>7} {}{}{}  in state {s}: {}", if all.contains(&(*k, *s)) { "known " } else { "      " }, if words.contains_key(k) { "word  " } else { "      " }, show(*k), auto.machine().path[*s as usize]);
    }
    by_file.sort_unstable_by(|a, b| b.cmp(a));
    for (h, n, f) in by_file.iter().take(25) { println!("{h:>7} misses {n:>8} tokens {:>6.1} per 1000  {}", 1e3 * *h as f64 / *n as f64, f.rsplit("corpus/").next().unwrap()); }
}
