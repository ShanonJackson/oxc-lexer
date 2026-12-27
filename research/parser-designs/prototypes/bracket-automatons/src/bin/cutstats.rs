//! What finding the states at the cuts costs, in steps: frames, blocks looked at, steps forward. Replays `resolve` in a
//! simple form on the lanes that `Pda` leaves for a file.
use lab::input::{collect, load};
use lab::pda::auto::{EACH, Pda, ROW, STEP};
use lab::pda::classes::COLUMNS;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    let mut p = Pda::default();
    let mut tokens = Tokens::new();
    let (mut cuts, mut frames, mut steps, mut blocks, mut unknown, mut total) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let mut hist = [0u64; 16];
    let mut worst: Vec<(usize, String)> = Vec::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n <= STEP {
            continue;
        }
        let mut out = Out::with_len(t.n);
        if p.parse(&t, &mut out).is_err() {
            continue;
        }
        total += t.n as u64;
        // Columns are only kept for one chunk, so they are made again here from roles.
        let cols = p.columns(&t);
        let a = p.ast(&t, out.role.as_ptr());
        let depth = |i: usize| unsafe { *a.depth.add(i).sub(1) as usize };
        let m = p.m;
        let step = |s: usize, c: u8| m.table[s / ROW * COLUMNS + c as usize];
        // State in front of every token.
        let mut slots = [0usize; 300];
        slots[0] = m.a.start as usize * ROW;
        let mut before = vec![0usize; t.n + 1];
        for i in 0..t.n {
            let d = depth(i);
            before[i] = slots[d];
            let e = step(slots[d], cols[i]);
            slots[d] = e as u16 as usize;
            slots[d + 1] = (e >> 16) as u16 as usize;
        }
        let mut at = EACH;
        while at < t.n {
            let last = at - EACH;
            let deep = depth(at);
            let (mut low, mut i) = (deep, at);
            let mut openers = [0usize; 300];
            while low > 0 {
                let Some(o) = (last..i).rev().find(|&j| depth(j) < low) else { break };
                i = o;
                low -= 1;
                openers[low] = o;
            }
            let mut from = last;
            if depth(last) != low {
                from = (last..at).find(|&j| depth(j) == low).unwrap_or(at);
            }
            let mut mine = 0usize;
            for d in low..=deep {
                let to = if d < deep { openers[d] } else { at };
                let r = &m.resets.tables[m.resets.of[before[from] / ROW] as usize];
                // Last token whose column fixes the state.
                let mut j = to;
                let mut found = false;
                while j > from {
                    j -= 1;
                    if depth(j) == d && depth(j + 1) == d && r.to[cols[j] as usize] != u16::MAX {
                        found = true;
                        break;
                    }
                }
                let start = if found { j + 1 } else { from };
                unknown += !found as u64;
                blocks += (to - start) as u64 / 32 + 1;
                let mut q = start;
                while q < to {
                    if depth(q) == d {
                        mine += 1;
                    }
                    q += 1;
                }
                from = to + 1;
                frames += 1;
            }
            steps += mine as u64;
            hist[(usize::BITS - mine.leading_zeros()) as usize] += 1;
            worst.push((mine, format!("{path} token {at} line {}", t.src[..t.spans[at].start as usize].iter().filter(|&&c| c == b'\n').count() + 1)));
            cuts += 1;
            at += EACH;
        }
    }
    println!("{cuts} cuts in {total} tokens; per cut {:.1} frames, {:.1} blocks, {:.1} steps; no fixed state in {:.2} frames", frames as f64 / cuts as f64, blocks as f64 / cuts as f64, steps as f64 / cuts as f64, unknown as f64 / cuts as f64);
    println!("steps: below 1, 2, 4 ..: {hist:?}");
    worst.sort_by(|a, b| b.0.cmp(&a.0));
    for (n, w) in worst.iter().take(12) {
        println!("{n:>6} {w}");
    }
}
