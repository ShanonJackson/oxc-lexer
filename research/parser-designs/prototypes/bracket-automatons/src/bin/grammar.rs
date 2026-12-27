//! What the generator makes of the grammar: sizes, conflicts, special roles; STATES=1 lists the states.
use lab::roles::NAMES;
use lab::vpa::generator::*;
fn main() {
    let t = std::time::Instant::now();
    let a = automaton(GRAMMAR);
    println!("{} nodes, {} states, {} after merging, {:?}", a.nodes, a.raw, a.steps.len(), t.elapsed());
    println!("conflicts, all settled by order:");
    for c in &a.conflicts {
        println!("   {c}");
    }
    println!("special: {}", a.special.iter().map(|s| format!("{}{}{}", NAMES[s.0 as usize], if s.1 & ASI != 0 { "~" } else { "" }, if s.1 & CHECK != 0 { "!" } else { "" })).collect::<Vec<_>>().join(" "));
    if std::env::var("STATES").is_ok() {
        for (i, p) in a.path.iter().enumerate() {
            let used = a.steps[i].iter().filter(|e| e.role != lab::roles::ERROR).count();
            println!("{i:>4} {used:>3} classes  {p}");
        }
    }
}
