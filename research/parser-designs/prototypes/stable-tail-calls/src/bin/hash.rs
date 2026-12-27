//! `hash <file or directory>...`: a hash of the tree per file, by the first parser of ONLY. LIST=1 prints `module <path>` or `script <path>` instead,
//! which is what the program of the same name in `final` reads.
use lab::input::{collect, load};
use lab::parsers::all;
use lab::roles::{HAS_LINK, NORM};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    let mut p = all().remove(0);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        if std::env::var_os("LIST").is_some() {
            println!("{} {path}", if input.module { "module" } else { "script" });
            continue;
        }
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if !p.parse(&t, &mut out) {
            println!("refused {path}");
            continue;
        }
        let mut h = 0xCBF2_9CE4_8422_2325u64;
        for i in 0..t.n {
            let role = NORM[p.meaning()[out.role[i] as usize] as usize];
            let link = if HAS_LINK[role as usize] { out.link[i] } else { 0 };
            h = (h ^ (role as u64 | (link as u64) << 8)).wrapping_mul(0x100_0000_01B3);
        }
        println!("{h:016x} {path}");
    }
}
