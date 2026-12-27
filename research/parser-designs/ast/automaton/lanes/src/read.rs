//! The lanes that `auto` leaves behind, and how to read them.
//!
//! A node is named by its anchor token: an operator, an opening bracket, a keyword, a name. Three lanes with a byte per token say everything:
//!
//! `role`   what the token means
//! `depth`  how many brackets are open behind it, `? :` and `case :` counted as brackets
//! `key`    16 times the depth in front of it plus its level: 0 closes the bracket, 1 ends a statement, 2 is a comma,
//!          3 to 14 are operators by precedence, 15 is everything else
use crate::lean::Nodes;
use crate::roles::*;
use crate::simd::*;
use crate::tape::Tape;

/// The highest level that ends a token's right side, by role; for `BIN` it is the operator's own.
static RIGHT: [u8; 256] = {
    let mut t = [14; 256];
    let lists = [ASSIGN, INIT, DEFAULT, FIELD, ARROW, COND_C, YIELD, YIELD_STAR, SPREAD, REST, SEP, DSEP, SEQ, PROP_COLON];
    let statements = [
        SEMI, EMPTY, FOR_SEMI, TPL_MID, VAR, RETURN, THROW, BREAK, CONTINUE, DEBUGGER, IMPORT, EXPORT, EXPORT_DEFAULT, FOR_IN, FOR_OF,
        LABEL_COLON, CASE_COLON,
    ];
    let mut i = 0;
    while i < lists.len() {
        t[lists[i] as usize] = 2;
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
    pub fn closer(&self, i: usize) -> usize {
        // SAFETY: as above. All brackets are closed, and behind the last token the depth is 0.
        unsafe { behind(self.depth, i + 1, self.frame(i)) - 1 }
    }
    /// The opener of the frame token `i` stands in.
    pub fn enclosing(&self, i: usize) -> Option<usize> {
        let d = self.frame(i);
        // SAFETY: as above, and the depth lane has room in front.
        if d == 0 { None } else { unsafe { opener(self.depth, i, d - 1) } }
    }
    /// The opener of closer `i`.
    pub fn open(&self, i: usize) -> usize {
        // SAFETY: as above.
        unsafe { opener(self.depth, i, *self.depth.add(i)) }.unwrap_or(0)
    }
    /// One past the last token of what token `i` opens; for a bracket, its closer.
    pub fn end(&self, i: usize) -> usize {
        if self.is_opener(i) {
            return self.closer(i);
        }
        let bound = match self.role(i) {
            BIN => self.level(i).min(13),
            r => RIGHT[r as usize],
        };
        self.find(i + 1, self.frame(i + 1), bound)
    }
}

impl Nodes for Ast<'_> {
    const TERM: u8 = 1;
    const COMMA: u8 = 2;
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
            EXTENDS | CLASS_DECL | CLASS_EXPR => {
                let mut j = i + 1;
                while self.role(j) != CLASS_BODY {
                    j = match self.role(j) {
                        CLASS_EXPR => self.link(j),
                        _ if self.is_opener(j) => self.closer(j) + 1,
                        _ => j + 1,
                    };
                }
                if self.role(i) == EXTENDS { j } else { self.closer(j) + 1 }
            }
            _ => self.end(i),
        }
    }
    fn find(&self, mut j: usize, d: u8, bound: u8) -> usize {
        // SAFETY: the lanes reach 128 tokens behind the last one.
        unsafe {
            while j <= self.t.n {
                let same = eq(b(d), ld(self.depth.add(j).sub(1)));
                let m = mask(and(same, gt(b(bound + 1), and(ld(self.key.add(j)), b(15)))));
                if likely(m != 0) {
                    return j + m.trailing_zeros() as usize;
                }
                j += 32;
            }
            self.t.n
        }
    }
    fn newline(&self, i: usize) -> bool {
        crate::lean::breaks(self.t, i)
    }

    /// The same as what the trait provides, but that would need the stack for every `if` and `do` in front of the end.
    fn stmt_end(&self, mut i: usize) -> usize {
        // Those whose first part is not complete yet
        let mut open = Vec::new();
        loop {
            match self.role(i) {
                r @ (IF | DO) => {
                    open.push(r);
                    i = if r == IF { self.closer(i + 1) + 1 } else { i + 1 };
                }
                FOR => i = self.closer(i + 1 + (self.role(i + 1) == FOR_AWAIT) as usize) + 1,
                WHILE => i = self.closer(i + 1) + 1,
                WITH if self.role(i + 1) == HEAD => i = self.closer(i + 1) + 1,
                LABEL => i += 2,
                ELSE => i += 1,
                _ => {
                    let end = Simple(self).stmt_end(i);
                    // An `else` or `while` that stands there belongs to the last of them.
                    while open.last() == Some(&IF) && self.role(end) != ELSE {
                        open.pop();
                    }
                    if open.pop().is_none() {
                        return end;
                    }
                    i = end;
                }
            }
        }
    }
}

/// The same lanes for statements that no other statement ends with.
struct Simple<'a>(&'a Ast<'a>);
impl Nodes for Simple<'_> {
    const TERM: u8 = Ast::TERM;
    const COMMA: u8 = Ast::COMMA;
    fn role(&self, i: usize) -> u8 {
        self.0.role(i)
    }
    fn link(&self, i: usize) -> usize {
        self.0.link(i)
    }
    fn frame(&self, i: usize) -> u8 {
        self.0.frame(i)
    }
    fn find(&self, j: usize, d: u8, bound: u8) -> usize {
        self.0.find(j, d, bound)
    }
    fn newline(&self, i: usize) -> bool {
        self.0.newline(i)
    }
}
