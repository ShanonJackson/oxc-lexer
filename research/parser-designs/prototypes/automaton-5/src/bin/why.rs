//! For people: how the table with pairs reads the tokens around one of a file: `why <file> <token>`.
use lab::auto::{Auto, classes, path};
use lab::input::load;
use lab::tape::{Out, lex, pad_kinds, tape};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let at: usize = a[1].parse().unwrap();
    let input = load(&a[0]);
    let mut tokens = oxc_lexer::Tokens::new();
    lex(&input, &mut tokens);
    let pad = pad_kinds(&tokens);
    let t = tape(&input, &tokens, &pad);
    let mut p = Auto::default();
    let mut o = Out::with_len(t.n);
    let r = p.parse(&t, &mut o);
    println!("{r:?} of {} tokens", t.n);
    let codes: Vec<u8> = (0..t.n).map(|i| p.code(i)).collect();
    let steps = p.replay(&t).expect("the automaton refuses it, too");
    for i in at.saturating_sub(12)..(at + 6).min(t.n) {
        let (s, x, d) = steps[i];
        let span = t.spans[i];
        let e = p.entry(s, codes[i] as usize);
        println!("{i:>7} {:<14} {:<8} code {:>3} depth {d:>3} state {s:>4} {:<40} entry {:?}", &t.src[span.start as usize..span.end as usize].iter().map(|&b| b as char).take(14).collect::<String>(), classes(x), codes[i], path(&p, s as usize).chars().take(40).collect::<String>(), e);
    }
}
