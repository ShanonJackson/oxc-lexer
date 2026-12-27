//! Checks the AST builders against oxc_parser: same content (`ContentEq`), same node types, spans and
//! parents (visitor), and no node id given twice. `builds <file or directory>...`, SHOW=<n>.
//! `pure` flags come from comments, which the builders do not read; they are cleared on oxc's side.
use lab::builders::{Scratch, builders};
use lab::input::{collect, load};
use lab::oracle::{Collect, fix_module, parse, text, type_name};
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast::ast_kind::AstKind;
use oxc_ast_visit::{Visit, VisitMut, walk_mut};
use oxc_lexer::Tokens;
use oxc_span::ContentEq;
use oxc_syntax::scope::ScopeFlags;

struct Impure(usize);
impl<'a> VisitMut<'a> for Impure {
    fn visit_call_expression(&mut self, x: &mut CallExpression<'a>) {
        self.0 += x.pure as usize;
        x.pure = false;
        walk_mut::walk_call_expression(self, x);
    }
    fn visit_new_expression(&mut self, x: &mut NewExpression<'a>) {
        self.0 += x.pure as usize;
        x.pure = false;
        walk_mut::walk_new_expression(self, x);
    }
    fn visit_function(&mut self, x: &mut Function<'a>, f: ScopeFlags) {
        self.0 += x.pure as usize;
        x.pure = false;
        walk_mut::walk_function(self, x, f);
    }
    fn visit_arrow_function_expression(&mut self, x: &mut ArrowFunctionExpression<'a>) {
        self.0 += x.pure as usize;
        x.pure = false;
        walk_mut::walk_arrow_function_expression(self, x);
    }
}

#[derive(Default)]
struct Numbers(Vec<usize>);
impl<'a> Visit<'a> for Numbers {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        self.0.push(kind.node_id().index());
    }
}

fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    let (mut files, mut skipped, mut bad, mut pure, mut nodes) = (0, 0, 0, 0, 0usize);
    let (mut alloc, mut mine) = (Allocator::default(), Allocator::default());
    let mut scratch = Scratch::default();
    let (mut out, mut p) = (Out::with_len(0), lab::view::Reader::default());
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        alloc.reset();
        let src = text(&input);
        let Some(Ok(mut want)) = src.map(|s| parse(&alloc, s, input.module)) else {
            skipped += 1;
            continue;
        };
        let mut c = Impure(0);
        c.visit_program(&mut want);
        pure += c.0;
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
        let mut w = Collect::default();
        w.visit_program(&want);
        nodes += w.nodes.len();
        let mut wrong = false;
        for b in builders() {
            mine.reset();
            // SAFETY: the parser has accepted the file.
            let got = unsafe { (b.run)(&a, &tokens, src.unwrap(), input.module, &mine, &mut scratch) };
            let mut g = Collect::default();
            g.visit_program(&got);
            let same = got.content_eq(&want);
            let mut ids = Numbers::default();
            ids.visit_program(&got);
            ids.0.sort_unstable();
            let twice = ids.0.windows(2).filter(|w| w[0] == w[1]).count();
            if twice > 0 {
                wrong = true;
                println!("DIFFER {} {path}: {twice} node ids given twice", b.name);
            }
            if same && g.nodes == w.nodes {
                continue;
            }
            wrong = true;
            println!("DIFFER {} {path}: content {}, {} nodes, oxc {}", b.name, if same { "equal" } else { "different" }, g.nodes.len(), w.nodes.len());
            for (x, y) in g.nodes.iter().zip(&w.nodes).filter(|(x, y)| x != y).take(show) {
                let f = |r: &(u32, u32, u8, u32, u32, u8)| format!("{} {}..{} in {} {}..{}", type_name(r.2), r.0, r.1, type_name(r.5), r.3, r.4);
                println!("   built {}  oxc {}  {:?}", f(x), f(y), &src.unwrap()[y.0 as usize..y.1 as usize].chars().take(60).collect::<String>());
            }
        }
        bad += wrong as usize;
    }
    println!("{files} files compared, {skipped} skipped, {bad} differ, {nodes} nodes, {pure} pure flags cleared");
}
