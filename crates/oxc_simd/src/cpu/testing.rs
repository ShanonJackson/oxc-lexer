//! Testing with each CPU feature set this CPU supports.
//!
//! Only compiled for tests, or with the `testing` Cargo feature.

use std::{
    env, mem,
    sync::atomic::{AtomicBool, Ordering},
};

use super::{BASELINE, DynCpu};

impl DynCpu {
    /// Call `f` with each CPU feature set that this CPU supports, best first.
    ///
    /// That's the one [`detect`] returns, then AVX2 if that was AVX-512, then generic if it exists.
    ///
    /// If `f` panics, print which CPU feature set it panicked with,
    /// so a test failure says which one failed.
    ///
    /// # Panics
    ///
    /// Panics if `OXC_SIMD_EXPECT` (comma-separated, e.g. `Avx512,Avx2`) names a set not tested.
    ///
    /// [`detect`]: Self::detect
    pub fn for_each_supported(mut f: impl FnMut(DynCpu)) {
        let supported = Self::supported();
        check_expected(&supported);

        for cpu in supported.into_iter().flatten() {
            // Dropped while unwinding if `f` panics, which prints `cpu`'s name
            let report = ReportCpuOnPanic(cpu);
            f(cpu);
            // `f` didn't panic, so don't report
            mem::forget(report);
        }
    }

    /// The CPU feature sets that this CPU supports, best first.
    #[cfg_attr(
        not(target_arch = "x86_64"),
        expect(
            unreachable_code,
            reason = "this crate can see `Avx2` is uninhabited, so `avx2()` never returns"
        )
    )]
    fn supported() -> [Option<DynCpu>; 3] {
        let detected = DynCpu::detect();
        let avx2 = match detected {
            DynCpu::Avx512(cpu) => Some(DynCpu::Avx2(cpu.avx2())),
            _ => None,
        };

        // `BASELINE` is `Generic`, except where a SIMD feature set is enabled at compile time,
        // when it's the same as `detected` or `avx2`. No need to run `f` twice in that case.
        let baseline = DynCpu::from(BASELINE);
        let baseline = (baseline != detected && Some(baseline) != avx2).then_some(baseline);

        [Some(detected), avx2, baseline]
    }
}

/// Panic if `OXC_SIMD_EXPECT` names a CPU feature set which isn't in `supported`.
///
/// Reading an environment variable takes a lock and allocates, and `for_each_supported` is called
/// for every conformance fixture, so this only checks it until the check passes once.
/// If it fails, every later call checks again, and fails again.
fn check_expected(supported: &[Option<DynCpu>]) {
    /// Whether the check has passed.
    static CHECKED: AtomicBool = AtomicBool::new(false);

    if CHECKED.load(Ordering::Relaxed) {
        return;
    }

    if let Some(expected) = env::var_os("OXC_SIMD_EXPECT") {
        let expected = expected.to_string_lossy();
        let names = || supported.iter().flatten().map(|cpu| cpu.name());
        for name in expected.split(',').map(str::trim).filter(|name| !name.is_empty()) {
            assert!(
                names().any(|supported| supported == name),
                "`OXC_SIMD_EXPECT` is `{expected}`, but this CPU doesn't support `{name}`. \
                It supports: {}",
                names().collect::<Vec<_>>().join(", "),
            );
        }
    }

    CHECKED.store(true, Ordering::Relaxed);
}

/// Guard which prints the name of a CPU feature set when it's dropped.
///
/// The panic message is printed before unwinding starts, so this goes after it.
///
/// [`DynCpu::for_each_supported`] forgets it when `f` returns, so it's only dropped
/// while unwinding from a panic in `f`.
struct ReportCpuOnPanic(DynCpu);

impl Drop for ReportCpuOnPanic {
    #[expect(clippy::print_stderr, reason = "it's for test failure output")]
    fn drop(&mut self) {
        eprintln!("Failed with CPU feature set: {}", self.0.name());
    }
}
