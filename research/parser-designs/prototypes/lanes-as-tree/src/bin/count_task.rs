//! `count_task <task> <file>`: ten runs of one task inside `measured`, for callgrind. Prints the token count.
use lab::input::load;
use lab::oracle::{fix_module, parse, text};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::tasks::{Run, tasks};
use lab::{v4, view};
use oxc_allocator::Allocator;
use oxc_lexer::Tokens;
use oxc_semantic::SemanticBuilder;

#[unsafe(no_mangle)]
#[inline(never)]
extern "C" fn measured(f: &mut dyn FnMut() -> u64) -> u64 {
    let mut x = 0;
    for _ in 0..10 {
        x = std::hint::black_box(f());
    }
    x
}

fn main() {
    let v: Vec<String> = std::env::args().collect();
    let mut input = load(&v[2]);
    fix_module(&mut input);
    let mut tokens = Tokens::new();
    lex(&input, &mut tokens);
    let pad = pad_kinds(&tokens);
    let t = tape(&input, &tokens, &pad);
    println!("{}", t.n);
    let mut task = tasks().into_iter().find(|t| t.name == v[1]).expect("unknown task");
    let mut out = Out::with_len(t.n);
    let (mut p, mut p4) = (view::Reader::default(), v4::view::Reader::default());
    match &mut task.run {
        Run::Ast(f) => {
            let alloc = Allocator::default();
            let program = parse(&alloc, text(&input).unwrap(), input.module).unwrap();
            measured(&mut || f(&program));
        }
        Run::Nodes(f) => {
            let alloc = Allocator::default();
            let program = parse(&alloc, text(&input).unwrap(), input.module).unwrap();
            let semantic = SemanticBuilder::new().with_build_nodes(true).build(&program).semantic;
            measured(&mut || f(&semantic));
        }
        Run::Links(f) => {
            assert!(p.parse(&t, &mut out));
            // SAFETY: the tokens and the output of this parse.
            let a = unsafe { p.ast(&t, &out) };
            measured(&mut || f(&a, &tokens));
        }
        Run::Spans(f) => {
            assert!(p4.parse(&t, &mut out));
            // SAFETY: as above.
            let a = unsafe { p4.ast(&t, &out) };
            measured(&mut || f(&a, &tokens));
        }
        Run::Parse(p) => {
            measured(&mut || p.parse(&t, &mut out) as u64);
        }
    }
}
