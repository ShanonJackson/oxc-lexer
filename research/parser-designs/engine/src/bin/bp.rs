//! `bp <parser> <paths>` under the Valgrind tool `bpsim`: lexes and parses every EVERY-th file once, as `project` does, and
//! counts the branches of the parser alone. The models of the predictor see the lexer's as well.
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::arch::asm;

/// Valgrind client request; does nothing outside of Valgrind.
#[inline(never)]
fn request(a: u64, b: u64) {
    let args: [u64; 6] = [0x4250_0000, a, b, 0, 0, 0];
    // SAFETY: these rotations cancel each other.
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
    let env = |name: &str, or: usize| std::env::var(name).ok().and_then(|x| x.parse().ok()).unwrap_or(or);
    let sizes = env("MIN_BYTES", 0)..=env("MAX_BYTES", usize::MAX);
    let mut p = lab::parsers::all().into_iter().find(|p| p.name() == a[1]).expect("a parser");
    p.reserve(1 << 21);
    let mut out = Out::with_len(1 << 21);
    let mut tokens = Tokens::new();
    let (mut n, mut count) = (0, 0);
    for f in collect(a[2..].iter().cloned()).iter().step_by(env("EVERY", 1)) {
        let input = load(f);
        if !sizes.contains(&input.len) {
            continue;
        }
        request(1, 0);
        lex(&input, &mut tokens);
        request(0, 0);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < 8 || t.n >= 1 << 21 {
            continue;
        }
        request(2, 0);
        p.parse(&t, &mut out);
        request(0, 0);
        request(9, t.n as u64);
        n += t.n;
        count += 1;
    }
    println!("{count} files, {n} tokens");
}
