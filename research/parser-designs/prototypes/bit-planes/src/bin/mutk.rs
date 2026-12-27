//! Mutants of small files: one to three edits of tokens or line breaks, lexed again. Every parser's verdict and roles are
//! compared with recursive descent and its verdict with the first of the others.
//! `mutk <files or directories>`; SECS (20), SEED (1), MAX (tokens per file, 500), SHOW (3 per parser and case), ONLY.
use lab::input::{Input, collect, load};
use lab::parsers::all;
use lab::roles::NORM;
use lab::tape::{Out, lex, pad_kinds, tape};
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 32) * n as u64 >> 32) as usize
    }
}
const WORDS: &[&str] = &[
    "a", "b", "1", "\"s\"", "`t`", "/r/", "(", ")", "[", "]", "{", "}", ";", ",", ":", "?", ".", "?.", "...", "=>", "=", "+=", "+", "-", "*", "**", "/", "++", "--",
    "!", "<", "==", "&&", "||", "??", "&", "`${", "}`", "}${", "#p", "0x1", "1.5", "\\u0061", "\"\\n\"", "2n", "break", "case", "catch", "class", "const", "continue",
    "debugger", "default", "delete", "do", "else", "export", "extends", "false", "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null",
    "return", "super", "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while", "with", "yield", "let", "static", "async", "await", "of", "from",
    "as", "get", "set", "enum",
];

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    let (secs, max, show) = (env("SECS", 20) as f64, env("MAX", 500), env("SHOW", 3));
    let mut rng = Rng(env("SEED", 1) as u64 * 0x9E37_79B9_7F4A_7C15 | 1);
    let mut parsers = all();
    assert_eq!(parsers[0].name(), "rd");
    let mut tokens = oxc_lexer::Tokens::new();
    // Files as tokens with their line breaks.
    let mut files: Vec<(Vec<(String, bool)>, bool)> = Vec::new();
    for path in collect(std::env::args().skip(1)) {
        if std::fs::metadata(&path).unwrap().len() as usize > max * 40 {
            continue;
        }
        let input = load(&path);
        lex(&input, &mut tokens);
        let n = tokens.token_count();
        if n > max || n < 4 || !tokens.diagnostics().is_empty() {
            continue;
        }
        let Ok(text) = std::str::from_utf8(&input.bytes[..input.len]) else { continue };
        let s = tokens.spans();
        let list = (0..n)
            .map(|i| {
                let gap = &text[if i > 0 { s[i - 1].end } else { 0 } as usize..s[i].start as usize];
                (text[s[i].start as usize..s[i].end as usize].to_string(), gap.contains('\n'))
            })
            .collect();
        files.push((list, input.module));
    }
    println!("{} files", files.len());
    let count = parsers.len();
    let (mut tried, mut lexed, mut bad) = (0usize, 0usize, 0usize);
    // Accepts what rd refuses, refuses what rd accepts, other roles, other verdict than the first
    let mut wrong = vec![[0usize; 4]; count];
    let names: Vec<_> = parsers.iter().map(|p| p.name()).collect();
    let (mut a, mut b) = (Out::with_len(4 * max), Out::with_len(4 * max));
    let start = Instant::now();
    while start.elapsed().as_secs_f64() < secs {
        let at = rng.below(files.len());
        let mut v = files[at].0.clone();
        for _ in 0..1 + rng.below(3) {
            let i = rng.below(v.len());
            match rng.below(7) {
                0 if v.len() > 4 => drop(v.remove(i)),
                1 => v.insert(i, v[i].clone()),
                2 if i > 0 => v.swap(i - 1, i),
                3 => v[i].1 ^= true,
                4 => v.insert(i, (WORDS[rng.below(WORDS.len())].to_string(), rng.below(4) == 0)),
                5 => {
                    let j = rng.below(v.len());
                    v[i].0 = v[j].0.clone();
                }
                _ => v[i].0 = WORDS[rng.below(WORDS.len())].to_string(),
            }
        }
        let mut bytes = Vec::new();
        for (s, nl) in &v {
            bytes.push(if *nl { b'\n' } else { b' ' });
            bytes.extend_from_slice(s.as_bytes());
        }
        tried += 1;
        let len = bytes.len();
        bytes.resize(len + oxc_lexer::PAD, 0);
        let input = Input { name: String::new(), bytes, len, module: files[at].1 };
        lex(&input, &mut tokens);
        if !tokens.diagnostics().is_empty() {
            continue;
        }
        lexed += 1;
        // Without a closing quote or backtick texts fall apart into many tokens.
        if a.role.len() < tokens.token_count() + 64 {
            (a, b) = (Out::with_len(2 * tokens.token_count()), Out::with_len(2 * tokens.token_count()));
        }
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let ok = parsers[0].parse(&t, &mut a);
        bad += !ok as usize;
        // Parsers that do not validate need not come back from invalid input.
        if !ok && env("VALID", 0) > 0 {
            continue;
        }
        let mut first = None;
        for p in 1..count {
            let accepted = parsers[p].parse(&t, &mut b);
            if let Some(norm) = parsers[p].norm() {
                for r in &mut b.role {
                    *r = norm[*r as usize];
                }
            }
            let other = accepted && ok && (0..t.n).any(|i| NORM[a.role[i] as usize] != NORM[b.role[i] as usize]);
            let differs = *first.get_or_insert(accepted) != accepted;
            for (c, yes) in [accepted && !ok, !accepted && ok, other, differs].into_iter().enumerate() {
                if yes {
                    wrong[p][c] += 1;
                    if wrong[p][c] <= show && (c != 1 || env("ALL", 0) > 0) {
                        let i = (0..t.n).find(|&i| ok && NORM[a.role[i] as usize] != NORM[b.role[i] as usize]).unwrap_or(0);
                        let s = String::from_utf8_lossy(&input.bytes[..len]).replace('\n', "\\n");
                        println!("{} {} (rd {ok}, {} {accepted}): token {i} {:?}: {}", names[p], ["accepts more", "refuses", "other roles", "other verdict"][c], names[p], t.text(i), s.chars().take(env("CHARS", 400)).collect::<String>());
                    }
                }
            }
        }
    }
    println!("{tried} mutants, {lexed} lex, rd refuses {bad} and accepts {}", lexed - bad);
    for p in 1..count {
        let w = wrong[p];
        println!("{:<6} accepts more {}, refuses {}, other roles {}, verdict other than {} {}", names[p], w[0], w[1], w[2], names[1], w[3]);
    }
}
