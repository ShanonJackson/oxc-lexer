//! `many <parser> <file or directory>...`: two runs over every file, for callgrind. Prints 2 * tokens / 10 first, so that
//! scripts/lines.py can treat it like `once`.
use lab::input::{collect, load};
use lab::parsers::all;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut p = all().into_iter().find(|p| p.name() == a[0]).expect("unknown parser");
    let step: usize = std::env::var("STEP").ok().and_then(|x| x.parse().ok()).unwrap_or(1);
    let mut tokens = Tokens::new();
    let mut n = 0;
    p.reserve(1 << 20);
    let mut out = Out::with_len(1 << 20);
    for f in collect(a[1..].iter().cloned()).into_iter().step_by(step) {
        let input = load(&f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n >= 1 << 20 {
            continue;
        }
        for _ in 0..2 {
            p.parse(&t, &mut out);
        }
        n += 2 * t.n;
    }
    println!("{}", n / 10);
}
