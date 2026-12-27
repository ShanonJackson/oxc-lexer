//! `memo <files or directories>`: how often do short token-class sequences repeat? Cuts the class lane into segments
//! and looks every segment up in a table that remembers the last segment per slot (the table lives on between files).
use lab::input::{collect, load};
use lab::ry::{RC, c};
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn canon(x: u8) -> u8 {
    match x {
        c::ID | c::STR | c::NUM | c::LIT | c::THIS => c::ID,
        _ => x,
    }
}
fn hash(s: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &x in s {
        h = (h ^ x as u64).wrapping_mul(0x9E3779B97F4A7C15);
        h ^= h >> 29;
    }
    h ^ (h >> 32)
}

fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(1);
    let files = collect(std::env::args().skip(1));
    let mut tokens = Tokens::new();
    let limits = [8usize, 16, 32];
    let bits = [8u32, 10, 12, 14, 16];
    // how a segment ends: 0 `; { }`, 1 also after `,`, 2 also after `(` `)` `,`
    for cut in 0..3 {
        let mut tables: Vec<Vec<u64>> = bits.iter().map(|b| vec![0; 1 << b]).collect();
        let mut hit = [[(0u64, 0u64); 5]; 3];
        let (mut segs, mut toks) = (0u64, 0u64);
        let mut len_hist = [0u64; 6];
        for f in files.iter().step_by(every) {
            let input = load(f);
            lex(&input, &mut tokens);
            let pad = pad_kinds(&tokens);
            let t = tape(&input, &tokens, &pad);
            let mut x: Vec<u8> = t.kinds[..t.n].iter().map(|&k| canon(RC[k as usize])).collect();
            for i in 1..x.len() {
                if matches!(x[i - 1], c::DOT | c::QDOT) {
                    x[i] = c::NAME;
                }
            }
            let mut a = 0;
            for i in 0..x.len() {
                let end = match x[i] {
                    c::SEMI | c::LC | c::RC => true,
                    c::COMMA => cut >= 1,
                    c::LP | c::RP => cut >= 2,
                    _ => false,
                };
                if end || i + 1 == x.len() {
                    let s = &x[a..=i];
                    let h = hash(s);
                    segs += 1;
                    toks += s.len() as u64;
                    len_hist[match s.len() { 1 => 0, 2..=4 => 1, 5..=8 => 2, 9..=16 => 3, 17..=32 => 4, _ => 5 }] += s.len() as u64;
                    for (b, t) in tables.iter_mut().enumerate() {
                        let slot = &mut t[(h >> 40) as usize & ((1 << bits[b]) - 1)];
                        let ok = *slot == h;
                        *slot = h;
                        for (l, &lim) in limits.iter().enumerate() {
                            if ok && s.len() <= lim {
                                hit[l][b].0 += 1;
                                hit[l][b].1 += s.len() as u64;
                            }
                        }
                    }
                    a = i + 1;
                }
            }
        }
        println!("cut {cut}: {toks} tokens, {segs} segments, {:.2} tokens each; tokens by length 1 / 2-4 / 5-8 / 9-16 / 17-32 / more: {:?}",
            toks as f64 / segs as f64, len_hist.map(|h| (h * 1000 / toks) as f64 / 10.0));
        for (l, lim) in limits.iter().enumerate() {
            print!("  up to {lim:2} tokens, table 2^{bits:?}: ");
            for b in 0..bits.len() {
                print!(" {:4.1}%/{:4.1}%", 100.0 * hit[l][b].0 as f64 / segs as f64, 100.0 * hit[l][b].1 as f64 / toks as f64);
            }
            println!("   (segments/tokens)");
        }
    }
}
