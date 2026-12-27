//! Lists without copies.
//!
//! All lists of one depth follow each other in the program and never overlap. So every depth has streams of its own in the arena, and an element goes to its
//! final place as soon as it ends: right behind the element before it. The closer only has to write the vector, and the next list begins where this one ended.
//!
//! An element ends in front of a comma or closer. Which of the two it is, and whether there is an element at all, is hard to predict; so both take the same way
//! through the loop, and an element that does not exist is overwritten by the next one.
//!
//! A stream without room goes on in a larger piece of memory, and takes along what the unfinished list has got so far.
use super::builder::*;
use super::lanes::NO_ELEMENT;
use crate::nodes::expression;
use crate::uniform::lanes::{list, short_list};
use ast_common::raw::{Val, vector};
use joined::simd::unlikely;
use oxc_allocator::Allocator;
use std::alloc::Layout;

/// Lists that can be unfinished at the same time in the same bracket need different streams.
///
/// Arguments, elements, properties, parameters
pub const VALUES: usize = 0;
/// Statements, members of a class
pub const BODIES: usize = 1;
pub const SEQUENCES: usize = 2;

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Stream {
    /// Where the next element goes.
    pub next: *mut u8,
    /// Behind the room.
    pub end: *mut u8,
    /// The first element of the list at hand.
    pub base: *mut u8,
}
const NO_STREAM: Stream = {
    // No element has this address, but an empty vector may.
    let none = std::ptr::without_provenance_mut(64);
    Stream { next: none, end: none, base: none }
};

pub struct Lists {
    streams: Box<[[Stream; 3]; DEPTHS + 1]>,
    /// How many elements a stream gets room for at first.
    first: usize,
    pub arena: u64,
    allocator: *const Allocator,
}
impl Default for Lists {
    fn default() -> Self {
        Self { streams: Box::new([[NO_STREAM; 3]; DEPTHS + 1]), first: 0, arena: 0, allocator: std::ptr::null() }
    }
}

impl Lists {
    /// For a program of `n` tokens. The one before it had no list deeper than `deepest`.
    pub fn start(&mut self, allocator: &Allocator, n: usize, deepest: usize) {
        self.allocator = allocator;
        self.arena = ast_common::raw::arena(allocator);
        self.first = (n / 64).clamp(8, 1024);
        self.streams[..=deepest].fill([NO_STREAM; 3]);
    }
    #[inline(always)]
    pub unsafe fn stream(&mut self, d: usize, sort: usize) -> *mut Stream {
        (&raw mut *self.streams).cast::<Stream>().add(3 * d + sort)
    }
    /// Makes room for `more` elements.
    #[cold]
    #[inline(never)]
    pub unsafe fn grow(&mut self, s: *mut Stream, more: usize) {
        let bytes = (*s).next as usize - (*s).base as usize;
        let room = (2 * bytes).max(16 * self.first.max(more));
        let to = (*self.allocator).alloc_layout(Layout::from_size_align_unchecked(bytes + room, 8)).as_ptr();
        std::ptr::copy_nonoverlapping((*s).base, to, bytes);
        *s = Stream { next: to.add(bytes), end: to.add(bytes + room), base: to };
    }
    /// A place for the next element.
    #[inline(always)]
    pub unsafe fn cell(&mut self, d: usize, sort: usize) -> *mut u8 {
        let s = self.stream(d, sort);
        if unlikely((*s).next == (*s).end) {
            self.grow(s, 1);
        }
        let cell = (*s).next;
        (*s).next = cell.add(16);
        cell
    }
    /// Finishes the list at hand, whose vector lies at `to`.
    #[inline(always)]
    pub unsafe fn close(&mut self, d: usize, sort: usize, to: *mut u8) {
        let s = self.stream(d, sort);
        vector(to, (*s).base, ((*s).next as usize - (*s).base as usize) / 16, self.arena);
        (*s).base = (*s).next;
    }
}

impl Builder<'_, '_, '_> {
    /// The elements that end in this block, and their lists.
    #[inline(never)]
    pub unsafe fn elements(&mut self) {
        let from = self.from;
        let words = (self.to - from).div_ceil(64);
        let masks = &*std::ptr::slice_from_raw_parts(self.m.masks.as_ptr(), words);
        let (events, closers) = (self.m.events.as_mut_ptr(), self.m.closers.as_mut_ptr());
        let end = list(masks, |m| m.elements, from, events);
        let mut closers = Closers { next: closers, end: short_list(masks, |m| m.closers, from, closers) };
        let (val, flags, depth) = (self.val, self.flags, self.depth);
        let streams = self.m.lists.stream(0, VALUES);
        let mut p = events.cast_const();
        while p < end {
            let t = *p as usize - 1;
            p = p.add(1);
            let s = streams.add(3 * *depth.add(t) as usize);
            if unlikely((*s).next == (*s).end) {
                // The lists that end before this one know the old addresses.
                self.vectors(&mut closers, t as i32);
                self.m.lists.grow(s, 1);
            }
            let cell = (*s).next;
            soon(cell);
            (*val.wrapping_add(t)).write(cell);
            let next = cell.add((!*flags.wrapping_add(t) & NO_ELEMENT) as usize / 8);
            (*s).next = next;
            // Nobody asks for the value any more. The closer has to know where its list ends, since the loop goes on to the next ones.
            *val.wrapping_add(t) = Val(next as u64);
        }
        self.vectors(&mut closers, i32::MAX);
    }
    /// The vectors of the lists that end up to token `last`.
    #[inline(always)]
    unsafe fn vectors(&mut self, closers: &mut Closers, last: i32) {
        while closers.next < closers.end && *closers.next <= last {
            let c = *closers.next as usize;
            closers.next = closers.next.add(1);
            let s = self.m.lists.stream(*self.depth.add(c).sub(1) as usize, VALUES);
            let (first, end) = ((*s).base, self.value(c - 1).0 as *mut u8);
            (*s).base = end;
            let kind = *self.closes.wrapping_add(c) & KIND;
            if unlikely(kind != 0) {
                self.changed(c, kind, first, end);
            } else {
                vector(*self.ends(c), first, (end as usize - first as usize) / 16, self.arena);
            }
        }
    }

    /// `a, b, c`: the operands in front of the commas. The last comma has made the node and keeps the last operand in it.
    #[inline(never)]
    pub unsafe fn sequences(&mut self) {
        let from = self.from;
        let words = (self.to - from).div_ceil(64);
        let masks = &*std::ptr::slice_from_raw_parts(self.m.masks.as_ptr(), words);
        let events = self.m.events.as_mut_ptr();
        let end = short_list(masks, |m| m.sequences, from, events);
        let mut p = events.cast_const();
        while p < end {
            let t = *p as usize;
            p = p.add(1);
            let d = self.deep(t);
            let cell = self.m.lists.cell(d, SEQUENCES);
            self.value(t - 1).write(cell);
            let v = self.value(t);
            if v.tag() != expression::SEQUENCE {
                continue;
            }
            let node = plain(v).node();
            let cell = self.m.lists.cell(d, SEQUENCES);
            let first = Val::read((*self.m.lists.stream(d, SEQUENCES)).base);
            *node.cast::<u32>() = first.start();
            self.m.lists.close(d, SEQUENCES, node.add(16));
            if v.0 & STATEMENT == 0 {
                Self::copy::<2>(node.add(40), cell);
            } else {
                self.m.copies.push((node.add(40), cell));
            }
        }
    }
}
struct Closers {
    next: *const i32,
    end: *const i32,
}
