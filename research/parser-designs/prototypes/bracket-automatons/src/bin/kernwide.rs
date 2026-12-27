//! Spellings of the automaton's step against each other on real chunks, all in one buffer layout: `two` as in the parser
//! (8 instructions), `wide` (7): the table entry is role | here | nothing | below, 16 bits each, and is stored whole twice, on
//! the stack with 4 bytes per depth and in the role lane, where the next tokens overwrite what is too much.
//! `short`: the first 256 tokens of each stream over and over, so that everything is in the first cache.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::pda::auto::{C, D, EACH, Pda, R, SLOT, SLOTS, STEP, STREAMS, TABLE};
use lab::pda::classes::COLUMNS;
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::arch::asm;

// The wide layout has its own slots and roles behind the table.
const WIDE_SLOT: usize = 512;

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
#[inline(always)]
unsafe fn wide<const D0: i32, const C0: i32, const SM: i32, const R0: i32>(b: *mut u8, q: usize) {
    unsafe {
        asm!(
            "movzx {d:e}, byte ptr [{b} + {q} + {d0}]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0}]",
            "movzx {s:e}, word ptr [{b} + 4*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{s}]",
            "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov qword ptr [{b} + 4*{d} + {sm} - 2], {s:r}",
            "movzx {d:e}, byte ptr [{b} + {q} + {d0} + 1]",
            "movzx {c:e}, byte ptr [{b} + {q} + {c0} + 1]",
            "movzx {x:e}, word ptr [{b} + 4*{d} + {sm}]",
            "lea {c:e}, [{c} + 8*{x}]",
            "mov {x:r}, qword ptr [{b} + 8*{c} + {tm}]",
            "mov qword ptr [{b} + 4*{d} + {sm} - 2], {x:r}",
            "mov qword ptr [{b} + 2*{q} + {r0}], {s:r}",
            "mov qword ptr [{b} + 2*{q} + {r0} + 2], {x:r}",
            b = in(reg) b, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            d0 = const D0, c0 = const C0, sm = const SM, r0 = const R0, tm = const TABLE as i32,
            options(nostack)
        );
    }
}
/// `two` with 32 bit stores of the role: no length-changing prefix, the upper half is overwritten.
#[inline(always)]
unsafe fn loose<const D0: i32, const C0: i32, const SM: i32, const R0: i32>(b: *mut u8, q: usize) {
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
            "mov dword ptr [{b} + 2*{q} + {r0}], {s:e}",
            "mov dword ptr [{b} + 2*{q} + {r0} + 2], {x:e}",
            b = in(reg) b, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _,
            d0 = const D0, c0 = const C0, sm = const SM, r0 = const R0, tm = const TABLE as i32,
            options(nostack)
        );
    }
}
macro_rules! kernel {
    ($name:ident $step:ident $slot:expr) => {
        #[inline(never)]
        unsafe fn $name(b: *mut u8, count: usize) {
            unsafe {
                let mut q = 0;
                macro_rules! s {
                    ($j:literal $u:literal) => {
                        $step::<{ (D + $j * EACH + $u) as i32 - 1 }, { (C + $j * EACH + $u) as i32 }, { (SLOTS + $j * $slot) as i32 }, { (R + 2 * $j * EACH + 2 * $u) as i32 }>(b, q)
                    };
                }
                while q != count {
                    s!(0 0); s!(1 0); s!(2 0); s!(3 0); s!(4 0); s!(5 0); s!(6 0); s!(7 0);
                    s!(0 2); s!(1 2); s!(2 2); s!(3 2); s!(4 2); s!(5 2); s!(6 2); s!(7 2);
                    q += 4;
                }
            }
        }
    };
}
kernel!(run_two two SLOT);
kernel!(run_loose loose SLOT);
// The wide slots lie in front of the lanes as well: the buffer begins earlier for them.
kernel!(run_wide wide WIDE_SLOT);

unsafe extern "C" {
    fn madvise(addr: *mut u8, len: usize, advice: i32) -> i32;
}
fn block(size: usize) -> *mut u8 {
    let size = size.next_multiple_of(1 << 21);
    unsafe {
        let p = std::alloc::alloc(std::alloc::Layout::from_size_align(size, 1 << 21).unwrap());
        madvise(p, size, 14);
        p.write_bytes(0, size);
        p
    }
}

fn main() {
    pin(std::env::var("CORE").ok().and_then(|c| c.parse().ok()).unwrap_or(3));
    let ratio = core_per_tsc();
    let mut p = Pda::default();
    let table = &p.m.table;
    // Wide slots need 4608 bytes and would run into the lanes, which begin at 4160: only their first 120 depths of 144 are used.
    assert!(SLOTS + 7 * WIDE_SLOT + 4 * 32 < C);
    let (narrow, broad) = (block(TABLE + table.len() * 8), block(TABLE + table.len() * 8));
    unsafe {
        narrow.add(TABLE).cast::<u64>().copy_from_nonoverlapping(table.as_ptr(), table.len());
        for (i, &e) in table.iter().enumerate() {
            let (here, below, role) = (e & 0xFFFF, e >> 16 & 0xFFFF, e >> 32 & 0xFFFF);
            *broad.add(TABLE).cast::<u64>().add(i) = role | here << 16 | below << 48;
        }
    }
    let _ = COLUMNS;
    let mut tokens = Tokens::new();
    type Kernel = unsafe fn(*mut u8, usize);
    let kernels: [(&str, Kernel, bool, usize); 6] = [
        ("two", run_two, false, EACH), ("loose", run_loose, false, EACH), ("wide", run_wide, true, EACH),
        ("two short", run_two, false, 256), ("loose short", run_loose, false, 256), ("wide short", run_wide, true, 256),
    ];
    let mut sums = [0u64; 6];
    let (mut count, mut wrong, mut deep) = (0u64, 0u64, 0u64);
    let rounds = 5;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        p.chunks(&t, true, &mut |hot, n| unsafe {
            if n != STEP || count > 150 {
                return;
            }
            // Wide slots lie closer to the lanes: skip what is nested too deep for the bench.
            if (0..STEP).any(|i| *hot.add(D + i) > 24) {
                deep += 1;
                return;
            }
            count += 1;
            for b in [narrow, broad] {
                b.add(C - 64).copy_from_nonoverlapping(hot.add(C - 64), STEP + 128);
                b.add(D - 64).copy_from_nonoverlapping(hot.add(D - 64), STEP + 128);
            }
            let slots: Vec<u16> = std::slice::from_raw_parts(hot.add(SLOTS).cast::<u16>(), STREAMS * SLOT / 2).to_vec();
            let mut times = vec![Vec::new(); kernels.len()];
            let mut first: Vec<u8> = Vec::new();
            for round in 0..rounds + 1 {
                for (i, &(_, k, is_wide, len)) in kernels.iter().enumerate() {
                    let b = if is_wide { broad } else { narrow };
                    let mut dt = 0;
                    let times_over = if len == EACH { 1 } else { 8 };
                    for _ in 0..times_over {
                        for j in 0..STREAMS {
                            for d in 0..32 {
                                let v = slots[j * SLOT / 2 + d];
                                if is_wide {
                                    b.add(SLOTS + j * WIDE_SLOT + 4 * d).cast::<u16>().write(v);
                                } else {
                                    b.add(SLOTS + j * SLOT + 2 * d).cast::<u16>().write(v);
                                }
                            }
                        }
                        let t0 = tick();
                        k(b, len);
                        dt += tick() - t0;
                    }
                    if round > 0 {
                        times[i].push(dt);
                    }
                    if round == 0 && len == EACH {
                        let roles = std::slice::from_raw_parts(b.add(R), 2 * STEP);
                        if i == 0 {
                            first = roles.to_vec();
                        } else {
                            // The last tokens of a stream spill into the first three of the next.
                            for j in 0..STREAMS {
                                for x in 2 * j * EACH + 6..2 * (j + 1) * EACH {
                                    wrong += (roles[x] != first[x]) as u64;
                                }
                            }
                        }
                    }
                }
            }
            for ((s, t), k) in sums.iter_mut().zip(&mut times).zip(&kernels) {
                t.sort();
                *s += if k.3 == EACH { 1000 * t[t.len() / 2] / STEP as u64 } else { 1000 * t[t.len() / 2] / (8 * 8 * 256) };
            }
        });
    }
    println!("{count} chunks, {deep} left out, {wrong} wrong");
    for (k, s) in kernels.iter().zip(&sums) {
        println!("{:<12} {:.3}", k.0, *s as f64 / 1000.0 * ratio / count as f64);
    }
}
