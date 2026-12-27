//! What follows the automaton, for tokens the grammar marked: line breaks, patterns, and the few rules that are looser
//! in the grammar than in the language. The scalar reference and the vector passes share all of this.
use super::classes as c;
use super::classes::COLS;
use super::generator::{ASI, CHECK, LEVEL, SPECIAL};
use super::slow::{ends_name, newline};
use super::{L, Stop, machine};
use crate::kinds as k;
use crate::lean::{Nodes, Tree};
use crate::roles::*;
use crate::tape::{Out, Tape};

/// Highest level that ends the right side of a class of operator.
pub static BOUND: [u8; COLS] = {
    let mut t = [c::COMMA; COLS];
    let on = [
        (c::OROR, c::NULLISH), (c::NULLISH, c::NULLISH), (c::ANDAND, c::ANDAND), (c::BOR, c::BOR), (c::XOR, c::XOR), (c::BAND, c::BAND),
        (c::EQL, c::EQL), (c::REL, c::IN), (c::INSTOF, c::IN), (c::IN, c::IN), (c::SHIFT, c::SHIFT), (c::ADD, c::ADD), (c::STAR, c::MUL),
        (c::MUL, c::MUL), (c::POW, c::MUL), (c::UNOP, c::POW), (c::KWOP, c::POW),
    ];
    let mut i = 0;
    while i < on.len() {
        t[on[i].0 as usize] = on[i].1;
        i += 1;
    }
    t
};

pub struct P<'a> {
    pub t: &'a Tape<'a>,
    pub out: &'a mut Out,
    pub l: L,
    /// By depth: the last switch body.
    switches: [u32; 260],
}

/// Everything behind the automaton, in its plainest form.
pub fn finish(t: &Tape, out: &mut Out, l: L) -> Result<(), Stop> {
    let a = machine();
    let n = t.n;
    let mut p = P::new(t, out, l);
    let mut list: Vec<(usize, u8)> = Vec::new();
    for i in 0..=n {
        let raw = p.out.role[i];
        if raw == ERROR {
            return Err(Stop(i, "no such step"));
        }
        if raw >= SPECIAL {
            let (r, why) = a.special[(raw - SPECIAL) as usize];
            list.push((i, why));
            p.out.role[i] = r;
        }
        if p.out.role[i] == UNARY {
            // A sign binds tighter than the sum its class stands for.
            // SAFETY: `i <= n`.
            unsafe { *l.c.add(i) = c::UNOP }
        }
    }
    for &(i, why) in &list {
        if why & LEVEL != 0 {
            p.level(i, why)?;
        }
    }
    p.operators()?;
    p.marks(&list)
}

impl<'a> P<'a> {
    pub fn new(t: &'a Tape<'a>, out: &'a mut Out, l: L) -> Self {
        P { t, out, l, switches: [0; 260] }
    }

    fn c(&self, i: usize) -> u8 {
        // SAFETY: only called for tokens and their neighbours.
        unsafe { *self.l.c.add(i) }
    }
    /// Depth of the frame token `i` stands in.
    fn frame(&self, i: usize) -> u8 {
        // SAFETY: as above, the lane starts at -64.
        unsafe { *self.l.d.add(i).sub(1) }
    }
    fn set_level(&self, i: usize, c: u8) {
        // SAFETY: as above.
        unsafe { *self.l.c.add(i) = c }
    }
    fn role(&self, i: usize) -> u8 {
        self.out.role[i]
    }
    fn link(&self, i: usize) -> usize {
        self.out.link[i] as usize
    }
    fn tree(&self) -> Tree<'_> {
        Tree { t: self.t, role: &self.out.role, link: &self.out.link, depth: self.l.d, level: self.l.c }
    }
    fn is_opener(&self, i: usize) -> bool {
        self.frame(i + 1) > self.frame(i)
    }
    /// The opener of the frame token `i` stands in.
    fn enclosing(&self, i: usize) -> Option<usize> {
        let d = self.frame(i);
        if d == 0 {
            return None;
        }
        let mut j = i;
        loop {
            j -= 1;
            if self.frame(j) < d {
                return Some(j);
            }
        }
    }
    /// The token in front of `i`, a whole pair counting as its opener.
    fn left(&self, i: usize) -> usize {
        if i > 0 && self.frame(i - 1) > self.frame(i) {
            // The `:` of a conditional links to the end of its right side.
            if self.c(i - 1) == c::COLC { self.enclosing(i - 1).unwrap() } else { self.link(i - 1) }
        } else {
            i.wrapping_sub(1)
        }
    }
    /// First token from `i + 1` on in `i`'s frame that ends a right side.
    fn end(&self, i: usize, bound: u8) -> usize {
        // `:` closes the middle of its conditional, its right side stands outside.
        let frame = if self.c(i) == c::COLC { self.frame(i + 1) } else { self.frame(i) };
        self.tree().find(i + 1, frame, bound)
    }

    /// In front of the right sides: tokens that end what stands before them although their class does not, and the
    /// other way round.
    #[inline(never)]
    pub fn level(&mut self, i: usize, why: u8) -> Result<(), Stop> {
        let role = self.role(i);
        if why & ASI != 0 {
            // `get x() {` in a class came as two members.
            if self.accessor(i, role, KEY) {
                return Ok(());
            }
            if !newline(self.t, i) {
                return Err(Stop(i, "no line break"));
            }
            self.set_level(i, c::EOF);
        }
        match role {
            FOR_IN | FOR_OF => self.set_level(i, c::EOF),
            // `-function*() {}`: no operator, so it must not end one's right side.
            FN_STAR => self.set_level(i, c::UNOP),
            _ => {}
        }
        Ok(())
    }

    /// Plain right sides, one token at a time.
    fn operators(&mut self) -> Result<(), Stop> {
        for i in 0..self.l.n {
            let bound = match self.role(i) {
                BIN | UNARY => BOUND[self.c(i) as usize],
                ASSIGN | INIT | DEFAULT | FIELD | ARROW | COND_C => c::COMMA,
                _ => continue,
            };
            let e = self.end(i, bound);
            self.out.link[i] = e as u32;
            if bound > c::COMMA && matches!(self.c(e), c::EQ | c::ASOP | c::ARROW) {
                return Err(Stop(e, "assignment or arrow behind an operator"));
            }
        }
        Ok(())
    }

    /// Everything else, with all links in place.
    pub fn marks(&mut self, list: &[(usize, u8)]) -> Result<(), Stop> {
        for &(i, _) in list.iter().rev() {
            if self.role(i) == DO && self.role(i + 1) != BLOCK {
                self.do_while(i)?;
            }
        }
        for &(i, why) in list {
            self.mark(i, why)?;
        }
        Ok(())
    }

    #[inline(always)]
    pub fn mark(&mut self, i: usize, why: u8) -> Result<(), Stop> {
        let role = self.role(i);
        let refuse = |why| Err(Stop(i, why));
        match role {
            CASE | DEFAULT_CASE => {
                // An open switch body one level up is the frame's opener: there is only one at a time.
                let f = self.frame(i) as usize;
                let o = self.switches[f.max(1) - 1] as usize;
                if f == 0 || o == 0 || self.link(o) < i {
                    return refuse("clause outside a switch");
                }
                if role == CASE {
                    let colon = self.link(i);
                    self.out.role[colon] = CASE_COLON;
                }
            }
            SWITCH_BODY => self.switches[self.frame(i) as usize] = i as u32,
            ELSE => return self.dangling(i),
            COMPUTED => {
                if why & CHECK != 0 && self.role(i - 1) == SHORT && !self.accessor(i, role, SHORT) {
                    return refuse("two names");
                }
                return self.no_comma(i);
            }
            WHILE => {
                if matches!(self.c(self.link(i + 1) + 1), c::RC | c::EOF | c::CASE | c::DEFAULT) {
                    return refuse("while without a statement");
                }
            }
            KEY => {
                if why & CHECK != 0 && self.role(i - 1) == SHORT && !self.accessor(i, role, SHORT) {
                    return refuse("two names");
                }
            }
            IMPORT => return self.patch(i, i),
            STAR | EXPORT_SPECS => return self.patch(i - 1, i),
            CLASS_DECL | CLASS_EXPR => self.class(i),
            FOR_IN | FOR_OF => {
                let o = self.enclosing(i).unwrap();
                self.out.link[i] = self.link(o) as u32;
                if self.role(o + 1) != VAR {
                    self.target(o + 1, i)?;
                }
                if role == FOR_OF {
                    return self.no_comma(i);
                }
            }
            // Behind a parenthesis or a literal that has to be a pattern.
            ASSIGN => return self.target(self.link(i - 1), i),
            BIN => {
                let e = self.end(i, c::MUL);
                self.out.link[i] = e as u32;
                if matches!(self.c(e), c::EQ | c::ASOP | c::ARROW) {
                    return refuse("assignment or arrow behind an operator");
                }
                // `-a ** b`
                let mut j = i;
                loop {
                    j = self.left(j);
                    if j == usize::MAX || self.frame(j) < self.frame(i) || self.c(j) <= c::POW {
                        break;
                    }
                    if matches!(self.role(j), UNARY | AWAIT) {
                        return refuse("sign in front of a power");
                    }
                }
            }
            UNARY => {
                self.operand(i)?;
            }
            PREFIX => {
                let e = self.operand(i)?;
                return self.simple_target(i + 1, e);
            }
            POSTFIX => {
                if !matches!(self.role(i - 1), REF | NAME | CLOSE) {
                    return refuse("operand of ++");
                }
            }
            DEFAULT => {
                if self.role(self.enclosing(i).unwrap()) != OBJECT_TGT {
                    return refuse("default outside a pattern");
                }
            }
            DOT => self.out.role[i - 1] = META,
            EXPORT_DEFAULT => {
                if !matches!(self.role(i + 1), FN_DECL | CLASS_DECL | ASYNC) {
                    return self.no_comma(i);
                }
            }
            AWAIT => {
                self.operand(i)?;
                if !self.inside(i, true) {
                    return refuse("await as a name");
                }
            }
            YIELD => {
                self.out.link[i] = self.end(i, c::COMMA) as u32;
                if !self.inside(i, false) || i > 0 && matches!(self.role(i - 1), BIN | UNARY | AWAIT | PREFIX | EXTENDS) {
                    return refuse("yield as a name");
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The right side of a prefix operator that is not in the bitmap.
    fn operand(&mut self, i: usize) -> Result<usize, Stop> {
        let e = self.end(i, c::POW);
        self.out.link[i] = e as u32;
        if matches!(self.c(e), c::EQ | c::ASOP | c::ARROW) { Err(Stop(e, "assignment or arrow behind an operator")) } else { Ok(e) }
    }

    /// What stands behind token `i`, or in the frame it opens, is one expression.
    fn no_comma(&self, i: usize) -> Result<(), Stop> {
        let e = self.tree().find(i + 1, self.frame(i + 1), c::COMMA);
        if self.c(e) == c::COMMA { Err(Stop(e, "comma")) } else { Ok(()) }
    }

    /// The end of a class, and of what it extends.
    fn class(&mut self, i: usize) {
        let mut j = i + 1;
        j += (self.role(j) == BIND) as usize;
        let extends = self.role(j) == EXTENDS;
        let e = j;
        while self.role(j) != CLASS_BODY {
            j = if self.is_opener(j) { self.link(j) + 1 } else { j + 1 };
        }
        if extends {
            self.out.link[e] = j as u32;
        }
        self.out.link[i] = self.link(j) as u32 + 1;
    }

    /// `else` needs an `if` that is still open at the end of the statement in front of it.
    fn dangling(&self, i: usize) -> Result<(), Stop> {
        let refuse = Err(Stop(i, "else without if"));
        if i < 4 {
            return refuse;
        }
        // `if (…) {…} else`
        if self.role(i - 1) == CLOSE {
            let o = self.link(i - 1);
            if self.role(o) == BLOCK && o > 2 && self.role(o - 1) == CLOSE {
                let h = self.link(o - 1);
                if self.role(h) == HEAD && h > 0 && self.role(h - 1) == IF {
                    return Ok(());
                }
            }
        }
        // Otherwise by definition: an `if` to the left whose first branch ends here.
        let f = self.frame(i);
        let mut j = i;
        for _ in 0..4096 {
            j = self.left(j);
            if j == usize::MAX || self.frame(j) < f {
                break;
            }
            if self.role(j) == IF && self.tree().stmt_end(self.link(j + 1) + 1) == i {
                return Ok(());
            }
        }
        refuse
    }

    /// `get` or `set` in front of token `i`, which the grammar read as a name with role `was`.
    fn accessor(&mut self, i: usize, role: u8, was: u8) -> bool {
        if i < 2 || !matches!(role, KEY | COMPUTED) || self.role(i - 1) != was || self.t.kinds[i - 1] != k::Ident || ends_name(self.t.kinds[i]) {
            return false;
        }
        // `get get x() {`: the second is the name.
        if matches!(self.role(i - 2), GET | SET) {
            return false;
        }
        let r = match self.t.text(i - 1) {
            "get" => GET,
            "set" => SET,
            _ => return false,
        };
        self.out.role[i - 1] = r;
        true
    }

    /// Tokens `start..end` are assigned to.
    fn target(&mut self, start: usize, end: usize) -> Result<(), Stop> {
        if matches!(self.role(start), ARRAY | OBJECT | ARRAY_TGT | OBJECT_TGT) && self.link(start) == end - 1 {
            return self.patch(start, start);
        }
        self.simple_target(start, end)
    }

    fn simple_target(&self, start: usize, end: usize) -> Result<(), Stop> {
        let refuse = Err(Stop(start, "not a target"));
        // One operand: nothing in this frame may be an operator.
        let mut j = start;
        while j < end {
            let r = self.role(j);
            if matches!(r, BIN | UNARY | PREFIX | AWAIT | YIELD | NEW | POSTFIX | ASSIGN | ARROW | COND_Q | COND_C | SEQ | IMPORT_CALL) {
                return refuse;
            }
            j = if self.is_opener(j) { self.link(j) + 1 } else { j + 1 };
        }
        let last = self.role(end - 1);
        if end == start + 1 {
            return if last == REF { Ok(()) } else { refuse };
        }
        if last == NAME {
            return if self.role(end - 2) == DOT && self.role(start) != META { Ok(()) } else { refuse };
        }
        if last == CLOSE {
            let o = self.link(end - 1);
            if self.role(o) == INDEX && self.role(o - 1) != QDOT {
                return Ok(());
            }
            if o == start && self.role(o) == GROUP {
                return self.simple_target(start + 1, end - 1);
            }
        }
        refuse
    }

    /// Has recursive descent read the node at `start` again, now that its meaning is known.
    #[inline(never)]
    fn patch(&mut self, start: usize, at: usize) -> Result<(), Stop> {
        let end = if self.is_opener(start) { self.link(start) } else { self.tree().find(start + 1, self.frame(start), c::TM) };
        if self.t.kinds[start..end].iter().any(|&x| x == k::KwAwait || x == k::KwYield) && self.is_opener(start) {
            return Err(Stop(at, "await or yield in a pattern"));
        }
        crate::rdl::patch(self.t, self.out, start).map_err(|e| Stop(e, "pattern or module declaration"))
    }

    /// The `while` of a `do` without braces.
    #[inline(never)]
    pub fn do_while(&mut self, i: usize) -> Result<(), Stop> {
        let w = self.tree().stmt_end(i + 1);
        if self.role(w) != WHILE {
            return Err(Stop(w, "do without while"));
        }
        self.out.role[w] = DO_WHILE;
        let e = self.link(w + 1) + 1;
        if self.role(e) == EMPTY {
            self.out.role[e] = SEMI;
        }
        Ok(())
    }

    /// Whether `await` (or else `yield`) is an operator at token `i`.
    #[inline(never)]
    fn inside(&self, i: usize, wait: bool) -> bool {
        let mark = |mut j: usize| {
            // `async function* name(`, `static async *[key](`, `async x =>`, `async (`: `j` is right of the marks.
            while j > 0 {
                j -= 1;
                match self.role(j) {
                    ASYNC if wait => return true,
                    FN_STAR | METHOD_STAR if !wait => return true,
                    FN_STAR | METHOD_STAR | FN_DECL | FN_EXPR => {}
                    _ => return false,
                }
            }
            false
        };
        let mut i = i;
        loop {
            // Arrow functions without braces around `i` in this frame, innermost first.
            let first = self.enclosing(i).map_or(0, |o| o + 1);
            let mut j = i;
            let mut separated = false;
            while j > first {
                let e = j;
                j = self.left(j);
                if self.frame(e - 1) > self.frame(e) {
                    continue;
                }
                let r = self.role(j);
                if r == ARROW && !separated {
                    let head = if self.role(j - 1) == CLOSE { self.link(j - 1) } else { j - 1 };
                    if mark(head) {
                        return true;
                    }
                    j = head;
                } else if matches!(self.c(j), c::COMMA | c::SEMI | c::EOF) || matches!(r, FIELD | CASE_COLON | LABEL_COLON) {
                    separated = true;
                }
                if r == FIELD && self.enclosing(i).is_some_and(|o| self.role(o) == CLASS_BODY) && !self.separated_after(j, i) {
                    return false;
                }
            }
            let Some(o) = self.enclosing(i) else { return wait && self.t.module };
            match self.role(o) {
                FNBODY => {
                    if self.role(o - 1) == ARROW {
                        if !wait {
                            return false;
                        }
                        let a = o - 1;
                        let head = if self.role(a - 1) == CLOSE { self.link(a - 1) } else { a - 1 };
                        if mark(head) {
                            return true;
                        }
                        i = head;
                        continue;
                    }
                    return self.named(self.link(o - 1), &mark);
                }
                PARAMS => return self.named(o, &mark),
                ARROW_PARAMS => {
                    if mark(o) {
                        return true;
                    }
                }
                STATIC_BLOCK => return false,
                CLASS_BODY => {
                    // Only computed keys see the function around the class.
                    if self.role(i) != COMPUTED {
                        return false;
                    }
                }
                _ => {}
            }
            i = o;
        }
    }
    /// The marks in front of a parameter list at `open`, past the name.
    fn named(&self, open: usize, mark: &dyn Fn(usize) -> bool) -> bool {
        let mut j = open;
        match self.role(j - 1) {
            CLOSE => j = self.link(j - 1),
            FN_DECL | FN_EXPR | FN_STAR => {}
            _ => j -= 1,
        }
        mark(j)
    }
    /// Whether a member ends between tokens `j` and `i` of a class body.
    fn separated_after(&self, j: usize, i: usize) -> bool {
        self.tree().find(j + 1, self.frame(j), c::COMMA) <= i
    }
}
