//! `why <parser> <files>`: where a parser of this folder refuses a file.
use lab::input::load;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap();
    for f in args {
        let input = load(&f);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut z = Out::with_len(t.n);
        let r = match name.as_str() {
            "ra" => lab::ra::Ra::default().parse(&t, &mut z),
            "rz" => lab::rz::Rz::default().parse(&t, &mut z),
            "rk" => lab::rk::Rk::default().parse(&t, &mut z),
            "rj" => lab::rj::Rj::default().parse(&t, &mut z),
            "rp" => lab::rp::Rp::default().parse(&t, &mut z),
            "rb" => lab::rb::Rb::default().parse(&t, &mut z),
            _ => panic!(),
        };
        match r {
            Ok(()) => println!("{f}: accepted"),
            Err(p) => {
                let a = t.spans[p.saturating_sub(12)].start as usize;
                let b = t.spans[p].start as usize;
                let e = t.spans[(p + 8).min(t.n - 1)].end as usize;
                println!("{f}: token {p} of {}: {} <<HERE>> {}", t.n, String::from_utf8_lossy(&t.src[a..b]), String::from_utf8_lossy(&t.src[b..e]));
            }
        }
    }
}
