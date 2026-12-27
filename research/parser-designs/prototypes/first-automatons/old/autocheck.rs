//! Classes and raw roles of `auto` against those the tree of recursive descent implies.
use lab::auto::{Auto, machine};
use lab::input::{collect, load};
use lab::kinds as k;
use lab::parsers::{Parser, Rd};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes as c;
use lab::vpa::cut::classes;
use lab::vpa::r#gen::SPECIAL;
use oxc_lexer::Tokens;
use std::collections::BTreeMap;

fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let m = machine();
    let mut auto = Auto::default();
    let name = |x: u8| c::CLASSES.iter().find(|y| y.1 == x).map_or("?", |y| y.0);
    let (mut files, mut n_all, mut stopped, mut errors, mut bad_class, mut other) = (0, 0usize, 0, 0, 0u64, 0u64);
    let mut kinds = BTreeMap::<(u8, u8), u64>::new();
    let mut marks = BTreeMap::<u8, u64>::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut r = Out::with_len(t.n);
        let mut o = Out::with_len(t.n);
        if t.n == 0 || t.kinds[0] == k::Hashbang || !Rd.parse(&t, &mut r) {
            continue;
        }
        files += 1;
        n_all += t.n;
        if let Err(e) = auto.roles(&t, &mut o) {
            stopped += 1;
            if stopped <= show {
                println!("{path}: {e:?}");
            }
            continue;
        }
        let role: Vec<u8> = r.role.iter().map(|&x| NORM[x as usize]).collect();
        let want = classes(&t, &role);
        let near = |i: usize| (i.saturating_sub(6)..(i + 5).min(t.n)).map(|j| if j == i { format!("»{}«", t.text(j)) } else { t.text(j).chars().take(12).collect() }).collect::<Vec<_>>().join(" ");
        for i in 0..t.n {
            // SAFETY: the lanes cover all tokens.
            let (got, raw) = unsafe { (*auto.classes().add(i), *auto.raw().add(i)) };
            // The automaton does not tell these apart.
            let loose = want[i] == c::OF && got == c::OF || want[i] == c::ID && got == c::OF;
            if got != want[i] && !loose {
                bad_class += 1;
                if bad_class <= show as u64 {
                    println!("{path} token {i}: class {} should be {}: {}", name(got), name(want[i]), near(i));
                }
            }
            if raw >= SPECIAL {
                *marks.entry(raw).or_default() += 1;
            }
            if raw == ERROR {
                errors += 1;
                if errors <= show {
                    println!("{path} token {i}: no step, rd {}: {}", NAMES[role[i] as usize], near(i));
                }
                break;
            }
            let g = if raw >= SPECIAL { m.a.special[(raw - SPECIAL) as usize].0 } else { raw };
            if NORM[g as usize] != role[i] {
                other += 1;
                *kinds.entry((role[i], NORM[g as usize])).or_default() += 1;
            }
        }
    }
    println!("{files} files, {n_all} tokens; {stopped} not started, {errors} stop; {bad_class} classes and {other} roles differ");
    let mut v: Vec<_> = kinds.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    for ((r, g), n) in v.into_iter().take(14) {
        println!("   {n:>7} rd {} automaton {}", NAMES[r as usize], NAMES[g as usize]);
    }
    let mut v: Vec<_> = marks.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("marked per 1000 tokens: {:.1}", v.iter().map(|x| x.1).sum::<u64>() as f64 * 1000.0 / n_all as f64);
    for (raw, n) in v.into_iter().take(24) {
        if raw != ERROR {
            let (r, why) = m.a.special[(raw - SPECIAL) as usize];
            print!("   {}{}{} {:.2}", NAMES[r as usize], if why & 1 != 0 { "~" } else { "" }, if why & 2 != 0 { "!" } else { "" }, n as f64 * 1000.0 / n_all as f64);
        }
    }
    println!();
}
