//! How far ends are away, for brackets, operators and statement keywords: decides the depth of a compare cascade.
use lab::input::{collect, load};
use lab::parsers::{Parser, V3};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut tokens = Tokens::new();
    let mut p = V3::default();
    const AT: [usize; 9] = [4, 8, 12, 16, 20, 24, 32, 48, 64];
    let mut h = [[0u64; 11]; 3];
    let mut blocks = [[0u64; 3]; 9];
    let mut nblocks = 0u64;
    let mut n = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if !p.parse(&t, &mut out) {
            continue;
        }
        n += t.n;
        let mut far = vec![[0u32; 3]; t.n / 32 + 1];
        for i in 0..t.n {
            let r = NORM[out.role[i] as usize];
            let is_op = matches!(r, BIN | ASSIGN | INIT | DEFAULT | FIELD | ARROW | COND_C | COND_Q | UNARY | PREFIX | AWAIT);
            let is_kw = matches!(r, VAR | RETURN | THROW | DSEP);
            let c = t.kinds[i];
            use lab::kinds as k;
            let is_open = c == k::LParen || c == k::LBracket || c == k::LBrace;
            let g = if is_open { 0 } else if is_op { 1 } else if is_kw { 2 } else { continue };
            let e = out.link[i] as usize;
            if e <= i { h[g][10] += 1; continue; }
            let d = e - i;
            h[g][9] += 1;
            far[i / 32][g] = far[i / 32][g].max(d as u32);
            for (x, &a) in h[g].iter_mut().zip(&AT) {
                *x += (d <= a) as u64;
            }
        }
        nblocks += far.len() as u64;
        for f in &far {
            for (b, &a) in blocks.iter_mut().zip(&AT) {
                for g in 0..3 { b[g] += (f[g] as usize <= a) as u64; }
            }
        }
    }
    println!("{n} tokens; share of ends within so many tokens");
    println!("{:<10}{}   per 1000 tokens", "", AT.iter().map(|a| format!("{a:>7}")).collect::<String>());
    for (g, name) in ["brackets", "operators", "statements"].iter().enumerate() {
        println!("{name:<10}{}   {:.1}  (no link {:.2})", AT.iter().enumerate().map(|(x, _)| format!("{:>6.1}%", 100.0 * h[g][x] as f64 / h[g][9] as f64)).collect::<String>(), 1000.0 * h[g][9] as f64 / n as f64, 1000.0 * h[g][10] as f64 / n as f64);
    }
    println!("blocks of 32 tokens without a farther end:");
    for (g, name) in ["brackets", "operators", "statements"].iter().enumerate() {
        println!("{name:<10}{}", AT.iter().enumerate().map(|(x, _)| format!("{:>6.1}%", 100.0 * blocks[x][g] as f64 / nblocks as f64)).collect::<String>());
    }
}
