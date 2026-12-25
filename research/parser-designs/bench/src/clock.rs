//! Time in core cycles.
use std::arch::asm;
use std::arch::x86_64::{__cpuid, _mm_lfence, _rdtsc};

/// Ticks of the time-stamp counter, which runs at a constant rate.
#[inline(always)]
pub fn tick() -> u64 {
    // SAFETY: every x86-64 has these.
    unsafe {
        _mm_lfence();
        let t = _rdtsc();
        _mm_lfence();
        t
    }
}

/// How long `f` takes, and what it says.
#[inline(never)]
pub fn clocked(f: impl FnOnce() -> bool) -> (u64, bool) {
    let t = tick();
    let ok = std::hint::black_box(f());
    (tick() - t, ok)
}

/// Cycles per tick, from a chain of multiplications that each wait 3 cycles for the one before, on every Intel core since Nehalem and every Zen.
/// The best of many short runs, so that it is the clock rate the core reaches when nothing disturbs it.
pub fn cycles_per_tick() -> f64 {
    let mut best = f64::MAX;
    for _ in 0..300 {
        let n: u64 = 4000;
        let t = tick();
        // SAFETY: only registers are touched.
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
        best = best.min((tick() - t) as f64 / (n as f64 * 24.0));
    }
    1.0 / best
}

pub fn ticks_per_ns() -> f64 {
    let (clock, t) = (std::time::Instant::now(), tick());
    while clock.elapsed().as_millis() < 50 {}
    (tick() - t) as f64 / clock.elapsed().as_nanos() as f64
}

/// Keeps the thread on one core.
#[cfg(target_os = "linux")]
pub fn pin(core: usize) -> bool {
    unsafe extern "C" {
        fn sched_setaffinity(pid: i32, len: usize, mask: *const u64) -> i32;
    }
    let mut mask = [0u64; 16];
    mask[core / 64 % 16] = 1 << (core % 64);
    // SAFETY: the mask is as long as we say.
    unsafe { sched_setaffinity(0, size_of_val(&mask), mask.as_ptr()) == 0 }
}
#[cfg(target_os = "windows")]
pub fn pin(core: usize) -> bool {
    unsafe extern "system" {
        fn GetCurrentThread() -> isize;
        fn SetThreadAffinityMask(thread: isize, mask: usize) -> usize;
    }
    // SAFETY: the handle is that of this thread.
    unsafe { SetThreadAffinityMask(GetCurrentThread(), 1 << (core % 64)) != 0 }
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn pin(_: usize) -> bool {
    false
}

/// The name of the processor.
pub fn processor() -> String {
    let mut s = Vec::new();
    for leaf in 0x8000_0002u32..=0x8000_0004 {
        let r = __cpuid(leaf);
        for x in [r.eax, r.ebx, r.ecx, r.edx] {
            s.extend(x.to_le_bytes());
        }
    }
    String::from_utf8_lossy(&s).replace('\0', "").trim().to_string()
}
