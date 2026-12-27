//! `evsim <files>`: what if `rh`'s first pass settled more? Takes the events `rh` jumps on, drops those a stronger pass
//! would settle, and counts dispatches and their mispredictions, for one event per jump and for pairs.
use lab::input::{collect, load};
use lab::parsers::{Parser, all};
use lab::predict::Model;
use lab::rh::c;
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::HashMap;

const E: u8 = 0x80;

fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(8);
    let files = collect(std::env::args().skip(1));
    let mut tokens = Tokens::new();
    let mut rd = all().into_iter().find(|p| p.name() == "rd").unwrap();
    let mut rh = lab::rh::Rh::default();
    let names = ["now", "+ commas in calls", "+ arrays", "+ groups, heads", "+ near `=`", "+ quiet `;`", "+ nested twice"];
    let mut by = vec![[0u64; 256]; 7];
    const D: usize = 7;
    let mut m: Vec<[[Model; 2]; 3]> = (0..D).map(|_| std::array::from_fn(|_| [Model::new(false), Model::new(true)])).collect();
    let mut events = [0u64; D];
    let mut steps = [[0u64; 3]; D];
    let mut miss = [[[0u64; 2]; 3]; D];
    let mut pairs: HashMap<(u8, u8), u64> = HashMap::new();
    let mut total = 0u64;
    // PAIRS=<file> N=<n>: only the first n pairs of the list are taken together
    let list: Vec<(u8, u8)> = std::env::var("PAIRS").ok().map(|f| std::fs::read_to_string(f).unwrap().lines().filter_map(|l| {
        let mut w = l.split_whitespace();
        Some((u8::from_str_radix(w.next()?, 16).ok()?, u8::from_str_radix(w.next()?, 16).ok()?))
    }).collect()).unwrap_or_default();
    let limit: usize = std::env::var("N").ok().and_then(|c| c.parse().ok()).unwrap_or(usize::MAX);
    let mut allowed = vec![list.is_empty(); 1 << 16];
    for (x, y) in list.iter().take(limit) { allowed[(*x as usize) << 8 | *y as usize] = true }
    let dd: usize = std::env::var("PD").ok().and_then(|c| c.parse().ok()).unwrap_or(4);
    for f in files.iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let (mut a, mut z) = (Out::with_len(t.n), Out::with_len(t.n));
        if t.n < 8 || !rd.parse(&t, &mut a) {
            continue;
        }
        rh.trace.clear();
        assert!(rh.parse(&t, &mut z).is_ok());
        let n = t.n;
        total += n as u64;
        let role = |i: usize| NORM[a.role[i] as usize];
        let code: Vec<u8> = (0..n + 8).map(|i| rh.code_at(i)).collect();
        let cls = |i: usize| code[i] & !E;
        for d in 0..D {
            let (commas, twice, assign, semis) = (d >= 1, if d == 6 { 2 } else { 1 }, d >= 4, d >= 5);
            let (arrays, groups) = (d >= 2, d >= 3);
            let mut ev: Vec<bool> = (0..n + 1).map(|i| rh.is_event(i)).collect();
            for _ in 0..twice {
                let old = ev.clone();
                let mut i = 0;
                while i < n {
                    // from every opener behind an operand to the first event that is no comma
                    if old[i] && (code[i] == E | c::LP || code[i] == E | c::LB || arrays && code[i] == c::LB || groups && code[i] == c::LP) {
                        let mut j = i + 1;
                        while j < n && (!old[j] || commas && matches!(code[i], x if x == E | c::LP || x == c::LB) && code[j] == E | c::CM) { j += 1 }
                        // the pass works on words of 64
                        if j < n && j / 64 == i / 64 && j - i < 64 && cls(j) == c::RP + (code[i] & 1) && (code[j] >= E || j == i + 1 && code[i] == E | c::LP) {
                            for k in i..=j { ev[k] = false }
                        }
                    }
                    i += 1;
                }
            }
            if assign {
                let old = ev.clone();
                for i in 1..n {
                    if !(old[i] && matches!(code[i], x if x == E | c::EQ || x == E | c::ASOP)) { continue }
                    let mut j = i + 1;
                    while j < n && !old[j] { j += 1 }
                    let fits = j < n && j - i <= 8 && j > i + 1 && code[j] >= E && matches!(cls(j), c::SEMI | c::CM | c::RP | c::RB | c::RC);
                    if !fits { continue }
                    // the target: a chain that starts behind something harmless
                    let mut s = i;
                    while s > 0 && !old[s - 1] && !(matches!(cls(s), c::ID | c::THIS | c::SUPER) && code[s] < E) { s -= 1 }
                    let ok = matches!(cls(s), c::ID | c::THIS | c::SUPER) && code[s] < E && (s..i).all(|k| !old[k] && !matches!(cls(k), c::OROR..=c::UNOP) || cls(k) == c::DOT) && matches!(cls(i - 1), c::ID | c::NAME | c::RB)
                        && (s == 0 || !matches!(cls(s - 1), c::OROR..=c::AWAIT | c::NEW | c::INCDEC | c::DOT | c::QDOT | c::EXTENDS));
                    if ok { ev[i] = false }
                }
            }
            if semis {
                let old = ev.clone();
                for i in 1..n {
                    if old[i] && code[i] == E | c::SEMI && role(i) == SEMI {
                        let mut j = i - 1;
                        while j > 0 && !old[j] { j -= 1 }
                        if cls(j) == c::SEMI && role(j) == SEMI { ev[i] = false }
                    }
                }
            }
            for i in 0..n { if ev[i] { by[d][role(i) as usize] += 1 } }
            events[d] += (0..n).filter(|&i| ev[i]).count() as u64;
            let mut seq: Vec<(u32, u32)> = Vec::new();
            let strict = std::env::var("STRICT").is_ok();
            // position in the thinned list
            let mut place = vec![0u32; n + 2];
            for i in 0..=n { place[i + 1] = place[i] + ev[i] as u32 }
            let mut all: Vec<usize> = (0..=n).filter(|&i| ev[i]).collect();
            all.push(n);
            for x in &rh.trace {
                let at = ((x.1 >> 8) as usize).min(n);
                if !ev[at] { continue }
                if strict {
                    if let Some(l) = seq.last() {
                        // an event consumed together with the one before
                        if place[at] == l.0 + 2 {
                            let i = all[l.0 as usize + 1];
                            seq.push((l.0 + 1, (i as u32) << 8 | code[i] as u32));
                        }
                    }
                }
                seq.push((place[at], x.1));
            }
            for g in 0..3 {
                let mut at = 0x1000u64;
                let mut i = 0;
                while i < seq.len() {
                    let mut s = seq[i].1 as u8 as u64;
                    let mut k = 1;
                    while k <= g && i + k < seq.len() && (g > 1 || allowed[(seq[i].1 as u8 as usize) << 8 | seq[i + 1].1 as u8 as usize]) && seq[i + k].0 > seq[i + k - 1].0 && seq[i + k].0 - seq[i + k - 1].0 <= if strict { 1 } else { 2 } {
                        s = s << 8 | seq[i + k].1 as u8 as u64;
                        k += 1;
                    }
                    if g == 1 && d == dd && k == 2 { *pairs.entry((seq[i].1 as u8, seq[i + 1].1 as u8)).or_default() += 1 }
                    let to = 0x10_0000 + (s.wrapping_mul(0x9E3779B97F4A7C15) >> 44 << 5);
                    steps[d][g] += 1;
                    for w in 0..2 { miss[d][g][w] += m[d][g][w].jump(at, to) as u64 }
                    at = to + 0x33;
                    i += k;
                }
            }
        }
    }
    println!("{total} tokens; per 100 tokens: events, then for 1, 2, 3 events per jump: jumps, mispredicted glc, big");
    for d in 0..D {
        print!("{:24} {:6.2} ", names[d], 100.0 * events[d] as f64 / total as f64);
        for g in 0..3 {
            print!(" | {:6.2} {:6.2} {:6.2}", 100.0 * steps[d][g] as f64 / total as f64, 100.0 * miss[d][g][0] as f64 / total as f64, 100.0 * miss[d][g][1] as f64 / total as f64);
        }
        println!();
    }
    for d in [1, 3, 5] {
        let mut v: Vec<usize> = (0..256).collect();
        v.sort_by_key(|&r| std::cmp::Reverse(by[d][r]));
        println!("{}: {}", names[d], v[..36].iter().map(|&r| format!("{} {:.2}", NAMES[r], 100.0 * by[d][r] as f64 / total as f64)).collect::<Vec<_>>().join(", "));
    }
    let mut v: Vec<_> = pairs.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    let all: u64 = v.iter().map(|x| x.1).sum();
    if let Ok(f) = std::env::var("SAVE") {
        std::fs::write(f, v.iter().map(|((x, y), k)| format!("{x:02x} {y:02x} {k}\n")).collect::<String>()).unwrap();
    }
    let mut sum = 0;
    for (i, ((x, y), k)) in v.iter().enumerate() {
        sum += k;
        if i < 40 || [59, 99, 199].contains(&i) { println!("{i:3} {x:02x} {y:02x} {:.2} {:.1}%", 100.0 * *k as f64 / total as f64, 100.0 * sum as f64 / all as f64) }
    }
}
