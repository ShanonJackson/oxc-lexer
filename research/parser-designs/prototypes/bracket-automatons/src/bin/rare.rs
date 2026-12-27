//! How often constructs occur that the automaton could leave to the fallback.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::tape::lex;
use oxc_lexer::Tokens;
use std::collections::BTreeMap;
fn main() {
    let mut tokens = Tokens::new();
    let mut count: BTreeMap<&'static str, (usize, usize, usize)> = BTreeMap::new();
    let (mut files, mut total) = (0, 0);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let n = tokens.token_count();
        files += 1;
        total += n;
        let kd: Vec<u8> = tokens.kinds()[..n].iter().map(|&k| k as u8).collect();
        let at = |i: usize| kd.get(i).copied().unwrap_or(k::Eof);
        let mut seen: BTreeMap<&'static str, usize> = BTreeMap::new();
        for i in 0..n {
            let mut hit = |s: &'static str| *seen.entry(s).or_default() += 1;
            match kd[i] {
                k::KwNew => match at(i + 1) {
                    k::KwFunction => hit("new function"),
                    k::KwClass => hit("new class"),
                    k::KwNew => hit("new new"),
                    k::LParen => hit("new ("),
                    k::KwImport => hit("new import"),
                    k::Dot => hit("new.target"),
                    _ => {}
                },
                k::KwExtends => match at(i + 1) {
                    k::KwFunction => hit("extends function"),
                    k::KwClass => hit("extends class"),
                    k::LParen => hit("extends ("),
                    k::Ident => {}
                    _ => {
                        hit("extends other");
                        let text = |j: usize| {
                            let s = tokens.spans()[j];
                            String::from_utf8_lossy(&input.bytes[s.start as usize..s.end as usize]).into_owned()
                        };
                        println!("   extends other: {} {} {}", text(i - 1), text(i), text(i + 1));
                    }
                },
                k::KwDo if at(i + 1) != k::LBrace => hit("do without brace"),
                k::KwDo => hit("do {"),
                k::KwAwait => hit("await"),
                k::KwYield => hit("yield"),
                k::KwAsync => hit("async"),
                k::KwStatic => hit("static"),
                k::KwLet if at(i + 1) != k::Ident => hit("let not before a name"),
                k::PrivateIdent => hit("private"),
                k::KwImport if at(i + 1) == k::LParen => hit("import("),
                k::KwImport if at(i + 1) == k::Dot => hit("import."),
                k::KwWith => hit("with"),
                k::KwSuper => hit("super"),
                k::KwCase => {
                    let mut d = 0i32;
                    let mut j = i + 1;
                    while j < n {
                        match kd[j] {
                            k::LParen | k::LBracket | k::LBrace => d += 1,
                            k::RParen | k::RBracket | k::RBrace => d -= 1,
                            k::Comma if d == 0 => {
                                hit("case with comma");
                                break;
                            }
                            k::Colon if d == 0 => break,
                            _ => {}
                        }
                        j += 1;
                    }
                }
                _ => {}
            }
        }
        for (s, c) in seen {
            let e = count.entry(s).or_default();
            e.0 += c;
            e.1 += 1;
            e.2 += n;
        }
    }
    println!("{files} files, {total} tokens");
    for (s, (c, f, t)) in count {
        println!("{s:<24} {c:>8} in {f:>5} files with {:.1}% of the tokens", 100.0 * t as f64 / total as f64);
    }
}
