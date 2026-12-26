//! Second looks at the tokens the grammar marked `!`: what a finite memory per bracket cannot decide.
//!
//! `[a, b] = c` turns out to be a pattern, `x?.y = 1` and `await` outside an async function are errors, an `else`
//! belongs to some `if`. Fewer than one token in a hundred gets here.
use crate::auto::{Stop, accessor};
use crate::kinds as k;
use crate::lean::Nodes;
use crate::read::Ast;
use crate::roles::*;
use crate::simd::*;
use crate::tape::Out;
use crate::vpa::classes as c;
use std::cell::Cell;

struct Look<'a> {
    a: &'a Ast<'a>,
    classes: *const u8,
    role: *mut u8,
    /// By depth, the last bracket that was looked for and its closer.
    around: [Cell<(u32, u32)>; 256],
    /// By depth, the last bracket `inside` looked for, and what it found: 1 and 2 for `await`, no or yes, 4 and 8 for `yield`.
    known: [Cell<(u32, u8)>; 256],
    /// What the looks have cost so far, in tokens or 32 of them at a time, and what they may.
    work: Cell<usize>,
    most: usize,
}

/// Rare tokens the scan has picked: type arguments behind a word that is a type by itself, like `number<a>`,
/// `{ [a in b satisfies c]: d }`, `as` with a type that something odd follows, and `type` in front of `as`.
pub fn alone(picked: &[u32], a: &Ast) -> Result<(), Stop> {
    if picked.is_empty() {
        return Ok(());
    }
    let mut casts = [(0, 15); 256];
    for &i in picked {
        let i = i as usize;
        match a.role(i) {
            TARGS if a.role(i - 1) == TREF => return Err(Stop(i, "arguments of a type that takes none")),
            MAP_AS => return Err(Stop(i, "`satisfies` for `as`")),
            TAS => cast(a, i, &mut casts[a.frame(i) as usize])?,
            // `a: type as b` is a broken declaration behind a label, and an expression in an object.
            REF if i > 0 && a.t.kinds[i - 1] == k::Colon && !matches!(a.role(i - 1), PROP_COLON | COND_C) => {
                if matches!(a.t.kinds[i], k::KwType | k::KwInterface | k::KwNamespace | k::KwModule) && !a.newline(i + 1) {
                    return Err(Stop(i, "a declaration without a name"));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Without the types everything has to bind as it does with them: `a + b as c * d` is an error. And in `a as b ? /c/ : d` the type is `b?`.
/// `last` is the last `as` at this depth and the loosest operator in front of it, so that a row of them is read once.
#[cold]
fn cast(a: &Ast, i: usize, last: &mut (usize, u8)) -> Result<(), Stop> {
    let end = a.end(i);
    let next = a.t.kinds[end];
    if next == k::Question {
        let fine = a.newline(end) || k::starts_type(a.t.kinds, end + 1);
        return if fine { Ok(()) } else { Err(Stop(i, "a type with a question mark")) };
    }
    // The loosest operator of what stands in front of `as`.
    let (mut j, mut loosest) = (i, 15);
    while j > 0 {
        j = a.in_front(j);
        if a.frame(j) != a.frame(i) || a.level(j) < 10 {
            break;
        }
        if a.role(j) == BIN {
            loosest = loosest.min(a.level(j));
        } else if j == last.0 {
            loosest = loosest.min(last.1);
            break;
        }
    }
    *last = (i, loosest);
    let wrong = loosest < 15 && a.role(end) == BIN && (a.level(end) > loosest || next == k::StarStar && loosest == 14);
    if wrong { Err(Stop(i, "a type inside of an operand")) } else { Ok(()) }
}

/// `list` holds the marked tokens in order.
pub fn looks(a: &Ast, classes: *const u8, out: &mut Out, list: &mut [u32]) -> Result<(), Stop> {
    let p = Look {
        a,
        classes,
        role: out.role.as_mut_ptr(),
        around: [const { Cell::new((0, 0)) }; 256],
        known: [const { Cell::new((0, 0)) }; 256],
        work: Cell::new(0),
        most: 16 * a.t.n + 4096,
    };
    let (mut rest, mut do_seen) = (0, false);
    // Of the last `default` in a `switch` at each depth, the bracket; one past the last `export default`.
    let mut switches = [0u32; 256];
    let mut exported = 0;
    for e in 0..list.len() {
        let i = list[e] as usize;
        match p.a.role(i) {
            // Behind the others: patterns decide about defaults, `do` about `while`.
            DEFAULT | WHILE | ELSE | DO => {
                do_seen |= p.a.role(i) == DO;
                list[rest] = i as u32;
                rest += 1;
            }
            DEFAULT_CASE => {
                let Some(body) = p.enclosing(i).filter(|&o| p.a.role(o) == SWITCH_BODY) else { return Err(Stop(i, "default outside of switch")) };
                let body = body as u32;
                if std::mem::replace(&mut switches[p.a.frame(i) as usize], body) == body {
                    return Err(Stop(i, "two defaults"));
                }
            }
            EXPORT_DEFAULT => {
                // Between them another file may begin.
                let ends = p.a.t.eofs.partition_point(|&e| (e as usize) < exported);
                if exported != 0 && !p.a.t.ts && p.a.t.eofs.get(ends).is_none_or(|&e| e as usize > i) {
                    return Err(Stop(i, "two default exports"));
                }
                exported = i;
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
    fn class(&self, i: usize) -> u8 {
        // SAFETY: as above, or one behind it.
        unsafe { *self.classes.add(i) }
    }

    fn first(&self, i: usize, out: &mut Out) -> Result<(), Stop> {
        let a = self.a;
        let refuse = |why| Err(Stop(i, why));
        let ok = |yes: bool, why| if yes { Ok(()) } else { Err(Stop(i, why)) };
        match a.role(i) {
            CASE => ok(self.enclosing(i).is_some_and(|o| a.role(o) == SWITCH_BODY), "case outside of switch"),
            // Not that of `import(a)` and `import.meta`
            IMPORT | EXPORT => {
                if let Some(q) = [i + 2, i + 3].into_iter().find(|&q| a.role(q) == IMPORT_EQ && a.role(q - 1) == BIND) {
                    // `import a = b.typeof`
                    let mut j = q + 2;
                    while a.role(j) == DOT {
                        if !k::IDENT[a.t.kinds[j + 1] as usize] || k::reserved(a.t.text(j + 1).as_bytes()) {
                            return refuse("a reserved word");
                        }
                        j += 2;
                    }
                }
                ok(matches!(a.role(i + 1), CALL | DOT) || self.enclosing(i).map_or(a.t.module, |o| a.role(o) == NS_BODY), "import or export inside of something")
            }
            // `const { a }: T` needs a value.
            ANNOT => ok(a.role(a.end(i)) == INIT, "a pattern without a value"),
            EXPORT_EQ => ok(a.t.ts && a.level(a.find(i + 1, a.frame(i), 2)) < 2, "two expressions"),
            TIS | TIS_X => {
                if a.role(i - 1) == TREF {
                    self.set(i - 1, REF);
                }
                Ok(())
            }
            // `import a = require("b")`, `export default abstract class {}`
            REF => ok(a.t.kinds[i] == k::KwRequire, "a call where none can be"),
            MOD => {
                let x = a.t.kinds[i];
                let around = self.enclosing(i);
                let fine = match around.map_or(0, |o| a.role(o)) {
                    ARROW_PARAMS | TFNPARAMS => false,
                    PARAMS => matches!(x, k::KwPublic | k::KwPrivate | k::KwProtected | k::KwReadonly | k::KwOverride),
                    TPARAMS => {
                        // Variance is for classes, interfaces and aliases, `const` for classes and functions; each word once.
                        let o = around.unwrap_or(0);
                        let owner = if o > 1 && a.role(o - 1) == BIND { a.role(o - 2) } else { a.role(o - (o != 0) as usize) };
                        let mut j = i - 1;
                        while a.role(j) == MOD && a.t.kinds[j] != x {
                            j -= 1;
                        }
                        a.role(j) != MOD
                            && match owner {
                                CLASS_DECL | CLASS_EXPR => matches!(x, k::KwConst | k::KwIn | k::KwOut),
                                INTERFACE | TYPE_DECL => matches!(x, k::KwIn | k::KwOut),
                                _ => x == k::KwConst,
                            }
                    }
                    _ => return ok(x == k::KwAbstract, "a word out of place"),
                };
                ok(fine && !a.newline(i + 1), "a word out of place")
            }
            // `[a \n ?]`
            // Nor `[infer a?]`
            OPT => ok(!a.newline(i) && a.role(i - 2) != TINFER, "a question mark in the next line"),
            DECORATOR => ok(a.t.ts && self.enclosing(i).is_some_and(|o| a.role(o) == PARAMS), "a decorated parameter"),
            // `extends a<b>[c]`
            INDEX => ok(a.role(i - 1) != CLOSE || a.role(a.open(i - 1)) != TARGS, "an index behind type arguments"),
            TTHIS => ok((a.is_opener(i - 1) || a.role(i - 1) == SEP) && a.role(i + 1) != OPT && a.role(a.find(i + 1, a.frame(i), 3)) != DEFAULT, "`this` with a value"),
            UNARY => {
                // It belongs to the number alone: `-1[]`
                // SAFETY: a token of the file; the lane was written through a pointer that allows it.
                unsafe { *a.span.cast_mut().add(i) = 2 };
                ok(a.t.kinds[i] == k::Minus, "sign of a type")
            }
            AWAIT => ok(self.inside(i, true), "await as a name"),
            YIELD => ok(a.t.kinds[i + 1] != k::KwOf && self.inside(i, false), "yield as a name"),
            PREFIX => self.simple_target(i + 1, a.end(i)),
            POSTFIX => self.simple_target(a.open(i - 1), i),
            ASSIGN => self.target(a.open(i - 1), i, out),
            FOR_IN | FOR_OF => {
                let Some(o) = a.enclosing(i) else { return refuse("for without a head") };
                if a.role(o + 1) == VAR {
                    return Ok(());
                }
                if a.role(i) == FOR_OF && i == o + 2 && a.t.kinds[o + 1] == k::KwAsync && a.role(o - 1) != FOR_AWAIT {
                    return refuse("for (async of");
                }
                self.target(o + 1, i, out)
            }
            FOR_AWAIT => ok(self.inside(i, true), "for await outside of async code"),
            // `#a in b` stands where a comparison may start.
            NAME => {
                let tight = i > 0 && match a.role(i - 1) {
                    BIN => a.level(i - 1) >= 10,
                    UNARY | PREFIX | AWAIT | EXTENDS => true,
                    _ => false,
                };
                ok(!tight, "#a in the middle of an operand")
            }
            BIN if self.class(i) == c::POW => self.power(i),
            BIN => self.nullish(i),
            SHORT => {
                // A string or a reserved word can only be the name in another module.
                let end = self.enclosing(i).map_or(i, |_| self.around[a.frame(i) as usize].get().1 as usize);
                ok(a.t.kinds[end + 1] == k::KwFrom, "needs a source")
            }
            LABEL => ok((matches!(a.t.kinds[i], k::Ident | k::IdentEscaped) || a.t.kinds[i] >= k::KwAbstract) && self.may_name(i), "keyword as a label"),
            PARAMS => {
                self.set(if a.role(i - 1) == CLOSE { a.open(i - 1) } else { i } - 1, KEY);
                Ok(())
            }
            AS => {
                match a.role(i - 1) {
                    SHORT_BIND => self.set(i - 1, IMPORTED),
                    SHORT => self.set(i - 1, REF),
                    _ => {}
                }
                // `export as namespace a`, not `module`
                ok(a.t.kinds[i] == k::KwAs && (a.role(i + 1) != NAMESPACE || a.t.kinds[i + 1] == k::KwNamespace), "as")
            }
            CALL => {
                self.operand(i - 1, IMPORT_CALL);
                Ok(())
            }
            DOT => {
                let new = a.t.kinds[i - 1] == k::KwNew;
                self.operand(i - 1, META);
                let plain = a.t.kinds[i + 1] == k::Ident;
                ok(plain && if new { a.t.text(i + 1) == "target" && self.in_function(i) } else { a.t.text(i + 1) == "meta" && a.t.module }, "meta property")
            }
            // SAFETY: a token of the file.
            KEY if a.t.kinds[i] == k::KwEnum && a.role(i - 1) != SHORT => ok(a.t.kinds[i - 1] != k::KwConst, "const enum in a class"),
            KEY | COMPUTED => ok(unsafe { accessor(a.t, a.depth, self.role, i) } == Some(true), "two names"),
            _ => refuse("no rule for this mark"),
        }
    }

    fn second(&self, i: usize) -> Result<(), Stop> {
        let a = self.a;
        let yes = match a.role(i) {
            DEFAULT => self.enclosing(i).is_some_and(|o| a.role(o) == OBJECT_TGT),
            WHILE => {
                let next = a.closer(i + 1) + 1;
                next <= a.t.n
                    && match self.class(next) {
                        c::EOF | c::RP..=c::JE | c::CASE | c::DEFAULT | c::LET | c::CONST | c::FN | c::CLASS | c::EXPORT => false,
                        c::TYPE | c::IFACE | c::NS | c::ENUM | c::DECL | c::AT => false,
                        c::ASYNC => self.class(next + 1) != c::FN,
                        c::IMPORT => matches!(a.t.kinds[next + 1], k::LParen | k::Dot),
                        _ => true,
                    }
            }
            ELSE => {
                // The nearest `if` before it in this frame whose statement ends here.
                let d = a.frame(i);
                let mut j = i;
                loop {
                    let Some(p) = self.before(j, d, |v, _| eq(v, b(c::IF))) else { break false };
                    if a.role(p) == IF {
                        let start = a.closer(p + 1) + 1;
                        let end = a.stmt_end(start);
                        if end == i {
                            break true;
                        }
                        self.spend(i, (end - p) / 4)?;
                    }
                    self.spend(i, 1)?;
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
                self.work.set(self.work.get() + 1);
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
    fn inside(&self, i: usize, wait: bool) -> bool {
        // The brackets on the way out: what is found holds for everything in them as well.
        let mut way = [0u32; 16];
        let mut count = 0;
        let yes = self.find_inside(i, wait, &mut way, &mut count);
        for &o in &way[..count] {
            // SAFETY: the depth behind a token of the file.
            let known = &self.known[unsafe { *self.a.depth.add(o as usize) } as usize];
            let bits = if known.get().0 == o { known.get().1 } else { 0 };
            known.set((o, bits | (1 + yes as u8) << if wait { 0 } else { 2 }));
        }
        yes
    }
    fn find_inside(&self, mut i: usize, wait: bool, way: &mut [u32; 16], count: &mut usize) -> bool {
        let a = self.a;
        let is_async = |head: usize| wait && head > 0 && a.role(head - 1) == ASYNC;
        // The first token of the arrow function at `j`: `<T>(a): U =>`
        let head = |j: usize| {
            let front = |j: usize| a.in_front(j);
            let mut o = front(j);
            if a.role(o) == ANNOT {
                o = front(o);
            }
            if o > 0 && a.role(o - 1) == CLOSE && a.role(a.open(o - 1)) == TPARAMS { a.open(o - 1) } else { o }
        };
        loop {
            // An arrow function without braces around `i` in this frame? Not if a statement begins with `i`, nor around the brackets of one.
            let whole = a.level(i) < 3 || matches!(a.role(i), BLOCK | HEAD | FOR_HEAD | CATCH_HEAD | SWITCH_BODY);
            let near = if whole { None } else { self.before(i, a.frame(i), |v, key| or(eq(v, b(c::ARROW)), gt(b(3), and(key, b(15))))) };
            if let Some(j) = near.filter(|&j| self.class(j) == c::ARROW) {
                let o = head(j);
                self.work.set(self.work.get() + (j - o) / 32);
                return is_async(o);
            }
            let Some(o) = self.enclosing(i) else { return wait && a.t.module };
            // In the body of a class it depends on more.
            if a.role(o) != CLASS_BODY {
                let (last, bits) = self.known[a.frame(i) as usize].get();
                let bits = if last as usize == o { bits >> if wait { 0 } else { 2 } & 3 } else { 0 };
                if bits != 0 {
                    return bits == 2;
                }
                if *count < way.len() {
                    way[*count] = o as u32;
                    *count += 1;
                }
            }
            match a.role(o) {
                FNBODY if a.role(o - 1) == ARROW => return is_async(head(o - 1)),
                FNBODY => {
                    let p = a.in_front(o);
                    return self.marked(if a.role(p) == ANNOT { a.in_front(p) } else { p }, wait);
                }
                NS_BODY | ENUM_BODY => return false,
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
        if a.role(j - 1) == CLOSE && a.role(a.open(j - 1)) == TPARAMS {
            j = a.open(j - 1);
        }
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

    /// A label in front of a function may not itself stand where only a statement may.
    fn may_name(&self, mut i: usize) -> bool {
        let a = self.a;
        if self.class(i + 2) != c::FN {
            return true;
        }
        while i > 1 && a.role(i - 1) == LABEL_COLON {
            i -= 2;
        }
        if i == 0 {
            return true;
        }
        if a.role(i - 1) == DO {
            return false;
        }
        if a.role(i - 1) != CLOSE {
            return true;
        }
        let o = a.open(i - 1);
        o == 0 || !matches!(a.role(o - 1), WHILE | FOR | FOR_AWAIT | WITH)
    }

    /// Whether `new.target` may stand at token `i`. A script may be the body of a CommonJS module's function.
    fn in_function(&self, mut i: usize) -> bool {
        let a = self.a;
        while let Some(o) = self.enclosing(i) {
            match a.role(o) {
                FNBODY if a.role(o - 1) != ARROW => return true,
                PARAMS | STATIC_BLOCK => return true,
                CLASS_BODY if a.role(i) != COMPUTED => return true,
                _ => i = o,
            }
        }
        !a.t.module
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
            // It does not write down what stands in front of the `?` of a conditional type, but the ends depend on it.
            let before = out.role[start..end].to_vec();
            crate::rdt::patch(a.t, out, start).map_err(|e| Stop(e, "pattern"))?;
            for (now, was) in out.role[start..end].iter_mut().zip(before) {
                if (TARROW_X..=TCOND_C_X).contains(&was) && *now == norm(was) {
                    *now = was;
                }
                // It makes patterns of literals. Were anything else different, the other lanes would not fit its tree.
                let same = *now == was || matches!((was, *now), (ARRAY, ARRAY_TGT) | (OBJECT, OBJECT_TGT) | (ASSIGN, DEFAULT) | (SPREAD, REST));
                if !same && norm(*now) != norm(was) {
                    return Err(Stop(start, "a pattern that reads differently"));
                }
            }
            // `[...a = 1]`: the token behind the comma or bracket in front of a default.
            let rest = a.t.kinds[start..end].contains(&k::Ellipsis);
            for q in (start..end).filter(|&q| rest && a.role(q) == DEFAULT) {
                let first = self.before(q, a.frame(q), |v, _| eq(v, b(c::COMMA))).or_else(|| a.enclosing(q)).map_or(0, |j| j + 1);
                if a.role(first) == REST {
                    return Err(Stop(q, "default of a rest element"));
                }
            }
            return Ok(());
        }
        self.simple_target(start, end)
    }

    fn simple_target(&self, mut start: usize, mut end: usize) -> Result<(), Stop> {
        let a = self.a;
        let refuse = Err(Stop(start, "not a target"));
        while a.role(start) == TASSERT {
            start = a.closer(start) + 1;
        }
        // One operand: nothing in this frame may be an operator.
        let mut j = start;
        while j < end {
            let r = a.role(j);
            if r == TAS {
                // Only types may follow, not `a as b && c`.
                let mut i = j;
                while i < end {
                    if matches!(a.role(i), BIN | COND_Q | ASSIGN | SEQ) {
                        return refuse;
                    }
                    i = a.skip(i);
                }
                return self.simple_target(start, j);
            }
            if a.level(j) < 15 && !matches!(r, CLOSE) && j != start
                || matches!(r, UNARY | PREFIX | AWAIT | YIELD | NEW | POSTFIX | ASSIGN | ARROW | IMPORT_CALL | IMPORT | QDOT)
            {
                return refuse;
            }
            j = a.skip(j);
        }
        while end > start + 1 && a.role(end - 1) == NONNULL {
            end -= 1;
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

    /// Token `i`, which would begin a statement, begins an operand and ends with it.
    fn operand(&self, i: usize, role: u8) {
        let a = self.a;
        self.set(i, role);
        let to = a.find(i + 1, a.frame(i + 1), 14) - i;
        // SAFETY: see `UNARY`.
        unsafe { *a.span.cast_mut().add(i) = if to <= crate::spans::K { to as u8 } else { 0 } };
    }

    /// `a ** b`: `a` may not have a unary operator or `<T>` in front.
    fn power(&self, i: usize) -> Result<(), Stop> {
        let a = self.a;
        let mut j = i;
        while j > 0 {
            j -= 1;
            let r = a.role(j);
            if matches!(r, CLOSE | TPL_TAIL) {
                j = a.open(j);
                // What stands in front of a body has low levels and still belongs to the operand.
                match a.role(j) {
                    FNBODY => {
                        let p = a.in_front(j);
                        j = if a.role(p) == ANNOT { p } else { j };
                    }
                    CLASS_BODY => {
                        // Back to its `class`, past those behind `extends`. Nothing goes on behind a declaration.
                        let mut heads = 1;
                        while j > 0 && heads > 0 {
                            j -= 1;
                            j = if a.role(j) == CLOSE { a.open(j) } else { j };
                            match a.role(j) {
                                CLASS_BODY => heads += 1,
                                CLASS_EXPR => heads -= 1,
                                CLASS_DECL => return Ok(()),
                                _ => {}
                            }
                        }
                        continue;
                    }
                    TASSERT => return Err(Stop(i, "a type in front of the left side of **")),
                    BLOCK => return Ok(()),
                    _ => {}
                }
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
