//! Why `bits` hands files to the fallback: `why <file or directory>...`.
use lab::input::{collect, load};
use lab::skel::Stop;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::BTreeMap;

fn main() {
    let mut p = lab::bits::Bits::default();
    let mut reasons: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut shown = 0;
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if let Err(Stop::Fallback(i, why)) = p.parse(&t, &mut out) {
            *reasons.entry(why).or_default() += 1;
            if shown < show {
                shown += 1;
                let i = i as usize;
                let around: Vec<String> = (i.saturating_sub(8)..(i + 8).min(t.n))
                    .map(|j| { let s: String = t.text(j).chars().take(12).collect(); if j == i { format!("»{s}«") } else { s } })
                    .collect();
                println!("{why} at {i} in {path}: {}", around.join(" "));
            }
        }
    }
    println!("{reasons:?}");
}
