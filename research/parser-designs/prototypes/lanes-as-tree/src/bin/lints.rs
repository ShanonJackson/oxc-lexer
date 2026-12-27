//! Compares the findings of the lint rules between tape, visitor and node table; unused labels also
//! with oxc_semantic. `lints <file or directory>...`, SHOW=<n>.
use lab::input::{collect, load};
use lab::lint::{self, *};
use lab::oracle::{fix_module, parse, text};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::rules::Rules;
use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_lexer::Tokens;
use oxc_semantic::SemanticBuilder;

fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    let (mut files, mut skipped, mut bad) = (0, 0, 0);
    let mut count = [0usize; 5];
    let mut alloc = Allocator::default();
    let mut l = Linter::default();
    let (mut out, mut p) = (Out::with_len(0), lab::view::Reader::default());
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        alloc.reset();
        let Some(Ok(program)) = text(&input).map(|s| parse(&alloc, s, input.module)) else {
            skipped += 1;
            continue;
        };
        let sem = SemanticBuilder::new().with_build_nodes(true).build(&program).semantic;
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
        macro_rules! check {
            ($($r:expr),*) => {$(
                let mut run = |f: &mut dyn FnMut(&mut Linter)| {
                    f(&mut l);
                    let mut v = l.found.clone();
                    v.sort();
                    v
                };
                let want = run(&mut |l| lint::ast::<{ $r }>(l, &program));
                for (name, got) in [("tape", run(&mut |l| lint::tape::<{ $r }>(l, &a, &tokens))), ("nodes", run(&mut |l| lint::nodes::<{ $r }>(l, &sem)))] {
                    if got != want {
                        wrong = true;
                        println!("DIFFER {name} rules {} {path}: {} findings, visitor {}", $r, got.len(), want.len());
                        for x in got.iter().filter(|x| !want.contains(x)).map(|x| ("only here", x)).chain(want.iter().filter(|x| !got.contains(x)).map(|x| ("missing", x))).take(show) {
                            let p = x.1.0 as usize;
                            println!("   {} rule {} at {p}: {:?}", x.0, x.1.1, String::from_utf8_lossy(&input.bytes[p..(p + 40).min(input.len)]));
                        }
                    }
                }
                if $r == LABELS_RULE {
                    let mut oxc: Vec<_> = sem.unused_labels().iter().map(|&id| match sem.nodes().kind(id) { AstKind::LabeledStatement(x) => (x.span.start, LABELS_RULE), _ => unreachable!() }).collect();
                    oxc.sort();
                    if oxc != want {
                        wrong = true;
                        println!("DIFFER oxc_semantic {path}: {oxc:?}, visitor {want:?}");
                    }
                }
                if $r == ALL {
                    let mut typed = Rules::default();
                    typed.run(&a, &tokens);
                    typed.found.sort();
                    if typed.found != want {
                        wrong = true;
                        println!("DIFFER typed tree {path}: {} findings, visitor {}", typed.found.len(), want.len());
                        for x in typed.found.iter().filter(|x| !want.contains(x)).chain(want.iter().filter(|x| !typed.found.contains(x))).take(show) {
                            let p = x.0 as usize;
                            println!("   rule {} at {p}: {:?}", x.1, String::from_utf8_lossy(&input.bytes[p..(p + 40).min(input.len)]));
                        }
                    }
                    for x in &want {
                        count[x.1.trailing_zeros() as usize] += 1;
                    }
                }
            )*};
        }
        check!(DEBUGGER_RULE, EQEQEQ_RULE, EMPTY_RULE, LABELS_RULE, KEYS_RULE, ALL);
        bad += wrong as usize;
    }
    println!("{files} files compared, {skipped} skipped, {bad} differ; findings no-debugger {}, eqeqeq {}, no-empty {}, no-unused-labels {}, no-dupe-keys {}", count[0], count[1], count[2], count[3], count[4]);
}
