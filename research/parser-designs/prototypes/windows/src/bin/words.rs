//! How long are the words of tokens that a dictionary keyed by the automaton's state can resolve in one step?
//!
//! `words <test path>... -- <training path>...`
//! 1. Longest match in the best dictionary of M entries (all prefixes of a word are entries as well): tokens per step.
//! 2. Words cut by a rule that looks at the classes alone: tokens per step, and share of the steps the M best words cover.
use lab::auto::{Auto, entries};
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes::{self as c, COLS};
use oxc_lexer::Tokens;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default)]
pub struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 29
    }
    fn write(&mut self, b: &[u8]) {
        for x in b {
            self.write_u64(*x as u64);
        }
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    fn write_u16(&mut self, x: u16) {
        self.write_u64(x as u64);
    }
    fn write_u8(&mut self, x: u8) {
        self.write_u64(x as u64);
    }
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }
}
type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;

pub struct File {
    class: Vec<u8>,
    state: Vec<u16>,
}

fn read(paths: &[String]) -> Vec<File> {
    let mut auto = Auto::default();
    let mut files = Vec::new();
    let mut refused = 0;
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
            refused += 1;
            continue;
        }
        let v = entries(&auto, t.n);
        files.push(File { class: v.iter().map(|e| (e % COLS as u32) as u8).collect(), state: v.iter().map(|e| (e / COLS as u32) as u16).collect() });
    }
    eprintln!("{} files, {refused} refused", files.len());
    files
}

fn closer(x: u8) -> bool {
    (c::RP..=c::COLC).contains(&x)
}
fn opener(x: u8) -> bool {
    (c::LP..=c::QUES).contains(&x)
}

/// The longest a word may be from `i` on: it ends behind a closer whose opener stands before `i`, where the state is
/// one of the stack's and not known to a table.
fn room(f: &File, i: usize, most: usize) -> usize {
    let mut d = 0i32;
    for k in 0..most {
        if i + k >= f.class.len() {
            return k;
        }
        let x = f.class[i + k];
        d += opener(x) as i32 - closer(x) as i32;
        if d < 0 {
            return k + 1;
        }
    }
    most
}

type Key = (u16, u64);
fn key(f: &File, i: usize, len: usize) -> Key {
    let mut w = 0u64;
    for k in 0..len {
        w |= (f.class[i + k] as u64 + 1) << (8 * k);
    }
    (f.state[i], w)
}

fn longest(f: &File, i: usize, most: usize, dict: &Map<Key, u32>) -> usize {
    let room = room(f, i, most);
    let mut len = 1;
    while len < room && dict.contains_key(&key(f, i, len + 1)) {
        len += 1;
    }
    len
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let at = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let test = read(&args[..at]);
    let train = if at < args.len() { read(&args[at + 1..]) } else { Vec::new() };
    let train = if train.is_empty() { &test } else { &train };
    let sum = |v: &[File]| v.iter().map(|f| f.class.len()).sum::<usize>();
    println!("test {} tokens, training {} tokens", sum(&test), sum(train));
    let most: usize = std::env::var("MOST").ok().and_then(|s| s.parse().ok()).unwrap_or(8);

    println!("longest match, words up to {most}: entries, tokens per step (training), tokens per step (test), share of steps of one token");
    for m in [512usize, 1024, 2048, 4096, 8192, 16384, 32768, 65536] {
        let mut dict: Map<Key, u32> = Map::default();
        let mut line = String::new();
        for round in 0..4 {
            let mut count: Map<Key, u32> = Map::default();
            let (mut steps, mut toks) = (0usize, 0usize);
            for f in train {
                let mut i = 0;
                while i < f.class.len() {
                    let len = longest(f, i, most, &dict);
                    for k in 1..=room(f, i, most) {
                        *count.entry(key(f, i, k)).or_default() += 1;
                    }
                    steps += 1;
                    toks += len;
                    i += len;
                }
            }
            line = format!("{m:>6} {:>6.3}", toks as f64 / steps as f64);
            let mut v: Vec<(u32, Key)> = count.into_iter().map(|(k, n)| (n, k)).collect();
            v.sort_unstable_by(|a, b| b.cmp(a));
            v.truncate(m);
            if round < 3 {
                dict = v.into_iter().map(|(n, k)| (k, n)).collect();
            }
        }
        let (mut steps, mut toks, mut single, mut absent) = (0usize, 0usize, 0usize, 0usize);
        for f in &test {
            let mut i = 0;
            while i < f.class.len() {
                let len = longest(f, i, most, &dict);
                single += (len == 1) as usize;
                absent += !dict.contains_key(&key(f, i, 1)) as usize;
                steps += 1;
                toks += len;
                i += len;
            }
        }
        println!("{line} {:>6.3} {:>6.3} (not even one token: {:.4})", toks as f64 / steps as f64, single as f64 / steps as f64, absent as f64 / steps as f64);
    }

    println!("cut by a rule: tokens per step, words in training, share of steps covered by the best 1K 2K 4K 8K 16K 32K 64K all");
    let rules: Vec<(&str, usize, Box<dyn Fn(u8) -> bool>)> = vec![
        ("closers, 8", 8, Box::new(closer)),
        ("closers, 6", 6, Box::new(closer)),
        ("closers, 4", 4, Box::new(closer)),
        ("closers, 3", 3, Box::new(closer)),
        ("closers, 2", 2, Box::new(closer)),
        ("closers ;, 8", 8, Box::new(|x| closer(x) || x == c::SEMI)),
        ("closers ; {, 8", 8, Box::new(|x| closer(x) || x == c::SEMI || x == c::LC)),
        ("closers ; { ,, 8", 8, Box::new(|x| closer(x) || x == c::SEMI || x == c::LC || x == c::COMMA)),
        ("brackets ; ,, 8", 8, Box::new(|x| closer(x) || opener(x) || x == c::SEMI || x == c::COMMA)),
        ("brackets ; , = :, 8", 8, Box::new(|x| closer(x) || opener(x) || matches!(x, c::SEMI | c::COMMA | c::EQ | c::COLON))),
        ("all but names and dots, 8", 8, Box::new(|x| !matches!(x, c::ID | c::IDC | c::IDA | c::IDP | c::SN | c::THIS | c::LIT | c::DOT | c::UNOP | c::VAR | c::LET | c::CONST | c::RETURN | c::NEW | c::FN | c::IF))),
    ];
    for (name, most, end) in &rules {
        let len = |f: &File, i: usize| {
            let mut k = 0;
            loop {
                k += 1;
                if k == *most || i + k >= f.class.len() || end(f.class[i + k - 1]) {
                    return k;
                }
            }
        };
        let mut count: Map<Key, u32> = Map::default();
        for f in train {
            let mut i = 0;
            while i < f.class.len() {
                let l = len(f, i);
                *count.entry(key(f, i, l)).or_default() += 1;
                i += l;
            }
        }
        let mut v: Vec<(u32, Key)> = count.into_iter().map(|(k, n)| (n, k)).collect();
        v.sort_unstable_by(|a, b| b.cmp(a));
        let rank: Map<Key, u32> = v.iter().enumerate().map(|(i, x)| (x.1, i as u32)).collect();
        let sizes = [1024u32, 2048, 4096, 8192, 16384, 32768, 65536, u32::MAX];
        let mut hit = [0usize; 8];
        let (mut steps, mut toks) = (0usize, 0usize);
        for f in &test {
            let mut i = 0;
            while i < f.class.len() {
                let l = len(f, i);
                if let Some(&r) = rank.get(&key(f, i, l)) {
                    for (h, s) in hit.iter_mut().zip(sizes) {
                        *h += (r < s) as usize;
                    }
                }
                steps += 1;
                toks += l;
                i += l;
            }
        }
        println!("{name:<28} {:>6.3} {:>8} {}", toks as f64 / steps as f64, v.len(), hit.map(|h| format!("{:>6.2}", 100.0 * h as f64 / steps as f64)).join(" "));
    }
}
