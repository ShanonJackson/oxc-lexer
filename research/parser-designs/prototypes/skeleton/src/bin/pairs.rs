//! How often the special cases of the first pass occur: per 1000 tokens, and in how many blocks of 32.
use lab::input::{collect, load};
use lab::kinds::*;
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut tokens = Tokens::new();
    let mut total = 0usize;
    let names = [
        "keyword after dot", "keyword key before colon", "let odd", "function *", "x: after x of colon", "] :", "++/--", "kinds 16-31", "kinds 172+", "tpl part", "keyword before ( after {,;}", "async", "static",
        "yield/await", "import/export", "spread", "case/default", "function", "class", "=>", "? :", "`x`", "get/set text", "do", "new", "const/let/var", "return", "throw", "in/instanceof", "prefix + -", "unary", "regex/null/true/false", "this/super", "else", "ASI-free `;`", "comma", "colon", "for", "RP then LC", "function decl-ish",
    ];
    let mut n = vec![0usize; names.len()];
    let mut blocks = vec![0usize; names.len()];
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        total += t.n;
        let mut seen = vec![usize::MAX; names.len()];
        for i in 0..t.n {
            let k = |d: isize| pad[(64 + i as isize + d) as usize];
            let x = k(0);
            let (p, pp, a) = (k(-1), k(-2), k(1));
            let kw = x >= 128;
            let dot = matches!(p, Dot | OptionalChain);
            let mut hit = |j: usize, c: bool| {
                if c {
                    n[j] += 1;
                    if seen[j] != i / 32 {
                        seen[j] = i / 32;
                        blocks[j] += 1;
                    }
                }
            };
            hit(0, kw && dot);
            hit(1, kw && !dot && matches!(p, Comma | LBrace) && a == Colon && !(x == KwDefault && p == LBrace));
            hit(2, x == KwLet && !matches!(a, Ident | LBrace | LBracket));
            hit(3, x == KwFunction && a == Star);
            hit(4, x == Colon && matches!(p, Ident | String | Number) && pp == Colon);
            hit(5, x == Colon && p == RBracket);
            hit(6, matches!(x, PlusPlus | MinusMinus));
            hit(7, (16..32).contains(&x));
            hit(8, x >= 172);
            hit(9, matches!(x, TemplateHead | TemplateMiddle | TemplateTail));
            hit(10, kw && a == LParen && matches!(p, LBrace | Comma | Semi | RBrace) && !matches!(x, KwIf | KwFor | KwWhile | KwSwitch | KwReturn | KwWith | KwCatch | KwFunction | KwSuper | KwImport | KwThis | KwNew | KwTypeof | KwDelete | KwVoid | KwThrow | KwAwait | KwYield));
            hit(11, x == KwAsync);
            hit(12, x == KwStatic);
            hit(13, matches!(x, KwYield | KwAwait));
            hit(14, matches!(x, KwImport | KwExport));
            hit(15, x == Ellipsis);
            hit(16, matches!(x, KwCase | KwDefault));
            hit(17, x == KwFunction);
            hit(18, x == KwClass);
            hit(19, x == Arrow);
            hit(20, x == Question);
            hit(21, matches!(x, TemplateNoSub));
            hit(22, x == Ident && matches!(t.text(i), "get" | "set") && matches!(p, LBrace | Comma | RBrace | Semi | KwStatic) && !matches!(a, LParen | Colon | Comma | RBrace | Eq | Semi));
            hit(23, x == KwDo);
            hit(24, x == KwNew);
            hit(25, matches!(x, KwConst | KwLet | KwVar));
            hit(26, x == KwReturn);
            hit(27, x == KwThrow);
            hit(28, matches!(x, KwIn | KwInstanceof));
            let ends = matches!(p, 1..=7 | 10 | 16..=19 | 22..=27 | RParen | RBracket | RBrace | KwThis | KwSuper | KwNull | KwTrue | KwFalse | KwOf | KwAs | KwFrom | PlusPlus | MinusMinus);
            hit(29, matches!(x, Plus | Minus) && !ends);
            hit(30, matches!(x, Bang | Tilde | KwTypeof | KwVoid | KwDelete));
            hit(31, matches!(x, RegExp | KwNull | KwTrue | KwFalse));
            hit(32, matches!(x, KwThis | KwSuper));
            hit(33, x == KwElse);
            hit(34, x == Semi);
            hit(35, x == Comma);
            hit(36, x == Colon);
            hit(37, x == KwFor);
            hit(38, x == LBrace && p == RParen);
            hit(39, x == KwFunction && matches!(p, Semi | LBrace | RBrace | KwAsync | KwExport | KwDefault));
        }
    }
    println!("{total} tokens; per 1000 tokens, and % of blocks of 32 with one");
    for (j, name) in names.iter().enumerate() {
        println!("{name:<30} {:>8.3} {:>7.2}%", 1000.0 * n[j] as f64 / total as f64, 3200.0 * blocks[j] as f64 / total as f64);
    }
}
