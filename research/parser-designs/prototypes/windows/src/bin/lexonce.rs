//! Lexes a file ten times, for callgrind; prints the token count first.
use lab::input::load;
use lab::tape::lex;
use oxc_lexer::Tokens;
fn main() {
    let input = load(&std::env::args().nth(1).unwrap());
    let mut tokens = Tokens::new();
    for _ in 0..10 {
        lex(&input, &mut tokens);
    }
    println!("{}", tokens.token_count());
}
