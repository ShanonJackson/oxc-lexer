//! Words cut by a relation between neighbours: which pairs of classes should stay together?
//! `pairs <test path>... -- <training path>...`; M entries, costs in cycles STEP and MISS (plus 7 per token).
//! Starts with every token a word of its own and joins, one at a time, the pair of classes that lowers the modelled cost
//! of the training text most.
use lab::auto::{Auto, entries};
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes::{self as c, CLASSES, COLS};
use oxc_lexer::Tokens;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default)]
pub struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }
    fn write(&mut self, b: &[u8]) {
        for x in b {
            self.write_u64(*x as u64);
        }
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(23) ^ x).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}
type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;

struct File {
    class: Vec<u8>,
    state: Vec<u16>,
}
fn read(paths: &[String], limit: usize) -> Vec<File> {
    let mut auto = Auto::default();
    let mut files = Vec::new();
    let mut total = 0;
    for p in collect(paths.iter().cloned()) {
        let input = load(&p);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < 8 || t.n > 8_000_000 {
            continue;
        }
        let mut out = Out::with_len(t.n);
        if auto.parse(&t, &mut out).is_err() {
            continue;
        }
        let v = entries(&auto, t.n);
        total += v.len();
        files.push(File { class: v.iter().map(|e| (e % COLS as u32) as u8).collect(), state: v.iter().map(|e| (e / COLS as u32) as u16).collect() });
        if total > limit {
            break;
        }
    }
    files
}
fn closer(x: u8) -> bool {
    (c::RP..=c::COLC).contains(&x)
}
fn opener(x: u8) -> bool {
    (c::LP..=c::QUES).contains(&x)
}
const N: usize = 96;
struct Model {
    join: Vec<bool>,
    most: usize,
}
impl Model {
    /// Length of the word that starts at `i`.
    fn len(&self, f: &File, i: usize) -> usize {
        let mut k = 1;
        let mut d = 0i32;
        loop {
            let x = f.class[i + k - 1];
            d += opener(x) as i32 - closer(x) as i32;
            if d < 0 || k == self.most || i + k >= f.class.len() || !self.join[x as usize * N + f.class[i + k] as usize] {
                return k;
            }
            k += 1;
        }
    }
}
struct Result {
    cost: f64,
    steps: usize,
    miss: usize,
    toks: usize,
    entries: usize,
}
fn key(f: &File, i: usize, len: usize) -> u64 {
    let mut w = 0u64;
    for k in 0..len {
        w = w << 8 | (f.class[i + k] as u64 + 1);
    }
    (w ^ (f.state[i] as u64) << 48 ^ (len as u64) << 61).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}
fn count(m: &Model, files: &[File]) -> (Map<u64, (u32, u32)>, usize, usize) {
    let mut map: Map<u64, (u32, u32)> = Map::default();
    let (mut steps, mut toks) = (0, 0);
    for f in files {
        let mut i = 0;
        while i < f.class.len() {
            let l = m.len(f, i);
            let e = map.entry(key(f, i, l)).or_default();
            e.0 += 1;
            e.1 = l as u32;
            i += l;
            steps += 1;
            toks += l;
        }
    }
    (map, steps, toks)
}
fn train(m: &Model, files: &[File], size: usize, step: f64, miss: f64) -> Result {
    let (map, steps, toks) = count(m, files);
    // A dictionary gains nothing from a word that is seen once, so those count as misses.
    let mut v: Vec<(u32, u32)> = map.into_values().filter(|x| x.0 > 1).collect();
    let entries = v.len();
    let all: usize = v.iter().map(|x| x.0 as usize).sum();
    if v.len() > size {
        v.select_nth_unstable_by(size, |a, b| b.cmp(a));
        v.truncate(size);
    }
    let hit: usize = v.iter().map(|x| x.0 as usize).sum();
    let _ = all;
    let lost = steps - hit;
    let mean = toks as f64 / steps as f64;
    Result { cost: (steps as f64 * step + lost as f64 * (miss + 7.0 * mean)) / toks as f64, steps, miss: lost, toks, entries }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let at = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let env = |n: &str, d: f64| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let (size, step, miss, most) = (env("M", 8192.0) as usize, env("STEP", 5.3), env("MISS", 25.0), env("MOST", 6.0) as usize);
    let test = read(&args[..at], usize::MAX);
    let tr = read(&args[(at + 1).min(args.len())..], env("LIMIT", 1.5e6) as usize);
    let sum = |v: &[File]| v.iter().map(|f| f.class.len()).sum::<usize>();
    println!("test {} tokens, training {} tokens, {size} entries, {step} cycles a step, {miss} a miss", sum(&test), sum(&tr));
    let mut m = Model { join: vec![false; N * N], most };
    // Candidates: the most frequent pairs.
    let mut freq = vec![0usize; N * N];
    for f in &tr {
        for w in f.class.windows(2) {
            freq[w[0] as usize * N + w[1] as usize] += 1;
        }
    }
    let mut cand: Vec<usize> = (0..N * N).filter(|&p| freq[p] > sum(&tr) / 4000).collect();
    cand.sort_by_key(|&p| std::cmp::Reverse(freq[p]));
    let name = |c: usize| CLASSES.iter().find(|x| x.1 as usize == c).map_or("?", |x| x.0);
    let mut now = train(&m, &tr, size, step, miss);
    println!("{} candidates; nothing joined: {:.3} cycles/token", cand.len(), now.cost);
    let start = std::time::Instant::now();
    let limit = env("SECONDS", 50.0);
    let mut changed = true;
    let mut round = 0;
    while changed && start.elapsed().as_secs_f64() < limit {
        changed = false;
        round += 1;
        for &p in &cand {
            if start.elapsed().as_secs_f64() > limit {
                break;
            }
            m.join[p] ^= true;
            let r = train(&m, &tr, size, step, miss);
            if r.cost < now.cost - 1e-5 {
                now = r;
                changed = true;
            } else {
                m.join[p] ^= true;
            }
        }
        println!("round {round}: {:.3} cycles/token, {:.3} tokens a step, {:.2}% missed, {} words", now.cost, now.toks as f64 / now.steps as f64, 100.0 * now.miss as f64 / now.steps as f64, now.entries);
    }
    let joined: Vec<String> = cand.iter().filter(|&&p| m.join[p]).map(|&p| format!("{}{}{}", name(p / N), "_", name(p % N))).collect();
    println!("{} joined pairs: {}", joined.len(), joined.join(" "));
    let apart: Vec<String> = cand.iter().filter(|&&p| !m.join[p]).take(60).map(|&p| format!("{}{}{}", name(p / N), "|", name(p % N))).collect();
    println!("most frequent pairs apart: {}", apart.join(" "));
    // The test: the dictionary of the training text, on other text.
    let (map, _, _) = count(&m, &tr);
    let mut v: Vec<(u32, u64)> = map.into_iter().map(|(k, n)| (n.0, k)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    for size in [1024, 2048, 4096, 8192, 16384, 32768, usize::MAX] {
        let dict: Map<u64, ()> = v.iter().take(size).map(|x| (x.1, ())).collect();
        let (mut steps, mut toks, mut lost, mut lost_tokens) = (0usize, 0usize, 0usize, 0usize);
        for f in &test {
            let mut i = 0;
            while i < f.class.len() {
                let l = m.len(f, i);
                if !dict.contains_key(&key(f, i, l)) {
                    lost += 1;
                    lost_tokens += l;
                }
                i += l;
                steps += 1;
                toks += l;
            }
        }
        println!("test, {:>6} entries: {:.3} tokens a step, {:.2}% missed, {:.3} cycles/token", dict.len(), toks as f64 / steps as f64, 100.0 * lost as f64 / steps as f64, (steps as f64 * step + lost as f64 * miss + 7.0 * lost_tokens as f64) / toks as f64);
    }
}
