//! Valgrind client requests for the tool `bpsim`; they do nothing outside of Valgrind.
use std::arch::asm;
#[inline(never)]
pub fn request(a: u64, b: u64) {
    let args: [u64; 6] = [0x4250_0000, a, b, 0, 0, 0];
    // SAFETY: these rotations cancel each other.
    unsafe {
        asm!("rol rdi, 3", "rol rdi, 13", "rol rdi, 61", "rol rdi, 51", "xchg rbx, rbx", in("rax") args.as_ptr(), inout("rdx") 0u64 => _, options(nostack));
    }
}
pub fn env(name: &str, or: usize) -> usize {
    std::env::var(name).ok().and_then(|x| x.parse().ok()).unwrap_or(or)
}
