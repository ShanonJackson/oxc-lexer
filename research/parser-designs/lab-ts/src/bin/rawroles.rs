use lab::roles::*;
use lab::vpa::r#gen::*;
fn main() {
    let a = automaton(GRAMMAR);
    let mut plain = [false; 256];
    for row in &a.steps {
        for e in row {
            if (e.role as usize) < COUNT as usize { plain[e.role as usize] = true; }
        }
    }
    println!("never unmarked: {}", (0..COUNT as usize).filter(|&r| !plain[r]).map(|r| NAMES[r]).collect::<Vec<_>>().join(" "));
    println!("{}", (0..COUNT as usize).filter(|&r| plain[r]).count());
}
