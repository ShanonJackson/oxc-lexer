//! Checks tape parsers against the syntax tree of oxc_parser. See src/oracle.rs for what is compared.
//!
//! `oracle files <file or directory>...`       real code: trees, acceptance, and which roles occurred
//! `oracle t262 <package>`                     test262-parser-tests (pass, pass-explicit, fail, early)
//! `oracle snippet <code>...`                  the tape of short programs, oxc's next to each parser's
//! `oracle list <file.jsonl>...`               judges the programs of a list, one {"module":bool,"src":"..."} a line
//! `oracle mutate <count> <file or directory>...`  random small programs cut from real files, then damaged
//! `oracle nodes <file or directory>...`       rebuilds the AST's nodes from each parser's tape alone, see reader.rs
//! `oracle selftest <file>...`                 damages correct tapes and checks that every damage is seen
//!
//! Environment: ONLY=rd,v3 (parsers), SHOW=<n> (examples per kind of difference), GOAL=script|module|cjs,
//! ROLES=1 (`files`: how often each role occurred), ALL=1 (`t262`: every program of `fail` and `early`).
//!
//! For `mutate`: SEED, FILES (files drawn, 400), MAX (tokens cut from a file, 40), SHRINK (examples made small per kind of
//! difference, 300), SLASH=1 (mostly put `/` and regular expressions in odd places, to test the lexer), VALID=1 (do not show
//! programs with errors, early ones included, to parsers that do not validate; they count as "both refuse"), EARLY=1 (also
//! list where a parser finds an early error), EARLY=2 (and where it leaves one out), OUT=<file> (the examples as JSON lines
//! for judge.mjs), DUMP=<file> (every mutant with its verdict as JSON lines, for cross.mjs).
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;

use lab::input::{collect, load};
use lab::kinds as k;
use lab::oracle::{Links, Answer, Goal, IN_ASYNC, IN_FUNCTION, IN_GENERATOR, Lexed, Stmt, compare, derive, is_early, judge, with_ast};
use lab::parsers::{Parser, all};
use lab::reader::{Reader, nodes_of, type_name};
use lab::roles::{HAS_LINK, NAMES, NORM};
use lab::tape::{Out, Tape};

fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

fn goal(path: &str, module: bool) -> Goal {
    match std::env::var("GOAL").as_deref() {
        Ok("script") => Goal::Script,
        Ok("module") => Goal::Module,
        Ok("cjs") => Goal::CommonJs,
        _ if path.ends_with(".cjs") => Goal::CommonJs,
        _ if module || path.ends_with(".mjs") => Goal::Module,
        _ => Goal::Script,
    }
}

fn around(t: &Tape, i: usize) -> String {
    (i.saturating_sub(5)..(i + 6).min(t.n))
        .map(|j| {
            let s: String = t.text(j).chars().take(12).collect();
            if j == i { format!("»{s}«") } else { s }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("files") => files(&args[1..]),
        Some("t262") => t262(&args[1]),
        Some("snippet") => snippet(&args[1..]),
        Some("list") => list(&args[1..]),
        Some("mutate") => mutate(args[1].parse().expect("a count"), &args[2..]),
        Some("nodes") => nodes(&args[1..]),
        Some("selftest") => selftest(&args[1..]),
        _ => eprintln!("usage: oracle files|t262|snippet|list|mutate|nodes|selftest ..., see the head of src/bin/oracle.rs"),
    }
}

/// Runs parser `p`. Links are cleared first so that one it forgets cannot be right by accident.
fn run(p: &mut dyn Parser, x: &Lexed, out: &mut Out) -> bool {
    let n = x.tokens.token_count();
    out.role.clear();
    out.role.resize(n + 64, 0);
    out.link.clear();
    out.link.resize(n + 64, 0x7777_7777);
    p.reserve(n);
    p.parse(&x.tape(), out)
}

// --- files ---

fn files(paths: &[String]) {
    let show = env("SHOW", 3);
    let mut parsers = all();
    let mut out = Out::with_len(0);
    let mut roles = [0usize; 256];
    let (mut files, mut total) = (0, 0);
    let mut count: Vec<BTreeMap<String, usize>> = vec![BTreeMap::new(); parsers.len()];
    let mut clean = 0;
    for path in collect(paths.iter().cloned()) {
        let mut input = load(&path);
        if std::str::from_utf8(&input.bytes[..input.len]).is_err() {
            println!("{path}: not UTF-8, skipped");
            continue;
        }
        // Which grammar a file is meant for is a guess. If it does not fit, the others are tried.
        let mut g = goal(&path, input.module);
        input.module = g.is_module();
        let mut x = Lexed::from(input);
        let mut truth = derive(&x.input, &x.tape(), g, true);
        if !truth.accepted() && std::env::var("GOAL").is_err() {
            for other in [Goal::Module, Goal::CommonJs, Goal::Script] {
                let mut input = load(&path);
                input.module = other.is_module();
                let y = Lexed::from(input);
                let better = derive(&y.input, &y.tape(), other, true);
                if better.accepted() {
                    (g, x, truth) = (other, y, better);
                    break;
                }
            }
        }
        let t = x.tape();
        files += 1;
        total += t.n;
        if let Some(e) = truth.errors.iter().chain(&truth.semantic).next() {
            println!("{path}: oxc ({g:?}) {}: {}", if truth.fatal { "refuses" } else { "recovers" }, e.message);
        } else {
            clean += 1;
        }
        for &r in &truth.role {
            roles[r as usize] += 1;
        }
        for (at, p) in parsers.iter_mut().enumerate() {
            let ok = run(&mut **p, &x, &mut out);
            let a = judge(&x, &truth, g, &**p, ok, &out);
            *count[at].entry(title(&a)).or_default() += 1;
            if !a.is_fine() {
                println!("{path}: {} {a:?}", p.name());
                if truth.has_tree() && ok {
                    for d in compare(&truth, &t, &**p, &out).iter().take(show) {
                        let line = x.input.bytes[..t.spans[d.token].start as usize].iter().filter(|&&c| c == b'\n').count() + 1;
                        let (g, w) = (d.got, d.want);
                        println!("    line {line} token {}: {} {} instead of {} {}   {}", d.token, NAMES[g.0 as usize], g.1 as i32, NAMES[w.0 as usize], w.1 as i32, around(&t, d.token));
                    }
                }
            }
        }
    }
    println!("{files} files, {total} tokens, {clean} without any error from oxc");
    for (p, c) in parsers.iter().zip(&count) {
        println!("{:<8} {}", p.name(), c.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", "));
    }
    if std::env::var("ROLES").is_ok() {
        let mut v: Vec<usize> = (1..256).filter(|&r| NAMES[r] != "?" && NORM[r] as usize == r).collect();
        v.sort_by_key(|&r| roles[r]);
        println!("{}", v.iter().map(|&r| format!("{} {}", NAMES[r], roles[r])).collect::<Vec<_>>().join(", "));
    }
}

fn json(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                o.push('\\');
                o.push(c);
            }
            c if (c as u32) < 32 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn title(a: &Answer) -> String {
    match a {
        Answer::Same => "same",
        Answer::BothRefuse => "both refuse",
        Answer::Early(_) => "same, early error left out",
        Answer::Unseen(_) => "early error left out, no tree to compare",
        Answer::RefusesEarly(_) => "refuses an early error",
        Answer::WrongTree(_) => "WRONG TREE",
        Answer::AcceptsBad(_) => "ACCEPTS A SYNTAX ERROR",
        Answer::RefusesGood => "REFUSES VALID CODE",
        Answer::Foreign => "refuses what is not ES2025",
        Answer::Lexer(_) => "lexer",
        Answer::Hole(_) => "HOLE IN THE ORACLE",
    }
    .to_string()
}

// --- test262-parser-tests ---

fn t262(dir: &str) {
    let show = env("SHOW", 1000);
    let every = env("ALL", 0) != 0;
    let mut parsers = all();
    let mut out = Out::with_len(0);
    for part in ["pass", "pass-explicit", "fail", "early"] {
        let mut count: Vec<BTreeMap<String, usize>> = vec![BTreeMap::new(); parsers.len()];
        let mut oxc: BTreeMap<&str, usize> = BTreeMap::new();
        let mut lines = Vec::new();
        for path in collect(std::iter::once(format!("{dir}/{part}"))) {
            let mut input = load(&path);
            let g = if path.ends_with(".module.js") { Goal::Module } else { Goal::Script };
            input.module = g.is_module();
            if std::str::from_utf8(&input.bytes[..input.len]).is_err() {
                println!("{path}: not UTF-8, skipped");
                continue;
            }
            let text = String::from_utf8_lossy(&input.bytes[..input.len]).trim().replace('\n', "\\n");
            let x = Lexed::from(input);
            let truth = derive(&x.input, &x.tape(), g, true);
            let verdict = if truth.accepted() {
                "accepts"
            } else if truth.errors.iter().chain(&truth.semantic).all(|e| is_early(e, &x.tape())) {
                "early errors only"
            } else {
                "syntax error"
            };
            *oxc.entry(verdict).or_default() += 1;
            let name = path.rsplit('/').next().unwrap();
            let why = truth.errors.iter().chain(&truth.semantic).next().map_or("", |e| &e.message);
            if part.starts_with("pass") && verdict != "accepts" || part == "fail" && verdict != "syntax error" || part == "early" && verdict == "accepts" {
                lines.push(format!("  oxc {verdict} {part}/{name} {why}: {text}"));
            }
            for (at, p) in parsers.iter_mut().enumerate() {
                let ok = run(&mut **p, &x, &mut out) && x.tokens.diagnostics().is_empty();
                let a = judge(&x, &truth, g, &**p, ok, &out);
                let head = if ok { "accepts" } else { "refuses" };
                *count[at].entry(format!("{head} ({})", title(&a))).or_default() += 1;
                let bad = !a.is_fine();
                if bad || part.starts_with("pass") && !ok || part == "fail" && ok || every && !part.starts_with("pass") {
                    lines.push(format!("  {} {head} {part}/{name} [{a:?}]: {text}", p.name()));
                }
            }
        }
        println!("{part}: oxc {oxc:?}");
        for (p, c) in parsers.iter().zip(&count) {
            println!("  {:<8} {c:?}", p.name());
        }
        for l in lines.iter().take(show) {
            println!("{}", l.chars().take(220).collect::<String>());
        }
    }
}

// --- from the tape back to the tree ---

/// Compares the nodes read from the tapes with those of oxc's AST.
fn nodes(paths: &[String]) {
    let show = env("SHOW", 5);
    let mut parsers = all();
    let (mut files, mut total, mut skipped) = (0, 0, 0);
    let mut good = vec![0; parsers.len()];
    let mut lacking = std::collections::BTreeSet::new();
    let mut types = vec![0usize; 256];
    for path in collect(paths.iter().cloned()) {
        let mut input = load(&path);
        if std::str::from_utf8(&input.bytes[..input.len]).is_err() {
            skipped += 1;
            continue;
        }
        let mut g = goal(&path, input.module);
        input.module = g.is_module();
        let mut x = Lexed::from(input);
        let clean = |x: &Lexed, g: Goal| with_ast(&x.input, g, |ret| !ret.fatal_error && ret.diagnostics.errors().next().is_none());
        if !clean(&x, g) {
            // As in `files`: a wrong guess, perhaps.
            for other in [Goal::Module, Goal::CommonJs, Goal::Script] {
                let mut input = load(&path);
                input.module = other.is_module();
                let y = Lexed::from(input);
                if clean(&y, other) {
                    (g, x) = (other, y);
                    break;
                }
            }
        }
        let t = x.tape();
        let Some(want) = with_ast(&x.input, g, |ret| (!ret.fatal_error).then(|| nodes_of(&ret.program, &t))) else {
            skipped += 1;
            continue;
        };
        files += 1;
        total += want.len();
        for n in &want {
            types[n.2 as usize] += 1;
        }
        for (p, good) in parsers.iter_mut().zip(&mut good) {
            let mut out = Out::with_len(t.n);
            if !run(&mut **p, &x, &mut out) {
                println!("{path}: {} refuses", p.name());
                continue;
            }
            let links = Links::new(&**p, &t, &out);
            // `rdl` alone leaves out links that nothing else on its tape gives.
            let whole = std::cell::Cell::new(true);
            let link = |i: usize| {
                links.of(i, NORM[out.role[i] as usize]).unwrap_or_else(|| {
                    whole.set(false);
                    0
                })
            };
            let (got, stuck) = Reader::new(&t, &out.role, &link).read();
            if !whole.get() {
                lacking.insert(p.name());
                continue;
            }
            if stuck.is_none() && got == want {
                *good += 1;
                continue;
            }
            println!("{path}: {} {}", p.name(), stuck.map_or(String::new(), |i| format!("stuck at token {i}: {}", around(&t, i))));
            let missing = want.iter().filter(|n| got.binary_search(n).is_err()).map(|n| ("not found", n));
            let extra = got.iter().filter(|n| want.binary_search(n).is_err()).map(|n| ("not in the AST", n));
            for (what, n) in missing.take(show).chain(extra.take(show)) {
                println!("    {what}: {} {}..{}   {}", type_name(n.2), n.0, n.1.0, around(&t, n.0 as usize));
            }
        }
    }
    println!("{files} files, {total} nodes, {skipped} files without an AST skipped");
    for (p, c) in parsers.iter().zip(&good) {
        let note = if lacking.contains(p.name()) { ", others cannot be read: a lean tape without lanes" } else { "" };
        println!("{:<8} the same nodes in {c} files{note}", p.name());
    }
    let mut v: Vec<_> = (0..256u16).filter(|&i| types[i as usize] > 0).map(|i| i as u8).collect();
    v.sort_by_key(|&i| std::cmp::Reverse(types[i as usize]));
    println!("{} types: {}", v.len(), v.iter().map(|&i| format!("{} {}", type_name(i), types[i as usize])).collect::<Vec<_>>().join(", "));
}

// --- lists of programs ---

/// The string behind `"key":` in a line of JSON.
fn string(line: &str, key: &str) -> Option<String> {
    let mut rest = line[line.find(&format!("\"{key}\":\""))? + key.len() + 4..].chars();
    let (mut s, mut high) = (String::new(), 0);
    loop {
        match rest.next()? {
            '"' => return Some(s),
            '\\' => match rest.next()? {
                'n' => s.push('\n'),
                't' => s.push('\t'),
                'r' => s.push('\r'),
                'b' => s.push('\u{8}'),
                'f' => s.push('\u{c}'),
                'u' => {
                    let hex: String = rest.by_ref().take(4).collect();
                    let c = u32::from_str_radix(&hex, 16).ok()?;
                    match c {
                        0xD800..0xDC00 => high = c,
                        0xDC00..0xE000 => s.push(char::from_u32(0x10000 + ((high - 0xD800) << 10) + (c - 0xDC00))?),
                        _ => s.push(char::from_u32(c)?),
                    }
                }
                c => s.push(c),
            },
            c => s.push(c),
        }
    }
}

/// One line per program with every parser's answer; the exit code tells whether all are right.
fn list(paths: &[String]) {
    let mut parsers = all();
    let mut sum = vec![BTreeMap::<String, usize>::new(); parsers.len()];
    let mut wrong = 0;
    for path in paths {
        for line in std::fs::read_to_string(path).unwrap().lines().filter(|l| !l.trim().is_empty()) {
            let text = string(line, "src").unwrap_or_else(|| panic!("no src in {line}"));
            let g = if line.replace(' ', "").contains("\"module\":true") { Goal::Module } else { Goal::Script };
            let x = Lexed::new(path, &text, g);
            let t = x.tape();
            let truth = derive(&x.input, &t, g, true);
            let mut s = String::new();
            for (p, sum) in parsers.iter_mut().zip(&mut sum) {
                let mut out = Out::with_len(t.n);
                let ok = run(&mut **p, &x, &mut out);
                let a = judge(&x, &truth, g, &**p, ok, &out);
                *sum.entry(title(&a)).or_default() += 1;
                let good = a.is_fine();
                wrong += !good as usize;
                let _ = write!(s, " | {} {}{}", p.name(), if good { "" } else { "WRONG " }, title(&a));
            }
            let says = truth.errors.iter().chain(&truth.semantic).next().map_or("valid".to_string(), |e| e.message.clone());
            println!("{} {}   [{says}]{s}", if g.is_module() { "M" } else { "S" }, text.replace('\n', "\\n"));
        }
    }
    for (p, sum) in parsers.iter().zip(&sum) {
        println!("{:<8} {}", p.name(), sum.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", "));
    }
    std::process::exit((wrong > 0) as i32);
}

// --- snippets ---

fn snippet(code: &[String]) {
    let mut parsers = all();
    for text in code {
        let text = text.replace("\\n", "\n");
        let g = goal("", false);
        let x = Lexed::new("snippet", &text, g);
        let t = x.tape();
        let truth = derive(&x.input, &t, g, true);
        println!("{g:?} `{text}`");
        for e in truth.errors.iter().chain(&truth.semantic) {
            println!("  oxc {}: {} (byte {}, {})", if truth.fatal { "refuses" } else { "recovers" }, e.message, e.offset, if is_early(e, &t) { "early" } else { "syntax" });
        }
        for c in &truth.complaints {
            println!("  complaint: {c}");
        }
        let mut lanes = Vec::new();
        for p in &mut parsers {
            let mut out = Out::with_len(t.n);
            let ok = run(&mut **p, &x, &mut out);
            println!("  {}: {} {:?}", p.name(), if ok { "accepts" } else { "refuses" }, judge(&x, &truth, g, &**p, ok, &out));
            lanes.push((p.name(), ok, out));
        }
        for i in 0..t.n {
            let mut s = format!("  {i:>3} {:<12}", t.text(i).chars().take(12).collect::<String>());
            if truth.role.len() == t.n {
                let _ = write!(s, " oxc {:<12} {:>4}", NAMES[truth.role[i] as usize], truth.link[i] as i32);
            }
            for (name, ok, out) in &lanes {
                if *ok {
                    let r = NORM[out.role[i] as usize];
                    let same = truth.role.len() == t.n && r == truth.role[i] && (!HAS_LINK[r as usize] || out.link[i] == truth.link[i]);
                    let _ = write!(s, " | {name} {:<12} {:>4}{}", NAMES[r as usize], if HAS_LINK[r as usize] { out.link[i] as i32 } else { -1 }, if same { "" } else { " <--" });
                }
            }
            println!("{s}");
        }
    }
}

// --- self-test ---

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// A tape that `rd` got right is damaged in one place; the comparison must point at exactly that place.
fn selftest(paths: &[String]) {
    let mut rng = Rng(env("SEED", 1) as u64 | 1);
    let mut parsers = all();
    let p = &mut parsers[0];
    let mut out = Out::with_len(0);
    let (mut roles, mut links, mut missed, mut empty, mut used) = (0, 0, 0, 0, 0);
    for path in collect(paths.iter().cloned()) {
        let input = load(&path);
        let g = goal(&path, input.module);
        let x = Lexed::from(input);
        let t = x.tape();
        let truth = derive(&x.input, &t, g, false);
        if t.n == 0 {
            empty += 1;
            continue;
        }
        if !run(&mut **p, &x, &mut out) || !truth.has_tree() || !compare(&truth, &t, &**p, &out).is_empty() {
            println!("{path}: skipped");
            continue;
        }
        used += 1;
        for _ in 0..200 {
            let i = rng.below(t.n);
            let (role, link) = (out.role[i], out.link[i]);
            let mut r = rng.below(256) as u8;
            while NAMES[r as usize] == "?" || NORM[r as usize] == NORM[role as usize] {
                r = rng.below(256) as u8;
            }
            out.role[i] = r;
            roles += 1;
            let v = compare(&truth, &t, &**p, &out);
            missed += (v.len() != 1 || v[0].token != i) as usize;
            out.role[i] = role;
            if HAS_LINK[NORM[role as usize] as usize] {
                out.link[i] = link.wrapping_add(1 + rng.below(3) as u32);
                links += 1;
                let v = compare(&truth, &t, &**p, &out);
                missed += (v.len() != 1 || v[0].token != i) as usize;
                out.link[i] = link;
            }
        }
    }
    println!("{used} files ({empty} more without a token): {roles} damaged roles, {links} damaged links, {missed} not reported exactly");
}

// --- mutants ---

#[derive(Clone)]
struct Piece {
    text: String,
    /// "", " " or "\n" in front of the token.
    gap: &'static str,
}

fn join(v: &[Piece]) -> String {
    let mut s = String::new();
    for (i, p) in v.iter().enumerate() {
        if i > 0 {
            s.push_str(p.gap);
        }
        s.push_str(&p.text);
    }
    s
}

/// Makes sure that piece `i` cannot merge with the one in front of it.
fn loosen(v: &mut [Piece], i: usize) {
    if i < v.len() && v[i].gap.is_empty() {
        v[i].gap = " ";
    }
}

struct File {
    x: Lexed,
    goal: Goal,
    statements: Vec<Stmt>,
}

static WORDS: &[&str] = &[
    "{", "}", "(", ")", "[", "]", ".", "...", ";", ",", ":", "?", "?.", "??", "??=", "=>", "<", "<=", ">", ">=", "=", "==", "===", "!", "!=",
    "!==", "+", "++", "+=", "-", "--", "-=", "*", "**", "*=", "**=", "/", "/=", "%", "%=", "&", "&&", "&=", "&&=", "|", "||", "|=", "||=", "^",
    "^=", "~", "<<", "<<=", ">>", ">>=", ">>>", ">>>=", "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete",
    "do", "else", "enum", "export", "extends", "false", "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null", "return",
    "super", "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while", "with", "yield", "let", "static", "async", "await",
    "of", "from", "as", "get", "set", "a", "b", "0", "1n", "\"s\"", "/r/", "`t`", "`t${", "}t${", "}t`", "#p", "target", "meta",
    // the ones that matter most, again
    "{", "}", "(", ")", "[", "]", "...", ";", ",", ":", "?", "=>", "=", "=", "async", "await", "yield", "let", "function", "class", "a", "a",
];

fn pieces(x: &Lexed, s: &Stmt) -> Vec<Piece> {
    let t = x.tape();
    let mut v: Vec<Piece> = Vec::new();
    let wrap = s.ctx & IN_FUNCTION != 0;
    let word = |text: &str, gap: &'static str| Piece { text: text.to_string(), gap };
    if wrap {
        if s.ctx & IN_ASYNC != 0 {
            v.push(word("async", " "));
        }
        v.push(word("function", " "));
        if s.ctx & IN_GENERATOR != 0 {
            v.push(word("*", ""));
        }
        v.extend([word("f", " "), word("(", ""), word(")", ""), word("{", " ")]);
    }
    for i in s.start as usize..s.end as usize {
        let gap = if i == 0 {
            ""
        } else {
            let g = &t.src[t.spans[i - 1].end as usize..t.spans[i].start as usize];
            if g.contains(&b'\n') { "\n" } else if g.is_empty() { "" } else { " " }
        };
        v.push(Piece { text: t.text(i).to_string(), gap });
    }
    if wrap {
        v.push(word("}", "\n"));
    }
    v
}

fn damage(v: &mut Vec<Piece>, rng: &mut Rng, pool: &[File]) {
    let word = |rng: &mut Rng| -> String {
        if rng.below(4) > 0 {
            return WORDS[rng.below(WORDS.len())].to_string();
        }
        let f = &pool[rng.below(pool.len())];
        let t = f.x.tape();
        let s = t.text(rng.below(t.n)).to_string();
        if s.len() > 30 || s.is_empty() { "a".to_string() } else { s }
    };
    let k = 1 + rng.below(3);
    let i = rng.below(v.len());
    static SLASH: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| env("SLASH", 0) > 0);
    if *SLASH && rng.below(4) > 0 {
        // Regular expression or division: put one of them somewhere.
        let i = rng.below(v.len() + 1);
        let gap = ["", " ", "\n"][rng.below(3)];
        let text = [" /r/g", " /r/", " /[/`]/", " / a", " / a / a", " /= a", " /=/", " /a/ /a/a"][rng.below(8)].to_string();
        if rng.below(2) == 0 && i < v.len() {
            v[i] = Piece { text, gap };
        } else {
            v.insert(i, Piece { text, gap });
        }
        if i + 1 < v.len() {
            v[i + 1].gap = [" ", " ", "\n"][rng.below(3)];
        }
        return;
    }
    match rng.below(12) {
        0..=2 => {
            let e = (i + k).min(v.len());
            v.drain(i..e);
            loosen(v, i);
        }
        3..=4 => {
            let e = (i + k).min(v.len());
            let copy: Vec<Piece> = v[i..e].to_vec();
            v.splice(e..e, copy);
            loosen(v, e);
            loosen(v, e + e - i);
        }
        5 => {
            let j = if rng.below(2) == 0 { (i + 1).min(v.len() - 1) } else { rng.below(v.len()) };
            v.swap(i, j);
            for x in [i, i + 1, j, j + 1] {
                loosen(v, x);
            }
        }
        6..=8 => {
            for x in i..(i + k).min(v.len()) {
                v[x].text = word(rng);
                loosen(v, x);
                loosen(v, x + 1);
            }
        }
        9..=10 => {
            for x in 0..k {
                let text = word(rng);
                v.insert(i + x, Piece { text, gap: " " });
            }
            loosen(v, i + k);
        }
        _ => {
            for _ in 0..k {
                let x = rng.below(v.len());
                v[x].gap = if v[x].gap == "\n" { " " } else { "\n" };
            }
        }
    }
}

/// What must stay the same while an example is made smaller.
fn key(a: &Answer) -> String {
    let plain = |m: &str| {
        let mut out = String::new();
        let mut on = true;
        for c in m.chars() {
            if c == '`' || c == '\'' {
                on = !on;
                out.push('_');
            } else if on {
                out.push(c);
            }
        }
        out
    };
    match a {
        Answer::AcceptsBad(m) => format!("accepts: {}", plain(m)),
        Answer::WrongTree(m) => format!("tree: {m}"),
        Answer::RefusesEarly(m) => format!("refuses early: {}", plain(m)),
        Answer::Early(m) => format!("early: {}", plain(m)),
        Answer::Unseen(m) => format!("early, no tree: {}", plain(m)),
        Answer::Lexer(m) => format!("lexer: {}", m.trim_end_matches(|c: char| c.is_ascii_digit())),
        Answer::Hole(m) => format!("hole: {m}").split('`').next_back().unwrap_or("").to_string(),
        x => format!("{x:?}"),
    }
}

struct Judge<'a> {
    p: &'a mut dyn Parser,
    out: Out,
    runs: usize,
    /// Do not ask the parser about programs with errors.
    valid: bool,
}

/// The program a parser is working on, and how many it has finished.
static CURRENT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static DONE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Ends the process with the program at hand when a parser does not return within three seconds.
fn watch(name: &'static str) {
    use std::sync::atomic::Ordering::Relaxed;
    std::thread::spawn(move || {
        let (mut last, mut same) = (0, 0);
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let now = DONE.load(Relaxed);
            same = if now == last { same + 1 } else { 0 };
            last = now;
            if same >= 3 {
                let text = CURRENT.lock().unwrap().clone();
                println!("{name} DOES NOT RETURN after {now} programs, on: {}", text.replace('\n', "\\n"));
                std::process::exit(3);
            }
        }
    });
}

impl Judge<'_> {
    fn ask(&mut self, text: &str, g: Goal) -> Answer {
        self.runs += 1;
        let x = Lexed::new("mutant", text, g);
        let truth = derive(&x.input, &x.tape(), g, true);
        if self.valid && !truth.accepted() {
            return Answer::BothRefuse;
        }
        {
            let mut c = CURRENT.lock().unwrap();
            c.clear();
            c.push_str(text);
        }
        let ok = run(self.p, &x, &mut self.out);
        DONE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        judge(&x, &truth, g, self.p, ok, &self.out)
    }

    /// Removes and simplifies pieces as long as the answer stays of the same kind.
    fn shrink(&mut self, v: &mut Vec<Piece>, g: Goal, want: &str) {
        let mut size = v.len() / 2;
        while size > 0 {
            let mut i = 0;
            let mut any = false;
            while i + size <= v.len() {
                let mut w = v.clone();
                w.drain(i..i + size);
                loosen(&mut w, i);
                if key(&self.ask(&join(&w), g)) == want {
                    *v = w;
                    any = true;
                } else {
                    i += 1;
                }
            }
            if !any || size > 1 {
                size /= 2;
            }
        }
        for i in 0..v.len() {
            let t = &v[i].text;
            let first = t.as_bytes()[0];
            let plain = if first.is_ascii_digit() || matches!(first, b'"' | b'\'') || first == b'/' && t.len() > 2 {
                &["a", "0"][..]
            } else if first.is_ascii_alphabetic() || first == b'_' || first == b'$' {
                &["a", "b"][..]
            } else if first == b'`' && t.len() > 1 && t.ends_with('`') {
                &["a", "``"][..]
            } else {
                &[][..]
            };
            for s in plain {
                if v[i].text == *s {
                    break;
                }
                let old = std::mem::replace(&mut v[i].text, (*s).to_string());
                if key(&self.ask(&join(v), g)) == want {
                    break;
                }
                v[i].text = old;
            }
        }
        for i in 1..v.len() {
            if v[i].gap == "\n" {
                v[i].gap = " ";
                if key(&self.ask(&join(v), g)) != want {
                    v[i].gap = "\n";
                }
            }
        }
    }
}

fn mutate(count: usize, paths: &[String]) {
    let max = env("MAX", 40);
    let show = env("SHOW", 8);
    let mut rng = Rng((env("SEED", 1) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for _ in 0..8 {
        rng.next();
    }
    // The pool: up to FILES files, and for every role the places where it occurs.
    let mut paths = collect(paths.iter().cloned());
    let want = env("FILES", 400);
    for i in 0..paths.len().min(want) {
        let j = i + rng.below(paths.len() - i);
        paths.swap(i, j);
    }
    paths.truncate(want);
    let mut pool: Vec<File> = Vec::new();
    let mut places: Vec<Vec<(u32, u32)>> = vec![Vec::new(); 256];
    for path in paths {
        let mut input = load(&path);
        if std::str::from_utf8(&input.bytes[..input.len]).is_err() || input.len > 2_000_000 {
            continue;
        }
        let g = if path.ends_with(".module.js") { Goal::Module } else { goal(&path, input.module) };
        // The tapes have no goal of their own for CommonJS.
        let g = if g == Goal::CommonJs { Goal::Script } else { g };
        input.module = g.is_module();
        let x = Lexed::from(input);
        let truth = derive(&x.input, &x.tape(), g, false);
        if !truth.has_tree() || truth.statements.is_empty() {
            continue;
        }
        for (i, &r) in truth.role.iter().enumerate() {
            let v = &mut places[r as usize];
            if v.len() < 5000 {
                v.push((pool.len() as u32, i as u32));
            } else if rng.below(8) == 0 {
                let j = rng.below(5000);
                v[j] = (pool.len() as u32, i as u32);
            }
        }
        pool.push(File { x, goal: g, statements: truth.statements });
    }
    places.retain(|v| !v.is_empty());
    println!("{} files, {} roles", pool.len(), places.len());

    let mut out_file = std::env::var("OUT").ok().map(|p| std::fs::File::create(p).unwrap());
    let mut dump = std::env::var("DUMP").ok().map(|p| std::io::BufWriter::new(std::fs::File::create(p).unwrap()));
    watch(all().iter().map(|p| p.name()).collect::<Vec<_>>().join(",").leak());
    for p in &mut all() {
        let name = p.name();
        let mut j = Judge { p: &mut **p, out: Out::with_len(0), runs: 0, valid: env("VALID", 0) > 0 };
        let mut r = Rng(rng.0);
        let mut sum: BTreeMap<String, usize> = BTreeMap::new();
        // Kind of difference -> smallest example -> how often.
        let mut found: BTreeMap<String, BTreeMap<String, (usize, Goal, String)>> = BTreeMap::new();
        let mut made = 0;
        while made < count {
            let v = &places[r.below(places.len())];
            let (f, i) = v[r.below(v.len())];
            let file = &pool[f as usize];
            // The statements around token `i`, inner ones last; any that is small enough.
            let around: Vec<&Stmt> = file.statements.iter().rev().skip_while(|s| s.start > i).take(400).filter(|s| s.end > i && ((s.end - s.start) as usize) <= max).collect();
            if around.is_empty() {
                continue;
            }
            let mut v = pieces(&file.x, around[r.below(around.len())]);
            damage(&mut v, &mut r, &pool);
            if r.below(3) == 0 && !v.is_empty() {
                damage(&mut v, &mut r, &pool);
            }
            if v.is_empty() {
                continue;
            }
            made += 1;
            let g = if r.below(8) == 0 { [Goal::Script, Goal::Module][r.below(2)] } else { file.goal };
            let text = join(&v);
            let a = j.ask(&text, g);
            *sum.entry(title(&a)).or_default() += 1;
            if let Some(f) = &mut dump {
                writeln!(f, "{{\"verdict\":{},\"module\":{},\"src\":{}}}", json(&title(&a)), g.is_module(), json(&text)).unwrap();
            }
            let early = env("EARLY", 0);
            let shown = match a {
                Answer::Early(_) => early >= 2,
                Answer::Unseen(_) | Answer::RefusesEarly(_) => early >= 1,
                _ => !a.is_fine(),
            };
            if !shown {
                continue;
            }
            let want = key(&a);
            let known = found.entry(want.clone()).or_default();
            if known.values().map(|x| x.0).sum::<usize>() < env("SHRINK", 300) {
                j.shrink(&mut v, g, &want);
                let text = join(&v);
                let shape: String = v.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ");
                known.entry(shape).or_insert((0, g, text)).0 += 1;
            }
        }
        println!("{name}: {count} mutants, {} runs with shrinking", j.runs);
        for (t, c) in &sum {
            println!("  {c:>7} {t}");
        }
        for (what, v) in &found {
            let mut e: Vec<_> = v.values().collect();
            e.sort_by_key(|x| (x.2.len(), std::cmp::Reverse(x.0)));
            println!("  {what}   ({} examples, {} different)", e.iter().map(|x| x.0).sum::<usize>(), e.len());
            for (c, g, text) in e.iter().take(show) {
                println!("      {c:>4}x {} {}", if g.is_module() { "module" } else { "script" }, text.replace('\n', "\\n"));
            }
            if let Some(f) = &mut out_file {
                for (c, g, text) in e {
                    writeln!(f, "{{\"parser\":{name:?},\"what\":{},\"count\":{c},\"module\":{},\"src\":{}}}", json(what), g.is_module(), json(text)).unwrap();
                }
            }
        }
    }
    let _ = k::Eof;
}
