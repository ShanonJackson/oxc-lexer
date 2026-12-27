//! How often the tokens that need care occur, per 1000 tokens.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::prep::Prep;
use lab::tape::{lex, pad_kinds, tape};
use lab::vpa::classes as c;
fn main() {
    let mut n = 0;
    let mut count = std::collections::BTreeMap::<&str, usize>::new();
    let mut prep = Prep::default();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = oxc_lexer::Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if prep.run(&t).is_err() { continue }
        n += t.n;
        for i in 0..t.n {
            let x = t.kinds[i];
            let p = if i > 0 { t.kinds[i - 1] } else { k::Semi };
            let q = t.kinds[i + 1];
            let mut add = |s: &'static str| *count.entry(s).or_default() += 1;
            if x == k::Lt { add("<") }
            if x == k::Lt && lab::angles::operand(p) { add("< behind operand") }
            if x == k::Question { add("?") }
            if x == k::Question && matches!(q, k::LParen | k::Lt) { add("? ( or ? <") }
            if x == k::KwCase { add("case") }
            if x == k::Colon { add(":") }
            if x == k::Colon && p == k::RParen { add(") :") }
            if x == k::Bang { add("!") }
            if x == k::LBracket { add("[") }
            if x == k::LBracket && lab::prep::OPERAND[p as usize] { add("[ behind operand") }
            if x == k::Arrow { add("=>") }
            if x == k::Arrow && p == k::RParen { add(") =>") }
            if x >= k::KwAbstract { add("ts word") }
            if matches!(x, k::KwType | k::KwInterface | k::KwNamespace | k::KwModule | k::KwGlobal | k::KwDeclare | k::KwAbstract | k::KwPublic | k::KwPrivate | k::KwProtected | k::KwOverride | k::KwAccessor | k::KwOut | k::KwReadonly | k::KwKeyof | k::KwUnique | k::KwInfer | k::KwImplements | k::KwIs | k::KwAsserts | k::KwUsing) { add("ts word that matters") }
            if x == k::KwReadonly { add("readonly") }
            if x == k::KwType { add("type") }
            if matches!(x, k::KwAs | k::KwSatisfies) { add("as") }
            if prep.class[i] == c::ASOF { add("as T") }
            if prep.class[i] == c::RTO { add("return type") }
            if x >= k::KwBreak && matches!(q, k::Colon) { add("word :") }
            if (c::RETURN..=c::FROM).contains(&prep.class[i]) { add("line sensitive") }
            if x == k::JsxLt { add("jsx") }
        }
    }
    println!("{n} tokens");
    for (s, x) in count { println!("{s:<22} {:6.2}", x as f64 * 1000.0 / n as f64); }
}
