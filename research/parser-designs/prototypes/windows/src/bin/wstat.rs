//! What the dictionary covers of the given files, counted by the kernel itself (feature `count`), and whether the word
//! kernel's lanes equal the single-step automaton's.
use lab::auto::Auto;
use lab::auto::wordy::SLOW;
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::sync::atomic::Ordering::Relaxed;
fn main() {
    println!("{}", Auto::about_words());
    let (mut a, mut w) = (Auto::default(), Auto::default());
    let mut tokens = Tokens::new();
    let (mut files, mut n, mut words, mut bad, mut refused) = (0, 0usize, 0usize, 0, 0);
    for p in collect(std::env::args().skip(1)) {
        let input = load(&p);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < 8 { continue; }
        let (mut x, mut y) = (Out::with_len(t.n), Out::with_len(t.n));
        let (r, s) = (a.parse(&t, &mut x), w.parse_words(&t, &mut y));
        if r.is_ok() != s.is_ok() {
            println!("{p}: {:?} against {:?}", r.err(), s.err());
            bad += 1;
            continue;
        }
        if r.is_err() { refused += 1; continue; }
        files += 1;
        n += t.n + 1;
        words += w.word_list(t.n + 1).len();
        let (l, m) = (a.snapshot(&x, t.n), w.snapshot(&y, t.n));
        for (k, name) in ["role", "depth", "key", "span"].iter().enumerate() {
            if let Some(i) = (0..t.n).find(|&i| l[k][i] != m[k][i]) {
                println!("{p}: {name} of token {i} of {} is {} rather than {}", t.n, m[k][i], l[k][i]);
                bad += 1;
                break;
            }
        }
    }
    let (s, st) = (SLOW[0].load(Relaxed), SLOW[1].load(Relaxed));
    println!("{files} files, {n} tokens, {words} words, {:.3} tokens a word; {bad} files differ, {refused} refused by both", n as f64 / words as f64);
    println!("slow: {s} words ({:.3}% of all), {:.2} per 1000 tokens, {:.2} tokens each", 100.0 * s as f64 / words as f64, 1e3 * s as f64 / n as f64, st as f64 / s.max(1) as f64);
}
