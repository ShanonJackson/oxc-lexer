//! The step of the automaton, as in `pda::kernels`, with four bytes of roles per entry.
use super::auto::{C, D, EACH, R, SLOT, SLOTS, STREAMS, steps};
use std::arch::asm;

/// Two entries from `q` on.
#[inline(always)]
unsafe fn two<const D0: i32, const C0: i32, const SM: i32, const R0: i32>(b: *mut u8, t: *const u64, q: usize) {
    unsafe {
        asm!(
            "movzx {d:e}, byte ptr [{b} + {q} + {d0}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0}]",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{t} + 8*{c}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "movzx {d:e}, byte ptr [{b} + {q} + {d0} + 1]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0} + 1]",
            "shr {s:r}, 32",
            "movzx {x:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{x}]",
            "mov {x:r}, qword ptr [{t} + 8*{c}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {x:e}",
            "shr {x:r}, 32",
            "mov dword ptr [{b} + 4*{q} + {r0}], {s:e}",
            "mov dword ptr [{b} + 4*{q} + {r0} + 4], {x:e}",
            b = in(reg) b, t = in(reg) t, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            d0 = const D0, c0 = const C0, sm = const SM, r0 = const R0,
            options(nostack)
        );
    }
}
/// The same with one store for both, `hi` is the upper half of a word.
#[inline(always)]
unsafe fn two1<const D0: i32, const C0: i32, const SM: i32, const R0: i32>(b: *mut u8, t: *const u64, q: usize, hi: u64) {
    unsafe {
        asm!(
            "movzx {d:e}, byte ptr [{b} + {q} + {d0}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0}]",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{t} + 8*{c}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "movzx {d:e}, byte ptr [{b} + {q} + {d0} + 1]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0} + 1]",
            "shr {s:r}, 32",
            "movzx {x:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{x}]",
            "mov {x:r}, qword ptr [{t} + 8*{c}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {x:e}",
            "and {x:r}, {hi:r}",
            "or {x:r}, {s:r}",
            "mov qword ptr [{b} + 4*{q} + {r0}], {x:r}",
            b = in(reg) b, t = in(reg) t, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _, hi = in(reg) hi,
            d0 = const D0, c0 = const C0, sm = const SM, r0 = const R0,
            options(nostack)
        );
    }
}
/// One entry.
#[inline(always)]
pub unsafe fn one(b: *mut u8, stream: usize, q: usize) {
    unsafe {
        let d = *b.add(D + q).sub(1) as usize;
        let c = *b.add(C + q) as usize;
        let slot = b.add(SLOTS + stream * SLOT + 2 * d);
        let s = slot.cast::<u16>().read_unaligned() as usize;
        let e = *steps().add(8 * s + c);
        slot.cast::<u32>().write_unaligned(e as u32);
        b.add(R + 4 * q).cast::<u32>().write_unaligned((e >> 32) as u32);
    }
}

/// `count` times four entries in each stream, which start at `from`.
macro_rules! streams {
    ($name:ident $lead:ident: $($q:ident $j:literal)+) => {
        #[inline(never)]
        unsafe fn $name(b: *mut u8, t: *const u64, from: &[usize; STREAMS], count: usize) {
            unsafe {
                $(let mut $q = from[$j];)+
                let end = from[0] + 4 * count;
                while $lead != end {
                    $(two::<{ D as i32 - 1 }, { C as i32 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 }>(b, t, $q);)+
                    $(two::<{ D as i32 + 1 }, { C as i32 + 2 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 + 8 }>(b, t, $q);)+
                    $($q += 4;)+
                }
            }
        }
    };
}
streams!(run1 a: a 0);
streams!(run2 a: a 0 c 1);
streams!(run3 a: a 0 c 1 d 2);
streams!(run4 a: a 0 c 1 d 2 e 3);
streams!(run5 a: a 0 c 1 d 2 e 3 f 4);
streams!(run6 a: a 0 c 1 d 2 e 3 f 4 g 5);
streams!(run7 a: a 0 c 1 d 2 e 3 f 4 g 5 h 6);
streams!(run8 a: a 0 c 1 d 2 e 3 f 4 g 5 h 6 i 7);
pub static RUN: [unsafe fn(*mut u8, *const u64, &[usize; STREAMS], usize); STREAMS] = [run1, run2, run3, run4, run5, run6, run7, run8];

/// A full chunk: eight streams `EACH` entries apart, so that one register says where all of them are.
macro_rules! full {
    ($($j:literal)+) => {
        #[inline(never)]
        pub unsafe fn full(b: *mut u8, t: *const u64) {
            unsafe {
                let mut q = 0;
                let hi = std::hint::black_box(0xFFFF_FFFF_0000_0000u64);
                while q != EACH {
                    $(two1::<{ (D + $j * EACH) as i32 - 1 }, { (C + $j * EACH) as i32 }, { (SLOTS + $j * SLOT) as i32 }, { (R + 4 * $j * EACH) as i32 }>(b, t, q, hi);)+
                    $(two1::<{ (D + $j * EACH) as i32 + 1 }, { (C + $j * EACH) as i32 + 2 }, { (SLOTS + $j * SLOT) as i32 }, { (R + 4 * $j * EACH) as i32 + 8 }>(b, t, q, hi);)+
                    q += 4;
                }
            }
        }
    };
}
full!(0 1 2 3 4 5 6 7);
