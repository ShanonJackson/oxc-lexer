//! For each class behind a name: which of the name classes in front of it can be told apart by the automaton?
use lab::vpa::classes as c;
use lab::vpa::r#gen::{GRAMMAR, Step, automaton};

fn main() {
    let name = |x: u8| c::CLASSES.iter().find(|e| e.1 == x).map_or("?", |e| e.0);
    let mut a = automaton(GRAMMAR);
    a.repeat();
    let bad = |e: Step| e.role == lab::vpa::r#gen::ERROR;
    for x in 0..c::COLS as u8 {
        if name(x) == "?" {
            continue;
        }
        let heads = [c::ID, c::IDC, c::IDA, c::IDP, c::SN, c::NUM, c::LIT, c::THIS];
        let mut say = String::new();
        for h in heads {
            let ok = (0..a.steps.len()).filter(|&s| !bad(a.steps[s][h as usize]) && !bad(a.steps[a.steps[s][h as usize].next as usize][x as usize])).count();
            say += &format!(" {} {ok}", name(h));
        }
        // Differences between the pairs of heads
        let two = |s: usize, h: u8| {
            let e = a.steps[s][h as usize];
            if bad(e) { return None; }
            let f = a.steps[e.next as usize][x as usize];
            if bad(f) { None } else { Some((e.role, f)) }
        };
        for (g, h) in [(c::ID, c::IDP), (c::ID, c::IDC), (c::SN, c::NUM)] {
            let d = (0..a.steps.len()).filter(|&s| two(s, g) != two(s, h)).count();
            say += &format!(" | {}/{} {d}", name(g), name(h));
        }
        println!("{:<9}{say}", name(x));
    }
}
