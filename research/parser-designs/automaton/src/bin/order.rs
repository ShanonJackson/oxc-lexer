//! Writes the order of the states' rows, `src/vpa/order.txt`: `order <out> <files of JavaScript> -- <files of TypeScript>`,
//! where further parts of TypeScript may follow behind another `--`. Behind `-+` stand lists of programs: every one names states
//! that get rows behind those the files need and in front of those the next list needs.
//! Run it with an empty list there, after every change of the grammar.
use automaton::auto::Auto;
use automaton::input::{Input, collect_as, load};
use automaton::tape::{lex, pad_kinds, tape};
use automaton::vpa::classes as c;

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

/// The programs of a list: one a line behind its language, `\n` for a line break, or as many lines as it takes behind a line
/// `--- <language> ..`. The languages are `js`, `jsx`, `ts`, `tsx` and `dts` with an `m` behind them for modules, an `s` for scripts.
fn programs(path: &str) -> Vec<(String, Input)> {
    let text = std::fs::read_to_string(path).unwrap();
    let one = |lang: &str, text: String| {
        let ts = lang.starts_with("ts") || lang.starts_with("dts");
        let mut bytes = text.clone().into_bytes();
        let len = bytes.len();
        bytes.resize(len + oxc_lexer::PAD, 0);
        (text, Input { name: lang.into(), bytes, len, module: lang.ends_with('m'), ts, jsx: lang.contains('x'), dts: lang.starts_with("dts") })
    };
    if !text.starts_with("--- ") {
        return text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(' ')).map(|(l, t)| one(l, t.replace("\\n", "\n"))).collect();
    }
    text[4..].split("\n--- ").filter_map(|p| p.split_once('\n')).map(|(l, t)| one(l.split(' ').next().unwrap(), t.to_string())).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (args, lists) = args.split_at(args.iter().position(|a| a == "-+").unwrap_or(args.len()));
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
    for path in lists.iter().skip(1) {
        let mut uses = vec![0u64; n];
        let (mut programs, mut refused) = (programs(path), 0);
        let few = programs.len() < 1000;
        for (text, input) in &mut programs {
            let mut tokens = oxc_lexer::Tokens::new();
            lex(input, &mut tokens);
            let pad = pad_kinds(&tokens);
            match p.replay(&tape(input, &tokens, &pad)) {
                Some(steps) => steps.iter().for_each(|x| uses[x.0 as usize] += 1),
                None => {
                    refused += 1;
                    if few {
                        println!("not for the automaton: {} {text}", input.name);
                    }
                }
            }
        }
        let mut new: Vec<usize> = (1..n).filter(|&s| uses[s] > 0 && share[s] == 0.0).collect();
        new.sort_by_key(|&s| std::cmp::Reverse(uses[s]));
        println!("{path}: {} programs, {refused} refused, {} states more", programs.len(), new.len());
        // As rare as the rarest so far.
        let least = share.iter().filter(|&&s| s > 0.0).fold(1.0, |a: f64, &b| a.min(b));
        new.iter().for_each(|&s| share[s] = least);
        order.extend(new);
    }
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
    while order.len() + 1 < automaton::vpa::table::ROWS && let Some((score, s, w)) = queue.pop() {
        if !taken[s as usize] {
            taken[s as usize] = true;
            order.push(s as usize);
            push(&mut queue, s as usize, score as f64 / 1e18, w, &taken);
        }
    }
    let list: Vec<String> = order.iter().map(|s| s.to_string()).collect();
    let mark = automaton::vpa::table::mark(&automaton::vpa::table::natural());
    std::fs::write(&args[0], format!("{n} {mark}\n{}\n", list.chunks(24).map(|l| l.join(" ")).collect::<Vec<_>>().join("\n"))).unwrap();
    println!("{n} states, {used} in files, {} with rows", (order.len() + 1).min(automaton::vpa::table::ROWS));
}
