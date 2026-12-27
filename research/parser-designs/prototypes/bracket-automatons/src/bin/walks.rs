//! What the steps at the cuts are spent on: per frame, the state it starts from, the token that fixed the state, and the
//! tokens walked over. `walks <min steps> <paths>`
use lab::input::{collect, load};
use lab::pda::auto::{EACH, Pda, ROW, STEP};
use lab::pda::classes::{CLASS_OF, CLASSES};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::BTreeMap;

fn main() {
    let mut args = std::env::args().skip(1);
    let min: usize = args.next().unwrap().parse().unwrap();
    let mut p = Pda::default();
    let a = &p.m.a;
    let name = |c: usize| CLASSES.iter().find(|x| x.1 as usize == c).map_or("?", |x| x.0);
    let list = |s: usize| {
        let r = &p.m.resets.tables[p.m.resets.of[s] as usize];
        let mut v: Vec<String> = (0..184).filter(|&c| r.to[c] != u16::MAX).map(|c| name(CLASS_OF[c] as usize).to_string()).collect();
        v.dedup();
        v.join(" ")
    };
    println!("fixing at the start of a statement: {}", list(a.start as usize));
    let mut tokens = Tokens::new();
    let mut by: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut shown = 0;
    let mut cuts = 0;
    for path in collect(args) {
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
        let cols = p.columns(&t);
        let ast = p.ast(&t, out.role.as_ptr());
        let depth = |i: usize| unsafe { *ast.depth.add(i).sub(1) as usize };
        let mut slots = [0u16; 300];
        slots[0] = a.start;
        let mut before = vec![0u16; t.n + 1];
        for i in 0..t.n {
            let d = depth(i);
            before[i] = slots[d];
            let e = &a.steps[slots[d] as usize][CLASS_OF[cols[i] as usize] as usize];
            (slots[d], slots[d + 1]) = if e.opens { (e.cont, e.next) } else { (e.next, 0) };
        }
        let mut at = EACH;
        while at < t.n {
            cuts += 1;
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
            for d in low..=deep {
                let to = if d < deep { openers[d] } else { at };
                let r = &p.m.resets.tables[p.m.resets.of[before[from] as usize] as usize];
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
                let mine: Vec<usize> = (start..to).filter(|&q| depth(q) == d).collect();
                let kind = if d == low { "cut " } else { "open" };
                let how = format!("{kind} frame {:<14} {}", if d == 0 { "top".into() } else if d == low { "-".into() } else { lab::roles::NAMES[out.role[openers[d - 1]] as usize].to_string() }, if found { name(CLASS_OF[cols[j] as usize] as usize) } else { "nothing" });
                let e = by.entry(how.clone()).or_default();
                e.0 += 1;
                e.1 += mine.len();
                if mine.len() >= min && shown < 24 {
                    shown += 1;
                    let words: Vec<String> = mine.iter().take(24).map(|&q| t.text(q).chars().take(8).collect()).collect();
                    println!("{how}: {} steps from [{}]: {}", mine.len(), a.path[before[start] as usize].chars().take(60).collect::<String>(), words.join(" "));
                }
                from = to + 1;
            }
            at += EACH;
        }
    }
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1.1));
    for (k, (n, s)) in v.iter().take(30) {
        println!("{:>8.2} steps per cut in {:>5.2} frames per cut: {k}", *s as f64 / cuts as f64, *n as f64 / cuts as f64);
    }
    let _ = ROW;
}
