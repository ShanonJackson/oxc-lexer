//! `hash <file>...`: one line per file with a hash of its tree, or the token at which it is refused. The program of the same name in the lab does
//! the same with plain recursive descent, so that `diff` compares two builds. WIDEST=16 or 0 limits the vectors of the first pass.
use oxc_lexer::{LexOptions, Lexer, PAD, Tokens};
use threaded::roles::{HAS_LINK, NORM};
use threaded::tail::Tail;
use threaded::tape::{Out, Tape};

fn main() {
    let mut parser = Tail::default();
    if let Ok(widest) = std::env::var("WIDEST") {
        parser.widest = widest.parse().unwrap();
    }
    let mut out = Out::default();
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        // `module` or `script`, then the path
        let (goal, path) = line.split_once(' ').unwrap();
        let mut src = std::fs::read(path).unwrap();
        let len = src.len();
        src.resize(len + PAD, 0);
        let mut tokens = Tokens::new();
        let module = goal == "module";
        Lexer::new().lex(&src, len, LexOptions { source_type_module: module, ..Default::default() }, &mut tokens);
        let tape = Tape::new(&src, &tokens, module);
        match parser.parse(&tape, &mut out) {
            Err(_) => println!("refused {path}"),
            Ok(()) => {
                let mut h = 0xCBF2_9CE4_8422_2325u64;
                for i in 0..tape.n {
                    let role = NORM[out.roles()[i] as usize];
                    let link = if HAS_LINK[role as usize] { out.links()[i] } else { 0 };
                    h = (h ^ (role as u64 | (link as u64) << 8)).wrapping_mul(0x100_0000_01B3);
                }
                println!("{h:016x} {path}");
            }
        }
    }
}
