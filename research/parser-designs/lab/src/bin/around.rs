//! `around <file> <token> [n]`: the text around a token.
use lab::input::load;
use lab::tape::lex;
use oxc_lexer::Tokens;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let input = load(&a[1]);
    let mut tokens = Tokens::new();
    lex(&input, &mut tokens);
    let i: usize = a[2].parse().unwrap();
    let n: usize = a.get(3).map_or(10, |s| s.parse().unwrap());
    let s = tokens.spans();
    let (from, to) = (s[i.saturating_sub(n)].start as usize, s[(i + n).min(tokens.token_count() - 1)].end as usize);
    let at = s[i].start as usize;
    let show = |x: &[u8]| String::from_utf8_lossy(x).replace('\n', "\\n");
    println!("{}>>>{}", show(&input.bytes[from..at]), show(&input.bytes[at..to]));
}
