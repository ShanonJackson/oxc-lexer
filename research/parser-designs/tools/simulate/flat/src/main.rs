//! simflat <design> <js|min|ts|tsx|dts> <paths>: the same as `simast` for the designs that write the flat tree
#[path = "../../request.rs"]
mod request;
#[path = "../../../../bench/src/designs.rs"]
#[allow(dead_code)]
mod designs;
#[path = "../../../../bench/src/input.rs"]
#[allow(dead_code)]
mod input;
use input::{File, Lang, View};
use request::{env, request};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut design = designs::all().into_iter().map(|f| f()).find(|d| d.name() == a[0]).expect("a design");
    let (lang, minified) = match &a[1][..] { "js" => (Lang::Js, false), "min" => (Lang::Js, true), "ts" => (Lang::Ts, false), "tsx" => (Lang::Tsx, false), _ => (Lang::Dts, false) };
    let list: Vec<String> = input::collect(&a[2..]).into_iter().filter(|f| Lang::of(f) == Some(lang)).collect();
    let (mut tokens, mut pad) = (oxc_lexer::Tokens::new(), Vec::new());
    let (mut n, mut count, mut refused, mut back) = (0, 0, 0, 0);
    design.reserve(4_000_000);
    for path in list.iter().step_by(env("EVERY", 1)) {
        let Some(f) = File::load(path) else { continue };
        if f.minified != minified { continue }
        request(1, 0);
        f.lex(&mut tokens);
        request(0, 0);
        request(2, 0);
        let v = View::file(&f, &tokens, &mut pad);
        let k = v.n;
        let ok = design.run(v);
        request(0, 0);
        refused += !ok as usize;
        back += design.fell_back() as usize;
        request(9, k as u64);
        (n, count) = (n + k, count + 1);
    }
    println!("{count} files, {n} tokens, {refused} refused, {back} fell back");
}
