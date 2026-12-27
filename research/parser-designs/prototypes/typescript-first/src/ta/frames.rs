//! Brackets without characters of their own, from the right to the left: `? :`, `case :`, the type behind `as`, heads of
//! functions and classes, return types of arrow functions. Each raises the depth of the tokens inside of it, so that
//! whoever looks for something from further left does not see them.
use super::auto::{Lanes, MAX_FRAMES, Stop, at, breaks, close, count, is_in, opener_from, put};
use super::classes::*;
use super::words::nameish;
use crate::angles::operand;
use crate::kinds as k;
use crate::simd::*;
use crate::tape::Tape;

/// `list` holds the tokens to visit.
#[inline(never)]
pub(super) unsafe fn frames(l: &Lanes, t: &Tape, list: &[u32]) -> Result<(), Stop> {
    unsafe {
        for &i in list.iter().rev() {
            let i = i as usize;
            let d = front(l, i);
            count!("frame", at!(l.c, i));
            match at!(l.c, i) {
                QUES => {
                    if matches!(at!(l.k, i + 1), k::LParen | k::Lt) && marks_member(l, t, i, d) {
                        put!(l.c, i, QM);
                        continue;
                    }
                    let colon = find(l, i + 1, d, COLON).ok_or(Stop(i, "conditional without a colon"))?;
                    put!(l.c, colon, COLC);
                    raise(l, i, colon)?;
                    let j = extends(l, i, d);
                    if j != 0 {
                        if unlikely(!close(t, j - 1)) && breaks(t, j - 1) {
                            return Err(Stop(j, "line break in front of extends"));
                        }
                        put!(l.c, j, CEXT);
                        put!(l.c, i, QUEX);
                        raise(l, j, i - 1)?;
                    }
                }
                CASE if matches!(at!(l.k, i + 1), k::LParen | k::Lt) && !in_switch(l, i, d) => put!(l.c, i, IDP),
                CASE => {
                    let colon = find(l, i + 1, d, COLON).ok_or(Stop(i, "case without a colon"))?;
                    put!(l.c, colon, COLC);
                    raise(l, i, colon)?;
                }
                ASTYPE => {
                    let e = type_end(l, i + 1, d, false);
                    raise(l, i, e - 1)?;
                }
                FN => {
                    let e = head_end(l, i, d);
                    raise(l, i, e - 1)?;
                }
                // A method of this name
                CLASS if at!(l.k, i + 1) == k::LParen => put!(l.c, i, IDP),
                CLASS => {
                    let e = find(l, i + 1, d, LC).ok_or(Stop(i, "class without a body"))?;
                    if unlikely(at!(l.k, e - 1) == k::KwExtends) {
                        return Err(Stop(i, "class extends {"));
                    }
                    raise(l, i, e - 1)?;
                }
                _ => {
                    // `a => ..` with nothing in front that a type could end with
                    let p = *l.k.add(i).sub(2);
                    let typed = matches!(p, k::Colon | k::Pipe | k::Amp | k::Dot | k::Arrow | k::KwTypeof) || p >= k::KwAbstract;
                    if typed || at!(l.k, i - 1) != k::Ident {
                        returns(l, i, d)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// The depth of the frame token `i` stands in.
#[inline(always)]
unsafe fn front(l: &Lanes, i: usize) -> u8 {
    unsafe { *l.s.add(i).sub(1) }
}

/// Whether token `i` at depth `d` stands right in the braces of a `switch`.
#[inline(never)]
unsafe fn in_switch(l: &Lanes, i: usize, d: u8) -> bool {
    unsafe {
        if d == 0 {
            return false;
        }
        let o = open(l, i);
        o > 2 && at!(l.k, o) == k::LBrace && at!(l.k, o - 1) == k::RParen && *l.k.add(open(l, o - 1)).sub(1) == k::KwSwitch
    }
}

/// The opener of the bracket that token `i` closes.
#[inline(always)]
unsafe fn open(l: &Lanes, i: usize) -> usize {
    unsafe { opener_from(l.s, 0, i, front(l, i) - 1).unwrap_or(0) }
}

/// Tokens `o + 1` to `last` stand one deeper than before, the first `o + 1 - ..` behind `o`.
#[inline(always)]
pub(super) unsafe fn raise(l: &Lanes, o: usize, last: usize) -> Result<(), Stop> {
    unsafe {
        static FIRST: [u8; 64] = {
            let mut t = [0; 64];
            let mut i = 0;
            while i < 32 {
                t[i] = 1;
                i += 1;
            }
            t
        };
        let mut j = o;
        let mut deepest = zero();
        while j < last {
            let some = ld(FIRST.as_ptr().add(32 - (last - j).min(32)));
            let d = add(ld(l.s.add(j)), some);
            deepest = max(deepest, d);
            sv(l.s.add(j), d);
            j += 32;
        }
        if unlikely(mask(eq(max(deepest, b(MAX_FRAMES)), deepest)) != 0) { Err(Stop(o, "too deep")) } else { Ok(()) }
    }
}

/// The first token of class `c` from `j` on in the frame at depth `d`.
#[inline(always)]
unsafe fn find(l: &Lanes, mut j: usize, d: u8, c: u8) -> Option<usize> {
    unsafe {
        loop {
            let f = ld(l.s.add(j).sub(1));
            let hit = or(gt(b(d), f), and(eq(f, b(d)), eq(ld(l.c.add(j)), b(c))));
            let m = mask(hit);
            if likely(m != 0) {
                j += m.trailing_zeros() as usize;
                return if j < l.n && at!(l.c, j) == c && front(l, j) == d { Some(j) } else { None };
            }
            j += 32;
            if j > l.n {
                return None;
            }
        }
    }
}

/// The first token from `j` on in front of which the depth is below `d`, or at `d` and which cannot belong to a type there.
#[inline(always)]
unsafe fn stop(l: &Lanes, mut j: usize, d: u8) -> usize {
    unsafe {
        loop {
            let f = ld(l.s.add(j).sub(1));
            let c = ld(l.c.add(j));
            let ends = is_in(&STOPS, c);
            let new = andnot(is_in(&GOES_ON, c), is_in(&ENDERS, ld(l.c.add(j).sub(1))));
            let m = mask(or(gt(b(d), f), and(eq(f, b(d)), or(ends, new))));
            if likely(m != 0) {
                return j + m.trailing_zeros() as usize;
            }
            j += 32;
        }
    }
}

/// Where the type that starts at `start` in the frame at depth `d` ends. `head`: what announces the type is no arrow
/// function, so every `=>` belongs to it.
unsafe fn type_end(l: &Lanes, start: usize, d: u8, head: bool) -> usize {
    unsafe {
        // Nothing ends in front of its first token.
        let mut q = stop(l, start + 1, d);
        loop {
            if front(l, q) != d {
                return q;
            }
            match at!(l.c, q) {
                // `(params) =>`, unless the parenthesis belongs to `import(..)`
                ARROW => {
                    if !head {
                        if at!(l.c, q - 1) != RP {
                            return q;
                        }
                        let o = open(l, q - 1);
                        let inside = o > start
                            && !matches!(at!(l.c, o - 1), BOR | BAND | ARROW | NEW | IS | QUES | QUEX | COLON | COLC | COLF | ASTYPE | EXTENDS | CEXT | RA);
                        if o < start || inside || !parameters(l, o) {
                            return q;
                        }
                    }
                }
                // A conditional type that is still to come: go on behind its colon.
                QUES if at!(l.s, q) == d && conditional_type(l, start, q, d) => {
                    q = colon_of(l, q, d);
                    if q >= l.n {
                        return q;
                    }
                }
                // `<T>(a: T) => b`, whose arrow has not been here
                LP if at!(l.c, q - 1) == RA && open(l, q - 1) == start => {
                    q = stop(l, q + 1, d);
                    continue;
                }
                _ => return q,
            }
            q = stop(l, q + 2, d);
        }
    }
}

/// The `extends` of the conditional type whose `?` stands at `i`, or 0 if that is an expression.
#[inline(always)]
unsafe fn extends(l: &Lanes, i: usize, d: u8) -> usize {
    unsafe {
        let mut end = i;
        loop {
            // The tokens in front of `end`
            let f = ld(l.s.add(end).sub(33));
            let c = ld(l.c.add(end).sub(32));
            let m = mask(or(gt(b(d), f), and(eq(f, b(d)), is_in(&LEFT_STOPS, c))));
            if likely(m != 0) {
                let back = m.leading_zeros() as usize + 1;
                if back > end {
                    return 0;
                }
                let j = end - back;
                return match at!(l.c, j) {
                    _ if front(l, j) != d => 0,
                    EXTENDS if j > 1 && at!(l.c, j - 2) != INFER => j,
                    EXTENDS | COLON | QUES => extends_slow(l, j + 1, d),
                    _ => 0,
                };
            }
            if end <= 32 {
                return 0;
            }
            end -= 32;
        }
    }
}
/// The same with other conditional types or `infer A extends B` on the way.
#[cold]
unsafe fn extends_slow(l: &Lanes, mut j: usize, d: u8) -> usize {
    unsafe {
        // Conditionals to the left whose colon has come, but not their `?`; those whose `?` has come, but not `extends`.
        let (mut colons, mut others) = (0, 0);
        while j > 0 {
            j -= 1;
            let f = front(l, j);
            if f > d {
                continue;
            }
            let c = at!(l.c, j);
            if f < d {
                return 0;
            }
            match c {
                COLON => colons += 1,
                QUES if colons == 0 => return 0,
                QUES => {
                    colons -= 1;
                    others += 1;
                }
                EXTENDS if j > 1 && at!(l.c, j - 2) == INFER => {}
                EXTENDS if others == 0 => return j,
                EXTENDS => others -= 1,
                _ if has(&LEFT_STOPS, c) => return 0,
                _ => {}
            }
        }
        0
    }
}

/// The colon of the `?` at `q`, none of which has been paired in the frame at depth `d`.
unsafe fn colon_of(l: &Lanes, mut q: usize, d: u8) -> usize {
    unsafe {
        let mut inner = 0;
        while q < l.n {
            q += 1;
            if front(l, q) < d {
                return l.n;
            }
            if front(l, q) == d {
                match at!(l.c, q) {
                    QUES => inner += 1,
                    COLON if inner == 0 => return q,
                    COLON => inner -= 1,
                    _ => {}
                }
            }
        }
        q
    }
}

/// Whether `extends` stands among `start..q` in the frame at depth `d`.
unsafe fn conditional_type(l: &Lanes, start: usize, q: usize, d: u8) -> bool {
    unsafe { find(l, start, d, EXTENDS).is_some_and(|j| j < q) }
}

/// Whether the parenthesis at `o`, with `=>` behind it, holds parameters rather than a type.
unsafe fn parameters(l: &Lanes, o: usize) -> bool {
    unsafe {
        if o > 0 && (at!(l.c, o - 1) == NEW || at!(l.c, o - 1) == RA) {
            return true;
        }
        let ends = |j: usize| matches!(at!(l.c, j), COLON | COLC | COMMA | QM | EQ | RP);
        match at!(l.c, o + 1) {
            RP | SPREAD => true,
            LB..=LBM | LC => ends(super::auto::behind(l.s, o + 2, at!(l.s, o))),
            ID | OF | FROM | IDC | IDP | THIS | AWAIT | YIELD => ends(o + 2),
            _ => false,
        }
    }
}

/// The token behind the head of the function at `i`: its body, or whatever stands behind a declaration without one.
unsafe fn head_end(l: &Lanes, i: usize, d: u8) -> usize {
    unsafe {
        // The closer of the parameters
        let mut j = i + 1;
        loop {
            let m = mask(and(eq(ld(l.c.add(j)), b(RP)), eq(ld(l.s.add(j)), b(d))));
            if likely(m != 0) {
                j += m.trailing_zeros() as usize;
                break;
            }
            j += 32;
            if j > l.n {
                return i + 2;
            }
        }
        if at!(l.c, j + 1) == COLON { type_end(l, j + 2, d, true) } else { j + 1 }
    }
}

/// The parenthesis at `o` holds parameters of an arrow function or a function type.
#[inline(always)]
pub(super) unsafe fn params(l: &Lanes, o: usize) {
    unsafe {
        if at!(l.c, o) == LP {
            put!(l.c, o, LPA);
        }
        let mut p = l.c.add(o).sub(1);
        if *p == RA {
            let q = open(l, o - 1);
            put!(l.c, q, LAG);
            p = l.c.add(q).sub(1);
        }
        if *p == IDP && at!(l.k, p.offset_from(l.c) as usize) == k::KwAsync {
            *p = ASYNC;
        }
    }
}

/// Finds the `:` of the return type that ends in front of `=>` at `i`, if there is one.
#[inline(never)]
unsafe fn returns(l: &Lanes, i: usize, d: u8) -> Result<(), Stop> {
    unsafe {
        // To the left in this frame, over what can stand in a type. Conditional types on the way are not paired yet:
        // `(a): b extends c ? d : e => f`.
        let mut x = i;
        let mut taken = 0;
        while x > 1 {
            x -= 1;
            if front(l, x) > d {
                // A closer: go on in front of its opener.
                x = opener_from(l.s, 0, x, d).unwrap_or(0);
                continue;
            }
            match at!(l.c, x) {
                _ if front(l, x) < d => return Ok(()),
                SEMI | COMMA | EQ | ASOP | RETURN | OROR | ANDAND | NULLISH => return Ok(()),
                COLON => {
                    count!("colon", 0);
                    match at!(l.c, x - 1) {
                        RP if returned(l, i, x, d)? => return Ok(()),
                        QM => return Ok(()),
                        _ => {}
                    }
                    taken += 1;
                }
                QUES => {
                    if taken == 0 {
                        return Ok(());
                    }
                    taken -= 1;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// Whether the `:` at `x`, behind `)`, starts the return type of the arrow function whose `=>` stands at `i`. If so,
/// marks it and its parameters.
unsafe fn returned(l: &Lanes, i: usize, x: usize, d: u8) -> Result<bool, Stop> {
    unsafe {
        let o = open(l, x - 1);
        let mut h = o;
        if h > 0 && at!(l.c, h - 1) == RA {
            h = open(l, h - 1);
        }
        let before = if h > 0 { at!(l.c, h - 1) } else { SEMI };
        let is_async = h > 0 && at!(l.k, h - 1) == k::KwAsync && before != PRIV;
        // The name of a function or method, or what is called
        if is_named(before) && !is_async || h > 1 && matches!(at!(l.c, h - 2), FN) || before == FN {
            return Ok(false);
        }
        let e = type_end(l, x + 1, d, false);
        if e != i {
            return Ok(false);
        }
        let sure = matches!(at!(l.c, o + 1), RP | SPREAD) || matches!(at!(l.c, o + 2), COLON | QM);
        if !sure && pending(l, h, d) && !colon_follows(l, i + 1, d) {
            // `a ? (b) : c => d`
            return Ok(false);
        }
        put!(l.c, x, COLF);
        params(l, o);
        if at!(l.c, i - 1) == RP {
            // `(a): (B) => c`
            let q = open(l, i - 1);
            if q > x && at!(l.c, q) == LPA && !(at!(l.c, q - 1) == RA) {
                put!(l.c, q, LP);
            }
        }
        raise(l, x, e - 1)?;
        Ok(true)
    }
}

fn is_named(c: u8) -> bool {
    matches!(c, ID | OF | FROM | IDC | IDA | IDP | IDIS | PRIV | RP | RB | STR | NUM | STATIC | SUPER | IMPORT)
}

/// Whether a `?` in front of token `i` waits for its colon in the frame at depth `d`.
unsafe fn pending(l: &Lanes, i: usize, d: u8) -> bool {
    unsafe {
        let mut taken = 0;
        let mut x = i;
        while x > 0 {
            x -= 1;
            let f = front(l, x);
            if f < d {
                return false;
            }
            if f > d {
                continue;
            }
            match at!(l.c, x) {
                QUES if taken == 0 => return true,
                QUES => taken -= 1,
                COLON => taken += 1,
                SEMI | COMMA => return false,
                _ => {}
            }
        }
        false
    }
}
/// Whether another colon stands behind token `j` in the frame at depth `d`, in the same expression.
unsafe fn colon_follows(l: &Lanes, mut j: usize, d: u8) -> bool {
    unsafe {
        while j < l.n {
            let f = front(l, j);
            if f < d {
                return false;
            }
            if f == d {
                match at!(l.c, j) {
                    COLON => return true,
                    SEMI | COMMA => return false,
                    _ => {}
                }
            }
            j += 1;
        }
        false
    }
}

/// Whether `?` at `i`, in front of `(` or `<`, marks a member as optional: a name before it that starts a member of a type
/// or class.
#[inline(never)]
unsafe fn marks_member(l: &Lanes, t: &Tape, i: usize, d: u8) -> bool {
    unsafe {
        if i == 0 || d == 0 {
            return false;
        }
        let mut j = i - 1;
        if at!(l.c, j) == RB {
            j = open(l, j);
        } else if !(matches!(at!(l.c, j), STR | NUM | PRIV) || nameish(at!(l.k, j)) || at!(l.k, j) >= 128) {
            return false;
        }
        let Some(o) = opener_from(l.s, 0, i, d - 1) else { return false };
        if at!(l.k, o) != k::LBrace {
            return false;
        }
        let (p, c) = (*l.k.add(j).sub(1), *l.c.add(j).sub(1));
        let starts = match p {
            k::LBrace | k::Semi | k::RBrace | k::Comma => true,
            _ if matches!(c, MOD | STATIC | ASYNC) => return true,
            _ => (operand(p) || p == k::KwVoid) && (j == 0 || super::auto::breaks(t, j - 1)),
        };
        starts && members(l, o)
    }
}

/// Whether the brace at `o` opens the body of a class or interface or an object type, and not a block.
unsafe fn members(l: &Lanes, o: usize) -> bool {
    unsafe {
        let d = front(l, o);
        if o == 0 {
            return false;
        }
        // `<a b={c ? (d) : e}>`
        if at!(l.c, o - 1) == EQ && d > 0 && opener_from(l.s, 0, o, d - 1).is_some_and(|j| at!(l.c, j) == JLT) {
            return false;
        }
        match at!(l.c, o - 1) {
            // Type positions. An object literal has no optional members, so whatever is not a block will do.
            COLON | COLC | COLF | EQ | BOR | BAND | LA | LAG | COMMA | LP | LPA | LB | EXTENDS | CEXT | IS | ASTYPE | QUES | QUEX | SPREAD | TOPW | LC => true,
            RP | ARROW | SEMI | RC | ELSE | DO | TRY | FINALLY => return false,
            // Behind a name: a class, an interface or the return type of a function
            _ => {
                let mut x = o;
                loop {
                    if x == 0 {
                        return false;
                    }
                    x -= 1;
                    let f = front(l, x);
                    if f < d {
                        return false;
                    }
                    if f > d {
                        continue;
                    }
                    match at!(l.c, x) {
                        CLASS | DIFACE => return true,
                        SEMI | FN | COLON | COLF => return false,
                        LC => return false,
                        _ => {}
                    }
                }
            }
        }
    }
}
