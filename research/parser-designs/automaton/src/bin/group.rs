//! Compares the automaton on tapes that hold several files with recursive descent on each file alone.
//! `group <file or directory>...`; BATCH=<tokens> per tape (8000), DAMAGE=<n> more runs per tape with one token of one file
//! deleted, doubled or swapped, SEED, SHOW, ONLY as in `cmp`.
use automaton::input::{collect, load};
use automaton::parsers::{all, around};
use automaton::roles::*;
use automaton::tape::{Out, Tape, lex};
use oxc_lexer::Tokens;
use oxc_span::Span;

#[derive(Clone)]
struct File {
    path: String,
    kinds: Vec<u8>,
    spans: Vec<Span>,
    src: Vec<u8>,
    like: (bool, bool, bool),
}

/// A tape of one or several files and where each begins.
struct Wide {
    pad: Vec<u8>,
    spans: Vec<Span>,
    src: Vec<u8>,
    eofs: Vec<u32>,
    n: usize,
    like: (bool, bool, bool),
}
fn join(files: &[&File]) -> (Wide, Vec<usize>) {
    let mut w = Wide { pad: vec![oxc_lexer::TokenKind::Semi as u8; 64], spans: Vec::new(), src: Vec::new(), eofs: Vec::new(), n: 0, like: files[0].like };
    let eof = oxc_lexer::TokenKind::Eof as u8;
    let mut first = Vec::new();
    for (i, f) in files.iter().enumerate() {
        if i > 0 {
            w.eofs.push(w.pad.len() as u32 - 64);
            w.pad.push(eof);
            let at = w.src.len() as u32;
            w.spans.push(Span::new(at, at));
        }
        first.push(w.pad.len() - 64);
        let base = w.src.len() as u32;
        w.pad.extend(&f.kinds);
        w.spans.extend(f.spans.iter().map(|s| Span::new(s.start + base, s.end + base)));
        w.src.extend(&f.src);
        w.src.push(b'\n');
    }
    w.n = w.pad.len() - 64;
    w.pad.resize(w.n + 64 + 128, eof);
    let at = w.src.len() as u32;
    w.spans.resize(w.n + 8, Span::new(at, at));
    w.src.resize(at as usize + 64, 0);
    (w, first)
}
impl Wide {
    fn tape(&self) -> Tape<'_> {
        Tape { kinds: &self.pad[64..64 + self.n + 8], spans: &self.spans, src: &self.src, n: self.n, module: self.like.0, ts: self.like.1, jsx: self.like.2, pad: &self.pad, eofs: &self.eofs }
    }
}

fn main() {
    let env = |name: &str, default: usize| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default);
    let (batch, damage, show) = (env("BATCH", 8000), env("DAMAGE", 0), env("SHOW", 10));
    let mut seed = env("SEED", 1) as u64 * 0x9E37_79B9_7F4A_7C15 | 1;
    let mut rnd = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 20) as usize % n.max(1)
    };
    let mut parsers = all();
    let mut groups: Vec<Vec<File>> = Vec::new();
    let mut size = usize::MAX;
    let mut tokens = Tokens::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let n = tokens.token_count();
        let like = (input.module, input.ts, input.jsx);
        let f = File { path, kinds: tokens.kinds()[..n].iter().map(|&k| k as u8).collect(), spans: tokens.spans()[..n].to_vec(), src: input.bytes[..input.len].to_vec(), like };
        if size.saturating_add(n) > batch || groups.last().is_some_and(|g| g[0].like != like) {
            groups.push(Vec::new());
            size = 0;
        }
        groups.last_mut().unwrap().push(f);
        size += n;
    }
    let names: Vec<_> = parsers.iter().map(|p| p.name()).collect();
    // Taken with the right trees; refused though all files are fine; refused, and rightly.
    let mut sums = vec![[0usize; 3]; names.len()];
    let (mut wrong, mut files) = (0, 0);
    for g in &groups {
        files += g.len();
        for round in 0..=damage {
            let mut hurt = None;
            if round > 0 {
                let mut f = g[rnd(g.len())].clone();
                let at = g.iter().position(|x| x.path == f.path).unwrap();
                let n = f.kinds.len();
                if n < 2 {
                    continue;
                }
                let i = rnd(n - 1);
                match rnd(3) {
                    0 => {
                        f.kinds.remove(i);
                        f.spans.remove(i);
                    }
                    1 => {
                        f.kinds.insert(i, f.kinds[i]);
                        f.spans.insert(i, Span::new(f.spans[i].start, f.spans[i].start));
                    }
                    _ => f.kinds.swap(i, i + 1),
                }
                hurt = Some((at, f));
            }
            let list: Vec<&File> = g.iter().enumerate().map(|(i, f)| hurt.as_ref().filter(|h| h.0 == i).map_or(f, |h| &h.1)).collect();
            // Recursive descent on each.
            let mut outs = Vec::new();
            for f in &list {
                let (w, _) = join(&[f]);
                let mut o = Out::with_len(w.n);
                let ok = automaton::rdt::parse(&w.tape(), &mut o).is_ok();
                outs.push((ok, o));
            }
            let fine = outs.iter().all(|o| o.0);
            let (w, first) = join(&list);
            let t = w.tape();
            let mut b = Out::with_len(t.n);
            for (at, p) in parsers.iter_mut().enumerate().filter(|(_, p)| p.batch()) {
                let taken = p.parse(&t, &mut b);
                if !taken {
                    sums[at][if fine { 1 } else { 2 }] += 1;
                    if fine && sums[at][1] <= show {
                        println!("{} refuses {}..: {}", names[at], list[0].path, p.why());
                    }
                    continue;
                }
                let mut bad = !fine;
                if bad && wrong < show {
                    let f = outs.iter().position(|o| !o.0).unwrap();
                    println!("{} accepts a tape with a broken file: {} {}", names[at], list[f].path, if round > 0 { "(damaged)" } else { "" });
                }
                for ((f, (ok, a)), &base) in list.iter().zip(&outs).zip(&first) {
                    if !ok {
                        continue;
                    }
                    for i in 0..f.kinds.len() {
                        let j = base + i;
                        let (x, y) = (norm(a.role[i]), norm(b.role[j]));
                        let link = if x == y && HAS_LINK[x as usize] && !(x == WITH && b.role[j + 1] == ATTRS) { p.full_link(&t, &b, j).unwrap_or(0) } else { a.link[i] as usize + base };
                        if x != y || link != a.link[i] as usize + base {
                            bad = true;
                            if wrong < show {
                                println!("{}: {} token {i}: {} {} / {} {}   {}", names[at], f.path, NAMES[x as usize], a.link[i], NAMES[y as usize], link as isize - base as isize, around(&t, j));
                            }
                            break;
                        }
                    }
                }
                wrong += bad as usize;
                sums[at][0] += !bad as usize;
            }
        }
    }
    println!("{} tapes, {files} files, {wrong} wrong", groups.len());
    for (name, s) in names.iter().zip(&sums).filter(|x| *x.0 != "rdt") {
        println!("{name:<6} taken and right {}, valid but refused {}, invalid and refused {}", s[0], s[1], s[2]);
    }
}
