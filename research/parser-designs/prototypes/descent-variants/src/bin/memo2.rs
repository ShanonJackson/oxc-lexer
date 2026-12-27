//! `memo2 <files>`: which tokens would a table of whole statements and block headers cover? Uses the roles of `rd`.
use lab::input::{collect, load};
use lab::parsers::all;
use lab::roles::*;
use lab::ry::{RC, c};
use lab::tape::{Out, lex, pad_kinds, tape};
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
    let mut p = all().into_iter().find(|p| p.name() == "rd").unwrap();
    let mut out = Out::with_len(1 << 21);
    let names = ["simple statement", "block header", "ends at }", "holds a function or object", "unbalanced"];
    let mut count = [[0u64; 3]; 5]; // starts, tokens
    let bits = [8u32, 10, 12, 14];
    let mut tables: Vec<Vec<u64>> = bits.iter().map(|b| vec![0; 1 << b]).collect();
    let mut hits = [[[(0u64, 0u64); 4]; 3]; 5];
    let mut total = 0u64;
    for f in files.iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < 2 || !p.parse(&t, &mut out) {
            continue;
        }
        total += t.n as u64;
        let mut x: Vec<u8> = t.kinds[..t.n].iter().map(|&k| canon(RC[k as usize])).collect();
        for i in 1..x.len() {
            if matches!(x[i - 1], c::DOT | c::QDOT) {
                x[i] = c::NAME;
            }
        }
        x.push(c::EOF);
        let r: Vec<u8> = out.role[..t.n].iter().map(|&r| NORM[r as usize]).collect();
        let block = |r: u8| matches!(r, BLOCK | FNBODY | STATIC_BLOCK);
        let mut i = 0;
        while i < t.n {
            let start = i == 0
                || match r[i - 1] {
                    SEMI | EMPTY | ELSE | DO | LABEL_COLON | CASE_COLON => true,
                    x if block(x) => true,
                    CLOSE => {
                        let o = out.link[i - 1] as usize;
                        if block(r[o]) {
                            // a statement block or the body of a declaration
                            !(r[o] == FNBODY && matches!(x[i], c::RP | c::COMMA | c::SEMI | c::DOT | c::LP | c::RC | c::RB | c::COLON))
                        } else {
                            matches!(r[o], HEAD)
                        }
                    }
                    _ => false,
                };
            if !start || matches!(x[i], c::RC) {
                i += 1;
                continue;
            }
            let mut q = i;
            let mut depth = 0i32;
            while q < t.n && !matches!(x[q], c::SEMI | c::LC | c::RC) {
                match x[q] {
                    c::LP | c::LB => depth += 1,
                    c::RP | c::RB => depth -= 1,
                    _ => {}
                }
                q += 1;
            }
            let ty = if q >= t.n { 4 } else if x[q] == c::SEMI { if depth == 0 { 0 } else { 4 } } else if x[q] == c::RC { if depth == 0 { 2 } else { 4 } } else if depth == 0 && block(r[q]) { 1 } else { 3 };
            let end = if x[q.min(t.n)] == c::RC { q } else { (q + 1).min(t.n) };
            let len = end - i;
            count[ty][0] += 1;
            count[ty][1] += len as u64;
            if ty < 3 {
                let h = hash(&x[i..end]);
                for (b, t) in tables.iter_mut().enumerate() {
                    let slot = &mut t[(h >> 40) as usize & ((1 << bits[b]) - 1)];
                    let ok = *slot == h;
                    *slot = h;
                    for (l, lim) in [8, 16, 32].into_iter().enumerate() {
                        if ok && len <= lim {
                            hits[ty][l][b].0 += 1;
                            hits[ty][l][b].1 += len as u64;
                        }
                    }
                }
            }
            i = end.max(i + 1);
        }
    }
    println!("{total} tokens");
    let pc = |x: u64| 100.0 * x as f64 / total as f64;
    for ty in 0..5 {
        println!("{:28} {:5.2} per 100 tokens, {:4.1}% of tokens", names[ty], pc(count[ty][0]), pc(count[ty][1]));
        if ty < 3 {
            for (l, lim) in [8, 16, 32].into_iter().enumerate() {
                print!("     up to {lim:2}, tables 2^{bits:?}: ");
                for b in 0..4 {
                    print!("  {:5.1}% of them, {:4.1}% of tokens", 100.0 * hits[ty][l][b].0 as f64 / count[ty][0] as f64, pc(hits[ty][l][b].1));
                }
                println!();
            }
        }
    }
}
