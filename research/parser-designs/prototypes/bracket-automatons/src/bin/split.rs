//! Simulates cutting files into parts that independent streams could parse.
//! A part starts at a token whose state is guessed from its neighbours; from where it leaves the frame it started
//! in, it has to wait for the stack of the part before it.
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes::*;
use lab::vpa::*;
use oxc_lexer::Tokens;
use std::collections::BTreeMap;

fn main() {
    let a = machine();
    let find = |p: &str| a.path.iter().position(|x| x == p).unwrap() as u16;
    let s_stmt = a.start;
    // The state behind `class A { a() {}`.
    let step = |s: u16, c: u8| a.steps[s as usize][c as usize];
    let body = step(step(s_stmt, CLASS).next, LC).next;
    let member = step(step(body, IDP).next, LP).cont; // expects `{`
    let s_member = step(member, LC).cont;
    let obj = step(step(step(step(s_stmt, VAR).next, ID).next, EQ).next, LC).next;
    let after = step(step(step(obj, IDC).next, COLON).next, SN).next;
    let s_prop = step(after, COMMA).next;
    println!("statement {s_stmt}, member {s_member} ({}), property {s_prop} ({}) {}", a.path[s_member as usize], a.path[s_prop as usize], find(""));
    let part: usize = std::env::var("PART").ok().and_then(|s| s.parse().ok()).unwrap_or(2048);
    let window: usize = std::env::var("WINDOW").ok().and_then(|s| s.parse().ok()).unwrap_or(256);
    let mut tokens = Tokens::new();
    let arena = Arena::default();
    // By file size: tokens, parts, wrong guesses, tokens in rests, tokens in parts parsed again.
    let mut sums: BTreeMap<usize, [usize; 6]> = BTreeMap::new();
    let mut wrong: BTreeMap<String, usize> = BTreeMap::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        let l = lanes(&arena, &t, &mut out);
        if slow::classify(&t, l).is_err() {
            continue;
        }
        let n = t.n;
        let c = |i: usize| unsafe { *l.c.add(i) };
        let front = |i: usize| unsafe { *l.d.add(i).sub(1) };
        // True states.
        let mut state = Vec::with_capacity(n + 1);
        let mut stack = [0u16; 260];
        let mut s = a.start;
        for i in 0..n {
            state.push(s);
            let e = step(s, c(i));
            let back = stack[front(i) as usize];
            stack[front(i) as usize + 1] = e.cont;
            s = if (RP..=COLC).contains(&c(i)) { back } else { e.next };
        }
        state.push(s);
        let bucket = n.next_power_of_two();
        let e = sums.entry(bucket).or_default();
        e[0] += n;
        e[5] += 1;
        let guess = |p: usize| -> Option<u16> {
            let (b, x) = (c(p - 1), c(p));
            if b == SEMI {
                return Some(s_stmt);
            }
            let keyword = matches!(x, FN | VAR | CLASS | IMPORT | EXPORT) || (IF..=SWITCH).contains(&x) && !matches!(x, ELSE | WHILE | CATCH | FINALLY);
            if b == RC && keyword {
                return Some(s_stmt);
            }
            if b == RC && matches!(x, IDP | STATIC | PRIV) || b == RC && x == ID && c(p + 1) == IDP {
                return Some(s_member);
            }
            if b == COMMA && matches!(x, IDC | SN | KWC) && c(p + 1) == COLON {
                return Some(s_prop);
            }
            None
        };
        // Cuts.
        let parts = (n + part / 2) / part;
        let mut cuts = vec![0usize];
        for k in 1..parts {
            let aim = k * n / parts;
            let lo = aim.saturating_sub(window).max(cuts.last().unwrap() + 64);
            let hi = (aim + window).min(n - 1);
            let best = (lo..hi).filter(|&p| guess(p).is_some()).min_by_key(|&p| (front(p), p.abs_diff(aim)));
            if let Some(p) = best {
                cuts.push(p);
            }
        }
        cuts.push(n);
        for w in cuts.windows(2) {
            e[1] += 1;
            let (p, end) = (w[0], w[1]);
            if p == 0 {
                continue;
            }
            let g = guess(p).unwrap();
            if g != state[p] {
                e[2] += 1;
                e[4] += end - p;
                *wrong.entry(format!("{} instead of {}", a.path[g as usize], a.path[state[p] as usize])).or_default() += 1;
                continue;
            }
            let d = front(p);
            let q = (p..end).find(|&i| unsafe { *l.d.add(i) } < d).unwrap_or(end);
            e[3] += end - q;
        }
    }
    println!("{:>9} {:>6} {:>10} {:>7} {:>7} {:>7} {:>7}", "tokens <=", "files", "tokens", "parts", "wrong", "rest%", "again%");
    let mut all = [0usize; 6];
    for (b, e) in &sums {
        println!("{b:>9} {:>6} {:>10} {:>7} {:>7} {:>7.1} {:>7.1}", e[5], e[0], e[1], e[2], 100.0 * e[3] as f64 / e[0] as f64, 100.0 * e[4] as f64 / e[0] as f64);
        for i in 0..6 {
            all[i] += e[i];
        }
    }
    println!("all {all:?}: rest {:.2}%, parsed again {:.2}%", 100.0 * all[3] as f64 / all[0] as f64, 100.0 * all[4] as f64 / all[0] as f64);
    let mut w: Vec<_> = wrong.into_iter().collect();
    w.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (t, n) in w.iter().take(16) {
        println!("{n:>6} {t}");
    }
}
