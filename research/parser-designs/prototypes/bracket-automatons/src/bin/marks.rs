//! How often the automaton marks a token for a second look, by role, and how far right sides reach.
use lab::input::{collect, load};
use lab::roles::NAMES;
use lab::tape::{Out, lex, pad_kinds, tape};

use lab::vpa::generator::*;
use lab::vpa::*;
use oxc_lexer::Tokens;
use std::collections::BTreeMap;

fn main() {
    let a = machine();
    let arena = Arena::default();
    let mut tokens = Tokens::new();
    let mut marks: BTreeMap<(u8, u8), usize> = BTreeMap::new();
    let mut ops: BTreeMap<&str, [usize; 6]> = BTreeMap::new();
    let (mut n_all, mut files) = (0usize, 0usize);
    let mut pairs = [0usize; 5];
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        let l = lanes(&arena, &t, &mut out);
        if t.n < 8 || slow::classify(&t, l).is_err() {
            continue;
        }
        slow::run(a, l);
        for i in 0..t.n {
            let raw = out.role[i];
            if (SPECIAL..255).contains(&raw) {
                *marks.entry(a.special[(raw - SPECIAL) as usize]).or_default() += 1;
            }
        }
        if post::finish(&t, &mut out, l).is_err() {
            continue;
        }
        n_all += t.n;
        files += 1;
        for i in 0..t.n {
            use lab::roles::*;
            let r = NORM[out.role[i] as usize];
            let group = match r {
                BIN => "binary",
                UNARY | PREFIX | AWAIT => "unary",
                ASSIGN | INIT | DEFAULT | FIELD => "=",
                ARROW => "=>",
                COND_C => "cond :",
                _ => {
                    let c = unsafe { *l.c.add(i) };
                    if opens(c) {
                        let d = out.link[i] as usize - i;
                        pairs[if d == 1 { 0 } else if d == 2 { 1 } else if d <= 12 { 2 } else if d <= 32 { 3 } else { 4 }] += 1;
                    }
                    continue;
                }
            };
            let d = out.link[i] as usize - i;
            let e = ops.entry(group).or_default();
            e[if d <= 2 { 0 } else if d <= 4 { 1 } else if d <= 12 { 2 } else if d <= 32 { 3 } else if d <= 64 { 4 } else { 5 }] += 1;
        }
    }
    let per = |x: usize| 1000.0 * x as f64 / n_all as f64;
    println!("{files} files, {n_all} tokens. Marked tokens per 1000:");
    let mut v: Vec<_> = marks.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("all {:.2}", per(v.iter().map(|x| x.1).sum()));
    for ((r, why), n) in v {
        println!("  {:<16} {}{} {:.3}", NAMES[r as usize], if why & CHECK != 0 { "check " } else { "" }, if why & ASI != 0 { "newline" } else { "" }, per(n));
    }
    println!("distance of the right end, per 1000 tokens: <=2, <=4, <=12, <=32, <=64, more");
    for (g, e) in ops {
        println!("  {g:<8} {}  all {:.1}", e.map(|x| format!("{:>7.2}", per(x))).join(""), per(e.iter().sum()));
    }
    println!("brackets at distance 1, 2, <=12, <=32, more: {}", pairs.map(|x| format!("{:.1} ", per(x))).join(""));
}
