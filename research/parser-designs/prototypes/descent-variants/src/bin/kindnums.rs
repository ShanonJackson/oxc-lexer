//! Numbers of the token kinds, their classes, and how often they occur.
use lab::input::{collect, load};
use lab::tape::lex;
use oxc_lexer::Tokens;
fn main() {
    let mut count = vec![0u64; 256];
    let mut tokens = Tokens::new();
    for f in collect(std::env::args().skip(1)) {
        let input = load(&f);
        lex(&input, &mut tokens);
        for k in tokens.kinds() {
            count[*k as u8 as usize] += 1;
        }
    }
    let total: u64 = count.iter().sum();
    for i in 0..256usize {
        if i < 96 || (i >= 128 && i < 210) {
            let k: oxc_lexer::TokenKind = unsafe { std::mem::transmute(i as u8) };
            println!("{i:3} {i:#04x} {:20} class {:3} {:8.3}%", format!("{k:?}"), lab::ra::RC[i], 100.0 * count[i] as f64 / total as f64);
        }
    }
}
