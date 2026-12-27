//! How many of the mutants that recursive descent refuses are seen by the tables of the opener loop, by the scalar look at
//! two operands in a row, and by the error plane. `catch <files or directories>`; SECS, SEED, MAX, SHOW, EDITS (1).
use lab::bits::Bits;
use lab::input::{Input, collect, load};
use lab::parsers::all;
use lab::tape::{Out, lex, pad_kinds, tape};
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 32) * n as u64 >> 32) as usize
    }
}
fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    let (secs, max, show, edits) = (env("SECS", 20) as f64, env("MAX", 500), env("SHOW", 0), env("EDITS", 1));
    let mut rng = Rng(env("SEED", 1) as u64 * 0x9E37_79B9_7F4A_7C15 | 1);
    let mut parsers = all();
    assert_eq!(parsers[0].name(), "rd");
    let mut b = Bits::default();
    b.check = 2;
    let mut tokens = oxc_lexer::Tokens::new();
    let mut files: Vec<(Vec<(String, bool)>, bool)> = Vec::new();
    // Edits take tokens from the files, so that they come as often as in real code.
    let mut pool: Vec<String> = Vec::new();
    for path in collect(std::env::args().skip(1)) {
        if std::fs::metadata(&path).unwrap().len() as usize > max * 40 {
            continue;
        }
        let input = load(&path);
        lex(&input, &mut tokens);
        let n = tokens.token_count();
        if n > max || n < 4 || !tokens.diagnostics().is_empty() {
            continue;
        }
        let Ok(text) = std::str::from_utf8(&input.bytes[..input.len]) else { continue };
        let s = tokens.spans();
        let list: Vec<(String, bool)> = (0..n)
            .map(|i| {
                let gap = &text[if i > 0 { s[i - 1].end } else { 0 } as usize..s[i].start as usize];
                (text[s[i].start as usize..s[i].end as usize].to_string(), gap.contains('\n'))
            })
            .collect();
        for _ in 0..n / 8 {
            pool.push(list[rng.below(n)].0.clone());
        }
        files.push((list, input.module));
    }
    let mut out = Out::with_len(8 * max);
    // By kind of edit: refused by rd, by brackets and opener tables, two operands, error plane alone, look, valid and refused, valid
    let mut n = [[0usize; 8]; 6];
    let mut rules = [0usize; 32];
    let mut only = [0usize; 32];
    let start = Instant::now();
    let mut shown = 0;
    while start.elapsed().as_secs_f64() < secs {
        let at = rng.below(files.len());
        let mut v = files[at].0.clone();
        let mut edit = 0;
        let mut place = 0;
        for _ in 0..edits {
            let i = rng.below(v.len());
            place = i;
            edit = rng.below(5);
            match edit {
                0 => drop(v.remove(i)),
                1 => v.insert(i, v[i].clone()),
                2 => {
                    if i > 0 {
                        v.swap(i - 1, i)
                    }
                }
                3 => v.insert(i, (pool[rng.below(pool.len())].clone(), false)),
                _ => v[i].0 = pool[rng.below(pool.len())].clone(),
            }
        }
        let mut bytes = Vec::new();
        for (s, nl) in &v {
            bytes.push(if *nl { b'\n' } else { b' ' });
            bytes.extend_from_slice(s.as_bytes());
        }
        let len = bytes.len();
        bytes.resize(len + oxc_lexer::PAD, 0);
        let input = Input { name: String::new(), bytes, len, module: files[at].1 };
        lex(&input, &mut tokens);
        if !tokens.diagnostics().is_empty() || tokens.token_count() + 600 > 8 * max {
            continue;
        }
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let ok = parsers[0].parse(&t, &mut out);
        b.fired = 0;
        b.seen.clear();
        b.reserve(t.n);
        let r = b.parse(&t, &mut out);
        let c = &mut n[edit];
        // Bits 30 and 31: scalar looks. The error plane reports at its end, everything else at once.
        let table = matches!(&r, Err(e) if !format!("{e:?}").contains("error plane"));
        let plane = b.fired & 0x3FFF_FFFF != 0;
        let (look, two) = (b.fired >> 30 & 1 != 0, b.fired >> 31 != 0);
        if ok {
            c[7] += 1;
            c[5] += table as usize;
            c[6] += (!table && b.fired != 0) as usize;
        } else {
            c[0] += 1;
            c[1] += table as usize;
            if !table {
                c[2] += two as usize;
                c[3] += (plane | look) as usize;
                c[4] += (two | plane | look) as usize;
                for r in 0..32 {
                    rules[r] += (b.fired >> r & 1) as usize;
                    only[r] += (b.fired == 1 << r) as usize;
                }
            }
        }
        if (ok && !table && b.fired != 0) || (!ok && !table && b.fired == 0) {
            shown += !ok as usize;
            if if ok { env("FALSE", 0) > 0 } else { shown <= show } {
                let text: Vec<String> = (place.saturating_sub(12)..(place + 10).min(v.len()))
                    .map(|i| format!("{}{}{}", if v[i].1 { "\\n" } else { "" }, if i == place { ">>" } else { "" }, v[i].0.chars().take(30).collect::<String>().replace('\n', " ")))
                    .collect();
                println!("{} {} {:x} {:?}: {}", if ok { "FALSE ALARM" } else { "missed" }, ["delete", "double", "swap", "insert", "replace"][edit], b.fired, b.seen.iter().map(|s| (s.0, t.text(s.1 as usize))).collect::<Vec<_>>(), text.join(" "));
            }
        }
    }
    let mut sum = [0usize; 8];
    println!("edit       rd refuses   tables  +two operands  planes(+look)  tables, planes or two operands   valid  refused by tables  false alarms");
    for (e, c) in n.iter().enumerate().take(5) {
        for i in 0..8 {
            sum[i] += c[i];
        }
        let p = |x: usize| 100.0 * x as f64 / c[0].max(1) as f64;
        println!("{:<10} {:>8}   {:5.1}%  {:5.1}%  {:5.1}%  {:5.1}%   {:>7} {:>6} {:>4}", ["delete", "double", "swap", "insert", "replace"][e], c[0], p(c[1]), p(c[2]), p(c[3]), p(c[1] + c[4]), c[7], c[5], c[6]);
    }
    let p = |x: usize| 100.0 * x as f64 / sum[0].max(1) as f64;
    println!("{:<10} {:>8}   {:5.1}%  {:5.1}%  {:5.1}%  {:5.1}%   {:>7} {:>6} {:>4}", "all", sum[0], p(sum[1]), p(sum[2]), p(sum[3]), p(sum[1] + sum[4]), sum[7], sum[5], sum[6]);
    for r in 0..32 {
        if rules[r] > 0 {
            println!("rule {r:>2}: {:5.1}% , alone {:5.1}%", p(rules[r]), p(only[r]));
        }
    }
}
