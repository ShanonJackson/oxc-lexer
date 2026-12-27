//! Number of states of the automaton, by source type, and how many of them the entries for errors keep apart.
use lab::roles::ERROR;
use lab::vpa::classes as c;
fn main() {
    let mut a = lab::vpa::r#gen::automaton(lab::vpa::r#gen::GRAMMAR);
    a.repeat();
    println!("{} states, {} before minimization, {} nodes", a.steps.len(), a.raw, a.nodes);
    let mut both = vec![0; a.steps.len()];
    for (k, start) in a.starts.into_iter().enumerate() {
        let mut seen = vec![false; a.steps.len()];
        let mut list = vec![start];
        seen[start as usize] = true;
        let mut at = 0;
        while at < list.len() {
            for (x, e) in a.steps[list[at] as usize].iter().enumerate() {
                if e.role == ERROR {
                    continue;
                }
                let next = if (c::LP..=c::QUES).contains(&(x as u8)) { vec![e.next, e.cont] } else if (c::RP..=c::COLC).contains(&(x as u8)) { vec![] } else { vec![e.next] };
                for n in next {
                    if !std::mem::replace(&mut seen[n as usize], true) {
                        list.push(n);
                    }
                }
            }
            at += 1;
        }
        println!("start {k}: {} states", list.len());
        for s in list {
            both[s as usize] += 1;
        }
    }
    println!("{} in both, {} in none", both.iter().filter(|&&n| n == 2).count(), both.iter().filter(|&&n| n == 0).count());
}
