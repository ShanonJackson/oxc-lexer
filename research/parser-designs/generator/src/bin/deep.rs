//! `deep <language> <u> <v> <w> <x> <y> <levels>..`: the time recursive descent and the automaton with its fallback take for `u v^k w x^k y`.
use generator::check::{Check, Lang};
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut c = Check::new(Lang::from(&a[0]).expect("a language"));
    for k in a[6..].iter().map(|k| k.parse::<usize>().unwrap()) {
        let text = format!("{}{}{}{}{}", a[1], a[2].repeat(k), a[3], a[4].repeat(k), a[5]);
        assert!(c.text.lex(text.as_bytes()));
        let t = Instant::now();
        let rdt = c.rdt().is_ok();
        let one = t.elapsed();
        println!("{k:>6} levels, {:>7} tokens: recursive descent {:>12.1} us, accepted {rdt}", c.text.n, one.as_secs_f64() * 1e6);
    }
}
