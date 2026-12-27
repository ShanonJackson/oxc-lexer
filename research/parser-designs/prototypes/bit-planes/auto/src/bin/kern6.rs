//! The first pass in bytes (`classk::bytes`, without line breaks) and on planes (`planek::planes`, with line breaks),
//! alone on single files: least time over REPS runs in cycles per token.
use lab::autok::Auto;
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::tape::{lex, pad_kinds, tape};
use lab::{classk, planek};

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let reps = env("REPS", 60);
    println!("{:<28} {:>8} {:>8} {:>8} {:>8}   planes of {}", "file", "tokens", "bytes", "planes", "chunks", lab::planes::WIDE);
    let mut tokens = oxc_lexer::Tokens::new();
    let (mut logs, mut files) = ([0f64; 3], 0);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let n = t.n;
        let room = n + 1024;
        let (mut c, mut d, mut l) = (vec![0u8; room], vec![0u8; room], vec![0u32; room / 32 + 1]);
        let (mut pm, mut wd) = (vec![0u64; room / 64 + 8], vec![0u64; room / 64 + 8]);
        let mut best = [u64::MAX; 3];
        for _ in 0..reps {
            // SAFETY: the lanes have room for more than a block behind the last token.
            unsafe {
                let mut s = classk::State::start();
                let t0 = tick();
                let to = classk::Lanes { code: c.as_mut_ptr(), depth: d.as_mut_ptr(), look: l.as_mut_ptr() };
                classk::bytes::<true, true>(t.padded_kinds(), 0, (n + 1).div_ceil(32), to, &mut s, Auto::colons);
                best[0] = best[0].min(tick() - t0);

                let to = planek::Lanes { code: c.as_mut_ptr(), depth: d.as_mut_ptr(), params: pm.as_mut_ptr(), words: wd.as_mut_ptr() };
                let mut s = planek::State::start();
                let t0 = tick();
                planek::planes(t.padded_kinds(), t.lines(), n, 0, n + 1, to, &mut s);
                best[1] = best[1].min(tick() - t0);

                let mut s = planek::State::start();
                let t0 = tick();
                let mut i = 0;
                while i <= n {
                    planek::planes(t.padded_kinds(), t.lines(), n, i, (n + 1).min(i + 1024), to, &mut s);
                    i += 1024;
                }
                best[2] = best[2].min(tick() - t0);
            }
        }
        let r = best.map(|b| b as f64 * ratio / n as f64);
        println!("{:<28} {:>8} {:>8.2} {:>8.2} {:>8.2}", input.name, n, r[0], r[1], r[2]);
        for (l, r) in logs.iter_mut().zip(r) {
            *l += r.ln();
        }
        files += 1;
    }
    println!("{:<28} {:>8} {}", "geomean", "", logs.map(|l| format!("{:>8.2}", (l / files as f64).exp())).join(" "));
}
