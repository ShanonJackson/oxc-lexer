//! Events of `bits` per 1000 tokens: `counts <file or directory>...`, built with `--features count`.
fn main() {
    #[cfg(feature = "count")]
    {
        use lab::input::{collect, load};
        use lab::tape::{Out, lex, pad_kinds, tape};
        let mut p = lab::bits::Bits::default();
        p.check = std::env::var("CHECK").is_ok() as u8;
        let mut tokens = oxc_lexer::Tokens::new();
        let mut n = 0;
        for path in collect(std::env::args().skip(1)) {
            let input = load(&path);
            lex(&input, &mut tokens);
            let pad = pad_kinds(&tokens);
            let t = tape(&input, &tokens, &pad);
            let mut out = Out::with_len(t.n);
            let _ = p.parse(&t, &mut out);
            n += t.n;
        }
        println!("{n} tokens; per 1000:");
        for (k, v) in lab::count::COUNTS.lock().unwrap().iter() {
            println!("  {k:<28} {:8.3}", *v as f64 * 1000.0 / n as f64);
        }
    }
}
