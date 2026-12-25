//! The automaton's step in several spellings, to find out which one a processor likes.
//!
//! `one`   as the compiler makes it from `auto::step`
//! `two`   the same work with one index per stream and no spills: 8 instructions, 4 loads, 2 stores
//! `three` class and depth in one 2-byte lane, two tokens per load: fewer memory accesses, more arithmetic
//! `four`  like `three`, and the roles of two tokens go into one store
use crate::auto::{C, CD, D, R, SLOT, SLOTS, STREAMS, TABLE};
use std::arch::asm;

#[inline(always)]
unsafe fn two<const DM: i32, const CM: i32, const SM: i32, const RM: i32>(b: *mut u8, q: usize) {
    unsafe {
        asm!(
            "movzx {d:e}, byte ptr [{b} + {q} + {dm}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {cm}]",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "shr {s:r}, 32",
            "mov word ptr [{b} + 2*{q} + {rm}], {s:x}",
            b = in(reg) b, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _,
            dm = const DM, cm = const CM, sm = const SM, rm = const RM, tm = const TABLE as i32,
            options(nostack)
        );
    }
}

#[inline(always)]
unsafe fn three<const WM: i32, const SM: i32, const RM: i32, const RM1: i32>(b: *mut u8, q: usize) {
    unsafe {
        asm!(
            "mov {w:e}, dword ptr [{b} + 2*{q} + {wm}]",
            "movzx {d:e}, {w:h}",
            "movzx {c:e}, {w:l}",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "shr {s:r}, 32",
            "shr {w:e}, 16",
            "mov word ptr [{b} + 2*{q} + {rm}], {s:x}",
            "movzx {d:e}, {w:h}",
            "movzx {c:e}, {w:l}",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "shr {s:r}, 32",
            "mov word ptr [{b} + 2*{q} + {rm1}], {s:x}",
            b = in(reg) b, q = in(reg) q, d = out(reg_abcd) _, w = out(reg_abcd) _, c = out(reg) _, s = out(reg) _,
            wm = const WM, sm = const SM, rm = const RM, rm1 = const RM1, tm = const TABLE as i32,
            options(nostack)
        );
    }
}

/// Both roles in one store. The entry keeps role and level in bits 32 to 47; bits 48 to 63 are zero.
#[inline(always)]
unsafe fn four<const WM: i32, const SM: i32, const RM: i32>(b: *mut u8, q: usize) {
    unsafe {
        asm!(
            "mov {w:e}, dword ptr [{b} + 2*{q} + {wm}]",
            "movzx {d:e}, {w:h}",
            "movzx {c:e}, {w:l}",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "shr {s:r}, 32",
            "shr {w:e}, 16",
            "movzx {d:e}, {w:h}",
            "movzx {c:e}, {w:l}",
            "movzx {w:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{w}]",
            "mov {w:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {w:e}",
            "shr {w:r}, 32",
            "shl {w:e}, 16",
            "or {w:e}, {s:e}",
            "mov dword ptr [{b} + 2*{q} + {rm}], {w:e}",
            b = in(reg) b, q = in(reg) q, d = out(reg_abcd) _, w = out(reg_abcd) _, c = out(reg) _, s = out(reg) _,
            wm = const WM, sm = const SM, rm = const RM, tm = const TABLE as i32,
            options(nostack)
        );
    }
}

macro_rules! streams {
    ($two:ident $three:ident $four:ident $lead:ident: $($q:ident $j:literal)+) => {
        #[inline(never)]
        pub unsafe fn $two(b: *mut u8, from: &[usize; STREAMS], count: usize) {
            unsafe {
                $(let mut $q = from[$j];)+
                let end = from[0] + 4 * count;
                loop {
                    $(two::<{ D as i32 - 1 }, { C as i32 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 }>(b, $q);)+
                    $(two::<{ D as i32 }, { C as i32 + 1 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 + 2 }>(b, $q);)+
                    $(two::<{ D as i32 + 1 }, { C as i32 + 2 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 + 4 }>(b, $q);)+
                    $(two::<{ D as i32 + 2 }, { C as i32 + 3 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 + 6 }>(b, $q);)+
                    $($q += 4;)+
                    if $lead == end { break }
                }
            }
        }
        #[inline(never)]
        pub unsafe fn $three(b: *mut u8, from: &[usize; STREAMS], count: usize) {
            unsafe {
                $(let mut $q = from[$j];)+
                let end = from[0] + 4 * count;
                loop {
                    $(three::<{ CD as i32 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 }, { R as i32 + 2 }>(b, $q);)+
                    $(three::<{ CD as i32 + 4 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 + 4 }, { R as i32 + 6 }>(b, $q);)+
                    $($q += 4;)+
                    if $lead == end { break }
                }
            }
        }
        #[inline(never)]
        pub unsafe fn $four(b: *mut u8, from: &[usize; STREAMS], count: usize) {
            unsafe {
                $(let mut $q = from[$j];)+
                let end = from[0] + 4 * count;
                loop {
                    $(four::<{ CD as i32 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 }>(b, $q);)+
                    $(four::<{ CD as i32 + 4 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 + 4 }>(b, $q);)+
                    $($q += 4;)+
                    if $lead == end { break }
                }
            }
        }
    };
}
streams!(two1 three1 four1 q0: q0 0);
streams!(two2 three2 four2 q0: q0 0 q1 1);
streams!(two3 three3 four3 q0: q0 0 q1 1 q2 2);
streams!(two4 three4 four4 q0: q0 0 q1 1 q2 2 q3 3);
streams!(two5 three5 four5 q0: q0 0 q1 1 q2 2 q3 3 q4 4);
streams!(two6 three6 four6 q0: q0 0 q1 1 q2 2 q3 3 q4 4 q5 5);
streams!(two7 three7 four7 q0: q0 0 q1 1 q2 2 q3 3 q4 4 q5 5 q6 6);
streams!(two8 three8 four8 q0: q0 0 q1 1 q2 2 q3 3 q4 4 q5 5 q6 6 q7 7);

/// `count` must not be 0.
type Kernel = unsafe fn(*mut u8, &[usize; STREAMS], usize);
pub static TWO: [Kernel; 8] = [two1, two2, two3, two4, two5, two6, two7, two8];
pub static THREE: [Kernel; 8] = [three1, three2, three3, three4, three5, three6, three7, three8];
pub static FOUR: [Kernel; 8] = [four1, four2, four3, four4, four5, four6, four7, four8];

/// Class and depth in front of the token next to each other, for `three` and `four`.
#[inline(never)]
pub unsafe fn weave(p: *mut u8, n: usize) {
    use crate::simd::*;
    unsafe {
        let mut i = 0;
        while i <= n {
            let (c, d) = (ld(p.add(C + i)), ld(p.add(D + i).sub(1)));
            let (lo, hi) = (_mm256_unpacklo_epi8(c, d), _mm256_unpackhi_epi8(c, d));
            sv(p.add(CD + 2 * i), _mm256_permute2x128_si256::<0x20>(lo, hi));
            sv(p.add(CD + 2 * i + 32), _mm256_permute2x128_si256::<0x31>(lo, hi));
            i += 32;
        }
    }
}
