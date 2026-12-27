//! Wrong tapes: whatever is not `unsafe` has to get through them without touching memory outside of the lanes.
//!
//! `wrong <rounds> <file or directory>...` takes the tape of each file, damages single entries or a whole lane, and puts every
//! lane directly in front of (or behind) a page without access. Each consumer then runs in a process of its own. Wrong answers, a panic, an
//! endless loop and a full stack are what may happen; a signal for a bad address or an overrun buffer is an error.
use lab::access;
use lab::index::Functions;
use lab::input::{Input, collect, load};
use lab::oracle::fix_module;
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::tapes::{Task, tasks};
use lab::view::{Ast, Far, Reader};
use oxc_lexer::Tokens;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

mod sys {
    unsafe extern "C" {
        pub fn mmap(at: *mut u8, len: usize, access: i32, flags: i32, file: i32, offset: i64) -> *mut u8;
        pub fn munmap(at: *mut u8, len: usize) -> i32;
        pub fn mprotect(at: *mut u8, len: usize, access: i32) -> i32;
        pub fn fork() -> i32;
        pub fn waitpid(id: i32, status: *mut i32, options: i32) -> i32;
        pub fn _exit(code: i32) -> !;
        pub fn setitimer(which: i32, new: *const [i64; 4], old: *mut [i64; 4]) -> i32;
    }
}
const PAGE: usize = 4096;
static CHILD: AtomicBool = AtomicBool::new(false);

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33) as usize % n.max(1)
    }
}

/// Copies between pages without access.
#[derive(Default)]
struct Guarded(Vec<(*mut u8, usize)>);
impl Guarded {
    /// At the end of its room, or at the start.
    fn copy<T: Copy>(&mut self, x: &[T], start: bool) -> &'static mut [T] {
        let bytes = size_of_val(x);
        let room = bytes.div_ceil(PAGE).max(1) * PAGE;
        // SAFETY: fresh pages, used as long as this value lives.
        unsafe {
            let p = sys::mmap(std::ptr::null_mut(), room + 2 * PAGE, 0, 0x22, -1, 0);
            assert!(p as isize != -1 && sys::mprotect(p.add(PAGE), room, 3) == 0);
            self.0.push((p, room + 2 * PAGE));
            let to = p.add(PAGE + if start { 0 } else { room - bytes }).cast::<T>();
            std::ptr::copy_nonoverlapping(x.as_ptr(), to, x.len());
            std::slice::from_raw_parts_mut(to, x.len())
        }
    }
}
impl Drop for Guarded {
    fn drop(&mut self) {
        for &(p, len) in &self.0 {
            // SAFETY: mapped above.
            unsafe { sys::munmap(p, len) };
        }
    }
}

/// Damages one lane: an entry, a run of them or all.
fn spoil<T: Copy>(r: &mut Rng, x: &mut [T], any: impl Fn(&mut Rng, T) -> T) {
    if x.is_empty() {
        return;
    }
    match r.below(12) {
        0 => x.iter_mut().for_each(|x| *x = any(r, *x)),
        1 => x.rotate_right(1),
        2 => {
            let (i, len) = (r.below(x.len()), 1 + r.below(40));
            let to = (i + len).min(x.len());
            x[i..to].iter_mut().for_each(|x| *x = any(r, *x));
        }
        3..6 => {
            // An entry from elsewhere.
            let (i, j) = (r.below(x.len()), r.below(x.len()));
            x[i] = x[j];
        }
        _ => {
            let i = r.below(x.len());
            x[i] = any(r, x[i]);
        }
    }
}

/// Every question of the typed API and of the level below, about every token.
fn ask(a: &Ast, _: &Tokens) -> u64 {
    let mut x = 0usize;
    for i in 0..a.n {
        x += a.enclosing_function(i).unwrap_or(0) + a.opener(i).unwrap_or(0) + a.newline_before(i) as usize;
        if let Some(n) = a.node_of(i) {
            x += n.text().len() + n.parent().map_or(0, |p| p.at as usize);
            n.for_each_child(|c| x += c.end as usize);
        }
    }
    x as u64
}
fn calls(a: &Ast, _: &Tokens) -> u64 {
    let mut f = Functions::default();
    f.build(a);
    let mut x = 0;
    for i in 0..a.n {
        if a.role(i) == lab::roles::CALL {
            x += f.around(i).map_or(0, |f| f.body) as u64;
            std::hint::black_box(access::tape::<7>(a, &f, i));
        }
    }
    x
}

const ENDS: [&str; 6] = ["finished", "panic", "endless", "full stack", "OVERRUN", "BAD ADDRESS"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rounds: u64 = args[0].parse().expect("wrong <rounds> <file>...");
    let first: u64 = std::env::var("FROM").map_or(0, |x| x.parse().unwrap());
    let only = std::env::var("ONLY").unwrap_or_default();
    std::panic::set_hook(Box::new(|x| {
        let x = x.to_string();
        if CHILD.load(Ordering::Relaxed) {
            if std::env::var("SAY").is_ok() {
                eprintln!("{x}");
            }
            // The printer cuts its buffer at the end of the output.
            // SAFETY: ends this process.
            unsafe { sys::_exit(if x.contains("print.rs") && x.contains("range end index") { 4 } else { 1 }) }
        }
        eprintln!("{x}");
    }));
    let mut all: Vec<Task> = tasks().into_iter().filter(|t| !t.0.starts_with("build") && !t.0.starts_with("parts")).collect();
    all.push(("ask: every token".into(), Box::new(ask)));
    all.push(("ask: every call".into(), Box::new(calls)));
    all.retain(|t| t.0.contains(&only));
    if std::env::var("CONTROL").is_ok() {
        // SAFETY: none, they read one entry too far and one too early: with every lane at the end or at the start of its pages
        // each tape has to stop one of them.
        all.push(("control: behind the roles".into(), Box::new(|a, _| unsafe { a.raw.as_ptr().add(a.raw.len()).read_volatile() as u64 })));
        all.push(("control: before the levels".into(), Box::new(|a, _| unsafe { a.levels.as_ptr().sub(1).read_volatile() as u64 })));
    }
    let mut sums: BTreeMap<String, [u32; 6]> = BTreeMap::new();
    let limit: i64 = std::env::var("MICROS").map_or(50_000, |x| x.parse().unwrap());
    // SAFETY: a page that child and parent share.
    let shared = unsafe { sys::mmap(std::ptr::null_mut(), PAGE, 3, 0x21, -1, 0) }.cast::<usize>();
    let begin = std::time::Instant::now();
    let seconds: u64 = std::env::var("SECONDS").map_or(80, |x| x.parse().unwrap());
    let (mut files, mut p, mut tokens) = (0, Reader::default(), Tokens::new());
    for path in collect(args.into_iter().skip(1)) {
        let mut input: Input = load(&path);
        fix_module(&mut input);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if t.n == 0 || !p.parse(&t, &mut out) {
            continue;
        }
        files += 1;
        // SAFETY: the lanes of this parse.
        let a = unsafe { p.ast(&t, &out) };
        for round in first..first + rounds {
            if begin.elapsed().as_secs() > seconds {
                break;
            }
            let mut r = Rng((round + 1).wrapping_mul(0x2545_F491_4F6C_DD1D) ^ a.n as u64);
            let (mut g, start, n) = (Guarded::default(), r.below(3) == 0, a.n);
            let raw = g.copy(&a.raw[..n + 64], start);
            let frames = g.copy(&a.frames[..n + 97], start);
            let levels = g.copy(&a.levels[..n + 96], start);
            let links = g.copy(if lab::SPANS { &[] } else { &a.links[..n + 64] }, start);
            let near = g.copy(if lab::SPANS { &a.near[..n + 96] } else { &[] }, start);
            let (mask, rank, to) = (g.copy(a.far.mask, start), g.copy(a.far.rank, start), g.copy(a.far.to, start));
            let place = |r: &mut Rng, x: u32| match r.below(6) {
                0 => u32::MAX,
                1 => n as u32 + r.below(200) as u32,
                2 => x.wrapping_add(1),
                3 => x.wrapping_sub(1),
                _ => r.below(n) as u32,
            };
            let near_by = |r: &mut Rng, x: u8| match r.below(4) {
                0 => x.wrapping_add(1),
                1 => x.wrapping_sub(1),
                _ => r.below(256) as u8,
            };
            // Round 0 has a right tape: nothing may happen but the end.
            for _ in 0..if round == 0 { 0 } else { 1 + r.below(6) } {
                match r.below(if lab::SPANS { 8 } else { 4 }) {
                    0 | 4 => {
                        // Mostly codes that exist.
                        let codes = if r.below(8) == 0 { 256 } else { 160 };
                        spoil(&mut r, raw, |r, _| r.below(codes) as u8)
                    }
                    1 => spoil(&mut r, frames, near_by),
                    2 => spoil(&mut r, levels, near_by),
                    3 if !lab::SPANS => spoil(&mut r, links, place),
                    3 | 5 => spoil(&mut r, near, near_by),
                    6 => spoil(&mut r, to, place),
                    _ if r.below(2) == 0 => spoil(&mut r, mask, |r, x| x ^ 1 << r.below(64)),
                    _ => spoil(&mut r, rank, place),
                }
            }
            let (kinds, spans, src) = (g.copy(&a.kinds[..n + 128], start), g.copy(a.spans, start), g.copy(a.src, start));
            // SAFETY: the same lengths; only roles, frames, levels and ends are wrong.
            let w = unsafe {
                a.with_lanes(|l| {
                    (l.raw, l.frames, l.levels, l.links, l.near) = (raw, frames, levels, links, near);
                    l.far = Far { mask, rank, to };
                    (l.kinds, l.spans, l.src) = (kinds, spans, src);
                })
            };
            // One process runs all consumers; whoever ends it is written down, and the next process goes on behind it.
            let mut at = 0;
            while at < all.len() {
                // SAFETY: one thread; the child only computes, writes to the shared word and leaves.
                let status = unsafe {
                    let id = sys::fork();
                    assert!(id >= 0);
                    if id == 0 {
                        CHILD.store(true, Ordering::Relaxed);
                        for (k, (_, run)) in all.iter_mut().enumerate().skip(at) {
                            shared.write_volatile(k);
                            // 50 ms of its own time each; a right run of these small files takes less than one.
                            sys::setitimer(1, &[0, 0, 0, limit], std::ptr::null_mut());
                            std::hint::black_box(run(&w, &tokens));
                        }
                        shared.write_volatile(all.len());
                        sys::_exit(0);
                    }
                    let mut status = 0;
                    assert!(sys::waitpid(id, &mut status, 0) == id);
                    status
                };
                // SAFETY: as above.
                let k = unsafe { shared.read_volatile() };
                for x in &all[at..k] {
                    sums.entry(x.0.clone()).or_default()[0] += 1;
                }
                if k < all.len() {
                    let end = match (status & 127, status >> 8 & 255) {
                        (0, 4) => 4,
                        (0, _) => 1,
                        (26, _) => 2,
                        (6, _) => 3,
                        _ => 5,
                    };
                    sums.entry(all[k].0.clone()).or_default()[end] += 1;
                    if end > 3 || round == 0 {
                        println!("{}: {}, {path}, FROM={round}, signal {}", ENDS[end], all[k].0, status & 127);
                    }
                }
                at = k + 1;
            }
        }
    }
    println!("{files} files, {rounds} rounds each\n{:<52}{}", "", ENDS.map(|x| format!("{x:>12}")).concat());
    for (name, x) in &sums {
        println!("{name:<52}{}", x.map(|x| format!("{x:>12}")).concat());
    }
    let bad: u32 = sums.values().map(|x| x[4] + x[5]).sum();
    println!("{} runs, {bad} touched what is not theirs", sums.values().flatten().sum::<u32>());
}
