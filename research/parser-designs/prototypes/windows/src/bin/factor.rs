//! Does the automaton's state split into a context and a position, so that words which do not touch the context share
//! their dictionary entries between contexts? Prints the number of position classes for several sets of context tokens.
use lab::roles::ERROR;
use lab::vpa::classes::{self as c, CLASSES, COLS};
use lab::vpa::r#gen::{GRAMMAR, automaton};
use std::collections::HashMap;

fn main() {
    let mut a = automaton(GRAMMAR);
    a.repeat();
    let n = a.steps.len();
    println!("{n} states");
    let sets: Vec<(&str, Vec<u8>)> = vec![
        ("nothing", vec![]),
        ("closers , ;", vec![c::RP, c::RB, c::RC, c::TT, c::COLC, c::EOF, c::COMMA, c::SEMI, c::TM]),
        ("closers , ; :", vec![c::RP, c::RB, c::RC, c::TT, c::COLC, c::EOF, c::COMMA, c::SEMI, c::TM, c::COLON]),
        ("closers , ; : of in from", vec![c::RP, c::RB, c::RC, c::TT, c::COLC, c::EOF, c::COMMA, c::SEMI, c::TM, c::COLON, c::OF, c::IN, c::FROM]),
    ];
    for (name, dep) in &sets {
        for asi in [false, true] {
            // Behind an operand a token of a new statement needs a line break: such steps depend on the context as well.
            let free = |s: usize, x: usize| -> bool {
                if dep.contains(&(x as u8)) {
                    return false;
                }
                let e = a.steps[s][x];
                !(asi && e.role >= 160 && e.role != ERROR && a.special[(e.role - 160) as usize].1 & 1 != 0)
            };
            let mut block = vec![0usize; n];
            let mut count = 0;
            loop {
                let mut keys: HashMap<Vec<(u8, usize, usize)>, usize> = HashMap::new();
                let mut fresh = vec![0; n];
                for s in 0..n {
                    let mut key = vec![(0u8, block[s], 0usize)];
                    for x in 0..COLS {
                        let e = a.steps[s][x];
                        key.push(if !free(s, x) {
                            (0, 0, 0)
                        } else if (c::LP..=c::QUES).contains(&(x as u8)) {
                            // What the bracket's body starts in is the same state for all of them.
                            (e.role, block[e.cont as usize], e.next as usize)
                        } else {
                            (e.role, block[e.next as usize], 0)
                        });
                    }
                    let k = keys.len();
                    fresh[s] = *keys.entry(key).or_insert(k);
                }
                let k = keys.len();
                block = fresh;
                if k == count {
                    break;
                }
                count = k;
            }
            // Components: states joined by steps that do not depend on the context.
            let mut up: Vec<usize> = (0..n).collect();
            fn root(up: &mut [usize], mut i: usize) -> usize {
                while up[i] != i {
                    up[i] = up[up[i]];
                    i = up[i];
                }
                i
            }
            for s in 1..n {
                for x in 0..COLS {
                    let e = a.steps[s][x];
                    if e.role == ERROR || !free(s, x) {
                        continue;
                    }
                    let to = if (c::LP..=c::QUES).contains(&(x as u8)) { e.cont } else { e.next } as usize;
                    let (p, q) = (root(&mut up, s), root(&mut up, to));
                    up[p] = q;
                }
            }
            let mut pairs: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
            let mut comps: HashMap<usize, usize> = HashMap::new();
            for s in 1..n {
                let r = root(&mut up, s);
                *comps.entry(r).or_default() += 1;
                pairs.entry((r, block[s])).or_default().push(s);
            }
            let clash = pairs.values().filter(|v| v.len() > 1).count();
            println!("{name:<26} asi apart {asi:<5}: {count} position classes, {} components, {clash} clashes", comps.len());
        }
    }
    let _ = CLASSES;
}
