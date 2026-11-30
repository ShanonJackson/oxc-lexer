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
    /// That's the one [`detect`] returns, then [`Avx2`] if that was [`Avx512`],
    /// then the generic one, if it's different.
    /// Where a SIMD feature set is enabled at compile time, the generic one doesn't exist,
    /// so it's skipped.
    ///
    /// Each SIMD feature set with its own code is tested. On a CPU with AVX-512, the AVX2 code
    /// is still what runs on CPUs without it, and code without an AVX-512 version calls it.
    ///
    /// If `f` panics, print which CPU feature set it panicked with,
    /// so a test failure says which one failed.
    ///
    /// # Panics
    ///
    /// Panics if the `OXC_SIMD_EXPECT` environment variable is set, and names a CPU feature set
    /// which isn't one of those that `f` is called with. It's a comma-separated list of names
    /// (e.g. `Avx2`, or `Avx512,Avx2`). CI sets it, so that a CI machine which doesn't support
    /// the expected SIMD feature sets fails, instead of quietly testing fewer feature sets.
    ///
    /// [`detect`]: Self::detect
    /// [`Avx2`]: super::Avx2
    /// [`Avx512`]: super::Avx512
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

    /// The CPU feature sets that this CPU supports, best first. See [`for_each_supported`].
    ///
    /// [`for_each_supported`]: Self::for_each_supported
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

/// Panic if the `OXC_SIMD_EXPECT` environment variable is set, and names a CPU feature set
/// which isn't in `supported`. See [`DynCpu::for_each_supported`].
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
