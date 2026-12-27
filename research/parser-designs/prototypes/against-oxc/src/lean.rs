//! Reading the lean tape: everything the parser does not store, from what it does.
//!
//! Stored per token: role, depth, level (class rank, zero where a line break ends a statement) and, for
//! brackets, operators, assignments, arrows and conditionals, a link. The end of anything else is a
//! search for the next separator in the same frame, mostly inside one 32-byte window.
use crate::roles::*;
use crate::simd::*;
use crate::tape::Tape;

/// What a tape has to answer for the rest to follow from it.
pub trait Nodes {
    /// Highest level that ends a statement, and an assignment expression.
    const TERM: u8;
    const COMMA: u8;
    fn role(&self, i: usize) -> u8;
    /// The link of a token whose role is in `LEAN_LINK`.
    fn link(&self, i: usize) -> usize;
    /// Depth of the frame token `i` stands in.
    fn frame(&self, i: usize) -> u8;
    /// First token from `j` on in the frame at depth `d` whose level is at most `bound`.
    fn find(&self, j: usize, d: u8, bound: u8) -> usize;
    /// Whether a line ends in front of token `i`.
    fn newline(&self, i: usize) -> bool;

    fn is_semi(&self, i: usize) -> bool {
        self.role(i) == SEMI
    }
    fn is_opener(&self, i: usize) -> bool {
        self.frame(i + 1) > self.frame(i)
    }

    /// Past the terminator of the simple statement that `j` lies in.
    fn simple_end(&self, j: usize, d: u8) -> usize {
        let q = self.find(j, d, Self::TERM);
        q + self.is_semi(q) as usize
    }

    fn expr_stmt_end(&self, i: usize) -> usize {
        // The first token can carry the mark that ends the statement before it.
        self.simple_end(if self.is_opener(i) { self.link(i) + 1 } else { i + 1 }, self.frame(i))
    }

    /// One past the statement starting at `i`.
    fn stmt_end(&self, i: usize) -> usize {
        match self.role(i) {
            BLOCK => self.link(i) + 1,
            SEMI | EMPTY | HASHBANG => i + 1,
            IF => {
                let e = self.stmt_end(self.link(i + 1) + 1);
                if self.role(e) == ELSE { self.stmt_end(e + 1) } else { e }
            }
            FOR => self.stmt_end(self.link(i + 1 + (self.role(i + 1) == FOR_AWAIT) as usize) + 1),
            WHILE => self.stmt_end(self.link(i + 1) + 1),
            WITH if self.role(i + 1) == HEAD => self.stmt_end(self.link(i + 1) + 1),
            ELSE => self.stmt_end(i + 1),
            DO => self.stmt_end(self.stmt_end(i + 1)),
            DO_WHILE => {
                let e = self.link(i + 1) + 1;
                e + self.is_semi(e) as usize
            }
            SWITCH => self.link(self.link(i + 1) + 1) + 1,
            TRY => {
                let mut e = self.link(i + 1) + 1;
                if self.role(e) == CATCH {
                    e = self.stmt_end(e);
                }
                if self.role(e) == FINALLY { self.stmt_end(e) } else { e }
            }
            CATCH => {
                let j = if self.role(i + 1) == CATCH_HEAD { self.link(i + 1) + 1 } else { i + 1 };
                self.link(j) + 1
            }
            FINALLY => self.link(i + 1) + 1,
            CLASS_DECL | CLASS_EXPR => self.link(i),
            FN_DECL | FN_EXPR => {
                let mut j = i + 1;
                j += (self.role(j) == FN_STAR) as usize;
                j += (self.role(j) != PARAMS) as usize;
                self.link(self.link(j) + 1) + 1
            }
            ASYNC if self.role(i + 1) == FN_DECL => self.stmt_end(i + 1),
            LABEL => self.stmt_end(i + 2),
            RETURN | BREAK | CONTINUE if self.newline(i + 1) && !self.is_semi(i + 1) => i + 1,
            EXPORT => {
                let j = i + 1 + (self.role(i + 1) == EXPORT_DEFAULT) as usize;
                match self.role(j) {
                    FN_DECL | CLASS_DECL | VAR => self.stmt_end(j),
                    ASYNC if self.role(j + 1) == FN_DECL => self.stmt_end(j + 1),
                    _ => self.expr_stmt_end(j),
                }
            }
            VAR | RETURN | THROW | BREAK | CONTINUE | DEBUGGER | IMPORT => self.simple_end(i + 1, self.frame(i)),
            _ => self.expr_stmt_end(i),
        }
    }

    /// One past `new callee(args)` at `i`.
    fn new_end(&self, i: usize) -> usize {
        let mut j = i + 1;
        j = match self.role(j) {
            NEW => self.new_end(j),
            FN_EXPR | CLASS_EXPR => self.stmt_end(j),
            ASYNC if self.role(j + 1) == FN_EXPR => self.stmt_end(j + 1),
            _ if self.is_opener(j) => self.link(j) + 1,
            _ => j + 1,
        };
        loop {
            match self.role(j) {
                DOT | QDOT => j += 2,
                TAGGED => j += 1,
                INDEX | TAG_HEAD => j = self.link(j) + 1,
                NEWARGS => return self.link(j) + 1,
                _ => return j,
            }
        }
    }

    /// What recursive descent stores for token `i`.
    fn full_link(&self, i: usize) -> usize {
        let r = self.role(i);
        if LEAN_LINK[r as usize] {
            return self.link(i);
        }
        match r {
            SEP if self.frame(i) == 0 => i + 1, // `import a, { b }`
            SEP | DSEP | SEQ | PROP_COLON | SPREAD | REST => self.find(i + 1, self.frame(i), Self::COMMA),
            TPL_MID => self.find(i + 1, self.frame(i), Self::TERM),
            WITH if self.role(i + 1) == ATTRS => self.link(i + 1) + 1,
            NEW => self.new_end(i),
            LABEL_COLON => self.stmt_end(i + 1),
            CASE | DEFAULT_CASE => {
                // Statements up to the next clause.
                let mut j = if r == CASE { self.link(i) + 1 } else { i + 2 };
                while !matches!(self.role(j), CASE | DEFAULT_CASE | CLOSE) {
                    let e = self.stmt_end(j);
                    if e <= j {
                        return usize::MAX; // reported as a difference
                    }
                    j = e;
                }
                j
            }
            _ => self.stmt_end(i),
        }
    }
}

pub struct Tree<'a> {
    pub t: &'a Tape<'a>,
    pub role: &'a [u8],
    pub link: &'a [u32],
    /// Depth behind each token, readable from -1 to 160 behind the last one.
    pub depth: *const u8,
    pub level: *const u8,
}

impl Nodes for Tree<'_> {
    const TERM: u8 = 12 - 5;
    const COMMA: u8 = 13 - 5;
    fn role(&self, i: usize) -> u8 {
        NORM[self.role[i] as usize]
    }
    fn link(&self, i: usize) -> usize {
        self.link[i] as usize
    }
    fn frame(&self, i: usize) -> u8 {
        // SAFETY: `i <= n`, and the lane is readable at -1.
        unsafe { *self.depth.add(i).sub(1) }
    }
    fn find(&self, mut j: usize, d: u8, bound: u8) -> usize {
        // SAFETY: the lanes end in 96 tokens at depth 0 and level 0, which every search stops at.
        unsafe {
            loop {
                let same = eq(b(d), ld(self.depth.add(j).sub(1)));
                let lv = ld(self.level.add(j));
                let m = mask(and(eq(min(lv, b(bound)), lv), same));
                if likely(m != 0) {
                    return j + m.trailing_zeros() as usize;
                }
                let same = mask(same);
                if same == 0 {
                    j += 32;
                    continue;
                }
                let last = j + 31 - same.leading_zeros() as usize;
                // Behind the last token of the frame is what that token opens.
                j = if *self.depth.add(last) > d { self.link(last) + 1 } else { j + 32 };
            }
        }
    }
    fn newline(&self, i: usize) -> bool {
        breaks(self.t, i)
    }
}

/// A line terminator between tokens `i - 1` and `i`.
pub fn breaks(t: &Tape, i: usize) -> bool {
    let (a, e) = (t.spans[i - 1].end as usize, t.spans[i].start as usize);
    let s = &t.src[a..e];
    s.iter().enumerate().any(|(j, &c)| c == b'\n' || c == b'\r' || (c == 0xE2 && s[j + 1] == 0x80 && matches!(s[j + 2], 0xA8 | 0xA9)))
}
