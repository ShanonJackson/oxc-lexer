//! Speed of the bare automaton step with a stand-in table: 1 to 4 streams, with and without link stores.
//! Lanes (class, depth) are prepared beforehand; the table content is random but the work is real.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::parsers::{Parser, V3};
use lab::skel2_tables::KC;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::hint::select_unpredictable;

#[derive(Clone, Copy)]
struct S {
    i: usize,
    st: usize,
    stk: *mut u64,
}
#[derive(Clone, Copy)]
struct P {
    t: *const u8,
    c: *const u8,
    d: *const u8,
    role: *mut u8,
    link: *mut u32,
}

const CLOSERS: usize = 8; // classes 0..8 pop

#[inline(always)]
unsafe fn step<const L: u8>(p: &P, s: &mut S, k: usize) {
    unsafe {
        let i = s.i + k;
        let c = *p.c.add(i) as usize;
        let d = *p.d.add(i).sub(1) as usize;
        let e = p.t.add(s.st + c * 4).cast::<u32>().read();
        *p.role.add(i) = e as u8;
        let slot = s.stk.add(d);
        let cont = slot.cast::<u32>().read();
        let o = slot.cast::<u32>().add(1).read();
        slot.cast::<u32>().add(2).write(e >> 16);
        slot.cast::<u32>().add(3).write(i as u32);
        if L >= 1 {
            *p.link.add(i) = o;
        }
        if L >= 2 {
            *p.link.add(o as usize) = i as u32;
        }
        let x = select_unpredictable(c < CLOSERS, cont, e);
        s.st = (x & 0xFF00) as usize;
    }
}

macro_rules! kernel {
    ($name:ident, $($s:ident)+) => {
        #[inline(never)]
        unsafe fn $name<const L: u8>(p: P, n: usize, stacks: &mut [Vec<u64>]) -> usize {
            unsafe {
                let streams = 0 $(+ { stringify!($s); 1 })+;
                let each = n / streams;
                let mut at = 0;
                $(
                    let mut $s = S { i: at * each, st: 0, stk: stacks[at].as_mut_ptr() };
                    #[allow(unused_assignments)]
                    { at += 1; }
                )+
                let mut left = each / 4;
                while left != 0 {
                    // unrolled by four so that the counters cost little
                    $(step::<L>(&p, &mut $s, 0);)+
                    $(step::<L>(&p, &mut $s, 1);)+
                    $(step::<L>(&p, &mut $s, 2);)+
                    $(step::<L>(&p, &mut $s, 3);)+
                    $($s.i += 4;)+
                    left -= 1;
                }
                0 $(+ $s.st)+
            }
        }
    };
}
kernel!(one, a);
kernel!(two, a b);
kernel!(three, a b c);
kernel!(four, a b c d);

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let reps = env("REPS", 15);
    // Classes: closers 0..8, others above. Next states among 48 rows of 256 bytes.
    let mut table = vec![0u32; 64 * 256 + 64];
    let shift = (64 - (table.as_ptr() as usize / 4) % 64) % 64;
    let mut x = 88172645463325252u64;
    for e in table.iter_mut() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let next = x % 48;
        let cont = (x >> 20) % 48;
        *e = (x >> 40) as u32 & 0xFF | (next as u32) << 8 | (cont as u32) << 24;
    }
    let t = unsafe { table.as_ptr().add(shift).cast::<u8>() };
    println!("{:<28} {:>8} {:>7}{:>7}{:>7}{:>7} | no link[top]: {:>7}{:>7}{:>7}{:>7} | no links: {:>7}{:>7}{:>7}{:>7}", "file", "tokens", 1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4);
    let mut sum = [0f64; 12];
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
        // closers get classes 0..8, everything else is folded into 8..64
        let mut cls = vec![8u8; n + 128];
        for i in 0..n {
            let c = KC[tp.kinds[i] as usize];
            cls[i + 64] = if (6..=9).contains(&c) { c - 6 } else { 8 + c % 56 };
        }
        let depth = v3.lanes().unwrap().0;
        let mut dep = vec![0u8; n + 128];
        for i in 0..n {
            dep[i + 64] = unsafe { *depth.add(i) };
        }
        let mut stacks = vec![vec![0u64; 300]; 4];
        let p = P { t, c: cls[64..].as_ptr(), d: dep[64..].as_ptr(), role: out.role.as_mut_ptr(), link: out.link.as_mut_ptr() };
        let mut best = [u64::MAX; 12];
        for _ in 0..reps {
            let mut k = 0;
            macro_rules! go { ($($f:ident::<$l:literal>)+) => { $(
                let t0 = tick();
                std::hint::black_box(unsafe { $f::<$l>(p, n, &mut stacks) });
                best[k] = best[k].min(tick() - t0);
                k += 1;
            )+ } }
            go!(one::<2> two::<2> three::<2> four::<2> one::<1> two::<1> three::<1> four::<1> one::<0> two::<0> three::<0> four::<0>);
            let _ = k;
        }
        let v = best.map(|b| b as f64 * ratio / n as f64);
        for (s, v) in sum.iter_mut().zip(v) {
            *s += v.ln();
        }
        files += 1.0;
        let f = |r: std::ops::Range<usize>| v[r].iter().map(|x| format!("{x:>7.2}")).collect::<String>();
        println!("{:<28} {:>8} {} |               {} |           {}", input.name, n, f(0..4), f(4..8), f(8..12));
    }
    println!("{:<28} {:>8} {}", "geomean", "", sum.iter().map(|s| format!("{:>7.2}", (s / files).exp())).collect::<String>());
}
