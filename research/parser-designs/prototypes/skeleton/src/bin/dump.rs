//! Prints the tape of a file: token, role, link of recursive descent and of version 3, depth and level.
use lab::input::load;
use lab::lean::Tree;
use lab::parsers::{Parser, V3};
use lab::roles::NAMES;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let input = load(&std::env::args().nth(1).unwrap());
    let mut tokens = Tokens::new();
    lex(&input, &mut tokens);
    let pad = pad_kinds(&tokens);
    let t = tape(&input, &tokens, &pad);
    let (mut a, mut b) = (Out::with_len(t.n), Out::with_len(t.n));
    println!("rd {:?}", lab::rd::parse(&t, &mut a));
    let mut p = V3::default();
    println!("v3 {}", p.parse(&t, &mut b));
    let (depth, level) = p.lanes().unwrap();
    let x = Tree { t: &t, role: &b.role, link: &b.link, depth, level, norm: &lab::roles::NORM, comma: lab::lean::LEVELS.0, term: lab::lean::LEVELS.1 };
    for i in 0..t.n {
        let lv = unsafe { *level.add(i) };
        println!("{i:>5} {:<14} {:<12} {:>5} | {:<12} {:>5} d{} l{lv}", t.text(i), NAMES[a.role[i] as usize], a.link[i], NAMES[x.role(i) as usize], b.link[i], x.frame(i));
    }
}
