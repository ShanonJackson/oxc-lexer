//! Which (level, bound) pairs the automaton writes, with their raw roles, and how often on real files.
use lab::input::{collect, load};
use lab::pda::auto::Pda;
use lab::pda::classes::{CLASS_OF, COLUMNS};
use lab::roles::NAMES;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::BTreeMap;

fn main() {
    let mut p = Pda::default();
    let mut seen: BTreeMap<(u8, u8), BTreeMap<u8, u64>> = BTreeMap::new();
    for (s, _) in p.m.a.steps.iter().enumerate() {
        for x in 0..COLUMNS {
            let e = p.m.table[s * COLUMNS + x];
            let (role, x4) = ((e >> 32) as u8, (e >> 40) as u8);
            if role != 255 {
                seen.entry((x4 & 15, 14 - (x4 >> 4))).or_default().entry(role).or_default();
            }
        }
    }
    let _ = CLASS_OF;
    let mut tokens = Tokens::new();
    let mut total = 0u64;
    let files = collect(std::env::args().skip(1));
    for path in files {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if p.parse(&t, &mut out).is_err() {
            continue;
        }
        total += t.n as u64;
    }
    println!("{} pairs, {total} tokens", seen.len());
    for ((level, bound), roles) in &seen {
        let names: Vec<String> = roles
            .keys()
            .map(|&r| if r >= 160 { format!("*{}{:?}", NAMES[p.m.special[(r - 160) as usize].0 as usize], p.m.special[(r - 160) as usize].1) } else { NAMES[r as usize].to_string() })
            .collect();
        println!("level {level:>2} bound {bound:>2}: {:>3} {}", names.len(), names.join(" "));
    }
}
