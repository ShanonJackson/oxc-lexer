//! Random access from every call: checks that both formats give the same answers, then times them.
//! `access <file or directory>...`, EVERY=<n>, ROUNDS; TIME=0 only checks.
//! Everything is parsed and kept first; oxc's side also needs the node table of oxc_semantic for
//! parents.
//!
//! "hot": file by file, in source order or shuffled; right before a variant is timed on a file, all its
//! data for that file is read once, as if it had just been built. The variants alternate file by file.
//! "cold": the calls of all files shuffled; every variant has its own copy of the data, so nobody finds
//! in the cache what another one has just used.
use lab::access::{self, *};
use lab::clock::{core_per_tsc, pin, tick};
use lab::index::Functions;
use lab::input::{Input, collect, load};
use lab::oracle::{fix_module, parse, text};
use lab::packed::{self, Entry};
use lab::roles::*;
use lab::tape::{Out, Tape, lex, pad_kinds, tape};
use lab::view::Ast;
use lab::{v4, view};
use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::*;
use oxc_lexer::Tokens;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::GetSpan;

fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|c| c.parse().ok()).unwrap_or(default)
}
struct File {
    program: &'static Program<'static>,
    ast: Ast<'static>,
    /// The same data at another place.
    copy: Ast<'static>,
    functions: Functions,
    entries: Vec<Entry>,
    /// The format with spans, twice as well.
    spans: [v4::view::Ast<'static>; 2],
    functions4: v4::index::Functions,
    semantic: &'static Semantic<'static>,
}
#[derive(Clone, Copy)]
struct Call {
    file: u32,
    token: u32,
    node: &'static CallExpression<'static>,
}
/// xorshift; the same order for both formats and every run.
fn shuffle<T>(v: &mut [T], s: &mut u64) {
    for i in (1..v.len()).rev() {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        v.swap(i, (*s % (i as u64 + 1)) as usize);
    }
}
const VARIANTS: usize = 6;

/// The same tokens in other memory, so that no variant finds them in the cache because of another one.
fn own(t: &Tape<'static>) -> Tape<'static> {
    Tape { spans: Vec::leak(t.spans.to_vec()), pad: Vec::leak(t.pad.to_vec()), ..*t }
}

fn main() {
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let (rounds, every) = (env("ROUNDS", 5), env("EVERY", 1));
    let mut files: Vec<File> = Vec::new();
    let mut calls: Vec<Call> = Vec::new();
    let (mut total, mut skipped, mut bad, mut list) = (0, 0, 0, 0);
    let (mut p, mut p4) = (view::Reader::default(), v4::view::Reader::default());
    for (at, n) in collect(std::env::args().skip(1)).into_iter().enumerate() {
        if at % every != 0 {
            continue;
        }
        let mut input = load(&n);
        fix_module(&mut input);
        let input: &'static Input = Box::leak(Box::new(input));
        let alloc: &'static Allocator = Box::leak(Box::new(Allocator::with_capacity(input.len * 12 + 4096)));
        let Some(Ok(program)) = text(input).map(|s| parse(alloc, s, input.module)) else {
            skipped += 1;
            continue;
        };
        let program = alloc.alloc(program);
        let mut tokens = Tokens::new();
        lex(input, &mut tokens);
        let tokens: &'static Tokens = Box::leak(Box::new(tokens));
        let pad: &'static [u8] = Vec::leak(pad_kinds(tokens));
        let t: Tape<'static> = tape(input, tokens, pad);
        let mut out = Out::with_len(t.n);
        if !p.parse(&t, &mut out) {
            skipped += 1;
            continue;
        }
        // SAFETY: the tokens and the output of this parse.
        let lanes = unsafe { p.ast(&t, &out) };
        // SAFETY: the same tokens, or a copy of them.
        let (ast, copy) = unsafe { (lanes.keep(&t), lanes.keep(&own(&t))) };
        assert!(p4.parse(&t, &mut out));
        // SAFETY: as above.
        let spans = unsafe {
            let lanes = p4.ast(&t, &out);
            [lanes.keep(&own(&t)), lanes.keep(&own(&t))]
        };
        let semantic: &'static Semantic = Box::leak(Box::new(SemanticBuilder::new().with_build_nodes(true).build(program).semantic));
        // Pair the calls of both formats by the position of the `(`: the first one behind the callee.
        let tape_calls = (0..t.n).filter(|&i| ast.role(i) == CALL && ast.role(i - 1) != IMPORT_CALL).map(|i| (ast.spans[ast.link(i)].end, i as u32));
        let mut tape_calls: Vec<(u32, u32)> = tape_calls.collect();
        let mut ast_calls: Vec<(u32, &'static CallExpression)> = semantic.nodes().iter().filter_map(|n| match n.kind() { AstKind::CallExpression(c) => Some((c.span.end, c)), _ => None }).collect();
        tape_calls.sort();
        ast_calls.sort_by_key(|c| c.0);
        assert_eq!(tape_calls.len(), ast_calls.len(), "{n}");
        let file = files.len() as u32;
        let mut functions = Functions::default();
        functions.build(&ast);
        list += functions.list.len();
        let mut functions4 = v4::index::Functions::default();
        functions4.build(&spans[0]);
        let mut entries = Vec::new();
        packed::pack(&ast, &mut entries);
        for (i, e) in entries.iter().enumerate().take(t.n) {
            let s = ast.spans[i];
            assert_eq!(*e, Entry { start: s.start, end: s.end, link: ast.links[i], raw: ast.raw[i], kind: ast.kinds[i], frame: ast.frames[i], level: ast.levels[i] });
        }
        let first = calls.len();
        for (a, b) in tape_calls.iter().zip(&ast_calls) {
            assert_eq!(a.0, b.0, "{n}");
            let (x, y) = (access::tape::<7>(&ast, &functions, a.1 as usize), access::nodes::<7>(semantic.nodes(), b.1));
            let z = (packed::query::<_, 7>(&ast, &functions, a.1 as usize), packed::query::<_, 7>(&entries[..], &functions, a.1 as usize));
            // The same type twice.
            let same = |x: v4::access::Answer| Answer { callee: x.callee, arguments: x.arguments, starts: x.starts, function: x.function };
            let w = [
                same(v4::access::tape::<7>(&spans[0], &functions4, a.1 as usize)),
                same(v4::access::tape::<15>(&spans[0], &functions4, a.1 as usize)),
                packed::query::<_, 7>(&spans[1], &functions, a.1 as usize),
            ];
            if w != [y; 3] || x != y || access::tape::<15>(&ast, &functions, a.1 as usize) != y || z != (y, y) {
                bad += 1;
                if bad < 6 {
                    let p = ast.spans[a.1 as usize].start as usize;
                    println!("DIFFER {n} call at {p} {:?}: links {x:?}, direct {z:?}, spans {w:?}, oxc {y:?}", String::from_utf8_lossy(&input.bytes[p.saturating_sub(40)..(p + 20).min(input.len)]));
                }
            }
            calls.push(Call { file, token: a.1, node: b.1 });
        }
        calls[first..].sort_by_key(|c| c.token);
        total += t.n;
        files.push(File { program, ast, copy, functions, entries, semantic, spans, functions4 });
    }
    println!("{} files compared, {skipped} skipped, {bad} differ; {total} tokens, {} calls, {list} functions", files.len(), calls.len());
    if env("TIME", 1) == 0 || calls.is_empty() {
        return;
    }
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let source = calls.clone();
    let mut in_file = calls.clone();
    for part in in_file.chunk_by_mut(|a, b| a.file == b.file) {
        shuffle(part, &mut seed);
    }
    let mut all = calls;
    shuffle(&mut all, &mut seed);
    println!("cycles per query, median of {rounds}; ratio to oxc paired per round");
    println!("{:<18} {:<14} {:>7} {:>15} {:>15} {:>15} {:>15} {:>15}", "", "", "oxc", "links", "links, direct", "packed", "spans", "spans, direct");
    macro_rules! run {
        ($name:literal, $q:expr) => {
            let one = |variant: usize, calls: &[Call]| -> (u64, u32) {
                let mut sum = 0u32;
                macro_rules! time {
                    (|$c:ident, $f:ident| $r:expr) => {{
                        let t0 = tick();
                        for $c in calls {
                            let $f = &files[$c.file as usize];
                            let r = $r;
                            sum = sum.wrapping_add(r.callee ^ r.arguments ^ r.starts ^ r.function);
                        }
                        (tick() - t0, sum)
                    }};
                }
                match variant {
                    0 => time!(|c, f| access::nodes::<{ $q & 7 }>(f.semantic.nodes(), c.node)),
                    1 => time!(|c, f| access::tape::<{ $q }>(&f.ast, &f.functions, c.token as usize)),
                    2 => time!(|c, f| packed::query::<_, { $q & 7 }>(&f.copy, &f.functions, c.token as usize)),
                    3 => time!(|c, f| packed::query::<_, { $q & 7 }>(&f.entries[..], &f.functions, c.token as usize)),
                    4 => time!(|c, f| v4::access::tape::<{ $q }>(&f.spans[0], &f.functions4, c.token as usize)),
                    _ => time!(|c, f| packed::query::<_, { $q & 7 }>(&f.spans[1], &f.functions, c.token as usize)),
                }
            };
            for (order, calls, hot) in [("hot, in order", &source, true), ("hot, shuffled", &in_file, true), ("cold, shuffled", &all, false)] {
                let mut times: [Vec<f64>; VARIANTS] = Default::default();
                for round in 0..rounds {
                    let (mut time, mut sums) = ([0u64; VARIANTS], [0u32; VARIANTS]);
                    let parts: Vec<&[Call]> = if hot { calls.chunk_by(|a, b| a.file == b.file).collect() } else { vec![&calls[..]] };
                    for (nr, part) in parts.iter().enumerate() {
                        for k in 0..VARIANTS {
                            let v = (k + nr + round) % VARIANTS;
                            if hot {
                                std::hint::black_box(touch(&files[part[0].file as usize], v));
                            }
                            let (t, s) = one(v, part);
                            time[v] += t;
                            sums[v] = sums[v].wrapping_add(s);
                        }
                    }
                    assert!(sums.iter().all(|s| *s == sums[0]));
                    for v in 0..VARIANTS {
                        times[v].push(time[v] as f64 * ratio / calls.len() as f64);
                    }
                }
                let middle = |mut v: Vec<f64>| {
                    v.sort_by(f64::total_cmp);
                    v[v.len() / 2]
                };
                let cell = |at: usize| format!("{:.1} {:.2}x", middle(times[at].clone()), middle(times[0].iter().zip(&times[at]).map(|(a, b)| a / b).collect()));
                println!("{:<18} {:<14} {:>7.1} {:>15} {:>15} {:>15} {:>15} {:>15}", $name, order, middle(times[0].clone()), cell(1), cell(2), cell(3), cell(4), cell(5));
            }
        };
    }
    run!("callee", CALLEE);
    run!("arguments", ARGUMENTS);
    run!("function, search", FUNCTION);
    run!("function, index", FUNCTION | INDEXED);
    run!("all three, index", CALLEE | ARGUMENTS | FUNCTION | INDEXED);
}
/// Reads everything a variant can need for a file.
fn touch(f: &File, variant: usize) -> usize {
    fn all<T>(v: &[T]) -> usize {
        // SAFETY: reads the bytes of initialised plain data.
        let b = unsafe { std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), std::mem::size_of_val(v)) };
        b.iter().step_by(64).map(|&x| x as usize).sum()
    }
    let lanes = |a: &Ast| all(a.raw) + all(a.links) + all(a.spans) + all(a.frames) + all(a.levels) + all(a.kinds);
    match variant {
        0 => {
            let nodes = f.semantic.nodes();
            lab::visits::ast_js(f.program).digest() as usize + nodes.iter().map(|n| nodes.parent_id(n.id()).index() + n.kind().span().start as usize).sum::<usize>()
        }
        1 => lanes(&f.ast) + all(&f.functions.list),
        2 => lanes(&f.copy) + all(&f.functions.list),
        3 => all(&f.entries) + all(&f.functions.list),
        v => {
            let a = &f.spans[v - 4];
            all(a.raw) + all(a.near) + all(a.spans) + all(a.frames) + all(a.levels) + all(a.kinds) + all(a.far.mask) + all(a.far.rank) + all(a.far.to)
                + if v == 4 { all(&f.functions4.list) } else { all(&f.functions.list) }
        }
    }
}
