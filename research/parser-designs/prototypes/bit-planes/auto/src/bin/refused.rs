//! Files recursive descent refuses, with the place: `refused <file or directory>...`
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
fn main() {
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = oxc_lexer::Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if let Err(at) = lab::rd::parse(&t, &mut o) {
            let near: Vec<_> = (at.saturating_sub(8)..(at + 6).min(t.n)).map(|j| if j == at { format!("»{}«", t.text(j)) } else { t.text(j).to_string() }).collect();
            println!("{path} ({}): token {at} of {}: {}", if input.module { "module" } else { "script" }, t.n, near.join(" ").chars().take(300).collect::<String>());
        }
    }
}
