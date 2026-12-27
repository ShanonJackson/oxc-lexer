//! Cache lines of the automaton's table that real files use, with columns by class and with columns by the lexer's
//! kind (keywords moved down), where refinements keep codes of their own. `folded <path>...`
use lab::auto::{Auto, entries};
use lab::input::{collect, load};
use lab::kinds as k;
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes::{self as c, COLS, KC};
use oxc_lexer::Tokens;
use std::collections::HashMap;

/// Kinds 0..0x5A stay, 0x80..0xAC move to 0x60..0x8C, refined classes get the free codes behind.
fn folded(kind: u8, class: u8) -> u32 {
    let plain = KC[kind as usize] == class;
    if plain {
        return if kind >= 128 { kind as u32 - 32 } else { kind as u32 };
    }
    // Refined classes: names first, next to `Ident`.
    match class {
        c::ID => k::Ident as u32,
        c::IDC => 11,
        c::IDA => 12,
        c::IDP => 14,
        c::COLON => 28,
        c::LPA => 29,
        c::LBL => 15,
        x => 0x8D + (x as u32 % 8),
    }
}

fn cover(m: &HashMap<u32, u64>, share: f64) -> usize {
    let mut v: Vec<u64> = m.values().copied().collect();
    v.sort_by_key(|x| std::cmp::Reverse(*x));
    let total: u64 = v.iter().sum();
    let (mut sum, mut n) = (0, 0);
    while (sum as f64) < share * total as f64 && n < v.len() {
        sum += v[n];
        n += 1;
    }
    n
}

fn main() {
    let mut auto = Auto::default();
    let mut all = [const { Vec::new() }; 3].map(|_: Vec<u8>| HashMap::<u32, u64>::new());
    let (mut files, mut sums) = (0usize, [[0usize; 3]; 3]);
    // Kinds in order of their use, for a numbering the lexer could choose.
    let mut use_of: HashMap<u8, u64> = HashMap::new();
    for p in collect(std::env::args().skip(1)) {
        let input = load(&p);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if auto.parse(&t, &mut out).is_err() {
            continue;
        }
        let v = entries(&auto, t.n);
        let mut one = [const { Vec::new() }; 3].map(|_: Vec<u8>| HashMap::<u32, u64>::new());
        for (i, e) in v.iter().enumerate() {
            let (s, x) = (e / COLS as u32, (e % COLS as u32) as u8);
            let kind = if i < t.n { t.kinds[i] } else { 0 };
            *use_of.entry(kind).or_default() += 1;
            let f = folded(kind, x);
            *one[0].entry(e / 8).or_default() += 1;
            *one[1].entry((s * 152 + f) / 8).or_default() += 1;
            *one[2].entry(s * 152 + f).or_default() += 1;
        }
        for j in 0..3 {
            for (e, n) in &one[j] {
                *all[j].entry(*e).or_default() += n;
            }
        }
        if t.n > 3000 {
            files += 1;
            for j in 0..3 {
                for (x, share) in [0.9, 0.99, 1.0].into_iter().enumerate() {
                    sums[j][x] += cover(&one[j], share);
                }
            }
        }
    }
    let names = ["lines, by class", "lines, by kind", "entries, by kind"];
    for j in 0..3 {
        let s = sums[j].map(|x| x / files.max(1));
        println!("{:<18} files over 3000 tokens: 90% {} 99% {} all {};  all files: 90% {} 99% {} 99.9% {} all {}", names[j], s[0], s[1], s[2], cover(&all[j], 0.9), cover(&all[j], 0.99), cover(&all[j], 0.999), all[j].len());
    }
    let mut v: Vec<_> = use_of.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("kinds by use: {}", v.iter().take(40).map(|x| x.0.to_string()).collect::<Vec<_>>().join(" "));
}
