//! What stands between `<` and `>`, behind `) :` and so on, by frequency: `freq <paths>` (EXT=ts).
use lab::input::{collect, load};
use lab::kinds as k;
use lab::tape::{lex, pad_kinds, tape};
use lab::vpa::classes as c;
use std::collections::HashMap;
fn name(x: u8) -> String {
    if x == k::Ident || x == k::IdentEscaped || x >= k::KwAs && x != k::Invalid { return "n".into(); }
    // SAFETY: the lexer made it.
    let n = format!("{:?}", unsafe { std::mem::transmute::<u8, oxc_lexer::TokenKind>(x) });
    n
}
fn main() {
    let mut p = lab::engine::Engine::default();
    let mut lists: HashMap<String, usize> = HashMap::new();
    let mut rets: HashMap<String, usize> = HashMap::new();
    let mut casts: HashMap<String, usize> = HashMap::new();
    let mut words: HashMap<String, usize> = HashMap::new();
    let mut lines: HashMap<String, usize> = HashMap::new();
    let (mut n, mut asks) = (0, 0);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = oxc_lexer::Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = lab::tape::Out::with_len(t.n);
        if p.parse(&t, &mut o).is_err() { continue; }
        n += t.n;
        let cl = p.classes(t.n);
        let dl = p.snapshot(&o, t.n)[1].clone();
        for i in 1..t.n {
            let d = dl[i - 1];
            match cl[i] {
                c::LT | c::LTN | c::LTP => {
                    let e = (i + 1..t.n).find(|&j| dl[j] <= d).unwrap();
                    let inner: Vec<_> = if e - i > 6 { vec!["long".to_string()] } else { t.kinds[i + 1..e].iter().map(|&x| name(x)).collect() };
                    *lists.entry(format!("{} | {}", inner.join(" "), name(t.kinds[e + 1]))).or_default() += 1;
                }
                c::RTO | c::ASOF => {
                    let e = (i + 1..t.n).find(|&j| dl[j] <= d).unwrap();
                    let inner: Vec<_> = if e - i > 5 { vec!["long".to_string()] } else { t.kinds[i + 1..=e].iter().map(|&x| name(x)).collect() };
                    *if cl[i] == c::RTO { &mut rets } else { &mut casts }.entry(format!("{} | {}", inner.join(" "), name(t.kinds[e + 1]))).or_default() += 1;
                }
                c::QUES => asks += 1,
                _ => {}
            }
            let x = t.kinds[i];
            if matches!(cl[i], c::TYPE..=c::READONLY | c::IS..=c::IMPLS) {
                *words.entry(format!("{:?} {}", name(t.kinds[i - 1]), lab::tape::Tape::text(&t, i))).or_default() += 1;
            }
            if matches!(cl[i], c::RETURN..=c::FROM | c::RET0 | c::INC0 | c::YIELD0 | c::BANG | c::UNOP | c::LBN) || x == k::LBracket && !matches!(t.kinds[i - 1], k::LBrace | k::LParen | k::Eq | k::Comma | k::LBracket) {
                *lines.entry(name(x)).or_default() += 1;
            }
        }
    }
    let per = |x: usize| x as f64 * 1000.0 / n as f64;
    for (what, m) in [("lists", lists), ("return types", rets), ("casts", casts), ("words", words), ("line breaks", lines)] {
        let total: usize = m.values().sum();
        println!("== {what}: {:.2} per 1000 tokens", per(total));
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        let mut by: HashMap<String, usize> = HashMap::new();
        for (s, c) in &v { *by.entry(s.split(" | ").next().unwrap().to_string()).or_default() += c; }
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by(|a, b| b.1.cmp(&a.1));
        println!("   {}", by.iter().take(14).map(|(s, c)| format!("[{s}] {:.2}", per(*c))).collect::<Vec<_>>().join("  "));
        println!("   {}", v.iter().take(24).map(|(s, c)| format!("[{s}] {:.2}", per(*c))).collect::<Vec<_>>().join("  "));
    }
    println!("asks {:.2}", per(asks));
}
