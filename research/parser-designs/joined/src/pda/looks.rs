//! Second looks at the tokens the grammar marked `!`: what a finite memory per bracket cannot decide.
//!
//! `[a, b] = c` turns out to be a pattern, `x?.y = 1` and `await` outside an async function are errors, an `else`
//! belongs to some `if`. Fewer than one token in a hundred gets here.
use super::auto::Stop;
use super::r#gen::{ASI, CHECK, LOOSE};
use crate::kinds as k;
use crate::lean::Nodes;
use crate::read::Ast;
use crate::roles::*;
use crate::simd::*;
use crate::tape::Out;
use std::cell::Cell;

struct Look<'a> {
    a: &'a Ast<'a>,
    key: *mut u8,
    role: *mut u8,
    /// By depth, the last bracket that was looked for and its closer.
    around: [Cell<(u32, u32)>; 256],
    /// By depth, the last bracket `inside` looked for, and what it found: 1 and 2 for `await`, no or yes, 4 and 8 for `yield`.
    known: [Cell<(u32, u8)>; 256],
    /// What the looks have cost so far, in tokens or 32 of them at a time, and what they may.
    work: Cell<usize>,
    most: usize,
}

/// `list` holds the marked tokens in order, each with its reasons in the top four bits, `blocks` the blocks of a module
/// that stand in no function and no other block.
pub fn looks(a: &Ast, key: *mut u8, out: &mut Out, list: &mut [u32], blocks: &[u32]) -> Result<(), Stop> {
    let p = Look { a, key, role: out.role.as_mut_ptr(), around: [const { Cell::new((0, 0)) }; 256], known: [const { Cell::new((0, 0)) }; 256], work: Cell::new(0), most: 16 * a.t.n + 4096 };
    for &o in blocks {
        p.no_return(o as usize)?;
    }
    let (mut rest, mut do_seen) = (0, false);
    // The end of a `do` may stand in front of a token that needs a look of its own.
    let mut loose = Vec::new();
    for e in 0..list.len() {
        let i = (list[e] & 0xFFF_FFFF) as usize;
        let why = (list[e] >> 28) as u8;
        if why & LOOSE != 0 {
            loose.push(i as u32);
            if why & CHECK == 0 {
                continue;
            }
        }
        if why & ASI != 0 && !p.named(i)? || why & CHECK == 0 {
            continue;
        }
        match p.a.role(i) {
            // Behind the others: patterns decide about defaults, `do` about `while`.
            DEFAULT | ELSE | DO => {
                do_seen |= p.a.role(i) == DO;
                list[rest] = i as u32;
                rest += 1;
            }
            _ => {
                p.first(i, out)?;
                p.spend(i, 1)?;
            }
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
    for i in loose {
        // Nothing stands behind `while (..)`: it has to be the end of a `do`.
        let i = i as usize;
        let head = a.open(i - 1);
        if head == 0 || a.role(head - 1) != DO_WHILE {
            return Err(Stop(i, "while without a body"));
        }
    }
    Ok(())
}

impl Look<'_> {
    /// Some programs would take the square of their length, recursive descent has them faster.
    fn spend(&self, i: usize, work: usize) -> Result<(), Stop> {
        self.work.set(self.work.get() + work);
        if self.work.get() > self.most { Err(Stop(i, "too many second looks")) } else { Ok(()) }
    }
    /// The opener of the frame token `i` stands in.
    fn enclosing(&self, i: usize) -> Option<usize> {
        let last = &self.around[self.a.frame(i) as usize];
        let (o, end) = last.get();
        if (o as usize) < i && i < end as usize {
            return Some(o as usize);
        }
        let o = self.a.enclosing(i)?;
        last.set((o as u32, self.a.closer(o) as u32));
        Some(o)
    }
    fn set(&self, i: usize, role: u8) {
        // SAFETY: a token of the file.
        unsafe { *self.role.add(i) = role }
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
            match self.accessor(i) {
                Some(true) => return Ok(false),
                Some(false) => return Err(Stop(i, "get or set and a name")),
                None => {}
            }
        }
        if a.newline(i) { Ok(true) } else { Err(Stop(i, "no line break")) }
    }

    /// Makes `get` or `set` in front of token `i`, which the grammar read as the name of a member, an accessor. `None` if
    /// there is no such name; else whether token `i` is the accessor's name, as it has to be even in a line of its own.
    fn accessor(&self, i: usize) -> Option<bool> {
        let (a, t) = (self.a, self.a.t);
        let r = match t.text(i - 1) {
            _ if t.kinds[i - 1] != k::Ident || a.role(i) == METHOD_STAR => return None,
            "get" => GET,
            "set" => SET,
            _ => return None,
        };
        if a.role(i) == STATIC && t.kinds[i + 1] == k::LParen {
            self.set(i, KEY);
        }
        if !matches!(a.role(i), KEY | COMPUTED) {
            return Some(false);
        }
        let open = if a.is_opener(i) { a.closer(i) } else { i } + 1;
        self.set(i - 1, r);
        // SAFETY: a token of the file. No statement ends here after all.
        unsafe { *self.key.add(i) |= 15 };
        if t.kinds[open] != k::LParen {
            return Some(false);
        }
        // `get` has no parameter, `set` has one, behind which a comma may stand.
        let close = a.closer(open);
        if r == GET || close == open + 1 {
            return Some(r == GET && close == open + 1);
        }
        let end = a.find(open + 1, a.frame(open + 1), 2);
        Some(a.role(open + 1) != REST && (end == close || end + 1 == close))
    }

    /// Labels in front of a function may not themselves stand where only a statement may: `for (;;) a: function b() {}`.
    fn may_label(&self, i: usize) -> bool {
        let a = self.a;
        let mut j = i;
        while j > 1 && a.role(j - 1) == LABEL_COLON {
            j -= 2;
        }
        if j == i || j == 0 {
            return true;
        }
        match a.role(j - 1) {
            DO => false,
            CLOSE => {
                let o = a.open(j - 1);
                o == 0 || !matches!(a.role(o - 1), WHILE | FOR | FOR_AWAIT | WITH)
            }
            _ => true,
        }
    }

    fn first(&self, i: usize, out: &mut Out) -> Result<(), Stop> {
        let a = self.a;
        let refuse = |why| Err(Stop(i, why));
        let ok = |yes: bool, why| if yes { Ok(()) } else { Err(Stop(i, why)) };
        match a.role(i) {
            AWAIT => ok(self.inside(i, true), "await as a name"),
            NAME => {
                // `#a in b` is an operand of what binds less than `in`.
                let tight = |j: usize| a.role(j) == BIN && a.level(j) >= 10 || matches!(a.role(j), UNARY | AWAIT);
                ok(i == 0 || !tight(i - 1), "#a in as an operand")
            }
            IMPORT => ok(matches!(self.kind(i + 1), k::LParen | k::Dot) || a.t.module && a.frame(i) == 0, "import"),
            EXPORT => ok(a.t.module && a.frame(i) == 0, "export"),
            EXPORT_SPECS => {
                // Without `from` the first names are variables of this module.
                let close = a.closer(i);
                let name = |j: usize| matches!(self.kind(j), k::Ident | k::IdentEscaped | k::KwOf | k::KwFrom | k::KwAs | k::KwAsync);
                let wrong = self.kind(close + 1) != k::KwFrom && (i + 1..close).any(|j| matches!(a.role(j), REF | SHORT) && !name(j));
                ok(!wrong, "export of a word")
            }
            FOR_AWAIT => {
                let of = a.find(i + 2, a.frame(i + 2), 1);
                ok(self.inside(i, true) && a.role(of) == FOR_OF, "for await")
            }
            STATIC_BLOCK => self.no_return(i),
            DEFAULT_CASE => {
                let mut j = i;
                while let Some(p) = self.before(j, a.frame(i), |v, _| eq(v, b(k::KwDefault))) {
                    if a.role(p) == DEFAULT_CASE {
                        return refuse("two defaults");
                    }
                    j = p;
                }
                Ok(())
            }
            YIELD => ok(a.t.kinds[i + 1] != k::KwOf && self.inside(i, false), "yield as a name"),
            PREFIX => self.simple_target(i + 1, a.end(i)),
            POSTFIX => self.simple_target(a.open(i - 1), i),
            ASSIGN => self.target(a.open(i - 1), i, out),
            FOR_IN | FOR_OF => {
                let Some(o) = a.enclosing(i) else { return refuse("for without a head") };
                if a.role(o + 1) == VAR {
                    return Ok(());
                }
                // `for (async of b)` looks too much like the start of an arrow function.
                if a.role(i) == FOR_OF && o + 2 == i && self.kind(o + 1) == k::KwAsync && a.role(o - 1) != FOR_AWAIT {
                    return refuse("for (async of");
                }
                self.target(o + 1, i, out)
            }
            BIN if self.kind(i) == k::StarStar => self.power(i),
            BIN => self.nullish(i),
            // A method that is called `static`, or a declaration without a name.
            PARAMS if self.kind(i - 1) == k::KwStatic => {
                self.set(i - 1, KEY);
                Ok(())
            }
            PARAMS | EXTENDS | CLASS_BODY => {
                let mut j = i - 1;
                j -= (a.role(j) == FN_STAR) as usize;
                j -= (j > 0 && a.role(j - 1) == ASYNC) as usize;
                ok(j > 0 && a.role(j - 1) == EXPORT_DEFAULT, "declaration without a name")
            }
            FN_DECL => ok(self.kind(i + 1) != k::Star && self.may_label(i), "generator as a body, or a label in front of a function that is one"),
            CALL => {
                self.set(i - 1, IMPORT_CALL);
                Ok(())
            }
            DOT => {
                let new = self.kind(i - 1) == k::KwNew;
                self.set(i - 1, META);
                ok(a.t.text(i + 1) == if new { "target" } else { "meta" }, "meta property")
            }
            KEY | COMPUTED => ok(self.accessor(i) == Some(true), "two names"),
            _ => refuse("no rule for this mark"),
        }
    }

    fn second(&self, i: usize) -> Result<(), Stop> {
        let a = self.a;
        let yes = match a.role(i) {
            DEFAULT => self.enclosing(i).is_some_and(|o| a.role(o) == OBJECT_TGT),
            ELSE => {
                // The nearest `if` before it in this frame whose statement ends here.
                let d = a.frame(i);
                let mut j = i;
                loop {
                    let Some(p) = self.before(j, d, |v, _| eq(v, b(k::KwIf))) else { break false };
                    if a.role(p) == IF {
                        let start = a.closer(p + 1) + 1;
                        let end = a.stmt_end(start);
                        if end == i {
                            break true;
                        }
                        self.spend(i, (end - start) / 4)?;
                    }
                    self.spend(i, 1)?;
                    j = p;
                }
            }
            _ => true,
        };
        if yes { Ok(()) } else { Err(Stop(i, "default, while or else")) }
    }

    /// The nearest token before `i` in the frame at depth `d` that `hit` finds among kinds and keys.
    #[inline(always)]
    fn before(&self, i: usize, d: u8, hit: impl Fn(V, V) -> V) -> Option<usize> {
        // SAFETY: the lanes have room in front.
        unsafe {
            let mut end = i;
            loop {
                self.work.set(self.work.get() + 1);
                let front = ld(self.a.depth.add(end).sub(33));
                // Outside the frame the search ends as well.
                let out = eq(min(front, b(d.wrapping_sub(1))), front);
                let out = if d == 0 { zero() } else { out };
                let h = and(eq(front, b(d)), hit(ld(self.a.t.padded_kinds().add(end).sub(32)), ld(self.a.key.add(end).sub(32))));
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
    fn inside(&self, i: usize, wait: bool) -> bool {
        // The brackets on the way out: what is found holds for everything in them as well.
        let mut way = [(0u32, 0u8); 16];
        let mut count = 0;
        let yes = self.find_inside(i, wait, &mut way, &mut count);
        for &(o, d) in &way[..count] {
            let known = &self.known[d as usize];
            let bits = if known.get().0 == o { known.get().1 } else { 0 };
            known.set((o, bits | (1 + yes as u8) << if wait { 0 } else { 2 }));
        }
        yes
    }
    fn find_inside(&self, mut i: usize, wait: bool, way: &mut [(u32, u8); 16], count: &mut usize) -> bool {
        let a = self.a;
        let is_async = |head: usize| wait && head > 0 && a.role(head - 1) == ASYNC;
        // The parameters of the arrow at `j`.
        let head = |j: usize| if a.role(j - 1) == CLOSE { a.open(j - 1) } else { j - 1 };
        loop {
            // An arrow function without braces around `i` in this frame? Not if a statement begins with `i`, nor around the brackets of one.
            let whole = a.level(i) < 3 || matches!(a.role(i), BLOCK | HEAD | FOR_HEAD | CATCH_HEAD | SWITCH_BODY);
            let near = if whole { None } else { self.before(i, a.frame(i), |v, key| or(eq(v, b(k::Arrow)), gt(b(3), and(key, b(15))))) };
            if let Some(j) = near.filter(|&j| self.kind(j) == k::Arrow) {
                let o = head(j);
                self.work.set(self.work.get() + (j - o) / 32);
                return is_async(o);
            }
            let Some(o) = self.enclosing(i) else { return wait && a.t.module };
            // In the body of a class it depends on more.
            if a.role(o) != CLASS_BODY {
                let d = a.frame(i);
                let (last, bits) = self.known[d as usize].get();
                let bits = if last as usize == o { bits >> if wait { 0 } else { 2 } & 3 } else { 0 };
                if bits != 0 {
                    return bits == 2;
                }
                if *count < way.len() {
                    way[*count] = (o as u32, d);
                    *count += 1;
                }
            }
            match a.role(o) {
                FNBODY if a.role(o - 1) == ARROW => return is_async(head(o - 1)),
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
            self.spend(start, 4 * (end - start))?;
            if a.t.kinds[start..end].iter().any(|&x| x == k::KwAwait || x == k::KwYield) {
                return Err(Stop(start, "await or yield in a pattern"));
            }
            crate::rdl::patch(a.t, out, start).map_err(|e| Stop(e, "pattern"))?;
            // `[...a = 1]`: the token behind the comma or bracket in front of a default.
            let rest = a.t.kinds[start..end].contains(&k::Ellipsis);
            for q in (start..end).filter(|&q| rest && a.role(q) == DEFAULT) {
                let first = self.before(q, a.frame(q), |v, _| eq(v, b(k::Comma))).or_else(|| a.enclosing(q)).map_or(0, |j| j + 1);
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
                || matches!(r, UNARY | PREFIX | AWAIT | YIELD | NEW | POSTFIX | ASSIGN | ARROW | IMPORT_CALL | IMPORT | QDOT)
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

    /// The bracket at `open` belongs to no function, so `return` may stand only in the functions inside of it.
    fn no_return(&self, open: usize) -> Result<(), Stop> {
        let a = self.a;
        let end = a.closer(open);
        self.spend(open, (end - open) / 32)?;
        let mut i = open;
        while i < end {
            // SAFETY: the lane has room behind the last token.
            let m = unsafe {
                let v = ld(self.role.add(i));
                mask(or(eq(v, b(RETURN)), eq(v, b(FNBODY))))
            };
            let m = if end - i < 32 { m & ((1 << (end - i)) - 1) } else { m };
            if m == 0 {
                i += 32;
                continue;
            }
            i += m.trailing_zeros() as usize;
            if a.role(i) == RETURN {
                return Err(Stop(i, "return outside of a function"));
            }
            i = a.closer(i) + 1;
        }
        Ok(())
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
        let mixes = |j: usize| matches!(self.kind(j), k::PipePipe | k::AmpAmp);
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
        self.spend(i, (w - i) / 4)?;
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
