//! Small machine facts that decide between designs: store throughput, blend cost, forwarding.
use lab::clock::{core_per_tsc, pin, tick};
use std::arch::asm;
fn run(name: &str, ratio: f64, per: f64, mut f: impl FnMut()) {
    let mut best = u64::MAX;
    for _ in 0..12000 {
        let t = tick();
        f();
        best = best.min(tick() - t);
    }
    println!("{name:<58} {:.2} cycles", (best as f64 * ratio - 75.0) / per);
}
fn main() {
    pin(3);
    let ratio = core_per_tsc();
    let mut buf = vec![0u8; 1 << 16];
    let p = ((buf.as_mut_ptr() as usize + 4096) & !4095) as *mut u8;
    const N: u64 = 2000;
    macro_rules! bench { ($name:expr, $per:expr, $($t:tt)*) => {
        run($name, ratio, N as f64 * $per, || unsafe { asm!("2:", $($t)*, "dec {n}", "jnz 2b", p = in(reg) p, n = inout(reg) N => _, out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _, out("rax") _, out("rcx") _) });
    } }
    macro_rules! regs { ($name:expr, $per:expr, $($t:tt)*) => {
        run($name, ratio, N as f64 * $per, || unsafe { asm!("2:", $($t)*, "dec {n}", "jnz 2b", n = inout(reg) N => _, out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _, out("rax") _, out("rcx") _) });
    } }
    bench!("4 stores, one line (per store)", 4.0, "mov [{p}], eax", "mov [{p}+4], eax", "mov [{p}+8], eax", "mov [{p}+12], eax");
    bench!("4 stores, four lines (per store)", 4.0, "mov [{p}], eax", "mov [{p}+256], eax", "mov [{p}+512], eax", "mov [{p}+1024], eax");
    bench!("4 stores, pairs of lines aabb (per store)", 4.0, "mov [{p}], eax", "mov [{p}+4], eax", "mov [{p}+512], eax", "mov [{p}+516], eax");
    bench!("4 stores, abab (per store)", 4.0, "mov [{p}], eax", "mov [{p}+512], eax", "mov [{p}+4], eax", "mov [{p}+516], eax");
    bench!("2 ymm stores, two lines (per store)", 2.0, "vmovdqu [{p}], ymm0", "vmovdqu [{p}+512], ymm0");
    regs!("4 vpblendvb ymm independent (per blend)", 4.0, "vpblendvb ymm0, ymm1, ymm2, ymm3", "vpblendvb ymm4, ymm1, ymm2, ymm3", "vpblendvb ymm5, ymm1, ymm2, ymm3", "vpblendvb ymm6, ymm1, ymm2, ymm3");
    regs!("4 vpshufb ymm independent (per shuffle)", 4.0, "vpshufb ymm0, ymm1, ymm2", "vpshufb ymm4, ymm1, ymm2", "vpshufb ymm5, ymm1, ymm2", "vpshufb ymm6, ymm1, ymm2");
    regs!("6 vpand ymm independent (per and)", 6.0, "vpand ymm0, ymm1, ymm2", "vpand ymm4, ymm1, ymm2", "vpand ymm5, ymm1, ymm2", "vpand ymm6, ymm1, ymm2", "vpand ymm7, ymm1, ymm2", "vpand ymm3, ymm1, ymm2");
    regs!("4 vpcmpeqb ymm independent (per compare)", 4.0, "vpcmpeqb ymm0, ymm1, ymm2", "vpcmpeqb ymm4, ymm1, ymm2", "vpcmpeqb ymm5, ymm1, ymm2", "vpcmpeqb ymm6, ymm1, ymm2");
    regs!("4 vpmovmskb (per op)", 4.0, "vpmovmskb eax, ymm0", "vpmovmskb ecx, ymm1", "vpmovmskb eax, ymm2", "vpmovmskb ecx, ymm3");
    regs!("vpblendvb chain (latency)", 1.0, "vpblendvb ymm0, ymm0, ymm2, ymm3");
    regs!("vpermq chain (latency)", 1.0, "vpermq ymm0, ymm0, 0xff");
    regs!("vperm2i128 chain (latency)", 1.0, "vperm2i128 ymm0, ymm0, ymm0, 8");
    regs!("4 vpsllw ymm independent (per shift)", 4.0, "vpsllw ymm0, ymm1, 1", "vpsllw ymm4, ymm1, 2", "vpsllw ymm5, ymm1, 3", "vpsllw ymm6, ymm1, 4");
    bench!("byte store then byte load, chain (latency)", 1.0, "mov [{p}], al", "movzx eax, byte ptr [{p}]");
    bench!("byte store then word load over it, chain", 1.0, "mov [{p}], al", "movzx eax, word ptr [{p}]");
    bench!("dword store then dword load, chain (latency)", 1.0, "mov [{p}], eax", "mov eax, [{p}]");
    bench!("4 vpbroadcastb from memory (per op)", 4.0, "vpbroadcastb ymm0, [{p}]", "vpbroadcastb ymm1, [{p}+9]", "vpbroadcastb ymm2, [{p}+17]", "vpbroadcastb ymm3, [{p}+33]");
    bench!("4 vbroadcasti128 from memory (per op)", 4.0, "vbroadcasti128 ymm0, [{p}]", "vbroadcasti128 ymm1, [{p}+16]", "vbroadcasti128 ymm2, [{p}+32]", "vbroadcasti128 ymm3, [{p}+48]");
}
