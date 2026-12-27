//! Which rules of the error plane see something in files that are valid. `alarms <files or directories>`; SHOW (5 per rule).
use lab::bits::Bits;
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|c| c.parse().ok()).unwrap_or(5);
    let mut b = Bits::default();
    b.check = 2;
    let mut tokens = oxc_lexer::Tokens::new();
    let mut count = [0usize; 32];
    let mut all = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        all += t.n;
        b.fired = 0;
        b.seen.clear();
        b.reserve(t.n);
        let _ = b.parse(&t, &mut out);
        for &(r, j) in &b.seen {
            count[r as usize] += 1;
            if count[r as usize] <= show {
                let j = j as usize;
                let text: Vec<&str> = (j.saturating_sub(12)..(j + 8).min(t.n)).map(|i| t.text(i)).map(|s| s.get(..30).unwrap_or(s)).collect();
                println!("rule {r} at {j} {:?} of {}: {}", if j < t.n { t.text(j) } else { "end" }, path, text.join(" ").replace('\n', "\\n"));
            }
        }
    }
    println!("{all} tokens; alarms by rule: {:?}", count.iter().enumerate().filter(|c| *c.1 > 0).collect::<Vec<_>>());
}
