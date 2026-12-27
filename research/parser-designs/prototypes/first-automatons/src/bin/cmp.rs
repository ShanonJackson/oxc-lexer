//! Compares every parser in `parsers::all()` with recursive descent, token by token.
//! `cmp <file or directory>...`; SHOW=<n> prints the first differences, ONLY=rd,v2 picks parsers.
use lab::input::{collect, load};
use lab::parsers::all;
use lab::lean::{Nodes, Tree};
use lab::roles::{HAS_LINK, LEAN_LINK, NAMES, NORM};
use lab::tape::{Out, Tape, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn around(t: &Tape, i: usize) -> String {
    (i.saturating_sub(5)..(i + 6).min(t.n))
        .map(|j| {
            let s: String = t.text(j).chars().take(12).collect();
            if j == i { format!("»{s}«") } else { s }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `BATCH=<tokens>`: files in groups of about that many tokens on one tape against recursive descent file by file.
fn batches(limit: usize) {
    let mut parsers = all();
    let mut group: Vec<(String, lab::input::Input, Tokens)> = Vec::new();
    let (mut size, mut files, mut groups, mut bad, mut refused) = (0, 0, 0, 0, 0);
    let mut check = |group: &mut Vec<(String, lab::input::Input, Tokens)>| {
        let mut all = lab::tape::Batch::default();
        all.clear(group[0].1.module);
        let first: Vec<usize> = group.iter().map(|(_, i, t)| all.push(i, t)).collect();
        let t = all.tape();
        let mut b = Out::with_len(t.n);
        groups += 1;
        for p in parsers.iter_mut().filter(|p| p.batch()) {
            if !p.parse(&t, &mut b) {
                refused += 1;
                println!("{} refuses the group of {}: {}", p.name(), group[0].0, p.why());
                continue;
            }
            for ((path, input, tokens), from) in group.iter().zip(&first) {
                let pad = pad_kinds(tokens);
                let t1 = tape(input, tokens, &pad);
                let mut a = Out::with_len(t1.n);
                assert!(lab::rd::parse(&t1, &mut a).is_ok());
                let wrong = (0..t1.n).find(|&i| {
                    let r = NORM[a.role[i] as usize];
                    r != NORM[b.role[from + i] as usize]
                        || HAS_LINK[r as usize] && p.full_link(&t, &b, from + i).is_some_and(|l| l != from + a.link[i] as usize)
                });
                if let Some(i) = wrong {
                    bad += 1;
                    println!("{} differs in {path} token {i}: {}", p.name(), around(&t1, i));
                }
            }
        }
        group.clear();
    };
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let n = tokens.token_count();
        let pad = pad_kinds(&tokens);
        let mut o = Out::with_len(n);
        if lab::rd::parse(&tape(&input, &tokens, &pad), &mut o).is_err() {
            continue;
        }
        if !group.is_empty() && (size + n > limit || group[0].1.module != input.module) {
            check(&mut group);
            size = 0;
        }
        files += 1;
        size += n + 1;
        group.push((path, input, tokens));
    }
    if !group.is_empty() {
        check(&mut group);
    }
    println!("{files} files in {groups} groups: {bad} files differ, {refused} groups refused");
}

fn main() {
    if let Some(limit) = std::env::var("BATCH").ok().and_then(|s| s.parse().ok()) {
        return batches(limit);
    }
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut parsers = all();
    assert_eq!(parsers[0].name(), "rd");
    let names: Vec<_> = parsers.iter().map(|p| p.name()).collect();
    let (mut files, mut total, mut rd_refused) = (0, 0, 0);
    let mut same = vec![0; names.len()];
    let mut differ = vec![0; names.len()];
    let mut refused = vec![0; names.len()];
    let mut extra = vec![0; names.len()];
    let mut fell = vec![0; names.len()];
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        files += 1;
        total += t.n;
        let mut a = Out::with_len(t.n);
        let mut b = Out::with_len(t.n);
        let ok = parsers[0].parse(&t, &mut a);
        rd_refused += !ok as usize;
        for r in &mut a.role {
            *r = NORM[*r as usize];
        }
        for (at, p) in parsers.iter_mut().enumerate().skip(1) {
            let accepted = p.parse(&t, &mut b);
            fell[at] += p.fell_back() as usize;
            match (ok, accepted) {
                (false, false) => continue,
                (false, true) => {
                    extra[at] += 1;
                    if show > 0 {
                        println!("{} accepts what rd refuses: {path}", names[at]);
                    }
                    continue;
                }
                (true, false) => {
                    refused[at] += 1;
                    if show > 0 {
                        println!("{} refuses {path} {}", names[at], p.why());
                    }
                    continue;
                }
                _ => {}
            }
            let mut bad = 0;
            // The link of token `i` as this parser's tape gives it: stored, derived by the tape itself or, on a lean
            // tape with lanes, by its reader.
            let tree = p.lanes().map(|(depth, level)| Tree { t: &t, role: &b.role, link: &b.link, depth, level });
            let link = |i: usize, r: u8| -> Option<usize> {
                match (p.full_link(&t, &b, i), &tree) {
                    (Some(l), _) => Some(l),
                    (_, _) if !p.lean() || LEAN_LINK[r as usize] => Some(b.link[i] as usize),
                    (_, Some(x)) => Some(x.full_link(i)),
                    _ => None,
                }
            };
            for i in 0..t.n {
                let r = NORM[b.role[i] as usize];
                // What a parser cannot say is not held against it: `rdl` alone has no lanes to derive links from.
                let same_link = a.role[i] != r || !HAS_LINK[r as usize] || link(i, r).is_none_or(|l| l == a.link[i] as usize);
                if a.role[i] != r || !same_link {
                    bad += 1;
                    if bad <= show {
                        let line = t.src[..t.spans[i].start as usize].iter().filter(|&&c| c == b'\n').count() + 1;
                        println!("  {path} token {i} line {line}: rd {} {} / {} {} {}   {}", NAMES[a.role[i] as usize], a.link[i], names[at], NAMES[r as usize], if a.role[i] == r { link(i, r).unwrap_or(0) } else { 0 }, around(&t, i));
                    }
                }
            }
            if bad == 0 { same[at] += 1 } else { differ[at] += 1 }
        }
    }
    println!("{files} files, {total} tokens, rd refuses {rd_refused}");
    for at in 1..names.len() {
        println!("{:<10} same {} differ {} refused {} accepts more {}; fell back {}", names[at], same[at], differ[at], refused[at], extra[at], fell[at]);
    }
}
