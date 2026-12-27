//! What limits the automaton's step at two cycles per token? The same work with fewer loads, or with fewer stores, on real
//! chunks. `two` as in the parser: per token four loads, two stores, two other instructions. `pair`: column and depth of four
//! tokens come with one load and are taken apart in registers, 2.25 loads and 9 instructions. `pair wide`: the same with
//! the table layout that needs no shift, 8 instructions. `.. no role`: without the store of the role, which is no parser.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::pda::auto::{C, D, EACH, Pda, R, SLOT, SLOTS, STEP, STREAMS, TABLE};
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::arch::asm;

const WIDE_SLOT: usize = 512;

/// Four tokens as in the parser, `R0 == 0` for none.
#[inline(always)]
unsafe fn two<const D0: i32, const C0: i32, const SM: i32, const R0: i32, const ROLE: bool>(b: *mut u8, q: usize) {
    unsafe {
        macro_rules! half {
            ($u:literal) => {
                if ROLE {
                    asm!(
                        "movzx {d:e}, byte ptr [{b} + {q} + {d0} + {u}]",
                        "movzx {c:e}, byte ptr [{b} + {q} + {c0} + {u}]",
                        "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
                        "lea {c:e}, [{c} + 8*{s}]",
                        "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
                        "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
                        "movzx {d:e}, byte ptr [{b} + {q} + {d0} + {u} + 1]",
                        "movzx {c:e}, byte ptr [{b} + {q} + {c0} + {u} + 1]",
                        "shr {s:r}, 32",
                        "movzx {x:e}, word ptr [{b} + 2*{d} + {sm}]",
                        "lea {c:e}, [{c} + 8*{x}]",
                        "mov {x:r}, qword ptr [{b} + 8*{c} + {tm}]",
                        "mov dword ptr [{b} + 2*{d} + {sm}], {x:e}",
                        "shr {x:r}, 32",
                        "mov word ptr [{b} + 2*{q} + {r0} + 2*{u}], {s:x}",
                        "mov word ptr [{b} + 2*{q} + {r0} + 2*{u} + 2], {x:x}",
                        b = in(reg) b, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _, u = const $u,
                        d0 = const D0, c0 = const C0, sm = const SM, r0 = const R0, tm = const TABLE as i32,
                        options(nostack)
                    );
                } else {
                    asm!(
                        "movzx {d:e}, byte ptr [{b} + {q} + {d0} + {u}]",
                        "movzx {c:e}, byte ptr [{b} + {q} + {c0} + {u}]",
                        "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
                        "lea {c:e}, [{c} + 8*{s}]",
                        "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
                        "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
                        "movzx {d:e}, byte ptr [{b} + {q} + {d0} + {u} + 1]",
                        "movzx {c:e}, byte ptr [{b} + {q} + {c0} + {u} + 1]",
                        "movzx {x:e}, word ptr [{b} + 2*{d} + {sm}]",
                        "lea {c:e}, [{c} + 8*{x}]",
                        "mov {x:r}, qword ptr [{b} + 8*{c} + {tm}]",
                        "mov dword ptr [{b} + 2*{d} + {sm}], {x:e}",
                        b = in(reg) b, q = in(reg) q, d = out(reg) _, c = out(reg) _, s = out(reg) _, x = out(reg) _, u = const $u,
                        d0 = const D0, c0 = const C0, sm = const SM, tm = const TABLE as i32,
                        options(nostack)
                    );
                }
            };
        }
        half!(0);
        half!(2);
    }
}
/// Four tokens whose columns and depths come as eight bytes: column, depth in front, column ..
#[inline(always)]
unsafe fn pair<const D0: i32, const P0: i32, const SM: i32, const R0: i32, const ROLE: bool>(b: *mut u8, q: usize) {
    unsafe {
        macro_rules! token {
            ($u:literal, $w:ident) => {
                let s: u64;
                asm!(
                    "movzx {d:e}, {w:h}",
                    "movzx {c:e}, {w:l}",
                    "movzx {s:e}, word ptr [{b} + 2*{d} + {sm}]",
                    "lea {c:e}, [{c} + 8*{s}]",
                    "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
                    "mov dword ptr [{b} + 2*{d} + {sm}], {s:e}",
                    b = in(reg) b, w = in(reg_abcd) $w, d = out(reg_abcd) _, c = out(reg) _, s = out(reg) s,
                    sm = const SM, tm = const TABLE as i32,
                    options(nostack)
                );
                if ROLE {
                    asm!(
                        "shr {s:r}, 32",
                        "mov word ptr [{b} + 2*{q} + {r0} + 2*{u}], {s:x}",
                        b = in(reg) b, q = in(reg) q, s = inout(reg) s => _, r0 = const R0, u = const $u,
                        options(nostack)
                    );
                } else {
                    let _ = s;
                }
            };
        }
        let mut w: u64;
        asm!("mov {w:r}, qword ptr [{b} + 2*{q} + {p0}]", b = in(reg) b, q = in(reg) q, w = out(reg_abcd) w, p0 = const P0, options(nostack));
        token!(0, w);
        asm!("shr {w:r}, 16", w = inout(reg_abcd) w, options(nostack));
        token!(1, w);
        asm!("shr {w:r}, 16", w = inout(reg_abcd) w, options(nostack));
        token!(2, w);
        asm!("shr {w:r}, 16", w = inout(reg_abcd) w, options(nostack));
        token!(3, w);
    }
}
#[inline(always)]
unsafe fn wide<const D0: i32, const P0: i32, const SM: i32, const R0: i32, const ROLE: bool>(b: *mut u8, q: usize) {
    unsafe {
        macro_rules! token {
            ($u:literal, $w:ident) => {
                asm!(
                    "movzx {d:e}, {w:h}",
                    "movzx {c:e}, {w:l}",
                    "movzx {s:e}, word ptr [{b} + 4*{d} + {sm}]",
                    "lea {c:e}, [{c} + 8*{s}]",
                    "mov {s:r}, qword ptr [{b} + 8*{c} + {tm}]",
                    "mov qword ptr [{b} + 4*{d} + {sm} - 2], {s:r}",
                    "mov qword ptr [{b} + 2*{q} + {r0} + 2*{u}], {s:r}",
                    b = in(reg) b, q = in(reg) q, w = in(reg_abcd) $w, d = out(reg_abcd) _, c = out(reg) _, s = out(reg) _,
                    sm = const SM, tm = const TABLE as i32, r0 = const R0, u = const $u,
                    options(nostack)
                );
            };
        }
        let mut w: u64;
        asm!("mov {w:r}, qword ptr [{b} + 2*{q} + {p0}]", b = in(reg) b, q = in(reg) q, w = out(reg_abcd) w, p0 = const P0, options(nostack));
        token!(0, w);
        asm!("shr {w:r}, 16", w = inout(reg_abcd) w, options(nostack));
        token!(1, w);
        asm!("shr {w:r}, 16", w = inout(reg_abcd) w, options(nostack));
        token!(2, w);
        asm!("shr {w:r}, 16", w = inout(reg_abcd) w, options(nostack));
        token!(3, w);
    }
}
macro_rules! kernel {
    ($name:ident $step:ident $slot:expr, $role:literal, $each:expr, $streams:tt) => { kernel!(@ $name $step $slot, $role, $each, $streams); };
    (@ $name:ident $step:ident $slot:expr, $role:literal, $each:expr, ($($j:literal)+)) => {
        #[inline(never)]
        unsafe fn $name(b: *mut u8, count: usize) {
            unsafe {
                let mut q = 0;
                while q != count {
                    $($step::<{ (D + $j * EACH) as i32 - 1 }, { (C + $each * $j * EACH) as i32 }, { (SLOTS + $j * $slot) as i32 }, { (R + 2 * $j * EACH) as i32 }, $role>(b, q);)+
                    q += 4;
                }
            }
        }
    };
}
kernel!(run_two two SLOT, true, 1, (0 1 2 3 4 5 6 7));
kernel!(run_two_bare two SLOT, false, 1, (0 1 2 3 4 5 6 7));
kernel!(run_pair pair SLOT, true, 2, (0 1 2 3 4 5 6 7));
kernel!(run_pair_bare pair SLOT, false, 2, (0 1 2 3 4 5 6 7));
kernel!(run_wide wide WIDE_SLOT, true, 2, (0 1 2 3 4 5 6 7));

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

#[derive(Clone, Copy, PartialEq)]
enum Lay {
    /// Lanes apart, as in the parser.
    Apart,
    /// One lane of pairs.
    Pairs,
    /// Pairs and wide slots.
    Wide,
}

fn main() {
    pin(std::env::var("CORE").ok().and_then(|c| c.parse().ok()).unwrap_or(3));
    let ratio = core_per_tsc();
    let mut p = Pda::default();
    let table = &p.m.table;
    assert!(SLOTS + 7 * WIDE_SLOT + 4 * 32 < C && C + 2 * STEP + 256 < R);
    let blocks = [block(TABLE + table.len() * 8), block(TABLE + table.len() * 8), block(TABLE + table.len() * 8)];
    unsafe {
        for b in &blocks[..2] {
            b.add(TABLE).cast::<u64>().copy_from_nonoverlapping(table.as_ptr(), table.len());
        }
        for (i, &e) in table.iter().enumerate() {
            let (here, below, role) = (e & 0xFFFF, e >> 16 & 0xFFFF, e >> 32 & 0xFFFF);
            *blocks[2].add(TABLE).cast::<u64>().add(i) = role | here << 16 | below << 48;
        }
    }
    let mut tokens = Tokens::new();
    type Kernel = unsafe fn(*mut u8, usize);
    let kernels: [(&str, Kernel, Lay, usize, bool); 8] = [
        ("two", run_two, Lay::Apart, EACH, true),
        ("pair", run_pair, Lay::Pairs, EACH, true),
        ("pair wide", run_wide, Lay::Wide, EACH, true),
        ("two, no role", run_two_bare, Lay::Apart, EACH, false),
        ("pair, no role", run_pair_bare, Lay::Pairs, EACH, false),
        ("two short", run_two, Lay::Apart, 256, true),
        ("pair short", run_pair, Lay::Pairs, 256, true),
        ("pair wide short", run_wide, Lay::Wide, 256, true),
    ];
    let mut sums = [0u64; 8];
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
            if (0..STEP).any(|i| *hot.add(D + i) > 24) {
                deep += 1;
                return;
            }
            count += 1;
            blocks[0].add(C - 64).copy_from_nonoverlapping(hot.add(C - 64), STEP + 128);
            blocks[0].add(D - 64).copy_from_nonoverlapping(hot.add(D - 64), STEP + 128);
            for b in &blocks[1..] {
                for i in 0..STEP + 8 {
                    *b.add(C + 2 * i) = *hot.add(C + i);
                    *b.add(C + 2 * i + 1) = *hot.add(D + i).sub(1);
                }
            }
            let slots: Vec<u16> = std::slice::from_raw_parts(hot.add(SLOTS).cast::<u16>(), STREAMS * SLOT / 2).to_vec();
            let mut times = vec![Vec::new(); kernels.len()];
            let mut first: Vec<u8> = Vec::new();
            for round in 0..rounds + 1 {
                for (i, &(_, k, lay, len, whole)) in kernels.iter().enumerate() {
                    let b = blocks[lay as usize];
                    let mut dt = 0;
                    let times_over = if len == EACH { 1 } else { 8 };
                    for _ in 0..times_over {
                        for j in 0..STREAMS {
                            for d in 0..32 {
                                let v = slots[j * SLOT / 2 + d];
                                if lay == Lay::Wide {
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
                    if round == 0 && len == EACH && whole {
                        let roles = std::slice::from_raw_parts(b.add(R), 2 * STEP);
                        if i == 0 {
                            first = roles.to_vec();
                        } else {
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
        println!("{:<16} {:.3}", k.0, *s as f64 / 1000.0 * ratio / count as f64);
    }
}
