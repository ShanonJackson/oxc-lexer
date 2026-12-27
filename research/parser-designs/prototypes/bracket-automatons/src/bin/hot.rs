//! Which table entries are used, and what cache each layout of the table needs.
//! Prints distinct cache lines and simulated misses of a small LRU cache per 1000 tokens.
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes::*;
use lab::vpa::*;
use oxc_lexer::Tokens;
use std::collections::HashMap;

/// Fully associative LRU over 64-byte lines, by timestamps.
struct Cache {
    size: usize,
    now: u64,
    at: HashMap<usize, u64>,
    misses: u64,
}
impl Cache {
    fn touch(&mut self, line: usize) {
        self.now += 1;
        if self.at.insert(line, self.now).is_none() {
            self.misses += 1;
            if self.at.len() > self.size {
                let (&old, _) = self.at.iter().min_by_key(|x| *x.1).unwrap();
                self.at.remove(&old);
            }
        }
    }
}

fn main() {
    let a = machine();
    let states = a.steps.len();
    let mut tokens = Tokens::new();
    let arena = Arena::default();
    let mut count = vec![0u64; states * COLS];
    let mut traces: Vec<Vec<(u16, u8)>> = Vec::new();
    let mut total = 0u64;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        let l = lanes(&arena, &t, &mut out);
        if slow::classify(&t, l).is_err() {
            continue;
        }
        let mut trace = Vec::with_capacity(t.n);
        let mut stack = [0u16; 260];
        let mut s = a.start as usize;
        for i in 0..t.n {
            let (c, d) = unsafe { (*l.c.add(i), *l.d.add(i).sub(1) as usize) };
            let e = a.steps[s][c as usize];
            count[s * COLS + c as usize] += 1;
            trace.push((s as u16, c));
            let back = stack[d];
            stack[d + 1] = e.cont;
            s = if (RP..=COLC).contains(&c) { back } else { e.next } as usize;
        }
        total += t.n as u64;
        traces.push(trace);
    }
    let mut order: Vec<usize> = (0..states).collect();
    let by_state: Vec<u64> = (0..states).map(|s| count[s * COLS..(s + 1) * COLS].iter().sum()).collect();
    order.sort_by_key(|&s| std::cmp::Reverse(by_state[s]));
    let mut cols: Vec<usize> = (0..COLS).collect();
    let by_class: Vec<u64> = (0..COLS).map(|c| (0..states).map(|s| count[s * COLS + c]).sum()).collect();
    cols.sort_by_key(|&c| std::cmp::Reverse(by_class[c]));
    println!("{total} tokens, {states} states, {} used", by_state.iter().filter(|&&x| x > 0).count());
    let mut sorted: Vec<u64> = count.iter().copied().filter(|&x| x > 0).collect();
    sorted.sort_by_key(|&x| std::cmp::Reverse(x));
    for share in [0.9, 0.99, 0.999] {
        let mut sum = 0;
        let k = sorted.iter().take_while(|&&x| { let go = (sum as f64) < share * total as f64; sum += x; go }).count();
        println!("{k} entries make {}% of the steps", share * 100.0);
    }
    let rank_s: Vec<usize> = { let mut r = vec![0; states]; for (i, &s) in order.iter().enumerate() { r[s] = i } r };
    let rank_c: Vec<usize> = { let mut r = vec![0; COLS]; for (i, &c) in cols.iter().enumerate() { r[c] = i } r };
    println!("classes by use: {}", cols.iter().take(30).map(|&c| format!("{}:{:.1}", CLASSES.iter().find(|x| x.1 as usize == c).unwrap().0, 1000.0 * by_class[c] as f64 / total as f64)).collect::<Vec<_>>().join(" "));
    println!("states by use:");
    for &s in order.iter().take(24) {
        println!("   {:>5.1}  {}", 1000.0 * by_state[s] as f64 / total as f64, a.path[s]);
    }
    type Layout = (&'static str, Box<dyn Fn(usize, usize) -> usize>);
    let layouts: Vec<Layout> = vec![
        ("state rows, 8 bytes, as numbered", Box::new(|s, c| (s * COLS + c) * 8)),
        ("state rows, 8 bytes, hot classes first", { let r = rank_c.clone(); Box::new(move |s, c| (s * COLS + r[c]) * 8) }),
        ("class rows, 8 bytes, as numbered", Box::new(move |s, c| (c * (states + 11) + s) * 8)),
        ("class rows, 8 bytes, hot states first", { let r = rank_s.clone(); Box::new(move |s, c| (c * (states + 11) + r[s]) * 8) }),
        ("class rows, 4 bytes, hot states first", { let r = rank_s.clone(); Box::new(move |s, c| (c * (states + 11) + r[s]) * 4) }),
        ("state rows, 4 bytes, hot classes first", { let r = rank_c.clone(); Box::new(move |s, c| (s * COLS + r[c]) * 4) }),
    ];
    for (name, f) in &layouts {
        let mut line = format!("{name:<42}");
        let mut lines: HashMap<usize, u64> = HashMap::new();
        for (i, &x) in count.iter().enumerate() {
            if x > 0 {
                *lines.entry(f(i / COLS, i % COLS) / 64).or_default() += x;
            }
        }
        let mut v: Vec<u64> = lines.values().copied().collect();
        v.sort_by_key(|&x| std::cmp::Reverse(x));
        for share in [0.9, 0.99] {
            let mut sum = 0;
            let k = v.iter().take_while(|&&x| { let go = (sum as f64) < share * total as f64; sum += x; go }).count();
            line += &format!(" {k:>5} lines for {}%", share * 100.0);
        }
        for kb in [8, 16, 24] {
            let mut c = Cache { size: kb * 16, now: 0, at: HashMap::new(), misses: 0 };
            let mut seen = 0u64;
            for t in traces.iter().step_by(1 + traces.len() / 400) {
                for &(s, cl) in t.iter().take(20_000) {
                    c.touch(f(s as usize, cl as usize) / 64);
                    seen += 1;
                }
            }
            line += &format!("  {kb}K: {:>5.1}", 1000.0 * c.misses as f64 / seen as f64);
        }
        println!("{line}");
    }
}
