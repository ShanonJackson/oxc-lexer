//! `dists <files>`: how far the ends of operators and brackets are, per role: share within 1, 2, 4, 6, 8, 12, 16 tokens.
use lab::input::{collect, load};
use lab::parsers::all;
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(4);
    let files = collect(std::env::args().skip(1));
    let mut tokens = Tokens::new();
    let mut p = all().into_iter().find(|p| p.name() == "rd").unwrap();
    let mut out = Out::with_len(1 << 21);
    let mut h = vec![[0u64; 18]; 256];
    let mut total = 0u64;
    // runs between events when operands, chains, near operators and flat brackets are skipped
    let mut runs = [0u64; 40];
    for f in files.iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < 8 || !p.parse(&t, &mut out) { continue }
        total += t.n as u64;
        let r: Vec<u8> = out.role[..t.n].iter().map(|&r| NORM[r as usize]).collect();
        for i in 0..t.n {
            let d = (out.link[i] as usize).wrapping_sub(i);
            if HAS_LINK[r[i] as usize] && r[i] != CLOSE { h[r[i] as usize][d.min(17)] += 1 }
        }
        let mut a: Vec<bool> = (0..t.n).map(|i| matches!(r[i], REF | LIT | THIS | DOT | NAME | KEY | BIND) || matches!(r[i], BIN | UNARY) && (out.link[i] as usize) - i <= 8).collect();
        for i in 0..t.n {
            if matches!(r[i], CALL | INDEX) {
                let e = out.link[i] as usize;
                if e - i <= 8 && (i + 1..e).all(|j| a[j]) { a[i] = true; a[e] = true }
            }
        }
        let mut len = 0;
        for i in 0..t.n { if a[i] { len += 1 } else { runs[len.min(39)] += 1; len = 0 } }
    }
    for r in [BIN, UNARY, CALL, INDEX, ARRAY, GROUP, HEAD, OBJECT, SEP, SEQ, ASSIGN, INIT, PROP_COLON, COND_Q, COND_C, RETURN, VAR] {
        let v = &h[r as usize];
        let s: u64 = v.iter().sum();
        print!("{:11} {:5.2} per 100;", NAMES[r as usize], 100.0 * s as f64 / total as f64);
        for d in [1, 2, 4, 6, 8, 12, 16] { print!("  <={d}: {:4.1}%", 100.0 * v[..=d].iter().sum::<u64>() as f64 / s as f64) }
        println!();
    }
    let s: u64 = runs.iter().sum();
    let mut acc = 0;
    print!("events {:.1} per 100 tokens; tokens skipped before an event:", 100.0 * s as f64 / total as f64);
    for (l, c) in runs.iter().enumerate().take(24) { acc += c; print!(" {l}:{:.1}%", 100.0 * acc as f64 / s as f64) }
    println!();
}
