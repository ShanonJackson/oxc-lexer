//! `worst <parser> <file or directory>...`: cycles per token of recursive descent and of the parser, with
//! recursive descent behind it where it gives a file back, for each file on its own. Median of 9 paired runs.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::parsers::all;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    pin(3);
    let ratio = core_per_tsc();
    let a: Vec<String> = std::env::args().collect();
    let mut p = all().into_iter().find(|p| p.name() == a[1]).expect("unknown parser");
    let mut tokens = Tokens::new();
    let mut lines = Vec::new();
    for f in collect(a[2..].iter().cloned()) {
        let input = load(&f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n == 0 {
            continue;
        }
        let mut out = Out::with_len(t.n);
        let (mut rd, mut own) = (Vec::new(), Vec::new());
        let (mut back, mut valid) = (false, true);
        for _ in 0..9 {
            let s = tick();
            valid = lab::rd::parse(&t, &mut out).is_ok();
            let m = tick();
            back = !p.parse(&t, &mut out);
            if back {
                std::hint::black_box(lab::rd::parse(&t, &mut out).is_ok());
            }
            let e = tick();
            rd.push((m - s) as f64 * ratio / t.n as f64);
            own.push((e - m) as f64 * ratio / t.n as f64);
        }
        rd.sort_by(f64::total_cmp);
        own.sort_by(f64::total_cmp);
        lines.push((own[4] / rd[4], rd[4], own[4], back, valid, t.n, f));
    }
    lines.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("{:<22} {:>8} {:>8} {:>8} {:>7}", "file", "tokens", "rd", "parser", "speed");
    for (r, rd, own, back, valid, n, f) in lines {
        let name = f.rsplit('/').next().unwrap();
        println!("{name:<22} {n:>8} {rd:>8.2} {own:>8.2} {:>7.2}{}{}", 1.0 / r, if back { "  given back" } else { "" }, if valid { "" } else { "  (not accepted by rd)" });
    }
}
