//! `toks <file>...`: the tokens as the lexer gives them, before any parser.
use lab::input::load;
use lab::oracle::{fix_module, parse, text};
use lab::tape::lex;
use oxc_allocator::Allocator;
use oxc_lexer::Tokens;

fn main() {
    for path in std::env::args().skip(1) {
        let mut input = load(&path);
        fix_module(&mut input);
        let ok = parse(&Allocator::default(), text(&input).unwrap(), input.module).map(|_| ()).map_err(|e| e.to_string().lines().next().unwrap_or("").to_string());
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let v: Vec<String> = (0..tokens.token_count()).map(|i| String::from_utf8_lossy(&input.bytes[tokens.spans()[i].start as usize..tokens.spans()[i].end as usize]).replace('\n', "~")).collect();
        println!("{path}: oxc_parser {ok:?}\n   {}", v.join(" | "));
    }
}
