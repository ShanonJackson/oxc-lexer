//! Checks the visits that only report types: per-file counts must equal oxc's visitor. `counts <file or directory>...`
//! For the format with spans, the lane of types must also give the same anchors as the visit token by token, and the
//! search for one type must find the same tokens.
use lab::input::{collect, load};
use lab::oracle::{fix_module, parse, text, type_name};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::view::Ast;
use lab::{flat, types, visits};
use oxc_allocator::Allocator;
use oxc_ast::ast_kind::AstType;
use oxc_lexer::Tokens;
fn main() {
    let (mut files, mut skipped, mut bad, mut pairs) = (0, 0, 0, 0);
    let mut types = types::Types::new();
    let checks: Vec<(&str, fn(&Ast) -> visits::Count)> = visits::tape_variants();
    let mut alloc = Allocator::default();
    let (mut out, mut p) = (Out::with_len(0), lab::view::Reader::default());
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        alloc.reset();
        let Some(Ok(program)) = text(&input).map(|s| parse(&alloc, s, input.module)) else { skipped += 1; continue };
        let want = visits::ast(&program);
        assert_eq!(want.0, visits::ast_js(&program).0, "Visit and VisitJs disagree on JavaScript");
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
        let mut wrong = false;
        for (name, f) in &checks {
            let got = f(&a);
            let diff: Vec<_> = (0..200).filter(|&t| want.0[t] != got.0[t]).map(|t| (type_name(t as u8), want.0[t], got.0[t])).collect();
            if !diff.is_empty() {
                wrong = true;
                println!("DIFFER {name} {path}: (type, oxc, tape) {diff:?}");
            }
        }
        if lab::SPANS {
            types.fill(&a);
            let (mut x, mut y) = (Vec::new(), Vec::new());
            flat::visit(&a, |t, i| x.push((i, t as u8)));
            types.for_each(|t, i| y.push((i, t as u8)));
            if y.windows(2).any(|w| w[0].0 > w[1].0) {
                println!("DIFFER order {path}");
                wrong = true;
            }
            x.sort();
            y.sort();
            if x != y {
                let n = x.iter().zip(&y).position(|(a, b)| a != b).unwrap_or(x.len().min(y.len()));
                let show = |v: &[(usize, u8)]| v.get(n).map(|x| (x.0, type_name(x.1), a.text(x.0).to_string()));
                println!("DIFFER anchors {path}: {:?} instead of {:?}", show(&y), show(&x));
                wrong = true;
            }
            pairs += x.len();
            for t in [AstType::CallExpression, AstType::ExpressionStatement, AstType::Function, AstType::ObjectProperty, AstType::TemplateLiteral] {
                let want = x.iter().filter(|x| x.1 == t as u8).map(|x| x.0);
                if !types.all(t).eq(want) {
                    println!("DIFFER all({}) {path}", type_name(t as u8));
                    wrong = true;
                }
            }
        }
        bad += wrong as usize;
    }
    let names: Vec<_> = checks.iter().map(|c| c.0).collect();
    println!("{files} files compared, {skipped} skipped, {bad} differ; variants {names:?}, {pairs} anchors compared");
}
