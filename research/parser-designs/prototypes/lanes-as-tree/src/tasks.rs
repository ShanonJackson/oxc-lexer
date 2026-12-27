//! What the harness can time.
use crate::lint::{self, Linter};
use crate::parsers::{Parser, Rd, V3, V4};
use crate::print::{self, Printer};
use crate::scope::{self, Resolver};
use crate::{tapes, v4, visits};
use oxc_allocator::CloneIn;
use oxc_ast::ast::Program;
use oxc_codegen::{Codegen, CodegenOptions};
use oxc_semantic::{Semantic, SemanticBuilder};

pub enum Run {
    Ast(Box<dyn for<'a, 'b> FnMut(&'b Program<'a>) -> u64>),
    /// Over the node table of oxc_semantic, which is built outside the timing.
    Nodes(Box<dyn for<'a, 'b> FnMut(&'b Semantic<'a>) -> u64>),
    Links(tapes::Run),
    Spans(v4::tapes::Run),
    /// Tokens to tape.
    Parse(Box<dyn Parser>),
}
pub struct Task {
    /// `group:variant`
    pub name: String,
    pub run: Run,
}
fn ast(name: &str, f: impl for<'a, 'b> FnMut(&'b Program<'a>) -> u64 + 'static) -> Task {
    Task { name: name.to_string(), run: Run::Ast(Box::new(f)) }
}
fn nodes(name: &str, f: impl for<'a, 'b> FnMut(&'b Semantic<'a>) -> u64 + 'static) -> Task {
    Task { name: name.to_string(), run: Run::Nodes(Box::new(f)) }
}
/// One lint rule, or all, over oxc's AST and over its node table.
fn lint<const R: u32>(name: &str) -> [Task; 2] {
    let (mut a, mut b) = (Linter::default(), Linter::default());
    [
        ast(&format!("lint {name}:ast"), move |p| {
            lint::ast::<R>(&mut a, p);
            a.digest()
        }),
        nodes(&format!("lint {name}:node table"), move |s| {
            lint::nodes::<R>(&mut b, s);
            b.digest()
        }),
    ]
}

/// All tasks, the variants of a group one after the other.
pub fn tasks() -> Vec<Task> {
    let mut v = vec![
        Task { name: "parse:rd".into(), run: Run::Parse(Box::new(Rd)) },
        Task { name: "parse:v3 (links)".into(), run: Run::Parse(Box::<V3>::default()) },
        Task { name: "parse:v4 (spans)".into(), run: Run::Parse(Box::<V4>::default()) },
        ast("visit:ast Visit", |p| visits::ast(p).digest()),
        ast("visit:ast VisitJs", |p| visits::ast_js(p).digest()),
        {
            let mut r = Resolver::default();
            ast("scope:ast", move |p| {
                // SAFETY: `load` pads every source.
                unsafe { scope::ast(&mut r, p, p.source_type.is_module()) };
                r.digest()
            })
        },
        // Does more: node ids, symbol flags and spans, redeclarations, reference flags, labels, scope ids in the AST.
        ast("semantic:oxc_semantic", |p| SemanticBuilder::new().build(p).semantic.scoping().symbols_len() as u64),
        // The same with the table of all nodes that lint rules use.
        ast("semantic:oxc_semantic, nodes", |p| SemanticBuilder::new().with_build_nodes(true).build(p).semantic.scoping().symbols_len() as u64),
        {
            let mut p = Printer::default();
            ast("print:ast", move |x| {
                // SAFETY: `load` pads every source.
                unsafe { print::ast(&mut p, x) };
                p.text().len() as u64
            })
        },
        // Does more: decides on parentheses, quotes and number formats, keeps some comments.
        ast("codegen:oxc_codegen minify", |x| Codegen::new().with_options(CodegenOptions::minify()).build(x).code.len() as u64),
        ast("clone:oxc AST", |p| {
            visits::arena(|alloc| {
                std::hint::black_box(&p.clone_in(alloc));
            });
            0
        }),
        // What a change of the format would cost at most, as a pass of its own.
        {
            let mut v = Vec::new();
            Task {
                name: "pass:packed entries".into(),
                run: Run::Links(Box::new(move |a, _| {
                    crate::packed::pack(a, &mut v);
                    0
                })),
            }
        },
        numbers::<false>("pass:numbers of variables"),
        numbers::<true>("pass:numbers of all names"),
    ];
    v.extend(lint::<{ lint::DEBUGGER_RULE }>("no-debugger"));
    v.extend(lint::<{ lint::EQEQEQ_RULE }>("eqeqeq"));
    v.extend(lint::<{ lint::EMPTY_RULE }>("no-empty"));
    v.extend(lint::<{ lint::LABELS_RULE }>("no-unused-labels"));
    v.extend(lint::<{ lint::KEYS_RULE }>("no-dupe-keys"));
    v.extend(lint::<{ lint::ALL }>("all five"));
    v.extend(tapes::tasks().into_iter().map(|(name, run)| Task { name, run: Run::Links(run) }));
    v.extend(v4::tapes::tasks().into_iter().map(|(name, run)| Task { name, run: Run::Spans(run) }));
    let group = |t: &Task| t.name.split(':').next().unwrap().to_string();
    let mut order: Vec<String> = Vec::new();
    for t in &v {
        if !order.contains(&group(t)) {
            order.push(group(t));
        }
    }
    v.sort_by_key(|t| order.iter().position(|g| *g == group(t)));
    v
}
fn numbers<const ALL_NAMES: bool>(name: &str) -> Task {
    let mut names = scope::Numbers::default();
    Task {
        name: name.to_string(),
        run: Run::Links(Box::new(move |a, t| {
            names.build::<ALL_NAMES>(a, &mut t.atoms().iter().map(|s| (s.start(), s.end())), t.cooked_bytes());
            0
        })),
    }
}
