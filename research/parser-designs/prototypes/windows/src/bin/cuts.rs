//! Learns where to cut a token stream into words so that a dictionary of M words covers it with the fewest steps.
//! The word's own tokens are the key; the state is left to a second table.
//! `cuts <test path>... -- <training roots>...`
//! RULE=pair   a word goes on over a pair of classes that belongs together
//! RULE=sets   a word ends behind classes of one set and in front of classes of another
use lab::auto::Auto;
use lab::corp::{Text, read, sample};
use lab::input::collect;
use lab::vpa::classes::{self as c, CLASSES};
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
const N: usize = 96;
fn closer(x: u8) -> bool { (c::RP..=c::COLC).contains(&x) }
fn opener(x: u8) -> bool { (c::LP..=c::QUES).contains(&x) }

struct Model {
    join: Vec<bool>,
    most: usize,
    /// Whether the state goes into the key (as the roles it leads to).
    roles: bool,
    /// Whether a word may go on behind a closer whose opener stands before the word.
    pop: bool,
}
impl Model {
    #[inline]
    fn len(&self, f: &Text, i: usize) -> usize {
        let mut k = 1;
        let mut d = 0i32;
        loop {
            let x = f.class[i + k - 1];
            d += opener(x) as i32 - closer(x) as i32;
            if (d < 0 && !self.pop) || k == self.most || i + k >= f.class.len() || !self.join[x as usize * N + f.class[i + k] as usize] {
                return k;
            }
            k += 1;
        }
    }
    fn key(&self, f: &Text, i: usize, l: usize) -> (u64, u64) {
        let pack = |v: &[u8]| v.iter().fold(0u64, |h, &x| h << 8 | (x as u64 + 1));
        (pack(&f.class[i..i + l]), if self.roles { pack(&f.raw[i..i + l]) } else { 0 })
    }
    fn count(&self, files: &[Text]) -> (Map<(u64, u64), u32>, usize, usize) {
        let mut map: Map<(u64, u64), u32> = Map::default();
        let (mut steps, mut toks) = (0, 0);
        for f in files {
            let mut i = 0;
            while i < f.class.len() {
                let l = self.len(f, i);
                *map.entry(self.key(f, i, l)).or_default() += 1;
                i += l;
                steps += 1;
                toks += l;
            }
        }
        (map, steps, toks)
    }
    /// Cost per token, tokens per step, share of misses, words.
    fn train(&self, files: &[Text], size: usize, step: f64, miss: f64) -> (f64, f64, f64, usize) {
        let (map, steps, toks) = self.count(files);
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
    let rule = std::env::var("RULE").unwrap_or("pair".into());
    let at = args.iter().position(|a| a == "--").unwrap();
    let (size, step, miss) = (env("M", 4096.0) as usize, env("STEP", 6.5), env("MISS", 45.0));
    let mut auto = Auto::default();
    let test: Vec<Text> = collect(args[..at].iter().cloned()).iter().filter_map(|p| read(&mut auto, p, 0, usize::MAX)).collect();
    let train = sample(&args[at + 1..], env("LIMIT", 8000.0) as usize, |_| false);
    let sum = |v: &[Text]| v.iter().map(|f| f.class.len()).sum::<usize>();
    let total = sum(&train);
    println!("rule {rule}, test {} tokens, training {total} tokens in {} files, {size} entries, {step} cycles a step, {miss} a miss", sum(&test), train.len());
    let mut m = Model { join: vec![false; N * N], most: env("MOST", 8.0) as usize, roles: env("ROLES", 0.0) != 0.0, pop: env("POP", 0.0) != 0.0 };
    let name = |c: usize| CLASSES.iter().find(|x| x.1 as usize == c).map_or("?", |x| x.0);
    let start = std::time::Instant::now();
    let limit = env("SECONDS", 50.0);
    if rule == "pair" {
        let mut freq = vec![0usize; N * N];
        for f in &train {
            for w in f.class.windows(2) {
                freq[w[0] as usize * N + w[1] as usize] += 1;
            }
        }
        let mut cand: Vec<usize> = (0..N * N).filter(|&p| freq[p] > total / 5000).collect();
        cand.sort_by_key(|&p| std::cmp::Reverse(freq[p]));
        let mut now = m.train(&train, size, step, miss);
        let mut changed = true;
        while changed && start.elapsed().as_secs_f64() < limit {
            changed = false;
            for &p in &cand {
                if start.elapsed().as_secs_f64() > limit { break; }
                m.join[p] ^= true;
                let r = m.train(&train, size, step, miss);
                if r.0 < now.0 - 1e-5 { now = r; changed = true; } else { m.join[p] ^= true; }
            }
            println!("  {:.3} cycles/token, {:.3} tokens a step, {:.3}% missed, {} words", now.0, now.1, 100.0 * now.2, now.3);
        }
        let joined: Vec<String> = cand.iter().filter(|&&p| m.join[p]).map(|&p| format!("{}_{}", name(p / N), name(p % N))).collect();
        println!("{} joined pairs: {}", joined.len(), joined.join(" "));
        let apart: Vec<String> = cand.iter().filter(|&&p| !m.join[p]).take(50).map(|&p| format!("{}|{}", name(p / N), name(p % N))).collect();
        println!("most frequent pairs apart: {}", apart.join(" "));
    } else {
        let mut freq = [0usize; N];
        for f in &train { for &x in &f.class { freq[x as usize] += 1; } }
        let mut order: Vec<usize> = (0..N).filter(|&x| freq[x] > 0).collect();
        order.sort_by_key(|&x| std::cmp::Reverse(freq[x]));
        // Bit 0: ends behind; bit 1: ends in front.
        let mut set = [3u8; N];
        let build = |set: &[u8; N]| -> Vec<bool> { (0..N * N).map(|p| set[p / N] & 1 == 0 && set[p % N] & 2 == 0).collect() };
        // A start that is better than all cut or nothing cut.
        for x in 0..N { set[x] = if closer(x as u8) || [c::SEMI, c::COMMA, c::LC].contains(&(x as u8)) { 1 } else { 0 }; }
        m.join = build(&set);
        let mut now = m.train(&train, size, step, miss);
        println!("  start {:.3} cycles/token, {:.3} tokens a step, {:.3}% missed, {} words", now.0, now.1, 100.0 * now.2, now.3);
        let mut changed = true;
        while changed && start.elapsed().as_secs_f64() < limit {
            changed = false;
            for &x in &order {
                for flip in [1u8, 2, 3] {
                    if start.elapsed().as_secs_f64() > limit { break; }
                    set[x] ^= flip;
                    m.join = build(&set);
                    let r = m.train(&train, size, step, miss);
                    if r.0 < now.0 - 1e-5 { now = r; changed = true; } else { set[x] ^= flip; }
                }
            }
            println!("  {:.3} cycles/token, {:.3} tokens a step, {:.3}% missed, {} words", now.0, now.1, 100.0 * now.2, now.3);
        }
        m.join = build(&set);
        let list = |b: u8| order.iter().filter(|&&x| set[x] & b != 0).map(|&x| name(x)).collect::<Vec<_>>().join(" ");
        println!("behind: {}\nin front: {}", list(1), list(2));
    }
    // On the test text, with the dictionary of the training text.
    for roles in [false, true] {
        m.roles = roles;
        let (map, _, _) = m.count(&train);
        let mut v: Vec<(u32, (u64, u64))> = map.into_iter().map(|(k, n)| (n, k)).collect();
        v.sort_unstable_by(|a, b| b.cmp(a));
        print!("test, {}: {} words;", if roles { "words with roles" } else { "words" }, v.len());
        for size in [1024, 2048, 4096, 8192, 16384, 32768, usize::MAX] {
            let dict: Map<(u64, u64), ()> = v.iter().take(size).map(|x| (x.1, ())).collect();
            let (mut steps, mut toks, mut lost) = (0usize, 0usize, 0usize);
            for f in &test {
                let mut i = 0;
                while i < f.class.len() {
                    let l = m.len(f, i);
                    lost += !dict.contains_key(&m.key(f, i, l)) as usize;
                    i += l;
                    steps += 1;
                    toks += l;
                }
            }
            if size == 1024 { print!(" {:.3} tokens a step; missed 1K 2K 4K 8K 16K 32K all:", toks as f64 / steps as f64); }
            print!(" {:.2}%", 100.0 * lost as f64 / steps as f64);
        }
        println!();
    }
}
