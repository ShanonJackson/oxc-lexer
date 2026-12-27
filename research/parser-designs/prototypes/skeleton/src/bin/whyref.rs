//! Why `Skel7` gives a file back, counted by reason: `whyref <files or directories>`.
use lab::input::{collect, load};
use lab::skel7::{Skel7, Stop};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut p = Skel7::default();
    let mut tokens = Tokens::new();
    let mut seen: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if let Err(Stop::Fallback(at, why)) = p.parse(&t, &mut out) {
            let at = (at as usize).min(t.n.saturating_sub(1));
            let line = t.src[..t.spans[at].start as usize].iter().filter(|&&c| c == b'\n').count() + 1;
            let text: Vec<_> = (at.saturating_sub(5)..(at + 4).min(t.n)).map(|j| t.text(j).chars().take(12).collect::<String>()).collect();
            let ok = lab::rd::parse(&t, &mut out).is_ok();
            seen.entry(why).or_default().push(format!("{}:{line} {} {}", path.split("/x/").last().unwrap(), text.join(" "), if ok { "" } else { "(rd, too)" }));
        }
    }
    for (why, v) in seen {
        println!("{:5} {why}", v.len());
        for l in v.iter().step_by((v.len() / 6).max(1)).take(7) {
            println!("        {}", l.chars().take(170).collect::<String>());
        }
    }
}
