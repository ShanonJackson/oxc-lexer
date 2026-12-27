//! Distributions that decide batch sizes and search windows of version 3: events per 64 tokens, search
//! distances, and which rare opener results occur. `dist <files>...`
use lab::input::{collect, load};
use lab::parsers::{Parser, V3};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut tokens = Tokens::new();
    let mut p = V3::default();
    let mut ops = [0u64; 65];
    let mut dist = [0u64; 5];
    let mut words = 0u64;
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
        for w in 0..t.n.div_ceil(64) {
            let mut c = 0;
            for i in w * 64..(w * 64 + 64).min(t.n) {
                let r = NORM[out.role[i] as usize];
                if matches!(r, BIN | ASSIGN | INIT | DEFAULT | FIELD | ARROW | COND_C | UNARY | PREFIX | AWAIT) {
                    c += 1;
                    let d = out.link[i] as usize - i - 1;
                    dist[(d >= 32) as usize + (d >= 64) as usize + (d >= 128) as usize + (d >= 256) as usize] += 1;
                }
            }
            ops[c] += 1;
            words += 1;
        }
    }
    let mut acc = 0;
    println!("{n} tokens; operators per 64 tokens, cumulative %:");
    for (c, &x) in ops.iter().enumerate().take(33) {
        acc += x;
        print!("{c}:{:.0} ", 100.0 * acc as f64 / words as f64);
    }
    let total: u64 = dist.iter().sum();
    println!("\nsearch distance <32 {:.1}% <64 {:.1}% <128 {:.1}% <256 {:.1}% more {:.1}%", 100.0 * dist[0] as f64 / total as f64, 100.0 * dist[1] as f64 / total as f64, 100.0 * dist[2] as f64 / total as f64, 100.0 * dist[3] as f64 / total as f64, 100.0 * dist[4] as f64 / total as f64);
}
