//! `rdt1 <language> <file|-> [hex]`: only recursive descent, for texts on which it crashes. Every link and role holds `hex` before
//! (77777777 if not given), so that a link read before it was written shows.
use attack::check::{Check, Lang, Text};
use lab::tape::Out;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lang = Lang::from(&a[1]).expect("a language");
    let text = if a[2] == "-" { std::io::read_to_string(std::io::stdin()).unwrap().into_bytes() } else { std::fs::read(&a[2]).unwrap() };
    let fill = a.get(3).map_or(0x7777_7777, |x| u32::from_str_radix(x, 16).unwrap());
    let mut t = Text::new(lang);
    let ok = t.lex(&text);
    let mut out = Out::with_len(0);
    Check::clear(&mut out, t.n, fill);
    let r = lab::rdt::parse(&t.tape(), &mut out);
    println!("lexer {ok}, {} tokens, rdt {r:?} {}", t.n, r.err().map_or(String::new(), |i| t.around(i.min(t.n.saturating_sub(1)))));
}
