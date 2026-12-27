//! The step of the automaton, eight streams at a time.
//!
//! A token at depth `d` reads the state `s` of the frame it stands in from `slot[d]` and the entry of row `s` and column
//! `kind`. The entry holds the state in which this frame goes on, the state in which the frame below starts if the token
//! opens one, and the token's role and level. Both states are always written, so there is nothing to decide.
//!
//! Two tokens of a stream follow each other before the next stream has its turn, and their roles are stored together:
//! stores to the line written last cost next to nothing, and one to another line costs a cycle.
use super::auto::{C, D, EACH, R, SLOT, SLOTS, STREAMS, TABLE};
use std::arch::asm;

macro_rules! at {
    ($lane:expr, $stream:expr, $u:expr) => {
        ($lane + $u) as i32
    };
}

/// Two tokens from `q` on.
#[inline(always)]
unsafe fn two<const D0: i32, const D1: i32, const C0: i32, const C1: i32, const SM: i32, const R0: i32, const R1: i32>(b: *mut u8, q: usize) {
    unsafe {
        asm!(
            "movzx {d:e}, byte ptr [{b} + {q} + {d0}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0}]",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "movzx {d:e}, byte ptr [{b} + {q} + {d1}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c1}]",
            "shr {s:r}, 32",
            "movzx {x:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{x}]",
            "mov {x:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {x:e}",
            "shr {x:r}, 32",
            "mov word ptr [{b} + 2*{q} + {r0}], {s:x}",
            "mov word ptr [{b} + 2*{q} + {r1}], {x:x}",
            b = in(reg) b, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            d0 = const D0, d1 = const D1, c0 = const C0, c1 = const C1, sm = const SM, r0 = const R0, r1 = const R1, tm = const TABLE as i32,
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
        let e = *b.add(TABLE).cast::<u64>().add(8 * s + c);
        slot.cast::<u32>().write_unaligned(e as u32);
        b.add(R + 2 * q).cast::<u16>().write_unaligned((e >> 32) as u16);
    }
}

/// `count` times four tokens in each stream, which start at `from`.
macro_rules! streams {
    ($name:ident $lead:ident: $($q:ident $j:literal)+) => {
        #[inline(never)]
        unsafe fn $name(b: *mut u8, from: &[usize; STREAMS], count: usize) {
            unsafe {
                $(let mut $q = from[$j];)+
                let end = from[0] + 4 * count;
                while $lead != end {
                    $(two::<{ at!(D, $j, 0) - 1 }, { at!(D, $j, 0) }, { at!(C, $j, 0) }, { at!(C, $j, 1) }, { (SLOTS + $j * SLOT) as i32 }, { at!(R, $j, 0) }, { at!(R, $j, 2) }>(b, $q);)+
                    $(two::<{ at!(D, $j, 1) }, { at!(D, $j, 2) }, { at!(C, $j, 2) }, { at!(C, $j, 3) }, { (SLOTS + $j * SLOT) as i32 }, { at!(R, $j, 4) }, { at!(R, $j, 6) }>(b, $q);)+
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
pub static RUN: [unsafe fn(*mut u8, &[usize; STREAMS], usize); STREAMS] = [run1, run2, run3, run4, run5, run6, run7, run8];

/// A full chunk: eight streams `EACH` tokens apart, so that one register says where all of them are.
macro_rules! full {
    ($($j:literal)+) => {
        #[inline(never)]
        pub unsafe fn full(b: *mut u8) {
            unsafe {
                let mut q = 0;
                while q != EACH {
                    $(two::<{ (D + $j * EACH) as i32 - 1 }, { (D + $j * EACH) as i32 }, { (C + $j * EACH) as i32 }, { (C + $j * EACH) as i32 + 1 }, { (SLOTS + $j * SLOT) as i32 }, { (R + 2 * $j * EACH) as i32 }, { (R + 2 * $j * EACH) as i32 + 2 }>(b, q);)+
                    $(two::<{ (D + $j * EACH) as i32 + 1 }, { (D + $j * EACH) as i32 + 2 }, { (C + $j * EACH) as i32 + 2 }, { (C + $j * EACH) as i32 + 3 }, { (SLOTS + $j * SLOT) as i32 }, { (R + 2 * $j * EACH) as i32 + 4 }, { (R + 2 * $j * EACH) as i32 + 6 }>(b, q);)+
                    q += 4;
                }
            }
        }
    };
}
full!(0 1 2 3 4 5 6 7);
