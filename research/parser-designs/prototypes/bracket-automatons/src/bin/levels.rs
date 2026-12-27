//! Prototype: table steps that remain per cut with events that fix the state: a token alone, or a token behind the end of an
//! operand; behind the last such event one looks again among what is still possible, and so on.
//! `levels <weak 0|1> <max levels> <operand ends: none|brace|closers|all> <paths>`; with weak 0 missing semicolons are left out
//! of account, and wrong results are counted.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::pda::auto::{EACH, Pda, STEP};
use lab::pda::classes::*;
use lab::pda::r#gen::{ASI, Automaton, LOOSE, SPECIAL};
use lab::roles::ERROR;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::HashMap;

const NONE: u16 = u16::MAX;
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
struct Events {
    alone: u128,
    behind: u128,
}
struct Context {
    to: [u16; COLS],
    events: Events,
}
fn closer_of(open: u8) -> u8 {
    match open {
        LP | LPA => RP,
        LB => RB,
        LC => RC,
        TH => TT,
        _ => COLC,
    }
}

fn context(a: &Automaton, s: u16, flags: [bool; 2], without: Events, ends: u128, weak: bool) -> Context {
    let mut seen = vec![[false; 2]; a.steps.len()];
    let mut todo = Vec::new();
    for f in 0..2 {
        if flags[f] {
            todo.push((s, f));
            seen[s as usize][f] = true;
        }
    }
    let mut to = [[NONE; COLS]; 2];
    let put = |v: &mut u16, next: u16| *v = if *v == NONE || *v == next { next } else { 0 };
    while let Some((q, f)) = todo.pop() {
        for (x, e) in a.steps[q as usize].iter().enumerate() {
            if e.role == ERROR || closes(x as u8) || without.alone >> x & 1 != 0 || f == 1 && without.behind >> x & 1 != 0 {
                continue;
            }
            if !weak && e.role >= SPECIAL && a.special[(e.role - SPECIAL) as usize].1 & (ASI | LOOSE) != 0 {
                continue;
            }
            let (next, last) = if e.opens { (e.cont, closer_of(x as u8)) } else { (e.next, x as u8) };
            put(&mut to[0][x], if e.opens { 0 } else { next });
            if f == 1 {
                put(&mut to[1][x], if e.opens { 0 } else { next });
            }
            let g = (ends >> last & 1) as usize;
            if !std::mem::replace(&mut seen[next as usize][g], true) {
                todo.push((next, g));
            }
        }
    }
    let mut c = Context { to: [0; COLS], events: Events::default() };
    for x in 0..COLS {
        if to[0][x] != 0 && to[0][x] != NONE {
            c.to[x] = to[0][x];
            c.events.alone |= 1 << x;
        } else if to[1][x] != 0 && to[1][x] != NONE {
            c.to[x] = to[1][x];
            c.events.behind |= 1 << x;
        }
    }
    c
}

fn main() {
    let mut args = std::env::args().skip(1);
    let weak = args.next().unwrap() == "1";
    let max: usize = args.next().unwrap().parse().unwrap();
    let kind = args.next().unwrap();
    let set = |v: &[u8]| v.iter().fold(0u128, |m, &x| m | 1 << x);
    let ends = match kind.as_str() {
        "none" => 0,
        "brace" => set(&[RC]),
        "closers" => set(&[RC, RP, RB]),
        _ => set(&[RC, RP, RB, TT, ID, STR, NUM, LIT, THIS, REGEX, TPL, PRIV]),
    };
    let mut p = Pda::default();
    let a = &p.m.a;
    let mut tokens = Tokens::new();
    let mut tables: HashMap<(u16, [bool; 2], Events), Context> = HashMap::new();
    let (mut cuts, mut steps, mut blocks, mut wrong, mut frames, mut looks, mut bad_cuts) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let mut hist = [0u64; 16];
    let mut worst: Vec<(usize, String)> = Vec::new();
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
        let mut cols = p.columns(&t);
        for i in 1..cols.len() {
            if matches!(cols[i - 1], k::Dot | k::OptionalChain) && cols[i] >= 128 {
                cols[i] = k::Ident;
            }
        }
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
            let mut bad = false;
            for d in low..=deep {
                let to = if d < deep { openers[d] } else { at };
                // In front of the first token anything may stand.
                let (mut s, mut start, mut without, mut flags) = (before[from], from, Events::default(), [true; 2]);
                for _ in 0..max {
                    let c = tables.entry((s, flags, without)).or_insert_with(|| context(a, s, flags, without, ends, weak));
                    looks += 1;
                    let mut j = to;
                    let mut found = false;
                    while j > start {
                        j -= 1;
                        let x = CLASS_OF[cols[j] as usize];
                        if depth(j) == d && depth(j + 1) == d {
                            let b = j > 0 && ends >> CLASS_OF[cols[j - 1] as usize] & 1 != 0;
                            if c.events.alone >> x & 1 != 0 || b && c.events.behind >> x & 1 != 0 {
                                found = true;
                                break;
                            }
                        }
                    }
                    blocks += (to - if found { j } else { start }) as u64 / 32 + 1;
                    without.alone |= c.events.alone;
                    without.behind |= c.events.behind;
                    if !found {
                        // Nothing here fixes the state, which leaves fewer states that can occur.
                        if c.events == Events::default() || to - start < 6 {
                            break;
                        }
                        continue;
                    }
                    let x = CLASS_OF[cols[j] as usize];
                    s = c.to[x as usize];
                    flags = [ends >> x & 1 == 0, ends >> x & 1 != 0];
                    start = j + 1;
                    if s != before[start] {
                        wrong += 1;
                        bad = true;
                        s = before[start];
                    }
                    if to - start < 6 {
                        break;
                    }
                }
                mine += (start..to).filter(|&q| depth(q) == d).count();
                let len = (start..to).filter(|&q| depth(q) == d).count();
                if len > 300 {
                    let names = |m: u128| (0..COLS).filter(|&x| m >> x & 1 != 0).map(|x| CLASSES.iter().find(|c| c.1 as usize == x).unwrap().0).collect::<Vec<_>>().join(" ");
                    let c = context(a, s, flags, without, ends, weak);
                    let kinds = |x: u8| { let mut v: Vec<u16> = (0..a.steps.len()).filter(|&q| a.steps[q][x as usize].role != ERROR).map(|q| if a.steps[q][x as usize].opens { a.steps[q][x as usize].cont } else { a.steps[q][x as usize].next }).collect(); v.sort(); v.dedup(); v.len() };
                    println!("{len} steps from [{}] in {}; without alone [{}] behind [{}]; left alone [{}] behind [{}] {}", a.path[s as usize], if d > 0 { lab::roles::NAMES[out.role[openers[d - 1]] as usize] } else { "top" }, names(without.alone), names(without.behind), names(c.events.alone), names(c.events.behind), kinds(COMMA));
                    let mine: Vec<usize> = (start..to).filter(|&q| depth(q) == d).collect();
                    println!("    {}", mine.iter().take(70).map(|&q| t.text(q).chars().take(8).collect::<String>()).collect::<Vec<_>>().join(" "));
                }
                from = to + 1;
                frames += 1;
            }
            bad_cuts += bad as u64;
            steps += mine as u64;
            hist[(usize::BITS - mine.leading_zeros()) as usize] += 1;
            worst.push((mine, format!("{path} token {at} line {}", t.src[..t.spans[at].start as usize].iter().filter(|&&c| c == b'\n').count() + 1)));
            cuts += 1;
            at += EACH;
        }
    }
    let per = |x: u64| x as f64 / cuts as f64;
    println!("weak {weak} levels {max} ends {kind}: {cuts} cuts; per cut {:.1} frames, {:.1} looks, {:.1} blocks, {:.1} steps; {wrong} wrong in {bad_cuts} cuts; {} contexts", per(frames), per(looks), per(blocks), per(steps), tables.len());
    println!("   steps: below 1, 2, 4 ..: {hist:?}");
    worst.sort_by(|a, b| b.0.cmp(&a.0));
    for (n, w) in worst.iter().take(3) {
        println!("   {n:>6} {w}");
    }
}
