//! Which words come with many states, and what are those states? `multi <rule file> -- <training roots>`
use lab::auto::Auto;
use lab::corp::{Text, sample};
use lab::vpa::classes::{self as c, CLASSES};
use std::collections::HashMap;
fn closer(x: u8) -> bool { (c::RP..=c::COLC).contains(&x) }
fn opener(x: u8) -> bool { (c::LP..=c::QUES).contains(&x) }
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let id = |s: &str| CLASSES.iter().find(|x| x.0 == s).unwrap_or_else(|| panic!("{s}")).1 as usize;
    let name = |c: u8| CLASSES.iter().find(|x| x.1 == c).map_or("?", |x| x.0);
    let text = std::fs::read_to_string(&args[0]).unwrap();
    let n = 96;
    let mut join = vec![false; n * n];
    if let Some(l) = text.lines().find(|l| l.contains("joined pairs:")) {
        for w in l.split(": ").nth(1).unwrap().split(' ') {
            let (a, b) = w.split_once('_').unwrap();
            join[id(a) * n + id(b)] = true;
        }
    } else {
        let set = |k: &str| -> Vec<usize> { text.lines().find(|l| l.starts_with(k)).unwrap()[k.len()..].split_whitespace().map(id).collect() };
        let (behind, front) = (set("behind:"), set("in front:"));
        for a in 0..n { for b in 0..n { join[a * n + b] = !behind.contains(&a) && !front.contains(&b); } }
    }
    let train = sample(&args[2..], 20000, |_| false);
    let auto = Auto::default();
    let m = auto.machine();
    let len = |f: &Text, i: usize| {
        let (mut k, mut d) = (1, 0i32);
        loop {
            let x = f.class[i + k - 1];
            d += opener(x) as i32 - closer(x) as i32;
            if d < 0 || k == 8 || i + k >= f.class.len() || !join[x as usize * n + f.class[i + k] as usize] { return k; }
            k += 1;
        }
    };
    let mut words: HashMap<Vec<u8>, HashMap<u16, usize>> = HashMap::new();
    let mut states: HashMap<u16, usize> = HashMap::new();
    for f in &train {
        let mut i = 0;
        while i < f.class.len() {
            let l = len(f, i);
            *words.entry(f.class[i..i + l].to_vec()).or_default().entry(f.state[i]).or_default() += 1;
            *states.entry(f.state[i]).or_default() += 1;
            i += l;
        }
    }
    let show = |w: &[u8]| w.iter().map(|&x| name(x)).collect::<Vec<_>>().join(" ");
    let mut v: Vec<_> = words.iter().map(|(w, s)| (s.values().sum::<usize>(), w, s)).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    for (n, w, s) in v.iter().take(60) { println!("{n:>7} {:<40} {} states", show(w), s.len()); }
    println!("words with most states, by states:");
    let mut u: Vec<_> = v.iter().collect();
    u.sort_by_key(|x| std::cmp::Reverse(x.2.len()));
    for (n, w, s) in u.iter().take(25) { println!("{n:>7} {:<40} {} states", show(w), s.len()); }
    println!("most frequent states:");
    let mut t: Vec<_> = states.iter().collect();
    t.sort_by_key(|x| std::cmp::Reverse(*x.1));
    for (s, n) in t.iter().take(120) { println!("{n:>7} state {s:>4}: {}", m.path[**s as usize]); }
}
