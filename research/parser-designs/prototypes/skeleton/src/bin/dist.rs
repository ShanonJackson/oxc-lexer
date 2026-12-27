//! Distances from openers to closers, from operators to the end of their right side, and runs of near pairs.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::roles as r;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut tokens = Tokens::new();
    let limits = [2usize, 4, 8, 16, 32, 64, 128, 256, 1024, 4096, usize::MAX];
    let mut near = [[0usize; 11]; 3];
    let mut total = 0;
    let mut steps = 0usize;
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
        let mut count = |w: usize, d: usize| {
            for (n, l) in near[w].iter_mut().zip(limits) {
                *n += (d <= l) as usize;
            }
        };
        for i in 0..t.n {
            let x = t.kinds[i];
            if matches!(x, k::LParen | k::LBracket | k::LBrace | k::TemplateHead) {
                let d = o.link[i] as usize - i;
                count(0, d);
                if matches!(x, k::LParen) {
                    count(1, d);
                }
                steps += d / 32;
            } else if matches!(o.role[i], r::BIN | r::ASSIGN | r::INIT | r::ARROW | r::COND_C) {
                count(2, (o.link[i] as usize).saturating_sub(i));
            }
        }
    }
    println!("{total} tokens, {:.3} steps of 32 per token if every pair were searched", steps as f64 / total as f64);
    println!("{:<22} {}", "within", limits.map(|l| if l == usize::MAX { "     all".into() } else { format!("{l:>8}") }).concat());
    for (name, n) in ["all pairs /1000", "parentheses /1000", "right sides /1000"].iter().zip(near) {
        println!("{name:<22} {}", n.map(|x| format!("{:>8.2}", x as f64 * 1000.0 / total as f64)).concat());
    }
}
