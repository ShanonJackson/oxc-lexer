//! What follows the automaton: tokens the grammar marked, right sides of operators, and the checks that need them.
use super::classes as c;
use super::classes::COLS;
use super::generator::{ASI, CHECK, SPECIAL};
use super::slow::{ends_name, newline};
use super::{L, Stop, machine};
use crate::kinds as k;
use crate::lean::Tree;
use crate::roles::*;
use crate::tape::{Out, Tape};

/// Highest level that ends the right side of a class of operator.
pub static BOUND: [u8; COLS] = {
    let mut t = [c::COMMA; COLS];
    let on = [
        (c::OROR, c::NULLISH), (c::NULLISH, c::NULLISH), (c::ANDAND, c::ANDAND), (c::BOR, c::BOR), (c::XOR, c::XOR), (c::BAND, c::BAND), (c::EQL, c::EQL), (c::REL, c::IN), (c::INSTOF, c::IN), (c::IN, c::IN),
        (c::SHIFT, c::SHIFT), (c::ADD, c::ADD), (c::STAR, c::MUL), (c::MUL, c::MUL), (c::POW, c::MUL), (c::UNOP, c::POW), (c::KWOP, c::POW),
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
    /// Where the right sides come from a bitmap: that bitmap.
    pub ops: *mut u64,
    /// By depth: the last switch body.
    pub switches: [u32; 260],
}

/// Everything behind the automaton, in its plainest form.
pub fn finish(t: &Tape, out: &mut Out, l: L) -> Result<(), Stop> {
    let a = machine();
    let n = t.n;
    let mut p = P { t, out, l, ops: std::ptr::null_mut(), switches: [0; 260] };
    let mut list: Vec<(usize, u8, u8)> = Vec::new();
    for i in 0..=n {
        // SAFETY: the raw lane reaches behind the end.
        let raw = unsafe { *l.r.add(i) };
        if raw == ERROR {
            return Err(Stop(i, "no such step"));
        }
        let mut role = raw;
        if raw >= SPECIAL {
            let (r, why) = a.special[(raw - SPECIAL) as usize];
            list.push((i, r, why));
            role = r;
        }
        p.out.role[i] = role;
        if role == UNARY {
            // A sign binds tighter than the sum its class stands for.
            // SAFETY: `i <= n`.
            unsafe { *l.c.add(i) = c::UNOP }
        }
    }
    for &(i, role, why) in &list {
        p.early(i, role, why)?;
    }
    for &(i, role, _) in list.iter().rev() {
        if role == DO {
            p.do_while(i)?;
        }
    }
    p.operators()?;
    for &(i, role, why) in &list {
        if why & CHECK != 0 {
            p.late(i, role)?;
        }
    }
    p.elses()
}

/// The same for the vector passes: only the marked tokens, `early` before right sides are known and `late` after.
pub fn early(t: &Tape, out: &mut Out, l: L, m: &mut super::fast::Masks) -> Result<usize, Stop> {
    let a = machine();
    let list = m.list.as_mut_ptr();
    // SAFETY: the lists have room for every token; marks lie at `0..=n`.
    unsafe {
        let count = crate::simd::flatten_sparse(&m.mark[..l.n / 64 + 1], list);
        let mut p = P { t, out, l, ops: m.op.as_mut_ptr(), switches: [0; 260] };
        let mut dos = false;
        for e in 0..count {
            let i = *list.add(e) as usize;
            let raw = *l.role.add(i);
            if raw == ERROR {
                return Err(Stop(i, "no such step"));
            }
            let (role, why) = a.special[(raw - SPECIAL) as usize];
            *l.role.add(i) = role;
            m.why[e] = why;
            dos |= role == DO;
            p.early(i, role, why)?;
        }
        if dos {
            for e in (0..count).rev() {
                let i = *list.add(e) as usize;
                if p.role(i) == DO {
                    p.do_while(i)?;
                }
            }
        }
        Ok(count)
    }
}
pub fn late(t: &Tape, out: &mut Out, l: L, m: &mut super::fast::Masks, marks: &[u32]) -> Result<(), Stop> {
    let mut p = P { t, out, l, ops: std::ptr::null_mut(), switches: [0; 260] };
    for (e, &i) in marks.iter().enumerate() {
        let i = i as usize;
        let role = p.role(i);
        if m.why[e] & CHECK != 0 {
            p.late(i, role)?;
        }
    }
    p.elses()
}

impl P<'_> {
    fn c(&self, i: usize) -> u8 {
        // SAFETY: only called for tokens and their neighbours.
        unsafe { *self.l.c.add(i) }
    }
    /// Depth of the frame token `i` stands in.
    fn frame(&self, i: usize) -> u8 {
        // SAFETY: as above, the lane starts at -64.
        unsafe { *self.l.d.add(i).sub(1) }
    }
    fn boundary(&self, i: usize) {
        // SAFETY: as above; the bitmap has a bit for every token.
        unsafe {
            *self.l.c.add(i) = c::EOF;
            if !self.ops.is_null() {
                *self.ops.add(i / 64) &= !(1 << (i % 64));
            }
        }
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
    /// First token from `i + 1` on in `i`'s frame that ends an assignment expression.
    fn end(&self, i: usize, bound: u8) -> usize {
        // `:` closes the middle of its conditional, its right side stands outside.
        let frame = if self.c(i) == c::COLC { self.frame(i + 1) } else { self.frame(i) };
        self.tree().find(i + 1, frame, bound)
    }

    /// Before the operators: line breaks, patterns, and roles that need a second look.
    fn early(&mut self, i: usize, role: u8, why: u8) -> Result<(), Stop> {
        if why & ASI != 0 {
            // `get x() {` in a class came as two members.
            if self.accessor(i, role, KEY) {
                return Ok(());
            }
            if !newline(self.t, i) {
                return Err(Stop(i, "no line break"));
            }
            self.boundary(i);
        }
        if why & CHECK == 0 {
            return Ok(());
        }
        let refuse = |why| Err(Stop(i, why));
        match role {
            CASE | DEFAULT_CASE => {
                if !self.enclosing(i).is_some_and(|o| self.role(o) == SWITCH_BODY) {
                    return refuse("clause outside a switch");
                }
                if role == CASE {
                    let colon = self.link(i);
                    self.out.role[colon] = CASE_COLON;
                }
            }
            KEY | COMPUTED if self.role(i - 1) == SHORT => {
                if !self.accessor(i, role, SHORT) {
                    return refuse("two names");
                }
            }
            DOT => self.out.role[i - 1] = META,
            // `-function*() {}`: no operator, so it must not end one's right side.
            // SAFETY: a token of the file.
            FN_STAR => unsafe { *self.l.c.add(i) = c::UNOP },
            IMPORT => return self.patch(i, i),
            STAR | EXPORT_SPECS => return self.patch(i - 1, i),
            CLASS_DECL | CLASS_EXPR => {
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
            FOR_IN | FOR_OF => {
                self.boundary(i);
                let o = self.enclosing(i).unwrap();
                self.out.link[i] = self.link(o) as u32;
                if self.role(o + 1) != VAR {
                    self.target(o + 1, i)?;
                }
            }
            ASSIGN => {
                // Behind a parenthesis or a literal that has to be a pattern.
                self.target(self.link(i - 1), i)?;
            }
            _ => {}
        }
        Ok(())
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
    fn patch(&mut self, start: usize, at: usize) -> Result<(), Stop> {
        let end = if self.is_opener(start) { self.link(start) } else { self.tree().find(start + 1, self.frame(start), c::TM) };
        if self.t.kinds[start..end].iter().any(|&x| x == k::KwAwait || x == k::KwYield) && self.is_opener(start) {
            return Err(Stop(at, "await or yield in a pattern"));
        }
        crate::rdl::patch(self.t, self.out, start).map_err(|e| Stop(e, "pattern or module declaration"))
    }

    /// The `while` of a `do` without braces.
    fn do_while(&mut self, i: usize) -> Result<(), Stop> {
        if self.role(i + 1) == BLOCK {
            return Ok(());
        }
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

    fn operators(&mut self) -> Result<(), Stop> {
        for i in 0..self.l.n {
            let bound = match self.role(i) {
                BIN => BOUND[self.c(i) as usize],
                UNARY | AWAIT | PREFIX => c::POW,
                ASSIGN | INIT | DEFAULT | FIELD | ARROW | COND_C | YIELD => c::COMMA,
                _ => continue,
            };
            let e = self.end(i, bound);
            self.out.link[i] = e as u32;
            if bound > c::COMMA && (matches!(self.c(e), c::EQ | c::ASOP | c::ARROW) || (self.c(e) == c::POW && matches!(self.role(i), UNARY | AWAIT))) {
                return Err(Stop(e, "assignment or arrow behind an operator"));
            }
        }
        Ok(())
    }

    /// With right sides known: operands of `++`, functions around `await`, defaults in object literals.
    fn late(&mut self, i: usize, role: u8) -> Result<(), Stop> {
        let refuse = |why| Err(Stop(i, why));
        match role {
            PREFIX => return self.simple_target(i + 1, self.link(i)),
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
            COMPUTED | FOR_OF | EXPORT_DEFAULT => {
                // A comma would have to be refused.
                let mut e = self.tree().find(i + 1, self.frame(i + 1), c::COMMA);
                if role == EXPORT_DEFAULT && matches!(self.role(i + 1), FN_DECL | CLASS_DECL | ASYNC) {
                    e = self.l.n;
                }
                if self.c(e) == c::COMMA {
                    return refuse("comma");
                }
            }
            AWAIT => {
                if !self.inside(i, true) {
                    return refuse("await as a name");
                }
            }
            YIELD => {
                if !self.inside(i, false) || matches!(self.role(i - 1), BIN | UNARY | AWAIT | PREFIX | EXTENDS) {
                    return refuse("yield as a name");
                }
            }
            WHILE => {
                if self.role(i) == WHILE && matches!(self.c(self.link(i + 1) + 1), c::RC | c::EOF | c::CASE | c::DEFAULT) {
                    return refuse("while without a statement");
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Whether `await` (or else `yield`) is an operator at token `i`.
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
                j -= 1;
                if self.frame(j + 1) < self.frame(j) {
                    // The `:` of a conditional links to the end of its right side by now.
                    j = if self.c(j) == c::COLC { self.enclosing(j).unwrap() } else { self.link(j) };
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
                if r == FIELD && self.enclosing(i).is_some_and(|o| self.role(o) == CLASS_BODY) && !separated_after(self, j, i) {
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
                    let r = self.role(i);
                    if r != COMPUTED {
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

    /// Every `else` belongs to an `if`.
    fn elses(&self) -> Result<(), Stop> {
        let tree = self.tree();
        let mut claimed = std::collections::HashSet::new();
        for i in 0..self.l.n {
            if self.role(i) == IF {
                claimed.insert(tree.stmt_end(self.link(i + 1) + 1));
            }
        }
        for i in 0..self.l.n {
            if self.role(i) == ELSE && !claimed.contains(&i) {
                return Err(Stop(i, "else without if"));
            }
        }
        Ok(())
    }
}

/// Whether a member ends between tokens `j` and `i` of a class body.
fn separated_after(p: &P, j: usize, i: usize) -> bool {
    p.tree().find(j + 1, p.frame(j), c::COMMA) <= i
}
