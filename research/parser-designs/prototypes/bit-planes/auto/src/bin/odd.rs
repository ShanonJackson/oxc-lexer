//! How often the scan has to look closer at a colon, and what comes out.
use lab::autok::Auto;
use lab::input::{collect, load};
use lab::kinds as k;
use lab::tape::{lex, pad_kinds, tape};
fn main() {
    let mut tokens = oxc_lexer::Tokens::new();
    let (mut n, mut blocks, mut bad_blocks) = (0usize, 0usize, 0usize);
    // After `]`: with one token inside, more; free or not. After a key behind a colon: free or not.
    let mut kinds = [[0usize; 2]; 3];
    let mut events = 0usize;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        n += t.n;
        let x = |i: isize| pad[(64 + i) as usize];
        for w in 0..t.n.div_ceil(32) {
            let mut m = 0u32;
            for j in 0..32 {
                let i = (w * 32 + j) as isize;
                events += matches!(x(i), k::Arrow | k::PlusPlus | k::MinusMinus | k::KwBreak | k::KwContinue | k::KwReturn | k::KwThrow | k::KwYield | k::KwAsync | k::KwOf | k::KwFrom) as usize;
                if x(i) != k::Colon {
                    continue;
                }
                let key = matches!(x(i - 1), k::Ident | k::Number | k::BigInt | k::String | k::StringCooked);
                if x(i - 1) == k::RBracket || key && x(i - 2) == k::Colon {
                    m |= 1 << j;
                }
            }
            blocks += 1;
            if m == 0 {
                continue;
            }
            bad_blocks += 1;
            // SAFETY: as in the parser.
            let free = unsafe { lab::simd::mask(Auto::colons(t.padded_kinds(), w * 32, lab::simd::zero(), m)) };
            for j in 0..32 {
                if m >> j & 1 != 0 {
                    let i = (w * 32 + j) as isize;
                    let c = if x(i - 1) != k::RBracket { 2 } else if x(i - 3) == k::LBracket { 0 } else { 1 };
                    kinds[c][(free >> j & 1) as usize] += 1;
                }
            }
        }
    }
    let per = |x: usize| x as f64 * 1000.0 / n as f64;
    println!("{n} tokens; events {:.2} per 1000; {:.3}% of the blocks of 32 have an odd colon", per(events), bad_blocks as f64 * 100.0 / blocks as f64);
    for (name, v) in ["[x] :", "[...] :", ": key :"].iter().zip(kinds) {
        println!("{name:<8} not free {:.3}, free {:.3} per 1000 tokens", per(v[0]), per(v[1]));
    }
}
