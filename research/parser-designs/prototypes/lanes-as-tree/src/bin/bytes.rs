//! Memory per token of oxc's AST, from oxc_parser and from the builders. `bytes <file or directory>...`
use lab::builders::{Scratch, builders};
use lab::input::{collect, load};
use lab::oracle::{fix_module, parse, text};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_allocator::Allocator;
use oxc_lexer::Tokens;
fn main() {
    let (mut n, mut src, mut oxc, mut mine) = (0usize, 0usize, 0usize, 0usize);
    let mut alloc = Allocator::with_capacity(1 << 30);
    let mut scratch = Scratch::default();
    let mut largest = 0f64;
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        let s = text(&input).unwrap();
        alloc.reset();
        let base = alloc.used_bytes();
        if parse(&alloc, s, input.module).is_err() {
            continue;
        }
        let a = alloc.used_bytes() - base;
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        let mut p = lab::view::Reader::default();
        assert!(p.parse(&t, &mut out));
        // SAFETY: the lanes of this parse.
        let v = unsafe { p.ast(&t, &out) };
        alloc.reset();
        let base = alloc.used_bytes();
        // SAFETY: the parser has accepted the file.
        std::hint::black_box(unsafe { (builders()[0].run)(&v, &tokens, s, input.module, &alloc, &mut scratch) });
        let b = alloc.used_bytes() - base;
        n += t.n;
        src += input.len;
        oxc += a;
        mine += b;
        largest = largest.max(b as f64 / t.n as f64);
    }
    let per = |x: usize| x as f64 / n as f64;
    println!("{n} tokens; per token: source {:.2} B, oxc_parser's arena {:.2} B, the same AST without spare capacity and discarded nodes {:.2} B (largest file average {largest:.1})", per(src), per(oxc), per(mine));
}
