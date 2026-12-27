//! Lists the files with fewer than 8 tokens, which the harness leaves out.
use lab::input::{collect, load};
use lab::tape::lex;
use oxc_lexer::Tokens;
fn main() {
    let mut tokens = Tokens::new();
    for path in collect(std::env::args().skip(1)) {
        lex(&load(&path), &mut tokens);
        if tokens.token_count() < 8 {
            println!("{path}");
        }
    }
}
