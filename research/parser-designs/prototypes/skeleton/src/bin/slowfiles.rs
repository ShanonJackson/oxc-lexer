//! Files that leave the fast path of `Skel7`, with the first pair that sends them there.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::skel7::Skel7;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut p = Skel7::default();
    let mut tokens = Tokens::new();
    let (mut files, mut all, mut count) = (0, 0, 0);
    let mut most = Vec::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        let before = p.slow;
        let ok = p.parse(&t, &mut out).is_ok();
        files += 1;
        all += t.n;
        most.push((p.steps() as f64 / (t.n + 250) as f64, t.n, path.split("/x/").last().unwrap().to_string()));
        if p.slow > before {
            count += t.n;
            let odd = (1..t.n).find(|&i| {
                let (a, b) = (t.kinds[i - 1], t.kinds[i]);
                let word = (k::KwBreak..k::KwLet).contains(&a);
                matches!(b, k::IdentEscaped | k::PrivateIdentEscaped | k::StringCooked | k::KwAccessor | k::KwUsing)
                    || matches!(b, k::TemplateNoSubCooked | k::TemplateHeadCooked | k::TemplateMiddleCooked | k::TemplateTailCooked | k::Decimal | k::Float | k::Binary | k::Octal | k::Hex)
                    || matches!(a, k::Dot | k::OptionalChain) && b >= 128
                    || word && b == k::Eq
                    || matches!(a, k::KwLet | k::KwVar | k::KwConst) && !matches!(b, k::Ident | k::LBrace | k::LBracket | k::KwOf | k::KwFrom | k::KwAs | k::KwStatic | k::KwAsync | k::Colon)
                    || a == k::KwClass && matches!(b, k::Semi | k::LParen | k::RBrace)
            });
            let i = odd.unwrap_or(0);
            println!("{} tokens, accepted {ok}, odd at {odd:?}: {} | {}", t.n, (i.saturating_sub(3)..(i + 3).min(t.n)).map(|j| t.text(j).chars().take(16).collect::<String>()).collect::<Vec<_>>().join(" "), path.split("/x/").last().unwrap());
        }
    }
    most.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (r, n, f) in most.iter().take(8) {
        println!("  {r:.3} budgeted steps per token (+250), {n} tokens: {f}");
    }
    println!("{files} files, {all} tokens; in slow mode {} files with {count} tokens", p.slow);
}
