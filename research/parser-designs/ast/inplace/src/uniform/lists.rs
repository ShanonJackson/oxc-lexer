//! Lists without copies.
//!
//! All lists of one depth follow each other in the program and never overlap. So every depth has a stream of its own in the arena, and an element gets its
//! place as soon as it begins: right behind the element before it, in the memory that the finished list will have. Whoever opens a list says where the vector
//! lies that is to be filled in; the vector is written when the next list of that stream begins, or at the end of the program, so that nothing has to happen
//! at the closing bracket.
//!
//! Most elements have 16 bytes: statements, arguments, elements, properties. A frame has only one list of them, so they share one stream, which gets its room
//! before each block of tokens. Those that can be unfinished at the same time in the same frame have streams of their own.
//!
//! A stream that has no room left goes on in a larger piece of memory. The elements that the unfinished list has got so far are moved at the very end, because
//! until then somebody may still write to them.
use ast_common::raw::vector;
use joined::simd::unlikely;
use oxc_allocator::Allocator;
use std::alloc::Layout;

pub const SEQUENCES: usize = 0;
pub const DECLARATORS: usize = 1;
pub const CASES: usize = 2;
/// Of a class
pub const MEMBERS: usize = 3;
/// Of patterns. Their bracket finds all of them at once, so that one stream is enough, whatever the depth.
pub const ELEMENTS: usize = 4;
pub const PROPERTIES: usize = 5;
pub const SORTS: usize = 6;
pub const SIZES: [usize; SORTS] = [16, 56, 56, 16, 16, 48];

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
    /// By depth, elements of 16 bytes.
    pub cells: Box<[Stream; DEPTHS]>,
    /// One more than the greatest depth that has a list of them.
    deepest: usize,
    streams: Box<[[Stream; DEPTHS]; SORTS]>,
    /// The streams that have a list, by sort and depth.
    used: Vec<(u8, u8)>,
    moves: Vec<Move>,
    pub arena: u64,
    allocator: *const Allocator,
    /// Where vectors go that nobody wants.
    nowhere: Box<[u64; 4]>,
}

impl Default for Lists {
    fn default() -> Self {
        Self {
            cells: Box::new([EMPTY; DEPTHS]),
            deepest: 0,
            streams: Box::new([[EMPTY; DEPTHS]; SORTS]),
            used: Vec::new(),
            moves: Vec::new(),
            arena: 0,
            allocator: std::ptr::null(),
            nowhere: Box::new([0; 4]),
        }
    }
}

impl Lists {
    /// Forgets the lists of the program before.
    pub fn start(&mut self, allocator: &Allocator) {
        self.cells[..self.deepest].fill(EMPTY);
        self.deepest = 0;
        for (sort, d) in self.used.drain(..) {
            self.streams[sort as usize][d as usize] = EMPTY;
        }
        self.moves.clear();
        self.allocator = allocator;
        self.arena = ast_common::raw::arena(allocator);
    }
    unsafe fn piece(&self, bytes: usize) -> *mut u8 {
        (*self.allocator).alloc_layout(Layout::from_size_align_unchecked(bytes, 8)).as_ptr()
    }

    // ---- 16 bytes ----

    /// Makes room for `count` elements at every depth up to `deepest`.
    ///
    /// # Safety
    /// As for all of these: between `start` and `finish`, depths are less than `DEPTHS`, and the vectors have not been freed.
    #[inline(always)]
    pub unsafe fn room(&mut self, deepest: usize, count: usize) {
        for d in 0..=deepest {
            let s = &self.cells[d];
            if unlikely(s.end as usize - (s.next as usize) < 16 * count) {
                self.more_cells(d, count);
            }
        }
    }
    #[cold]
    #[inline(never)]
    unsafe fn more_cells(&mut self, d: usize, count: usize) {
        while self.deepest <= d {
            self.cells[self.deepest].vector = self.nowhere.as_mut_ptr().cast();
            self.deepest += 1;
        }
        let mut s = self.cells[d];
        let bytes = s.next as usize - s.base as usize;
        let room = 2 * bytes + 16 * count;
        let to = self.piece(room);
        if bytes != 0 {
            self.moves.push(Move { from: s.base, to, bytes });
        }
        (s.base, s.next, s.end) = (to, to.add(bytes), to.add(room));
        self.cells[d] = s;
    }
    /// Begins a list at depth `d` with the element at `base`, whose vector lies at `to`, and finishes the one before it.
    #[inline(always)]
    pub unsafe fn begin(&mut self, d: usize, base: *mut u8, to: *mut u8) {
        let s = &raw mut (*self.cells)[d];
        vector((*s).vector, (*s).base, (base as usize - (*s).base as usize) / 16, self.arena);
        (*s).base = base;
        (*s).vector = to;
    }

    // ---- other sizes ----

    /// Begins a list at depth `d`, whose vector lies at `to`, and finishes the one before it.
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
    #[cold]
    #[inline(never)]
    unsafe fn grow(&mut self, sort: usize, d: usize) -> *mut u8 {
        let size = SIZES[sort];
        let s = (*self.streams)[sort][d];
        let bytes = s.next as usize - s.base as usize - size;
        let room = (8 * size).max(2 * (bytes + size));
        let to = self.piece(room);
        if bytes != 0 {
            self.moves.push(Move { from: s.base, to, bytes });
        }
        (*self.streams)[sort][d] = Stream { next: to.add(bytes + size), end: to.add(room), base: to, vector: s.vector };
        to.add(bytes)
    }

    /// Finishes all lists. Nobody may write to a place any more that was in one of them.
    pub unsafe fn finish(&mut self) {
        for d in 0..self.deepest {
            let s = self.cells[d];
            vector(s.vector, s.base, (s.next as usize - s.base as usize) / 16, self.arena);
        }
        for &(sort, d) in &self.used {
            let s = self.streams[sort as usize][d as usize];
            vector(s.vector, s.base, (s.next as usize - s.base as usize) / SIZES[sort as usize], self.arena);
        }
        for m in &self.moves {
            std::ptr::copy_nonoverlapping(m.from, m.to, m.bytes);
        }
    }
}
