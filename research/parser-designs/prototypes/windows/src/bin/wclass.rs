//! How many different things do words do to the state? Reads a rule learned by `cuts` (RULE=sets output),
//! `wclass <rule file> <words> -- <training roots>`.
use lab::auto::Auto;
use lab::corp::{Text, sample};
use lab::roles::ERROR;
use lab::vpa::classes::{self as c, CLASSES, COLS};
use std::collections::HashMap;
fn closer(x: u8) -> bool { (c::RP..=c::COLC).contains(&x) }
fn opener(x: u8) -> bool { (c::LP..=c::QUES).contains(&x) }
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let id = |s: &str| CLASSES.iter().find(|x| x.0 == s).unwrap_or_else(|| panic!("{s}")).1 as usize;
    let text = std::fs::read_to_string(&args[0]).unwrap();
    let most = 8;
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
    let size: usize = args[1].parse().unwrap();
    let train = sample(&args[3..], 20000, |_| false);
    let auto = Auto::default();
    let m = auto.machine();
    let len = |f: &Text, i: usize| {
        let (mut k, mut d) = (1, 0i32);
        loop {
            let x = f.class[i + k - 1];
            d += opener(x) as i32 - closer(x) as i32;
            if d < 0 || k == most || i + k >= f.class.len() || !join[x as usize * n + f.class[i + k] as usize] { return k; }
            k += 1;
        }
    };
    let mut words: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut steps = 0;
    for f in &train {
        let mut i = 0;
        while i < f.class.len() {
            let l = len(f, i);
            *words.entry(f.class[i..i + l].to_vec()).or_default() += 1;
            i += l;
            steps += 1;
        }
    }
    let mut v: Vec<(usize, Vec<u8>)> = words.into_iter().map(|(k, n)| (n, k)).collect();
    v.sort_by(|a, b| b.cmp(a));
    println!("{} words, {} steps, {:.3} tokens a step", v.len(), steps, train.iter().map(|f| f.class.len()).sum::<usize>() as f64 / steps as f64);
    v.truncate(size);
    println!("{:.2}% covered by {}", 100.0 * v.iter().map(|x| x.0).sum::<usize>() as f64 / steps as f64, v.len());
    // What a word does from a state: roles, and the states of the frames it leaves open.
    let run = |s: usize, w: &[u8]| -> Option<(Vec<u8>, Vec<u16>)> {
        let mut stack = vec![s as u16];
        let mut roles = Vec::new();
        for (j, &x) in w.iter().enumerate() {
            let e = m.steps[*stack.last().unwrap() as usize][x as usize];
            if e.role == ERROR { return None; }
            roles.push(e.role);
            if closer(x) {
                stack.pop();
                if stack.is_empty() { assert!(j + 1 == w.len()); }
            } else if opener(x) {
                *stack.last_mut().unwrap() = e.cont;
                stack.push(e.next);
            } else {
                *stack.last_mut().unwrap() = e.next;
            }
        }
        Some((roles, stack))
    };
    let mut classes: HashMap<Vec<(u8, Vec<u16>)>, usize> = HashMap::new();
    let mut of: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut variants: HashMap<usize, usize> = HashMap::new();
    let mut deep: HashMap<usize, usize> = HashMap::new();
    let mut roles_total = 0;
    let mut alive = 0;
    for (count, w) in &v {
        let mut vs: Vec<Vec<u8>> = Vec::new();
        let mut f = Vec::new();
        let mut open = 0;
        for s in 0..m.steps.len() {
            match run(s, w) {
                None => f.push((255, vec![])),
                Some((r, st)) => {
                    let k = vs.iter().position(|x| *x == r).unwrap_or_else(|| { vs.push(r); vs.len() - 1 });
                    open = open.max(st.len());
                    f.push((k as u8, st));
                    alive += 1;
                }
            }
        }
        *variants.entry(vs.len()).or_default() += 1;
        *deep.entry(open).or_default() += count;
        roles_total += vs.len();
        let k = classes.len();
        of.insert(w.clone(), *classes.entry(f).or_insert(k));
    }
    println!("{} word classes; {} states; {} rows of roles; {:.1} live states per word", classes.len(), m.steps.len(), roles_total, alive as f64 / v.len() as f64);
    let mut x: Vec<_> = variants.into_iter().collect();
    x.sort();
    println!("words by number of role variants: {x:?}");
    let mut x: Vec<_> = deep.into_iter().collect();
    x.sort();
    println!("steps by number of frames written: {:?}", x.iter().map(|(k, n)| (*k, *n as f64 / steps as f64)).collect::<Vec<_>>());
    // Pairs (word class, state) in use.
    let mut pairs: HashMap<(usize, u16), usize> = HashMap::new();
    let mut states: HashMap<u16, usize> = HashMap::new();
    let mut wc: HashMap<usize, usize> = HashMap::new();
    let mut hit = 0;
    for f in &train {
        let mut i = 0;
        while i < f.class.len() {
            let l = len(f, i);
            if let Some(&k) = of.get(&f.class[i..i + l]) {
                *pairs.entry((k, f.state[i])).or_default() += 1;
                *states.entry(f.state[i]).or_default() += 1;
                *wc.entry(k).or_default() += 1;
                hit += 1;
            }
            i += l;
        }
    }
    let cover = |mut v: Vec<usize>, what: &str| {
        v.sort_unstable_by(|a, b| b.cmp(a));
        print!("{what}: {} in use;", v.len());
        for share in [0.5, 0.8, 0.9, 0.95, 0.99, 0.999] {
            let mut sum = 0;
            let k = v.iter().take_while(|&&x| { sum += x; (sum as f64) < share * hit as f64 }).count() + 1;
            print!(" {}% by {k}", share * 100.0);
        }
        println!();
    };
    cover(pairs.into_values().collect(), "pairs of word class and state");
    cover(states.into_values().collect(), "states in front of words");
    cover(wc.into_values().collect(), "word classes");
    cover(v.iter().map(|x| x.0).collect(), "words");
    let _ = COLS;
}
