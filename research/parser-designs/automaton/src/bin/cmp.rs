//! Compares the automaton with recursive descent, token by token.
//! `cmp <file or directory>...`; SHOW=<n> prints the first differences of every file.
use automaton::input::{collect, load};
use automaton::parsers::{all, around};
use automaton::roles::*;
use automaton::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut parsers = all();
    let names: Vec<_> = parsers.iter().map(|p| p.name()).collect();
    let (mut files, mut total, mut rd_refused) = (0, 0, 0);
    let (mut same, mut differ, mut refused, mut extra) = (vec![0; names.len()], vec![0; names.len()], vec![0; names.len()], vec![0; names.len()]);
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
        for (at, p) in parsers.iter_mut().enumerate().skip(1) {
            let taken = p.parse(&t, &mut b);
            fell[at] += p.fell_back() as usize;
            match (ok, taken) {
                (false, false) => continue,
                (false, true) => {
                    extra[at] += 1;
                    if show > 0 {
                        println!("{} accepts what {} refuses: {path}", names[at], names[0]);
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
            for i in 0..t.n {
                let (x, y) = (norm(a.role[i]), norm(b.role[i]));
                // Recursive descent leaves the `with` behind a source without a link.
                let link = if x == y && HAS_LINK[x as usize] && !(x == WITH && b.role[i + 1] == ATTRS) { p.full_link(&t, &b, i).unwrap_or(b.link[i] as usize) } else { a.link[i] as usize };
                if x != y || link != a.link[i] as usize {
                    bad += 1;
                    if bad <= show {
                        let line = t.src[..t.spans[i].start as usize].iter().filter(|&&c| c == b'\n').count() + 1;
                        println!("  {path} token {i} line {line}: {} {} / {} {}   {}", NAMES[x as usize], a.link[i], NAMES[y as usize], link, around(&t, i));
                    }
                }
            }
            if bad == 0 { same[at] += 1 } else { differ[at] += 1 }
        }
    }
    println!("{files} files, {total} tokens, {} refuses {rd_refused}", names[0]);
    for at in 1..names.len() {
        println!("{:<6} same {} differ {} refused {} accepts more {}, fell back {}", names[at], same[at], differ[at], refused[at], extra[at], fell[at]);
    }
}
