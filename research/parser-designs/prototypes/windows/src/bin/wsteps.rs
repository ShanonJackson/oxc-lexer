//! `wsteps <path>...`: the word kernel against the single-step kernel, best of ROUNDS (9) runs per file on warm lanes.
//! STREAMS_LIST=1,2,4,6 for the word kernel; the single-step kernel runs with 8.
use lab::auto::Auto;
use lab::auto::wordy::Dict;
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let rounds: usize = std::env::var("ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(9);
    let list = std::env::var("STREAMS_LIST").unwrap_or_else(|_| "1,2,3,4,5,6".into());
    let streams: Vec<usize> = list.split(',').map(|s| s.parse().unwrap()).collect();
    let min: usize = std::env::var("MIN_TOKENS").ok().and_then(|s| s.parse().ok()).unwrap_or(3000);
    let most: usize = std::env::var("MOST_TOKENS").ok().and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
    pin(3);
    let mut auto = Auto::default();
    let d = Dict::load().unwrap();
    let (mut total, mut all_words) = (0usize, 0usize);
    let mut sum = vec![[0f64; 2]; streams.len()];
    let mut single = [0f64; 2];
    let mut letters = 0f64;
    for p in collect(std::env::args().skip(1)) {
        let input = load(&p);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < min || t.n > most { continue; }
        let mut out = Out::with_len(t.n);
        auto.set(0, 0);
        if auto.parse(&t, &mut out).is_err() || auto.parse_words(&t, &mut out).is_err() { continue; }
        total += t.n;
        let mut words = 0;
        let mut best = f64::MAX;
        for _ in 0..rounds {
            let from = tick();
            // SAFETY: the lanes are those of the last file.
            words = unsafe { auto.letters(t.n + 1, &d.behind, &d.front) };
            best = best.min((tick() - from) as f64);
        }
        letters += best;
        all_words += words;
        for k in 0..2 {
            let mut best = f64::MAX;
            for _ in 0..rounds {
                auto.set(8, if k == 1 { 9 } else { 0 });
                let from = tick();
                // SAFETY: as above.
                unsafe { auto.run(t.n) };
                best = best.min((tick() - from) as f64);
            }
            single[k] += best;
        }
        for (x, &j) in streams.iter().enumerate() {
            for k in 0..2 {
                let mut best = f64::MAX;
                for _ in 0..rounds {
                    auto.set(8, if k == 1 { 9 } else { 0 });
                    auto.words.streams = j;
                    let from = tick();
                    // SAFETY: as above.
                    unsafe { auto.run_words(t.n, words, out.role.as_mut_ptr()) };
                    best = best.min((tick() - from) as f64);
                }
                sum[x][k] += best;
            }
        }
    }
    let f = core_per_tsc() / total as f64;
    println!("{}", Auto::about_words());
    println!("{total} tokens in {all_words} words ({:.3}); cycles per token, best of {rounds}; cutting included, and alone", total as f64 / all_words as f64);
    println!("letters {:.2}; single steps, 8 streams: {:.2} ({:.2})", letters * f, single[0] * f, single[1] * f);
    for (x, j) in streams.iter().enumerate() {
        println!("words, {j} streams: {:.2} ({:.2})   {:.2} per word", sum[x][0] * f, sum[x][1] * f, (sum[x][0] - sum[x][1]) * f * total as f64 / all_words as f64);
    }
}
