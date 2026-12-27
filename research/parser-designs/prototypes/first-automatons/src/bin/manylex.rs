//! `manylex <files>...`: lexes every file twice (the second time traced), through one function that a tracer can find.
use lab::input::{Input, collect, load};
use lab::tape::lex;
use oxc_lexer::Tokens;

#[unsafe(no_mangle)]
#[inline(never)]
pub fn traced_parse(input: &Input, tokens: &mut Tokens) {
    lex(input, tokens);
    std::hint::black_box(&tokens);
}

fn main() {
    let mut tokens = Tokens::new();
    let inputs: Vec<Input> = collect(std::env::args().skip(1)).iter().map(|p| load(p)).collect();
    let mut total = 0;
    for i in &inputs {
        traced_parse(i, &mut tokens);
        total += tokens.token_count();
        println!("{} {}", tokens.token_count(), i.name);
    }
    println!("{total} total");
}
