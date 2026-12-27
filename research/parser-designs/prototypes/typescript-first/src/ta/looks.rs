//! Second looks at the tokens the grammar marked `!`: what a finite memory per bracket cannot decide. After
//! ../../vpa/src/pda/looks.rs, without its search for errors.
use super::auto::Stop;
use super::classes::unclosed;
use super::r#gen::{ASI, CHECK, LOOSE};
use super::read::Ast;
use crate::kinds as k;
use crate::roles::*;
use crate::simd::unlikely;

struct Look<'a> {
    a: &'a Ast<'a>,
    key: *mut u8,
    role: *mut u8,
}

/// `list` holds the marked tokens in order, each with its reasons in the top four bits.
#[inline(never)]
pub(super) fn looks(a: &Ast, key: *mut u8, role: *mut u8, list: &[u32]) -> Result<(), Stop> {
    let p = Look { a, key, role };
    let mut dos = false;
    let mut loose = false;
    for &e in list {
        let i = (e & 0xFFF_FFFF) as usize;
        let why = (e >> 28) as u8;
        loose |= why & LOOSE != 0;
        if why & ASI != 0 && !p.named(i)? || why & CHECK == 0 {
            continue;
        }
        dos |= a.role(i) == DO;
        p.look(i)?;
    }
    if unlikely(dos) {
        for &e in list.iter().rev().filter(|&&e| (e >> 28) as u8 & CHECK != 0) {
            let i = (e & 0xFFF_FFFF) as usize;
            if a.role(i) == DO {
                p.do_while(i)?;
            }
        }
    }
    if unlikely(loose) {
        for &e in list.iter().filter(|&&e| (e >> 28) as u8 & LOOSE != 0) {
            // Nothing stands behind `while (..)`: it has to be the end of a `do`.
            let i = (e & 0xFFF_FFFF) as usize;
            let head = a.open(i - 1);
            if head == 0 || a.role(head - 1) != DO_WHILE {
                return Err(Stop(i, "while without a body"));
            }
        }
    }
    Ok(())
}

impl Look<'_> {
    fn set(&self, i: usize, role: u8) {
        // SAFETY: a token of the file.
        unsafe { *self.role.add(i) = self.a.m.raw[role as usize] }
    }
    fn kind(&self, i: usize) -> u8 {
        self.a.t.kinds[i]
    }

    /// Token `i` was read as the start of something new without a line break in front of it, or behind a member's name.
    /// Either that name is `get` or `set` and token `i` is the accessor's name, or this is an error. Says whether there
    /// may be more to look at.
    fn named(&self, i: usize) -> Result<bool, Stop> {
        let a = self.a;
        if i == 0 {
            return Err(Stop(i, "a file cannot start like this"));
        }
        if a.role(i - 1) == KEY {
            if self.accessor(i) {
                return Ok(false);
            }
            if a.role(i) == TNEW && matches!(a.t.text(i - 1), "get" | "set") {
                return Err(Stop(i, "an accessor named new"));
            }
        }
        if a.newline(i) { Ok(true) } else { Err(Stop(i, "no line break")) }
    }

    /// Makes `get` or `set` in front of token `i`, which the grammar read as the name of a member, an accessor.
    fn accessor(&self, i: usize) -> bool {
        let (a, t) = (self.a, self.a.t);
        let r = match t.text(i - 1) {
            _ if t.kinds[i - 1] != k::Ident => return false,
            "get" => GET,
            "set" => SET,
            _ => return false,
        };
        let open = match a.role(i) {
            KEY => i + 1,
            COMPUTED => a.closer(i) + 1,
            _ => return false,
        };
        if t.kinds[open] != k::LParen {
            return false;
        }
        self.set(i - 1, r);
        // SAFETY: a token of the file. No statement ends here after all.
        unsafe { *self.key.add(i) |= 15 };
        true
    }

    fn look(&self, i: usize) -> Result<(), Stop> {
        let a = self.a;
        match a.role(i) {
            DO => {}
            ASSIGN => self.target(a.open(i - 1), i),
            FOR_IN | FOR_OF => {
                let Some(o) = a.enclosing(i) else { return Err(Stop(i, "for without a head")) };
                self.target(o + 1, i);
            }
            CALL if a.role(i - 1) == REF => {
                if a.newline(i) {
                    return Err(Stop(i, "( behind import a = b"));
                }
            }
            CALL => self.set(i - 1, IMPORT_CALL),
            DOT => {
                if a.t.text(i + 1) != if self.kind(i - 1) == k::KwNew { "target" } else { "meta" } {
                    return Err(Stop(i, "import.defer and the like"));
                }
                self.set(i - 1, META);
            }
            // On a new line behind a value, `<` compares or opens a type list; behind a type something new starts.
            TASSERT | JSX_ELEM | TPARAMS => {
                let member = a.role(i) == TPARAMS && a.enclosing(i).is_some_and(|o| matches!(a.role(o), IFACE_BODY | TOBJECT));
                if !member {
                    return Err(Stop(i, "< on a new line"));
                }
            }
            // `infer A extends B`: what follows would have to end earlier than behind another constraint.
            TCONSTRAINT => {
                let e = a.find(i + 1, a.frame(i + 1), 4);
                // Over `keyof` and the like
                let mut p = i - 3;
                while a.role(p) == TOP && p > 0 {
                    p -= 1;
                }
                // `a satisfies infer b extends c ? d : e`: no constraint
                let end = match a.role(e) {
                    TEXTENDS => true,
                    COND_Q => a.enclosing(i).is_none_or(|o| a.role(o) != TEXTENDS),
                    _ => false,
                };
                if matches!(a.role(p), TUNION | TINTER) || end {
                    return Err(Stop(i, "infer with a constraint among other types"));
                }
            }
            BIN => {
                if self.operator_before(i) {
                    return Err(Stop(i, "an operator behind as"));
                }
            }
            COMPUTED if self.kind(i - 1) == k::Gt => {
                // `a<b>[c]` compares, on two lines it is an index. The grammar has no raw role left to say so.
                if !a.newline(i) {
                    return Err(Stop(i, "[ behind a type list"));
                }
                self.set(i, INDEX);
            }
            KEY | COMPUTED => {
                if !self.accessor(i) {
                    return Err(Stop(i, "two names"));
                }
            }
            MAPKEY => {
                let Some(o) = a.enclosing(i).filter(|&o| a.role(o) == TOBJECT) else { return Err(Stop(i, "mapped type")) };
                // Only modifiers may stand in front of it.
                let mut p = i;
                while a.role(p - 1) == MOD {
                    p -= 1;
                }
                if p != o + 1 {
                    return Err(Stop(i, "a mapped type behind a member"));
                }
                self.set(o, TMAPPED);
            }
            ASYNC => {
                if a.newline(i + 1) {
                    return Err(Stop(i, "line break behind async"));
                }
            }
            UNARY => {
                // `-1[]`, `[-1?]`: what follows belongs to the number and its sign.
                if self.kind(i + 2) == k::LBracket || a.role(i + 2) == OPT {
                    return Err(Stop(i, "a negative number and more"));
                }
            }
            TARRAY => {
                if a.newline(i) {
                    return Err(Stop(i, "line break in front of []"));
                }
            }
            NONNULL => {
                if a.newline(i) {
                    return Err(Stop(i, "line break in front of !"));
                }
            }
            _ => return Err(Stop(i, "no rule for this mark")),
        }
        Ok(())
    }

    /// `a + b as c * d` is an error for oxc_parser, or on two lines the end of a statement: `as` has to be erasable. Whether an
    /// operator stands in front of `b` in `b as c` in front of token `i`.
    #[cold]
    fn operator_before(&self, i: usize) -> bool {
        let a = self.a;
        let d = a.frame(i);
        for j in (0..i).rev() {
            let f = a.frame(j);
            if f > d {
                continue;
            }
            if f < d {
                break;
            }
            if a.role(j) == BIN {
                return true;
            }
            // SAFETY: a token of the file.
            let bound = a.m.bound[unsafe { *self.role.add(j) } as usize];
            if a.level(j) <= 3 || !a.is_opener(j) && bound <= 2 {
                break;
            }
        }
        false
    }

    /// Tokens `start..end` are assigned to: a literal among them is a pattern.
    fn target(&self, start: usize, end: usize) {
        let a = self.a;
        if matches!(a.role(start), ARRAY | OBJECT | ARRAY_TGT | OBJECT_TGT) && a.closer(start) == end - 1 {
            self.pattern(start);
        }
    }
    fn pattern(&self, open: usize) {
        let a = self.a;
        let array = matches!(a.role(open), ARRAY | ARRAY_TGT);
        self.set(open, if array { ARRAY_TGT } else { OBJECT_TGT });
        let close = a.closer(open);
        let d = a.frame(open + 1);
        let mut p = open + 1;
        while p < close {
            if a.role(p) == SEP {
                p += 1;
                continue;
            }
            let e = a.find(p, d, 2);
            let mut s = p;
            match a.role(p) {
                SPREAD | REST => {
                    self.set(p, REST);
                    s += 1;
                }
                KEY => s += 2,
                COMPUTED => s = a.closer(p) + 2,
                _ => {}
            }
            let mut q = s;
            // `{ a = b = c } = d`: the grammar knows the first one.
            while q < e && !matches!(a.role(q), ASSIGN | DEFAULT) {
                q = if a.is_opener(q) { a.closer(q) + !unclosed(a.class(q)) as usize } else { q + 1 };
            }
            if q < e {
                self.set(q, DEFAULT);
            }
            self.target(s, q.min(e));
            p = e;
        }
    }

    /// The `while` of a `do` without braces.
    fn do_while(&self, i: usize) -> Result<(), Stop> {
        let a = self.a;
        if a.role(i + 1) == BLOCK {
            return Ok(());
        }
        let w = self.stmt_end(i + 1);
        if a.role(w) != WHILE {
            return Err(Stop(w, "do without while"));
        }
        self.set(w, DO_WHILE);
        let e = a.closer(w + 1) + 1;
        match a.role(e) {
            EMPTY => self.set(e, SEMI),
            // Read as the body of the `while`
            CLASS_EXPR | FN_EXPR | ASYNC | DECORATOR => return Err(Stop(e, "a declaration behind do while")),
            _ => {}
        }
        Ok(())
    }

    /// One past the statement at `i`.
    fn stmt_end(&self, mut i: usize) -> usize {
        let a = self.a;
        loop {
            match a.role(i) {
                BLOCK => return a.closer(i) + 1,
                EMPTY => return i + 1,
                WITH | WHILE | FOR => {
                    let head = if a.role(i + 1) == FOR_AWAIT { i + 2 } else { i + 1 };
                    i = a.closer(head) + 1;
                }
                IF => {
                    i = self.stmt_end(a.closer(i + 1) + 1);
                    if a.role(i) != ELSE {
                        return i;
                    }
                    i += 1;
                }
                DO => {
                    let w = self.stmt_end(i + 1);
                    let e = a.closer(w + 1) + 1;
                    return e + (self.kind(e) == k::Semi) as usize;
                }
                TRY => {
                    i = self.stmt_end(i + 1);
                    if a.role(i) == CATCH {
                        i += 1;
                        i = self.stmt_end(if a.role(i) == CATCH_HEAD { a.closer(i) + 1 } else { i });
                    }
                    return if a.role(i) == FINALLY { self.stmt_end(i + 1) } else { i };
                }
                SWITCH => return a.closer(a.closer(i + 1) + 1) + 1,
                LABEL => i += 2,
                _ => {
                    let q = a.find(i + 1, a.frame(i), 1);
                    return q + (self.kind(q) == k::Semi) as usize;
                }
            }
        }
    }
}
