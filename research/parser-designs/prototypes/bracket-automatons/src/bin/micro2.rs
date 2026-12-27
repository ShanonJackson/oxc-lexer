//! Formulations of the automaton step. Class-major table: `[class][state]`, 8-byte entries
//! { next u16, pad u16, role u8, pad u8, cont u16 }, reached through a table of row pointers or by arithmetic.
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
    rows: *const *const u8,
    c: *const u8,
    d: *const u8,
    role: *mut u8,
    link: *mut u32,
}
const CLOSERS: usize = 8;

/// V: 0 row pointers + two stack stores, 1 row pointers + one composed store, 2 arithmetic + one composed store,
/// 3 like 1 without link[o], 4 like 1 with only the closer-indexed link (no link[i]).
#[inline(always)]
unsafe fn step<const V: u8>(p: &P, s: &mut S, k: usize) {
    unsafe {
        let i = s.i + k;
        let c = *p.c.add(i) as usize;
        let d = *p.d.add(i).sub(1) as usize;
        let tc = if V == 2 { p.t.add(c << 11) } else { *p.rows.add(c) };
        let en = tc.add(s.st * 8);
        let nx = en.cast::<u16>().read() as usize;
        let e = en.add(4).cast::<u32>().read();
        *p.role.add(i) = e as u8;
        let slot = s.stk.add(d);
        let cont = slot.cast::<u16>().add(1).read() as usize;
        let o = slot.cast::<u32>().add(1).read();
        if V == 0 {
            slot.cast::<u32>().add(2).write(e);
            slot.cast::<u32>().add(3).write(i as u32);
        } else {
            slot.add(1).write(e as u64 | (i as u64) << 32);
        }
        if V != 4 {
            *p.link.add(i) = o;
        }
        if V != 3 {
            *p.link.add(o as usize) = i as u32;
        }
        s.st = select_unpredictable(c < CLOSERS, cont, nx);
    }
}

macro_rules! kernel {
    ($name:ident, $($s:ident)+) => {
        #[inline(never)]
        unsafe fn $name<const V: u8>(p: P, n: usize, stacks: &mut [Vec<u64>]) -> usize {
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
                    $(step::<V>(&p, &mut $s, 0);)+
                    $(step::<V>(&p, &mut $s, 1);)+
                    $(step::<V>(&p, &mut $s, 2);)+
                    $(step::<V>(&p, &mut $s, 3);)+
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
    let stride = env("STRIDE", 48 * 8);
    let mut table = vec![0u64; 64 * 512 + 64];
    let mut x = 88172645463325252u64;
    for e in table.iter_mut() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let next = x % 48;
        let cont = (x >> 20) % 48;
        *e = next | (((x >> 40) & 0xFF) | cont << 16) << 32;
    }
    let shift = (8 - (table.as_ptr() as usize / 8) % 8) % 8;
    assert!(stride <= 4096);
    let t = unsafe { table.as_ptr().add(shift).cast::<u8>() };
    let rows: Vec<*const u8> = (0..64).map(|c| unsafe { t.add(c * stride) }).collect();
    let names = ["ptr 5st", "ptr 4st", "arith 4st", "ptr 3st", "ptr 3st'"];
    println!("{:<28} {:>8} {}", "file", "tokens", names.iter().map(|n| format!("{n:>28}")).collect::<String>());
    let mut sum = [0f64; 20];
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
        let p = P { t, rows: rows.as_ptr(), c: cls[64..].as_ptr(), d: dep[64..].as_ptr(), role: out.role.as_mut_ptr(), link: out.link.as_mut_ptr() };
        let mut best = [u64::MAX; 20];
        for _ in 0..reps {
            let mut k = 0;
            macro_rules! go { ($($l:literal)+) => { $(
                for f in [one::<$l>, two::<$l>, three::<$l>, four::<$l>] {
                    let t0 = tick();
                    std::hint::black_box(unsafe { f(p, n, &mut stacks) });
                    best[k] = best[k].min(tick() - t0);
                    k += 1;
                }
            )+ } }
            go!(0 1 2 3 4);
        }
        let v = best.map(|b| b as f64 * ratio / n as f64);
        for (s, v) in sum.iter_mut().zip(v) {
            *s += v.ln();
        }
        files += 1.0;
        println!("{:<28} {:>8} {}", input.name, n, v.chunks(4).map(|c| format!("{:>7.2}{:>7.2}{:>7.2}{:>7.2}", c[0], c[1], c[2], c[3])).collect::<Vec<_>>().join(" "));
    }
    println!("{:<28} {:>8} {}", "geomean", "", sum.chunks(4).map(|c| c.iter().map(|s| format!("{:>7.2}", (s / files).exp())).collect::<String>()).collect::<Vec<_>>().join(" "));
}
