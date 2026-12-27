//! A compiler bug that whoever writes a parser in steps should know: with twelve integer arguments, `become` through a function pointer of the calling
//! convention `rust-preserve-none` is compiled wrongly, without a warning. The twelfth argument travels in `rax`, and that is where the address of the jump
//! is put as well. With eleven arguments all is well. Seen with rustc 1.100.1 (LLVM 23.1.5) on x86-64.
//!
//!     RUSTC_BOOTSTRAP=1 rustc --edition 2024 -C opt-level=3 -C panic=abort twelve-arguments.rs && ./twelve-arguments
#![feature(explicit_tail_calls, rust_preserve_none_cc)]
#![allow(incomplete_features)]

macro_rules! steps { ($name:ident: $($a:ident)+) => {
    mod $name {
        #[derive(Clone, Copy)]
        pub struct F(pub unsafe extern "rust-preserve-none" fn(*const F, usize, $(steps!(@type $a)),+) -> usize);
        /// Changes all arguments and goes on with the entry of the table in front of its own.
        #[inline(never)]
        pub unsafe extern "rust-preserve-none" fn step(table: *const F, left: usize, $($a: usize),+) -> usize {
            $(let $a = $a.rotate_left(7) ^ left;)+
            unsafe {
                let next = *table.add(left - 1);
                become (next.0)(table, left - 1, $($a),+)
            }
        }
        pub unsafe extern "rust-preserve-none" fn last(_: *const F, _: usize, $($a: usize),+) -> usize {
            0 $(^ $a.wrapping_mul(0x9E37_79B9))+
        }
        pub fn compare() {
            let table = [F(last), F(step), F(step), F(step), F(step)];
            let (mut n, mut expected) = (2, 0usize);
            $(
                n += 1;
                let mut $a: usize = 1000 * n;
                for left in (1..=4).rev() { $a = $a.rotate_left(7) ^ left; }
                expected ^= $a.wrapping_mul(0x9E37_79B9);
            )+
            let mut k = 2;
            let found = unsafe { step(std::hint::black_box(table.as_ptr()), 4, $({ k += 1; let _ = stringify!($a); 1000 * k }),+) };
            println!("{n} arguments: {}", if found == expected { "right" } else { "wrong" });
        }
    }
}; (@type $a:ident) => { usize }; }
steps!(eleven: a b c d e f g h i);
steps!(twelve: a b c d e f g h i j);

fn main() {
    eleven::compare();
    twelve::compare();
}
