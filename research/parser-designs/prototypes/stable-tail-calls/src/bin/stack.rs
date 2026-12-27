//! Does a parser get by with a small stack? `ONLY=<parser> stack <KB> <file or directory>...` parses every file in a thread with that much
//! stack. A parser that needs more dies with it, so run one parser per process. SEMIS=<n> adds a made-up file of n times `a;`.
use lab::input::{Input, collect, load};
use lab::parsers::all;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::{PAD, Tokens};

/// The lexer's tables hold raw pointers; the thread only reads them while this one waits.
struct Shared<T>(T);
unsafe impl<T> Sync for Shared<T> {}
impl<T> Shared<T> {
    fn get(&self) -> &T {
        &self.0
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let kb: usize = args.next().unwrap().parse().unwrap();
    let mut inputs: Vec<Input> = collect(args).iter().map(|p| load(p)).collect();
    if let Ok(n) = std::env::var("SEMIS") {
        let n: usize = n.parse().unwrap();
        for text in ["a;", "a.b;", "f(a,b);", "{a}", "a=>{};", "if(a){b}else c;", "[a,{b:c}];", "!a||b;"] {
            let mut bytes = text.repeat(n).into_bytes();
            let len = bytes.len();
            bytes.resize(len + PAD, 0);
            inputs.push(Input { name: text.into(), bytes, len, module: false });
        }
    }
    let (mut files, mut total, mut refused) = (0, 0, 0);
    let mut name = "";
    for input in inputs {
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let shared = Shared(tape(&input, &tokens, &pad));
        let done = std::thread::scope(|s| {
            std::thread::Builder::new()
                .stack_size(kb * 1024)
                .spawn_scoped(s, || {
                    let mut p = all().remove(0);
                    let t = shared.get();
                    let mut out = Out::with_len(t.n);
                    p.reserve(t.n);
                    (p.parse(t, &mut out), p.name(), t.n)
                })
                .unwrap()
                .join()
                .unwrap()
        });
        files += 1;
        refused += !done.0 as usize;
        name = done.1;
        total += done.2;
    }
    println!("{name}: {files} files, {total} tokens, {refused} refused, {kb} KB of stack are enough");
}
