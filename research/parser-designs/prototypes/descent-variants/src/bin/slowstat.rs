//! `slowstat <files>`: what `rj` hands to `step`, by class.
use lab::input::{collect, load};
use lab::parsers::Parser;
use lab::rj::{NEXT, SLOW, c};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(8);
    let mut tokens = Tokens::new();
    let mut p = lab::parsers::Rjp::default();
    let (mut total, mut events, mut by) = (0u64, 0u64, [0u64; 256]);
    for f in collect(std::env::args().skip(1)).iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut z = Out::with_len(t.n);
        p.0.trace.clear();
        if t.n < 8 || !p.parse(&t, &mut z) { continue }
        total += t.n as u64;
        events += p.0.trace.len() as u64;
        for x in &p.0.trace { by[x.1 as u8 as usize] += 1 }
    }
    let q = |x: u64| 100.0 * x as f64 / total as f64;
    let slow: Vec<u64> = SLOW.iter().map(|x| x.load(std::sync::atomic::Ordering::Relaxed)).collect();
    println!("{total} tokens, {:.2} events per 100, {:.2} to `step`", q(events), q(slow.iter().sum()));
    let mut o: Vec<usize> = (0..256).collect();
    o.sort_by_key(|&r| std::cmp::Reverse(slow[r]));
    for &r in o.iter().take(40) {
        let next: Vec<u64> = (0..256).map(|i| NEXT[r << 8 | i].load(std::sync::atomic::Ordering::Relaxed)).collect();
        let mut v: Vec<usize> = (0..256).collect();
        v.sort_by_key(|&x| std::cmp::Reverse(next[x]));
        let show = |r: usize| format!("{}{}", c::NAMES[r & 127], if r > 127 { "|E" } else { "" });
        println!("{:>10} {:5.2} of {:5.2}   {}", show(r), q(slow[r]), q(by[r]), v[..5].iter().map(|&x| format!("{} {:.3}", show(x), q(next[x]))).collect::<Vec<_>>().join(", "));
    }
}
