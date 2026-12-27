//! The automaton's loop alone, in several spellings, on real chunks. Cycles per token, median of `ROUNDS` runs per chunk
//! and spelling, spellings alternating.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::pda::auto::{C, D, EACH, Pda, R, SLOT, SLOTS, STEP, STREAMS, TABLE};
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::arch::asm;

#[inline(always)]
unsafe fn one<const D0: i32, const C0: i32, const SM: i32, const R0: i32>(b: *mut u8, q: usize) {
    unsafe {
        asm!(
            "movzx {d:e}, byte ptr [{b} + {q} + {d0}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0}]",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "shr {s:r}, 32",
            "mov word ptr [{b} + 2*{q} + {r0}], {s:x}",
            b = in(reg) b, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _,
            d0 = const D0, c0 = const C0, sm = const SM, r0 = const R0, tm = const TABLE as i32,
            options(nostack)
        );
    }
}
#[inline(always)]
unsafe fn two<const D0: i32, const C0: i32, const SM: i32, const R0: i32, const D1: i32, const C1: i32, const R1: i32>(b: *mut u8, q: usize) {
    unsafe {
        asm!(
            "movzx {d:e}, byte ptr [{b} + {q} + {d0}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0}]",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "movzx {d:e}, byte ptr [{b} + {q} + {d1}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c1}]",
            "shr {s:r}, 32",
            "movzx {x:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{x}]",
            "mov {x:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {x:e}",
            "shr {x:r}, 32",
            "mov word ptr [{b} + 2*{q} + {r0}], {s:x}",
            "mov word ptr [{b} + 2*{q} + {r1}], {x:x}",
            b = in(reg) b, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            d0 = const D0, d1 = const D1, c0 = const C0, c1 = const C1, sm = const SM, r0 = const R0, r1 = const R1, tm = const TABLE as i32,
            options(nostack)
        );
    }
}
/// Both roles in one store: `shl`, `or`.
#[inline(always)]
unsafe fn joint<const D0: i32, const C0: i32, const SM: i32, const R0: i32, const D1: i32, const C1: i32>(b: *mut u8, q: usize) {
    unsafe {
        asm!(
            "movzx {d:e}, byte ptr [{b} + {q} + {d0}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0}]",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "movzx {d:e}, byte ptr [{b} + {q} + {d1}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c1}]",
            "shr {s:r}, 32",
            "movzx {x:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{x}]",
            "mov {x:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {x:e}",
            "shr {x:r}, 32",
            "shl {x:e}, 16",
            "or {x:e}, {s:e}",
            "mov dword ptr [{b} + 2*{q} + {r0}], {x:e}",
            b = in(reg) b, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            d0 = const D0, d1 = const D1, c0 = const C0, c1 = const C1, sm = const SM, r0 = const R0, tm = const TABLE as i32,
            options(nostack)
        );
    }
}

macro_rules! p { ($m:expr, $j:expr, $u:expr) => { ($m + $j * EACH + $u) as i32 }; }
macro_rules! r { ($j:expr, $u:expr) => { (R + 2 * $j * EACH + 2 * $u) as i32 }; }
macro_rules! sl { ($j:expr) => { (SLOTS + $j * SLOT) as i32 }; }

macro_rules! each { ($f:ident $($a:tt)*) => { $f!(0 $($a)*); $f!(1 $($a)*); $f!(2 $($a)*); $f!(3 $($a)*); $f!(4 $($a)*); $f!(5 $($a)*); $f!(6 $($a)*); $f!(7 $($a)*); }; }

#[inline(never)]
unsafe fn ones(b: *mut u8) {
    unsafe {
        let mut q = 0;
        macro_rules! s { ($j:literal $u:literal) => { one::<{ p!(D, $j, $u) - 1 }, { p!(C, $j, $u) }, { sl!($j) }, { r!($j, $u) }>(b, q); }; }
        while q != EACH {
            each!(s 0);
            each!(s 1);
            each!(s 2);
            each!(s 3);
            q += 4;
        }
    }
}
macro_rules! t2 { ($b:ident $q:ident $j:literal $u:literal) => {
    two::<{ p!(D, $j, $u) - 1 }, { p!(C, $j, $u) }, { sl!($j) }, { r!($j, $u) }, { p!(D, $j, $u) }, { p!(C, $j, $u) + 1 }, { r!($j, $u) + 2 }>($b, $q);
}; }
macro_rules! j2 { ($b:ident $q:ident $j:literal $u:literal) => {
    joint::<{ p!(D, $j, $u) - 1 }, { p!(C, $j, $u) }, { sl!($j) }, { r!($j, $u) }, { p!(D, $j, $u) }, { p!(C, $j, $u) + 1 }>($b, $q);
}; }
#[inline(never)]
unsafe fn twos(b: *mut u8) {
    unsafe {
        let mut q = 0;
        macro_rules! s { ($j:literal $u:literal) => { t2!(b q $j $u) }; }
        while q != EACH {
            each!(s 0);
            each!(s 2);
            q += 4;
        }
    }
}
#[inline(never)]
unsafe fn joints(b: *mut u8) {
    unsafe {
        let mut q = 0;
        macro_rules! s { ($j:literal $u:literal) => { j2!(b q $j $u) }; }
        while q != EACH {
            each!(s 0);
            each!(s 2);
            q += 4;
        }
    }
}
/// Four tokens of a stream in a row.
#[inline(never)]
unsafe fn fours(b: *mut u8) {
    unsafe {
        let mut q = 0;
        macro_rules! s { ($j:literal) => { t2!(b q $j 0); t2!(b q $j 2); }; }
        while q != EACH {
            each!(s);
            q += 4;
        }
    }
}
/// `twos` with the next lines asked for ahead of time.
#[inline(never)]
unsafe fn fetch<const AHEAD: usize>(b: *mut u8) {
    unsafe {
        let mut q = 0;
        macro_rules! s { ($j:literal $u:literal) => { t2!(b q $j $u) }; }
        macro_rules! f { ($j:literal) => {
            std::arch::x86_64::_mm_prefetch::<3>(b.add(C + $j * EACH + q + AHEAD).cast());
            std::arch::x86_64::_mm_prefetch::<3>(b.add(D + $j * EACH + q + AHEAD).cast());
            std::arch::x86_64::_mm_prefetch::<3>(b.add(R + 2 * $j * EACH + 2 * q + 2 * AHEAD).cast());
            std::arch::x86_64::_mm_prefetch::<3>(b.add(R + 2 * $j * EACH + 2 * q + 2 * AHEAD + 64).cast());
        }; }
        while q != EACH {
            each!(f);
            for _ in 0..16 {
                each!(s 0);
                each!(s 2);
                q += 4;
            }
        }
    }
}
/// Four streams, then the other four.
#[inline(never)]
unsafe fn half(b: *mut u8) {
    unsafe {
        let mut q = 0;
        while q != EACH {
            t2!(b q 0 0); t2!(b q 1 0); t2!(b q 2 0); t2!(b q 3 0);
            t2!(b q 0 2); t2!(b q 1 2); t2!(b q 2 2); t2!(b q 3 2);
            q += 4;
        }
        q = 0;
        while q != EACH {
            t2!(b q 4 0); t2!(b q 5 0); t2!(b q 6 0); t2!(b q 7 0);
            t2!(b q 4 2); t2!(b q 5 2); t2!(b q 6 2); t2!(b q 7 2);
            q += 4;
        }
    }
}

fn main() {
    pin(std::env::var("CORE").ok().and_then(|c| c.parse().ok()).unwrap_or(3));
    let ratio = core_per_tsc();
    let rounds: usize = std::env::var("ROUNDS").ok().and_then(|c| c.parse().ok()).unwrap_or(5);
    let kernels: Vec<(&str, unsafe fn(*mut u8))> = vec![
        ("one", ones), ("two", twos), ("joint", joints), ("four", fours), ("fetch 64", fetch::<64>), ("fetch 128", fetch::<128>), ("4+4", half),
    ];
    let mut p = Pda::default();
    let mut tokens = Tokens::new();
    let mut sums = vec![0u64; kernels.len()];
    let mut count = 0;
    let mut wrong = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        p.chunks(&t, true, &mut |hot, n| unsafe {
            if n != STEP || count > 200 {
                return;
            }
            count += 1;
            let slots: Vec<u8> = std::slice::from_raw_parts(hot.add(SLOTS), STREAMS * SLOT).to_vec();
            let mut times = vec![Vec::new(); kernels.len()];
            let mut first: Vec<u8> = Vec::new();
            for round in 0..rounds + 1 {
                for (i, k) in kernels.iter().enumerate() {
                    hot.add(SLOTS).copy_from_nonoverlapping(slots.as_ptr(), slots.len());
                    let t0 = tick();
                    k.1(hot);
                    let dt = tick() - t0;
                    if round > 0 {
                        times[i].push(dt);
                    } else if i == 0 {
                        first = std::slice::from_raw_parts(hot.add(R), 2 * STEP).to_vec();
                    } else {
                        wrong += (first != std::slice::from_raw_parts(hot.add(R), 2 * STEP)) as u32;
                    }
                }
            }
            for (s, t) in sums.iter_mut().zip(&mut times) {
                t.sort();
                *s += t[t.len() / 2];
            }
            hot.add(SLOTS).copy_from_nonoverlapping(slots.as_ptr(), slots.len());
        });
    }
    println!("{count} chunks, {wrong} wrong");
    for (k, s) in kernels.iter().zip(&sums) {
        println!("{:<12} {:.3}", k.0, *s as f64 * ratio / (count * STEP) as f64);
    }
}
