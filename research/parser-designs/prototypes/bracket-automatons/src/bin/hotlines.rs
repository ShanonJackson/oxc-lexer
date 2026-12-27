//! The cache lines of the automaton's table that a set of files needs, as offsets, the ones needed by most chunks first.
//! `hotlines <how many> <paths>`
use lab::input::{collect, load};
use lab::pda::auto::{Pda, STEP};
use lab::pda::classes::{CLASS_OF, COLUMNS};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::{HashMap, HashSet};

fn main() {
    let mut args = std::env::args().skip(1);
    let count: usize = args.next().unwrap().parse().unwrap();
    let mut p = Pda::default();
    let a = &p.m.a;
    let mut tokens = Tokens::new();
    let mut uses: HashMap<usize, usize> = HashMap::new();
    let mut chunks = 0;
    for path in collect(args) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if p.parse(&t, &mut out).is_err() {
            continue;
        }
        let cols = p.columns(&t);
        let ast = p.ast(&t, out.role.as_ptr());
        let mut slots = [0u16; 300];
        slots[0] = a.start;
        let mut seen = HashSet::new();
        for i in 0..t.n {
            let d = unsafe { *ast.depth.add(i).sub(1) as usize };
            let s = slots[d] as usize;
            let e = &a.steps[s][CLASS_OF[cols[i] as usize] as usize];
            (slots[d], slots[d + 1]) = if e.opens { (e.cont, e.next) } else { (e.next, 0) };
            seen.insert((s * COLUMNS + cols[i] as usize) * 8 / 64 * 64);
            if (i + 1) % STEP == 0 || i + 1 == t.n {
                chunks += 1;
                for l in seen.drain() {
                    *uses.entry(l).or_default() += 1;
                }
            }
        }
    }
    let mut v: Vec<(usize, usize)> = uses.into_iter().collect();
    v.sort_by_key(|&(l, n)| (std::cmp::Reverse(n), l));
    eprintln!("{chunks} chunks, {} lines; the 100th is in {}, the 300th in {}, the 500th in {}", v.len(), v[99].1, v[299.min(v.len() - 1)].1, v[499.min(v.len() - 1)].1);
    for (l, _) in v.iter().take(count) {
        println!("{l}");
    }
}
