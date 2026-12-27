//! Right sides longer than 32 tokens: what they start with. `fars <file or directory>...`
use lab::bits::Bits;
use lab::input::{collect, load};
use lab::kinds as k;
use lab::rb::*;
use lab::roles as r;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::BTreeMap;

fn main() {
    let mut p = Bits::default();
    let mut tokens = Tokens::new();
    let mut c: BTreeMap<String, u64> = BTreeMap::new();
    let mut n = 0u64;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if p.parse(&t, &mut out).is_err() {
            continue;
        }
        n += t.n as u64;
        let s = p.depth();
        let d = |i: usize| unsafe { *s.add(i) as i32 };
        for i in 0..t.n {
            let role = NORMB[out.role[i] as usize];
            let front = if i == 0 { 0 } else { d(i - 1) };
            match role {
                r::VAR => *c.entry("var".into()).or_default() += 1,
                r::DSEP => *c.entry("declarator comma".into()).or_default() += 1,
                r::SEQ => *c.entry("sequence comma".into()).or_default() += 1,
                _ => {}
            }
            if matches!(role, r::BIN | r::ASSIGN | r::INIT | r::DEFAULT | r::FIELD | r::ARROW | r::UNARY | r::PREFIX | r::COND_C | r::YIELD | r::AWAIT) {
                *c.entry("operators".into()).or_default() += 1;
                let e = out.link[i] as usize;
                if e - i > 32 {
                    let name = r::NAMES[role as usize];
                    let a = i + 1;
                    let what = if d(a) > d(a - 1) {
                        let q = out.link[a] as usize + 1;
                        if q == e { "bracket" } else if e - q < 32 { "bracket and more" } else { "bracket and much more" }
                    } else if t.kinds[a] == k::KwFunction { "function" } else if t.kinds[a] == k::KwAsync { "async" }
                    else if d(a + 1) > d(a) {
                        let q = out.link[a + 1] as usize + 1;
                        if q == e { "x bracket" } else if e - q < 32 { "x bracket and more" } else { "x bracket and much more" }
                    } else { "else" };
                    *c.entry(format!("far {what}")).or_default() += 1;
                    *c.entry(format!("far {name}")).or_default() += 1;
                    let _ = front;
                }
            }
        }
    }
    println!("{n} tokens; per 1000:");
    let mut v: Vec<_> = c.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (name, x) in v.iter().take(40) {
        println!("  {name:<34} {:8.3}", *x as f64 * 1000.0 / n as f64);
    }
}
