//! `bpcal <files or directories>`: calibrates the branch models of `bpsim`. Runs tiny loops whose only hard branch
//! depends on the token classes of real code (every EVERY-th file) and on random bits. Natively it reports cycles per
//! element above the same loop on constant data; under `bpsim` the same loops give simulated mispredictions per site.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::rx::{RC, c};
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::arch::asm;

#[inline(never)]
fn request(a: u64, b: u64) {
    let args: [u64; 6] = [0x4250_0000, a, b, 0, 0, 0];
    unsafe {
        asm!("rol rdi, 3", "rol rdi, 13", "rol rdi, 61", "rol rdi, 51", "xchg rbx, rbx",
            in("rax") args.as_ptr(), inout("rdx") 0u64 => _, options(nostack));
    }
}

/// One conditional branch per element.
macro_rules! two { ($name:ident, $k:literal, $f:literal) => {
    #[inline(never)]
    unsafe fn $name(p: *const u8, n: usize) -> u64 {
        let mut s = 0u64;
        unsafe {
            asm!(
                ".p2align 6",
                "2:", $f, "movzx {t:e}, byte ptr [{p} + {i}]", "test {t:e}, {t:e}", "je 3f", concat!("add {s}, ", $k),
                "3:", "inc {i}", "cmp {i}, {n}", "jne 2b",
                p = in(reg) p, n = in(reg) n, i = inout(reg) 0u64 => _, t = out(reg) _, s = inout(reg) s, options(nostack));
        }
        s
    }
}; }
two!(rand50, 2, "");
two!(rand50_f, 12, "lfence");
two!(leaf, 3, "");
two!(leaf_f, 13, "lfence");
two!(dot, 4, "");
two!(dot_f, 14, "lfence");
two!(infix, 5, "");
two!(infix_f, 15, "lfence");
two!(end, 6, "");
two!(end_f, 16, "lfence");

/// Three conditional branches per element, on the bits of a group number.
#[inline(never)]
unsafe fn tree(p: *const u8, n: usize) -> u64 {
    let mut s = 0u64;
    unsafe {
        asm!(
            ".p2align 6",
            "2:", "movzx {t:e}, byte ptr [{p} + {i}]",
            "test {t:l}, 1", "je 3f", "add {s}, 3",
            "3:", "test {t:l}, 2", "je 4f", "add {s}, 3",
            "4:", "test {t:l}, 4", "je 5f", "add {s}, 3",
            "5:", "inc {i}", "cmp {i}, {n}", "jne 2b",
            p = in(reg) p, n = in(reg) n, i = inout(reg) 0u64 => _, t = out(reg) _, s = inout(reg) s, options(nostack));
    }
    s
}

/// Three conditional branches per element, on the bits of a group number.
#[inline(never)]
unsafe fn tree_f(p: *const u8, n: usize) -> u64 {
    let mut s = 0u64;
    unsafe {
        asm!(
            ".p2align 6",
            "2:", "lfence", "movzx {t:e}, byte ptr [{p} + {i}]",
            "test {t:l}, 1", "je 3f", "add {s}, 3",
            "3:", "test {t:l}, 2", "je 4f", "add {s}, 3",
            "4:", "test {t:l}, 4", "je 5f", "add {s}, 3",
            "5:", "inc {i}", "cmp {i}, {n}", "jne 2b",
            p = in(reg) p, n = in(reg) n, i = inout(reg) 0u64 => _, t = out(reg) _, s = inout(reg) s, options(nostack));
    }
    s
}

/// One indirect jump per element to one of eight places, each with its own copy of the dispatch.
#[inline(never)]
unsafe fn threaded(p: *const u8, n: usize) -> u64 {
    let mut s = 0u64;
    unsafe {
        asm!(
            "lea {b}, [rip + 90f]",
            "movzx {t:e}, byte ptr [{p}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "20:", "inc {i}", "add {s}, 1", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "21:", "inc {i}", "add {s}, 2", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "22:", "inc {i}", "add {s}, 3", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "23:", "inc {i}", "add {s}, 4", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "24:", "inc {i}", "add {s}, 5", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "25:", "inc {i}", "add {s}, 6", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "26:", "inc {i}", "add {s}, 7", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "27:", "inc {i}", "cmp {i}, {n}", "jae 99f", "add {s}, 8", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 2", "90:", ".long 20b - 90b", ".long 21b - 90b", ".long 22b - 90b", ".long 23b - 90b", ".long 24b - 90b", ".long 25b - 90b", ".long 26b - 90b", ".long 27b - 90b",
            "99:",
            p = in(reg) p, n = in(reg) n, i = inout(reg) 0u64 => _, t = out(reg) _, b = out(reg) _, s = inout(reg) s, options(nostack));
    }
    s
}

/// One indirect jump per element to one of eight places, each with its own copy of the dispatch.
#[inline(never)]
unsafe fn threaded_f(p: *const u8, n: usize) -> u64 {
    let mut s = 0u64;
    unsafe {
        asm!(
            "lea {b}, [rip + 90f]",
            "movzx {t:e}, byte ptr [{p}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "20:", "inc {i}", "add {s}, 1", "lfence", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "21:", "inc {i}", "add {s}, 2", "lfence", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "22:", "inc {i}", "add {s}, 3", "lfence", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "23:", "inc {i}", "add {s}, 4", "lfence", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "24:", "inc {i}", "add {s}, 5", "lfence", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "25:", "inc {i}", "add {s}, 6", "lfence", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "26:", "inc {i}", "add {s}, 7", "lfence", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 4", "27:", "inc {i}", "cmp {i}, {n}", "jae 99f", "add {s}, 8", "lfence", "movzx {t:e}, byte ptr [{p} + {i}]", "movsxd {t}, dword ptr [{b} + 4*{t}]", "add {t}, {b}", "jmp {t}",
            ".p2align 2", "90:", ".long 20b - 90b", ".long 21b - 90b", ".long 22b - 90b", ".long 23b - 90b", ".long 24b - 90b", ".long 25b - 90b", ".long 26b - 90b", ".long 27b - 90b",
            "99:",
            p = in(reg) p, n = in(reg) n, i = inout(reg) 0u64 => _, t = out(reg) _, b = out(reg) _, s = inout(reg) s, options(nostack));
    }
    s
}

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    let every = env("EVERY", 8);
    let sim = env("SIM", 0) == 1;
    let files = collect(std::env::args().skip(1));
    let mut tokens = Tokens::new();
    let mut class: Vec<u8> = Vec::new();
    for f in files.iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        for i in 0..t.n {
            let mut x = RC[t.kinds[i] as usize];
            if i > 0 && matches!(class.last(), Some(&(c::DOT | c::QDOT))) {
                x = c::NAME;
            }
            class.push(x);
        }
    }
    let n = class.len();
    let of = |g: &dyn Fn(u8) -> u8| -> Vec<u8> { class.iter().map(|&x| g(x)).collect() };
    let mut seed = 88172645463325252u64;
    let random: Vec<u8> = (0..n)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40 & 1) as u8
        })
        .collect();
    // Eight groups: leaf, name, dot, opener, closer, comma, operator, everything else (which ends the threaded loop).
    let group = of(&|x| match x {
        c::TPL..=c::THIS => 0,
        c::NAME => 1,
        c::DOT | c::QDOT => 2,
        c::LP | c::LB | c::LC | c::TH => 3,
        c::RP | c::RB | c::RC | c::TT => 4,
        c::COMMA => 5,
        c::EQ..=c::MUL => 6,
        _ => 7,
    });
    if let Ok(to) = std::env::var("DUMP") {
        std::fs::write(to, &class).unwrap();
        return;
    }
    let mut group = group;
    group.extend([7; 8]);
    let mut lanes: Vec<(&str, unsafe fn(*const u8, usize) -> u64, Vec<u8>, usize)> = vec![
        ("random bits", rand50, random, 1),
        ("leaf", leaf, of(&|x| (x.wrapping_sub(c::TPL) < 7) as u8), 1),
        ("dot", dot, of(&|x| (x == c::DOT || x == c::QDOT) as u8), 1),
        ("infix", infix, of(&|x| (x.wrapping_sub(c::OROR) <= c::MUL - c::OROR) as u8), 1),
        ("end", end, of(&|x| (x.wrapping_sub(c::CASE) <= c::TM - c::CASE) as u8), 1),
        ("tree of 3", tree, group.clone(), 3),
        ("threaded 8", threaded, group.clone(), 0),
    ];
    let more: Vec<(&str, unsafe fn(*const u8, usize) -> u64, Vec<u8>, usize)> = vec![
        ("random bits f", rand50_f, lanes[0].2.clone(), 1),
        ("leaf f", leaf_f, lanes[1].2.clone(), 1),
        ("dot f", dot_f, lanes[2].2.clone(), 1),
        ("infix f", infix_f, lanes[3].2.clone(), 1),
        ("end f", end_f, lanes[4].2.clone(), 1),
        ("tree of 3 f", tree_f, group.clone(), 3),
        ("threaded 8 f", threaded_f, group, 0),
    ];
    lanes.extend(more);
    if sim {
        for (_, f, lane, _) in &lanes {
            request(2, 0);
            std::hint::black_box(unsafe { f(lane.as_ptr(), n) });
            request(0, 0);
        }
        request(9, n as u64);
        println!("{n} tokens");
        return;
    }
    pin(3);
    let ratio = core_per_tsc();
    println!("{n} tokens\n{:<14}{:>10}{:>10}{:>10}{:>10}", "", "real", "all 0", "all 1", "extra");
    for (name, f, lane, bits) in &mut lanes {
        let time = |lane: &[u8]| {
            let mut best = f64::MAX;
            for _ in 0..5 {
                let t0 = tick();
                std::hint::black_box(unsafe { f(lane.as_ptr(), n) });
                best = best.min((tick() - t0) as f64 * ratio / n as f64);
            }
            best
        };
        let real = time(lane);
        let zero = time(&vec![0; n + 8].iter().enumerate().map(|(i, _)| if *bits == 0 && i >= n { 7 } else { 0 }).collect::<Vec<u8>>());
        let one = time(&vec![7; n + 8]);
        let share = lane[..n].iter().map(|x| x.count_ones() as f64).sum::<f64>() / n as f64 / (*bits).max(1) as f64;
        let flat = if *bits == 0 { zero } else { zero * (1.0 - share) + one * share };
        println!("{name:<14}{real:>10.3}{zero:>10.3}{one:>10.3}{:>10.3}", real - flat);
    }
}
