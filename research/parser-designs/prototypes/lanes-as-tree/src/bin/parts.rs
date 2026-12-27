//! Checks statements built one by one against oxc_parser: those of the program and of every function body, in order, and
//! those of the program again from the last to the first. `parts <file or directory>...`
use lab::builders::Scratch;
use lab::input::{collect, load};
use lab::oracle::{fix_module, parse, text};
use lab::parts::Parts;
use lab::roles::FNBODY;
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::tree::{Body, Roles, Stmt};
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, VisitMut, walk, walk_mut};
use oxc_lexer::Tokens;
use oxc_span::ContentEq;
use oxc_syntax::scope::ScopeFlags;
use std::collections::HashMap;

/// `pure` flags come from comments, which the builder does not read.
struct Impure;
impl<'a> VisitMut<'a> for Impure {
    fn visit_call_expression(&mut self, x: &mut CallExpression<'a>) {
        x.pure = false;
        walk_mut::walk_call_expression(self, x);
    }
    fn visit_new_expression(&mut self, x: &mut NewExpression<'a>) {
        x.pure = false;
        walk_mut::walk_new_expression(self, x);
    }
    fn visit_function(&mut self, x: &mut Function<'a>, f: ScopeFlags) {
        x.pure = false;
        walk_mut::walk_function(self, x, f);
    }
    fn visit_arrow_function_expression(&mut self, x: &mut ArrowFunctionExpression<'a>) {
        x.pure = false;
        walk_mut::walk_arrow_function_expression(self, x);
    }
}
/// Function bodies by the position of their `{`.
#[derive(Default)]
struct Bodies<'a, 'p>(HashMap<u32, &'p [Statement<'a>]>);
impl<'a> Visit<'a> for Bodies<'a, '_> {
    fn visit_function_body(&mut self, x: &FunctionBody<'a>) {
        // SAFETY: the program outlives the map and is not changed.
        self.0.insert(x.span.start, unsafe { std::mem::transmute::<&[Statement<'a>], &[Statement<'a>]>(&x.statements[..]) });
        walk::walk_function_body(self, x);
    }
}

const BODIES: Roles = Roles::new(&[FNBODY]);

fn main() {
    let (mut files, mut skipped, mut bad, mut count) = (0, 0, 0, 0usize);
    let (mut alloc, mut mine) = (Allocator::default(), Allocator::default());
    let mut scratch = Scratch::default();
    let (mut out, mut p) = (Out::with_len(0), lab::view::Reader::default());
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        alloc.reset();
        mine.reset();
        let src = text(&input);
        let Some(Ok(mut want)) = src.map(|s| parse(&alloc, s, input.module)) else {
            skipped += 1;
            continue;
        };
        Impure.visit_program(&mut want);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        out.role.resize(out.role.len().max(t.n + 64), 0);
        out.link.resize(out.role.len(), 0);
        if !p.parse(&t, &mut out) {
            skipped += 1;
            continue;
        }
        files += 1;
        // SAFETY: the lanes of this parse.
        let tree = unsafe { p.ast(&t, &out) };
        let mut wrong = false;
        // SAFETY: the parser has accepted this file.
        let mut parts = unsafe { Parts::new(&tree, &tokens, src.unwrap(), &mine, &mut scratch) };
        let mut check = |s: &Stmt, want: &Statement, what: &str| {
            count += 1;
            if !parts.statement(s).content_eq(want) && !wrong {
                wrong = true;
                println!("DIFFER {path}: {what}, statement at token {}", s.start);
            }
        };
        let top: Vec<Stmt> = tree.program().body().collect();
        let mut lengths = top.len() == want.body.len();
        for (s, w) in top.iter().zip(&want.body) {
            check(s, w, "program");
        }
        let mut bodies = Bodies::default();
        bodies.visit_program(&want);
        for i in tree.with_roles(&BODIES, 0, tree.n) {
            let body = Body(tree.node_of(i).expect("a body"));
            let theirs = bodies.0.remove(&tree.spans[i].start).unwrap_or_default();
            let ours: Vec<Stmt> = body.statements().collect();
            lengths &= ours.len() == theirs.len();
            for (s, w) in ours.iter().zip(theirs) {
                check(s, w, "function");
            }
        }
        for (s, w) in top.iter().zip(&want.body).rev() {
            check(s, w, "backwards");
        }
        if !lengths {
            wrong = true;
            println!("DIFFER {path}: number of statements");
        }
        bad += wrong as usize;
    }
    println!("{files} files compared, {skipped} skipped, {bad} differ; {count} statements built");
}
