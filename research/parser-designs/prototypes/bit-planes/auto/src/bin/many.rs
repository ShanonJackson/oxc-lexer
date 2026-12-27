//! `many <parser> <files>...`: parses every file once, through one function that a tracer can find.
use lab::input::{collect, load};
use lab::parsers::{Parser, all};
use lab::tape::{Out, Tape, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

#[unsafe(no_mangle)]
#[inline(never)]
pub fn traced_parse(p: &mut dyn Parser, t: &Tape, out: &mut Out) -> bool {
    std::hint::black_box(p.parse(t, out))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut p = all().into_iter().find(|p| p.name() == a[1]).expect("unknown parser");
    let mut tokens = Tokens::new();
    let mut out = Out::with_len(1 << 21);
    p.reserve(1 << 21);
    let mut total = 0;
    for path in collect(a[2..].iter().cloned()) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        total += t.n;
        println!("{} {}", t.n, input.name);
        traced_parse(&mut *p, &t, &mut out);
    }
    println!("{total} total");
}
