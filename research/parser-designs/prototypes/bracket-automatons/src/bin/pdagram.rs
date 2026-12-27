//! Prints what the generator makes of src/pda/grammar.txt, or of another file given as an argument; with `v4` of the
//! coordinator's grammar.
use lab::pda::r#gen::{GRAMMAR, automaton};
fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "v4" {
        let a = lab::v4::r#gen::automaton(lab::v4::r#gen::GRAMMAR);
        println!("{} nodes, {} states, {} after merging, {} special roles", a.nodes, a.raw, a.steps.len(), a.special.len());
        return;
    }
    let text = if arg.is_empty() || arg == "states" { GRAMMAR.to_string() } else { std::fs::read_to_string(&arg).unwrap() };
    let t = std::time::Instant::now();
    let a = automaton(&text);
    println!("{} nodes, {} states, {} after merging, {} special roles, {:.1} ms", a.nodes, a.raw, a.steps.len(), a.special.len(), t.elapsed().as_secs_f64() * 1e3);
    if arg == "states" {
        for (i, p) in a.path.iter().enumerate() {
            println!("{i:>4} {p}");
        }
        return;
    }
    if !arg.is_empty() {
        return;
    }
    for (i, (r, w)) in a.special.iter().enumerate() {
        print!("{}{} ", lab::roles::NAMES[*r as usize], ["", "~", "!", "~!", "?", "~?", "!?", "~!?"][*w as usize]);
        if i % 12 == 11 {
            println!();
        }
    }
    println!();
    for c in &a.conflicts {
        println!("{c}");
    }
}
