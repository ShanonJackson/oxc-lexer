//! A number per file over all lanes of the tape with spans, to compare two versions of the parser:
//! `digest <file or directory>...`
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::v4::view::Reader;
use oxc_lexer::Tokens;
use std::hash::{DefaultHasher, Hash, Hasher};

fn main() {
    let (mut out, mut p, mut tokens) = (Out::with_len(0), Reader::default(), Tokens::new());
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if out.role.len() < t.n + 64 {
            out = Out::with_len(t.n);
        }
        if !p.parse(&t, &mut out) {
            println!("{path} refused");
            continue;
        }
        // SAFETY: the lanes of this parse.
        let a = unsafe { p.ast(&t, &out) };
        let mut h = DefaultHasher::new();
        (&a.raw[..a.n], &a.frames[..a.n + 1], &a.levels[..a.n], &a.near[..a.n], a.far.mask, a.far.rank, a.far.to).hash(&mut h);
        println!("{path} {} {:016x}", a.n, h.finish());
    }
}
