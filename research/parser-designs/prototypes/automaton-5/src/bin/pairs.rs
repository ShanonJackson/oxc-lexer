//! How many steps would an automaton need that takes a name or literal together with the token behind it?
//! `pairs <file or directory>...`
use lab::auto::Auto;
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes as c;
use std::collections::HashMap;

fn main() {
    let name = |x: u8| c::CLASSES.iter().find(|e| e.1 == x).map_or("?", |e| e.0);
    let mut p = Auto::default();
    let mut total = 0usize;
    let mut one = [0usize; 128];
    let mut two: HashMap<(u8, u8), usize> = HashMap::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = oxc_lexer::Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if p.parse(&t, &mut o).is_err() {
            continue;
        }
        total += t.n;
        let cl = unsafe { std::slice::from_raw_parts(p.classes(), t.n + 1) };
        for i in 0..t.n {
            one[cl[i] as usize] += 1;
            *two.entry((cl[i], cl[i + 1])).or_default() += 1;
        }
    }
    let share = |n: usize| n as f64 * 100.0 / total as f64;
    let mut v: Vec<_> = (0..128u8).map(|x| (one[x as usize], x)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    println!("{}", v.iter().take(30).map(|&(n, x)| format!("{} {:.1}", name(x), share(n))).collect::<Vec<_>>().join(", "));
    for (what, heads) in [("names", &[c::ID, c::IDC, c::IDA, c::IDP][..]), ("literals", &[c::SN, c::NUM]), ("LIT THIS TPL", &[c::LIT, c::THIS, c::TPL])] {
        let mut v: Vec<_> = two.iter().filter(|(k, _)| heads.contains(&k.0)).map(|(&k, &n)| (n, k)).collect();
        v.sort_unstable_by(|a, b| b.cmp(a));
        println!("{what}: {:.1}%, behind them:", share(v.iter().map(|x| x.0).sum()));
        println!("  {}", v.iter().take(60).map(|&(n, k)| format!("{} {} {:.2}", name(k.0), name(k.1), share(n))).collect::<Vec<_>>().join(", "));
    }
    // Pairs taken greedily from the left; a head never follows a head, so that the way to group is unique.
    let mut v: Vec<_> = two.iter().map(|(&k, &n)| (n, k)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    println!("all pairs: {}", v.iter().take(60).map(|&(n, k)| format!("{} {} {:.2}", name(k.0), name(k.1), share(n))).collect::<Vec<_>>().join(", "));
}
