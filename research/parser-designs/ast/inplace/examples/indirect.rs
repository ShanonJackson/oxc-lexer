//! Experiment: what an indirect jump costs when its target follows a simple pattern.
use core::arch::x86_64::*;
fn tick() -> u64 {
    unsafe {
        _mm_lfence();
        let t = _rdtsc();
        _mm_lfence();
        t
    }
}
#[inline(never)]
unsafe fn jumps(code: &[u8], sink: *mut u64) -> u64 {
    let mut acc = 1u64;
    for &c in code {
        macro_rules! arms { ($($n:literal)+) => { match c { $($n => unsafe { std::arch::asm!("add {a}, {n}", "mov [{s} + 8 * {n}], {a}", a = inout(reg) acc, s = in(reg) sink, n = const $n, options(nostack)); })+ _ => unsafe { std::hint::unreachable_unchecked() } } }; }
        arms!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31);
    }
    acc
}
fn main() {
    let n = 100_000;
    let mut sink = [0u64; 64];
    let mut state = 12345u64;
    let mut rnd = |m: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 40) % m
    };
    let mut lists: Vec<(String, Vec<u8>)> = vec![];
    lists.push(("always the same".into(), vec![5; n]));
    for p in [2usize, 4, 8, 16, 64, 256] {
        let pat: Vec<u8> = (0..p).map(|_| rnd(32) as u8).collect();
        lists.push((format!("random pattern of {p}"), (0..n).map(|i| pat[i % p]).collect()));
    }
    for m in [2u64, 4, 32] {
        lists.push((format!("random of {m}"), (0..n).map(|_| rnd(m) as u8).collect()));
    }
    lists.push(("90 % the same".into(), (0..n).map(|_| if rnd(10) == 0 { rnd(32) as u8 } else { 7 }).collect()));
    for (name, l) in &lists {
        let mut best = u64::MAX;
        for _ in 0..5 {
            let t = tick();
            std::hint::black_box(unsafe { jumps(l, sink.as_mut_ptr()) });
            best = best.min(tick() - t);
        }
        println!("{name:<24} {:6.2} ticks per jump", best as f64 / n as f64);
    }
}
