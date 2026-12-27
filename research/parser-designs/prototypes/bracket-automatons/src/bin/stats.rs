//! Frequencies that decide the automaton's design, per 1000 tokens, from the roles of `rd` and the levels of `v3`.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::parsers::{Parser, V3};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::BTreeMap;

fn main() {
    let mut count: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut total = 0usize;
    let mut sizes = Vec::new();
    let mut bodies: Vec<usize> = Vec::new(); // sizes of outermost `) {` / `=> {` frames below a limit
    let mut p = V3::default();
    let mut tokens = Tokens::new();
    let mut maxdepth = 0;
    let mut asi_files = Vec::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        let mut b = Out::with_len(t.n);
        if lab::rd::parse(&t, &mut o).is_err() || !p.parse(&t, &mut b) {
            continue;
        }
        let (depth, level) = p.lanes().unwrap();
        total += t.n;
        sizes.push(t.n);
        let kd = |i: usize| t.kinds[i];
        let mut asi = 0;
        let mut bump = |n: &'static str| *count.entry(n).or_default() += 1;
        for i in 0..t.n {
            let r = o.role[i];
            maxdepth = maxdepth.max(unsafe { *depth.add(i) });
            if unsafe { *level.add(i) } == 0 && !matches!(r, FOR_IN | FOR_OF) {
                bump("asi boundary");
                asi += 1;
            }
            match r {
                CALL | NEWARGS | INDEX | GROUP | ARRAY | OBJECT | ARRAY_BIND | OBJECT_BIND | ARRAY_TGT | OBJECT_TGT | TPL_HEAD | TAG_HEAD | COMPUTED | PARAMS
                | ARROW_PARAMS | HEAD | FOR_HEAD | CATCH_HEAD | BLOCK | FNBODY | CLASS_BODY | SWITCH_BODY | STATIC_BLOCK | IMPORT_SPECS | EXPORT_SPECS | ATTRS => bump("opener"),
                COND_Q => bump("cond ?"),
                _ => {}
            }
            match r {
                ARROW_PARAMS => {
                    bump("arrow params (");
                    let q = o.link[i] as usize;
                    if (i + 1..q).any(|j| matches!(kd(j), k::LParen | k::LBrace | k::LBracket)) {
                        bump("arrow params ( nested");
                    }
                }
                ARRAY_TGT => bump("array target"),
                OBJECT_TGT => bump("object target"),
                ARRAY_BIND => bump("array bind"),
                OBJECT_BIND => bump("object bind"),
                PREFIX => bump("prefix ++"),
                POSTFIX => bump("postfix ++"),
                RETURN => bump("return"),
                VAR => bump("var"),
                DSEP => bump("declarator comma"),
                ELSE => bump("else"),
                DO => bump("do"),
                NEW => bump("new"),
                GET | SET => bump("get/set"),
                STATIC => bump("static"),
                ASYNC => bump("async modifier"),
                AWAIT => bump("await op"),
                YIELD => bump("yield op"),
                CLASS_DECL | CLASS_EXPR => bump("class"),
                EXTENDS => bump("extends"),
                LABEL => bump("label"),
                CASE => bump("case"),
                DEFAULT_CASE => bump("default case"),
                FOR => bump("for"),
                FOR_IN | FOR_OF => bump("for in/of"),
                IMPORT => bump("import"),
                EXPORT => bump("export"),
                FN_DECL | FN_EXPR => bump("function"),
                ARROW => bump("arrow"),
                SEQ => bump("seq comma"),
                SEP => bump("sep comma"),
                TPL_HEAD | TAG_HEAD => bump("template head"),
                SPREAD | REST => bump("spread/rest"),
                YIELD_STAR | FN_STAR | METHOD_STAR => bump("generator star"),
                REF if matches!(kd(i), k::KwAsync | k::KwStatic | k::KwLet | k::KwAwait | k::KwYield) => bump("contextual keyword as ref"),
                DOT => bump("dot"),
                QDOT => bump("?."),
                BIN => bump("binary"),
                UNARY => bump("unary"),
                KEY if kd(i) >= k::KwBreak => bump("keyword key"),
                NAME if kd(i) >= k::KwBreak => bump("keyword .name"),
                SEMI => bump("semi"),
                EMPTY => bump("empty stmt/member"),
                _ => {}
            }
            if i > 0 && matches!(kd(i), k::LBrace) && matches!(kd(i - 1), k::RParen | k::Arrow) {
                bump(") { or => {");
            }
        }
        if asi * 50 > t.n {
            asi_files.push((asi * 1000 / t.n, t.n, path.clone()));
        }
        // Frames that a second stream could take: walk outermost `){` frames of at most `n / 2` tokens.
        let mut i = 0;
        while i < t.n {
            if i > 0 && kd(i) == k::LBrace && matches!(kd(i - 1), k::RParen | k::Arrow) {
                let q = o.link[i] as usize;
                if q > i && q - i <= (t.n / 4).max(64) {
                    bodies.push(q - i);
                    i = q;
                }
            }
            i += 1;
        }
    }
    println!("{} files, {total} tokens, max depth {maxdepth}", sizes.len());
    let mut v: Vec<_> = count.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (n, c) in v {
        println!("{:>9.3}  {n}", c as f64 * 1000.0 / total as f64);
    }
    sizes.sort();
    for lim in [100, 200, 400, 800, 1600, 3200, 6400, 12800, 25600, 51200, 102400, 409600, usize::MAX] {
        let (n, s) = sizes.iter().filter(|&&x| x <= lim).fold((0, 0), |a, &x| (a.0 + 1, a.1 + x));
        println!("files <= {lim:>8} tokens: {n:>5} files {:>5.1}% of tokens", s as f64 * 100.0 / total as f64);
    }
    bodies.sort();
    for lim in [32, 64, 128, 256, 512, 1024, 2048, 4096, usize::MAX] {
        let (n, s) = bodies.iter().filter(|&&x| x <= lim).fold((0, 0), |a, &x| (a.0 + 1, a.1 + x));
        println!("outer bodies <= {lim:>8}: {n:>7} {:>5.1}% of tokens", s as f64 * 100.0 / total as f64);
    }
    asi_files.sort();
    let s: usize = asi_files.iter().map(|x| x.1).sum();
    println!("{} files with more than 20 asi per 1000 tokens hold {:.1}% of tokens; e.g. {:?}", asi_files.len(), s as f64 * 100.0 / total as f64, asi_files.iter().rev().step_by(asi_files.len() / 5 + 1).collect::<Vec<_>>());
}
