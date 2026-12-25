//! The joined tape asked token by token, for the rules that look twice and for the checker. A consumer would read entries.
use super::table::MARKED;
use crate::lean::Nodes;
use crate::pda::classes::{CLASS_OF, level};
use crate::read::{RIGHT, opener};
use crate::roles::*;
use crate::simd::*;
use crate::spans::Far;
use crate::tape::Tape;

/// Set in an operand's role if a statement begins with it although no semicolon stands in front of it.
pub const STARTS: u8 = MARKED;

/// `entries` entries, each a main token and the operand in front of it, if that is joined to it. By entry:
///
/// `role`     of the main token
/// `operand`  role of the operand or 0, and `STARTS`
/// `depth`    brackets open behind it
/// `key`      16 times the depth in front of it plus its level: how tightly it holds to what is in front of the main token, or
///            1 if a statement begins with its operand
/// `span`     entries up to the end of what it opens
///
/// Bit `i` of `joined` is set if token `i` is an operand that is part of the next token's entry; `rank` counts the entries in
/// front of each 64 tokens, `sel` says in which 64 tokens each 64th entry lies.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub t: &'a Tape<'a>,
    pub role: *mut u8,
    pub operand: *mut u8,
    pub depth: *const u8,
    pub key: *mut u8,
    pub span: *const u8,
    /// None if whoever wants a far closer looks for it.
    pub far: Option<&'a Far>,
    pub joined: *const u64,
    pub rank: *const u32,
    pub sel: *const u32,
    pub entries: usize,
}

/// The main token of entry `e`.
#[inline(always)]
pub unsafe fn token(joined: *const u64, rank: *const u32, sel: *const u32, e: usize) -> usize {
    unsafe {
        let mut w = *sel.add(e / 64) as usize;
        while *rank.add(w + 1) as usize <= e {
            w += 1;
        }
        w * 64 + _pdep_u64(1 << (e - *rank.add(w) as usize), !*joined.add(w)).trailing_zeros() as usize
    }
}

impl View<'_> {
    pub fn token(&self, e: usize) -> usize {
        // SAFETY: only asked about entries.
        unsafe { token(self.joined, self.rank, self.sel, e) }
    }
    /// The entry of token `i`, and whether it is the operand there.
    #[inline]
    pub fn entry(&self, i: usize) -> (usize, bool) {
        // SAFETY: only asked about tokens.
        unsafe {
            let m = *self.joined.add(i / 64);
            let below = m & ((1 << (i % 64)) - 1);
            (*self.rank.add(i / 64) as usize + i % 64 - below.count_ones() as usize, m >> (i % 64) & 1 != 0)
        }
    }
    /// Whether a statement begins with the operand of entry `e`.
    fn starts(&self, e: usize) -> bool {
        // SAFETY: as above.
        unsafe { *self.operand.add(e) & STARTS != 0 }
    }
    fn front(&self, e: usize) -> u8 {
        // SAFETY: as above; the lane has room in front.
        unsafe { *self.depth.add(e).sub(1) }
    }
    /// Level of the main token itself.
    fn own(&self, e: usize) -> u8 {
        if self.starts(e) {
            let i = self.token(e);
            // SAFETY: as above.
            let r = unsafe { *self.role.add(e) };
            // A colon that closes something is known by its role.
            if matches!(r, PROP_COLON | LABEL_COLON) { 15 } else { level(CLASS_OF[self.t.kinds[i] as usize], r) }
        } else {
            // SAFETY: as above.
            unsafe { *self.key.add(e) & 15 }
        }
    }
    pub fn level(&self, i: usize) -> u8 {
        match self.entry(i) {
            (e, true) => if self.starts(e) { 1 } else { 15 },
            (e, false) => self.own(e),
        }
    }
    /// Level by which token `i`, which is no operand, or the statement that begins with its operand holds to what is before.
    pub fn held(&self, i: usize) -> u8 {
        // SAFETY: only asked about tokens.
        unsafe { *self.key.add(self.entry(i).0) & 15 }
    }
    /// Writes the roles of tokens `from..to` one by one.
    pub fn expand(&self, out: &mut crate::tape::Out, from: usize, to: usize) {
        for i in from..to {
            out.role[i] = self.role(i);
        }
    }
    pub fn set(&self, i: usize, role: u8) {
        // SAFETY: as above.
        unsafe {
            match self.entry(i) {
                (e, true) => *self.operand.add(e) = *self.operand.add(e) & STARTS | role,
                (e, false) => *self.role.add(e) = role,
            }
        }
    }
    /// No statement ends in front of token `i` after all.
    pub fn goes_on(&self, i: usize) {
        let (e, operand) = self.entry(i);
        // SAFETY: as above.
        unsafe {
            if operand {
                *self.operand.add(e) &= !STARTS;
                *self.key.add(e) = *self.key.add(e) & 0xF0 | self.own_of(e);
            } else if !self.starts(e) {
                // Otherwise something ends in front of the operand.
                *self.key.add(e) |= 15;
            }
        }
    }
    fn own_of(&self, e: usize) -> u8 {
        let i = self.token(e);
        // SAFETY: as above.
        let r = unsafe { *self.role.add(e) };
        if matches!(r, PROP_COLON | LABEL_COLON) { 15 } else { level(CLASS_OF[self.t.kinds[i] as usize], r) }
    }
    /// The first entry behind which fewer brackets are open than behind the opener at `e`.
    #[inline(never)]
    fn far_closer(&self, e: usize) -> usize {
        if let Some(far) = self.far {
            return far.closer(e);
        }
        // SAFETY: as above; behind the end the depth is 0.
        unsafe {
            let d = b(*self.depth.add(e));
            let mut j = e + 1;
            loop {
                let v = ld(self.depth.add(j));
                let m = !mask(eq(max(v, d), v));
                if m != 0 {
                    return j + m.trailing_zeros() as usize;
                }
                j += 32;
            }
        }
    }
    /// Entry of the closer of the bracket that entry `e` opens.
    pub fn closer_entry(&self, e: usize) -> usize {
        // SAFETY: as above.
        let near = unsafe { *self.span.add(e) } as usize;
        if likely(near != 0) { e + near } else { self.far_closer(e) }
    }
    pub fn closer(&self, i: usize) -> usize {
        self.token(self.closer_entry(self.entry(i).0))
    }
    /// The opener of the frame token `i` stands in.
    pub fn enclosing(&self, i: usize) -> Option<usize> {
        let e = self.entry(i).0;
        let d = self.front(e);
        // SAFETY: as above.
        if d == 0 { None } else { unsafe { opener(self.depth, e, d - 1) }.map(|o| self.token(o)) }
    }
    /// The opener of closer `i`.
    pub fn open(&self, i: usize) -> usize {
        let e = self.entry(i).0;
        // SAFETY: as above.
        unsafe { opener(self.depth, e, *self.depth.add(e)) }.map_or(0, |o| self.token(o))
    }
    /// The first token of entry `e` that ends something: a statement may begin with the operand.
    fn ending(&self, e: usize) -> usize {
        self.token(e) - self.starts(e) as usize
    }
    /// One past the last token of what token `i` opens; for a bracket, its closer.
    pub fn end(&self, i: usize) -> usize {
        let (e, operand) = self.entry(i);
        if operand {
            // Nothing between it and the main token.
            return self.find(i + 1, self.front(e), 14);
        }
        // SAFETY: as above.
        let near = unsafe { *self.span.add(e) } as usize;
        if self.is_opener(i) {
            // A closer is no operand, whatever begins in front of it.
            return self.token(if near != 0 { e + near } else { self.far_closer(e) });
        }
        if near != 0 {
            return self.ending(e + near);
        }
        let bound = match self.role(i) {
            BIN => self.own(e).min(13),
            r => RIGHT[r as usize],
        };
        self.find(i + 1, self.frame(i + 1), bound)
    }
    /// The nearest main token before token `i` in the frame at depth `d` that `hit` finds among roles and keys.
    #[inline(always)]
    pub fn before(&self, i: usize, d: u8, hit: impl Fn(V, V) -> V) -> Option<usize> {
        // SAFETY: the lanes have room in front.
        unsafe {
            let mut end = self.entry(i).0;
            loop {
                let front = ld(self.depth.add(end).sub(33));
                // Outside the frame the search ends as well.
                let out = eq(min(front, b(d.wrapping_sub(1))), front);
                let out = if d == 0 { zero() } else { out };
                let h = and(eq(front, b(d)), hit(ld(self.role.add(end).sub(32)), ld(self.key.add(end).sub(32))));
                let m = mask(or(out, h));
                if m != 0 {
                    let j = end.checked_sub(m.leading_zeros() as usize + 1)?;
                    return if self.front(j) == d { Some(self.token(j)) } else { None };
                }
                end = end.checked_sub(32)?;
            }
        }
    }
}

impl Nodes for View<'_> {
    const TERM: u8 = 1;
    const COMMA: u8 = 2;
    fn role(&self, i: usize) -> u8 {
        // SAFETY: as above.
        unsafe {
            match self.entry(i) {
                (e, true) => *self.operand.add(e) & !STARTS,
                (e, false) => *self.role.add(e),
            }
        }
    }
    fn frame(&self, i: usize) -> u8 {
        // Behind a token of an operand is the depth in front of the entry, and both parts of an entry stand in one frame.
        self.front(self.entry(i).0)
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
    fn find(&self, j: usize, d: u8, bound: u8) -> usize {
        // SAFETY: the lanes reach 128 entries behind the last one.
        unsafe {
            let (mut e, operand) = self.entry(j);
            if !operand && self.starts(e) {
                // The statement begins in front of `j`; what counts is the main token.
                if self.front(e) == d && self.own(e) <= bound {
                    return j;
                }
                e = if self.is_opener(j) && self.front(e) == d { self.closer_entry(e) + 1 } else { e + 1 };
            }
            while e < self.entries {
                let same = eq(b(d), ld(self.depth.add(e).sub(1)));
                let m = mask(and(same, gt(b(bound + 1), and(ld(self.key.add(e)), b(15)))));
                if likely(m != 0) {
                    return self.ending(e + m.trailing_zeros() as usize);
                }
                let same = mask(same);
                let last = (e + 31).saturating_sub(same.leading_zeros() as usize);
                // Behind the last entry of the frame is what that entry opens.
                e = if same != 0 && *self.depth.add(last) > self.front(last) { self.closer_entry(last) + 1 } else { e + 32 };
            }
            self.t.n
        }
    }
    fn newline(&self, i: usize) -> bool {
        crate::lean::breaks(self.t, i)
    }
}
