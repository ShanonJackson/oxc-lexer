//! `lanes <file>`: every token with what the parser of the chosen format stores for it.
use lab::input::load;
use lab::roles::NAMES;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    for path in std::env::args().skip(1) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        let mut p = lab::view::Reader::default();
        if !p.parse(&t, &mut out) {
            println!("refused");
            continue;
        }
        println!("{path}, module {}, by recursive descent: {}", t.module, p.fell_back());
        // SAFETY: the lanes of this parse.
        let a = unsafe { p.ast(&t, &out) };
        for i in 0..=a.n {
            let text = if i < a.n { a.text(i) } else { "" };
            println!("{i:5} {:<14} {:<14} link {:5} raw {:3} frame {:3} level {:3} near {:3} ended {}", text.chars().take(14).collect::<String>().replace('\n', "~"), NAMES[a.role(i) as usize], if lab::SPANS { 0 } else { a.link(i) }, a.raw[i], a.frames[i], if lab::SPANS { a.levels[i] & 15 } else { a.levels[i] }, a.near.get(i).copied().unwrap_or(0), a.ended(i));
        }
    }
}
