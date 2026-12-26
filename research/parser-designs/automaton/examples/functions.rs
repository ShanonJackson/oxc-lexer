//! From a file to its tree, and a first question to the tree: where are the functions, what are their parameters, where do they end?
//!
//! `cargo run --release --example functions <file>...`
//!
//! A node is its anchor token, and there are no pointers. `role` says what a token means, `closer` gives the last token of the bracket it opens,
//! `end` the first token behind everything that belongs to it, `find` the next comma or statement end of a bracket.
use automaton::engine::Engine;
use automaton::input::load;
use automaton::lean::Nodes;
use automaton::read::Ast;
use automaton::roles::*;
use automaton::tape::{Out, Tape, lex, pad_kinds, tape};

fn main() {
    // One engine and one set of tokens serve any number of files.
    let mut engine = Engine::default();
    let mut tokens = oxc_lexer::Tokens::new();
    for path in std::env::args().skip(1) {
        let input = load(&path);
        lex(&input, &mut tokens);
        // The kinds with room behind them: every parser here reads a little further than the last token.
        let kinds = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &kinds);
        let mut out = Out::with_len(t.n);
        // The automaton, and recursive descent for what it refuses.
        if let Err(token) = engine.parse_all(&t, &mut out) {
            println!("{path}: a syntax error at byte {}", t.spans[token.min(t.n - 1)].start);
            continue;
        }
        let ast = engine.ast(&t, out.role.as_ptr());
        println!("{path}: {} tokens", t.n);
        functions(&t, &ast);
    }
}

fn functions(t: &Tape, ast: &Ast) {
    // Visiting all nodes is a walk over the tokens: nodes come in the order of their anchors.
    for i in 0..t.n {
        // Where the parameters end, and what they are.
        let (behind, parameters) = match ast.role(i) {
            PARAMS | ARROW_PARAMS => (ast.closer(i) + 1, list(t, ast, i)),
            // `x => ..`
            ARROW if ast.role(i - 1) == BIND => (i, vec![text(t, i - 1, i)]),
            _ => continue,
        };
        // A return type goes up to the body.
        let body = if ast.role(behind) == ANNOT { ast.end(behind) } else { behind };
        let end = match ast.role(body) {
            FNBODY => ast.closer(body) + 1,
            // For a bracket `end` is its closer, for an arrow it is what stands behind the value.
            ARROW if ast.role(body + 1) == FNBODY => ast.closer(body + 1) + 1,
            ARROW => ast.end(body),
            // A signature without a body, or one in a type
            _ => continue,
        };
        println!("  ({}), {} tokens, ends at byte {}", parameters.join(" | "), end - i, t.spans[end - 1].end);
    }
}

/// What stands between the commas of the bracket that token `open` opens.
fn list<'a>(t: &Tape<'a>, ast: &Ast, open: usize) -> Vec<&'a str> {
    let close = ast.closer(open);
    let mut items = Vec::new();
    let mut from = open + 1;
    while from < close {
        // The first token of this bracket whose level is 2 or less: a comma, or the closer.
        let to = ast.find(from, ast.frame(open + 1), 2);
        items.push(text(t, from, to));
        from = to + 1;
    }
    items
}

/// The source of the tokens `from..to`.
fn text<'a>(t: &Tape<'a>, from: usize, to: usize) -> &'a str {
    std::str::from_utf8(&t.src[t.spans[from].start as usize..t.spans[to - 1].end as usize]).unwrap_or("?")
}
