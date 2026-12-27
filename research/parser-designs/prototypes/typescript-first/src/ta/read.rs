//! The tree the automaton leaves behind, and how to read it: `role`, `depth`, `key`, `span` and `far`, see
//! ../../vpa/src/read.rs. New here are brackets that end in front of a token instead of with one.
use super::auto::{Far, Machine, OWN, opener_from};
use super::classes::{closes, opens, unclosed};
use crate::roles::*;
use crate::simd::*;
use crate::tape::Tape;

#[derive(Clone, Copy)]
pub struct Ast<'a> {
    pub t: &'a Tape<'a>,
    pub m: &'a Machine,
    /// Raw roles.
    pub role: *const u8,
    pub class: *const u8,
    pub depth: *const u8,
    pub key: *const u8,
    pub span: *const u8,
    pub far: &'a Far,
}

// SAFETY of all below: only asked about tokens; the lanes have room in front and behind.
impl Ast<'_> {
    pub fn role(&self, i: usize) -> u8 {
        unsafe { self.m.role[*self.role.add(i) as usize] }
    }
    pub fn class(&self, i: usize) -> u8 {
        unsafe { *self.class.add(i) }
    }
    /// Depth of the frame token `i` stands in.
    pub fn frame(&self, i: usize) -> u8 {
        unsafe { *self.depth.add(i).sub(1) }
    }
    pub fn level(&self, i: usize) -> u8 {
        unsafe { *self.key.add(i) & 15 }
    }
    pub fn is_opener(&self, i: usize) -> bool {
        opens(self.class(i))
    }
    /// The closer of the bracket token `i` opens, or the token in front of which it ends.
    pub fn closer(&self, i: usize) -> usize {
        let near = unsafe { *self.span.add(i) } as usize;
        if likely(near != 0) {
            return i + near;
        }
        if unclosed(self.class(i)) {
            return unsafe { super::auto::behind(self.depth, i, self.frame(i)) };
        }
        let below = self.far.mask[i / 64] & ((1 << (i % 64)) - 1);
        self.far.to[self.far.rank[i / 64] as usize + below.count_ones() as usize] as usize
    }
    /// The opener of the frame token `i` stands in.
    pub fn enclosing(&self, i: usize) -> Option<usize> {
        let d = self.frame(i);
        if d == 0 { None } else { unsafe { opener_from(self.depth, 0, i, d - 1) } }
    }
    /// The opener of closer `i`.
    pub fn open(&self, i: usize) -> usize {
        self.enclosing(i).unwrap_or(0)
    }
    /// One past the last token of what token `i` opens; for a bracket, its closer.
    pub fn end(&self, i: usize) -> usize {
        let near = unsafe { *self.span.add(i) } as usize;
        if near != 0 {
            return i + near;
        }
        if self.is_opener(i) {
            return self.closer(i);
        }
        let bound = match self.m.bound[unsafe { *self.role.add(i) } as usize] {
            OWN => self.level(i).min(13),
            x => x,
        };
        self.find(i + 1, self.frame(i + 1), bound)
    }
    /// First token from `j` on that stands outside of the frame at depth `d`, or in it with a level of at most `bound`.
    pub fn find(&self, mut j: usize, d: u8, bound: u8) -> usize {
        unsafe {
            while j <= self.t.n {
                let f = ld(self.depth.add(j).sub(1));
                let same = eq(b(d), f);
                let m = mask(or(gt(b(d), f), and(same, gt(b(bound + 1), and(ld(self.key.add(j)), b(15))))));
                if likely(m != 0) {
                    return j + m.trailing_zeros() as usize;
                }
                let same = mask(same);
                let last = (j + 31).saturating_sub(same.leading_zeros() as usize);
                // Behind the last token of the frame is what that token opens.
                j = if same != 0 && self.is_opener(last) { self.closer(last) + !unclosed(self.class(last)) as usize } else { j + 32 };
            }
            self.t.n
        }
    }
    /// What recursive descent stores.
    pub fn link(&self, i: usize) -> usize {
        match self.role(i) {
            CLOSE | TPL_TAIL => self.open(i),
            _ if closes(self.class(i)) => self.end(i),
            CLASS_DECL | CLASS_EXPR => self.closer(self.closer(i)) + 1,
            EXTENDS => {
                let mut j = i + 1;
                while self.frame(j) == self.frame(i) && !matches!(self.role(j), IFACE_BODY | IMPLEMENTS) {
                    j = if self.is_opener(j) { self.closer(j) } else { j } + 1;
                }
                j
            }
            _ => self.end(i),
        }
    }
    pub fn newline(&self, i: usize) -> bool {
        i == 0 || unsafe { super::auto::breaks(self.t, i - 1) }
    }
}
