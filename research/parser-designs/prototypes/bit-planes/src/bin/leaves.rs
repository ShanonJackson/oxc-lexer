//! Which openers a scalar loop still has to visit when leaf brackets are handled in planes.
//! `leaves <file or directory>...`
use lab::bits::Bits;
use lab::input::{collect, load};
use lab::kinds as k;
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
        let before = |i: usize| if i == 0 { 0 } else { d(i - 1) };
        let is_open = |i: usize| i < t.n && d(i) > before(i);
        let is_close = |i: usize| i < t.n && d(i) < before(i);
        let mut last_event = usize::MAX;
        for i in 0..t.n {
            if !is_open(i) && !is_close(i) {
                continue;
            }
            if is_close(i) && last_event != usize::MAX && is_open(last_event) {
                let o = last_event;
                let prev_close = o > 0 && is_close(o - 1);
                let next_open = is_open(i + 1);
                let kind = t.kinds[o];
                let group = match kind {
                    k::LParen => "(",
                    k::LBracket => "[",
                    k::LBrace => "{",
                    k::Question => "?",
                    k::KwCase => "case",
                    _ => "`",
                };
                let what = match (prev_close, next_open) {
                    (false, false) => "alone",
                    (true, false) => "closer before",
                    (false, true) => "opener behind",
                    (true, true) => "both",
                };
                *c.entry(format!("leaf {what}")).or_default() += 1;
                *c.entry(format!("leaf {group} {what}")).or_default() += 1;
                if !prev_close && !next_open {
                    let pk = if o == 0 { 0 } else { t.kinds[o - 1] };
                    let name = if pk < 0x20 { "operand".to_string() } else { format!("{pk:02x}") };
                    *c.entry(format!("alone {group} after {name}")).or_default() += 1;
                }
            } else if is_close(i) {
                *c.entry("non-leaf pair".into()).or_default() += 1;
            }
            last_event = i;
        }
    }
    println!("{n} tokens; per 1000:");
    let mut v: Vec<_> = c.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (name, x) in v.iter().take(70) {
        println!("  {name:<34} {:8.3}", *x as f64 * 1000.0 / n as f64);
    }
}
