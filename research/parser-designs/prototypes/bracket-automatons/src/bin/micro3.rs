//! The automaton step in exact assembly (gen/micro3.py): what stores and streams really cost.
//! full: role, stack x2, link[i], link[o]; nolinko: without link[o]; nolink: role and stack only;
//! thread: 8-byte records and no stack.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::parsers::{Parser, V3};
use lab::skel2_tables::KC;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

core::arch::global_asm!(include_str!("micro3.s"));

#[repr(C)]
struct Ctx {
    base: *mut u8,
    link: *mut u32,
    count: u64,
    i: [u64; 4],
    s: [u64; 4],
}
type K = unsafe extern "C" fn(*const Ctx) -> u64;
macro_rules! ks { ($($n:ident)+) => { unsafe extern "C" { $(fn $n(c: *const Ctx) -> u64;)+ } const KS: &[(&str, K)] = &[$((stringify!($n), $n)),+]; } }
ks!(m3_full_1 m3_full_2 m3_full_3 m3_full_4 m3_nolinko_1 m3_nolinko_2 m3_nolinko_3 m3_nolinko_4 m3_nolink_1 m3_nolink_2 m3_nolink_3 m3_nolink_4 m3_thread_1 m3_thread_2 m3_thread_3);

const STRIDE: usize = (1 << 21) + 64 * 37;
const C: usize = 64;
const D: usize = STRIDE + 64;
const T: usize = 3 * STRIDE + 128;

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let reps = env("REPS", 15);
    let size = T + 64 * 64 * 8 + 64 * 5 + 5 * 2600;
    let arena = unsafe { std::alloc::alloc_zeroed(std::alloc::Layout::from_size_align(size, 4096).unwrap()) };
    // state-major rows of 64 classes, 8 bytes per entry; 48 random states; `next` counts in rows * 64
    let mut x = 88172645463325252u64;
    for e in 0..48 * 64 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let next = (x % 48) * 64;
        let cont = ((x >> 20) % 48) * 64;
        unsafe { arena.add(T).cast::<u64>().add(e).write((x >> 40) & 0xFF | cont << 16 | next << 32) };
    }
    println!("{:<20} {:>8} {}", "file", "tokens", KS.iter().map(|k| format!("{:>10}", &k.0[3..])).collect::<String>());
    let mut sum = vec![0f64; KS.len()];
    let mut files = 0f64;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let tp = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(tp.n);
        let mut v3 = V3::default();
        if !v3.parse(&tp, &mut out) {
            continue;
        }
        let n = tp.n;
        let depth = v3.lanes().unwrap().0;
        for i in 0..n {
            let c = KC[tp.kinds[i] as usize];
            // 0..8 closers, 8..16 openers, 16..64 others
            let c = if (6..=9).contains(&c) || c == 10 && unsafe { *depth.add(i) < *depth.add(i).sub(1) } { (c - 6) & 7 } else if c < 5 || c == 17 { 8 + c % 8 } else { 16 + c % 48 };
            unsafe {
                *arena.add(C + i) = c;
                *arena.add(D + i) = *depth.add(i);
            }
        }
        let mut rec = vec![0u32; 2 * n + 64];
        let mut best = vec![u64::MAX; KS.len()];
        for _ in 0..reps {
            for ((name, f), b) in KS.iter().zip(&mut best) {
                let streams = name.as_bytes()[name.len() - 1] as usize - b'0' as usize;
                let each = n / streams / 4 * 4;
                let mut ctx = Ctx { base: arena, link: if name.contains("thread") { rec.as_mut_ptr() } else { out.link.as_mut_ptr() }, count: each as u64 / 4, i: [0; 4], s: [0; 4] };
                for k in 0..streams {
                    ctx.i[k] = (k * each) as u64;
                }
                let t0 = tick();
                std::hint::black_box(unsafe { f(&ctx) });
                *b = (*b).min(tick() - t0);
            }
        }
        let per: Vec<f64> = best.iter().map(|&b| b as f64 * ratio / n as f64).collect();
        for (s, v) in sum.iter_mut().zip(&per) {
            *s += v.ln();
        }
        files += 1.0;
        println!("{:<20} {:>8} {}", &input.name[..input.name.len().min(20)], n, per.iter().map(|v| format!("{v:>10.2}")).collect::<String>());
    }
    println!("{:<20} {:>8} {}", "geomean", "", sum.iter().map(|s| format!("{:>10.2}", (s / files).exp())).collect::<String>());
}
