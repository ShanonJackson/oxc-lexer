//! `steps <out> <files>`: the steps that `rz` takes, one byte each, and their addresses (relative to `main`) in `<out>.names`.
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::HashMap;

fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(8usize);
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap();
    let mut tokens = Tokens::new();
    let mut rz = lab::rz::Rz::default();
    let mut ids = HashMap::<usize, u8>::new();
    let mut names = Vec::<(usize, u64)>::new();
    let mut all = Vec::<u8>::new();
    let mut total = 0;
    for f in collect(args).iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut z = Out::with_len(t.n);
        rz.trace.clear();
        assert!(rz.parse(&t, &mut z).is_ok());
        total += t.n;
        for &x in &rz.trace {
            let id = *ids.entry(x).or_insert_with(|| { names.push((x, 0)); (names.len() - 1).try_into().unwrap() });
            names[id as usize].1 += 1;
            all.push(id);
        }
    }
    let base = main as fn() as usize;
    let mut s = format!("tokens {total} steps {}\n", all.len());
    for (x, n) in &names { s += &format!("{:x} {n}\n", *x as i64 - base as i64) }
    std::fs::write(format!("{out}.names"), s).unwrap();
    std::fs::write(&out, all).unwrap();
}
