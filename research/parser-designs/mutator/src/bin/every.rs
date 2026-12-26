//! `every <parsers> <length> <contexts file> <words file> [seconds]`: every sequence of up to `length` words of an alphabet in every
//! context, the parsers against recursive descent. A context has `§` where the words go; a line of the words file is an alphabet.
//! MODE=js|jsx|ts|tsx|dts, PART=<i>/<k> (contexts), BREAKS=1: also with a line break in one of the gaps, MODULE=0|1|2 (both),
//! LINE=<n> only this alphabet, SHOW=<n>, MOST=<n>: no lengths with more sequences than that. Refusals of what recursive descent accepts are findings for the parsers in STRICT only.
use std::collections::HashMap;
use std::time::Instant;
use mutator::*;

fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|c| c.parse().ok()).unwrap_or(default)
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut all = parsers();
    let mut ps: Vec<Box<dyn automaton::parsers::Parser>> = Vec::new();
    for name in a[1].split(',') {
        let i = all.iter().position(|p| p.name() == name).expect("unknown parser");
        ps.push(all.swap_remove(i));
    }
    for p in &mut ps {
        p.reserve(SIZE);
    }
    let strict: Vec<bool> = {
        let s = std::env::var("STRICT").unwrap_or("threaded,descent-simd,descent-simd-ts,threaded-ts,threaded-nightly".into());
        ps.iter().map(|p| s.split(',').any(|x| x == p.name())).collect()
    };
    let length: usize = a[2].parse().unwrap();
    let contexts: Vec<(String, String)> = std::fs::read_to_string(&a[3])
        .unwrap()
        .lines()
        .filter(|l| l.contains('§') && !l.starts_with("//#"))
        .map(|l| l.replace("\\n", "\n").split_once('§').map(|(a, b)| (a.to_string(), b.to_string())).unwrap())
        .collect();
    let words: Vec<Vec<String>> = std::fs::read_to_string(&a[4])
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with("//#"))
        .map(|l| l.split(' ').filter(|w| !w.is_empty()).map(|w| w.replace("\\n", "\n").replace("\\_", " ")).collect())
        .collect();
    let secs = a.get(5).map_or(1e9, |s| s.parse().unwrap());
    let (part, parts) = std::env::var("PART").ok().and_then(|p| p.split_once('/').map(|(i, k)| (i.parse().unwrap(), k.parse().unwrap()))).unwrap_or((0usize, 1usize));
    let breaks = env("BREAKS", 0) != 0;
    let modules: &[bool] = [&[false][..], &[true][..], &[false, true][..]][env("MODULE", 1)];
    let show = env("SHOW", 30);
    let line = env("LINE", 0);
    let most = env("MOST", usize::MAX);
    let mut h = Harness::default();
    let mut texts = Texts::default();
    let simple: Vec<u32> = ["a", "1", ";"].iter().map(|t| texts.add(t)).collect();
    let mut found: HashMap<(usize, usize, String), (usize, String)> = HashMap::new();
    let (mut tried, mut lexed, mut good) = (0u64, 0u64, 0u64);
    let mut took = vec![0u64; ps.len()];
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
    let start = Instant::now();
    watchdog();
    let mut text = Vec::new();
    'all: for len in 0..=length {
        for (w, alphabet) in words.iter().enumerate() {
            if line != 0 && line != w + 1 {
                continue;
            }
            for (c, (left, right)) in contexts.iter().enumerate() {
                if c % parts != part {
                    continue;
                }
                let count = alphabet.len().pow(len as u32);
                if count > most {
                    continue;
                }
                for x in 0..count {
                    for gap in 0..if breaks { len + 2 } else { 1 } {
                        if tried % 4096 == 0 && start.elapsed().as_secs_f64() > secs {
                            println!("out of time at length {len}, alphabet {}, context {}", w + 1, c + 1);
                            break 'all;
                        }
                        text.clear();
                        text.extend_from_slice(left.as_bytes());
                        let mut y = x;
                        for g in 0..=len {
                            // With gap 0 there is no line break.
                            text.push(if gap == g + 1 { b'\n' } else { b' ' });
                            if g < len {
                                text.extend_from_slice(alphabet[y % alphabet.len()].as_bytes());
                                y /= alphabet.len();
                            }
                        }
                        text.extend_from_slice(right.as_bytes());
                        for &module in modules {
                            tried += 1;
                            if !h.lex(&text, module) {
                                continue;
                            }
                            lexed += 1;
                            let (mut known, mut valid) = (None, false);
                            for (i, p) in ps.iter_mut().enumerate() {
                                let v = h.run_on_garbage(p.as_mut(), rng.next());
                                took[i] += v as u64;
                                if !v && !strict[i] {
                                    continue;
                                }
                                let rd = *known.get_or_insert_with(|| h.rd().is_ok());
                                valid = rd;
                                let kind = match (v, rd) {
                                    (true, false) => 0,
                                    (false, true) => 2,
                                    (true, true) if h.difference(p.as_ref()).is_some() => 1,
                                    _ => continue,
                                };
                                let s = String::from_utf8_lossy(&text).into_owned();
                                let key = if found.len() < 2000 {
                                    let q = split(&mut h, &s, module, &mut texts).unwrap();
                                    let mut bytes = Vec::new();
                                    let mut bad = |q: &Prog| {
                                        render(q, &texts, &mut bytes);
                                        if !h.lex(&bytes, module) {
                                            return false;
                                        }
                                        let v = h.run_on_garbage(p.as_mut(), 0x5DEE_CE66_D1CE_4E5B);
                                        let rd = h.rd().is_ok();
                                        match kind {
                                            0 => v && !rd,
                                            1 => v && rd && h.difference(p.as_ref()).is_some(),
                                            _ => !v && rd,
                                        }
                                    };
                                    let m = minimise(&q, &simple, &mut bad);
                                    let t = crate::show(&m, &texts);
                                    h.lex(&text, module);
                                    t
                                } else {
                                    "more".into()
                                };
                                let e = found.entry((i, kind, key)).or_insert((0, s));
                                e.0 += 1;
                                // The outputs of this program have been written over.
                                h.lex(&text, module);
                                known = None;
                            }
                            good += valid as u64;
                        }
                    }
                }
            }
        }
        println!("length {len}: {tried} programs, {lexed} without lexer errors, {good} looked at and valid, {:.0} s", start.elapsed().as_secs_f64());
    }
    for (i, p) in ps.iter().enumerate() {
        let n = |k| found.iter().filter(|((x, y, _), _)| *x == i && *y == k).map(|(_, v)| v.0).sum::<usize>();
        println!("{}: accepts {}; {} that recursive descent refuses, {} other trees, {} refused", p.name(), took[i], n(0), n(1), n(2));
        for k in 0..3 {
            let mut v: Vec<_> = found.iter().filter(|((x, y, _), _)| *x == i && *y == k).collect();
            v.sort_by_key(|((_, _, t), n)| (t.len(), std::cmp::Reverse(n.0)));
            for ((_, _, t), (n, first)) in v.into_iter().take(show) {
                println!("  {} {n:>6}  {t}      first: {}", ["RD REFUSES", "OTHER TREE", "REFUSED"][k], first.replace('\n', "\\n"));
            }
        }
    }
}
