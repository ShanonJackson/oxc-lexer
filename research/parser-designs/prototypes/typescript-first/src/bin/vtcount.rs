//! How often things happen in vt, per 1,000 tokens. Needs `--features count`; EXT=ts for TypeScript.
#[cfg(not(feature = "count"))]
fn main() {
    println!("build with --features count");
}
#[cfg(feature = "count")]
fn main() {
    use lab::input::{collect, load};
    use lab::tape::{Out, lex, pad_kinds, tape};
    let mut tokens = oxc_lexer::Tokens::new();
    let mut v = lab::vt::Vt::default();
    let mut all = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if v.parse(&t, &mut o).is_ok() {
            all += t.n;
        }
    }
    let counts = lab::vt::COUNTS.lock().unwrap();
    let mut groups = std::collections::BTreeMap::<&str, Vec<(u64, u32)>>::new();
    for (&(g, x), &n) in counts.iter() {
        groups.entry(g).or_default().push((n, x));
    }
    for (g, mut v) in groups {
        v.sort_by(|a, b| b.cmp(a));
        let f = |n: u64| n as f64 * 1000.0 / all as f64;
        println!("{g}: {:.2}   {}", f(v.iter().map(|x| x.0).sum()), v.iter().take(40).map(|&(n, x)| format!("{x} {:.2}", f(n))).collect::<Vec<_>>().join(", "));
    }
}
