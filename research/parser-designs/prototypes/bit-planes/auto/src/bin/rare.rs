//! How often each opener group meets a rare result, and how often statement-level commas and `var` occur.
use lab::input::{collect, load};
use lab::parsers::{Parser, V3};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use lab::kinds as k;
fn main() {
    let mut tokens = Tokens::new();
    let mut p = V3::default();
    let mut c = std::collections::BTreeMap::<&str, u64>::new();
    let mut n = 0u64;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if !p.parse(&t, &mut out) {
            continue;
        }
        n += t.n as u64;
        for i in 0..t.n {
            let r = NORM[out.role[i] as usize];
            let e = match r {
                VAR => "var",
                RETURN | THROW => "return/throw",
                DSEP => "declarator comma",
                SEQ => "sequence comma",
                NEW => "new",
                FOR_HEAD => "for head (rare op)",
                CLASS_BODY => "class body (rare op)",
                ARRAY_TGT | OBJECT_TGT => "target pattern (rare op)",
                METHOD_STAR => "generator method (rare op)",
                GET | SET => "getter/setter",
                COMPUTED => "computed key",
                ASYNC => "async (event)",
                AWAIT => "await (event)",
                YIELD => "yield (event)",
                STATIC => "static (event)",
                DO => "do (event)",
                IMPORT | IMPORT_CALL => "import (event)",
                EXPORT => "export (event)",
                DEFAULT_CASE | EXPORT_DEFAULT => "default (event)",
                LABEL_COLON => "label",
                FN_DECL | FN_EXPR => "function",
                CASE => "case",
                COND_Q => "?",
                _ => continue,
            };
            *c.entry(e).or_default() += 1;
            let _ = k::Eof;
        }
    }
    let mut v: Vec<_> = c.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("{n} tokens, per 1000:");
    for (e, x) in v {
        println!("{:7.2}  {e}", 1000.0 * x as f64 / n as f64);
    }
}
