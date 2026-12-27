//! States of several grammars in one process.
use lab::pda::r#gen::automaton;
fn main() {
    for f in std::env::args().skip(1) {
        let a = automaton(&std::fs::read_to_string(&f).unwrap());
        println!("{:>5} states, {:>2} special roles: {}", a.steps.len(), a.special.len(), f.rsplit('/').next().unwrap());
    }
}
