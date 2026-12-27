//! The step of the automaton, up to eight streams at a time. From ../../vpa/src/pda/kernels.rs.
//!
//! A token at depth `d` reads the state `s` of the frame it stands in from `slot[d]` and the entry of row `s` and column
//! `kind`. The entry holds the state in which this frame goes on, the state in which the frame below starts if the token
//! opens one, and the token's role and level. Both states are always written, so there is nothing to decide.
//!
//! Two tokens of a stream follow each other before the next stream has its turn, and their roles are stored at once.
use super::auto::{C, D, R, SLOT, SLOTS, STREAMS, TABLE};
use std::arch::asm;

/// Two tokens from `q` on.
#[inline(always)]
unsafe fn two<const D0: i32, const C0: i32, const SM: i32, const R0: i32>(b: *mut u8, q: usize) {
    unsafe {
        asm!(
            "movzx {d:e}, byte ptr [{b} + {q} + {d0}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0}]",
            "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
            "movzx {d:e}, byte ptr [{b} + {q} + {d0} + 1]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0} + 1]",
            "shr {s:r}, 32",
            "movzx {x:e}, word ptr [{b} + 2*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{x}]",
            "mov {x:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov dword ptr [{b} + 2*{d} + {sm}], {x:e}",
            "shr {x:r}, 16",
            "mov {x:x}, {s:x}",
            "mov dword ptr [{b} + 2*{q} + {r0}], {x:e}",
            b = in(reg) b, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            d0 = const D0, c0 = const C0, sm = const SM, r0 = const R0, tm = const TABLE as i32,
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
                    $(two::<{ D as i32 - 1 }, { C as i32 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 }>(b, $q);)+
                    $(two::<{ D as i32 + 1 }, { C as i32 + 2 }, { (SLOTS + $j * SLOT) as i32 }, { R as i32 + 4 }>(b, $q);)+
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

