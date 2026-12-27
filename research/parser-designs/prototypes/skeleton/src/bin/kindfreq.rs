//! How often each token kind occurs, per 10,000 tokens.
use lab::input::{collect, load};
use lab::tape::lex;
use oxc_lexer::Tokens;
fn main() {
    let mut h = [0u64; 256];
    let mut n = 0u64;
    let mut names: Vec<String> = vec![String::new(); 256];
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        for k in &tokens.kinds()[..tokens.token_count()] {
            h[*k as usize] += 1;
            n += 1;
            if names[*k as usize].is_empty() { names[*k as usize] = format!("{k:?}"); }
        }
    }
    let mut v: Vec<usize> = (0..256).filter(|&k| h[k] > 0).collect();
    for r in 0..16 {
        let s: u64 = h[r * 16..r * 16 + 16].iter().sum();
        if s > 0 { println!("row {r:x}: {:.2}%", s as f64 * 100.0 / n as f64); }
    }
    v.sort_by_key(|&k| std::cmp::Reverse(h[k]));
    println!("{}", v.iter().map(|&k| format!("{}({k}) {:.1}", names[k], h[k] as f64 * 1e4 / n as f64)).collect::<Vec<_>>().join(", "));
    println!("never seen: {:?}", (0..207).filter(|&k| h[k] == 0).collect::<Vec<_>>());
}
