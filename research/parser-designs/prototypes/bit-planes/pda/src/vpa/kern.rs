//! Written by gen/kern.py: the arena's layout and the step loops in kern.s.
pub const MAX_TOKENS: usize = 8388608;
pub const FRONT: usize = 64;
/// Offsets of token 0 in the arena: class (and level), depth behind the token, key for the search of right ends.
pub const C: usize = 64;
pub const D: usize = 8391040;
pub const K: usize = 16782016;
/// The automaton's table; slots per stream, and one more set.
pub const T: usize = 25173632;
pub const STK: [usize; 9] = [25698240, 25699328, 25700416, 25701504, 25702592, 25703680, 25704768, 25705856, 25706944];
pub const SIZE: usize = 25708096;

#[repr(C)]
pub struct Run {
    pub arena: *mut u8,
    pub role: *mut u8,
    /// Rounds, at least 1.
    pub count: usize,
    pub i: [usize; 8],
}

unsafe extern "sysv64" {
    pub fn vpa_1_1(run: *const Run);
    pub fn vpa_2_1(run: *const Run);
    pub fn vpa_3_1(run: *const Run);
    pub fn vpa_4_1(run: *const Run);
    pub fn vpa_5_1(run: *const Run);
    pub fn vpa_6_1(run: *const Run);
    pub fn vpa_7_1(run: *const Run);
    pub fn vpa_8_1(run: *const Run);
    pub fn vpa_1_2(run: *const Run);
    pub fn vpa_2_2(run: *const Run);
    pub fn vpa_3_2(run: *const Run);
    pub fn vpa_4_2(run: *const Run);
    pub fn vpa_5_2(run: *const Run);
    pub fn vpa_6_2(run: *const Run);
    pub fn vpa_7_2(run: *const Run);
    pub fn vpa_8_2(run: *const Run);
}
/// By tokens per round and stream, then by streams, both from 1.
pub static KERNELS: [[unsafe extern "sysv64" fn(*const Run); 8]; 2] = [
    [vpa_1_1, vpa_2_1, vpa_3_1, vpa_4_1, vpa_5_1, vpa_6_1, vpa_7_1, vpa_8_1],
    [vpa_1_2, vpa_2_2, vpa_3_2, vpa_4_2, vpa_5_2, vpa_6_2, vpa_7_2, vpa_8_2],
];
core::arch::global_asm!(include_str!("kern.s"), options(raw));
