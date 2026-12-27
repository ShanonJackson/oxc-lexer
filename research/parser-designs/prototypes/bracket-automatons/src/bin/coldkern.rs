//! The automaton's loop on real chunks as they come: the first run right after the chunk was classified, with nothing of it
//! in the first cache, against further runs over the same chunk. `full` has one index register, `eight` one per stream.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::pda::auto::{EACH, Pda, SLOT, SLOTS, STEP, STREAMS};
use lab::pda::kernels;
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    pin(std::env::var("CORE").ok().and_then(|c| c.parse().ok()).unwrap_or(3));
    let ratio = core_per_tsc();
    let mut p = Pda::default();
    let mut tokens = Tokens::new();
    let files = collect(std::env::args().skip(1));
    for (name, eight) in [("full", false), ("eight", true)] {
        let mut sums = [0u64; 4];
        let mut count = 0u64;
        for path in &files {
            let input = load(path);
            lex(&input, &mut tokens);
            let pad = pad_kinds(&tokens);
            let t = tape(&input, &tokens, &pad);
            if t.n < STEP {
                continue;
            }
            p.chunks(&t, true, &mut |hot, n| unsafe {
                if n != STEP {
                    return;
                }
                count += 1;
                let slots: Vec<u8> = std::slice::from_raw_parts(hot.add(SLOTS), STREAMS * SLOT).to_vec();
                let from: [usize; STREAMS] = std::array::from_fn(|j| j * EACH);
                for s in &mut sums {
                    hot.add(SLOTS).copy_from_nonoverlapping(slots.as_ptr(), slots.len());
                    let t0 = tick();
                    if eight { kernels::RUN[STREAMS - 1](hot, &from, EACH / 4) } else { kernels::full(hot) }
                    *s += tick() - t0;
                }
                hot.add(SLOTS).copy_from_nonoverlapping(slots.as_ptr(), slots.len());
            });
        }
        println!("{name}: {count} chunks, cycles per token by run: {:?}", sums.map(|s| (1000.0 * s as f64 * ratio / (count as f64 * STEP as f64)).round() / 1000.0));
    }
}
