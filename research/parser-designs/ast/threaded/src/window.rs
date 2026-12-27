//! Memory for the lanes of a long program: the same few pages again and again, one after the other, so that what the first pass writes for the next tokens
//! takes the place of what nobody asks for any more and stays in the nearest caches. The engine does not know about it: token `i` is where it would be without.
//!
//! This takes pages that are mapped many times. On Linux `mremap` makes another mapping of shared ones if it hears that the old mapping has no length.
//! Elsewhere, or if the system refuses, the lanes are as long as the program; the feature `plain` does the same.
use crate::engine::{FRONT, RING, VALUES};
use core::ffi::c_int;

const PAGE: usize = 4096;
/// The classes take two bytes each, the values eight.
const CLASSES: usize = 2 * RING;
const _: () = assert!(CLASSES.is_multiple_of(PAGE) && VALUES.is_multiple_of(PAGE) && FRONT + 8 <= PAGE);
/// Address space for the page of `Core`, the classes and the values
const SPACE: usize = PAGE + VALUES + 4 * VALUES;

#[derive(Default)]
pub(crate) struct Window {
    /// Where the classes begin, 0 without. The page in front of them starts with a mark and ends with `Core`.
    base: usize,
    /// How many tokens there is room for already.
    tokens: usize,
    refused: bool,
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn mmap(at: *mut u8, len: usize, protection: c_int, flags: c_int, file: c_int, from: i64) -> *mut u8;
    fn mremap(old: *mut u8, old_len: usize, len: usize, flags: c_int, ...) -> *mut u8;
    fn madvise(at: *mut u8, len: usize, advice: c_int) -> c_int;
    fn munmap(at: *mut u8, len: usize) -> c_int;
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
    /// `MREMAP_MAYMOVE | MREMAP_FIXED`
    pub const MOVE_TO: c_int = 3;
    pub const WIPE_ON_FORK: c_int = 18;
    pub const POPULATE_WRITE: c_int = 23;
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
            let at = |address: usize| std::ptr::with_exposed_provenance_mut::<u8>(address);
            // The copy of a process that `fork` makes would write into the same pages as the process itself. There the mark is gone.
            if self.base != 0 && *at(self.base - PAGE) == 0 {
                self.give_back();
            }
            if self.base == 0 {
                let all = mmap(std::ptr::null_mut(), SPACE, 0, PRIVATE | ANONYMOUS | NORESERVE, -1, 0);
                if all.addr() == usize::MAX {
                    self.refused = true;
                    return None;
                }
                (self.base, self.tokens) = (all.expose_provenance() + PAGE, RING);
                let map = |at: *mut u8, len: usize, flags: c_int| mmap(at, len, READ_WRITE, flags | ANONYMOUS | FIXED, -1, 0) == at;
                // `Core`, what stands in front of the first value, and the pages for both
                self.refused = !map(all, PAGE, PRIVATE)
                    || !map(all.add(VALUES), PAGE, PRIVATE)
                    || madvise(all, PAGE, WIPE_ON_FORK) != 0
                    || !map(all.add(PAGE), CLASSES, SHARED | POPULATE)
                    || !map(all.add(PAGE + VALUES), 8 * RING, SHARED | POPULATE);
                if !self.refused {
                    *all = 1;
                }
            }
            let base = at(self.base);
            while !self.refused && self.tokens < n + 128 {
                let again = |first: *mut u8, len: usize, to: *mut u8| {
                    let there = mremap(first, 0, len, MOVE_TO, to) == to;
                    // Where this is not known, the pages come one by one.
                    madvise(to, len, POPULATE_WRITE);
                    there
                };
                self.refused = !again(base, CLASSES, base.add(2 * self.tokens)) || !again(base.add(VALUES), 8 * RING, base.add(VALUES + 8 * self.tokens));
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
            // SAFETY: they come from `room`, and nobody has an address in there any more.
            unsafe {
                munmap(std::ptr::with_exposed_provenance_mut(self.base - PAGE), SPACE);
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
