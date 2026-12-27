//! Where `rh` refuses a file that `rd` accepts, with the text around.
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut rh = lab::rh::Rh::default();
    let mut tokens = Tokens::new();
    for f in collect(std::env::args().skip(1)) {
        let input = load(&f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut z = Out::with_len(t.n);
        if let Err(i) = rh.parse(&t, &mut z) {
            let i = i.min(t.n);
            let text: Vec<_> = (i.saturating_sub(14)..(i + 9).min(t.n))
                .map(|j| if j == i { format!("»{}«", t.text(j).chars().take(20).collect::<String>()) } else { t.text(j).chars().take(12).collect() })
                .collect();
            println!("{f} {i}: {}", text.join(" "));
        }
    }
}
