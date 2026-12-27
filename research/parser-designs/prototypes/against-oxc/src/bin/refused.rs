//! `refused <file or directory>...`: files `rd` refuses under the module guess of `load`, and whether the
//! other guess would have been right.
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens as Tokens2;
fn main() {
    for path in collect(std::env::args().skip(1)) {
        let mut ok = [false; 2];
        let guess = load(&path).module;
        for (at, m) in [guess, !guess].into_iter().enumerate() {
            let mut input = load(&path);
            input.module = m;
            let mut tokens = Tokens2::new();
            lex(&input, &mut tokens);
            let pad = pad_kinds(&tokens);
            let t = tape(&input, &tokens, &pad);
            let mut out = Out::with_len(t.n);
            ok[at] = lab::rd::parse(&t, &mut out).is_ok();
        }
        if !ok[0] {
            println!("{path}: guessed {}, the other guess {}", if guess { "module" } else { "script" }, if ok[1] { "FITS" } else { "does not fit either" });
        }
    }
}
