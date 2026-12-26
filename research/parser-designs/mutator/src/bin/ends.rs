//! `ends <u> <v> <w> <x> <y>`: u v^k w x^k y for growing k: the time to parse it, and the time to ask for the end of every token that has one.
use joined::lean::Nodes as _;
use automaton::lean::Nodes as _;
use automaton::tape::{Out, Tape};
use oxc_lexer::{LexOptions, Lexer, PAD, TokenKind, Tokens};
use std::time::Instant;
fn best(times: usize, mut f: impl FnMut()) -> f64 {
    (0..times).map(|_| { let t = Instant::now(); f(); t.elapsed().as_nanos() as f64 / 1000.0 }).fold(f64::MAX, f64::min)
}
fn main() {
    let a: Vec<String> = std::env::args().map(|s| s.replace("\\n", "\n")).collect();
    let (mut lexer, mut tokens) = (Lexer::new(), Tokens::new());
    println!("{:>8} {:>8} | {:>24} | {:>24} | {:>24} | {:>24}   microseconds: parse, all ends", "levels", "tokens", "descent-ts", "automaton", "single", "joined");
    for k in std::env::var("K").map_or(vec![40, 160, 640, 2560, 10240], |v| v.split(',').map(|x| x.parse().unwrap()).collect::<Vec<usize>>()) {
        let text = format!("{}{}{}{}{}", a[1], a[2].repeat(k), a[3], a[4].repeat(k), a[5]);
        let mut bytes = text.clone().into_bytes();
        bytes.resize(text.len() + PAD, 0);
        lexer.lex(&bytes, text.len(), LexOptions { source_type_module: true, ts: false, jsx: false, ..Default::default() }, &mut tokens);
        assert!(tokens.diagnostics().is_empty());
        let n = tokens.token_count();
        let mut pad = vec![TokenKind::Semi as u8; 64];
        pad.extend(tokens.kinds()[..n].iter().map(|&k| k as u8));
        pad.resize(n + 64 + 128, TokenKind::Eof as u8);
        // SAFETY: TokenKind is repr(u8).
        let kinds = unsafe { std::slice::from_raw_parts(tokens.kinds().as_ptr().cast::<u8>(), tokens.kinds().len()) };
        let t = Tape { kinds, spans: tokens.spans(), src: &bytes, n, module: true, ts: false, jsx: false, pad: &pad, eofs: &[] };
        let mut own = Vec::new();
        joined::tape::renumber(&pad, &mut own);
        let j = joined::tape::Tape { kinds, spans: tokens.spans(), src: &bytes, n, module: true, pad: &pad, own: &own };
        let runs = if k > 2000 { 3 } else { 20 };
        print!("{k:>8} {n:>8}");
        let mut say = |ok: bool, p: f64, e: f64| print!(" | {:>10.0} {:>10.0} {}", p, e, if ok { " " } else { "x" });
        {
            let mut out = Out::with_len(n);
            let mut ok = false;
            let p = best(runs, || ok = automaton::rdt::parse(&t, &mut out).is_ok());
            let mut sum = 0usize;
            let e = best(runs, || sum += out.link[..n].iter().map(|&l| l as usize).sum::<usize>());
            std::hint::black_box(sum);
            say(ok, p, e);
        }
        {
            let mut out = Out::with_len(n);
            let mut m = automaton::engine::Engine::default();
            m.reserve(n);
            let mut ok = false;
            let p = best(runs, || ok = m.parse_all(&t, &mut out).is_ok());
            let mut sum = 0usize;
            let e = if ok { let ast = m.ast(&t, out.role.as_ptr()); best(runs, || for i in 0..n { if automaton::roles::HAS_LINK[automaton::roles::norm(out.role[i]) as usize] { sum += ast.full_link(i) } }) } else { 0.0 };
            std::hint::black_box(sum);
            say(ok && !m.fell_back, p, e);
        }
        {
            let mut out = joined::tape::Out::with_len(n);
            let mut m = joined::pda::auto::Pda::default();
            m.reserve(n);
            let mut ok = false;
            let p = best(runs, || ok = m.parse(&j, &mut out).is_ok());
            let mut sum = 0usize;
            let e = if ok { let ast = m.ast(&j, out.role.as_ptr()); best(runs, || for i in 0..n { if joined::roles::HAS_LINK[joined::roles::NORM[out.role[i] as usize] as usize] { sum += ast.full_link(i) } }) } else { 0.0 };
            std::hint::black_box(sum);
            say(ok, p, e);
        }
        {
            let mut out = joined::tape::Out::with_len(n);
            let mut m = joined::jl::auto::Jl::default();
            m.reserve(n);
            let mut ok = false;
            let p = best(runs, || ok = m.parse(&j, &mut out).is_ok());
            let mut sum = 0usize;
            let e = if ok {
                let view = m.view(&j);
                view.expand(&mut out, 0, n);
                best(runs, || for i in 0..n { if joined::roles::HAS_LINK[joined::roles::NORM[out.role[i] as usize] as usize] { sum += view.full_link(i) } })
            } else { 0.0 };
            std::hint::black_box(sum);
            say(ok, p, e);
        }
        println!();
    }
}
