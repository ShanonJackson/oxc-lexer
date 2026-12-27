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
/// The same in core cycles, too: the rate of the clock is measured in front of `f` and behind it.
#[inline(never)]
pub fn measured(rate: &Rate, f: impl FnOnce() -> bool) -> (Took, bool) {
    let before = rate.now();
    let (t, ok) = clocked(f);
    (Took { ticks: t as f64, cycles: t as f64 * (before + rate.now()) / 2.0 }, ok)
}

/// Ticks that `n` times eight multiplications take. Each waits 3 cycles for the one before, on every Intel core since Nehalem and every Zen.
fn chain(n: u64) -> u64 {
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
    tick() - t
}

/// The clock rate of the core, which is not constant. Dense 256-bit multiplications and blends (`vpblendvb`) take a Cascade Lake from 3.4 to 2.9 GHz, for 0.7 ms
/// behind the last of them, and neighbours on the same processor slow a core down, too. So it is measured next to everything that is timed.
pub struct Rate {
    /// Ticks of a chain without its multiplications
    empty: f64,
    /// Cycles per tick when nothing disturbs the core
    pub best: f64,
}
impl Rate {
    pub fn new() -> Self {
        let shortest = |n: u64| (0..300).map(|_| chain(n)).min().unwrap() as f64;
        let (one, many) = (shortest(1), shortest(4001));
        let round = (many - one) / 4000.0;
        Rate { empty: one - round, best: 24.0 / round }
    }
    /// Cycles per tick right now: the fastest of three chains, so that an interrupt in one of them does no harm. Takes about 1 microsecond and touches no memory.
    #[inline(never)]
    pub fn now(&self) -> f64 {
        let t = chain(40).min(chain(40)).min(chain(40));
        40.0 * 24.0 / (t as f64 - self.empty)
    }
}
/// What something took: ticks, which are time, and core cycles.
#[derive(Clone, Copy, Default)]
pub struct Took {
    pub ticks: f64,
    pub cycles: f64,
}
impl std::ops::AddAssign for Took {
    fn add_assign(&mut self, b: Took) {
        self.ticks += b.ticks;
        self.cycles += b.cycles;
    }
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
