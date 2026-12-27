//! What it would cost to use the lexer's kinds as columns of the table instead of merged classes: cache lines touched
//! and simulated misses, per 1000 tokens.
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes::*;
use lab::vpa::*;
use oxc_lexer::Tokens;
use std::collections::HashMap;

/// Set-associative LRU: 64-byte lines, `ways` per set.
struct Cache {
    sets: Vec<Vec<(usize, u64)>>,
    ways: usize,
    now: u64,
    misses: u64,
}
impl Cache {
    fn new(kb: usize, ways: usize) -> Self {
        Self { sets: vec![Vec::new(); kb * 16 / ways], ways, now: 0, misses: 0 }
    }
    fn touch(&mut self, line: usize) {
        self.now += 1;
        let n = self.sets.len();
        let s = &mut self.sets[line % n];
        if let Some(e) = s.iter_mut().find(|e| e.0 == line) {
            e.1 = self.now;
            return;
        }
        self.misses += 1;
        if s.len() == self.ways {
            let i = (0..s.len()).min_by_key(|&i| s[i].1).unwrap();
            s.swap_remove(i);
        }
        s.push((line, self.now));
    }
}

fn main() {
    let a = machine();
    let states = a.steps.len();
    let mut tokens = Tokens::new();
    let arena = Arena::default();
    let mut traces: Vec<Vec<(u16, u8, u8)>> = Vec::new();
    let mut total = 0usize;
    let mut extra: HashMap<u8, usize> = HashMap::new();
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
            let v = if KC[t.kinds[i] as usize] == c { t.kinds[i] } else { 96 + { let n = extra.len(); *extra.entry(c).or_insert(n) } as u8 };
            trace.push((s as u16, c, v));
            let back = stack[d];
            stack[d + 1] = e.cont;
            s = if (RP..=COLC).contains(&c) { back } else { e.next } as usize;
        }
        total += t.n;
        traces.push(trace);
    }
    println!("{total} tokens, {states} states, {} classes that are no kinds", extra.len());
    // Kinds by how often they occur, for a layout that puts frequent ones side by side.
    type Layout<'a> = (&'a str, Box<dyn Fn(&(u16, u8, u8)) -> usize>);
    let layouts: Vec<Layout> = vec![
        ("classes, 8 bytes", Box::new(|&(s, c, _)| (s as usize * COLS + c as usize) * 8)),
        ("kinds, 8 bytes, 216 columns", Box::new(|&(s, _, v)| (s as usize * 216 + v as usize) * 8)),
    ];
    for (name, f) in &layouts {
        let mut count: HashMap<usize, u64> = HashMap::new();
        let mut lines: HashMap<usize, u64> = HashMap::new();
        for t in &traces {
            for x in t {
                *count.entry(f(x)).or_default() += 1;
                *lines.entry(f(x) / 64).or_default() += 1;
            }
        }
        let need = |m: &HashMap<usize, u64>, share: f64| {
            let mut v: Vec<u64> = m.values().copied().collect();
            v.sort_by_key(|&x| std::cmp::Reverse(x));
            let mut sum = 0;
            v.iter().take_while(|&&x| { let go = (sum as f64) < share * total as f64; sum += x; go }).count()
        };
        let mut s = format!("{name:<30} entries {} lines {}; 99%: entries {} lines {}", count.len(), lines.len(), need(&count, 0.99), need(&lines, 0.99));
        for (kb, ways) in [(16, 8), (24, 8), (32, 8), (48, 12)] {
            let mut c = Cache::new(kb, ways);
            let mut seen = 0u64;
            for t in traces.iter().step_by(1 + traces.len() / 400) {
                for x in t.iter().take(20_000) {
                    c.touch(f(x) / 64);
                    seen += 1;
                }
            }
            s += &format!("  {kb}K: {:.1}", 1000.0 * c.misses as f64 / seen as f64);
        }
        println!("{s}");
    }
}
