//! What the generator says about the grammar of `ta`: sizes, conflicts, ways into states.
use lab::ta::r#gen::{GRAMMAR, automaton};
fn main() {
    let a = automaton(GRAMMAR);
    println!("{} nodes, {} states, {} after merging", a.nodes, a.raw, a.steps.len());
    for c in &a.conflicts {
        println!("{c}");
    }
    if std::env::var("RULES").is_ok() {
        let mut m = std::collections::HashMap::<&str, usize>::new();
        for r in &a.rules {
            *m.entry(r).or_default() += 1;
        }
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        for (r, n) in v.iter().take(70) {
            println!("{n:>6} {r}");
        }
    }
    if std::env::var("PATHS").is_ok() {
        for (i, p) in a.path.iter().enumerate() {
            println!("{i} {p}");
        }
    }
}
