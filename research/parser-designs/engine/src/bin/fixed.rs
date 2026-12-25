//! For people: how many different tables there are for finding the state in front of a cut, and how long they take to make.
use lab::vpa::cut::Fixed;
use lab::vpa::r#gen::{GRAMMAR, automaton};

fn main() {
    let start = std::time::Instant::now();
    let a = automaton(GRAMMAR);
    println!("{} states in {:?}", a.steps.len(), start.elapsed());
    let start = std::time::Instant::now();
    let f = Fixed::new(&a);
    println!("{} tables in {:?}", f.tables.len(), start.elapsed());
}
