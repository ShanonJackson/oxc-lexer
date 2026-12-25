//! Which words of TypeScript need a closer look, and what follows them.
use lab::input::{collect, load};
use lab::tape::{lex, pad_kinds, tape};
use lab::kinds as k;
use std::collections::HashMap;
fn main() {
    let mut m: HashMap<(String, String, bool), usize> = HashMap::new();
    let mut n = 0;
    let mut tokens = oxc_lexer::Tokens::new();
    for p in collect(std::env::args().skip(1)) {
        let input = load(&p);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        n += t.n;
        for i in 1..t.n {
            let x = t.kinds[i];
            if !matches!(x, k::KwAs | k::KwAbstract | k::KwAccessor | k::KwAsserts | k::KwDeclare | k::KwGlobal | k::KwImplements | k::KwInfer | k::KwInterface | k::KwIs
                | k::KwKeyof | k::KwModule | k::KwNamespace | k::KwOut | k::KwOverride | k::KwPrivate | k::KwProtected | k::KwPublic | k::KwReadonly
                | k::KwSatisfies | k::KwType | k::KwUnique | k::KwUsing) { continue; }
            let (p, q, r) = (t.kinds[i - 1], t.kinds[i + 1], t.kinds[i + 2]);
            if p == k::Dot || p == k::OptionalChain { continue; }
            let key = q == k::Colon || q == k::Question && r == k::Colon;
            if key && matches!(p, k::Comma | k::LBrace | k::Semi) { continue; }
            let what = if key { "key".into() } else if q == k::Ident || q == k::IdentEscaped { "name".into() } else if q >= 128 { "keyword".into() } else { t.text(i + 1).chars().take(6).collect::<String>() };
            *m.entry((t.text(i).to_string(), what, true)).or_default() += 1;
        }
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    let all: usize = v.iter().map(|x| x.1).sum();
    println!("{:.2} per 1000 tokens", all as f64 / n as f64 * 1000.0);
    for ((a, b, _), c) in v.iter().take(28) { println!("{:6.3}  {a} {b}", *c as f64 / n as f64 * 1000.0); }
}
