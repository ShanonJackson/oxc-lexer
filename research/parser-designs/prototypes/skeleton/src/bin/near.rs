//! How far operators are from the end of their right side, and openers from their closers, per 1,000 tokens.
use lab::input::{collect, load};
use lab::roles as r;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut tokens = Tokens::new();
    let mut ops = [0usize; 40];
    let mut pairs = [0usize; 40];
    let mut rises = [0usize; 16];
    let mut total = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if lab::rd::parse(&t, &mut o).is_err() {
            continue;
        }
        total += t.n;
        for i in 0..t.n {
            let d = (o.link[i] as usize).saturating_sub(i).min(39);
            match r::NORM[o.role[i] as usize] {
                r::BIN | r::ASSIGN | r::INIT | r::DEFAULT | r::FIELD | r::ARROW | r::COND_C | r::UNARY | r::AWAIT | r::YIELD | r::FOR_IN | r::FOR_OF => ops[d] += 1,
                x if (r::CALL..=r::ATTRS).contains(&x) || x == r::COND_Q => pairs[d] += 1,
                _ => {}
            }
        }
    }
    let _ = &mut rises;
    for (name, h) in [("operators", ops), ("pairs", pairs)] {
        let all: usize = h.iter().sum();
        println!("{name}: {:.1} per 1,000 tokens", all as f64 * 1000.0 / total as f64);
        let mut sum = 0;
        for (d, n) in h.iter().enumerate().take(39) {
            sum += n;
            if *n > 0 && (d <= 16 || d % 4 == 0) {
                println!("  within {d:>2}: {:>6.2}%, beyond {:>6.2} per 1,000", sum as f64 * 100.0 / all as f64, (all - sum) as f64 * 1000.0 / total as f64);
            }
        }
    }
}
