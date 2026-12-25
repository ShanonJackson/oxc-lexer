//! `verdict <language> <file>`: what each parser says about one text; ONLY=oxc|rdt|v5 for one of them.
use generator::check::{Check, Lang};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lang = Lang::from(&a[1]).expect("a language");
    let bytes = if a[2] == "-" { std::io::read_to_string(std::io::stdin()).unwrap().into_bytes() } else { std::fs::read(&a[2]).unwrap() };
    let mut c = Check::new(lang);
    let only = std::env::var("ONLY").unwrap_or_default();
    println!("lexer: {}, {} tokens", c.text.lex(&bytes), c.text.n);
    for d in c.text.tokens.diagnostics().iter().take(3) {
        println!("  {d:?}");
    }
    if only.is_empty() || only == "rdt" {
        let r = c.rdt();
        println!("rdt: {r:?} {}", r.err().map_or(String::new(), |i| c.text.around(i.min(c.text.n.saturating_sub(1)))));
    }
    if only.is_empty() || only == "v5" {
        let r = c.v5(false, 0);
        println!("v5: {:?} {}", r, r.err().map_or(String::new(), |i| c.text.around(i.0.min(c.text.n.saturating_sub(1)))));
        println!("fall_back: {:?}", c.fall_back());
    }
    if only.is_empty() || only == "oxc" {
        println!("oxc: {}", match c.ask_oxc() { Ok(x) => format!("accepts {:?}", x.2), Err(m) => m });
    }
    if only.is_empty() {
        for f in c.all(&bytes) {
            println!("{}: {}", f.key, f.detail);
        }
    }
}
