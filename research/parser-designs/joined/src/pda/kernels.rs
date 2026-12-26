//! The step of the automaton, eight streams at a time.
//!
//! A token at depth `d` reads the state `s` of the frame it stands in from `slot[d]` and the entry of row `s` and column
//! `kind`. The entry holds the state in which this frame goes on, the state in which the frame below starts if the token
//! opens one, and the token's role and level. Both states are always written, so there is nothing to decide.
//!
//! Two tokens of a stream follow each other before the next stream has its turn, and their roles are stored at once.
use super::auto::{C, D, EACH, P, R, SLOT, SLOTS, STREAMS, steps};
use std::arch::asm;

/// Two tokens from `q` on.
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
            "shr {x:r}, 16",
            "mov {x:x}, {s:x}",
            "mov dword ptr [{b} + 2*{q} + {r0}], {x:e}",
            b = in(reg) b, t = in(reg) t, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            d0 = const D0, c0 = const C0, sm = const SM, r0 = const R0,
            options(nostack)
        );
    }
}
/// Two tokens whose columns and depths come together, and whose roles leave together: 2.5 loads and 1.5 stores per token
/// instead of 4 and 2, for one instruction more.
#[inline(always)]
unsafe fn pair<const P0: i32, const SM: i32, const R0: i32>(b: *mut u8, t: *const u64, q: usize) {
    unsafe {
        asm!(
            "mov {w:e}, dword ptr [{b} + 2*{q} + {p0}]",
            "movzx {d:e}, {w:h}",
            "movzx {c:e}, {w:l}",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{t} + 8*{c}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "shr {w:e}, 16",
            "movzx {d:e}, {w:h}",
            "movzx {c:e}, {w:l}",
            "shr {s:r}, 32",
            "movzx {x:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{x}]",
            "mov {x:r}, qword ptr [{t} + 8*{c}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {x:e}",
            "shr {x:r}, 16",
            "mov {x:x}, {s:x}",
            "mov dword ptr [{b} + 2*{q} + {r0}], {x:e}",
            b = in(reg) b, t = in(reg) t, q = in(reg) q, w = out(reg_abcd) _, d = out(reg_abcd) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            p0 = const P0, sm = const SM, r0 = const R0,
            options(nostack)
        );
    }
}
/// One token.
#[inline(always)]
pub unsafe fn one(b: *mut u8, stream: usize, q: usize) {
    unsafe {
        let d = *b.add(D + q).sub(1) as usize;
        let c = *b.add(C + q) as usize;
        let slot = b.add(SLOTS + stream * SLOT + 2 * d);
        let s = slot.cast::<u16>().read_unaligned() as usize;
        let e = *steps().add(8 * s + c);
        slot.cast::<u32>().write_unaligned(e as u32);
        b.add(R + 2 * q).cast::<u16>().write_unaligned((e >> 32) as u16);
    }
}

/// `count` times four tokens in each stream, which start at `from`.
macro_rules! streams {
    ($name:ident $lead:ident: $($q:ident $j:literal)+) => {
        #[inline(never)]
        unsafe fn $name(b: *mut u8, t: *const u64, from: &[usize; STREAMS], count: usize) {
            unsafe {
                $(let mut $q = from[$j];)+
                let end = from[0] + 4 * count;
                while $lead != end {
                    $(two::<{ D as i32 - 1 }, { C as i32 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 }>(b, t, $q);)+
                    $(two::<{ D as i32 + 1 }, { C as i32 + 2 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 + 4 }>(b, t, $q);)+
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
macro_rules! streams_of_pairs {
    ($name:ident $lead:ident: $($q:ident $j:literal)+) => {
        #[inline(never)]
        unsafe fn $name(b: *mut u8, t: *const u64, from: &[usize; STREAMS], count: usize) {
            unsafe {
                $(let mut $q = from[$j];)+
                let end = from[0] + 4 * count;
                while $lead != end {
                    $(pair::<{ P as i32 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 }>(b, t, $q);)+
                    $(pair::<{ P as i32 + 4 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 + 4 }>(b, t, $q);)+
                    $($q += 4;)+
                }
            }
        }
    };
}
streams_of_pairs!(pairs1 a: a 0);
streams_of_pairs!(pairs2 a: a 0 c 1);
streams_of_pairs!(pairs3 a: a 0 c 1 d 2);
streams_of_pairs!(pairs4 a: a 0 c 1 d 2 e 3);
streams_of_pairs!(pairs5 a: a 0 c 1 d 2 e 3 f 4);
streams_of_pairs!(pairs6 a: a 0 c 1 d 2 e 3 f 4 g 5);
streams_of_pairs!(pairs7 a: a 0 c 1 d 2 e 3 f 4 g 5 h 6);
streams_of_pairs!(pairs8 a: a 0 c 1 d 2 e 3 f 4 g 5 h 6 i 7);
pub static RUN_PAIRS: [unsafe fn(*mut u8, *const u64, &[usize; STREAMS], usize); STREAMS] =
    [pairs1, pairs2, pairs3, pairs4, pairs5, pairs6, pairs7, pairs8];
pub static RUN: [unsafe fn(*mut u8, *const u64, &[usize; STREAMS], usize); STREAMS] = [run1, run2, run3, run4, run5, run6, run7, run8];

/// A full chunk: eight streams `EACH` tokens apart, so that one register says where all of them are.
macro_rules! full {
    ($($j:literal)+) => {
        #[inline(never)]
        pub unsafe fn full(b: *mut u8, t: *const u64) {
            unsafe {
                let mut q = 0;
                while q != EACH {
                    $(two::<{ (D + $j * EACH) as i32 - 1 }, { (C + $j * EACH) as i32 }, { (SLOTS + $j * SLOT) as i32 }, { (R + 2 * $j * EACH) as i32 }>(b, t, q);)+
                    $(two::<{ (D + $j * EACH) as i32 + 1 }, { (C + $j * EACH) as i32 + 2 }, { (SLOTS + $j * SLOT) as i32 }, { (R + 2 * $j * EACH) as i32 + 4 }>(b, t, q);)+
                    q += 4;
                }
            }
        }
    };
}
full!(0 1 2 3 4 5 6 7);
macro_rules! full_pairs {
    ($($j:literal)+) => {
        #[inline(never)]
        pub unsafe fn full_pairs(b: *mut u8, t: *const u64) {
            unsafe {
                let mut q = 0;
                while q != EACH {
                    $(pair::<{ (P + 2 * $j * EACH) as i32 }, { (SLOTS + $j * SLOT) as i32 }, { (R + 2 * $j * EACH) as i32 }>(b, t, q);)+
                    $(pair::<{ (P + 2 * $j * EACH) as i32 + 4 }, { (SLOTS + $j * SLOT) as i32 }, { (R + 2 * $j * EACH) as i32 + 4 }>(b, t, q);)+
                    q += 4;
                }
            }
        }
    };
}
full_pairs!(0 1 2 3 4 5 6 7);
