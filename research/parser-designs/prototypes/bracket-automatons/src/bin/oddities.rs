//! How often the classifier would meet what it cannot decide from two neighbours, per 1000 tokens.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::BTreeMap;

fn main() {
    let mut tokens = Tokens::new();
    let mut n = 0u64;
    let mut m: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
    let mut files = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        n += t.n as u64;
        files += 1;
        let q = |i: isize| if i < 0 || i as usize >= t.n { 0 } else { t.kinds[i as usize] };
        let mut here: BTreeMap<&str, u64> = BTreeMap::new();
        for i in 0..t.n as isize {
            let (pp, p, x, a) = (q(i - 2), q(i - 1), q(i), q(i + 1));
            let mut hit = |s: &'static str, c: bool| if c { *here.entry(s).or_default() += 1 };
            let name = p >= 128 || p < 32;
            if x == k::Colon {
                hit("colon", true);
                hit("colon ] :", p == k::RBracket);
                hit("colon : name :", pp == k::Colon && name && p != k::KwDefault);
                hit("colon : default :", pp == k::Colon && p == k::KwDefault);
                hit("colon do/else name :", matches!(pp, k::KwDo | k::KwElse) && name);
                hit("colon after template tail", matches!(p, k::TemplateTail | k::TemplateTailCooked));
                hit("colon after keyword", p >= 128 && p != k::KwDefault);
            }
            let dot = matches!(p, k::Dot | k::OptionalChain);
            hit("case", x == k::KwCase);
            hit("case as name", x == k::KwCase && (dot || matches!(a, k::Colon | k::Comma | k::RBrace | k::Eq) || a == k::LParen && matches!(p, k::Comma | k::LBrace)));
            hit("escaped identifier", x == k::IdentEscaped);
            hit("template with ${}", matches!(x, k::TemplateHead | k::TemplateHeadCooked));
            hit("template cooked", x == k::TemplateHeadCooked);
            hit("event return", x == k::KwReturn);
            hit("event throw", x == k::KwThrow);
            hit("event break/continue", x == k::KwBreak || x == k::KwContinue);
            hit("event break/continue ident", (x == k::KwBreak || x == k::KwContinue) && a == k::Ident);
            hit("event ++ --", x == k::PlusPlus || x == k::MinusMinus);
            hit("event =>", x == k::Arrow);
            hit("event ) =>", x == k::Arrow && p == k::RParen);
            hit("event let", x == k::KwLet);
            hit("event async", x == k::KwAsync);
            hit("event await", x == k::KwAwait);
            hit("event yield", x == k::KwYield);
            hit("event of", x == k::KwOf);
            hit("event from", x == k::KwFrom);
            hit("event as", x == k::KwAs);
            hit("event static", x == k::KwStatic);
            hit("event import", x == k::KwImport);
            hit("hashbang", x == k::Hashbang);
            hit("else", x == k::KwElse);
            hit("else behind }", x == k::KwElse && p == k::RBrace);
            hit("if", x == k::KwIf);
            hit("while", x == k::KwWhile);
        }
        for (s, c) in here {
            let e = m.entry(s).or_default();
            e.0 += c;
            e.1 += 1;
        }
    }
    println!("{files} files, {n} tokens");
    for (s, (c, f)) in m {
        println!("{s:<32} {:>8.3} per 1000   in {f} files", 1000.0 * c as f64 / n as f64);
    }
}
