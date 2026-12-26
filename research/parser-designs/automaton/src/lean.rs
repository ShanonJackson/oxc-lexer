//! Reading the tree: everything the parser does not store, from what it does.
use crate::roles::*;
use crate::tape::Tape;

/// Brackets that end behind their last token instead of with a closer.
pub fn shut(role: u8) -> bool {
    matches!(role, ANNOT | TAS | MAP_AS | TBOUND)
}

/// What a tape has to answer for the rest to follow from it.
pub trait Nodes {
    /// Highest level that ends a statement.
    const TERM: u8;
    fn role(&self, i: usize) -> u8;
    /// Where the right side of token `i` ends; for a bracket its closer, for a closer its opener.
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
    /// One past the bracket that token `i` opens.
    fn past(&self, i: usize) -> usize {
        self.link(i) + !shut(self.role(i)) as usize
    }
    fn skip(&self, i: usize) -> usize {
        if self.is_opener(i) { self.past(i) } else { i + 1 }
    }

    /// Past the terminator of the simple statement that `j` lies in.
    fn simple_end(&self, j: usize, d: u8) -> usize {
        let q = self.find(j, d, Self::TERM);
        q + self.is_semi(q) as usize
    }
    fn expr_stmt_end(&self, i: usize) -> usize {
        // The first token can carry the mark that ends the statement before it.
        self.simple_end(self.skip(i), self.frame(i))
    }
    /// The first token from `j` on whose role is one of these; what stands between is the head of a class or interface.
    fn head_end(&self, mut j: usize, roles: &[u8]) -> usize {
        while !roles.contains(&self.role(j)) {
            j = match self.role(j) {
                CLASS_EXPR | FN_EXPR => self.stmt_end(j),
                _ => self.skip(j),
            };
        }
        j
    }
    /// One past `@a.b(c)` at `i`.
    fn decorator_end(&self, i: usize) -> usize {
        let mut j = self.skip(i + 1);
        loop {
            match self.role(j) {
                DOT => j += 2,
                NONNULL => j += 1,
                CALL | TARGS => j = self.past(j),
                _ => return j,
            }
        }
    }

    /// One past the statement starting at `i`. Statements inside of statements take no stack, except in `do`.
    fn stmt_end(&self, mut i: usize) -> usize {
        // Of the `if`s around token `i`, those whose `else` has not come yet.
        let mut ifs = 0;
        loop {
            i = match self.role(i) {
                IF => {
                    ifs += 1;
                    self.link(i + 1) + 1
                }
                FOR => self.link(i + 1 + (self.role(i + 1) == FOR_AWAIT) as usize) + 1,
                WHILE => self.link(i + 1) + 1,
                WITH if self.role(i + 1) == HEAD => self.link(i + 1) + 1,
                // `declare`, `abstract`, and `const` in front of `enum`
                ELSE | MOD => i + 1,
                ASYNC if self.role(i + 1) == FN_DECL => i + 1,
                LABEL => i + 2,
                DECORATOR => self.decorator_end(i),
                DO => self.stmt_end(i + 1),
                _ => {
                    let e = self.last_end(i);
                    if ifs == 0 || self.role(e) != ELSE {
                        return e;
                    }
                    ifs -= 1;
                    e + 1
                }
            }
        }
    }
    /// The same for one that ends with something else than a statement.
    fn last_end(&self, i: usize) -> usize {
        match self.role(i) {
            BLOCK => self.link(i) + 1,
            SEMI | EMPTY | HASHBANG => i + 1,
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
            CLASS_DECL | CLASS_EXPR => self.link(self.head_end(i + 1, &[CLASS_BODY])) + 1,
            INTERFACE => self.link(self.head_end(i + 1, &[IFACE_BODY])) + 1,
            ENUM => self.link(i + 2) + 1,
            NAMESPACE => {
                let mut j = i + 1;
                if self.role(j) != NS_BODY {
                    j += 1;
                    while self.role(j) == DOT {
                        j += 2;
                    }
                }
                // `declare module 'a' with {type: 'b'} {}`
                if self.role(j) == WITH && self.role(j + 1) == ATTRS {
                    j = self.link(j + 1) + 1;
                }
                if self.role(j) == NS_BODY { self.link(j) + 1 } else { j + self.is_semi(j) as usize }
            }
            FN_DECL | FN_EXPR => {
                let mut j = self.link(self.head_end(i + 1, &[PARAMS])) + 1;
                if self.role(j) == ANNOT {
                    j = self.past(j);
                }
                if self.role(j) == FNBODY { self.link(j) + 1 } else { j + self.is_semi(j) as usize }
            }
            RETURN | BREAK | CONTINUE if self.newline(i + 1) && !self.is_semi(i + 1) => i + 1,
            EXPORT => {
                let j = i + 1 + (self.role(i + 1) == EXPORT_DEFAULT) as usize;
                match self.role(j) {
                    FN_DECL | CLASS_DECL | VAR | MOD | DECORATOR | TYPE_DECL | INTERFACE | ENUM | NAMESPACE | IMPORT => self.stmt_end(j),
                    ASYNC if self.role(j + 1) == FN_DECL => self.stmt_end(j + 1),
                    _ => self.expr_stmt_end(j),
                }
            }
            VAR | RETURN | THROW | BREAK | CONTINUE | DEBUGGER | IMPORT | TYPE_DECL => self.simple_end(i + 1, self.frame(i)),
            _ => self.expr_stmt_end(i),
        }
    }

    /// One past `new callee(args)` at `i`.
    fn new_end(&self, i: usize) -> usize {
        let mut j = i + 1;
        j = match self.role(j) {
            NEW => self.new_end(j),
            ASYNC if self.role(j + 1) == FN_EXPR => self.stmt_end(j + 1),
            FN_EXPR | CLASS_EXPR | DECORATOR => self.stmt_end(j),
            _ => self.skip(j),
        };
        loop {
            match self.role(j) {
                DOT | QDOT => j += 2,
                TAGGED | NONNULL => j += 1,
                // `class a extends new b<c> {`: these types belong to `extends`.
                TARGS if matches!(self.role(self.past(j)), CLASS_BODY | IMPLEMENTS) && !self.newline(self.past(j)) => return j,
                INDEX | TAG_HEAD | TARGS => j = self.past(j),
                NEWARGS => return self.link(j) + 1,
                _ => return j,
            }
        }
    }

    /// What recursive descent stores for token `i`.
    fn full_link(&self, i: usize) -> usize {
        let r = self.role(i);
        match r {
            SEP if matches!(self.role(i + 1), STAR | IMPORT_SPECS) => i + 1, // `import a, { b }`
            // The annotation is not part of it.
            REST if matches!(self.role(i + 1), BIND | ARRAY_BIND | OBJECT_BIND) => self.skip(i + 1),
            TEXTENDS | TARROW_X | TNEW_X | TLEAD_X | TIS_X | TASSERTS_X | TCOND_C_X => {
                // The `?` around it, not one inside: `A extends () => B extends C ? D : E ? ..`
                let e = self.link(i);
                if self.role(e) == TEXTENDS { self.full_link(self.link(self.link(e))) } else { e }
            }
            EXTENDS => self.head_end(i + 1, &[CLASS_BODY, IFACE_BODY, IMPLEMENTS]),
            IMPLEMENTS => self.head_end(i + 1, &[CLASS_BODY]),
            DECORATOR => self.decorator_end(i),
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
            STATIC => self.link(i + 1) + 1,
            VAR | IF | ELSE | FOR | WHILE | DO | DO_WHILE | RETURN | THROW | BREAK | CONTINUE | TRY | CATCH | FINALLY | SWITCH | WITH | DEBUGGER
            | IMPORT | EXPORT | FN_DECL | FN_EXPR | CLASS_DECL | CLASS_EXPR | TYPE_DECL | INTERFACE | ENUM | NAMESPACE => self.stmt_end(i),
            _ => self.link(i),
        }
    }
}

/// A line terminator between tokens `i - 1` and `i`.
pub fn breaks(t: &Tape, i: usize) -> bool {
    let (a, e) = (t.spans[i - 1].end as usize, t.spans[i].start as usize);
    let s = &t.src[a..e];
    s.iter().enumerate().any(|(j, &c)| c == b'\n' || c == b'\r' || (c == 0xE2 && s[j + 1] == 0x80 && matches!(s[j + 2], 0xA8 | 0xA9)))
}
