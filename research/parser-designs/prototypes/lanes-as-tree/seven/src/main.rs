//! Do the consumers of this folder read the tape of the current engine (lab7, commit 73a9320) as well as that of v4, for which
//! they were written? `seven <file or directory>...`, SHOW=<n>.
//!
//! Three things are translated first: the numbers of the roles, by name; two levels; and the list of long brackets, which has
//! entries without a meaning in the engine. Then
//! 1. every lane is compared with v4's, token by token,
//! 2. every consumer runs on both tapes and has to give the same number,
//! 3. oxc's whole AST is built from the engine's tape and compared with oxc_parser's: content, type, span and parent of every node.
use lab::input::{collect, load};
use lab::oracle::{Collect, fix_module, parse, text};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::v4::builders::{Scratch, builders};
use lab::v4::view::{Far, Reader};
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, VisitMut, walk_mut};
use oxc_lexer::Tokens;
use oxc_span::ContentEq;
use oxc_syntax::scope::ScopeFlags;

/// Tokens with a right side, and openers: for these `span` is part of the tree.
static SPAN: [bool; 256] = {
    let mut t = [false; 256];
    let list = [
        BIN, ASSIGN, INIT, DEFAULT, FIELD, ARROW, PROP_COLON, COND_C, UNARY, PREFIX, YIELD, YIELD_STAR, AWAIT, SPREAD, REST, CALL, NEWARGS, INDEX, GROUP,
        ARRAY, OBJECT, ARRAY_BIND, OBJECT_BIND, ARRAY_TGT, OBJECT_TGT, TPL_HEAD, TAG_HEAD, COMPUTED, PARAMS, ARROW_PARAMS, HEAD, FOR_HEAD, CATCH_HEAD,
        BLOCK, FNBODY, CLASS_BODY, SWITCH_BODY, STATIC_BLOCK, IMPORT_SPECS, EXPORT_SPECS, ATTRS, COND_Q, CASE,
    ];
    let mut i = 0;
    while i < list.len() {
        t[list[i] as usize] = true;
        i += 1;
    }
    t
};

static NOW: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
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
    std::panic::set_hook(Box::new(|x| println!("PANIC in {}: {x}", NOW.lock().unwrap())));
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    // What the engine calls a role, in the numbers of the consumers.
    let mut to = [ERROR; 256];
    for r in 0..lab7::roles::COUNT as usize {
        if let Some(x) = (0..160).find(|&x| NAMES[x] == lab7::roles::NAMES[r]) {
            to[r] = x as u8;
        }
    }
    let known = to.iter().filter(|&&x| x != ERROR).count();
    println!("{known} of the engine's {} roles are known to the consumers", lab7::roles::COUNT);
    let (mut files, mut oxc_no, mut v4_no, mut seven_no, mut tokens_all, mut bad) = (0, 0, 0, 0, 0, 0);
    let mut lanes = [0usize; 7];
    let (mut same_lanes, mut fell, mut wrong_tasks) = (0, 0, std::collections::BTreeMap::<String, usize>::new());
    let (mut alloc, mut mine) = (Allocator::default(), Allocator::default());
    let (mut out, mut p4) = (Out::with_len(0), Reader::default());
    let (mut out7, mut p7) = (lab7::tape::Out::with_len(0), lab7::engine::Engine::default());
    let mut tasks = lab::v4::tapes::tasks();
    let mut scratch = Scratch::default();
    let (mut roles, mut keys) = (Vec::new(), Vec::new());
    // The task that numbers the names knows a file by the address of its text and its number of tokens: the last file stays in
    // memory, so that the next one gets another address.
    let mut before = None;
    // BEHIND=1: what the engine leaves in the 64 roles behind the last token.
    let behind = std::env::var("BEHIND").is_ok();
    let mut left = std::collections::BTreeMap::<(usize, bool, &str), usize>::new();
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        alloc.reset();
        let src = text(&input);
        let Some(Ok(mut want)) = src.map(|s| parse(&alloc, s, input.module)) else {
            oxc_no += 1;
            continue;
        };
        let src = src.unwrap();
        Impure.visit_program(&mut want);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        out.role.resize(out.role.len().max(t.n + 64), 0);
        out.link.resize(out.role.len(), 0);
        if !p4.parse(&t, &mut out) {
            v4_no += 1;
            continue;
        }
        // SAFETY: the lanes of this parse.
        let a = unsafe { p4.ast(&t, &out) };
        let pad7 = lab7::tape::pad_kinds(&tokens);
        let t7 = lab7::tape::Tape { kinds: &pad7[64..], spans: t.spans, src: t.src, n: t.n, module: t.module, ts: false, jsx: false, pad: &pad7, eofs: &[] };
        out7.role.resize(out7.role.len().max(t.n + 64), 0);
        out7.link.resize(out7.role.len(), 0);
        if behind {
            out7.role.fill(250);
        }
        if let Err(at) = p7.parse_all(&t7, &mut out7) {
            seven_no += 1;
            println!("REFUSED {path} at token {at}, line {}", src[..t.spans[at].start as usize].lines().count());
            continue;
        }
        if behind {
            for i in 0..64 {
                let r = out7.role[t.n + i];
                *left.entry((i.min(33), p7.fell_back, if r == 250 { "untouched" } else { lab7::roles::NAMES[r as usize] })).or_default() += 1;
            }
        }
        files += 1;
        fell += p7.fell_back as usize;
        tokens_all += t.n;
        let n = t.n;
        let x = p7.ast(&t7, out7.role.as_ptr());
        roles.clear();
        roles.extend(out7.role[..n].iter().map(|&r| to[lab7::roles::norm(r) as usize]));
        roles.resize(n + 64, NONE);
        // SAFETY: the engine keeps its lanes until the next parse, readable from 64 tokens in front to 256 behind.
        let (frames, own_keys, near) = unsafe {
            (std::slice::from_raw_parts(x.depth.sub(1), n + 97), std::slice::from_raw_parts(x.key, n + 96), std::slice::from_raw_parts(x.span, n + 96))
        };
        // The engine gives `=` level 3 and the bodies of functions and classes 14, v4 gives all of them 15.
        keys.clear();
        keys.extend_from_slice(own_keys);
        for i in 0..n {
            if matches!(roles[i], ASSIGN | INIT | DEFAULT | FIELD | FNBODY | CLASS_BODY) {
                keys[i] |= 15;
            }
        }
        let f = x.far.expect("closers of long brackets");
        let words = n.div_ceil(64);
        let count = if words == 0 { 0 } else { f.rank[words - 1] + f.mask[words - 1].count_ones() };
        // The engine's list also has entries for closing brackets, which mean nothing. v4 has none, and my view relies on that: the
        // `:` of `? :` closes a frame and has a right side as well.
        let own = Far { mask: &f.mask[..words], rank: &f.rank[..words], to: &f.to[..count as usize] };
        let (mut mask, mut rank, mut ends) = (vec![0u64; words], vec![0u32; words], Vec::new());
        for w in 0..words {
            rank[w] = ends.len() as u32;
            for bit in (0..64).filter(|&bit| own.mask[w] >> bit & 1 != 0) {
                let i = w * 64 + bit;
                if frames[i + 1] > frames[i] {
                    mask[w] |= 1 << bit;
                    ends.push(own.to[own.rank[w] as usize + (own.mask[w] & ((1 << bit) - 1)).count_ones() as usize]);
                }
            }
        }
        let far = Far { mask: &mask, rank: &rank, to: &ends };
        // SAFETY: the same tokens, lanes at least as long as v4's.
        let b = unsafe {
            a.with_lanes(|l| {
                (l.raw, l.frames, l.levels, l.near, l.far) = (&roles, frames, &keys, near, far);
            })
        };
        // 1.
        let mut differ = [false; 7];
        for i in 0..n {
            differ[0] |= NORM[a.raw[i] as usize] != roles[i];
            differ[1] |= a.frames[i] != frames[i];
            differ[2] |= a.levels[i] != keys[i];
            // For the other tokens this byte says something, too, but it is no part of the tree.
            differ[3] |= SPAN[roles[i] as usize] && a.near[i] != near[i];
        }
        differ[4] = a.far.mask != far.mask;
        differ[5] = a.far.rank != far.rank;
        differ[6] = a.far.to != far.to;
        for (sum, d) in lanes.iter_mut().zip(differ) {
            *sum += d as usize;
        }
        if differ.contains(&true) {
            if lanes.iter().sum::<usize>() < 40 * show {
                println!("LANES {path}: {:?}", ["role", "depth", "key", "span", "mask", "rank", "to"].iter().zip(differ).filter(|x| x.1).map(|x| x.0).collect::<Vec<_>>());
                for i in (0..n).filter(|&i| NORM[a.raw[i] as usize] != roles[i] || a.frames[i] != frames[i] || a.levels[i] != keys[i] || SPAN[roles[i] as usize] && a.near[i] != near[i]).take(show) {
                    println!(
                        "   token {i} {:?}: v4 {} {} {} {}, engine {} {} {} {}",
                        a.text(i).chars().take(20).collect::<String>(),
                        NAMES[a.role(i) as usize], a.frames[i], a.levels[i], a.near[i],
                        lab7::roles::NAMES[out7.role[i] as usize], frames[i], keys[i], near[i]
                    );
                }
            }
        } else {
            same_lanes += 1;
        }
        // 2.
        let mut wrong = false;
        for (name, run) in &mut tasks {
            if name.starts_with("build") {
                continue; // has no number, see below
            }
            *NOW.lock().unwrap() = format!("{name} {path}");
            let (x, y) = (run(&a, &tokens), run(&b, &tokens));
            if x != y {
                wrong = true;
                *wrong_tasks.entry(name.clone()).or_default() += 1;
                println!("DIFFER {name} {path}");
            }
        }
        // 3.
        let mut w = Collect::default();
        w.visit_program(&want);
        for builder in builders() {
            mine.reset();
            // SAFETY: the engine has accepted the file.
            let got = unsafe { (builder.run)(&b, &tokens, src, input.module, &mine, &mut scratch) };
            let mut g = Collect::default();
            g.visit_program(&got);
            if !got.content_eq(&want) || g.nodes != w.nodes {
                wrong = true;
                println!("DIFFER build {} {path}", builder.name);
            }
        }
        bad += wrong as usize;
        before = Some(input);
    }
    drop(before);
    for ((i, fell, name), k) in left {
        println!("behind + {i}{}: {name} {k}", if fell { " (recursive descent)" } else { "" });
    }
    println!(
        "{files} files compared, {} skipped, {bad} differ; {tokens_all} tokens, {fell} by recursive descent; skipped: {oxc_no} by oxc, {v4_no} by v4, {seven_no} by the engine; \
         all lanes equal in {same_lanes}, different in role {}, depth {}, key {}, span {}, far {} {} {}; {wrong_tasks:?}",
        oxc_no + v4_no + seven_no, lanes[0], lanes[1], lanes[2], lanes[3], lanes[4], lanes[5], lanes[6]
    );
}
