//! simast <design> <js|min|ts|tsx|dts> <paths>: under `bpsim`, instructions and mispredicted branches of the parse stage. Every EVERY-th file.
#[path = "../../request.rs"]
mod request;
#[path = "../../../../ast/bench/src/designs.rs"]
mod designs;
#[path = "../../../../ast/bench/src/input.rs"]
#[allow(dead_code)]
mod input;
use input::{File, Lang};
use request::{env, request};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut design = designs::all().into_iter().find(|d| d.name() == a[0]).expect("a design");
    let (lang, minified) = match &a[1][..] { "js" => (Lang::Js, false), "min" => (Lang::Js, true), "ts" => (Lang::Ts, false), "tsx" => (Lang::Tsx, false), _ => (Lang::Dts, false) };
    let list: Vec<String> = input::collect(&a[2..]).into_iter().filter(|f| Lang::of(f) == Some(lang)).collect();
    let (mut tokens, mut pad, mut arena) = (oxc_lexer::Tokens::new(), Vec::new(), oxc_allocator::Allocator::default());
    let (mut n, mut count, mut refused, mut bytes) = (0, 0, 0, 0);
    for path in list.iter().step_by(env("EVERY", 1)) {
        let Some(f) = File::load(path) else { continue };
        if f.minified != minified { continue }
        request(1, 0);
        f.lex(&mut tokens);
        request(0, 0);
        arena.reset();
        // What the clock of `ast-bench` sees, too: the parser's own copy of the kinds is a part of its work.
        request(2, 0);
        // SAFETY: the file has zeros at its end, and these are its tokens.
        let input = unsafe { ast_common::Input::new(f.text(), &arena, &tokens, f.source_type, &mut pad) };
        let k = input.n;
        let ok = std::hint::black_box(&design.parse(&input)).is_ok();
        request(0, 0);
        refused += !ok as usize;
        request(9, k as u64);
        (n, count, bytes) = (n + k, count + 1, bytes + arena.used_bytes());
    }
    println!("{count} files, {n} tokens, {refused} refused, {:.1} bytes of arena per token", bytes as f64 / n as f64);
}
