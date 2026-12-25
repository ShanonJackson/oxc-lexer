//! Simulates the first-level cache under the automaton's accesses for several layouts of its table:
//! `cache <file or directory>...`
use lab::auto::Auto;
use lab::input::{collect, load};
use lab::tape::{lex, pad_kinds, tape};
use lab::vpa::classes as c;
use std::collections::HashMap;

/// Least recently used, lines of 64 bytes.
struct Cache {
    ways: usize,
    sets: Vec<Vec<u64>>,
}
impl Cache {
    fn new(kb: usize, ways: usize) -> Self {
        Self { ways, sets: vec![Vec::new(); kb * 1024 / 64 / ways] }
    }
    fn hit(&mut self, addr: u64) -> bool {
        let line = addr / 64;
        let n = self.sets.len() as u64;
        let set = &mut self.sets[(line % n) as usize];
        if let Some(i) = set.iter().position(|&l| l == line) {
            let l = set.remove(i);
            set.push(l);
            return true;
        }
        if set.len() == self.ways {
            set.remove(0);
        }
        set.push(line);
        false
    }
}

fn main() {
    let mut p = Auto::default();
    // Per file the state and class of every token.
    let mut files: Vec<Vec<(u16, u8, u8)>> = Vec::new();
    let mut uses: HashMap<(u16, u8), u64> = HashMap::new();
    let mut total = 0u64;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = oxc_lexer::Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let Some(steps) = p.replay(&t) else { continue };
        for &(s, x, _) in &steps {
            *uses.entry((s, x)).or_default() += 1;
        }
        total += steps.len() as u64;
        files.push(steps);
    }
    let mut rows: HashMap<u16, u64> = HashMap::new();
    let mut cols = vec![0u64; c::COLS];
    for (&(s, x), &n) in &uses {
        *rows.entry(s).or_default() += n;
        cols[x as usize] += n;
    }
    let mut hot: Vec<_> = rows.iter().map(|(&s, &n)| (n, s)).collect();
    hot.sort_unstable_by(|a, b| b.cmp(a));
    let share = |v: &mut Vec<u64>, want: f64| {
        v.sort_unstable_by(|a, b| b.cmp(a));
        let mut sum = 0;
        v.iter().position(|&n| {
            sum += n;
            sum as f64 >= want * total as f64
        })
    };
    let mut e: Vec<u64> = uses.values().copied().collect();
    let mut r: Vec<u64> = rows.values().copied().collect();
    for want in [0.9, 0.99, 0.999] {
        println!("{:.1}% of {total} steps: {:?} entries, {:?} rows", want * 100.0, share(&mut e, want), share(&mut r, want));
    }
    let mut order: Vec<usize> = (0..c::COLS).collect();
    order.sort_by_key(|&x| std::cmp::Reverse(cols[x]));
    println!("classes by use: {:?}", order.iter().take(24).map(|&x| (x, cols[x] * 1000 / total)).collect::<Vec<_>>());
    let mut col = vec![0u64; c::COLS];
    for (new, &old) in order.iter().enumerate() {
        col[old] = new as u64;
    }
    let mut at: Vec<u64> = vec![0; 1 << 16];
    let place: HashMap<u16, u64> = hot.iter().enumerate().map(|(i, &(_, s))| (s, i as u64)).collect();
    println!("{:<44} {:>14} {:>14} {:>10}", "misses of the table per 1000 tokens", "32 KB, 8 ways", "48 KB, 12 ways", "pages 99%");
    for (name, layout) in [("as it is", 0), ("used rows first", 1), ("used rows first, 1152 bytes apart", 2), ("same with columns by use", 3), ("as it is with columns by use", 4), ("as the table really lies", 5)] {
        for s in 0..at.len() {
            let i = place.get(&(s as u16)).copied().unwrap_or(9000 + s as u64);
            at[s] = match layout {
                0 | 4 => s as u64 * 1024,
                5 => p.row_at((s as u16).min(p.states() as u16 - 1)) as u64,
                1 => i * 1024,
                _ => i * 1152,
            };
        }
        let addr = |s: u16, x: u8| 4096 + at[s as usize] + 8 * if layout == 3 || layout == 4 { col[x as usize] } else { x as u64 };
        let mut out = Vec::new();
        for (kb, ways) in [(32, 8), (48, 12)] {
            let mut cache = Cache::new(kb, ways);
            let mut miss = 0u64;
            let base = 16u64 << 20;
            const STRIDE: u64 = (1 << 23) + 64 * 37;
            for f in &files {
                let streams = match f.len() { 0..150 => 1, 150..400 => 2, 400..1500 => 4, 1500..3000 => 6, _ => 8 };
                let each = f.len() / streams;
                for i in 0..each {
                    for j in 0..streams {
                        let q = j * each + i;
                        let (s, x, d) = f[q];
                        cache.hit(base + q as u64);
                        cache.hit(base + STRIDE + q as u64);
                        cache.hit(base + 2 * STRIDE + 2 * q as u64);
                        cache.hit((j * 448) as u64 + 2 * d as u64);
                        miss += !cache.hit(addr(s, x)) as u64;
                    }
                }
            }
            out.push(miss as f64 * 1000.0 / total as f64);
        }
        let mut pages: HashMap<u64, u64> = HashMap::new();
        for (&(s, x), &n) in &uses {
            *pages.entry(addr(s, x) / 4096).or_default() += n;
        }
        let mut pages: Vec<u64> = pages.into_values().collect();
        println!("{name:<44} {:>14.1} {:>14.1} {:>10}", out[0], out[1], share(&mut pages, 0.99).unwrap_or(0));
    }
}
