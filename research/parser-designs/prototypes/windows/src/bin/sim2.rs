//! Two tables: words (without the state), and what a class of words does to a state. How much of unseen code is missing?
//! `sim2 <rule file> <words> <frames> <test>... -- <training roots>...`
use lab::auto::Auto;
use lab::corp::{read, sample};
use lab::cutrule::*;
use lab::input::collect;
use lab::roles::ERROR;
use lab::vpa::r#gen::Automaton;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
#[derive(Default)]
struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 { self.0 ^ self.0 >> 32 }
    fn write(&mut self, b: &[u8]) { for x in b { self.write_u64(*x as u64); } }
    fn write_u64(&mut self, x: u64) { self.0 = (self.0.rotate_left(23) ^ x).wrapping_mul(0x517c_c1b7_2722_0a95); }
}
type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;
/// What a word does from a state: the states of the frames it leaves open; roles come second.
fn run(m: &Automaton, s: usize, w: &[u8]) -> Option<(Vec<u16>, Vec<u8>)> {
    let mut stack = vec![s as u16];
    let mut roles = Vec::new();
    for &x in w {
        let e = m.steps[*stack.last()? as usize][x as usize];
        if e.role == ERROR { return None; }
        roles.push(e.role);
        if closer(x) { stack.pop(); }
        else if opener(x) { *stack.last_mut().unwrap() = e.cont; stack.push(e.next); }
        else { *stack.last_mut().unwrap() = e.next; }
    }
    Some((stack, roles))
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let at = args.iter().position(|a| a == "--").unwrap();
    let rule = Rule::read(&args[0]);
    let size: usize = args[1].parse().unwrap();
    let frames: usize = args[2].parse().unwrap();
    let train = sample(&args[at + 1..], 20000, |_| false);
    let mut words: Map<u64, u32> = Map::default();
    for f in &train {
        let mut i = 0;
        while i < f.class.len() {
            let (l, ok) = rule.len(&f.class, i);
            if ok { *words.entry(key(&f.class, i, l)).or_default() += 1; }
            i += l;
        }
    }
    let mut v: Vec<(u32, u64)> = words.into_iter().map(|(k, n)| (n, k)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    let auto = Auto::default();
    let m = auto.machine();
    let text = |mut k: u64| { let mut w = Vec::new(); while k != 0 { w.push(k as u8 & 0x7F); k >>= 8; } w };
    v.retain(|x| { let w = text(x.1); let d: i32 = w.iter().map(|&x| opener(x) as i32 - closer(x) as i32).sum(); d < frames as i32 });
    let known = v.len();
    v.truncate(size);
    let mut classes: HashMap<Vec<Option<(Vec<u16>, u8)>>, u32> = HashMap::new();
    let mut of: Map<u64, u32> = Map::default();
    let mut rows = 0;
    for (_, k) in &v {
        let w = text(*k);
        let mut variants: Vec<Vec<u8>> = Vec::new();
        let f: Vec<_> = (0..m.steps.len()).map(|s| run(m, s, &w).map(|(st, r)| {
            let i = variants.iter().position(|x| *x == r).unwrap_or_else(|| { variants.push(r); variants.len() - 1 });
            (st, i as u8)
        })).collect();
        rows += variants.len();
        let n = classes.len() as u32;
        of.insert(*k, *classes.entry(f).or_insert(n));
    }
    let mut pairs: Map<(u32, u16), u32> = Map::default();
    for f in &train {
        let mut i = 0;
        while i < f.class.len() {
            let (l, _) = rule.len(&f.class, i);
            if let Some(&c) = of.get(&key(&f.class, i, l)) { *pairs.entry((c, f.state[i])).or_default() += 1; }
            i += l;
        }
    }
    drop(train);
    let mut p: Vec<(u32, (u32, u16))> = pairs.into_iter().map(|(k, n)| (n, k)).collect();
    p.sort_unstable_by(|a, b| b.cmp(a));
    println!("{known} words known, the best {} kept: {} classes, {rows} rows of roles; {} pairs of class and state", v.len(), classes.len(), p.len());
    let mut auto = Auto::default();
    let mut paths = collect(args[3..at].iter().cloned());
    paths.sort();
    let limits = [4096usize, 8192, 12288, 16384, usize::MAX];
    let rank: Map<(u32, u16), usize> = p.iter().enumerate().map(|(i, x)| (x.1, i)).collect();
    let (mut steps, mut toks, mut lost, mut lost_tokens, mut full) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut lost_pair = [0usize; 5];
    let mut seen: Map<(u32, u16), u32> = Map::default();
    let mut fresh = 0;
    let mut used: Map<(u32, u16), u32> = Map::default();
    let mut used_words: Map<u64, u32> = Map::default();
    for path in &paths {
        let Some(f) = read(&mut auto, path, 0, usize::MAX) else { continue };
        let mut i = 0;
        while i < f.class.len() {
            let (l, _) = rule.len(&f.class, i);
            steps += 1;
            toks += l;
            full += (l == 8) as usize;
            let k = key(&f.class, i, l);
            match of.get(&k) {
                None => { lost += 1; lost_tokens += l; }
                Some(&c) => {
                    let q = (c, f.state[i]);
                    *used.entry(q).or_default() += 1;
                    *used_words.entry(k).or_default() += 1;
                    let r = rank.get(&q).copied().unwrap_or(usize::MAX);
                    for (j, &m) in limits.iter().enumerate() { lost_pair[j] += (r >= m) as usize; }
                    if r == usize::MAX { fresh += seen.insert(q, 1).is_none() as usize; }
                }
            }
            i += l;
        }
    }
    let share = |x: usize| 100.0 * x as f64 / steps as f64;
    println!("test: {toks} tokens, {:.3} a step, {:.2}% of the steps take 8; word unknown {:.2}% of steps ({:.2} per token of it); pair not among the best 4K 8K 12K 16K / never seen: {:.2}% {:.2}% {:.2}% {:.2}% / {:.2}% ({fresh} different ones)",
        toks as f64 / steps as f64, share(full), share(lost), lost_tokens as f64 / lost.max(1) as f64, share(lost_pair[0]), share(lost_pair[1]), share(lost_pair[2]), share(lost_pair[3]), share(lost_pair[4]));
    let cover = |mut v: Vec<u32>, what: &str| {
        v.sort_unstable_by(|a, b| b.cmp(a));
        let all: u64 = v.iter().map(|x| *x as u64).sum();
        print!("{what}: {} in use;", v.len());
        for share in [0.5, 0.8, 0.9, 0.95, 0.99, 0.999] {
            let mut sum = 0u64;
            let k = v.iter().take_while(|&&x| { sum += x as u64; (sum as f64) < share * all as f64 }).count() + 1;
            print!(" {}% by {k}", share * 100.0);
        }
        println!();
    };
    cover(used.into_values().collect(), "pairs in the test");
    cover(used_words.into_values().collect(), "words in the test");
}
