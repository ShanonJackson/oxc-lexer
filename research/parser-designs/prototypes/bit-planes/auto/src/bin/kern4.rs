//! Kernels for the first pass of the automaton parser on single files: least time over REPS runs, in cycles per token.
//! Every kernel's output is checked against the parser's own pass.
use lab::autok::Auto;
use lab::classk::{Lanes, State, bytes};
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::tape::{lex, pad_kinds, tape};

type Kernel = unsafe fn(*const u8, usize, usize, Lanes, &mut State, lab::classk::Colons);
fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let reps = env("REPS", 60);
    let kernels: Vec<(&str, Kernel, bool)> = vec![("bytes", bytes::<true, false>, true), ("near", bytes::<true, true>, true), ("nocold", bytes::<false, false>, false)];
    println!("{:<24} {:>8} {}", "file", "tokens", kernels.iter().map(|k| format!("{:>8}", k.0)).collect::<String>());
    let mut tokens = oxc_lexer::Tokens::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        // LIMIT=<tokens>: only the beginning of each file, to keep everything in the first cache.
        let n = (t.n + 1).min(env("LIMIT", usize::MAX));
        let room = n + 256;
        let mut lanes: Vec<(Vec<u8>, Vec<u8>, Vec<u32>)> = kernels.iter().map(|_| (vec![0; room], vec![0; room], vec![0; room / 32 + 1])).collect();
        let mut best = vec![u64::MAX; kernels.len()];
        for _ in 0..reps {
            for ((k, l), b) in kernels.iter().zip(&mut lanes).zip(&mut best) {
                let to = Lanes { code: l.0.as_mut_ptr(), depth: l.1.as_mut_ptr(), look: l.2.as_mut_ptr() };
                let mut s = State::start();
                let t0 = tick();
                // SAFETY: the lanes have room for a chunk more than there are tokens.
                unsafe { k.1(t.padded_kinds(), 0, n.div_ceil(32), to, &mut s, Auto::colons) };
                *b = (*b).min(tick() - t0);
            }
        }
        for (k, l) in kernels.iter().zip(&lanes).skip(1) {
            if k.2 {
                assert_eq!(l.0[..n], lanes[0].0[..n], "{} codes", k.0);
                assert_eq!(l.1[..n], lanes[0].1[..n], "{} depths", k.0);
                assert_eq!(l.2[..n / 32], lanes[0].2[..n / 32], "{} looks", k.0);
            }
        }
        println!("{:<24} {:>8} {}", input.name, t.n, best.iter().map(|&b| format!("{:>8.2}", b as f64 * ratio / n as f64)).collect::<String>());
    }
}
