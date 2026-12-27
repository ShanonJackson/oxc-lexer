//! How often things happen in ta, per 1,000 tokens. Needs `--features count`; EXT=ts for TypeScript.
#[cfg(not(feature = "count"))]
fn main() {
    println!("build with --features count");
}
#[cfg(feature = "count")]
fn main() {
    use lab::input::{collect, load};
    use lab::tape::{Out, lex, pad_kinds, tape};
    let mut tokens = oxc_lexer::Tokens::new();
    let mut v = lab::ta::auto::Ta::default();
    let mut all = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        let before = v.exact;
        if v.parse(&t, &mut o).is_ok() {
            all += t.n;
        }
        if v.exact != before {
            println!("second try: {path} {} tokens, now {:?}", t.n, v.why);
        }
    }
    #[allow(non_snake_case)]
    let KIND: std::collections::HashMap<u32, &str> = lab::kinds::KIND_NAMES.iter().map(|x| (x.1 as u32, x.0)).collect();
    let counts = lab::vt::COUNTS.lock().unwrap();
    let mut groups = std::collections::BTreeMap::<&str, Vec<(u64, u32)>>::new();
    for (&(g, x), &n) in counts.iter() {
        groups.entry(g).or_default().push((n, x));
    }
    for (g, mut v) in groups {
        v.sort_by(|a, b| b.cmp(a));
        let f = |n: u64| n as f64 * 1000.0 / all as f64;
        let class = |x: u32| lab::ta::classes::CLASSES.iter().find(|c| c.1 as u32 == x).map_or(String::new(), |c| c.0.into());
        let kind = |x: u32| KIND.get(&x).map_or(x.to_string(), |s| s.to_string());
        let show = |x: u32| match g {
            "frame" | "turn" => class(x),
            "word" | "behind" => kind(x),
            "why" => format!("{}{}", kind(x % 1000), if x >= 1000 { "+" } else { "" }),
            _ => format!("{}/{}", kind(x / 256), kind(x % 256)),
        };
        println!("{g}: {:.2}   {}", f(v.iter().map(|x| x.0).sum()), v.iter().take(70).map(|&(n, x)| format!("{} {:.2}", show(x), f(n))).collect::<Vec<_>>().join(", "));
    }
}
