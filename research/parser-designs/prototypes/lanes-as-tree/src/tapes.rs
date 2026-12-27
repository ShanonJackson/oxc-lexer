//! The consumers of the tape that the harness times. Compiled for both formats, see `SPANS`.
use super::builders::{Scratch, builders};
use super::index::Functions;
use super::lint::{self, Linter};
use super::print::{self, Printer};
use super::scope::{self, Numbers, Resolver};
use super::view::Ast;
use super::visits;
use oxc_lexer::Tokens;

pub type Run = Box<dyn for<'a, 'b> FnMut(&'b Ast<'a>, &'a Tokens) -> u64>;
/// `group:variant` and what to run.
pub type Task = (String, Run);
fn task(group: &str, what: &str, f: impl for<'a, 'b> FnMut(&'b Ast<'a>, &'a Tokens) -> u64 + 'static) -> Task {
    let format = if super::SPANS { "spans" } else { "links" };
    (format!("{group}:{format}{}{what}", if what.is_empty() { "" } else { " " }), Box::new(f))
}

/// Builds the pointer AST into the shared arena.
fn build(name: &str, which: usize) -> Task {
    let mut scratch = Scratch::default();
    let run = builders()[which].run;
    task("build", name, move |a, t| {
        // SAFETY: the harness only keeps files that are UTF-8.
        let src = unsafe { std::str::from_utf8_unchecked(a.src) };
        crate::visits::arena(|alloc| {
            // SAFETY: only called for accepted files.
            std::hint::black_box(&unsafe { run(a, t, src, false, alloc, &mut scratch) });
        });
        0
    })
}
/// Every n-th statement of the program as pointers; the result is the number of tokens in them.
fn parts<const N: usize>(name: &str) -> Task {
    let mut scratch = Scratch::default();
    task(&format!("parts {N}"), name, move |a, t| {
        // SAFETY: the harness only keeps files that are UTF-8.
        let src = unsafe { std::str::from_utf8_unchecked(a.src) };
        crate::visits::arena(|alloc| {
            // SAFETY: only called for accepted files.
            let mut parts = unsafe { super::parts::Parts::new(a, t, src, alloc, &mut scratch) };
            let mut tokens = 0;
            for s in a.program().body().step_by(N) {
                std::hint::black_box(&parts.statement(&s));
                tokens += (s.end - s.start) as u64;
            }
            tokens
        })
    })
}
fn lint<const R: u32>(name: &str) -> Task {
    let mut l = Linter::default();
    task(&format!("lint {name}"), "", move |a, t| {
        lint::tape::<R>(&mut l, a, t);
        l.digest()
    })
}

pub fn tasks() -> Vec<Task> {
    let mut v = common();
    if super::SPANS {
        v.push(build("bulk", 2));
        let mut e = super::ends::Ends::default();
        v.push(task("ends", "all long ends", move |a, _| e.complete(a).far.to.iter().map(|&x| x as u64).sum()));
        let mut e = super::ends::Ends::default();
        v.push(task("visit", "typed tree, all long ends", move |a, _| visits::typed(&e.complete(a)).digest()));
        let mut t = super::types::Types::new();
        v.push(task("types", "filled, not read", move |a, _| {
            t.fill(a);
            0
        }));
        let mut t = super::types::Types::new();
        v.push(task("visit", "lane of types", move |a, _| visits::tape_types(&mut t, a).digest()));
        let mut t = super::types::Types::new();
        v.push(task("visit", "lane of types, call per node", move |a, _| visits::tape_types_each(&mut t, a).digest()));
    }
    v
}
fn common() -> Vec<Task> {
    vec![
        task("visit", "tree order", |a, _| visits::tape(a).digest()),
        task("visit", "typed tree", |a, _| visits::typed(a).digest()),
        task("visit", "token order", |a, _| visits::tape_flat(a).digest()),
        {
            let mut r = Resolver::default();
            task("scope", "", move |a, t| {
                scope::tape(&mut r, a, &mut t.atoms().iter().map(|s| (s.start(), s.end())), t.cooked_bytes(), a.module);
                r.digest()
            })
        },
        // The first call for a file numbers the names, too: "fresh" is both, "warm" the analysis alone.
        {
            let (mut r, mut names) = (Resolver::default(), Numbers::default());
            let mut last = (0, 0);
            task("scope", "names numbered", move |a, t| {
                let me = (a.src.as_ptr() as usize, a.n);
                if last != me {
                    last = me;
                    names.build::<false>(a, &mut t.atoms().iter().map(|s| (s.start(), s.end())), t.cooked_bytes());
                }
                scope::tape_numbered(&mut r, a, &names, a.module);
                r.digest()
            })
        },
        {
            let mut p = Printer::default();
            task("print", "", move |a, _| {
                print::tape(&mut p, a);
                p.text().len() as u64
            })
        },
        {
            let mut f = Functions::default();
            task("index", "functions", move |a, _| {
                f.build(a);
                f.list.len() as u64
            })
        },
        build("recursive", 0),
        build("linear", 1),
        parts::<1>("all top-level statements one by one"),
        parts::<4>("every 4th top-level statement"),
        parts::<16>("every 16th top-level statement"),
        lint::<{ lint::DEBUGGER_RULE }>("no-debugger"),
        lint::<{ lint::EQEQEQ_RULE }>("eqeqeq"),
        lint::<{ lint::EMPTY_RULE }>("no-empty"),
        lint::<{ lint::LABELS_RULE }>("no-unused-labels"),
        lint::<{ lint::KEYS_RULE }>("no-dupe-keys"),
        lint::<{ lint::ALL }>("all five"),
        {
            let mut r = super::rules::Rules::default();
            task("lint all five", "typed tree", move |a, t| {
                r.run(a, t);
                r.digest()
            })
        },
    ]
}
