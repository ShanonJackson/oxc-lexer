//! The step loops on the real table and real lanes: cycles per token by streams and tokens per round.
//! Every role is compared with the scalar reference. REPS (9), CORE (3).
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::kern::{KERNELS, Run};
use lab::vpa::*;
use oxc_lexer::Tokens;

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let reps = env("REPS", 9);
    let quiet = std::env::var("QUIET").is_ok();
    let a = machine();
    let arena = Arena::default();
    println!("{:<22} {:>8} {}", "file", "tokens", (0..16).map(|k| format!("{:>6}", format!("{}x{}", k % 8 + 1, k / 8 + 1))).collect::<String>());
    let (mut sum, mut total, mut files, mut all, mut wrong) = ([0f64; 16], [0f64; 16], 0, 0, 0);
    let mut tokens = Tokens::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let n = t.n;
        let mut out = Out::with_len(n);
        let l = lanes(&arena, &t, &mut out);
        if n < 64 || slow::classify(&t, l).is_err() {
            continue;
        }
        slow::run(a, l);
        let want = out.role.clone();
        // The slots in front of every cut.
        let front = |i: usize| unsafe { *l.d.add(i).sub(1) as usize };
        let slots_at = |cuts: &[usize]| -> Vec<Vec<u16>> {
            let mut slot = [0u16; 260];
            slot[0] = a.start;
            let mut v = Vec::new();
            for i in 0..=*cuts.last().unwrap() {
                if cuts.contains(&i) {
                    v.push(slot[..=front(i)].to_vec());
                }
                let c = unsafe { *l.c.add(i) };
                let e = a.steps[slot[front(i)] as usize][c as usize];
                let o = opens(c);
                slot[front(i)] = if o { e.cont } else { e.next };
                slot[front(i) + 1] = if o { e.next } else { 0 };
            }
            v
        };
        let mut best = [u64::MAX; 16];
        for (k, best) in best.iter_mut().enumerate() {
            let (streams, group) = (k % 8 + 1, k / 8 + 1);
            let each = n / streams / group * group;
            let cuts: Vec<usize> = (0..streams).map(|j| j * each).collect();
            let starts = slots_at(&cuts);
            let mut i = [0; 8];
            i[..streams].copy_from_slice(&cuts);
            let mut got = vec![0u8; n + 64];
            let run = Run { arena: arena.0, role: got.as_mut_ptr(), count: each / group, i };
            for _ in 0..reps {
                for (j, s) in starts.iter().enumerate() {
                    for (d, &s) in s.iter().enumerate() {
                        unsafe { *arena.slots(j).add(d) = [0, row_of(s) as u16] };
                    }
                }
                let t0 = tick();
                unsafe { KERNELS[group - 1][streams - 1](&run) };
                *best = (*best).min(tick() - t0);
            }
            wrong += (got[..each * streams] != want[..each * streams]) as usize;
        }
        let per: Vec<f64> = best.iter().map(|&b| b as f64 * ratio / n as f64).collect();
        for ((s, u), v) in sum.iter_mut().zip(&mut total).zip(&per) {
            *s += v.ln();
            *u += v * n as f64;
        }
        files += 1;
        all += n;
        if !quiet {
            println!("{:<22} {n:>8} {}", &input.name[..input.name.len().min(22)], per.iter().map(|v| format!("{v:>6.2}")).collect::<String>());
        }
    }
    println!("{:<22} {files:>8} {}", "geomean", sum.iter().map(|s| format!("{:>6.2}", (s / files as f64).exp())).collect::<String>());
    println!("{:<22} {all:>8} {}", "all tokens", total.iter().map(|s| format!("{:>6.2}", s / all as f64)).collect::<String>());
    println!("{wrong} runs with a wrong role");
}
