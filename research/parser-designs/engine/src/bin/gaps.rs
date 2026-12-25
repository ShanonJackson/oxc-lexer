//! The gaps between tokens that a one-byte newline test cannot judge, by the kinds around them: `gaps <paths>` (EXT=ts).
use lab::input::{collect, load};
use lab::kinds as k;
use lab::tape::{lex, pad_kinds, tape};
use lab::vpa::classes as c;
use std::collections::HashMap;
fn main() {
    let mut p = lab::engine::Engine::default();
    let (mut n, mut events, mut slow1, mut slow8) = (0, 0, 0, 0);
    let mut by: HashMap<String, usize> = HashMap::new();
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
        for i in 1..t.n {
            let x = t.kinds[i];
            let front = matches!(cl[i], c::ARROW | c::BAD | c::INCDEC | c::INC0 | c::BANG | c::UNOP | c::LB | c::LBN | c::LBI | c::LBM);
            let hit = matches!(cl[i], c::RETURN..=c::FROM | c::RET0 | c::INC0 | c::YIELD0 | c::BANG | c::UNOP | c::LBN) || x == k::LBracket && !matches!(t.kinds[i - 1], k::LBrace | k::LParen | k::Eq | k::Comma | k::LBracket);
            if !hit { continue; }
            events += 1;
            let j = i - front as usize;
            let gap = &t.src[t.spans[j].end as usize..t.spans[j + 1].start as usize];
            let nl = |b: &u8| *b == b'\n' || *b == b'\r';
            if gap.len() <= 1 || nl(&gap[0]) { continue; }
            slow1 += 1;
            if gap.iter().take(8).any(|b| *b == b'\n') { } else { slow8 += 1; }
            let name = |x: u8| format!("{:?}", unsafe { std::mem::transmute::<u8, oxc_lexer::TokenKind>(x) });
            let text: String = String::from_utf8_lossy(gap).chars().take(12).collect();
            *by.entry(format!("{} {:?} {}", name(t.kinds[j]), text, name(t.kinds[j + 1]))).or_default() += 1;
        }
    }
    let per = |x: usize| x as f64 * 1000.0 / n as f64;
    println!("per 1000 tokens: events {:.2}, one byte is not enough {:.2}, eight are not {:.2}", per(events), per(slow1), per(slow8));
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (s, c) in v.iter().take(25) { println!("{:7.3} {s}", per(*c)); }
}
