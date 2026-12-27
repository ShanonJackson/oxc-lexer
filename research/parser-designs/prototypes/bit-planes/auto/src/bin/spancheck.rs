//! Checks `spans` against the links of recursive descent and times it on the lanes of version 3.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::parsers::{Parser, Rd, V3};
use lab::roles::*;
use lab::spans::{K, Lanes, Far, spans};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let timed = std::env::var("TIMED").is_ok();
    if timed { pin(3); }
    let ratio = core_per_tsc();
    let mut v3 = V3::default();
    let mut fb = Far::default();
    fb.reserve(1 << 22);
    let mut far_cycles = 0f64;
    let mut events = 0u64;
    let (mut n_all, mut cycles, mut good, mut far, mut bad) = (0usize, 0f64, 0u64, 0u64, 0u64);
    let mut key = vec![0u8; 1 << 22];
    let mut span = vec![0u8; 1 << 22];
    let mut wrong = [0u64; 256];
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut a = Out::with_len(t.n);
        let mut out = Out::with_len(t.n);
        if !Rd.parse(&t, &mut a) || !v3.parse(&t, &mut out) || t.n + 128 > key.len() {
            continue;
        }
        let (depth, level) = v3.lanes().unwrap();
        let l = Lanes { class: v3.classes(), level, depth, key: key.as_mut_ptr(), span: span.as_mut_ptr(), n: t.n };
        if timed {
            let mut best = u64::MAX;
            for _ in 0..7 {
                let t0 = tick();
                unsafe { spans(l) };
                best = best.min(tick() - t0);
            }
            cycles += best as f64 * ratio;
            let mut best = u64::MAX;
            for _ in 0..7 {
                let t0 = tick();
                unsafe { fb.fill(l) };
                best = best.min(tick() - t0);
            }
            far_cycles += best as f64 * ratio;
        } else {
            unsafe { spans(l) };
            unsafe { fb.fill(l) };
        }
        n_all += t.n;
        events += fb.mask[..t.n.div_ceil(64)].iter().map(|m| m.count_ones() as u64).sum::<u64>();
        for i in 0..t.n {
            let r = NORM[a.role[i] as usize];
            // Heads of `for in` and `for of`, classes and heritages end by rules of their own.
            if !LEAN_LINK[r as usize] || matches!(r, CLOSE | TPL_TAIL | FOR_IN | FOR_OF | CLASS_DECL | CLASS_EXPR | EXTENDS | YIELD) {
                continue;
            }
            let e = a.link[i] as usize;
            let s = span[i] as usize;
            let opener = unsafe { *depth.add(i) > *depth.add(i).sub(1) };
            if s == 0 && opener && fb.closer(i) == e { good += 1 } else if s == 0 && !opener && e - i > K { far += 1 } else if i + s == e { good += 1 } else {
                bad += 1;
                wrong[r as usize] += 1;
                if bad as usize <= show {
                    let near: Vec<_> = (i.saturating_sub(4)..(i + 14).min(t.n)).map(|j| t.text(j).chars().take(10).collect::<String>()).collect();
                    println!("{path} token {i} {} ends at +{} not +{s}: {}", NAMES[r as usize], e - i, near.join(" "));
                }
            }
        }
    }
    println!("{:.1} far openers per 1000 tokens", 1000.0 * events as f64 / n_all as f64);
    println!("{n_all} tokens; {good} right, {far} farther than {K}, {bad} wrong{}", if timed { format!("; {:.2} cycles/token, far brackets {:.2}", cycles / n_all as f64, far_cycles / n_all as f64) } else { String::new() });
    for (r, &x) in wrong.iter().enumerate() { if x > 0 { println!("   wrong {} {x}", NAMES[r]); } }
}
