//! How many bracket groups are flat lists of single leaves, by opener role; how statements begin and what they are made of.
use lab::input::{collect, load};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::HashMap;
fn main() {
    let mut tokens = Tokens::new();
    let mut n = 0usize;
    let mut m: HashMap<u8, [usize; 8]> = HashMap::new();
    let mut stmts: HashMap<String, usize> = HashMap::new();
    let mut elems: HashMap<String, usize> = HashMap::new();
    for path in collect(std::env::args().skip(1)).iter() {
        let input = load(path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if lab::rd::parse(&t, &mut o).is_err() { continue; }
        n += t.n;
        let r = |i: usize| o.role[i];
        let leaf = |i: usize| matches!(r(i), REF | LIT | THIS | BIND);
        for i in 0..t.n {
            if matches!(r(i), CALL | NEWARGS | INDEX | GROUP | ARRAY | PARAMS | ARROW_PARAMS | HEAD | ARRAY_BIND | OBJECT | COMPUTED | OBJECT_BIND) {
                let e = m.entry(r(i)).or_default();
                let close = o.link[i] as usize;
                e[0] += 1;
                let mut j = i + 1;
                while j < close && leaf(j) && (r(j + 1) == SEP) { j += 2; }
                if j < close && leaf(j) { j += 1; }
                if j == close { e[1] += 1; e[2 + (close - i - 1).div_ceil(2).min(4)] += 1; }
                // one operand with a member chain
                let mut j = i + 1;
                if leaf(j) { j += 1; while matches!(r(j), DOT | QDOT) { j += 2; } if j == close && close > i + 2 { e[7] += 1; } }
            }
            if matches!(r(i), REF | THIS) && (i == 0 || matches!(r(i - 1), SEMI | BLOCK | FNBODY | CLOSE) ) && r(i + 1) != ARROW {
                let mut j = i + 1;
                let mut s = String::from("a");
                while matches!(r(j), DOT | QDOT) { j += 2; s.push_str(".b"); }
                s.push_str(match r(j) { CALL => "(", ASSIGN => "=", INDEX => "[", _ => "?" });
                if r(j) == CALL { let c = o.link[j] as usize; s.push_str(")"); s.push_str(NAMES[r(c + 1) as usize]); }
                *stmts.entry(s).or_insert(0) += 1;
            }
            // elements of argument lists by first and next token
            if matches!(r(i), CALL | SEP) {
                let mut j = i + 1;
                let mut s = String::new();
                if leaf(j) { s.push('a'); j += 1; let mut c = 0; while matches!(r(j), DOT | QDOT) { j += 2; c += 1; } if c > 0 { s.push_str(".b"); } }
                s.push(' ');
                s.push_str(NAMES[r(j) as usize]);
                *elems.entry(s).or_insert(0) += 1;
            }
        }
    }
    println!("{n} tokens");
    println!("{:<14} {:>8} {:>7} {:>6} {:>6} {:>6} {:>6} {:>6} {:>7}", "group", "/100tok", "flat%", "0", "1", "2", "3", "4+", "a.b..%");
    let mut v: Vec<_> = m.iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1[0]));
    for (k, e) in v {
        let p = |x: usize| 100.0 * x as f64 / e[0] as f64;
        println!("{:<14} {:>8.3} {:>7.1} {:>6.1} {:>6.1} {:>6.1} {:>6.1} {:>6.1} {:>7.1}", NAMES[*k as usize], 100.0 * e[0] as f64 / n as f64, p(e[1]), p(e[2]), p(e[3]), p(e[4]), p(e[5]), p(e[6]), p(e[7]));
    }
    for (name, m) in [("identifier statements", &stmts), ("list elements", &elems)] {
        let mut v: Vec<_> = m.iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(*x.1));
        println!("{name}: {}", v.iter().take(30).map(|(a, b)| format!("{a} {:.2}", **b as f64 * 100.0 / n as f64)).collect::<Vec<_>>().join(", "));
    }
}
