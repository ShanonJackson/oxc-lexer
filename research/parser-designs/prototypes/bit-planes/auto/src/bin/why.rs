//! Where and why the skeleton parser refuses a file.
use lab::input::{collect, load};
use lab::skel3::{Skel3, Stop};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut b = Out::with_len(t.n);
        if let Err(Stop::Fallback(i, why)) = Skel3::default().parse(&t, &mut b) {
            let i = i as usize;
            let around: Vec<&str> = (i.saturating_sub(6)..(i + 7).min(t.n)).map(|j| t.text(j)).collect();
            println!("{path}: {i} of {} {why}: {}", t.n, around.join(" ").chars().take(160).collect::<String>());
        }
        if let Err(at) = lab::rd::parse(&t, &mut b) {
            println!("{path}: rd stops at {at} of {}: {}", t.n, (at.saturating_sub(6)..(at + 7).min(t.n)).map(|j| t.text(j)).collect::<Vec<_>>().join(" ").chars().take(160).collect::<String>());
        }
    }
}
