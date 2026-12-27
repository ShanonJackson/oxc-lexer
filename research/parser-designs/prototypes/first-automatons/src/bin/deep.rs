//! Greatest bracket depth per file, `? :` and `case :` included: `deep <file or directory>...`
use lab::input::{collect, load};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
fn main() {
    let mut all = Vec::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = oxc_lexer::Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if lab::rd::parse(&t, &mut o).is_err() {
            continue;
        }
        let (mut d, mut most, mut plain, mut most_plain) = (0i32, 0, 0i32, 0);
        let mut cases = Vec::new();
        for i in 0..t.n {
            use lab::kinds as k;
            let x = t.kinds[i];
            let open = matches!(x, k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked);
            let shut = matches!(x, k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked);
            let r = NORM[o.role[i] as usize];
            if r == CASE || r == DEFAULT_CASE { cases.push(r) }
            plain += open as i32 - shut as i32;
            d += (open || r == COND_Q || r == CASE) as i32 - (shut || r == COND_C || r == CASE_COLON && cases.pop() == Some(CASE)) as i32;
            most = most.max(d);
            most_plain = most_plain.max(plain);
        }
        assert_eq!(d, 0, "{path}");
        all.push((most, most_plain, path));
    }
    all.sort();
    for x in all.iter().rev().take(8) {
        println!("{} ({} without ? and case) {}", x.0, x.1, x.2);
    }
    println!("{} files, {} deeper than 64, {} deeper than 200", all.len(), all.iter().filter(|x| x.0 > 64).count(), all.iter().filter(|x| x.0 > 200).count());
}
