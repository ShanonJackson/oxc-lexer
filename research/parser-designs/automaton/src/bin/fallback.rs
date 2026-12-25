//! Checks that recursive descent, where it has to stand in for the automaton, leaves the very same lanes:
//! `fallback <file or directory>...`
use automaton::input::{collect, load};
use automaton::roles::NAMES;
use automaton::tape::{Out, lex, pad_kinds, tape};
fn main() {
    let mut p = automaton::engine::Engine::default();
    let (mut same, mut fell, mut refused, mut bad) = (0, 0, 0, 0);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = oxc_lexer::Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if p.parse_all(&t, &mut o).is_err() {
            refused += 1;
            continue;
        }
        if p.fell_back {
            fell += 1;
            continue;
        }
        let a = p.snapshot(&o, t.n);
        let mut o = Out::with_len(t.n);
        p.fall_back(&t, &mut o).expect("recursive descent refuses what the automaton accepts");
        let b = p.snapshot(&o, t.n);
        let mut ok = true;
        for (lane, name) in ["role", "depth", "key", "span"].iter().enumerate() {
            if let Some(i) = (0..t.n).find(|&i| a[lane][i] != b[lane][i]) {
                ok = false;
                if bad < 12 {
                    let near: Vec<_> = (i.saturating_sub(6)..(i + 5).min(t.n)).map(|j| if j == i { format!(">>{}<<", t.text(j)) } else { t.text(j).to_string() }).collect();
                    println!("{path} token {i}: {name} {} / {} ({} / {}) {}", a[lane][i], b[lane][i], NAMES[a[0][i] as usize], NAMES[b[0][i] as usize], near.join(" ").chars().take(200).collect::<String>());
                }
            }
        }
        same += ok as usize;
        bad += !ok as usize;
    }
    println!("same lanes {same}, different {bad}; only by recursive descent {fell}, refused {refused}");
}
