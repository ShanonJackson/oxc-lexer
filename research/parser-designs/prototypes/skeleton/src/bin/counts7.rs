//! Per 1000 tokens, how often v7 calls its rare handlers. Build with `--features count`.
use lab::gen6::c6;
use lab::input::{collect, load};
use lab::skel7::{COUNTS, Skel7};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    lab::clock::pin(3);
    let mut tokens = Tokens::new();
    let mut p = Skel7::default();
    let mut total = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        total += t.n;
        let _ = p.parse(&t, &mut o);
    }
    let kw = |c: u8| 128 + c as usize;
    let names = [(48, "R_CLASS"), (49, "R_COMMA"), (50, "R_NSTAR"), (51, "R_STAR"), (52, "R_KW"), (53, "R_TGT_ARR"), (54, "R_TGT_OBJ"), (55, "R_FORHEAD"), (56, "R_KWNAME"), (57, "R_GETSET"), (58, "R_CASE"), (59, "R_GEN"), (60, "R_SWFN"),
        (kw(c6::DO), "do"), (kw(c6::ASYNC), "async"), (kw(c6::STATIC), "static"), (kw(c6::IMPORT), "import"), (kw(c6::EXPORT), "export"), (kw(c6::DEFAULT), "default"), (kw(c6::AWAIT), "await"), (kw(c6::YIELD), "yield")];
    let mut v: Vec<(f64, &str)> = names.iter().map(|&(i, n)| (COUNTS[i].load(std::sync::atomic::Ordering::Relaxed) as f64 * 1000.0 / total as f64, n)).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    let ratio = lab::clock::core_per_tsc();
    let load = |i: usize| COUNTS[i].load(std::sync::atomic::Ordering::Relaxed) as f64;
    println!("closers {:.3} cycles per token", load(500) * ratio / total as f64);
    let mut time: Vec<(f64, f64, &str)> = names.iter().map(|&(i, n)| {
        let at = if i < 128 { 256 + 128 + i } else { 256 + i - 128 };
        (load(at) * ratio / total as f64, load(at) * ratio / load(i).max(1.0), n)
    }).collect();
    time.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("handlers {:.3} cycles per token: {}", time.iter().map(|x| x.0).sum::<f64>(), time.iter().take(12).map(|(f, e, n)| format!("{n} {f:.3} ({e:.0} each)")).collect::<Vec<_>>().join(", "));
    let per = |i: usize| load(i) * 1000.0 / total as f64;
    println!("per 1000 tokens: commas {:.2}, windows beyond the first {:.2}; far operators {:.2}, far closers {:.2}; marks: new {:.2} prefix {:.2} return {:.2} throw {:.2} other {:.2}, entries sorted {:.2}", per(601), per(600), per(620), per(621), per(630), per(631), per(632), per(633), per(634), per(640));
    println!("gaps without a line break (on one line) {:.2}, with one {:.2}", per(615), per(616));
    println!("gaps {:.2}: label colons {:.2}, tagged {:.2}, after ++ {:.2}, after a key {:.2}", per(610), per(611), per(612), per(613), per(614));
    let mut by: Vec<(f64, usize)> = (0..256).map(|c| (per(700 + c), c)).filter(|x| x.0 > 0.004).collect();
    by.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("  other gaps by class: {by:.2?}");
    println!("{total} tokens, {:.2} rare events per 1000: {}", v.iter().map(|x| x.0).sum::<f64>(), v.iter().filter(|x| x.0 >= 0.005).map(|(f, n)| format!("{n} {f:.2}")).collect::<Vec<_>>().join(", "));
}
