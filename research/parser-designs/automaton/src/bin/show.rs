//! `show <file> <from> <to>`: classes, depths and roles of some tokens.
use automaton::auto::{Auto, classes};
use automaton::input::load;
use automaton::roles::NAMES;
use automaton::tape::{Out, lex, pad_kinds, tape};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let input = load(&a[1]);
    let mut tokens = oxc_lexer::Tokens::new();
    lex(&input, &mut tokens);
    let pad = pad_kinds(&tokens);
    let t = tape(&input, &tokens, &pad);
    let mut out = Out::with_len(t.n);
    let mut auto = Auto::default();
    println!("{:?}", auto.parse(&t, &mut out));
    let (from, to) = (a[2].parse().unwrap_or(0), a[3].parse().unwrap_or(t.n));
    for i in from..to.min(t.n) {
        let (class, depth) = auto.lanes(i);
        println!("{i:>6} {:<18} {:<7} {depth:>3} {}", t.text(i).chars().take(18).collect::<String>().replace('\n', "\\n"), classes(class), NAMES[out.role[i] as usize]);
    }
}
