//! What waits for the end of the file in `Skel7`: count, roles, distances.
use lab::input::{collect, load};
use lab::roles as r;
use lab::skel7::Skel7;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut tokens = Tokens::new();
    let mut p = Skel7::default();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if p.parse(&t, &mut o).is_err() || t.n < 50_000 {
            continue;
        }
        let list = p.waiting();
        let mut by = std::collections::BTreeMap::new();
        for &i in list {
            let i = i as usize;
            let role = r::NAMES[lab::gen6::NORM6[o.role[i] as usize] as usize];
            let d = o.link[i] as usize - i;
            let e = by.entry(role).or_insert((0usize, 0usize, 0usize));
            e.0 += 1;
            e.1 += (d < 4096) as usize;
            e.2 += (d >= 65536) as usize;
        }
        println!("{:<28} {:>8} tokens, {} waiting; role: (count, nearer than 4096, farther than 65536) {by:?}", path.rsplit('/').next().unwrap(), t.n, list.len());
    }
}
