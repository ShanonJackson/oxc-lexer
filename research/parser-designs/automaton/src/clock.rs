use std::arch::asm;
use std::arch::x86_64::{_mm_lfence, _rdtsc};

/// Core cycles per TSC tick, from a chain of dependent `imul`s (3 cycles each on every
/// Intel core since Nehalem and every Zen).
pub fn core_per_tsc() -> f64 {
    let mut best = f64::MAX;
    for _ in 0..200 {
        let n: u64 = 4000;
        let t0 = tick();
        unsafe {
            asm!(
                "2:",
                "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}",
                "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}", "imul {x}, {x}",
                "dec {n}",
                "jnz 2b",
                x = inout(reg) 3u64 => _,
                n = inout(reg) n => _,
                options(nomem, nostack)
            );
        }
        let t1 = tick();
        let ticks = (t1 - t0) as f64;
        best = best.min(ticks / (n as f64 * 24.0));
    }
    1.0 / best
}

#[inline(always)]
pub fn tick() -> u64 {
    unsafe {
        _mm_lfence();
        let t = _rdtsc();
        _mm_lfence();
        t
    }
}

/// Keeps the thread on one core, where the system is Linux.
#[cfg(not(target_os = "linux"))]
pub fn pin(_: usize) {}
#[cfg(target_os = "linux")]
pub fn pin(core: usize) {
    unsafe extern "C" {
        fn sched_setaffinity(pid: i32, len: usize, mask: *const u64) -> i32;
    }
    let mask = [1u64 << core; 1];
    unsafe {
        sched_setaffinity(0, 8, mask.as_ptr());
    }
}
