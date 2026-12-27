//! Which kinds of tokens send files through the slow path of v6, by file.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::skel6::Skel6;
use lab::skel6_tables::KNOWN;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut p = Skel6::default();
    let mut tokens = Tokens::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        let before = p.slow;
        let _ = p.parse(&t, &mut o);
        if p.slow == before {
            continue;
        }
        let mut why = vec![];
        for i in 1..t.n {
            let (a, x, y) = (t.kinds[i - 1], t.kinds[i], t.kinds[i + 1]);
            let mut say = |s: &str| {
                if why.len() < 4 {
                    why.push(format!("{s}: {}", (i.saturating_sub(3)..(i + 3).min(t.n)).map(|j| t.text(j)).collect::<Vec<_>>().join(" ").chars().take(60).collect::<String>()));
                }
            };
            if KNOWN[(x >> 4) as usize] != 0 {
                say("row");
            }
            if x >= 128 && matches!(a, k::Dot | k::OptionalChain) && !matches!(x, k::KwOf | k::KwAs | k::KwFrom) {
                say("dot");
            }
            if matches!(x, k::KwLet | k::KwVar | k::KwConst) && !matches!(y, k::Ident | k::LBrace | k::LBracket | k::KwOf | k::KwAs | k::KwFrom) {
                say("let");
            }
            if x == k::Colon && a == k::KwCase {
                say("case key");
            }
        }
        println!("{} tokens {}: {}", path, t.n, if why.is_empty() { "depth?".into() } else { why.join(" | ") });
    }
}
