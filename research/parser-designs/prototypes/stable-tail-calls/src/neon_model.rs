//! What the NEON intrinsics used in `tail.rs` do, in plain Rust, written from Arm's description of the instructions. Only for running the text of
//! `mod neon` on x86-64: it tests what the module makes of the instructions, not the instructions nor the code that LLVM makes of them.
#![allow(non_camel_case_types, clippy::missing_safety_doc)]
#[derive(Clone, Copy)]
pub struct uint8x16_t(pub [u8; 16]);
#[derive(Clone, Copy)]
pub struct uint8x16x2_t(pub uint8x16_t, pub uint8x16_t);
#[derive(Clone, Copy)]
pub struct uint8x16x4_t(pub uint8x16_t, pub uint8x16_t, pub uint8x16_t, pub uint8x16_t);

fn each(a: uint8x16_t, b: uint8x16_t, f: impl Fn(u8, u8) -> u8) -> uint8x16_t {
    uint8x16_t(std::array::from_fn(|i| f(a.0[i], b.0[i])))
}
pub unsafe fn vld1q_u8(p: *const u8) -> uint8x16_t { unsafe { uint8x16_t(p.cast::<[u8; 16]>().read_unaligned()) } }
pub unsafe fn vld1q_u8_x2(p: *const u8) -> uint8x16x2_t { unsafe { uint8x16x2_t(vld1q_u8(p), vld1q_u8(p.add(16))) } }
pub unsafe fn vld1q_u8_x4(p: *const u8) -> uint8x16x4_t {
    unsafe { uint8x16x4_t(vld1q_u8(p), vld1q_u8(p.add(16)), vld1q_u8(p.add(32)), vld1q_u8(p.add(48))) }
}
pub unsafe fn vst1q_u8(p: *mut u8, v: uint8x16_t) { unsafe { p.cast::<[u8; 16]>().write_unaligned(v.0) } }
/// ST2: element 0 of both, element 1 of both, ...
pub unsafe fn vst2q_u8(p: *mut u8, v: uint8x16x2_t) {
    for i in 0..16 {
        unsafe {
            p.add(2 * i).write(v.0.0[i]);
            p.add(2 * i + 1).write(v.1.0[i]);
        }
    }
}
pub fn vdupq_n_u8(x: u8) -> uint8x16_t { uint8x16_t([x; 16]) }
pub fn vandq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t { each(a, b, |a, b| a & b) }
pub fn vorrq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t { each(a, b, |a, b| a | b) }
pub fn vaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t { each(a, b, u8::wrapping_add) }
pub fn vsubq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t { each(a, b, u8::wrapping_sub) }
pub fn vminq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t { each(a, b, u8::min) }
pub fn vceqq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t { each(a, b, |a, b| if a == b { 255 } else { 0 }) }
pub fn vcgeq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t { each(a, b, |a, b| if a >= b { 255 } else { 0 }) }
/// BSL: the bits of `b` where the mask is set, those of `c` elsewhere.
pub fn vbslq_u8(m: uint8x16_t, b: uint8x16_t, c: uint8x16_t) -> uint8x16_t { uint8x16_t(std::array::from_fn(|i| m.0[i] & b.0[i] | !m.0[i] & c.0[i])) }
/// EXT: 16 bytes of `a` followed by `b`, from byte `N` of `a` on.
pub fn vextq_u8<const N: i32>(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
    uint8x16_t(std::array::from_fn(|i| if i + (N as usize) < 16 { a.0[i + N as usize] } else { b.0[i + N as usize - 16] }))
}
/// TBX: an index behind the end of the table leaves the element of `a` as it is.
fn tbx(a: uint8x16_t, t: &[uint8x16_t], i: uint8x16_t) -> uint8x16_t {
    each(a, i, |a, i| t.get(i as usize / 16).map_or(a, |t| t.0[i as usize % 16]))
}
/// TBL: an index behind the end of the table gives 0.
pub fn vqtbl4q_u8(t: uint8x16x4_t, i: uint8x16_t) -> uint8x16_t { tbx(vdupq_n_u8(0), &[t.0, t.1, t.2, t.3], i) }
pub fn vqtbx1q_u8(a: uint8x16_t, t: uint8x16_t, i: uint8x16_t) -> uint8x16_t { tbx(a, &[t], i) }
pub fn vqtbx2q_u8(a: uint8x16_t, t: uint8x16x2_t, i: uint8x16_t) -> uint8x16_t { tbx(a, &[t.0, t.1], i) }
pub fn vqtbx4q_u8(a: uint8x16_t, t: uint8x16x4_t, i: uint8x16_t) -> uint8x16_t { tbx(a, &[t.0, t.1, t.2, t.3], i) }
