//! Writes the order of the states' rows, `src/vpa/order.txt`: `order <out> <files of JavaScript> -- <files of TypeScript>`,
//! where further parts of TypeScript may follow behind another `--`.
//! Run it with an empty list there, after every change of the grammar.
use lab::auto::Auto;
use lab::input::{collect_as, load};
use lab::tape::{lex, pad_kinds, tape};
use lab::vpa::classes as c;

/// The class in front of what follows a bracket. Those without a closer end with a type.
fn closer(x: u8) -> u8 {
    match x {
        c::LP | c::LPA => c::RP,
        c::LB | c::LBI | c::LBM | c::LBN => c::RB,
        c::LC => c::RC,
        c::TH => c::TT,
        c::JX => c::JE,
        c::CASE | c::QUES => c::COLC,
        c::LT | c::LTP | c::LTN => c::GTC,
        _ => c::ID,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut p = Auto::default();
    assert!(p.natural(), "empty src/vpa/order.txt first");
    let n = p.states();
    // Every language counts the same.
    let mut share = vec![0f64; n];
    // How often class `x` stands behind class `w`, by `w * 128 + x`.
    let mut pairs = vec![0f64; 128 * 128];
    for (i, part) in args[1..].split(|a| a == "--").enumerate() {
        let mut uses = vec![0u64; n];
        let mut behind = vec![0u64; 128 * 128];
        for path in collect_as(i > 0, part.iter().cloned()) {
            let input = load(&path);
            let mut tokens = oxc_lexer::Tokens::new();
            lex(&input, &mut tokens);
            let pad = pad_kinds(&tokens);
            let t = tape(&input, &tokens, &pad);
            if let Some(steps) = p.replay(&t) {
                steps.iter().for_each(|x| uses[x.0 as usize] += 1);
                steps.windows(2).for_each(|w| behind[w[0].1 as usize * 128 + w[1].1 as usize] += 1);
            }
        }
        let total: u64 = uses.iter().sum();
        share.iter_mut().zip(uses).for_each(|(s, u)| *s += u as f64 / total.max(1) as f64);
        pairs.iter_mut().zip(behind).for_each(|(s, u)| *s += u as f64 / total.max(1) as f64);
    }
    let mut order: Vec<usize> = (1..n).filter(|&s| share[s] > 0.0).collect();
    order.sort_by(|&a, &b| share[b].total_cmp(&share[a]));
    let used = order.len();
    // The rows that are left go to the states most likely to turn up: a step nobody has seen from a state is rarer than one in
    // the number of times the state was seen, and as likely as its class is behind the last one.
    let sums: Vec<f64> = pairs.chunks(128).map(|r| r.iter().sum::<f64>().max(1e-12)).collect();
    let once = share.iter().filter(|&&s| s > 0.0).fold(1.0, |a: f64, &b| a.min(b));
    let mut queue = std::collections::BinaryHeap::new();
    // The class in front of each state, as far as one is known
    let mut front = vec![0u8; n];
    let mut taken: Vec<bool> = share.iter().map(|&s| s > 0.0).collect();
    taken[0] = true;
    for s in 0..n {
        for x in 0..128u8 {
            if let Some((next, cont)) = p.steps(s, x) {
                if share[s] > 0.0 && x != 0 {
                    front[next as usize] = x;
                    if let Some(c) = cont {
                        front[c as usize] = closer(x);
                    }
                }
            }
        }
    }
    let push = |queue: &mut std::collections::BinaryHeap<(u64, u16, u8)>, s: usize, score: f64, w: u8, taken: &[bool]| {
        for x in 0..128u8 {
            if let Some((next, cont)) = p.steps(s, x) {
                let likely = (pairs[w as usize * 128 + x as usize] / sums[w as usize]).max(1e-9);
                let score = (score * likely).min(once);
                for (to, w) in [(Some(next), x), (cont, closer(x))] {
                    if let Some(to) = to && !taken[to as usize] {
                        queue.push(((score * 1e18) as u64, to, w));
                    }
                }
            }
        }
    };
    for &s in &order {
        push(&mut queue, s, share[s], front[s], &taken);
    }
    while order.len() + 1 < lab::auto::ROWS_ && let Some((score, s, w)) = queue.pop() {
        if !taken[s as usize] {
            taken[s as usize] = true;
            order.push(s as usize);
            push(&mut queue, s as usize, score as f64 / 1e18, w, &taken);
        }
    }
    let list: Vec<String> = order.iter().map(|s| s.to_string()).collect();
    std::fs::write(&args[0], format!("{n}\n{}\n", list.chunks(24).map(|l| l.join(" ")).collect::<Vec<_>>().join("\n"))).unwrap();
    println!("{n} states, {used} in use, {} with rows", order.len() + 1);
}
