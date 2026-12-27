//! Times consumers of both formats, and the parsers of the tape, over many files, each file once per round.
//!
//! `consume <file or directory>...`
//! Only the consumer is timed: neither oxc_parser nor the lexer nor, for consumers, the tape parser.
//! MODE=fresh (default): right after the file was parsed, and again at once ("warm").
//! MODE=cold: all files are parsed first and kept, then the consumers go over all of them.
//! TASKS=<prefix,...> picks tasks; ROUNDS (5), EVERY=<n> takes every n-th file, LIST=1 only lists the tasks.
//! Tasks in a group (the part of the name before `:`) must return the same result.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{Input, collect, load};
use lab::oracle::{fix_module, parse, text};
use lab::tape::{Out, Tape, lex, pad_kinds, tape};
use lab::tasks::{Run, tasks};
use lab::{v4, view};
use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_lexer::Tokens;
use oxc_semantic::{Semantic, SemanticBuilder};

fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|c| c.parse().ok()).unwrap_or(default)
}

/// Everything the consumers read, kept for a cold run.
struct Kept {
    tokens: &'static Tokens,
    links: Option<view::Ast<'static>>,
    spans: Option<v4::view::Ast<'static>>,
    program: Option<&'static Program<'static>>,
    semantic: Option<&'static Semantic<'static>>,
}
fn leak<T>(x: T) -> &'static T {
    Box::leak(Box::new(x))
}

fn main() {
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let rounds = env("ROUNDS", 5);
    let cold = std::env::var("MODE").is_ok_and(|m| m == "cold");
    let every = env("EVERY", 1);
    let mut tasks = tasks();
    if let Ok(only) = std::env::var("TASKS") {
        let w: Vec<&str> = only.split(',').collect();
        tasks.retain(|t| w.iter().any(|w| t.name.starts_with(w)));
    }
    if cold {
        tasks.retain(|t| !matches!(t.run, Run::Parse(_)));
    }
    if env("LIST", 0) != 0 {
        tasks.iter().for_each(|t| println!("{}", t.name));
        return;
    }
    let mut inputs = Vec::new();
    let mut tokens = Tokens::new();
    let (mut links, mut spans) = (view::Reader::default(), v4::view::Reader::default());
    let (mut total, mut max, mut left, mut fell) = (0usize, 0usize, 0usize, 0usize);
    let mut alloc = Allocator::with_capacity(512 << 20);
    for (at, n) in collect(std::env::args().skip(1)).into_iter().enumerate() {
        if at % every != 0 {
            continue;
        }
        let mut input = load(&n);
        fix_module(&mut input);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < 8 {
            continue;
        }
        let mut o = Out::with_len(t.n);
        // Only files that everything can read.
        let ok = links.parse(&t, &mut o)
            && lab::rd::parse(&t, &mut o).is_ok()
            && spans.parse(&t, &mut o)
            && text(&input).is_some_and(|s| parse(&alloc, s, input.module).is_ok());
        alloc.reset();
        if !ok {
            left += 1;
            continue;
        }
        fell += spans.fell_back() as usize;
        total += t.n;
        max = max.max(t.n);
        inputs.push(input);
    }
    println!(
        "{} files, {total} tokens, {left} left out, {fell} read by v4's recursive descent; {}",
        inputs.len(),
        if cold { "cold" } else { "fresh and warm" }
    );
    let mut samples = vec![[Vec::new(), Vec::new()]; tasks.len()];
    let mut results = vec![0u64; tasks.len()];
    if cold {
        let any = |f: &dyn Fn(&Run) -> bool| tasks.iter().any(|t| f(&t.run));
        let need_links = any(&|r| matches!(r, Run::Links(_)));
        let need_spans = any(&|r| matches!(r, Run::Spans(_)));
        let need_nodes = any(&|r| matches!(r, Run::Nodes(_)));
        let need_ast = need_nodes || any(&|r| matches!(r, Run::Ast(_)));
        let mut kept = Vec::new();
        let (mut ast_bytes, mut links_bytes, mut spans_bytes) = (0usize, 0usize, 0usize);
        for input in inputs {
            let input: &'static Input = leak(input);
            let mut tokens = Tokens::new();
            lex(input, &mut tokens);
            let tokens = leak(tokens);
            let pad: &'static [u8] = Vec::leak(pad_kinds(tokens));
            let t: Tape<'static> = tape(input, tokens, pad);
            let mut out = Out::with_len(t.n);
            let mut k = Kept { tokens, links: None, spans: None, program: None, semantic: None };
            if need_links {
                assert!(links.parse(&t, &mut out));
                // SAFETY: the tokens and the output of this parse.
                let a = unsafe { links.ast(&t, &out).keep(&t) };
                links_bytes += a.bytes();
                k.links = Some(a);
            }
            if need_spans {
                assert!(spans.parse(&t, &mut out));
                // SAFETY: as above.
                let a = unsafe { spans.ast(&t, &out).keep(&t) };
                spans_bytes += a.bytes();
                k.spans = Some(a);
            }
            if need_ast {
                let alloc = leak(Allocator::with_capacity(input.len * 12 + 4096));
                let program = &*alloc.alloc(parse(alloc, text(input).unwrap(), input.module).unwrap());
                ast_bytes += alloc.used_bytes();
                k.program = Some(program);
                k.semantic = need_nodes.then(|| leak(SemanticBuilder::new().with_build_nodes(true).build(program).semantic));
            }
            kept.push(k);
        }
        let per = |x: usize| x as f64 / total as f64;
        println!(
            "bytes a token: oxc's AST {:.2}; on top of the lexer's 9, links {:.2}, spans {:.2} (0: not needed by these tasks)",
            per(ast_bytes), per(links_bytes), per(spans_bytes)
        );
        // The formats share the tokens, and tasks the trees. So that none finds them in the L3 cache because of the task in front of
        // it, a gigabyte of other memory is read in between.
        let other = vec![1u64; 1 << 27];
        for _ in 0..rounds {
            for (at, task) in tasks.iter_mut().enumerate() {
                std::hint::black_box(std::hint::black_box(&other).iter().sum::<u64>());
                let (mut time, mut sum) = (0, 0u64);
                for k in &kept {
                    let t0 = tick();
                    let r = match &mut task.run {
                        Run::Ast(f) => f(k.program.unwrap()),
                        Run::Nodes(f) => f(k.semantic.unwrap()),
                        Run::Links(f) => f(k.links.as_ref().unwrap(), k.tokens),
                        Run::Spans(f) => f(k.spans.as_ref().unwrap(), k.tokens),
                        Run::Parse(_) => unreachable!(),
                    };
                    time += tick() - t0;
                    sum = sum.wrapping_add(std::hint::black_box(r));
                }
                samples[at][0].push(time);
                samples[at][1].push(0);
                results[at] = sum;
            }
        }
    } else {
        let mut out = Out::with_len(max);
        links.reserve(max);
        spans.reserve(max);
        for t in &mut tasks {
            if let Run::Parse(p) = &mut t.run {
                p.reserve(max);
            }
        }
        // Tasks alternate file by file, so that a slow phase of the machine hits all of them alike.
        for round in 0..rounds {
            let mut time = vec![(0u64, 0u64, 0u64); tasks.len()];
            for (nr, input) in inputs.iter().enumerate() {
                for k in 0..tasks.len() {
                    // The order rotates: no task always follows the same one.
                    let at = (k + nr + round) % tasks.len();
                    let sum = &mut time[at];
                    macro_rules! twice {
                        ($run:expr) => {{
                            let t0 = tick();
                            let r = std::hint::black_box($run);
                            let t1 = tick();
                            std::hint::black_box($run);
                            sum.1 += tick() - t1;
                            sum.0 += t1 - t0;
                            sum.2 = sum.2.wrapping_add(r);
                        }};
                    }
                    let run = &mut tasks[at].run;
                    if let Run::Ast(_) | Run::Nodes(_) = run {
                        alloc.reset();
                        let program = parse(&alloc, text(input).unwrap(), input.module).unwrap();
                        match run {
                            Run::Ast(f) => twice!(f(&program)),
                            Run::Nodes(f) => {
                                let semantic = SemanticBuilder::new().with_build_nodes(true).build(&program).semantic;
                                twice!(f(&semantic));
                            }
                            _ => unreachable!(),
                        }
                        continue;
                    }
                    lex(input, &mut tokens);
                    let pad = pad_kinds(&tokens);
                    let t = tape(input, &tokens, &pad);
                    match run {
                        Run::Parse(p) => twice!(p.parse(&t, &mut out) as u64),
                        Run::Links(f) => {
                            assert!(links.parse(&t, &mut out));
                            // SAFETY: the tokens and the output of this parse.
                            let a = unsafe { links.ast(&t, &out) };
                            twice!(f(&a, &tokens));
                        }
                        Run::Spans(f) => {
                            assert!(spans.parse(&t, &mut out));
                            // SAFETY: as above.
                            let a = unsafe { spans.ast(&t, &out) };
                            twice!(f(&a, &tokens));
                        }
                        _ => unreachable!(),
                    }
                }
            }
            for (at, t) in time.into_iter().enumerate() {
                samples[at][0].push(t.0);
                samples[at][1].push(t.1);
                results[at] = t.2;
            }
        }
    }
    let per = |x: u64| x as f64 * ratio / total as f64;
    let group = |n: &str| n.split(':').next().unwrap().to_string();
    println!("{:<32} {:>8} {:>8} {:>8} {:>8}   {:>8}  result", "", if cold { "cold" } else { "fresh" }, "min", "max", "warm", "ratio");
    for (at, task) in tasks.iter().enumerate() {
        let first = tasks.iter().position(|t| group(&t.name) == group(&task.name)).unwrap();
        // Paired per round against the first task of the group.
        let mut q: Vec<f64> = samples[first][0].iter().zip(&samples[at][0]).map(|(a, b): (&u64, &u64)| *a as f64 / *b as f64).collect();
        q.sort_by(f64::total_cmp);
        let mut s = samples[at].clone();
        s[0].sort();
        s[1].sort();
        let m = rounds / 2;
        let same = if results[at] == results[first] { "=" } else { "DIFFERENT" };
        println!(
            "{:<32} {:>8.2} {:>8.2} {:>8.2} {:>8.2}   {:>7.2}x  {} {same}",
            task.name, per(s[0][m]), per(s[0][0]), per(s[0][rounds - 1]), per(s[1][m]), q[q.len() / 2], results[at]
        );
    }
    if v4::bulk::PROFILE {
        // Fresh and warm runs together.
        for (name, x) in v4::bulk::PASS_NAMES.iter().zip(&v4::bulk::PASSES) {
            let x = x.load(std::sync::atomic::Ordering::Relaxed);
            println!("   bulk builder, {name:<12} {:>7.2}", per(x) / (2 * rounds) as f64);
        }
    }
}
