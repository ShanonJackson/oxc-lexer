//! Second looks at the tokens the grammar marked `!`: what a finite memory per bracket cannot decide.
//!
//! `[a, b] = c` turns out to be a pattern, `x?.y = 1` and `await` outside an async function are errors, an `else`
//! belongs to some `if`. Fewer than one token in a hundred gets here.
use crate::v4::auto::{Stop, accessor};
use crate::kinds as k;
use crate::lean::Nodes;
use crate::read::Ast;
use crate::roles::*;
use crate::simd::*;
use crate::tape::Out;
use crate::v4::classes as c;

struct Look<'a> {
    a: &'a Ast<'a>,
    classes: *const u8,
    role: *mut u8,
}

/// `list` holds the marked tokens in order.
pub fn looks(a: &Ast, classes: *const u8, out: &mut Out, list: &mut [u32]) -> Result<(), Stop> {
    let p = Look { a, classes, role: out.role.as_mut_ptr() };
    let (mut rest, mut do_seen) = (0, false);
    for e in 0..list.len() {
        let i = list[e] as usize;
        match p.a.role(i) {
            // Behind the others: patterns decide about defaults, `do` about `while`.
            DEFAULT | WHILE | ELSE | DO => {
                do_seen |= p.a.role(i) == DO;
                list[rest] = i as u32;
                rest += 1;
            }
            _ => p.first(i, out)?,
        }
    }
    if do_seen {
        for &i in list[..rest].iter().rev() {
            if p.a.role(i as usize) == DO {
                p.do_while(i as usize)?;
            }
        }
    }
    for &i in &list[..rest] {
        p.second(i as usize)?;
    }
    Ok(())
}

impl Look<'_> {
    fn set(&self, i: usize, role: u8) {
        // SAFETY: a token of the file.
        unsafe { *self.role.add(i) = role }
    }
    fn class(&self, i: usize) -> u8 {
        // SAFETY: as above, or one behind it.
        unsafe { *self.classes.add(i) }
    }

    fn first(&self, i: usize, out: &mut Out) -> Result<(), Stop> {
        let a = self.a;
        let refuse = |why| Err(Stop(i, why));
        let ok = |yes: bool, why| if yes { Ok(()) } else { Err(Stop(i, why)) };
        match a.role(i) {
            AWAIT => ok(self.inside(i, true), "await as a name"),
            YIELD => ok(a.t.kinds[i + 1] != k::KwOf && self.inside(i, false), "yield as a name"),
            PREFIX => self.simple_target(i + 1, a.end(i)),
            POSTFIX => self.simple_target(a.open(i - 1), i),
            ASSIGN => self.target(a.open(i - 1), i, out),
            FOR_IN | FOR_OF => {
                let Some(o) = a.enclosing(i) else { return refuse("for without a head") };
                if a.role(o + 1) == VAR { Ok(()) } else { self.target(o + 1, i, out) }
            }
            BIN if self.class(i) == c::POW => self.power(i),
            BIN => self.nullish(i),
            SOURCE | IMPORTED | SHORT | EXPORTED => ok(matches!(a.t.kinds[i], k::String | k::StringCooked), "a number as a name"),
            LABEL => ok(matches!(a.t.kinds[i], k::Ident | k::IdentEscaped), "keyword as a label"),
            PARAMS => {
                self.set(i - 1, KEY);
                Ok(())
            }
            AS => {
                match a.role(i - 1) {
                    SHORT_BIND => self.set(i - 1, IMPORTED),
                    SHORT => self.set(i - 1, REF),
                    _ => {}
                }
                ok(a.t.kinds[i] == k::KwAs, "as")
            }
            CALL => {
                self.set(i - 1, IMPORT_CALL);
                Ok(())
            }
            DOT => {
                self.set(i - 1, META);
                Ok(())
            }
            // SAFETY: a token of the file.
            KEY | COMPUTED => ok(unsafe { accessor(a.t, a.depth, self.role, i) } == Some(true), "two names"),
            _ => refuse("no rule for this mark"),
        }
    }

    fn second(&self, i: usize) -> Result<(), Stop> {
        let a = self.a;
        let yes = match a.role(i) {
            DEFAULT => a.enclosing(i).is_some_and(|o| a.role(o) == OBJECT_TGT),
            WHILE => {
                let next = a.closer(i + 1) + 1;
                next <= a.t.n && !matches!(self.class(next), c::EOF..=c::COLC | c::CASE | c::DEFAULT)
            }
            ELSE => {
                // The nearest `if` before it in this frame whose statement ends here.
                let d = a.frame(i);
                let mut j = i;
                loop {
                    let Some(p) = self.before(j, d, |v, _| eq(v, b(c::IF))) else { break false };
                    if a.role(p) == IF && a.stmt_end(a.closer(p + 1) + 1) == i {
                        break true;
                    }
                    j = p;
                }
            }
            _ => true,
        };
        if yes { Ok(()) } else { Err(Stop(i, "default, while or else")) }
    }

    /// The nearest token before `i` in the frame at depth `d` that `hit` finds among classes and keys.
    #[inline(always)]
    fn before(&self, i: usize, d: u8, hit: impl Fn(V, V) -> V) -> Option<usize> {
        // SAFETY: the lanes have room in front.
        unsafe {
            let mut end = i;
            loop {
                let front = ld(self.a.depth.add(end).sub(33));
                // Outside the frame the search ends as well.
                let out = eq(min(front, b(d.wrapping_sub(1))), front);
                let out = if d == 0 { zero() } else { out };
                let h = and(eq(front, b(d)), hit(ld(self.classes.add(end).sub(32)), ld(self.a.key.add(end).sub(32))));
                let m = mask(or(out, h));
                if m != 0 {
                    let j = end.checked_sub(m.leading_zeros() as usize + 1)?;
                    return if self.a.frame(j) == d { Some(j) } else { None };
                }
                end = end.checked_sub(32)?;
            }
        }
    }

    /// Whether `await` (or else `yield`) is an operator at token `i`.
    fn inside(&self, mut i: usize, wait: bool) -> bool {
        let a = self.a;
        let is_async = |head: usize| wait && head > 0 && a.role(head - 1) == ASYNC;
        // The parameters of the arrow at `j`.
        let head = |j: usize| if a.role(j - 1) == CLOSE { a.open(j - 1) } else { j - 1 };
        loop {
            // An arrow function without braces around `i` in this frame? Not if a statement begins with `i`.
            let near = if a.level(i) < 3 { None } else { self.before(i, a.frame(i), |v, key| or(eq(v, b(c::ARROW)), gt(b(3), and(key, b(15))))) };
            if let Some(j) = near.filter(|&j| self.class(j) == c::ARROW) {
                i = head(j);
                if is_async(i) {
                    return true;
                }
                continue;
            }
            let Some(o) = a.enclosing(i) else { return wait && a.t.module };
            match a.role(o) {
                FNBODY if a.role(o - 1) == ARROW => {
                    i = head(o - 1);
                    if !wait || is_async(i) {
                        return wait;
                    }
                    continue;
                }
                FNBODY => return self.marked(a.open(o - 1), wait),
                PARAMS => return self.marked(o, wait),
                STATIC_BLOCK => return false,
                // Only computed keys see the function around the class.
                CLASS_BODY if a.role(i) != COMPUTED => return false,
                _ => {}
            }
            i = o;
        }
    }
    /// The marks in front of a parameter list at `open`: `async function* name(`, `static async *[key](`.
    fn marked(&self, open: usize, wait: bool) -> bool {
        let a = self.a;
        let mut j = open;
        match a.role(j - 1) {
            CLOSE => j = a.open(j - 1),
            FN_DECL | FN_EXPR | FN_STAR => {}
            _ => j -= 1,
        }
        while j > 0 {
            j -= 1;
            match a.role(j) {
                ASYNC if wait => return true,
                FN_STAR | METHOD_STAR if !wait => return true,
                FN_STAR | METHOD_STAR | FN_DECL | FN_EXPR => {}
                _ => return false,
            }
        }
        false
    }

    /// Tokens `start..end` are assigned to.
    fn target(&self, start: usize, end: usize, out: &mut Out) -> Result<(), Stop> {
        let a = self.a;
        if matches!(a.role(start), ARRAY | OBJECT | ARRAY_TGT | OBJECT_TGT) && a.closer(start) == end - 1 {
            // Recursive descent reads the pattern again, now that it is known to be one.
            if a.t.kinds[start..end].iter().any(|&x| x == k::KwAwait || x == k::KwYield) {
                return Err(Stop(start, "await or yield in a pattern"));
            }
            crate::rdl::patch(a.t, out, start).map_err(|e| Stop(e, "pattern"))?;
            // `[...a = 1]`: the token behind the comma or bracket in front of a default.
            for q in (start..end).filter(|&q| a.role(q) == DEFAULT && a.t.kinds[start..end].contains(&k::Ellipsis)) {
                let first = self.before(q, a.frame(q), |v, _| eq(v, b(c::COMMA))).or(a.enclosing(q)).map_or(0, |j| j + 1);
                if a.role(first) == REST {
                    return Err(Stop(q, "default of a rest element"));
                }
            }
            return Ok(());
        }
        self.simple_target(start, end)
    }

    fn simple_target(&self, start: usize, end: usize) -> Result<(), Stop> {
        let a = self.a;
        let refuse = Err(Stop(start, "not a target"));
        // One operand: nothing in this frame may be an operator.
        let mut j = start;
        while j < end {
            let r = a.role(j);
            if a.level(j) < 15 && !matches!(r, CLOSE) && j != start
                || matches!(r, UNARY | PREFIX | AWAIT | YIELD | NEW | POSTFIX | ASSIGN | ARROW | IMPORT_CALL | IMPORT)
            {
                return refuse;
            }
            j = if a.is_opener(j) { a.closer(j) + 1 } else { j + 1 };
        }
        let last = a.role(end - 1);
        if end == start + 1 {
            return if last == REF { Ok(()) } else { refuse };
        }
        if last == NAME {
            return if a.role(end - 2) == DOT && a.role(start) != META { Ok(()) } else { refuse };
        }
        if last == CLOSE {
            let o = a.open(end - 1);
            if a.role(o) == INDEX && a.role(o - 1) != QDOT {
                return Ok(());
            }
            if o == start && a.role(o) == GROUP {
                return self.simple_target(start + 1, end - 1);
            }
        }
        refuse
    }

    /// `a ** b`: `a` may not have a unary operator.
    fn power(&self, i: usize) -> Result<(), Stop> {
        let a = self.a;
        let mut j = i;
        while j > 0 {
            j -= 1;
            let r = a.role(j);
            if matches!(r, CLOSE | TPL_TAIL) {
                j = a.open(j);
                continue;
            }
            if matches!(r, UNARY | AWAIT) {
                return Err(Stop(i, "unary operator in front of **"));
            }
            if a.level(j) < 15 || a.is_opener(j) {
                break;
            }
        }
        Ok(())
    }

    /// `a ?? b` does not mix with `||` and `&&`.
    fn nullish(&self, i: usize) -> Result<(), Stop> {
        let a = self.a;
        let d = a.frame(i);
        let mixes = |j: usize| matches!(self.class(j), c::OROR | c::ANDAND);
        let left = self.before(i, d, |_, key| gt(b(6), and(key, b(15))));
        if left.is_some_and(mixes) || mixes(a.find(i + 1, d, 5)) {
            return Err(Stop(i, "?? next to || or &&"));
        }
        Ok(())
    }

    /// The `while` of a `do` without braces.
    fn do_while(&self, i: usize) -> Result<(), Stop> {
        let a = self.a;
        if a.role(i + 1) == BLOCK {
            return Ok(());
        }
        let w = a.stmt_end(i + 1);
        if a.role(w) != WHILE {
            return Err(Stop(w, "do without while"));
        }
        self.set(w, DO_WHILE);
        let e = a.closer(w + 1) + 1;
        if a.role(e) == EMPTY {
            self.set(e, SEMI);
        }
        Ok(())
    }
}
