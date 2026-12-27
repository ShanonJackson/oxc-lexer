//! What finding the states at the cuts costs, warm and as it comes: cycles per cut for the first, second and further runs over
//! the same chunk. Only full chunks.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::pda::auto::{EACH, Pda, STEP, STREAMS};
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    pin(std::env::var("CORE").ok().and_then(|c| c.parse().ok()).unwrap_or(3));
    let ratio = core_per_tsc();
    let mut p = Pda::default();
    let mut tokens = Tokens::new();
    let mut sums = [0u64; 6];
    let mut chunks = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < STEP {
            continue;
        }
        p.chunk_cuts(&t, &mut |cuts, n| {
            if n != STEP {
                return;
            }
            chunks += 1;
            for s in &mut sums {
                let t0 = tick();
                cuts();
                *s += tick() - t0;
            }
        });
    }
    println!("{chunks} chunks, tables {}", lab::pda::auto::machine().resets.tables.len());
    for s in sums {
        println!("{:.0} cycles per cut, {:.3} per token", s as f64 * ratio / (chunks * (STREAMS - 1)) as f64, s as f64 * ratio / (chunks * STREAMS * EACH) as f64);
    }
}
