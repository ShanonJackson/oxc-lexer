/// On x86_64 without all of [`Avx512`]'s features enabled at compile time,
/// detect CPU features at runtime.
///
/// [`Avx512`]: crate::cpu::Avx512
#[cfg(all(
    target_arch = "x86_64",
    not(all(
        target_feature = "avx2",
        target_feature = "bmi2",
        target_feature = "popcnt",
        target_feature = "avx512f",
        target_feature = "avx512bw",
        target_feature = "avx512cd",
        target_feature = "avx512dq",
        target_feature = "avx512vl",
        target_feature = "avx512vbmi",
        target_feature = "avx512vbmi2",
    ))
))]
mod runtime_x86_64 {
    use std::{
        mem,
        sync::atomic::{AtomicI8, Ordering},
    };

    use crate::cpu::{Avx2, Avx512, BASELINE, DynCpu};

    /// Discriminant of the detected [`DynCpu`], or -1 if not detected yet.
    static DETECTED: AtomicI8 = AtomicI8::new(-1);

    impl DynCpu {
        /// Detect CPU feature set.
        ///
        /// The result is cached, so only the first call checks the CPU's features.
        #[inline]
        pub fn detect() -> Self {
            let detected = DETECTED.load(Ordering::Relaxed);
            if detected >= 0 {
                // SAFETY: `DETECTED` only holds -1, or a `DynCpu` which `detect_uncached` stored
                unsafe { mem::transmute::<i8, DynCpu>(detected) }
            } else {
                detect_uncached()
            }
        }
    }

    /// Detect CPU feature set, and cache the result in [`DETECTED`].
    ///
    /// If threads race to call this, they each check the CPU and store the same value.
    /// No thread blocks or sleeps.
    ///
    /// `is_x86_feature_detected!` is `true` without checking for a feature enabled at compile
    /// time. It also checks that the operating system saves the registers which the feature uses
    /// (for AVX-512, the mask registers and the upper halves of the 512-bit registers).
    #[cold]
    #[inline(never)]
    fn detect_uncached() -> DynCpu {
        let avx2 = is_x86_feature_detected!("avx2")
            && is_x86_feature_detected!("bmi2")
            && is_x86_feature_detected!("popcnt");
        let cpu = if avx2
            && is_x86_feature_detected!("avx512f")
            && is_x86_feature_detected!("avx512bw")
            && is_x86_feature_detected!("avx512cd")
            && is_x86_feature_detected!("avx512dq")
            && is_x86_feature_detected!("avx512vl")
            && is_x86_feature_detected!("avx512vbmi")
            && is_x86_feature_detected!("avx512vbmi2")
        {
            DynCpu::Avx512(Avx512(()))
        } else if avx2 {
            DynCpu::Avx2(Avx2(()))
        } else {
            // `Generic`, or `Avx2` where AVX2, BMI2 and POPCNT are enabled at compile time,
            // in which case `avx2` is always `true` anyway
            DynCpu::from(BASELINE)
        };

        // SAFETY: `DynCpu` is `#[repr(u8)]` on x86_64 and its variants' fields are all zero-sized,
        // so it's just its discriminant
        let discriminant = unsafe { mem::transmute::<DynCpu, i8>(cpu) };
        DETECTED.store(discriminant, Ordering::Relaxed);
        cpu
    }
}

/// No runtime feature check is required on:
///
/// - x86_64 with all of [`Avx512`]'s features enabled at compile time
/// - aarch64
/// - any other platform
///
/// [`BASELINE`] is already the best CPU feature set available.
///
/// [`Avx512`]: super::Avx512
/// [`BASELINE`]: super::BASELINE
#[cfg(not(all(
    target_arch = "x86_64",
    not(all(
        target_feature = "avx2",
        target_feature = "bmi2",
        target_feature = "popcnt",
        target_feature = "avx512f",
        target_feature = "avx512bw",
        target_feature = "avx512cd",
        target_feature = "avx512dq",
        target_feature = "avx512vl",
        target_feature = "avx512vbmi",
        target_feature = "avx512vbmi2",
    ))
)))]
mod compile_time {
    use crate::cpu::{BASELINE, DynCpu};

    impl DynCpu {
        /// Detect CPU feature set.
        #[expect(clippy::inline_always, reason = "folds to a constant")]
        #[inline(always)]
        pub fn detect() -> Self {
            DynCpu::from(BASELINE)
        }
    }
}
