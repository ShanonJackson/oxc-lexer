//! How often a stream started with a wrong stack, over whole packages, plain or with semicolons in front of line breaks left
//! out (STRIP=1).
use lab::input::{Input, collect, load};
use lab::pda::auto::Pda;
use lab::pda::cut::Resets;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    let t0 = std::time::Instant::now();
    let mut p = Pda::default();
    println!("machine {:?}, {} states, {} tables", t0.elapsed(), p.m.a.steps.len(), p.m.resets.tables.len());
    let t0 = std::time::Instant::now();
    let _ = Resets::new(&p.m.a, 23);
    println!("tables alone {:?}", t0.elapsed());
    let strip = std::env::var("STRIP").is_ok();
    let mut tokens = Tokens::new();
    let (mut files, mut total, mut refused) = (0, 0, 0);
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        lex(&input, &mut tokens);
        if strip {
            let mut bytes = input.bytes.clone();
            let n = tokens.token_count();
            for i in 0..n {
                let s = tokens.spans()[i];
                let end = if i + 1 < n { tokens.spans()[i + 1].start as usize } else { input.len };
                if input.bytes[s.start as usize] == b';' && s.end - s.start == 1 && input.bytes[s.end as usize..end].contains(&b'\n') {
                    bytes[s.start as usize] = b' ';
                }
            }
            input = Input { name: String::new(), bytes, len: input.len, module: input.module };
            lex(&input, &mut tokens);
        }
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if p.parse(&t, &mut out).is_err() {
            refused += 1;
        }
        files += 1;
        total += t.n;
    }
    println!("{files} files, {total} tokens, {refused} refused, {} streams repeated", p.repeated);
    let share = |n: usize| 1000.0 * n as f64 / total as f64;
    println!("per 1000 tokens: {:.2} in `looks`, {:.2} in `word`", share(p.looked), share(p.worded));
}
