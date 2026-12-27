//! Compares the vectorised classifier with the reference, token by token.
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes::CLASSES;
use lab::vpa::*;
use oxc_lexer::Tokens;
fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
    let (x, y) = (Arena::default(), Arena::default());
    let mut tokens = Tokens::new();
    let mut m = fast::Masks::default();
    let (mut files, mut total, mut bad, mut shown) = (0, 0usize, 0, 0);
    let name = |c: u8| CLASSES.iter().find(|x| x.1 == c).map_or("?", |x| x.0);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let (mut o1, mut o2) = (Out::with_len(t.n), Out::with_len(t.n));
        let a = lanes(&x, &t, &mut o1);
        let b = lanes(&y, &t, &mut o2);
        m.reserve(t.n);
        let ra = slow::classify(&t, a);
        let rb = unsafe { fast::classify(&t, b, &mut m) };
        files += 1;
        total += t.n;
        if ra.is_ok() != rb.is_ok() {
            println!("{path}: reference {ra:?}, vector {rb:?}");
            bad += 1;
            continue;
        }
        if ra.is_err() {
            continue;
        }
        let differs = (0..t.n + 100).find(|&i| unsafe { *a.c.add(i) != *b.c.add(i) || *a.d.add(i) != *b.d.add(i) });
        if let Some(i) = differs {
            bad += 1;
            shown += 1;
            if shown <= show {
                let text: Vec<String> = (i.saturating_sub(6)..(i + 5).min(t.n)).map(|j| if j == i { format!(">>{}<<", t.text(j)) } else { t.text(j).chars().take(14).collect() }).collect();
                unsafe { println!("{path} token {i}: class {} / {}, depth {} / {}: {}", name(*a.c.add(i)), name(*b.c.add(i)), *a.d.add(i), *b.d.add(i), text.join(" ")) };
            }
        }
    }
    println!("{files} files, {total} tokens, {bad} files differ");
}
