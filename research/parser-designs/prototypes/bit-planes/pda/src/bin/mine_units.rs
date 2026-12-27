//! How many steps would be left if operands (`a`, `1`, `a.b.c`, `.b` behind a closer) were a property of the next token?
use lab::input::{collect, load};
use lab::kinds as k;
use lab::tape::lex;
use oxc_lexer::Tokens;
use std::collections::HashMap;
fn main() {
    let (mut tokens, mut events, mut forced, mut long) = (0usize, 0usize, 0usize, 0usize);
    let mut lens = [0usize; 12];
    let mut classes: HashMap<String, usize> = HashMap::new();
    let mut by_kind: HashMap<u8, usize> = HashMap::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut t = Tokens::new();
        lex(&input, &mut t);
        let mut x: Vec<u8> = vec![k::Semi; 8];
        x.extend(t.kinds().iter().map(|&x| x as u8));
        x.extend([k::Eof; 8]);
        let n = x.len();
        tokens += n - 16;
        let after_dot = |i: usize| x[i - 1] == k::Dot;
        let head = |i: usize| {
            !after_dot(i)
                && matches!(x[i], k::Ident | k::String | k::StringCooked | k::Number | k::BigInt | k::Decimal..=k::Hex | k::RegExp
                    | k::TemplateNoSub | k::TemplateNoSubCooked | k::KwThis | k::KwNull | k::KwTrue | k::KwFalse)
        };
        let closer = |i: usize| matches!(x[i], k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked);
        let mut a = vec![false; n];
        for i in 8..n - 8 {
            a[i] = head(i)
                || x[i] == k::Dot && (a[i - 1] || closer(i - 1))
                || after_dot(i) && a[i - 1] && (matches!(x[i], k::Ident | k::IdentEscaped | k::PrivateIdent) || x[i] >= 128);
        }
        let mut e: Vec<bool> = a.iter().map(|&a| !a).collect();
        for i in 8..n - 8 {
            if a[i] && head(i + 1) && !after_dot(i + 1) {
                e[i] = true;
                forced += 1;
                if after_dot(i) {
                    e[i - 1] = true;
                }
            }
        }
        // at most two links in a unit
        for i in 13..n - 8 {
            if a[i] && x[i] == k::Dot && x[i - 2] == k::Dot && x[i - 4] == k::Dot && a[i - 4] && !e[i] {
                e[i] = true;
                long += 1;
            }
        }
        let mut last = 7;
        for i in 8..n - 8 {
            if e[i] {
                events += 1;
                *by_kind.entry(x[i]).or_default() += 1;
                lens[(i - last).min(11)] += 1;
                let mut c = String::new();
                for j in last + 1..i {
                    c += match x[j] {
                        k::Ident if after_dot(j) => "n",
                        k::Ident => "a",
                        k::String | k::StringCooked => "s",
                        k::Number | k::BigInt | k::Decimal..=k::Hex => "1",
                        k::Dot => ".",
                        k::KwThis => "this",
                        x if x >= 128 && !after_dot(j) => "true",
                        x if x >= 128 => "n",
                        k::PrivateIdent => "#",
                        _ => "other",
                    };
                }
                *classes.entry(c).or_default() += 1;
                last = i;
            }
        }
    }
    let f = |x: usize| 1000.0 * x as f64 / tokens as f64;
    println!("{tokens} tokens; steps per 1000 tokens {:.1} (operand before operand {:.1}, long chains {:.1})", f(events), f(forced), f(long));
    println!("by length: {}", lens.iter().enumerate().map(|(i, &x)| format!("{i}: {:.1}", f(x))).collect::<Vec<_>>().join("  "));
    let mut c: Vec<_> = classes.into_iter().collect();
    c.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("operands: {}", c.iter().take(24).map(|(c, x)| format!("`{c}` {:.1}", f(*x))).collect::<Vec<_>>().join("  "));
    let mut c: Vec<_> = by_kind.into_iter().collect();
    c.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("kinds: {}", c.iter().take(30).map(|(c, x)| format!("{c} {:.1}", f(*x))).collect::<Vec<_>>().join("  "));
}
