//! Largest depth and first odd bracket of files, by a plain stack.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::tape::{lex, pad_kinds, tape};
fn main() {
    let mut tokens = oxc_lexer::Tokens::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let (mut stack, mut deepest) = (Vec::new(), (0, 0));
        for i in 0..t.n {
            match t.kinds[i] {
                k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked | k::Question | k::KwCase => stack.push(t.kinds[i]),
                k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked => {
                    stack.pop();
                }
                k::Colon if matches!(stack.last(), Some(&(k::Question | k::KwCase))) => {
                    stack.pop();
                }
                _ => {}
            }
            deepest = deepest.max((stack.len(), i));
        }
        // Where the depth lane of the parser leaves the stack's.
        let mut p = lab::skel7::Skel7::default();
        let mut out = lab::tape::Out::with_len(t.n);
        let ok = p.parse(&t, &mut out).is_ok();
        let mut d = 0i32;
        let mut stack = Vec::new();
        for i in 0..t.n {
            match t.kinds[i] {
                k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked | k::Question | k::KwCase => stack.push(t.kinds[i]),
                k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked => {
                    stack.pop();
                }
                k::Colon if matches!(stack.last(), Some(&(k::Question | k::KwCase))) => {
                    stack.pop();
                }
                _ => {}
            }
            d = stack.len() as i32;
            let s = unsafe { *p.depth().add(i) } as i32;
            if s != d {
                let text: Vec<_> = (i.saturating_sub(12)..(i + 9).min(t.n)).map(|j| t.text(j).chars().take(14).collect::<String>()).collect();
                println!("  accepted {ok}, slow {}: token {i} depth {d}, lane {s}: {}", p.slow, text.join(" "));
                break;
            }
        }
        let _ = d;
        println!("{path}: {} tokens, deepest {} at {}, {} open at the end", t.n, deepest.0, deepest.1, stack.len());
    }
}
