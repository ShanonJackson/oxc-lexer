//! What the generator makes of the grammar (or of the one in the file given): sizes, conflicts, marked roles; STATES=1 lists
//! the states.
use automaton::roles::NAMES;
use automaton::vpa::cut::Resets;
use automaton::vpa::classes as c;
use automaton::vpa::r#gen::*;
fn main() {
    let t = std::time::Instant::now();
    let text = std::env::args().nth(1).map_or(GRAMMAR.to_string(), |p| std::fs::read_to_string(p).unwrap());
    let a = automaton(&text);
    println!("{} nodes, {} states, {} after merging, {:?}", a.nodes, a.raw, a.steps.len(), t.elapsed());
    println!("conflicts, all settled by order:");
    for x in &a.conflicts {
        println!("   {x}");
    }
    println!("{} roles, {} marked: {}", automaton::roles::COUNT, a.special.len(), a.special.iter().map(|s| format!("{}{}{}{}", NAMES[s.0 as usize], if s.1 & ASI != 0 { "~" } else { "" }, if s.1 & CHECK != 0 { "!" } else { "" }, if s.1 & JOIN != 0 { "^" } else { "" })).collect::<Vec<_>>().join(" "));
    let r = Resets::new(&a);
    for (s, v) in r.0.iter().enumerate() {
        if let Some(v) = v.as_ref() {
            let unique: Vec<_> = c::CLASSES.iter().filter(|x| r.get(s as u16, x.1).is_some()).map(|x| x.0).collect();
            let varies: Vec<_> = c::CLASSES.iter().filter(|x| v[x.1 as usize] == automaton::vpa::cut::VARIES).map(|x| x.0).collect();
            println!("body {s:>4} {}: fixed behind {}; not behind {}", a.path[s], unique.join(" "), varies.len());
        }
    }
    if std::env::var("STATES").is_ok() {
        for (i, p) in a.path.iter().enumerate() {
            let used = a.steps[i].iter().filter(|e| e.role != automaton::vpa::r#gen::ERROR).count();
            println!("{i:>4} {used:>3} classes  {p}");
        }
    }
}
