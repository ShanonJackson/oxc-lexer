//! Runs tasks over one file again and again: what is left when the branch predictor knows the file
//! and everything is in the cache. Only for understanding, never a headline. `looped <task prefix,...> <file>...`
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::load;
use lab::oracle::{fix_module, parse, text};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::tasks::{Run, tasks};
use lab::{v4, view};
use oxc_allocator::Allocator;
use oxc_lexer::Tokens;
fn main() {
    pin(3);
    let ratio = core_per_tsc();
    let v: Vec<String> = std::env::args().collect();
    let which: Vec<&str> = v[1].split(',').collect();
    for path in &v[2..] {
        let mut input = load(path);
        fix_module(&mut input);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let alloc = Allocator::default();
        let program = parse(&alloc, text(&input).unwrap(), input.module).unwrap();
        let mut out = Out::with_len(t.n);
        let (mut p, mut p4) = (view::Reader::default(), v4::view::Reader::default());
        assert!(p.parse(&t, &mut out));
        // SAFETY: the tokens and the output of this parse.
        let a = unsafe { p.ast(&t, &out).keep(&t) };
        assert!(p4.parse(&t, &mut out));
        // SAFETY: as above.
        let b = unsafe { p4.ast(&t, &out).keep(&t) };
        println!("{path}: {} tokens", t.n);
        for mut task in tasks() {
            if !which.iter().any(|w| task.name.starts_with(w)) {
                continue;
            }
            let runs = (3_000_000 / t.n).clamp(8, 1000);
            let mut times = Vec::new();
            for _ in 0..runs {
                let t0 = tick();
                std::hint::black_box(match &mut task.run {
                    Run::Ast(f) => f(&program),
                    Run::Links(f) => f(&a, &tokens),
                    Run::Spans(f) => f(&b, &tokens),
                    Run::Parse(p) => p.parse(&t, &mut out) as u64,
                    Run::Nodes(_) => unimplemented!("needs oxc_semantic"),
                });
                times.push(tick() - t0);
            }
            let first = times[0];
            times.sort();
            let per = |x: u64| x as f64 * ratio / t.n as f64;
            println!("   {:<32} first {:>7.2}  median {:>7.2}  min {:>7.2}", task.name, per(first), per(times[runs / 2]), per(times[0]));
        }
    }
}
