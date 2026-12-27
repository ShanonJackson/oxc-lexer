//! `ksteps <out> <files>`: every step of `rk` as (step, place, event, next event), counted; the addresses of steps are relative to `main`.
use lab::input::{collect, load};
use lab::rk::Rk;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::HashMap;

fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(8usize);
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap();
    let mut tokens = Tokens::new();
    let mut rk = Rk::default();
    let places: HashMap<usize, &str> = Rk::places().into_iter().collect();
    let mut count = HashMap::<(usize, usize, u8, u8, u8), u64>::new();
    let mut total = 0;
    for f in collect(args).iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut z = Out::with_len(t.n);
        rk.trace.clear();
        assert!(rk.parse(&t, &mut z).is_ok());
        total += t.n;
        let e = rk.events();
        let tr = &rk.trace;
        for i in 0..tr.len() {
            let (step, tab, ev) = tr[i];
            if ev as usize + 1 >= e.len() { continue }
            let ev = ev as usize;
            // Whether the next step is about the next event
            let next = tr.get(i + 1).map_or(0, |n| (n.2 as usize).wrapping_sub(ev).min(9) as u8);
            *count.entry((step, tab, e[ev], e[ev + 1], next)).or_default() += 1;
        }
    }
    let base = main as fn() as usize;
    let mut s = format!("tokens {total}\n");
    for ((step, tab, a, b, d), n) in &count { s += &format!("{:x} {} {a} {b} {d} {n}\n", *step as i64 - base as i64, places.get(tab).unwrap_or(&"?")) }
    std::fs::write(&out, s).unwrap();
}
