//! `grow <cases> <seconds> <seed>`: looks for inputs whose time grows faster than their size. A program is pumped: for a random token `w` in it
//! and a random stretch `v w x` around it, `u v^k w x^k y` is given to recursive descent and to the automaton with its fallback, for growing k.
//! `exp`: four more levels take at least 2.2 times as long, twice in a row. `quad`: four times the levels take more than ten times as long, `cube`:
//! more than 40 times.
//! One line for each kind of `v` and `x`, those that need the fewest levels first. ONLY=rdt|all, MOST=<levels> (640) for the second kind.
use generator::check::{Check, Lang, note, watch};
use std::collections::BTreeMap;
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&a[1]).unwrap();
    let (seconds, mut seed): (u64, u64) = (a[2].parse().unwrap(), a[3].parse::<u64>().unwrap() * 0x9E37_79B9_7F4A_7C15 | 1);
    let only = std::env::var("ONLY").unwrap_or_default();
    let most: usize = std::env::var("MOST").ok().and_then(|v| v.parse().ok()).unwrap_or(640);
    let start = Instant::now();
    watch(20);
    let mut random = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 20) as usize % n
    };
    let mut checks: BTreeMap<String, Check> = BTreeMap::new();
    // By parser and kinds of `v` and `x`: levels at which 100 microseconds are over, and what to say.
    let mut found: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut families = 0u64;
    let lines: Vec<&str> = text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    while start.elapsed().as_secs() < seconds {
        let line = lines[random(lines.len())];
        let mut p = line.splitn(3, ' ');
        let (lang, _, text) = (p.next().unwrap(), p.next().unwrap(), p.next().unwrap().replace("\\n", "\n"));
        let c = checks.entry(lang.into()).or_insert_with(|| Check::new(Lang::from(lang).expect("a language")));
        if !c.text.lex(text.as_bytes()) || !(2..=40).contains(&c.text.n) {
            continue;
        }
        let spans: Vec<(usize, usize)> = (0..c.text.n).map(|i| (c.text.tokens.spans()[i].start as usize, c.text.tokens.spans()[i].end as usize)).collect();
        let kinds: Vec<String> = (0..c.text.n).map(|i| c.text.kind(i)).collect();
        let n = spans.len();
        for _ in 0..8 {
            let w = random(n);
            let (s, e) = (w - random(w.min(13) + 1), w + 1 + random((n - w - 1).min(13) + 1));
            if e - s < 2 {
                continue;
            }
            families += 1;
            let at = |i: usize| spans.get(i).map_or(text.len(), |s| s.0);
            let (u, v, m, x, y) = (&text[..at(s)], &text[at(s)..at(w)], &text[at(w)..at(w + 1)], &text[at(w + 1)..at(e)], &text[at(e)..]);
            for who in 0..2 {
                if !only.is_empty() && only != ["rdt", "all"][who] {
                    continue;
                }
                // Nanoseconds, the best of some; None if the lexer refuses.
                let mut time = |k: usize, runs: usize| -> Option<f64> {
                    let t = format!("{u}{}{m}{}{y}", v.repeat(k), x.repeat(k));
                    if !c.text.lex(t.as_bytes()) {
                        return None;
                    }
                    note(t.as_bytes(), if who == 0 { 0 } else { 6 });
                    let mut best = f64::MAX;
                    for run in 0..runs {
                        let t = Instant::now();
                        let _ = if who == 0 { c.rdt() } else { c.fall_back6() };
                        best = best.min(t.elapsed().as_nanos() as f64);
                        if best > 1e7 && run > 0 {
                            break;
                        }
                    }
                    Some(best)
                };
                let mut say = |sort: &str, k: usize, times: &[(usize, f64)]| {
                    let key = format!("{sort} {} {} | {}", ["rdt", "all"][who], kinds[s..w].join(" "), kinds[w + 1..e].join(" "));
                    let list: Vec<String> = times.iter().map(|(k, t)| format!("{k}: {:.0}", t / 1000.0)).collect();
                    let line = format!("{sort} {} {lang} {u}«{v}»{m}«{x}»{y}   microseconds by levels: {}", ["rdt", "all"][who], list.join(", ")).replace('\n', "\\n");
                    let old = found.entry(key).or_insert((usize::MAX, String::new()));
                    if k < old.0 {
                        *old = (k, line);
                    }
                };
                let mut times: Vec<(usize, f64)> = Vec::new();
                let mut slow = false;
                for k in [8, 12, 16, 20, 24, 28] {
                    let Some(t) = time(k, 3) else { continue };
                    times.push((k, t));
                    let l = times.len();
                    if l >= 3 && t > 5e4 && times[l - 1].1 > 2.2 * times[l - 2].1 && times[l - 2].1 > 2.2 * times[l - 3].1 && time(k, 3).is_some_and(|t| t > 5e4) {
                        say("exp ", k, &times);
                        slow = true;
                        break;
                    }
                }
                if slow || times.last().is_some_and(|t| t.1 > 1e6) {
                    continue;
                }
                let mut k = 40;
                let mut last: Option<f64> = None;
                while k <= most {
                    let Some(t) = time(k, 3) else { break };
                    if t > 5e4 && last.is_some_and(|l| t > 10.0 * l) {
                        // Once more, both.
                        let (t, l) = (time(k, 9).unwrap(), time(k / 4, 9).unwrap());
                        if t > 10.0 * l {
                            say(if t > 40.0 * l { "cube" } else { "quad" }, k, &[(k / 4, l), (k, t)]);
                            break;
                        }
                    }
                    last = Some(t);
                    k *= 4;
                }
            }
        }
    }
    let mut v: Vec<_> = found.into_iter().collect();
    v.sort_by(|a, b| a.1.0.cmp(&b.1.0).then(a.1.1.len().cmp(&b.1.1.len())));
    println!("{families} families, {} kinds are slow", v.len());
    for (_, (_, line)) in v {
        println!("{line}");
    }
}
