//! How much smaller would the dictionary be if the state in the key were only as fine as the word needs?
//! `fold <pairs file> <test> -- <training roots>...`; words are cut as `pairs` learned it.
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
fn len(join: &[bool], f: &Text, i: usize, most: usize) -> usize {
    let mut k = 1;
    let mut d = 0i32;
    loop {
        let x = f.class[i + k - 1];
        d += opener(x) as i32 - closer(x) as i32;
        if d < 0 || k == most || i + k >= f.class.len() || !join[x as usize * N + f.class[i + k] as usize] {
            return k;
        }
        k += 1;
    }
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let most = env("MOST", 6);
    let at = args.iter().position(|a| a == "--").unwrap();
    let id = |s: &str| CLASSES.iter().find(|x| x.0 == s).unwrap_or_else(|| panic!("{s}")).1 as usize;
    let mut join = vec![false; N * N];
    let text = std::fs::read_to_string(&args[0]).unwrap();
    for w in text.lines().find(|l| l.contains("joined pairs:")).unwrap().split(": ").nth(1).unwrap().split(' ') {
        let (a, b) = w.split_once('_').unwrap();
        join[id(a) * N + id(b)] = true;
    }
    let mut auto = Auto::default();
    let test: Vec<Text> = collect(args[1..at].iter().cloned()).iter().filter_map(|p| read(&mut auto, p, 0, usize::MAX)).collect();
    let train = sample(&args[at + 1..], env("LIMIT", 20000), |_| false);
    let sum = |v: &[Text]| v.iter().map(|f| f.class.len()).sum::<usize>();
    println!("test {} tokens, training {} tokens in {} files", sum(&test), sum(&train), train.len());
    // Keys: the whole state; the state's answer for the word (roles); nothing.
    let pack = |v: &[u8]| v.iter().fold(0u64, |h, &x| h << 8 | (x as u64 + 1));
    let keys = |f: &Text, i: usize, l: usize| {
        let w = pack(&f.class[i..i + l]);
        let r = pack(&f.raw[i..i + l]);
        [(w, f.state[i] as u64), (w, r), (w, 0)]
    };
    for (j, name) in ["state", "roles as the state's part", "no state"].iter().enumerate() {
        let mut m: Map<(u64, u64), u32> = Map::default();
        let (mut steps, mut toks) = (0, 0);
        for f in &train {
            let mut i = 0;
            while i < f.class.len() {
                let l = len(&join, f, i, most);
                *m.entry(keys(f, i, l)[j]).or_default() += 1;
                i += l;
                steps += 1;
                toks += l;
            }
        }
        let mut v: Vec<(u32, (u64, u64))> = m.iter().map(|(k, n)| (*n, *k)).collect();
        v.sort_unstable_by(|a, b| b.cmp(a));
        print!("{name:<28} {} words, {:.3} tokens a step; missed in the test with 1K 2K 4K 8K 16K 32K 64K all:", v.len(), toks as f64 / steps as f64);
        for size in [1024, 2048, 4096, 8192, 16384, 32768, 65536, usize::MAX] {
            let dict: Map<(u64, u64), ()> = v.iter().take(size).map(|x| (x.1, ())).collect();
            let (mut steps, mut lost) = (0usize, 0usize);
            for f in &test {
                let mut i = 0;
                while i < f.class.len() {
                    let l = len(&join, f, i, most);
                    lost += !dict.contains_key(&keys(f, i, l)[j]) as usize;
                    i += l;
                    steps += 1;
                }
            }
            print!(" {:.2}", 100.0 * lost as f64 / steps as f64);
        }
        println!();
    }
}
