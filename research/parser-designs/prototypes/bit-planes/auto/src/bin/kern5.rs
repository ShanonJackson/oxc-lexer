//! Why is the first pass slower inside the parser than alone? The same kernel in several surroundings, least time over
//! REPS runs in cycles per token.
use lab::autok::Auto;
use lab::classk::{Lanes, State, bytes};
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::tape::{lex, pad_kinds, tape};

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let reps = env("REPS", 60);
    let names = ["whole", "chunks", "ticks", "arena", "evict1", "evict2"];
    println!("{:<24} {:>8} {}", "file", "tokens", names.iter().map(|k| format!("{k:>8}")).collect::<String>());
    let mut tokens = oxc_lexer::Tokens::new();
    // Lanes as far apart as in the parser.
    const STRIDE: usize = (1 << 23) + 64 * 37;
    // SAFETY: a plain zeroed allocation.
    let arena = unsafe { std::alloc::alloc_zeroed(std::alloc::Layout::from_size_align(3 * STRIDE, 4096).unwrap()) };
    let mut junk = vec![1u8; 4 << 20];
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let n = t.n + 1;
        let (mut c, mut d, mut l) = (vec![0u8; n + 256], vec![0u8; n + 256], vec![0u32; n / 32 + 8]);
        let mut best = vec![Vec::new(); 6];
        for _ in 0..reps {
            for (at, b) in best.iter_mut().enumerate() {
                if at >= 4 {
                    // 1 or 4 MB of other data
                    for x in junk[..if at == 4 { 1 << 20 } else { 4 << 20 }].iter_mut().step_by(64) {
                        *x = x.wrapping_add(1);
                    }
                }
                let to = if at >= 3 {
                    // SAFETY: inside the arena.
                    unsafe { Lanes { code: arena.add(64), depth: arena.add(64 + STRIDE), look: l.as_mut_ptr() } }
                } else {
                    Lanes { code: c.as_mut_ptr(), depth: d.as_mut_ptr(), look: l.as_mut_ptr() }
                };
                let mut s = State::start();
                let mut sum = 0;
                let t0 = tick();
                // SAFETY: the lanes have room for a chunk more than there are tokens.
                unsafe {
                    if at == 0 {
                        bytes::<true, true>(t.padded_kinds(), 0, n.div_ceil(32), to, &mut s, Auto::colons);
                    } else {
                        let mut i = 0;
                        while i < n {
                            let blocks = (n - i).min(1024).div_ceil(32);
                            let t1 = if at == 2 { tick() } else { 0 };
                            bytes::<true, true>(t.padded_kinds(), i, blocks, Lanes { look: to.look.add(i / 32), ..to }, &mut s, Auto::colons);
                            if at == 2 {
                                sum += tick() - t1;
                            }
                            i += 1024;
                        }
                    }
                }
                b.push(if at == 2 { sum } else { tick() - t0 });
            }
        }
        for b in &mut best {
            b.sort();
        }
        for (what, part) in [("least", 0), ("median", reps / 2), ("90%", reps * 9 / 10)] {
            println!("{:<17}{what:>7} {:>8} {}", input.name, t.n, best.iter().map(|b| format!("{:>8.2}", b[part] as f64 * ratio / n as f64)).collect::<String>());
        }
        if false { println!("{:<24} {:>8} {}", input.name, t.n, best.iter().map(|b| format!("{:>8.2}", b[0] as f64)).collect::<String>()); }
    }
}
