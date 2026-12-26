//! The tree that `engine` and `auto` leave behind, and how to read it. `examples/functions.rs` goes from a file to its tree and asks a first question.
//! What can be asked about a node are the methods of `Ast` and those of the trait `lean::Nodes`.
//!
//! A node is named by its anchor token: an operator, an opening bracket, a keyword, a name. Four lanes with a byte per
//! token and one list say everything:
//!
//! `role`   what the token means
//! `depth`  how many brackets are open behind it, `? :` and `case :` counted as brackets
//! `key`    16 times the depth in front of it plus its level: 0 closes the bracket, 1 ends a statement, 2 is a comma,
//!          3 to 14 are operators by precedence, 15 is everything else
//! `span`   tokens up to the end of what it opens: its right side, its bracket, its operand's chain of members
//! `far`    closers of brackets too long for `span`, which says 0 there. Other ends that `span` cannot say are searched, see `end`
use crate::lean::{Nodes, shut};
use crate::roles::*;
use crate::simd::*;
use crate::spans::Far;
use crate::tape::Tape;

/// The highest level that ends a token's right side, by role; for `BIN` it is the operator's own.
pub static RIGHT: [u8; 256] = {
    let mut t = [14; 256];
    let lists = [ASSIGN, INIT, DEFAULT, FIELD, ARROW, COND_C, YIELD, YIELD_STAR, SPREAD, REST, SEP, DSEP, SEQ, PROP_COLON, TASSIGN, TDEFAULT];
    let types = [ANNOT, TLEAD, TARROW, TNEW, TIS, TASSERTS, TCOND_C, TCONSTRAINT, MAP_IN];
    let statements = [
        SEMI, EMPTY, FOR_SEMI, TPL_MID, VAR, RETURN, THROW, BREAK, CONTINUE, DEBUGGER, IMPORT, EXPORT, EXPORT_DEFAULT, FOR_IN, FOR_OF,
        LABEL_COLON, CASE_COLON, TYPE_DECL, EXPORT_EQ, IMPORT_EQ,
    ];
    let mut i = 0;
    while i < lists.len() {
        t[lists[i] as usize] = 2;
        i += 1;
    }
    i = 0;
    while i < types.len() {
        t[types[i] as usize] = 3;
        i += 1;
    }
    i = 0;
    while i < statements.len() {
        t[statements[i] as usize] = 1;
        i += 1;
    }
    t
};

#[derive(Clone, Copy)]
pub struct Ast<'a> {
    pub t: &'a Tape<'a>,
    pub role: *const u8,
    pub depth: *const u8,
    pub key: *const u8,
    pub span: *const u8,
    pub far: Option<&'a Far>,
}

/// The nearest token before `i` that stands at depth `d` or less: the opener if `d` is the depth in front of it.
/// `depth` holds the depths behind the tokens and is readable 33 bytes before the first.
#[inline(always)]
pub unsafe fn opener(depth: *const u8, i: usize, d: u8) -> Option<usize> {
    unsafe {
        let mut end = i;
        loop {
            let v = ld(depth.add(end).sub(33));
            let m = mask(eq(min(v, b(d)), v));
            if likely(m != 0) {
                let back = m.leading_zeros() as usize + 1;
                return end.checked_sub(back);
            }
            end = end.checked_sub(32)?;
        }
    }
}

/// One past the first token from `i` on behind which the depth is `d` or less.
#[inline(always)]
pub unsafe fn behind(depth: *const u8, mut i: usize, d: u8) -> usize {
    unsafe {
        loop {
            let v = ld(depth.add(i));
            let m = mask(eq(min(v, b(d)), v));
            if likely(m != 0) {
                return i + m.trailing_zeros() as usize + 1;
            }
            i += 32;
        }
    }
}

impl Ast<'_> {
    pub fn level(&self, i: usize) -> u8 {
        // SAFETY: only asked about tokens.
        unsafe { *self.key.add(i) & 15 }
    }
    /// The closer of the bracket token `i` opens.
    #[inline]
    pub fn closer(&self, i: usize) -> usize {
        // SAFETY: as above.
        let near = unsafe { *self.span.add(i) } as usize;
        if likely(near != 0) { i + near } else { self.long(i) }
    }
    /// The closer of a bracket longer than `span` can say.
    fn long(&self, i: usize) -> usize {
        shut(self.role(i)) as usize + match self.far {
            Some(far) => far.closer(i),
            // SAFETY: as above.
            None => unsafe { behind(self.depth, i + 1, self.frame(i)) - 1 },
        }
    }
    /// The opener of the frame token `i` stands in.
    pub fn enclosing(&self, i: usize) -> Option<usize> {
        let d = self.frame(i);
        // SAFETY: as above, and the depth lane has room in front.
        if d == 0 { None } else { unsafe { opener(self.depth, i, d - 1) } }
    }
    /// The token in front of `i` in its frame, or the opener of the bracket that ends in front of it.
    pub fn in_front(&self, i: usize) -> usize {
        // SAFETY: as above.
        unsafe { opener(self.depth, i, self.frame(i)) }.unwrap_or(0)
    }
    /// The opener of closer `i`.
    pub fn open(&self, i: usize) -> usize {
        // SAFETY: as above.
        unsafe { opener(self.depth, i, self.frame(i).wrapping_sub(1)) }.unwrap_or(0)
    }
    /// One past the last token of what token `i` opens; for a bracket, its closer.
    pub fn end(&self, i: usize) -> usize {
        // SAFETY: as above.
        let near = unsafe { *self.span.add(i) } as usize;
        if near != 0 {
            return i + near;
        }
        if self.is_opener(i) {
            return self.long(i);
        }
        let bound = match self.role(i) {
            BIN | TUNION | TINTER | TEXTENDS => self.level(i).min(13),
            UNARY | TOP => 13,
            PREFIX | AWAIT => {
                // `**` ends them, but neither the body of a function nor a comma in front of that of a class. Those have the same level.
                let mut j = self.find(i + 1, self.frame(i + 1), 14);
                loop {
                    let from = match self.role(j) {
                        FNBODY | CLASS_BODY => self.end(j),
                        HSEP => j,
                        _ => return j,
                    };
                    j = self.find(from + 1, self.frame(i + 1), 14);
                }
            }
            TARROW_X | TNEW_X | TLEAD_X | TIS_X | TASSERTS_X | TCOND_C_X => 4,
            r => RIGHT[r as usize],
        };
        self.find(i + 1, self.frame(i + 1), bound)
    }
}

impl Nodes for Ast<'_> {
    const TERM: u8 = 1;
    fn role(&self, i: usize) -> u8 {
        // SAFETY: as above.
        unsafe { *self.role.add(i) }
    }
    fn frame(&self, i: usize) -> u8 {
        // SAFETY: as above.
        unsafe { *self.depth.add(i).sub(1) }
    }
    fn link(&self, i: usize) -> usize {
        match self.role(i) {
            CLOSE | TPL_TAIL => self.open(i),
            _ => self.end(i),
        }
    }
    fn find(&self, mut j: usize, d: u8, bound: u8) -> usize {
        // SAFETY: the lanes reach 128 tokens behind the last one.
        unsafe {
            while j <= self.t.n {
                let front = ld(self.depth.add(j).sub(1));
                let same = eq(b(d), front);
                // A bracket without a closer ends where the depth falls.
                let m = mask(or(above(b(d), front), and(same, gt(b(bound + 1), and(ld(self.key.add(j)), b(15))))));
                if likely(m != 0) {
                    return j + m.trailing_zeros() as usize;
                }
                let same = mask(same);
                let last = (j + 31).saturating_sub(same.leading_zeros() as usize);
                // Behind the last token of the frame is what that token opens.
                j = if same != 0 && self.is_opener(last) { self.past(last) } else { j + 32 };
            }
            self.t.n
        }
    }
    fn newline(&self, i: usize) -> bool {
        crate::lean::breaks(self.t, i)
    }
}
