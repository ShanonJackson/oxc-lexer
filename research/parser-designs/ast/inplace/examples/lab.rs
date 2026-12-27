//! Experiments: what single loops of a builder cost on real lanes.
#![allow(unsafe_op_in_unsafe_fn, dead_code, clippy::all)]
use ast_common::kinds as k;
use ast_common::leaves::{Leaves, most};
use ast_common::raw::Val;
use ast_common::{Input, PAD};
use core::arch::x86_64::*;
use joined::pda::auto::{PASSES, Pda};
use joined::read::RIGHT;
use joined::roles::*;
use joined::tape::{Out, Tape};
use oxc_allocator::Allocator;
use oxc_lexer::{LexOptions, Lexer, Tokens};
use oxc_span::SourceType;

fn tick() -> u64 {
    unsafe {
        _mm_lfence();
        let t = _rdtsc();
        _mm_lfence();
        t
    }
}
fn cycles_per_tick() -> f64 {
    let mut best = f64::MAX;
    for _ in 0..300 {
        let n: u64 = 4000;
        let t = tick();
        unsafe {
            std::arch::asm!("2:", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}",
                "dec {n}", "jnz 2b", x = inout(reg) 3u64 => _, n = inout(reg) n => _, options(nomem, nostack));
        }
        best = best.min((tick() - t) as f64 / (n as f64 * 24.0));
    }
    1.0 / best
}

fn pin(core: usize) {
    unsafe extern "C" {
        fn sched_setaffinity(pid: i32, len: usize, mask: *const u64) -> i32;
    }
    let mask = [1u64 << core, 0];
    unsafe { sched_setaffinity(0, 16, mask.as_ptr()) };
}

struct File {
    path: String,
    bytes: Vec<u8>,
    len: usize,
    module: bool,
}
fn walk(p: &std::path::Path, out: &mut Vec<String>) {
    if p.is_dir() {
        for e in std::fs::read_dir(p).unwrap().flatten() {
            walk(&e.path(), out)
        }
    } else if matches!(p.extension().and_then(|x| x.to_str()), Some("js" | "mjs" | "cjs")) {
        out.push(p.to_str().unwrap().into())
    }
}

/// What the loops read and write, per token.
struct Lanes {
    code: Vec<u8>,
    /// Distance back to the token in front of the value (negative), 0 if far.
    back: Vec<i8>,
    last: Vec<u8>,
    chain: Vec<u8>,
    limit: Vec<u8>,
    key1: Vec<u8>,
    place: Vec<u32>,
}

const TRANSPARENT: u8 = 0;

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Row {
    tag: [u64; 2],
    small: [u32; 4],
    size: [u64; 2],
    grow: u32,
    right: u32,
    kind: u32,
    pad: u32,
}
static mut TABLE: [Row; 256] = [Row { tag: [0; 2], small: [0; 4], size: [0; 2], grow: 0, right: 0, kind: 0, pad: 0 }; 256];

fn row(code: u8, tag: u8, size: u32, right: u32, small: u32) {
    unsafe {
        TABLE[code as usize] = Row { tag: [tag as u64, 0], small: [0, 0, 0, small], size: [0, size as u64], grow: size, right, kind: 0, pad: 0 };
    }
}

fn expression(role: u8) -> bool {
    matches!(
        role,
        BIN | ASSIGN | COND_Q | CALL | NEWARGS | INDEX | TAGGED | TAG_HEAD | POSTFIX | GROUP | ARRAY | OBJECT | TPL_HEAD | UNARY | PREFIX | AWAIT | YIELD
            | NEW | FN_EXPR | CLASS_EXPR | ARROW | SPREAD | PROP_COLON | SHORT
    )
}

/// Distances back, 32 tokens at a time.
#[inline(never)]
unsafe fn backs<const K: usize>(key1: *const u8, limit: *const u8, out: *mut i8, n: usize) {
    let mut i = 0;
    while i < n {
        let key = _mm256_loadu_si256(key1.add(i).cast());
        let mut best = _mm256_setzero_si256();
        let mut d = K;
        while d > 0 {
            let t = _mm256_sub_epi8(key, _mm256_loadu_si256(limit.add(i).sub(d).cast()));
            best = _mm256_max_epi8(best, _mm256_sign_epi8(_mm256_set1_epi8((K + 1 - d) as i8), t));
            d -= 1;
        }
        let far = _mm256_cmpeq_epi8(best, _mm256_setzero_si256());
        // K + 1 - d becomes -d
        _mm256_storeu_si256(out.add(i).cast(), _mm256_andnot_si256(far, _mm256_sub_epi8(best, _mm256_set1_epi8(K as i8 + 1))));
        i += 32;
    }
}

struct Work {
    arena: *mut u8,
    n: usize,
}

/// Only the memory: 48 bytes for each event, nothing else.
#[inline(never)]
unsafe fn floor(events: usize, w: &mut Work) {
    let x = _mm256_set1_epi64x(events as i64);
    let y = _mm256_castsi256_si128(x);
    let mut at = w.arena.add(w.n);
    for _ in 0..events {
        _mm256_storeu_si256(at.cast(), x);
        _mm_storeu_si128(at.add(32).cast(), y);
        at = at.add(51);
    }
}

/// The uniform loop over the inner nodes of expressions.
#[inline(never)]
unsafe fn uniform<const RING: usize>(masks: &[u64], l: &mut Lanes, spans: *const u64, val: *const u64, w: &mut Work) -> usize {
    uniform_at::<RING>(masks, 0, l, spans, val, w)
}
#[inline(never)]
unsafe fn uniform_at<const RING: usize>(masks: &[u64], from: usize, l: &mut Lanes, spans: *const u64, val: *const u64, w: &mut Work) -> usize {
    let mut n = w.n;
    let arena = w.arena;
    let ctl = _mm_setr_epi8(0, -1, -1, -1, -1, -1, -1, -1, 1, 2, 3, 4, 5, 6, 7, -1);
    let four = _mm_setr_epi32(4, 0, 0, 0);
    let mut ids = _mm_setr_epi32(6, 0, 0, 0);
    let mut bv = _mm_set_epi64x(arena.add(n) as i64, 0);
    let (code, back, last, chain, place) = (l.code.as_ptr().add(64), l.back.as_ptr().add(64), l.last.as_ptr().add(64), l.chain.as_ptr().add(64), l.place.as_mut_ptr().add(64));
    let table = (&raw const TABLE).cast::<u8>();
    for (j, &m) in masks.iter().enumerate() {
        let mut m = m;
        let at = 64 * j + from;
        let (code, back, last, chain) = (code.add(at), back.add(at), last.add(at), chain.add(at));
        let (place, spans, val) = (place.add(at), spans.add(at), val.add(at));
        while m != 0 {
            let k = m.trailing_zeros() as usize;
            m &= m - 1;
            let t = table.add(*code.add(k) as usize * 64);
            let p = k as isize + *back.add(k) as isize;
            let f = arena.add(*place.offset(p) as usize);
            let left = _mm_loadu_si128(f.cast());
            let v = _mm_or_si128(bv, _mm_load_si128(t.cast()));
            _mm_storeu_si128(arena.add(n + 16).cast(), left);
            _mm_storeu_si128(f.cast(), v);
            let h = _mm_loadl_epi64(spans.offset(p + 1).cast());
            let e = k + *last.add(k) as usize;
            let h = _mm_blend_epi32::<2>(h, _mm_loadu_si128(spans.add(e).cast()));
            let g = _mm_or_si128(ids, _mm_load_si128(t.add(16).cast()));
            _mm_storeu_si128(arena.add(n).cast(), _mm_unpacklo_epi64(h, _mm_shuffle_epi32::<0b11_01_11_00>(g)));
            ids = _mm_add_epi32(ids, four);
            let q = n + *t.add(52).cast::<u32>() as usize;
            *place.add(k) = q as u32;
            let c = k + *chain.add(k) as usize;
            let x = _mm_shuffle_epi8(_mm_loadl_epi64(val.add(c).cast()), ctl);
            _mm_storeu_si128(arena.add(q).cast(), x);
            n += *t.add(48).cast::<u32>() as usize;
            bv = _mm_add_epi64(bv, _mm_load_si128(t.add(32).cast()));
        }
        if RING > 0 && n > w.n + RING {
            n = w.n;
            bv = _mm_set_epi64x(arena.add(n) as i64, 0);
        }
    }
    let used = n - w.n;
    w.n = n;
    used
}

/// One jump per event into one of up to 48 places with a little different work each.
#[inline(never)]
unsafe fn jumps(masks: &[u64], code: *const u8, sink: *mut u64) -> u64 {
    let mut acc = 1u64;
    for (j, &m) in masks.iter().enumerate() {
        let mut m = m;
        let code = code.add(64 * j);
        while m != 0 {
            let k = m.trailing_zeros() as usize;
            m &= m - 1;
            macro_rules! arms { ($($n:literal)+) => { match *code.add(k) { $($n => { std::arch::asm!("add {a}, {n}", "mov [{s} + 8 * {n}], {a}", a = inout(reg) acc, s = in(reg) sink, n = const $n, options(nostack)); })+ _ => std::hint::unreachable_unchecked() } }; }
            arms!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47);
        }
    }
    acc
}
/// The same without the jump.
#[inline(never)]
unsafe fn no_jumps(masks: &[u64], code: *const u8, sink: *mut u64) -> u64 {
    let mut acc = 1u64;
    for (j, &m) in masks.iter().enumerate() {
        let mut m = m;
        let code = code.add(64 * j);
        while m != 0 {
            let k = m.trailing_zeros() as usize;
            m &= m - 1;
            let c = *code.add(k) as usize;
            acc += c as u64;
            sink.add(c).write_volatile(acc);
        }
    }
    acc
}

/// Which of the experiments with jumps: every role by itself, similar ones together, only the odd ones.
fn arm(which: usize, r: u8, k1: u8, stmt: bool) -> Option<u8> {
    let list: &[u8] = &[
        BIN, ASSIGN, COND_Q, INDEX, PROP_COLON, UNARY, PREFIX, POSTFIX, AWAIT, YIELD, GROUP, SPREAD, NEW, COND_C, CALL, NEWARGS, ARRAY, OBJECT, SEP, DSEP, INIT, VAR, RETURN, THROW, IF, HEAD, ELSE, FOR, FOR_HEAD, FOR_SEMI, WHILE,
        BLOCK, FNBODY, PARAMS, FN_DECL, FN_EXPR, ARROW, ARROW_PARAMS, TPL_HEAD, TPL_MID, SEQ, CLASS_BODY, KEY, SHORT, LABEL_COLON, CASE_COLON,
    ];
    let _ = k1;
    let at = list.iter().position(|&x| x == r);
    let odd = r >= 48 && !matches!(r, POSTFIX | DOT | NAME | BIND | KEY | LABEL | PREFIX | SPREAD | SEP | COND_C | PROP_COLON) && r < 128 || r >= 128 && !matches!(r, CALL | NEWARGS | INDEX | GROUP | ARRAY | OBJECT) && r < 255;
    match which {
        // Everything but leaves, closers and semicolons, and the first token of an expression statement.
        0 => {
            if stmt && at.is_none() {
                Some(46)
            } else if r == KEY || r == DOT || r == NAME || r == CLOSE || r == SEMI || r == TPL_TAIL || at.is_none() && !odd {
                None
            } else {
                Some(at.map_or(47, |a| a as u8))
            }
        }
        // Similar ones together
        1 => match r {
            BIN | ASSIGN | COND_Q | INDEX | PROP_COLON | UNARY | PREFIX | POSTFIX | AWAIT | YIELD | GROUP | SPREAD => Some(0),
            CALL | NEWARGS | ARRAY | OBJECT => Some(1),
            _ => arm(0, r, k1, stmt),
        },
        // Without the most frequent
        2 => match arm(1, r, k1, stmt) {
            Some(0) | Some(1) => None,
            _ if r == SEP => None,
            x => x,
        },
        _ => match arm(1, r, k1, stmt) {
            Some(0) => Some(0),
            _ => None,
        },
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut files = vec![];
    let mut limit = 2_500_000;
    let mut rounds = 5;
    let mut anchor = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--tokens" => limit = it.next().unwrap().parse().unwrap(),
            "--anchor" => anchor = true,
            "--rounds" => rounds = it.next().unwrap().parse().unwrap(),
            _ => walk(a.as_ref(), &mut files),
        }
    }
    let hash = |s: &str| s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    files.sort_by_cached_key(|f| (hash(f), f.clone()));
    pin(3);
    let c = cycles_per_tick();
    unsafe {
        use oxc_ast::ast::*;
        macro_rules! tag { ($x:ident) => { ast_common::tag!(Expression::$x) }; }
        for i in 0..=255u8 {
            row(i, 0, 32, 16, 0);
        }
        // Binary operators by kind go to 0x80.. in this experiment.
        row(BIN, tag!(BinaryExpression), 48, 32, 0);
        row(ASSIGN, tag!(AssignmentExpression), 48, 32, 0);
        row(COND_Q, tag!(ConditionalExpression), 64, 32, 0);
        row(CALL, tag!(CallExpression), 64, 32, 0);
        row(NEWARGS, tag!(CallExpression), 64, 32, 0);
        row(INDEX, tag!(ComputedMemberExpression), 48, 32, 0);
        row(PROP_COLON, 0, 48, 32, 0);
        row(ARRAY, tag!(ArrayExpression), 40, 16, 0);
        row(OBJECT, tag!(ObjectExpression), 40, 16, 0);
        row(FN_EXPR, tag!(FunctionExpression), 96, 48, 0);
        row(CLASS_EXPR, tag!(ClassExpression), 144, 80, 0);
        row(ARROW, tag!(ArrowFunctionExpression), 64, 40, 0);
        row(GROUP, tag!(ParenthesizedExpression), 32, 16, 0);
        row(UNARY, tag!(UnaryExpression), 32, 16, 0);
        let _ = TRANSPARENT;
    }
    for minified in [false, true] {
        let mut list = vec![];
        let mut total = 0;
        let (mut tokens, mut lexer) = (Tokens::new(), Lexer::new());
        for f in &files {
            if total >= limit {
                break;
            }
            let Ok(mut b) = std::fs::read(f) else { continue };
            if std::str::from_utf8(&b).is_err() {
                continue;
            }
            let len = b.len();
            let lines = b.iter().filter(|&&c| c == b'\n').count();
            if (len > 200 * (1 + lines)) != minified {
                continue;
            }
            b.resize(len + PAD, 0);
            let module = f.ends_with(".mjs") || b.windows(7).any(|w| w == b"import " || w == b"export ");
            lexer.lex(&b, len, LexOptions { source_type_module: module, ..Default::default() }, &mut tokens);
            total += tokens.token_count();
            list.push(File { path: f.clone(), bytes: b, len, module });
        }
        if list.is_empty() {
            continue;
        }
        run(&list, c, rounds, minified, anchor);
    }
}

fn run(list: &[File], c: f64, rounds: usize, minified: bool, anchor: bool) {
    let largest = list.iter().map(|f| f.len).max().unwrap();
    let mut fixed: Vec<u64> = if anchor { Vec::with_capacity(64 * largest + 100_000) } else { vec![] };
    let (mut tokens, mut lexer) = (Tokens::new(), Lexer::new());
    let (mut pda, mut out, mut pad) = (Pda::default(), Out::with_len(0), Vec::new());
    let mut allocator = Allocator::default();
    let mut val: Vec<Val> = vec![];
    let mut illegal = vec![];
    let mut names: Vec<String> = PASSES.iter().map(|s| s.to_string()).collect();
    names.extend(["leaves", "back", "uniform", "ring", "ring again", "floor", "again", "block hot", "block cold", "jumps 0", "none 0", "jumps 1", "none 1", "jumps 2", "none 2", "jumps 3", "none 3"].map(String::from));
    let mut best = vec![f64::MAX; names.len()];
    let mut l = Lanes { code: vec![], back: vec![], last: vec![], chain: vec![], limit: vec![], key1: vec![], place: vec![] };
    let (mut events, mut far, mut n_all) = (0usize, 0usize, 0usize);
    let mut dist = [0usize; 32];
    let mut jump_events = [0usize; 4];
    for round in 0..rounds {
        let mut sum = vec![0u64; names.len()];
        (events, far, n_all) = (0, 0, 0);
        jump_events = [0; 4];
        for f in list {
            allocator.reset();
            lexer.lex(&f.bytes, f.len, LexOptions { source_type_module: f.module, ..Default::default() }, &mut tokens);
            let text = unsafe { std::str::from_utf8_unchecked(&f.bytes[..f.len]) };
            let input = unsafe { Input::new(text, &allocator, &tokens, if f.module { SourceType::mjs() } else { SourceType::cjs() }, &mut pad) };
            let n = input.n;
            if out.role.len() < n + 192 {
                out = Out::with_len(2 * n + 192);
            }
            let kinds = unsafe { std::slice::from_raw_parts(input.kinds.as_ptr().sub(64), n + 192) };
            let t = Tape { kinds: input.kinds, spans: input.spans, src: &f.bytes, n, module: f.module, pad: kinds, own: &[] };
            let mut before = tick();
            let mut part = vec![0u64; names.len()];
            let ok = pda.parse_timed(&t, &mut out, &mut |m| {
                let now = tick();
                if m > 0 {
                    part[m - 1] += now - before;
                }
                before = now;
            });
            if ok.is_err() {
                continue;
            }
            n_all += n;
            let a = pda.ast(&t, out.role.as_ptr());
            if val.len() < n + 200 {
                val = vec![Val(0); 2 * n + 200];
            }
            let size = most(&input) + 400 * n + 65536;
            let block = allocator.alloc_layout(std::alloc::Layout::from_size_align(size, 64).unwrap()).as_ptr();
            let block = if anchor { fixed.as_mut_ptr().cast::<u8>().wrapping_add(4096 - fixed.as_ptr() as usize % 4096) } else { block };
            unsafe {
                let t0 = tick();
                let mut leaves = Leaves::new(&input, val.as_mut_ptr().add(2), block, std::mem::take(&mut illegal));
                leaves.all(&input);
                illegal = std::mem::take(&mut leaves.illegal);
                part[8] = tick() - t0;
                // What later comes out of lanes: not timed.
                if l.code.len() < n + 256 {
                    l = Lanes {
                        code: vec![0; 2 * n + 256],
                        back: vec![0; 2 * n + 256],
                        last: vec![0; 2 * n + 256],
                        chain: vec![0; 2 * n + 256],
                        limit: vec![0; 2 * n + 256],
                        key1: vec![0; 2 * n + 256],
                        place: vec![0; 2 * n + 256],
                    };
                }
                let mut masks = vec![0u64; n / 64 + 2];
                for i in 0..64 {
                    l.limit[i] = 0;
                    l.place[i] = 0;
                }
                l.limit[63] = 1;
                let leaf = |i: usize| {
                    let r = *a.role.add(i);
                    matches!(r, REF | LIT | THIS | SUPER | NAME | DOT | BIND | KEY)
                };
                for i in 0..n + 32 {
                    let r = if i < n { *a.role.add(i) } else { CLOSE };
                    let (d, key) = (*a.depth.add(i), *a.key.add(i));
                    let bound = match r {
                        BIN => (key & 15).min(13),
                        CLOSE | REF | LIT | THIS | SUPER | NAME | DOT | BIND | KEY | LABEL | POSTFIX | TPL_TAIL => 15,
                        _ if joined::roles::NAMES[r as usize] != "?" && r >= 128 && r < 154 => 0,
                        COND_Q => 0,
                        _ => RIGHT[r as usize],
                    };
                    l.limit[64 + i] = (d << 4).wrapping_add(bound + 1);
                    l.key1[64 + i] = key.wrapping_add(1);
                    l.code[64 + i] = r;
                    let s = *a.span.add(i);
                    l.last[64 + i] = if r >= 128 && r < 154 { s } else { s.saturating_sub(1) };
                    let mut c = 0;
                    while c < 9 && i + 1 + c < n && leaf(i + 1 + c) {
                        c += 1;
                    }
                    l.chain[64 + i] = c.max(1) as u8;
                    l.place[64 + i] = 0;
                    if i < n && expression(r) {
                        masks[i / 64] |= 1 << (i % 64);
                    }
                }
                let t0 = tick();
                backs::<12>(l.key1.as_ptr().add(64), l.limit.as_ptr().add(64), l.back.as_mut_ptr().add(64), n);
                part[9] = tick() - t0;
                for w in 0..n.div_ceil(64) {
                    let mut m = masks[w];
                    while m != 0 {
                        let i = 64 * w + m.trailing_zeros() as usize;
                        m &= m - 1;
                        events += 1;
                        let b = l.back[64 + i];
                        far += (b == 0) as usize;
                        if round == 0 {
                            dist[-(b as i32) as usize] += 1;
                        }
                    }
                }
                let mut work = Work { arena: block, n: (leaves.bump as usize - block as usize).next_multiple_of(64) + 64 };
                let t0 = tick();
                let from = work.n;
                uniform::<0>(&masks[..n.div_ceil(64)], &mut l, input.spans.as_ptr().cast(), val.as_ptr().add(2).cast(), &mut work);
                part[10] = tick() - t0;
                work.n = from;
                let t0 = tick();
                uniform::<8192>(&masks[..n.div_ceil(64)], &mut l, input.spans.as_ptr().cast(), val.as_ptr().add(2).cast(), &mut work);
                part[11] = tick() - t0;
                work.n = from;
                let t0 = tick();
                uniform::<8192>(&masks[..n.div_ceil(64)], &mut l, input.spans.as_ptr().cast(), val.as_ptr().add(2).cast(), &mut work);
                part[12] = tick() - t0;
                let ev: usize = masks.iter().map(|m| m.count_ones() as usize).sum();
                work.n = (from + 100 * n).next_multiple_of(64);
                let t0 = tick();
                floor(ev, &mut work);
                part[13] = tick() - t0;
                work.n = from;
                let t0 = tick();
                uniform::<0>(&masks[..n.div_ceil(64)], &mut l, input.spans.as_ptr().cast(), val.as_ptr().add(2).cast(), &mut work);
                part[14] = tick() - t0;
                work.n = from;
                let words = n.div_ceil(64);
                let mut w0 = 0;
                while w0 < words {
                    let w1 = (w0 + 16).min(words);
                    let start = work.n;
                    for turn in 0..3 {
                        work.n = start;
                        let t0 = tick();
                        uniform_at::<0>(&masks[w0..w1], 64 * w0, &mut l, input.spans.as_ptr().cast(), val.as_ptr().add(2).cast(), &mut work);
                        let t = tick() - t0;
                        if turn == 2 {
                            part[15] += t;
                        }
                        if turn == 0 {
                            part[16] += t;
                        }
                    }
                    w0 = w1;
                }
            }
            unsafe {
                let mut sink = [0u64; 64];
                for which in 0..4 {
                    let mut masks = vec![0u64; n / 64 + 1];
                    for i in 0..n {
                        let r = *a.role.add(i);
                        let before = if i == 0 { SEMI } else { *a.role.add(i - 1) };
                        let starts = matches!(r, REF | LIT | THIS | SUPER | GROUP | UNARY | PREFIX | NEW | AWAIT | TPL_HEAD | ARRAY);
                        let stmt = starts && (matches!(before, SEMI | EMPTY | BLOCK | FNBODY | CLOSE | ELSE | DO | LABEL_COLON | CASE_COLON) || *a.key.add(i) & 15 == 1);
                        if let Some(c) = arm(which, r, 0, stmt) {
                            l.code[64 + i] = c;
                            masks[i / 64] |= 1 << (i % 64);
                        }
                    }
                    jump_events[which] += masks.iter().map(|m| m.count_ones() as usize).sum::<usize>();
                    std::hint::black_box(no_jumps(&masks, l.code.as_ptr().add(64), sink.as_mut_ptr()));
                    let t0 = tick();
                    std::hint::black_box(jumps(&masks, l.code.as_ptr().add(64), sink.as_mut_ptr()));
                    part[17 + 2 * which] = tick() - t0;
                    let t0 = tick();
                    std::hint::black_box(no_jumps(&masks, l.code.as_ptr().add(64), sink.as_mut_ptr()));
                    part[18 + 2 * which] = tick() - t0;
                }
            }
            for (s, p) in sum.iter_mut().zip(&part) {
                *s += p;
            }
        }
        for (b, s) in best.iter_mut().zip(&sum) {
            *b = b.min(*s as f64 * c / n_all as f64);
        }
    }
    println!("\n{}: {} files, {n_all} tokens", if minified { "minified" } else { "plain" }, list.len());
    for (name, b) in names.iter().zip(&best) {
        println!("  {name:<12} {b:7.2}");
    }
    println!("  {:.3} events per token, {:.1} % far, uniform {:.1} cycles per event", events as f64 / n_all as f64, 100.0 * far as f64 / events as f64, best[10] * n_all as f64 / events as f64);
    for w in 0..4 {
        println!("  jumps {w}: {:.1} events per 100 tokens, {:.2} cycles per event more than without", 100.0 * jump_events[w] as f64 / n_all as f64, (best[17 + 2 * w] - best[18 + 2 * w]) * n_all as f64 / jump_events[w] as f64);
    }
    let all: usize = dist.iter().sum();
    println!("  {}", dist.iter().enumerate().map(|(d, x)| format!("{d}:{:.1}", 100.0 * *x as f64 / all as f64)).collect::<Vec<_>>().join(" "));
}
