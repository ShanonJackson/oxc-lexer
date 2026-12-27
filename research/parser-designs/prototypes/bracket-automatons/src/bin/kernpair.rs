//! The automaton's step in variants written by gen/kernpair.py: streams, tokens of a stream per turn, column and depth
//! loaded one by one or for the whole turn at once, table layout with or without a shift. On real chunks, with exact stacks at
//! every start (taken from a run by one stream). Cycles per token.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::pda::auto::{C, D, Pda, R, STEP, TABLE};
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;

std::arch::global_asm!(include_str!("kernpair.s"), options(att_syntax));

/// Stacks: 256 bytes per stream.
const S: usize = 256;
const ALL: usize = 48 * 640;

macro_rules! kernels {
    ($($name:ident $n:literal $pairs:literal $wide:literal;)+) => {
        unsafe extern "C" { $(fn $name(b: *mut u8);)+ }
        const KERNELS: &[(&str, unsafe extern "C" fn(*mut u8), usize, bool, bool)] = &[$((stringify!($name), $name, $n, $pairs, $wide)),+];
    };
}
kernels! {
    apart_2_8 8 false false; pair_2_8 8 true false; pair_4_8 8 true false; pair_1_8 8 true false;
    wide_2_8 8 true true; wide_4_8 8 true true;
    apart_2_12 12 false false; pair_2_12 12 true false; pair_4_12 12 true false; pair_2_16 16 true false;
    wide_2_12 12 true true; wide_2_16 16 true true;
    apart_1_8 8 false false; apart_1_16 16 false false; pair_1_16 16 true false;
    apart_2_8j 8 false false; pair_2_8j 8 true false; pair_2_16j 16 true false;
    wide_2_8j 8 true true; wide_2_10j 10 true true; wide_2_16j 16 true true; wide_4_8j 8 true true;
    bare_2_8 8 true true; bare_2_16 16 true true;
}

unsafe extern "C" {
    fn madvise(addr: *mut u8, len: usize, advice: i32) -> i32;
}
/// Zeroed memory on huge pages, with a page in front.
fn block(size: usize) -> *mut u8 {
    let size = (size + 4096).next_multiple_of(1 << 21);
    unsafe {
        let p = std::alloc::alloc(std::alloc::Layout::from_size_align(size, 1 << 21).unwrap());
        madvise(p, size, 14);
        p.write_bytes(0, size);
        p.add(4096)
    }
}

fn main() {
    const { assert!(16 * S <= 4096 && ALL < STEP && C == 4160 && D == 42048 && R == 79936 && TABLE == 270336) };
    pin(std::env::var("CORE").ok().and_then(|c| c.parse().ok()).unwrap_or(3));
    let ratio = core_per_tsc();
    let mut p = Pda::default();
    let mut tokens = Tokens::new();
    let table = p.m.table.clone();
    let size = TABLE + table.len() * 8;
    let blocks = [block(size), block(size), block(size)];
    unsafe {
        for b in &blocks[..2] {
            b.add(TABLE).cast::<u64>().copy_from_nonoverlapping(table.as_ptr(), table.len());
        }
        for (i, &e) in table.iter().enumerate() {
            let (here, below, role) = (e & 0xFFFF, e >> 16 & 0xFFFF, e >> 32 & 0xFFFF);
            *blocks[2].add(TABLE).cast::<u64>().add(i) = role | here << 16 | below << 48;
        }
    }
    let mut sums = vec![0u64; KERNELS.len()];
    let (mut count, mut wrong, mut deep) = (0u64, 0u64, 0u64);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        p.chunks(&t, false, &mut |hot, n| unsafe {
            if n != STEP || count > 100 {
                return;
            }
            if (0..STEP).any(|i| *hot.add(D + i) > 60) {
                deep += 1;
                return;
            }
            // One stream over everything leaves the stacks at every place that is a start for some number of streams.
            let mut slots = [0u16; 128];
            slots.as_mut_ptr().copy_from_nonoverlapping(hot.cast::<u16>(), 128);
            let mut stacks: Vec<[u16; 128]> = Vec::new();
            let mut first = vec![0u16; ALL];
            for i in 0..STEP {
                if i < ALL && i % 128 == 0 {
                    stacks.push(slots);
                }
                let d = *hot.add(D + i).sub(1) as usize;
                let e = table[8 * slots[d] as usize + *hot.add(C + i) as usize];
                slots[d] = e as u16;
                slots[d + 1] = (e >> 16) as u16;
                if i < ALL {
                    first[i] = (e >> 32) as u16;
                }
            }
            hot.cast::<u16>().copy_from_nonoverlapping(slots.as_ptr(), 128);
            count += 1;
            blocks[0].add(C - 64).copy_from_nonoverlapping(hot.add(C - 64), STEP + 128);
            blocks[0].add(D - 64).copy_from_nonoverlapping(hot.add(D - 64), STEP + 128);
            for b in &blocks[1..] {
                for i in 0..ALL + 8 {
                    *b.add(C + 2 * i) = *hot.add(C + i);
                    *b.add(C + 2 * i + 1) = *hot.add(D + i).sub(1);
                }
            }
            let mut times = vec![Vec::new(); KERNELS.len()];
            for round in 0..6 {
                for (x, &(name, k, n, pairs, wide)) in KERNELS.iter().enumerate() {
                    let b = blocks[pairs as usize + wide as usize];
                    for j in 0..n {
                        let from = &stacks[j * (ALL / n) / 128];
                        for (d, &v) in from.iter().enumerate() {
                            if !wide {
                                b.add(j * S + 2 * d).cast::<u16>().write(v);
                            } else if d < 64 {
                                b.add(j * S + 4 * d).cast::<u16>().write(v);
                            }
                        }
                    }
                    let t0 = tick();
                    k(b);
                    let dt = tick() - t0;
                    if round == 0 && !name.starts_with("bare") {
                        let bad = (0..ALL).filter(|&i| b.add(R + 2 * i).cast::<u16>().read() != first[i]).count() as u64;
                        if bad != 0 && wrong == 0 {
                            println!("{name}: {bad} wrong");
                        }
                        wrong += bad;
                    } else if round > 0 {
                        times[x].push(dt);
                    }
                }
            }
            for (s, t) in sums.iter_mut().zip(&mut times) {
                t.sort();
                *s += t[2];
            }
        });
    }
    println!("{count} chunks, {deep} left out, {wrong} wrong");
    for (k, s) in KERNELS.iter().zip(&sums) {
        println!("{:<12} {:.3}", k.0, *s as f64 * ratio / (count * ALL as u64) as f64);
    }
}
