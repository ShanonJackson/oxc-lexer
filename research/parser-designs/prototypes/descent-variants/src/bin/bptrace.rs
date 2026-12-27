//! `bptrace <parser> <file or directory>...`: lexes and parses every EVERY-th file once, for the Valgrind tool
//! `bpsim`. The lexer runs between parses with the branch models on but not counting (noise), parses are counted.
use lab::input::{collect, load};
use lab::parsers::all;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::arch::asm;

/// Valgrind client request; does nothing outside Valgrind.
#[inline(never)]
fn request(a: u64, b: u64) {
    let args: [u64; 6] = [0x4250_0000, a, b, 0, 0, 0];
    unsafe {
        asm!(
            "rol rdi, 3", "rol rdi, 13", "rol rdi, 61", "rol rdi, 51",
            "xchg rbx, rbx",
            in("rax") args.as_ptr(), inout("rdx") 0u64 => _, options(nostack)
        );
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    let every = env("EVERY", 1);
    let reps = env("REPS", 1);
    let mut p = all().into_iter().find(|p| p.name() == a[1]).expect("unknown parser");
    let files = collect(a[2..].iter().cloned());
    let mut tokens = Tokens::new();
    let mut out = Out::with_len(1 << 21);
    p.reserve(1 << 21);
    let mut total = 0;
    for f in files.iter().skip(env("SKIP", 0)).step_by(every) {
        let input = load(f);
        request(1, 0);
        lex(&input, &mut tokens);
        request(0, 0);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < 8 {
            continue;
        }
        for r in 0..reps {
            request(if r + 1 == reps { 2 } else { 1 }, 0);
            std::hint::black_box(p.parse(&t, &mut out));
            request(0, 0);
        }
        request(9, t.n as u64);
        total += t.n;
    }
    println!("{} files, {total} tokens", files.len().div_ceil(every));
}
