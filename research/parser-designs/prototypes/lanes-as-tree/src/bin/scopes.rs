//! Checks both scope analyses against oxc_semantic: number of scopes and symbols, and for every
//! reference the position of the symbol it resolves to. `scopes <file or directory>...`, SHOW=<n>.
use lab::input::{collect, load};
use lab::oracle::{fix_module, parse, text};
use lab::scope::{Resolver, ast, tape as from_tape};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::Visit;
use oxc_lexer::Tokens;
use oxc_semantic::{Scoping, SemanticBuilder};

struct Refs<'s>(&'s Scoping, Vec<(u32, u32)>);
impl<'a> Visit<'a> for Refs<'_> {
    fn visit_identifier_reference(&mut self, x: &IdentifierReference<'a>) {
        let s = self.0.get_reference(x.reference_id()).symbol_id();
        self.1.push((x.span.start, s.map_or(u32::MAX, |s| self.0.symbol_span(s).start)));
    }
}
fn list(r: &Resolver) -> (usize, usize, Vec<(u32, u32)>) {
    let mut v: Vec<_> = r.refs[1..].iter().map(|x| (x.pos, if x.symbol == 0 { u32::MAX } else { r.symbols[x.symbol as usize].pos })).collect();
    v.sort();
    (r.scopes.len() - 1, r.symbols.len() - 1, v)
}
fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    let (mut files, mut skipped, mut bad, mut twice) = (0, 0, 0, 0);
    let (mut refs, mut symbols, mut scopes, mut globals) = (0, 0, 0, 0);
    let mut alloc = Allocator::default();
    let mut r = Resolver::default();
    let (mut out, mut p) = (Out::with_len(0), lab::view::Reader::default());
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        alloc.reset();
        let Some(Ok(program)) = text(&input).map(|s| parse(&alloc, s, input.module)) else {
            skipped += 1;
            continue;
        };
        let sem = SemanticBuilder::new().build(&program);
        let scoping = sem.semantic.scoping();
        let mut v = Refs(scoping, Vec::new());
        v.visit_program(&program);
        v.1.sort();
        let want = (scoping.scopes_len(), scoping.symbols_len(), v.1);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        // One parser and one output for all files, as in a tool, with wrong values in front of every parse.
        out.role.resize(out.role.len().max(t.n + 64), 0);
        out.link.resize(out.role.len(), 0);
        out.role.fill(lab::roles::REF);
        out.link.fill(7);
        if !p.parse(&t, &mut out) {
            skipped += 1;
            continue;
        }
        // SAFETY: the lanes of this parse.
        let a = unsafe { p.ast(&t, &out) };
        files += 1;
        refs += want.2.len();
        symbols += want.1;
        scopes += want.0;
        globals += want.2.iter().filter(|x| x.1 == u32::MAX).count();
        // SAFETY: `load` pads every source.
        unsafe { ast(&mut r, &program, input.module) };
        let from_ast = (list(&r), r.digest());
        from_tape(&mut r, &a, &mut tokens.atoms().iter().map(|s| (s.start(), s.end())), tokens.cooked_bytes(), input.module);
        let from_tape = (list(&r), r.digest());
        let mut wrong = false;
        for (name, got) in [("ast", &from_ast), ("tape", &from_tape)] {
            if got.0 == want {
                continue;
            }
            wrong = true;
            let got = &got.0;
            println!("{} {name} {path}: scopes {} (oxc {}), symbols {} (oxc {}), references {} (oxc {})", if sem.diagnostics.is_empty() { "DIFFER" } else { "other" }, got.0, want.0, got.1, want.1, got.2.len(), want.2.len());
            for (x, y) in got.2.iter().zip(&want.2).filter(|(x, y)| x != y).take(show) {
                let line = |p: u32| if p == u32::MAX { "global".into() } else { format!("{p} {:?}", &String::from_utf8_lossy(&input.bytes[p as usize..(p as usize + 30).min(input.len)])) };
                println!("   reference {}: {}  oxc {}", line(y.0), line(x.1), line(y.1));
            }
        }
        if wrong && !sem.diagnostics.is_empty() {
            // Invalid: oxc's parser accepts a name that is declared twice, only its semantic analysis complains.
            println!("INVALID {path}: {}", sem.diagnostics.iter().next().unwrap());
            twice += 1;
            wrong = from_ast.0 != from_tape.0;
        }
        if !wrong && from_ast.1 != from_tape.1 {
            println!("DIGEST {path}");
            wrong = true;
        }
        bad += wrong as usize;
    }
    println!("{files} files compared, {skipped} skipped, {bad} differ; {scopes} scopes, {symbols} symbols, {refs} references, {globals} of them unresolved; other answers for {twice} invalid programs");
}
