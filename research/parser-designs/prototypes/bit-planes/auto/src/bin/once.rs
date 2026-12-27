//! `once <parser> <file>`: ten runs for callgrind; prints the token count first.
use lab::input::load;
use lab::parsers::all;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let input = load(&a[2]);
    let mut tokens = Tokens::new();
    lex(&input, &mut tokens);
    let pad = pad_kinds(&input, &tokens);
    let t = tape(&input, &tokens, &pad);
    println!("{}", t.n);
    let mut out = Out::with_len(t.n);
    let mut p = all().into_iter().find(|p| p.name() == a[1]).expect("unknown parser");
    for _ in 0..10 {
        assert!(p.parse(&t, &mut out));
    }
}
