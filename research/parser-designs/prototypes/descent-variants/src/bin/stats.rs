//! Token statistics the fused parser is designed from: role frequencies, what starts an operand, what follows one.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::HashMap;
fn show(name: &str, m: &HashMap<String, usize>, total: usize, top: usize) {
    let mut v: Vec<_> = m.iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(*x.1));
    println!("{name}: {}", v.iter().take(top).map(|(a, b)| format!("{a} {:.2}", **b as f64 * 100.0 / total as f64)).collect::<Vec<_>>().join(", "));
}
fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(1);
    let mut tokens = Tokens::new();
    let mut n = 0;
    let (mut roles, mut start, mut after, mut chain, mut stmt, mut pair) = (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
    let kind_name = |x: u8| -> String { format!("{:?}", unsafe { std::mem::transmute::<u8, oxc_lexer::TokenKind>(x) }) };
    for path in collect(std::env::args().skip(1)).iter().step_by(every) {
        let input = load(path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if lab::rd::parse(&t, &mut o).is_err() { continue; }
        n += t.n;
        let r = |i: usize| o.role[i];
        for i in 0..t.n {
            *roles.entry(NAMES[r(i) as usize].to_string()).or_insert(0) += 1;
            let leaf = matches!(r(i), REF | LIT | THIS | SUPER);
            let ends_primary = leaf || (r(i) == CLOSE && matches!(r(o.link[i] as usize), CALL | INDEX | GROUP | ARRAY | OBJECT | FNBODY | CLASS_BODY));
            if ends_primary {
                let mut j = i + 1;
                let mut c = 0;
                while matches!(r(j), DOT | QDOT) && r(j + 1) == NAME { j += 2; c += 1; }
                *chain.entry(format!("{c}")).or_insert(0) += 1;
                *after.entry(NAMES[r(j) as usize].to_string()).or_insert(0) += 1;
                if leaf { *pair.entry(format!("{} {}", if c > 0 { "leaf." } else { "leaf" }, NAMES[r(j) as usize])).or_insert(0) += 1; }
            }
            // operand starts: after something that expects an operand
            let before = if i == 0 { SEMI } else { r(i - 1) };
            let prev_open = matches!(before, CALL | NEWARGS | INDEX | GROUP | ARRAY | SEP | SEQ | BIN | ASSIGN | INIT | DEFAULT | COND_Q | COND_C | PROP_COLON | ARROW | RETURN | HEAD | UNARY | SPREAD | FIELD | TPL_HEAD | TPL_MID | YIELD | AWAIT | THROW);
            if prev_open && !matches!(r(i), CLOSE | KEY | SEMI | BIND | SHORT | SHORT_BIND) {
                let kk = t.kinds[i];
                let nm = match r(i) { REF => "REF".into(), LIT => "LIT".into(), _ => if kk < 128 || kk == k::KwThis { NAMES[r(i) as usize].to_string() } else { kind_name(kk) } };
                *start.entry(nm).or_insert(0) += 1;
            }
            let stmt_start = matches!(before, SEMI | BLOCK | FNBODY | LABEL_COLON | CASE_COLON | ELSE) || (before == CLOSE && matches!(r(o.link[i - 1] as usize), BLOCK | HEAD | FOR_HEAD) ) || (before == CLOSE && r(o.link[i-1] as usize) == FNBODY && !matches!(r(i), CLOSE | SEP | SEMI | CALL | DOT | COND_C | DSEP | SEQ | KEY | BIN));
            if stmt_start { *stmt.entry(NAMES[r(i) as usize].to_string()).or_insert(0) += 1; }
        }
    }
    println!("{n} tokens; per 100 tokens");
    show("roles", &roles, n, 90);
    show("operand starts", &start, n, 40);
    show("chain length after a primary", &chain, n, 12);
    show("after a primary and its member chain", &after, n, 45);
    show("leaf (with chain) then", &pair, n, 45);
    show("statement starts", &stmt, n, 40);
}
