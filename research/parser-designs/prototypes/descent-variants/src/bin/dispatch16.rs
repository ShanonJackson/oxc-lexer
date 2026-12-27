//! `dispatch16 <files of u16>`: cycles of one indirect jump per step for sequences of steps (see `dispatch`), second half of each file.
//! Three ways to find the target: `now` load the number of the step, then its address, then jump; `number` the number was loaded one step
//! before; `address` the address was loaded one step before. `held` is `now` with 12 cycles more in front of the jump: what it costs more
//! is 12 cycles for every mispredicted jump. JMP=<n> puts n jumps to the next instruction into every step: they fill the predictor's history.
use lab::clock::{core_per_tsc, pin, tick};
use std::arch::asm;

fn main() {
    pin(3);
    let rounds: usize = std::env::var("ROUNDS").ok().and_then(|c| c.parse().ok()).unwrap_or(5);
    let work: usize = std::env::var("WORK").ok().and_then(|c| c.parse().ok()).unwrap_or(0);
    let jmps: usize = std::env::var("JMP").ok().and_then(|c| c.parse().ok()).unwrap_or(0);
    let mut buf: usize;
    let size = 64usize << 20;
    unsafe {
        asm!("syscall", inout("rax") 9usize => buf, in("rdi") 0usize, in("rsi") size, in("rdx") 7usize, in("r10") 0x22usize, in("r8") usize::MAX, in("r9") 0usize,
            out("rcx") _, out("r11") _);
    }
    let code = buf as *mut u8;
    let mut at = 0;
    let mut b = |bytes: &[u8]| { for &x in bytes { unsafe { *code.add(at) = x }; at += 1 } at };
    let mut tables = Vec::new();
    for how in 0..4 {
        let mut table = vec![0u64; 2049];
        for x in 0..2048 {
            while b(&[]) % 32 != 0 { b(&[0xCC]); }
            table[x] = buf as u64 + b(&[]) as u64;
            b(&[0x48, 0x83, 0xC1, (x & 127) as u8]);
            // Steps from 1024 on are pairs: twice the work
            for i in 0..if x >= 1024 { 2 * work } else { work } { b(&[0x49, 0x83, 0xC4 + (i % 4) as u8, 1]); } // add r12..r15, 1
            for _ in 0..jmps { b(&[0xEB, 0]); }
            match how {
                3 => {
                    b(&[0x0F, 0xB7, 0x04, 0x7E]); // movzx eax, word ptr [rsi + rdi * 2]
                    for _ in 0..4 { b(&[0x48, 0x6B, 0xC0, 1]); } // imul rax, rax, 1
                    b(&[0x48, 0xFF, 0xC7]); // inc rdi
                    b(&[0xFF, 0x24, 0xC3]); // jmp [rbx + rax * 8]
                }
                0 => {
                    b(&[0x0F, 0xB7, 0x04, 0x7E]); // movzx eax, word ptr [rsi + rdi * 2]
                    b(&[0x48, 0xFF, 0xC7]); // inc rdi
                    b(&[0xFF, 0x24, 0xC3]); // jmp [rbx + rax * 8]
                }
                1 => {
                    b(&[0x44, 0x89, 0xC0]); // mov eax, r8d
                    b(&[0x44, 0x0F, 0xB7, 0x44, 0x7E, 0x02]); // movzx r8d, word ptr [rsi + rdi * 2 + 2]
                    b(&[0x48, 0xFF, 0xC7]);
                    b(&[0xFF, 0x24, 0xC3]);
                }
                _ => {
                    b(&[0x4D, 0x89, 0xCA]); // mov r10, r9
                    b(&[0x0F, 0xB7, 0x44, 0x7E, 0x02]); // movzx eax, word ptr [rsi + rdi * 2 + 2]
                    b(&[0x4C, 0x8B, 0x0C, 0xC3]); // mov r9, [rbx + rax * 8]
                    b(&[0x48, 0xFF, 0xC7]);
                    b(&[0x41, 0xFF, 0xE2]); // jmp r10
                }
            }
        }
        table[2048] = buf as u64 + b(&[]) as u64;
        b(&[0x48, 0x89, 0xC8, 0xC3]);
        tables.push(table);
    }
    let k = core_per_tsc();
    for f in std::env::args().skip(1) {
        let raw = std::fs::read(&f).unwrap();
        let mut seq: Vec<u16> = raw.chunks(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect();
        let half = if std::env::var("FULL").is_ok() { 0 } else { seq.len() / 2 };
        let steps = seq.len() - half;
        seq.extend([2048; 32]);
        let mut t = vec![Vec::new(); 4];
        for _ in 0..rounds {
            for how in 0..4 {
                let table = &tables[how];
                let p = unsafe { seq.as_ptr().add(half) };
                let a = tick();
                unsafe {
                    asm!("push rbx", "push r12", "push r13", "push r14", "push r15", "mov rbx, {t}", "xor ecx, ecx", "mov edi, 1", "movzx eax, word ptr [rsi]",
                        "movzx r8d, word ptr [rsi + 2]", "mov r9, [rbx + r8 * 8]",
                        "call [rbx + rax * 8]", "pop r15", "pop r14", "pop r13", "pop r12", "pop rbx",
                        t = in(reg) table.as_ptr(), in("rsi") p, out("rax") _, out("rdi") _, out("rcx") _, out("r8") _, out("r9") _, out("r10") _, out("r11") _);
                }
                t[how].push((tick() - a) as f64);
            }
        }
        let m: Vec<f64> = t.iter_mut().map(|t| { t.sort_by(|a, b| a.total_cmp(b)); t[rounds / 2] * k }).collect();
        if let Ok(n) = std::env::var("TOKENS") {
            let n: f64 = n.parse().unwrap();
            print!("cycles/token now {:.2} number {:.2} address {:.2}, mispredicted per token {:.4}; ", m[0] / n, m[1] / n, m[2] / n, (m[3] - m[0]) / 12.0 / n);
        }
        println!("{f}: {steps} steps; cycles/step now {:.2} number {:.2} address {:.2} held {:.2}, mispredicted {:.3}; in all {:.3e} {:.3e} {:.3e}", m[0] / steps as f64, m[1] / steps as f64, m[2] / steps as f64, m[3] / steps as f64, (m[3] - m[0]) / steps as f64 / 12.0, m[0], m[1], m[2]);
    }
}
