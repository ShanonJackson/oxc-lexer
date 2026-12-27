//! Can a file be cut anywhere and every part started in exactly the state sequential reading has there?
//! Classes come from the tree of recursive descent, so that only the automaton and the cutting are tested.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::parsers::{Parser, Rd, V3};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::cut::*;
use lab::vpa::r#gen::{GRAMMAR, SPECIAL, automaton};
use oxc_lexer::Tokens;

fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let a = automaton(GRAMMAR);
    println!("{} states", a.steps.len());
    let resets = Resets::new(&a);
    let mut v3 = V3::default();
    let (mut files, mut n_all, mut errors, mut other) = (0, 0usize, 0, 0u64);
    let mut kinds = std::collections::BTreeMap::<(u8, u8), u64>::new();
    let (mut cost, mut wrong) = (Cost::default(), 0);
    let mut visits = std::collections::HashMap::<(u16, u8), u64>::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut r = Out::with_len(t.n);
        let mut o = Out::with_len(t.n);
        if t.n == 0 || t.kinds[0] == k::Hashbang || !Rd.parse(&t, &mut r) || !v3.parse(&t, &mut o) {
            continue;
        }
        let class = classes(&t, &r.role.iter().map(|&x| NORM[x as usize]).collect::<Vec<_>>());
        let depth = v3.lanes().unwrap().0;
        let x = Text { a: &a, resets: &resets, class: &class, depth };
        let mut before = vec![0u16; t.n + 1];
        let mut stack = [0u16; 256];
        // Stacks at the places to cut.
        let cuts: Vec<usize> = (1..8).map(|j| (j * t.n / 8).max(1)).collect();
        let mut at_cut = Vec::new();
        let mut s = a.start;
        let mut failed = false;
        for i in 0..t.n {
            if cuts.contains(&i) {
                at_cut.push((i, s, stack[..x.front(i) as usize].to_vec()));
            }
            before[i] = s;
            let e = a.steps[s as usize][class[i] as usize];
            *visits.entry((s, class[i])).or_default() += 1;
            let role = if (SPECIAL..ERROR).contains(&e.role) { a.special[(e.role - SPECIAL) as usize].0 } else { e.role };
            if role == ERROR {
                failed = true;
                errors += 1;
                if errors <= show {
                    let near: Vec<_> = (i.saturating_sub(8)..(i + 6).min(t.n)).map(|j| if j == i { format!("»{}«", t.text(j)) } else { t.text(j).chars().take(12).collect() }).collect();
                    println!("{path} token {i}: rd {}: {}", NAMES[NORM[r.role[i] as usize] as usize], near.join(" "));
                }
                break;
            }
            if NORM[role as usize] != NORM[r.role[i] as usize] {
                other += 1;
                *kinds.entry((NORM[r.role[i] as usize], NORM[role as usize])).or_default() += 1;
            }
            let (f, b) = (x.front(i), x.behind(i));
            s = if b > f {
                stack[f as usize] = e.cont;
                e.next
            } else if b < f {
                stack[b as usize]
            } else {
                e.next
            };
        }
        files += 1;
        n_all += t.n;
        if failed {
            continue;
        }
        for (p, state, stack) in at_cut {
            let got = x.resolve(p, &mut cost);
            if got != (state, stack) {
                wrong += 1;
            }
        }
    }
    println!("{files} files, {n_all} tokens; automaton stops in {errors} files; {other} roles differ");
    let mut v: Vec<_> = kinds.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    for ((r, g), n) in v.into_iter().take(12) {
        println!("   {n:>7} rd {} automaton {}", NAMES[r as usize], NAMES[g as usize]);
    }
    let q = cost.cuts.max(1) as f64;
    println!("{} cuts, {wrong} wrong; per cut: depth {:.1}, {:.0} tokens looked at backwards, {:.1} steps, {:.0} skipped", cost.cuts, cost.depth as f64 / q, cost.back as f64 / q, cost.steps as f64 / q, cost.skipped as f64 / q);
    let mut v: Vec<_> = visits.values().copied().collect();
    v.sort_by_key(|&x| std::cmp::Reverse(x));
    let total: u64 = v.iter().sum();
    let mut acc = 0;
    let mut marks = [0.9, 0.99, 0.999].iter().peekable();
    for (i, x) in v.iter().enumerate() {
        acc += x;
        while marks.peek().is_some_and(|&&m| acc as f64 >= m * total as f64) {
            print!("{} entries make {}% of the steps; ", i + 1, 100.0 * marks.next().unwrap());
        }
    }
    println!("{} used at all", v.len());
}
