//! Where words of tokens end: behind classes of one set, in front of classes of another, behind a closer unless its
//! opener stands at most `NEAR` tokens before it in the same word with no other bracket between, and after 8 tokens.
use crate::vpa::classes::{self as c, CLASSES};

pub const N: usize = 96;
pub const NEAR: usize = 4;
#[inline]
pub fn closer(x: u8) -> bool {
    (c::RP..=c::COLC).contains(&x)
}
#[inline]
pub fn opener(x: u8) -> bool {
    (c::LP..=c::QUES).contains(&x)
}
#[derive(Clone)]
pub struct Rule {
    /// Bit 0: a word ends behind the class; bit 1: in front of it.
    pub set: [u8; N],
}
impl Rule {
    pub fn read(path: &str) -> Rule {
        Self::parse(&std::fs::read_to_string(path).unwrap())
    }
    pub fn parse(text: &str) -> Rule {
        let id = |s: &str| CLASSES.iter().find(|x| x.0 == s).unwrap_or_else(|| panic!("{s}")).1 as usize;
        let mut set = [0; N];
        for (k, b) in [("behind:", 1), ("in front:", 2)] {
            for w in text.lines().find(|l| l.starts_with(k)).unwrap()[k.len()..].split_whitespace() {
                set[id(w)] |= b;
            }
        }
        Rule { set }
    }
    /// Length of the word at `i`, and whether the dictionary may hold it.
    #[inline]
    pub fn len(&self, class: &[u8], i: usize) -> (usize, bool) {
        let mut k = 0;
        let mut ok = true;
        let mut d = 0i32;
        loop {
            let x = class[i + k];
            k += 1;
            if closer(x) {
                let mut g = 1;
                let mut found = false;
                while g < k && g <= NEAR {
                    let y = class[i + k - 1 - g];
                    if opener(y) {
                        found = true;
                        break;
                    }
                    if closer(y) {
                        break;
                    }
                    g += 1;
                }
                d -= 1;
                if !found {
                    return (k, ok && d < 3);
                }
            } else if opener(x) {
                d += 1;
            }
            if k == 8 || i + k >= class.len() || self.set[x as usize] & 1 != 0 || self.set[class[i + k] as usize] & 2 != 0 {
                return (k, ok && d < 3);
            }
            ok &= d >= 0;
        }
    }
}
/// The key of a word: its classes, the last one with its top bit set.
#[inline]
pub fn key(class: &[u8], i: usize, len: usize) -> u64 {
    let mut w = 0u64;
    for k in 0..len {
        w |= (class[i + k] as u64) << (8 * k);
    }
    w | 0x80 << (8 * (len - 1))
}
/// What the kernel hashes to.
#[inline]
pub fn slot(state: u16, key: u64, bits: u32) -> usize {
    // SAFETY: the target has SSE4.2.
    (unsafe { std::arch::x86_64::_mm_crc32_u64(state as u64, key) } as usize) & ((1 << bits) - 1)
}
