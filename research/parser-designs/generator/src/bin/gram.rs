//! `gram <languages> <seconds> [seed]`: programs from the grammar through v5, rdt and oxc_parser.
//! Languages: comma separated out of js, jsx, ts, tsx, dts, with `m` or `s` behind them for module or script.
//! SIZE=<tokens> (30), SHOW=<n> (60), SMALL=<tries> (how long to shrink, 1500), PER=<n> examples per kind (3), OUT=<file>,
//! SKIP=<text>,.. (kinds not to list), MUT=<percent> (of the programs that get damaged), TIGHT=1 (`>>`, `>=`, `<<` where types
//! end), DUMP=1 (print the programs), DUMP=2 (only those that rdt takes, which leaves out nearly all of what is known), NOOXC=1
use generator::check::{Check, LAST_WORDS, Lang, watch};
use generator::grammar::{Gen, Piece};
use generator::rng::Rng;
use generator::shrink::{render, shrink};
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Mutex;

/// What was found, and the counters: programs, tokens, accepted by rdt, by v5 alone, by rdt and oxc.
static FOUND: Mutex<BTreeMap<String, (usize, Vec<(String, String, String)>)>> = Mutex::new(BTreeMap::new());
static COUNT: Mutex<[usize; 5]> = Mutex::new([0; 5]);

fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|c| c.parse().ok()).unwrap_or(default)
}

const POOL: &[&str] = &[
    "a", "b", "x", "get", "set", "of", "async", "await", "yield", "let", "static", "from", "as", "using", "accessor", "constructor", "1", "1n", "'s'", "/r/g", "`t`", "`h${", "}m${", "}t`", "#p", "{", "}",
    "(", ")", "[", "]", ".", "...", ";", ",", ":", "?", "?.", "??", "=>", "<", ">", "=", "==", "!", "+", "++", "-", "--", "*", "**", "/", "&", "&&", "|", "||", "~", "<<", ">>", "break", "case", "catch", "class",
    "const", "continue", "debugger", "default", "delete", "do", "else", "export", "extends", "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null", "return", "super", "switch", "this",
    "throw", "try", "typeof", "var", "void", "while", "with", "enum", "target", "meta", "@",
];
const TYPES: &[&str] = &[
    "type", "interface", "namespace", "module", "declare", "abstract", "readonly", "keyof", "infer", "is", "asserts", "satisfies", "unique", "override", "public", "private", "implements", "global", "any", "out",
    "<", "<", ">", ">", ":", ":", "?", "=>", "extends", "extends", "|", "&", "as", "T", "-", "require",
];

fn damage(p: &[Piece], r: &mut Rng, ts: bool) -> Vec<Piece> {
    let mut q = p.to_vec();
    for _ in 0..1 + r.below(3) {
        if q.is_empty() {
            break;
        }
        let i = r.below(q.len());
        let word = |r: &mut Rng| if ts && r.chance(45) { *r.pick(TYPES) } else { *r.pick(POOL) };
        match r.below(9) {
            0 | 1 => {
                q.remove(i);
            }
            2 => {
                let w = word(r);
                q.insert(i, Piece::new(" ", w));
            }
            3 => {
                let j = r.below(q.len());
                let x = q[j].clone();
                q.insert(i, x);
            }
            4 => {
                let j = r.below(q.len());
                q.swap(i, j);
            }
            5 => {
                if i + 1 < q.len() {
                    q.swap(i, i + 1);
                }
            }
            6 => {
                let w = word(r);
                q[i].text = w.into();
            }
            7 => q[i].gap = if q[i].gap.contains('\n') { " ".into() } else { "\n".into() },
            _ => {
                let e = (i + 1 + r.below(6)).min(q.len());
                let run: Vec<_> = q.drain(i..e).collect();
                if r.chance(60) {
                    let at = r.below(q.len() + 1);
                    q.splice(at..at, run);
                }
            }
        }
    }
    // Words must not run together where they did not before.
    for i in 1..q.len() {
        let (a, b) = (q[i - 1].text.chars().last(), q[i].text.chars().next());
        let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || "_$\\#/+-*<>=!&|?.".contains(c));
        if q[i].gap.is_empty() && part(a) && part(b) {
            q[i].gap = " ".into();
        }
    }
    q
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let langs: Vec<Lang> = a[1].split(',').map(|s| Lang::from(s).expect("a language")).collect();
    let seconds: f64 = a[2].parse().unwrap();
    let mut seed: u64 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(1) << 32;
    let (size, show, small, per, mutants) = (env("SIZE", 30), env("SHOW", 60), env("SMALL", 1500), env("PER", 3), env("MUT", 0));
    let tight = env("TIGHT", 0) != 0;
    let skip: Vec<String> = std::env::var("SKIP").map(|s| s.split(',').map(String::from).collect()).unwrap_or_default();
    let dump = env("DUMP", 0);
    watch(env("WATCH", 8) as u64);
    *LAST_WORDS.lock().unwrap() = Some(Box::new(move || report(show)));
    let mut checks: Vec<Check> = langs.iter().map(|&l| Check::new(l)).collect();
    for c in &mut checks {
        c.oxc = env("NOOXC", 0) == 0;
    }
    let start = std::time::Instant::now();
    let mut programs = 0usize;
    'all: loop {
        for c in checks.iter_mut() {
            if programs % 64 == 0 && start.elapsed().as_secs_f64() > seconds {
                break 'all;
            }
            seed += 1;
            let mut g = Gen::new(seed, c.text.lang);
            g.tight = tight;
            let size = 1 + g.r.below(size * 2);
            g.program(size as i32);
            let mut p = std::mem::take(&mut g.out);
            if g.r.chance(mutants) {
                p = damage(&p, &mut g.r, c.text.lang.ts);
            }
            let text = render(&p);
            if dump == 1 {
                println!("--- {} {seed}\n{text}", c.text.lang.name());
            }
            programs += 1;
            let list = c.all(text.as_bytes());
            if dump == 2 && c.last.0 {
                println!("--- {} {seed}\n{text}", c.text.lang.name());
            }
            for (x, y) in COUNT.lock().unwrap().iter_mut().zip([1, c.text.n, c.last.0 as usize, c.last.1 as usize, (c.last.0 && c.last.2) as usize]) {
                *x += y;
            }
            for f in list {
                if skip.iter().any(|s| f.key.contains(s.as_str())) {
                    continue;
                }
                let name = format!("{} [{}]", f.key, c.text.lang.name());
                let more = {
                    let mut found = FOUND.lock().unwrap();
                    let e = found.entry(name.clone()).or_default();
                    e.0 += 1;
                    e.1.len() < per
                };
                if more {
                    // Smaller, as long as something of the same kind is wrong
                    let key = f.key.clone();
                    let q = shrink(&p, small, &mut |s| c.all(s.as_bytes()).iter().any(|g| g.key == key));
                    let s = render(&q);
                    let detail = c.all(s.as_bytes()).into_iter().find(|g| g.key == key).map_or(f.detail, |g| g.detail);
                    let mut found = FOUND.lock().unwrap();
                    let list = &mut found.get_mut(&name).unwrap().1;
                    if !list.iter().any(|x| x.0 == s) {
                        list.push((s, detail, format!("seed {seed}")));
                    }
                }
            }
        }
    }
    report(show);
}
fn report(show: usize) {
    let [programs, tokens, valid, alone, both] = *COUNT.lock().unwrap();
    let found = FOUND.lock().unwrap();
    println!("{programs} programs, {tokens} tokens; rdt accepts {valid}, v5 alone {alone}, rdt and oxc {both}");
    let mut v: Vec<_> = found.iter().collect();
    v.sort_by_key(|x| (rank(x.0), std::cmp::Reverse(x.1.0)));
    let mut out = std::env::var("OUT").ok().map(|f| std::fs::OpenOptions::new().create(true).append(true).open(f).unwrap());
    for (key, (count, list)) in v.iter().take(show) {
        println!("{count:>6} {key}");
        for (s, d, seed) in list {
            println!("         {:?}   [{seed}] {}", s, d.chars().take(200).collect::<String>());
            if let Some(f) = &mut out {
                writeln!(f, "{key}\t{s:?}\t{d}").unwrap();
            }
        }
    }
    if v.len() > show {
        println!("... and {} kinds more", v.len() - show);
    }
}
fn rank(key: &str) -> usize {
    const ORDER: &[&str] = &["v5 tree", "v5 accepts", "v6 tree", "v6 accepts", "v6 lanes", "v6 streams", "v6 fallback", "v5m", "streams", "fallback", "oxc tree", "rdt refuses", "lexer", "oxc refuses"];
    ORDER.iter().position(|o| key.starts_with(o)).unwrap_or(99)
}
