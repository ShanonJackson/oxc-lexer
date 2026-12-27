//! Checks the printers: tape and AST give the same bytes, and those parse to the same AST.
//! `prints <file or directory>...`, SHOW=<n>.
use lab::input::{collect, load};
use lab::oracle::{fix_module, parse, text};
use lab::print::{Printer, ast, tape as from_tape};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{VisitMut, walk_mut};
use oxc_lexer::Tokens;
use oxc_span::ContentEq;
use oxc_syntax::scope::ScopeFlags;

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
fn main() {
    let (mut files, mut skipped, mut bad, mut before, mut after, mut parens, mut lost) = (0, 0, 0, 0, 0, 0, 0);
    let (mut alloc, mut again) = (Allocator::default(), Allocator::default());
    let (mut p, mut q) = (Printer::default(), Printer::default());
    let (mut out, mut p3) = (Out::with_len(0), lab::view::Reader::default());
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        alloc.reset();
        again.reset();
        let Some(Ok(mut program)) = text(&input).map(|s| parse(&alloc, s, input.module)) else {
            skipped += 1;
            continue;
        };
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        // One parser and one output for all files, as in a tool, with wrong values in front of every parse.
        out.role.resize(out.role.len().max(t.n + 64), 0);
        out.link.resize(out.role.len(), 0);
        out.role.fill(lab::roles::REF);
        out.link.fill(7);
        if !p3.parse(&t, &mut out) {
            skipped += 1;
            continue;
        }
        // SAFETY: the lanes of this parse.
        let a = unsafe { p3.ast(&t, &out) };
        files += 1;
        // SAFETY: `load` pads every source.
        unsafe { ast(&mut p, &program) };
        from_tape(&mut q, &a);
        let (x, y) = (p.text(), q.text());
        before += input.len;
        after += x.len();
        let mut wrong = false;
        let same = |s: &[u8], what: &str, program: &Program, again: &Allocator| {
            match std::str::from_utf8(s).map_err(|e| e.to_string()).and_then(|s| parse(again, s, input.module)) {
                Err(e) => {
                    println!("{path}: {what} does not parse again: {}", e.chars().take(200).collect::<String>());
                    false
                }
                Ok(r) => {
                    let text = |p: &Program| p.hashbang.as_ref().map(|h| h.value.to_string());
                    let same = r.body.content_eq(&program.body) && r.directives.content_eq(&program.directives) && text(&r) == text(program);
                    if !same {
                        println!("{path}: {what} has another AST");
                    }
                    same
                }
            }
        };
        Impure.visit_program(&mut program);
        // The tape keeps parentheses around assignment targets, for which oxc's AST has no node: other bytes, the same tree.
        let open = |s: &[u8]| s.iter().filter(|&&c| c == b'(').count();
        if x != y && open(y) > open(x) {
            parens += 1;
            wrong = !same(y, "tape", &program, &again);
            // `(class {}.x) = 1` begins with a declaration without them.
            if !same(x, "ast", &program, &again) {
                lost += 1;
                bad += wrong as usize;
                continue;
            }
        } else if x != y {
            wrong = true;
            let i = x.iter().zip(y).position(|(a, b)| a != b).unwrap_or(x.len().min(y.len()));
            let part = |v: &[u8]| String::from_utf8_lossy(&v[i.saturating_sub(40)..(i + 30).min(v.len())]).into_owned();
            println!("DIFFER {path} at {i}:\n   ast  {:?}\n   tape {:?}", part(x), part(y));
        }
        wrong |= !same(x, "ast", &program, &again);
        if wrong {
            println!("DIFFER {path}");
        }
        bad += wrong as usize;
    }
    println!("{files} files compared, {skipped} skipped, {bad} differ; {before} bytes became {after}; {parens} with parentheses around targets, {lost} of them wrong from the AST");
}
