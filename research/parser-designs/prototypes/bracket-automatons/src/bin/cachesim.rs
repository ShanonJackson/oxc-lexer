//! First-level cache misses of the automaton's loop, simulated: eight streams over full chunks, all accesses, LRU.
//! `cachesim <grammar file or ""> <paths>`; COLS=kind|dense picks how columns are laid out, ORDER=hot sorts states.
use lab::input::{collect, load};
use lab::pda::auto::{C, D, EACH, Pda, R, SLOT, SLOTS, STEP, STREAMS, TABLE};
use lab::pda::classes::{CLASS_OF, COLUMNS};
use lab::pda::r#gen::{Automaton, GRAMMAR, automaton};
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::HashMap;

struct Cache {
    ways: usize,
    sets: Vec<Vec<u64>>,
    misses: u64,
}
impl Cache {
    fn new(kb: usize, ways: usize) -> Self {
        Self { ways, sets: vec![Vec::new(); kb * 1024 / 64 / ways], misses: 0 }
    }
    fn touch(&mut self, addr: usize) -> bool {
        let line = addr as u64 / 64;
        let n = self.sets.len() as u64;
        let set = &mut self.sets[(line % n) as usize];
        if let Some(i) = set.iter().position(|&x| x == line) {
            let x = set.remove(i);
            set.push(x);
            return true;
        }
        if set.len() == self.ways {
            set.remove(0);
        }
        set.push(line);
        self.misses += 1;
        false
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let g = args.next().unwrap();
    let text = if g.is_empty() { GRAMMAR.to_string() } else { std::fs::read_to_string(&g).unwrap() };
    let a: Automaton = automaton(&text);
    let states = a.steps.len();
    let dense = std::env::var("COLS").is_ok_and(|x| x == "dense");
    let hot = std::env::var("ORDER").is_ok_and(|x| x == "hot");
    let files: Vec<String> = collect(args);
    let mut p = Pda::default();
    let mut tokens = Tokens::new();
    // Per file: columns and depths.
    let mut lanes: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut tokens_all = 0;
    for path in &files {
        let input = load(path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < STEP || tokens_all > 3_000_000 {
            continue;
        }
        let cols = p.columns(&t);
        let mut out = lab::tape::Out::with_len(t.n);
        let ast = p.ast(&t, out.role.as_mut_ptr());
        let depth: Vec<u8> = (0..t.n + 1).map(|i| unsafe { *ast.depth.add(i).sub(1) }).collect();
        tokens_all += t.n;
        lanes.push((cols, depth));
    }
    // How often each state and each entry is used.
    let mut uses: HashMap<(u16, u8), u64> = HashMap::new();
    let mut runs: Vec<Vec<(u16, u8)>> = Vec::new();
    let mut errors = 0;
    for (cols, depth) in &lanes {
        let mut slots = [0u16; 300];
        slots[0] = a.start;
        let mut v = Vec::with_capacity(cols.len());
        for i in 0..cols.len() {
            let d = depth[i] as usize;
            let s = slots[d];
            let e = a.steps[s as usize][CLASS_OF[cols[i] as usize] as usize];
            errors += (e.role == lab::roles::ERROR) as u32;
            (slots[d], slots[d + 1]) = if e.opens { (e.cont, e.next) } else { (e.next, 0) };
            v.push((s, cols[i]));
            *uses.entry((s, cols[i])).or_default() += 1;
        }
        runs.push(v);
    }
    let total: u64 = uses.values().sum();
    let mut per_state = vec![0u64; states];
    for (&(s, _), &n) in &uses {
        per_state[s as usize] += n;
    }
    let mut order: Vec<usize> = (0..states).collect();
    if hot {
        order.sort_by_key(|&s| std::cmp::Reverse(per_state[s]));
    }
    let mut place = vec![0; states];
    for (new, &old) in order.iter().enumerate() {
        place[old] = new;
    }
    let place_of = |s: u16, c: u8| -> usize {
        if dense { place[s as usize] * 96 * 8 + CLASS_OF[c as usize] as usize * 8 } else { place[s as usize] * COLUMNS * 8 + c as usize * 8 }
    };
    let mut v: Vec<u64> = uses.values().copied().collect();
    v.sort_by(|a, b| b.cmp(a));
    let need = |part: f64| {
        let mut sum = 0;
        v.iter().position(|&n| { sum += n; sum as f64 >= part * total as f64 }).unwrap() + 1
    };
    let mut lines: HashMap<usize, u64> = HashMap::new();
    for (&(s, c), &n) in &uses {
        *lines.entry(place_of(s, c) / 64).or_default() += n;
    }
    let mut l: Vec<u64> = lines.values().copied().collect();
    l.sort_by(|a, b| b.cmp(a));
    let line99 = { let mut sum = 0; l.iter().position(|&n| { sum += n; sum as f64 >= 0.99 * total as f64 }).unwrap() + 1 };
    println!("{states} states, {errors} errors, {tokens_all} tokens; entries for 90% / 99% / 99.9%: {} / {} / {}; lines for 99%: {line99}; states used {}", need(0.9), need(0.99), need(0.999), per_state.iter().filter(|&&n| n > 0).count());
    for (kb, ways) in [(48, 12), (32, 8)] {
        let mut c = Cache::new(kb, ways);
        let (mut table, mut lane, mut slot, mut count) = (0u64, 0u64, 0u64, 0u64);
        for (run, (_, depth)) in runs.iter().zip(&lanes) {
            for chunk in 0..run.len() / STEP {
                let base = chunk * STEP;
                for q in (0..EACH).step_by(2) {
                    for j in 0..STREAMS {
                        let i = j * EACH + q;
                        for u in 0..2 {
                            let (s, col) = run[base + i + u];
                            lane += !c.touch(D + i + u - 1) as u64;
                            lane += !c.touch(C + i + u) as u64;
                            slot += !c.touch(SLOTS + j * SLOT + 2 * depth[base + i + u] as usize) as u64;
                            table += !c.touch(TABLE + place_of(s, col)) as u64;
                        }
                        lane += !c.touch(R + 2 * i) as u64;
                    }
                }
                count += STEP as u64;
                // The other passes throw most of it out.
                for x in 0..kb * 1024 / 64 {
                    c.touch((1 << 30) + chunk * (1 << 20) + x * 64);
                }
            }
        }
        let per = |x: u64| 1000.0 * x as f64 / count as f64;
        println!("  {kb} KB, {ways} ways: misses per 1000 tokens: table {:.1}, lanes {:.1}, slots {:.1}", per(table), per(lane), per(slot));
    }
}
