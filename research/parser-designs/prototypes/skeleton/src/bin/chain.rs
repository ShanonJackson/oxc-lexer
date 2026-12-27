//! Estimates what the dependency chain between openers costs: each event waits for the context of its parent and,
//! right behind a closer, for the state that closer's opener has written. Not a timing; a model with these latencies.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::parsers::{Parser, V7};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut tokens = Tokens::new();
    let mut p = V7::default();
    // (name, cycles from table result to context, to state, throughput per event)
    let models = [("now", 7.0, 7.0), ("context in the op", 1.0, 7.0), ("both in the op", 1.0, 1.0), ("no chain", -1e9, -1e9)];
    println!("{:<28} events/100 | cycles per event at 8.2 and at 6 cycles throughput", "file");
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if !p.parse(&t, &mut o) {
            continue;
        }
        let (s, _) = p.lanes().unwrap();
        let depth = |i: usize| unsafe { *s.add(i) } as usize;
        let mut line = String::new();
        let mut events = 0;
        for width in [8.2f64, 6.0] {
            for (_, to_ctx, to_state) in models {
                let mut ctx = [0f64; 300];
                let mut state = std::collections::HashMap::new();
                let mut done: Vec<f64> = Vec::new();
                let mut alloc = 0f64;
                events = 0;
                for i in 0..t.n {
                    let before = if i > 0 { depth(i - 1) } else { 0 };
                    if depth(i) != before + 1 || matches!(t.kinds[i], k::RParen | k::RBrace | k::RBracket) {
                        continue;
                    }
                    let window = 12;
                    let free = if done.len() >= window { done[done.len() - window] } else { 0.0 };
                    alloc = f64::max(alloc + width, free);
                    let left = if i > 0 { state.get(&(i - 1)).copied().unwrap_or(0.0) } else { 0.0 };
                    let table = f64::max(alloc + 22.0, f64::max(ctx[before], left) + 5.0 + 2.0) + 5.0;
                    ctx[before + 1] = table + to_ctx;
                    state.insert(o.link[i] as usize, table + to_state);
                    let end = table + 8.0;
                    done.push(f64::max(end, done.last().copied().unwrap_or(0.0)));
                    events += 1;
                }
                line += &format!(" {:>6.2}", done.last().copied().unwrap_or(0.0) / events as f64);
            }
            line += "  |";
        }
        println!("{:<28} {:>6.2} | {line}", input.name, events as f64 * 100.0 / t.n as f64);
    }
}
