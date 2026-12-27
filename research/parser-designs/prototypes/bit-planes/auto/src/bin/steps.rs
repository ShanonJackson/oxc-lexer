//! `steps <path>...`: the automaton pass alone, by kernel and number of streams. Best of ROUNDS (15) runs per file on
//! lanes that `scan` just made, so caches are warm and noise from outside is left out. STREAMS_LIST=1,2,4,8
use lab::auto::Auto;
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    let rounds: usize = std::env::var("ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(15);
    let list = std::env::var("STREAMS_LIST").unwrap_or_else(|_| "8".into());
    let streams: Vec<usize> = list.split(',').map(|s| s.parse().unwrap()).collect();
    let min: usize = std::env::var("MIN_TOKENS").ok().and_then(|s| s.parse().ok()).unwrap_or(3000);
    pin(2);
    let mut auto = Auto::default();
    let mut total = 0usize;
    let mut sum = vec![[0f64; 4]; streams.len()];
    let mut cuts = vec![0f64; streams.len()];
    for p in collect(std::env::args().skip(1)) {
        let input = load(&p);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < min {
            continue;
        }
        let mut out = Out::with_len(t.n);
        auto.set(0, 0);
        if auto.parse(&t, &mut out).is_err() {
            continue;
        }
        total += t.n;
        for (x, &j) in streams.iter().enumerate() {
            let mut best = [f64::MAX; 5];
            for _ in 0..rounds {
                for kernel in 0..5 {
                    auto.set(j, if kernel == 4 { 9 } else { kernel as u8 });
                    let from = tick();
                    // SAFETY: the lanes are those of the last file.
                    unsafe { auto.run(t.n) };
                    let took = (tick() - from) as f64;
                    if took < best[kernel] {
                        best[kernel] = took;
                    }
                }
            }
            for k in 0..4 {
                sum[x][k] += best[k];
            }
            cuts[x] += best[4];
        }
    }
    let f = core_per_tsc() / total as f64;
    println!("{total} tokens; cycles per token of the automaton pass, best of {rounds}");
    println!("streams   compiler     two   three    four   (cutting alone)");
    for (x, j) in streams.iter().enumerate() {
        println!("{j:>7}   {:8.2} {:7.2} {:7.2} {:7.2}   {:.3}", sum[x][0] * f, sum[x][1] * f, sum[x][2] * f, sum[x][3] * f, cuts[x] * f);
    }
}
