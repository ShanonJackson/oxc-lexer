//! How often each role occurs. `hist <file or directory>...`
use lab::input::{collect, load};
use lab::oracle::fix_module;
use lab::parsers::{Parser, V3};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut h = [0usize; 256];
    let mut n = 0;
    // Tokens inside an expression statement or other expression context cannot be told apart cheaply; roles do.
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if !V3::default().parse(&t, &mut out) {
            continue;
        }
        for i in 0..t.n {
            h[NORM[out.role[i] as usize] as usize] += 1;
        }
        n += t.n;
    }
    let mut v: Vec<_> = (0..256).filter(|&r| h[r] > 0).map(|r| (h[r], NAMES[r])).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    let mut sum = 0.0;
    for (c, name) in v {
        let p = c as f64 * 100.0 / n as f64;
        sum += p;
        print!("{name} {p:.2} ({sum:.1})  ");
    }
    println!();
}
