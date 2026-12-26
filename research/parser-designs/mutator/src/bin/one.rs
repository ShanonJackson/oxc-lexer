//! `one <parser> <program>..`: verdicts of a parser, recursive descent and oxc_parser on programs (as script and as module), `\\n` for a new line.
use mutator::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut p = parsers().into_iter().find(|p| p.name() == a[1]).expect("unknown parser");
    p.reserve(SIZE);
    let mut h = Harness::default();
    if std::env::var("HOOK").is_err() {
        let _ = std::panic::take_hook();
    }
    let say = |x: bool| if x { "yes" } else { "no " };
    for text in &a[2..] {
        for module in [false, true] {
            if !h.lex(text.replace("\\n", "\n").as_bytes(), module) {
                println!("   the lexer refuses {text}");
                continue;
            }
            let rd = h.rd().is_ok();
            let oxc = h.oxc();
            let v = h.run(p.as_mut());
            let tree = if v && rd { h.difference(p.as_ref()) } else { None };
            let mark = if v && !rd || tree.is_some() { "!!" } else if v != rd { " -" } else { "  " };
            println!("{mark} {} {} rd {} oxc {} {} {text}{}", if module { "module" } else { "script" }, a[1], say(rd), say(oxc.is_none()), say(v), tree.map_or(String::new(), |i| format!("   other tree at token {i}")));
        }
    }
}
