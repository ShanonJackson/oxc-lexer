//! Lists without copies.
//!
//! All lists of one depth follow each other in the program and never overlap. So every depth has a stream of its own in the arena, and an element gets its
//! place as soon as it begins: right behind the element before it, in the memory that the finished list will have. Whoever opens a list says where the vector
//! lies that is to be filled in; the vector is written when the next list of that stream begins, or at the end of the program, so that nothing has to happen
//! at the closing bracket.
//!
//! A stream that has no room left goes on in a larger piece of memory. The elements that the unfinished list has got so far are moved at the very end, because
//! until then somebody may still write to them.
use ast_common::raw::vector;
use joined::simd::unlikely;
use oxc_allocator::Allocator;
use std::alloc::Layout;

/// What the elements are. Lists that can be unfinished at the same time in the same frame need different streams.
pub const STATEMENTS: usize = 0;
/// Arguments, elements, properties, members of a class: 16 bytes each. A frame has only one of them.
pub const VALUES: usize = 1;
pub const SEQUENCES: usize = 2;
pub const DECLARATORS: usize = 3;
pub const PARAMETERS: usize = 4;
/// Properties of a pattern in a declaration
pub const PROPERTIES: usize = 5;
pub const CASES: usize = 6;
pub const SORTS: usize = 7;
pub const SIZES: [usize; SORTS] = [16, 16, 16, 56, 72, 48, 56];

/// The automaton refuses deeper programs.
pub const DEPTHS: usize = 128;

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Stream {
    /// Where the next element goes.
    pub next: *mut u8,
    /// Behind the room.
    end: *mut u8,
    /// The first element of the list at hand.
    base: *mut u8,
    /// Its vector. Null: there has been no list yet.
    vector: *mut u8,
}
const EMPTY: Stream = {
    // No element has this address, but an empty vector may.
    let none = std::ptr::without_provenance_mut(64);
    Stream { next: none, end: none, base: none, vector: std::ptr::null_mut() }
};
struct Move {
    from: *const u8,
    to: *mut u8,
    bytes: usize,
}

pub struct Lists {
    streams: Box<[[Stream; DEPTHS]; SORTS]>,
    /// The streams that have a list, by sort and depth.
    used: Vec<(u8, u8)>,
    moves: Vec<Move>,
    /// How many elements a stream gets room for at first.
    first: usize,
    pub arena: u64,
    allocator: *const Allocator,
}

impl Default for Lists {
    fn default() -> Self {
        Self { streams: Box::new([[EMPTY; DEPTHS]; SORTS]), used: Vec::new(), moves: Vec::new(), first: 0, arena: 0, allocator: std::ptr::null() }
    }
}

impl Lists {
    /// For a program of `n` tokens. `finish` has to be called before the next one.
    pub fn start(&mut self, allocator: &Allocator, n: usize) {
        self.allocator = allocator;
        self.arena = ast_common::raw::arena(allocator);
        self.first = (n / 64).clamp(8, 128);
    }

    /// Begins a list at depth `d`, whose vector lies at `to`, and finishes the one before it.
    ///
    /// # Safety
    /// As for all of these: between `start` and `finish`, `d` is less than `DEPTHS`, and the vectors have not been freed.
    #[inline(always)]
    pub unsafe fn open<const SORT: usize>(&mut self, d: usize, to: *mut u8) {
        let s = &raw mut (*self.streams)[SORT][d];
        let last = (*s).vector;
        if unlikely(last.is_null()) {
            self.used.push((SORT as u8, d as u8));
        } else {
            vector(last, (*s).base, ((*s).next as usize - (*s).base as usize) / SIZES[SORT], self.arena);
        }
        (*s).base = (*s).next;
        (*s).vector = to;
    }
    /// A place for the next element.
    #[inline(always)]
    pub unsafe fn cell<const SORT: usize>(&mut self, d: usize) -> *mut u8 {
        let s = &raw mut (*self.streams)[SORT][d];
        let cell = (*s).next;
        (*s).next = cell.wrapping_add(SIZES[SORT]);
        if unlikely((*s).next > (*s).end) { self.grow(SORT, d) } else { cell }
    }
    /// The place that was given out last.
    #[inline(always)]
    pub unsafe fn last<const SORT: usize>(&mut self, d: usize) -> *mut u8 {
        (*self.streams)[SORT][d].next.sub(SIZES[SORT])
    }

    #[cold]
    #[inline(never)]
    unsafe fn grow(&mut self, sort: usize, d: usize) -> *mut u8 {
        let s = &mut (*self.streams)[sort][d];
        let size = SIZES[sort];
        let bytes = s.next as usize - s.base as usize - size;
        let room = (self.first * size).max(2 * (bytes + size));
        let to = (*self.allocator).alloc_layout(Layout::from_size_align_unchecked(room, 8)).as_ptr();
        if bytes != 0 {
            self.moves.push(Move { from: s.base, to, bytes });
        }
        s.base = to;
        s.next = to.add(bytes + size);
        s.end = to.add(room);
        to.add(bytes)
    }

    /// Finishes all lists. Nobody may write to a place from `cell` any more.
    pub unsafe fn finish(&mut self) {
        for i in 0..self.used.len() {
            let (sort, d) = (self.used[i].0 as usize, self.used[i].1 as usize);
            let s = &mut (*self.streams)[sort][d];
            vector(s.vector, s.base, (s.next as usize - s.base as usize) / SIZES[sort], self.arena);
            *s = EMPTY;
        }
        self.used.clear();
        for m in self.moves.drain(..) {
            std::ptr::copy_nonoverlapping(m.from, m.to, m.bytes);
        }
    }
}
