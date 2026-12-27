//! Learns the two sets of classes that cut the token stream into words, for the rule the kernel uses:
//! a word ends behind a class of B, in front of a class of F, behind a closer unless its opener stands at most NEAR tokens
//! before it in the same word, and after 8 tokens.
//! `learn <test path>... -- <training roots>...`  env: M entries, STEP, MISS cycles, LIMIT tokens per package, SECONDS, START=<file>
use lab::auto::Auto;
use lab::corp::{Text, read, sample};
use lab::input::collect;
use lab::vpa::classes::{self as c, CLASSES};
use std::hash::{BuildHasherDefault, Hasher};
use std::collections::HashMap;
#[derive(Default)]
struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 { self.0 ^ self.0 >> 32 }
    fn write(&mut self, b: &[u8]) { for x in b { self.write_u64(*x as u64); } }
    fn write_u64(&mut self, x: u64) { self.0 = (self.0.rotate_left(23) ^ x).wrapping_mul(0x517c_c1b7_2722_0a95); }
}
type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;
const N: usize = 96;
fn closer(x: u8) -> bool { (c::RP..=c::COLC).contains(&x) }
fn opener(x: u8) -> bool { (c::LP..=c::QUES).contains(&x) }

struct Rule { set: [u8; N], near: usize, frames: usize, state: bool }
impl Rule {
    /// Length of the word at `i`, and whether the dictionary may hold it.
    #[inline]
    fn len(&self, f: &Text, i: usize) -> (usize, bool) {
        let mut k = 0;
        let mut ok = true;
        let (mut d, mut low, mut top) = (0i32, 0i32, 0i32);
        loop {
            let x = f.class[i + k];
            k += 1;
            if closer(x) {
                // Something may only follow if the opener is near and no other bracket lies between.
                let mut g = 1;
                let mut found = false;
                while g < k && g <= self.near {
                    let y = f.class[i + k - 1 - g];
                    if opener(y) { found = true; break; }
                    if closer(y) { break; }
                    g += 1;
                }
                d -= 1;
                if !found { return (k, ok && top - low.min(d) >= 0 && self.fits(d, low, top)); }
            } else if opener(x) {
                d += 1;
                top = top.max(d);
            }
            low = low.min(d);
            if k == 8 || i + k >= f.class.len() || self.set[x as usize] & 1 != 0 || self.set[f.class[i + k] as usize] & 2 != 0 {
                return (k, ok && self.fits(d, low, top));
            }
            ok &= d >= 0;
        }
    }
    fn fits(&self, d: i32, _low: i32, _top: i32) -> bool { d < self.frames as i32 }
    fn key(&self, f: &Text, i: usize, l: usize) -> (u64, u64) {
        (f.class[i..i + l].iter().fold(0u64, |h, &x| h << 8 | (x as u64 + 1)), if self.state { f.state[i] as u64 } else { 0 })
    }
    fn count(&self, files: &[Text]) -> (Map<(u64, u64), u32>, usize, usize, usize) {
        let mut map: Map<(u64, u64), u32> = Map::default();
        let (mut steps, mut toks, mut bad) = (0, 0, 0);
        for f in files {
            let mut i = 0;
            while i < f.class.len() {
                let (l, ok) = self.len(f, i);
                if ok { *map.entry(self.key(f, i, l)).or_default() += 1; } else { bad += 1; }
                i += l;
                steps += 1;
                toks += l;
            }
        }
        (map, steps, toks, bad)
    }
    fn train(&self, files: &[Text], size: usize, step: f64, miss: f64) -> (f64, f64, f64, usize) {
        let (map, steps, toks, _) = self.count(files);
        let mut v: Vec<u32> = map.into_values().filter(|x| *x > 1).collect();
        let words = v.len();
        if v.len() > size {
            v.select_nth_unstable_by(size, |a, b| b.cmp(a));
            v.truncate(size);
        }
        let hit: usize = v.iter().map(|x| *x as usize).sum();
        let lost = steps - hit;
        ((steps as f64 * step + lost as f64 * miss) / toks as f64, toks as f64 / steps as f64, lost as f64 / steps as f64, words)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = |n: &str, d: f64| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let at = args.iter().position(|a| a == "--").unwrap();
    let (size, step, miss) = (env("M", 8192.0) as usize, env("STEP", 5.3), env("MISS", 50.0));
    let mut auto = Auto::default();
    let test: Vec<Text> = collect(args[..at].iter().cloned()).iter().filter_map(|p| read(&mut auto, p, 0, usize::MAX)).collect();
    let train = sample(&args[at + 1..], env("LIMIT", 8000.0) as usize, |_| false);
    let total = train.iter().map(|f| f.class.len()).sum::<usize>();
    println!("test {} tokens, training {total} tokens in {} files, {size} entries, {step} cycles a step, {miss} a miss", test.iter().map(|f| f.class.len()).sum::<usize>(), train.len());
    let name = |c: usize| CLASSES.iter().find(|x| x.1 as usize == c).map_or("?", |x| x.0);
    let id = |s: &str| CLASSES.iter().find(|x| x.0 == s).unwrap_or_else(|| panic!("{s}")).1 as usize;
    let mut r = Rule { set: [0; N], near: env("NEAR", 4.0) as usize, frames: env("FRAMES", 3.0) as usize, state: env("STATE", 1.0) != 0.0 };
    for x in 0..N { r.set[x] = if [c::SEMI, c::COMMA, c::LC].contains(&(x as u8)) { 1 } else { 0 }; }
    if let Ok(p) = std::env::var("START") {
        let text = std::fs::read_to_string(p).unwrap();
        r.set = [0; N];
        for (k, b) in [("behind:", 1), ("in front:", 2)] {
            for w in text.lines().find(|l| l.starts_with(k)).unwrap()[k.len()..].split_whitespace() { r.set[id(w)] |= b; }
        }
    }
    let mut freq = [0usize; N];
    for f in &train { for &x in &f.class { freq[x as usize] += 1; } }
    let mut order: Vec<usize> = (0..N).filter(|&x| freq[x] > 0).collect();
    order.sort_by_key(|&x| std::cmp::Reverse(freq[x]));
    let start = std::time::Instant::now();
    let limit = env("SECONDS", 50.0);
    let mut now = r.train(&train, size, step, miss);
    println!("  start {:.3} cycles/token, {:.3} tokens a step, {:.3}% missed, {} words", now.0, now.1, 100.0 * now.2, now.3);
    let mut changed = limit > 0.0;
    while changed && start.elapsed().as_secs_f64() < limit {
        changed = false;
        for &x in &order {
            for flip in [1u8, 2, 3] {
                if start.elapsed().as_secs_f64() > limit { break; }
                r.set[x] ^= flip;
                let t = r.train(&train, size, step, miss);
                if t.0 < now.0 - 1e-5 { now = t; changed = true; } else { r.set[x] ^= flip; }
            }
        }
        println!("  {:.3} cycles/token, {:.3} tokens a step, {:.3}% missed, {} words", now.0, now.1, 100.0 * now.2, now.3);
    }
    let list = |b: u8| order.iter().filter(|&&x| r.set[x] & b != 0).map(|&x| name(x)).collect::<Vec<_>>().join(" ");
    println!("behind: {}\nin front: {}", list(1), list(2));
    let (map, steps, toks, bad) = r.count(&train);
    println!("training: {:.3} tokens a step, {:.3}% can never be in the dictionary", toks as f64 / steps as f64, 100.0 * bad as f64 / steps as f64);
    let mut v: Vec<(u32, (u64, u64))> = map.into_iter().map(|(k, n)| (n, k)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    print!("test: {} entries;", v.len());
    for size in [1024, 2048, 4096, 8192, 16384, 32768, usize::MAX] {
        let dict: Map<(u64, u64), ()> = v.iter().take(size).map(|x| (x.1, ())).collect();
        let (mut steps, mut toks, mut lost, mut full) = (0usize, 0usize, 0usize, 0usize);
        for f in &test {
            let mut i = 0;
            while i < f.class.len() {
                let (l, ok) = r.len(f, i);
                lost += (!ok || !dict.contains_key(&r.key(f, i, l))) as usize;
                full += (l == 8) as usize;
                i += l;
                steps += 1;
                toks += l;
            }
        }
        if size == 1024 { print!(" {:.3} tokens a step, {:.2}% of the steps take 8; missed 1K 2K 4K 8K 16K 32K all:", toks as f64 / steps as f64, 100.0 * full as f64 / steps as f64); }
        print!(" {:.2}%", 100.0 * lost as f64 / steps as f64);
    }
    println!();
}
