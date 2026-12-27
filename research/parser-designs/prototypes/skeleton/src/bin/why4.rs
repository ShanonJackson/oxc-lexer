//! Where and why version 4 refuses a file.
use lab::input::{collect, load};
use lab::skel::Stop;
use lab::skel4::Skel4;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut b = Out::with_len(t.n);
        if let Err(Stop::Fallback(i, why)) = Skel4::default().parse(&t, &mut b) {
            let i = i as usize;
            let around: Vec<&str> = (i.saturating_sub(6)..(i + 7).min(t.n)).map(|j| t.text(j)).collect();
            println!("{path}: {i} of {} {why}: {}", t.n, around.join(" ").chars().take(160).collect::<String>());
        }
    }
}
