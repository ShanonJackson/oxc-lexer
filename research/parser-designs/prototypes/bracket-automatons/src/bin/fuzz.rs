//! Mutates files token by token and compares acceptance and tape with recursive descent.
//! `fuzz <parser> <iterations> <file or directory>...`; SEED=<n>, SHOW=<n> examples per kind of disagreement.
use lab::input::{Input, collect, load};
use lab::kinds as k;
use lab::lean::{Nodes, Tree};
use lab::parsers::all;
use lab::roles::{HAS_LINK, LEAN_LINK, NAMES, NORM};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::BTreeMap;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % n as u64) as usize
    }
}
const WORDS: &[&str] = &[
    "(", ")", "[", "]", "{", "}", ";", ",", ":", "?", "=", "=>", ".", "?.", "...", "+", "-", "*", "**", "/", "!", "~", "++", "--", "&&", "||", "??", "<",
    "==", "+=", "&", "|", "^", "<<", "in", "of", "instanceof", "typeof", "void", "delete", "new", "function", "class", "extends", "super", "this", "null",
    "if", "else", "for", "while", "do", "return", "throw", "break", "continue", "switch", "case", "default", "try", "catch", "finally", "with", "debugger",
    "var", "let", "const", "import", "export", "async", "await", "yield", "static", "get", "set", "from", "as", "a", "b", "0", "'s'", "`t`", "#p", "\n",
    "async function f() {}", "x => y", "(a, b) => {}", "{ a, b: c }", "[a, , b]", "`${a}`", "async x => await y", "function* g() { yield 1 }", "({ get x() {} })",
    "class { static #x = 1; get y() {} }", "do a; while (b)", "for (const x of y) ;", "for (a in b) ;", "label:", "a = b", "{ a = 1 }", "import(a)", "import.meta", "new.target",
];

/// A sign or keyword as itself, other tokens by their sort.
fn oxc_kind(t: &lab::tape::Tape, i: usize) -> String {
    match t.kinds[i] {
        k::Ident | k::IdentEscaped => "name".into(),
        k::String | k::StringCooked | k::Number | k::Decimal | k::Float | k::Hex => "literal".into(),
        _ => t.text(i).chars().take(12).collect(),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap();
    let count: usize = args.next().unwrap().parse().unwrap();
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(2);
    let strip = std::env::var("STRIP").is_ok();
    let mut rng = Rng(std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1) * 0x9E37_79B9_7F4A_7C15 | 1);
    let mut files: Vec<(String, Input)> = Vec::new();
    for path in collect(args) {
        let input = load(&path);
        if input.len < 30_000 {
            files.push((path, input));
        }
    }
    let mut parsers = all();
    let me = parsers.iter().position(|p| p.name() == name).expect("no such parser");
    let mut tokens = Tokens::new();
    let mut again = Tokens::new();
    let mut tally: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut shown: BTreeMap<(&'static str, String), usize> = BTreeMap::new();
    for _ in 0..count {
        let (path, input) = &files[rng.below(files.len())];
        lex(input, &mut tokens);
        let n = tokens.token_count();
        if n < 5 {
            continue;
        }
        // Pieces: the space in front of a token, and the token.
        let mut pieces: Vec<(Vec<u8>, Vec<u8>)> = Vec::with_capacity(n);
        let mut at = 0;
        for s in &tokens.spans()[..n] {
            pieces.push((input.bytes[at..s.start as usize].to_vec(), input.bytes[s.start as usize..s.end as usize].to_vec()));
            at = s.end as usize;
        }
        if strip {
            // Code without semicolons, as far as line breaks allow it.
            let mut i = 0;
            while i + 1 < pieces.len() {
                if pieces[i].1 == b";" && pieces[i + 1].0.contains(&b'\n') && rng.below(8) != 0 {
                    pieces.remove(i);
                } else {
                    i += 1;
                }
            }
            if pieces.last().is_some_and(|p| p.1 == b";") {
                pieces.pop();
            }
        }
        let times = if strip { rng.below(2) } else { 1 + rng.below(3) };
        let mut where_ = 0;
        for _ in 0..times {
            let i = rng.below(pieces.len());
            where_ = i;
            match rng.below(8) {
                0 | 1 => {
                    pieces.remove(i);
                }
                2 => {
                    let p = pieces[i].clone();
                    pieces.insert(i, p);
                }
                3 => {
                    let j = rng.below(pieces.len());
                    pieces.swap(i, j);
                }
                4 => pieces[i].0 = if rng.below(2) == 0 { b"\n".to_vec() } else { b" ".to_vec() },
                5 => pieces[i].1 = WORDS[rng.below(WORDS.len())].into(),
                _ => pieces.insert(i, (b" ".to_vec(), WORDS[rng.below(WORDS.len())].into())),
            }
            if pieces.len() < 4 {
                break;
            }
        }
        let mut bytes: Vec<u8> = Vec::new();
        for (a, b) in &pieces {
            bytes.extend_from_slice(a);
            // Keep words apart.
            if a.is_empty() && bytes.last().is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') && b.first().is_some_and(|c| c.is_ascii_alphanumeric()) {
                bytes.push(b' ');
            }
            bytes.extend_from_slice(b);
        }
        let len = bytes.len();
        bytes.resize(len + oxc_lexer::PAD, 0);
        let m = Input { name: String::new(), bytes, len, module: input.module };
        lex(&m, &mut again);
        let pad = pad_kinds(&again);
        let t = tape(&m, &again, &pad);
        if t.kinds[..t.n].contains(&k::Invalid) {
            *tally.entry("not lexed").or_default() += 1;
            continue;
        }
        let mut a = Out::with_len(t.n);
        let mut b = Out::with_len(t.n);
        let ok = parsers[0].parse(&t, &mut a);
        let yes = parsers[me].parse(&t, &mut b);
        let mut at = 0;
        let mut detail = String::new();
        let kind = match (ok, yes) {
            (false, false) => "both refuse",
            (true, false) => "refuses what rd accepts",
            (false, true) => {
                at = lab::rd::parse(&t, &mut a).err().unwrap_or(0);
                detail = format!("rd stops at {:?}", if at < t.n { t.text(at).chars().take(12).collect::<String>() } else { "end".into() });
                "ACCEPTS WHAT RD REFUSES"
            }
            (true, true) => {
                for r in &mut b.role {
                    *r = NORM[*r as usize];
                }
                let tree = parsers[me].lanes().map(|(depth, level)| Tree { t: &t, role: &b.role, link: &b.link, depth, level });
                let link = |i: usize, r: u8| -> usize {
                    match (parsers[me].full_link(&t, &b, i), &tree) {
                        (Some(l), _) => l,
                        (_, _) if !parsers[me].lean() || LEAN_LINK[r as usize] => b.link[i] as usize,
                        (_, Some(x)) => x.full_link(i),
                        _ => a.link[i] as usize,
                    }
                };
                let bad = (0..t.n).find(|&i| {
                    let r = NORM[a.role[i] as usize];
                    r != b.role[i] || (HAS_LINK[r as usize] && a.link[i] as usize != link(i, r))
                });
                match bad {
                    None => "same",
                    Some(i) => {
                        at = i;
                        detail = format!("rd {} me {}", NAMES[NORM[a.role[i] as usize] as usize], NAMES[b.role[i] as usize]);
                        "DIFFERENT TAPE"
                    }
                }
            }
        };
        *tally.entry(kind).or_default() += 1;
        if kind != "same" && kind != "both refuse" {
            if kind == "refuses what rd accepts" {
                detail = parsers[me].why();
                at = parsers[me].stopped();
                if detail == "depth" {
                    // Nobody says where, so show the place of the change.
                    at = where_.min(t.n - 1);
                }
                if detail == "no such step" && at > 0 && at < t.n {
                    detail = format!("no such step: {} -> {}", oxc_kind(&t, at - 1), oxc_kind(&t, at));
                }
            }
            let e = shown.entry((kind, detail.clone())).or_default();
            *e += 1;
            if *e <= show {
                let from = at.saturating_sub(9);
                let text: Vec<String> = (from..(at + 9).min(t.n)).map(|j| if j == at { format!(">>{}<<", t.text(j).chars().take(14).collect::<String>()) } else { t.text(j).chars().take(14).collect() }).collect();
                println!("{kind}: {detail}: {}   [{} {where_}]", text.join(" "), path.rsplit('/').next().unwrap());
            }
        }
    }
    println!("{tally:?}");
    let mut list: Vec<_> = shown.into_iter().collect();
    list.sort_by_key(|x| std::cmp::Reverse(x.1));
    for ((kind, detail), n) in list.iter().take(40) {
        println!("{n:>7} {kind}: {detail}");
    }
}
