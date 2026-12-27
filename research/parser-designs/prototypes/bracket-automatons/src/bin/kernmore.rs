//! The automaton's step with more than eight streams over the same chunk, with exact stacks at every start (taken from a
//! run by one stream). Cycles per token.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::pda::auto::{C, D, Pda, R, SLOT, SLOTS, STEP, TABLE};
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::arch::asm;

/// Stacks here: 256 bytes per stream.
const S: usize = 256;
/// Tokens per stream times streams.
const ALL: usize = 48 * 640;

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
            "shr {x:r}, 32",
            "mov word ptr [{b} + 2*{q} + {r0}], {s:x}",
            "mov word ptr [{b} + 2*{q} + {r0} + 2], {x:x}",
            b = in(reg) b, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            d0 = const D0, c0 = const C0, sm = const SM, r0 = const R0, tm = const TABLE as i32,
            options(nostack)
        );
    }
}
macro_rules! kernel {
    ($name:ident $n:literal: $($j:literal)+) => {
        #[inline(never)]
        unsafe fn $name(b: *mut u8) {
            const E: usize = ALL / $n;
            unsafe {
                let mut q = 0;
                while q != E {
                    $(two::<{ (D + $j * E) as i32 - 1 }, { (C + $j * E) as i32 }, { (SLOTS + $j * S) as i32 }, { (R + 2 * $j * E) as i32 }>(b, q);)+
                    q += 2;
                }
            }
        }
    };
}
kernel!(k6 6: 0 1 2 3 4 5);
kernel!(k8 8: 0 1 2 3 4 5 6 7);
kernel!(k10 10: 0 1 2 3 4 5 6 7 8 9);
kernel!(k12 12: 0 1 2 3 4 5 6 7 8 9 10 11);
kernel!(k16 16: 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15);

fn main() {
    const { assert!(16 * S <= 4096 && ALL < STEP) };
    pin(std::env::var("CORE").ok().and_then(|c| c.parse().ok()).unwrap_or(3));
    let ratio = core_per_tsc();
    let mut p = Pda::default();
    let mut tokens = Tokens::new();
    let kernels: [(usize, unsafe fn(*mut u8)); 5] = [(6, k6), (8, k8), (10, k10), (12, k12), (16, k16)];
    let mut sums = [0u64; 5];
    let (mut count, mut wrong) = (0u64, 0u64);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        p.chunks(&t, true, &mut |hot, n| unsafe {
            if n != STEP || count > 150 {
                return;
            }
            count += 1;
            let keep: Vec<u8> = std::slice::from_raw_parts(hot.add(SLOTS), 8 * SLOT).to_vec();
            // One stream over everything, which leaves the stacks at every place that is a start for some number of streams.
            let mut stacks: Vec<Vec<u8>> = vec![Vec::new(); 48 * 5 + 1];
            for i in 0..ALL {
                if i % 128 == 0 && kernels.iter().any(|&(n, _)| i % (ALL / n) == 0) {
                    stacks[i / 128] = std::slice::from_raw_parts(hot.add(SLOTS), S).to_vec();
                }
                let d = *hot.add(D + i).sub(1) as usize;
                let slot = hot.add(SLOTS + 2 * d);
                let s = slot.cast::<u16>().read_unaligned() as usize;
                let e = *hot.add(TABLE).cast::<u64>().add(8 * s + *hot.add(C + i) as usize);
                slot.cast::<u32>().write_unaligned(e as u32);
                hot.add(R + 2 * i).cast::<u16>().write_unaligned((e >> 32) as u16);
            }
            let first = std::slice::from_raw_parts(hot.add(R), 2 * ALL).to_vec();
            let mut times = [const { Vec::new() }; 5];
            for round in 0..6 {
                for (x, &(n, k)) in kernels.iter().enumerate() {
                    for j in 0..n {
                        hot.add(SLOTS + j * S).copy_from_nonoverlapping(stacks[j * (ALL / n) / 128].as_ptr(), S);
                    }
                    let t0 = tick();
                    k(hot);
                    let dt = tick() - t0;
                    if round == 0 {
                        wrong += (first != std::slice::from_raw_parts(hot.add(R), 2 * ALL)) as u64;
                    } else {
                        times[x].push(dt);
                    }
                }
            }
            for (s, t) in sums.iter_mut().zip(&mut times) {
                t.sort();
                *s += t[2];
            }
            hot.add(SLOTS).copy_from_nonoverlapping(keep.as_ptr(), keep.len());
        });
    }
    println!("{count} chunks, {wrong} wrong");
    for (k, s) in kernels.iter().zip(&sums) {
        println!("{:>2} streams {:.3}", k.0, *s as f64 * ratio / (count * ALL as u64) as f64);
    }
}
