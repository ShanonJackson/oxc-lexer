//! Memory for the lanes of a long program: the same few pages again and again, one after the other, so that what the first pass writes for the next tokens
//! takes the place of what nobody asks for any more and stays in the nearest caches. The engine does not know about it: token `i` is where it would be without.
//!
//! This takes a file in memory that is mapped many times, which Linux has (`memfd_create` needs glibc 2.27). Elsewhere, or if the system refuses, the lanes are
//! as long as the program; the feature `plain` does the same.
use crate::engine::{FRONT, RING, VALUES};
use core::ffi::{c_char, c_int};

const PAGE: usize = 4096;
/// The classes take two bytes each, the values eight.
const CLASSES: usize = 2 * RING;
const ALL: usize = CLASSES + 8 * RING;
const _: () = assert!(CLASSES.is_multiple_of(PAGE) && VALUES.is_multiple_of(PAGE) && FRONT <= PAGE);
/// Address space for the page of `Core`, the classes and the values
const SPACE: usize = PAGE + VALUES + 4 * VALUES;

#[derive(Default)]
pub(crate) struct Window {
    /// Where the classes begin, 0 without.
    base: usize,
    file: c_int,
    /// How many tokens there is room for already.
    tokens: usize,
    refused: bool,
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn mmap(at: *mut u8, len: usize, protection: c_int, flags: c_int, file: c_int, from: i64) -> *mut u8;
    fn munmap(at: *mut u8, len: usize) -> c_int;
    fn memfd_create(name: *const c_char, flags: u32) -> c_int;
    fn ftruncate(file: c_int, len: i64) -> c_int;
    fn close(file: c_int) -> c_int;
}
#[cfg(target_os = "linux")]
mod flag {
    use core::ffi::c_int;
    pub const READ_WRITE: c_int = 3;
    pub const SHARED: c_int = 1;
    pub const PRIVATE: c_int = 2;
    pub const FIXED: c_int = 0x10;
    pub const ANONYMOUS: c_int = 0x20;
    pub const NORESERVE: c_int = 0x4000;
    pub const POPULATE: c_int = 0x8000;
}

impl Window {
    /// Whether there is one, so that a short program can take it as well.
    pub(crate) fn is_there(&self) -> bool {
        self.base != 0
    }
    /// The address of `Core`, with lanes behind it for `n` tokens and some more. `None` if there are none like that.
    #[cold]
    #[inline(never)]
    pub(crate) fn room(&mut self, n: usize) -> Option<*mut u8> {
        if self.refused {
            return None;
        }
        #[cfg(target_os = "linux")]
        // SAFETY: the pages are taken from a stretch of addresses that belongs to this.
        unsafe {
            use flag::*;
            if self.base == 0 {
                let all = mmap(std::ptr::null_mut(), SPACE, 0, PRIVATE | ANONYMOUS | NORESERVE, -1, 0);
                if all.addr() == usize::MAX {
                    self.refused = true;
                    return None;
                }
                self.base = all.expose_provenance() + PAGE;
                self.file = memfd_create(c"lanes".as_ptr(), 1);
                // `Core`, and what stands in front of the first value
                let own = |at: *mut u8| mmap(at, PAGE, READ_WRITE, PRIVATE | ANONYMOUS | FIXED, -1, 0) == at;
                self.refused = self.file < 0 || ftruncate(self.file, ALL as i64) != 0 || !own(all) || !own(all.add(VALUES));
            }
            let base: *mut u8 = std::ptr::with_exposed_provenance_mut(self.base);
            while !self.refused && self.tokens < n + 128 {
                let t = self.tokens;
                let part = |at: *mut u8, len: usize, from: usize| mmap(at, len, READ_WRITE, SHARED | FIXED | POPULATE, self.file, from as i64) == at;
                self.refused = !part(base.add(2 * t), CLASSES, 0) || !part(base.add(VALUES + 8 * t), 8 * RING, CLASSES);
                self.tokens += RING;
            }
            if !self.refused {
                return Some(base.sub(FRONT));
            }
        }
        self.give_back();
        self.refused = true;
        None
    }
    fn give_back(&mut self) {
        #[cfg(target_os = "linux")]
        if self.base != 0 {
            // SAFETY: both come from `room`, and nobody has an address in there any more.
            unsafe {
                munmap(std::ptr::with_exposed_provenance_mut(self.base - PAGE), SPACE);
                if self.file >= 0 {
                    close(self.file);
                }
            }
        }
        (self.base, self.tokens) = (0, 0);
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        self.give_back();
    }
}
