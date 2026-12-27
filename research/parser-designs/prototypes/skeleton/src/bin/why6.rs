//! Prints why v6 refuses files, with the token and its line, and counts the reasons.
use lab::input::{collect, load};
use lab::skel6::{Skel6, Stop};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::BTreeMap;
fn main() {
    let mut p = Skel6::default();
    let mut tokens = Tokens::new();
    let mut count: BTreeMap<&'static str, usize> = BTreeMap::new();
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
    let mut shown = 0;
    let (mut slow, mut slow_tokens) = (0, 0);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        let before = p.slow;
        let r = p.parse(&t, &mut o);
        if p.slow > before {
            slow += 1;
            slow_tokens += t.n;
        }
        if let Err(Stop::Fallback(i, why)) = r {
            *count.entry(why).or_default() += 1;
            if shown < show {
                shown += 1;
                let i = (i as usize).min(t.n.saturating_sub(1));
                let line = t.src[..t.spans[i].start as usize].iter().filter(|&&c| c == b'\n').count() + 1;
                let near: Vec<&str> = (i.saturating_sub(6)..(i + 7).min(t.n)).map(|j| t.text(j)).collect();
                println!("{path}:{line} token {i} {why}: {}", near.join(" ").chars().take(120).collect::<String>());
            }
        }
    }
    println!("{count:?}; {slow} files with {slow_tokens} tokens took the slow path");
}
