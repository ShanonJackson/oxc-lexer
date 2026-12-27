//! The passes in front of and behind the automaton, 32 tokens at a time.
use super::classes::*;
use super::generator::{LEVEL, SPECIAL};
use super::post::{BOUND, P};
use super::slow::{ends_name, identish, newline};
use super::{L, MAX_DEPTH, Stop};
use crate::roles::{BIN, ERROR, UNARY};
use crate::kinds as k;
use crate::simd::*;
use crate::tape::{Out, Tape};

/// Bitmaps of tokens to visit, and room for lists made from them.
#[derive(Default)]
pub struct Masks {
    pub ret: Vec<u64>,
    pub arrow: Vec<u64>,
    pub inc: Vec<u64>,
    pub rare: Vec<u64>,
    /// Openers and closers.
    pub br: Vec<u64>,
    /// Tokens with a right side.
    pub op: Vec<u64>,
    pub mark: Vec<u64>,
    /// Tokens whose right side ends out of reach.
    pub none: Vec<u64>,
    pub list: Vec<u32>,
    pub marks: Vec<(usize, u8)>,
    cap: usize,
}
impl Masks {
    pub fn reserve(&mut self, n: usize) {
        if n < self.cap {
            return;
        }
        for m in [&mut self.ret, &mut self.arrow, &mut self.inc, &mut self.rare, &mut self.br, &mut self.op, &mut self.mark, &mut self.none] {
            m.clear();
            m.resize(n / 64 + 4, 0);
        }
        self.list.clear();
        self.list.resize(n + 144, 0);
        self.marks.reserve(n + 1);
        self.cap = n + 1;
    }
}

/// Change of depth for classes below 16; the other openers are a range.
static LOW: [u8; 16] = {
    let mut t = [0u8; 16];
    let mut i = RP as usize;
    while i <= COLC as usize {
        t[i] = 0xFF;
        i += 1;
    }
    t[QUES as usize] = 1;
    t
};
const _: () = assert!(IDC == ID + 1 && IDA == ID + 2 && IDP == ID + 4 && TH - CASE == 5 && CASE - EQ == 27 && COMMA == 8 && YIELD - OF == 6);

/// Classes and depth.
///
/// # Safety
/// The lanes have room in front and behind as laid out in `mod.rs`.
#[inline(never)]
pub unsafe fn classify(t: &Tape, l: L, m: &mut Masks) -> Result<(), Stop> {
    unsafe {
        let kinds = t.padded_kinds();
        let words = l.n / 64 + 1;
        let mut run = zero();
        let mut deepest = zero();
        let mut before = b(SEMI);
        for w in 0..words {
            let (mut m_ret, mut m_arrow, mut m_inc, mut m_rare, mut m_br) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for half in 0..2 {
                let i = w * 64 + half * 32;
                let x = ld(kinds.add(i));
                let xb = ld(kinds.add(i).sub(1));
                let xa = ld(kinds.add(i + 1));
                let mut c = lut_kind(&KC, x);
                // Keywords have the top bit set. They are names after a dot and keys in front of a colon;
                // `{default:` may be a clause.
                let dot = or(eq(xb, b(k::Dot)), eq(xb, b(k::OptionalChain)));
                c = sel(c, b(ID), and(x, dot));
                let colon_next = eq(xa, b(k::Colon));
                let lead = or(eq(xb, b(k::Comma)), andnot(eq(x, b(k::KwDefault)), eq(xb, b(k::LBrace))));
                c = sel(c, b(KWC), and(x, and(lead, colon_next)));
                // Names by what follows them.
                let next = or(or(and(colon_next, b(1)), and(eq(xa, b(k::Arrow)), b(2))), and(eq(xa, b(k::LParen)), b(4)));
                c = add(c, and(next, eq(c, b(ID))));
                // A colon closes `?` or `case` unless it stands behind a key or label: a name with nothing in front
                // of it that could precede an operand.
                let (p, pp) = prev12(c, before);
                before = c;
                let colon = eq(x, b(k::Colon));
                let name = or(eq(p, b(IDC)), eq(p, b(SN)));
                let inner = sub(pp, b(EQ));
                let inner = eq(min(inner, b(CASE - EQ)), inner);
                let key = or(andnot(inner, name), or(eq(p, b(KWC)), eq(p, b(DEFAULT))));
                let mut other = and(colon, key);
                let odd = mask(and(colon, or(eq(p, b(RB)), and(name, eq(pp, b(COLC))))));
                if unlikely(odd != 0) {
                    other = colons(kinds, i, other, odd);
                }
                c = add(c, and(other, b(COLON - COLC)));

                let open = sub(c, b(CASE));
                let open = eq(min(open, b(TH - CASE)), open);
                let delta = sub(lut_low(&LOW, c), open);
                let s = sum(delta, &mut run);
                deepest = max(deepest, s);
                sv(l.c.add(i), c);
                sv(l.d.add(i), s);

                let shift = half * 32;
                m_br |= (mask(up::<7>(delta)) as u64) << shift;
                m_ret |= (mask(eq(c, b(RETURN))) as u64) << shift;
                m_arrow |= (mask(eq(c, b(ARROW))) as u64) << shift;
                m_inc |= (mask(eq(c, b(INCDEC))) as u64) << shift;
                let rare = sub(c, b(OF));
                let rare = eq(min(rare, b(YIELD - OF)), rare);
                let let_ = andnot(eq(xa, b(k::Ident)), eq(x, b(k::KwLet)));
                let label = andnot(eq(xa, b(k::Semi)), or(eq(c, b(BREAK)), eq(c, b(CONTINUE))));
                m_rare |= (mask(or(rare, or(let_, label))) as u64) << shift;
            }
            *m.br.get_unchecked_mut(w) = m_br;
            *m.ret.get_unchecked_mut(w) = m_ret;
            *m.arrow.get_unchecked_mut(w) = m_arrow;
            *m.inc.get_unchecked_mut(w) = m_inc;
            *m.rare.get_unchecked_mut(w) = m_rare;
        }
        if mask(gt(b(MAX_DEPTH), deepest)) != !0 || *l.d.add(l.n).sub(1) != 0 {
            return Err(Stop(0, "brackets"));
        }
        for j in (0..160).step_by(32) {
            sv(l.c.add(l.n + j), zero());
            sv(l.d.add(l.n + j), zero());
        }
        let keep = (1u64 << (l.n % 64)) - 1;
        for m in [&mut m.ret, &mut m.arrow, &mut m.inc, &mut m.rare, &mut m.br] {
            m[words - 1] &= keep;
        }
        neighbours(t, l, m, words);
        Ok(())
    }
}

/// Whether a line break stands in front of token `i`. One space or nothing is the common case.
#[inline(always)]
unsafe fn breaks(t: &Tape, i: usize) -> bool {
    unsafe {
        let a = (*t.spans.get_unchecked(i - 1)).end;
        if unlikely(t.spans.get_unchecked(i).start - a > 1) {
            return newline(t, i);
        }
        let c = *t.src.get_unchecked(a as usize);
        c == b'\n' || c == b'\r'
    }
}

/// Classes that depend on line breaks or on more than the next token.
unsafe fn neighbours(t: &Tape, l: L, m: &mut Masks, words: usize) {
    unsafe {
        let list = m.list.as_mut_ptr();
        let n = l.n;
        for e in 0..flatten_sparse(&m.ret[..words], list) {
            let i = *list.add(e) as usize;
            if unlikely(i + 1 >= n || breaks(t, i + 1)) && *l.c.add(i + 1) != SEMI {
                *l.c.add(i) = RET0;
            }
        }
        for e in 0..flatten_sparse(&m.inc[..words], list) {
            let i = *list.add(e) as usize;
            if i == 0 || breaks(t, i) {
                *l.c.add(i) = INC0;
            }
        }
        for e in 0..flatten_sparse(&m.arrow[..words], list) {
            let i = *list.add(e) as usize;
            if i == 0 {
                continue;
            }
            if unlikely(breaks(t, i)) {
                *l.c.add(i) = BAD;
            }
            if *l.c.add(i).sub(1) == RP {
                // The opener is the last token in front of which the depth was the same.
                let d = *l.d.add(i - 1);
                let mut at = i as isize - 33;
                loop {
                    let same = mask(eq(ld(l.d.offset(at - 1)), b(d)));
                    if likely(same != 0) {
                        let o = l.c.offset(at + 31 - same.leading_zeros() as isize);
                        if *o == LP {
                            *o = LPA;
                        }
                        break;
                    }
                    at -= 32;
                }
            }
        }
        for e in 0..flatten_sparse(&m.rare[..words], list) {
            rare(t, l, *list.add(e) as usize);
        }
    }
}

/// Contextual keywords and the like.
#[inline(never)]
unsafe fn rare(t: &Tape, l: L, i: usize) {
    unsafe {
        let kinds = t.padded_kinds();
        let kind = |i: usize| *kinds.add(i);
        let (before, x, next) = (*kinds.add(i).sub(1), kind(i), kind(i + 1));
        let c = *l.c.add(i);
        let name = match next {
            k::Colon => IDC,
            k::Arrow => IDA,
            k::LParen => IDP,
            _ => ID,
        };
        let new = match c {
            OF | FROM => match name {
                ID => c,
                IDP if c == OF => c,
                _ => name,
            },
            THROW if newline(t, i + 1) => BAD,
            YIELD if newline(t, i + 1) => YIELD0,
            IMPORT if next == k::LParen => IMPC,
            IMPORT if next == k::Dot => IMPM,
            STATIC if ends_name(next) => name,
            ASYNC => {
                let member = matches!(before, k::LBrace | k::Comma | k::Semi | k::RBrace | k::KwStatic);
                let modifier = next == k::KwFunction
                    || (identish(next) && kind(i + 2) == k::Arrow)
                    || (next == k::LParen && *l.c.add(i + 1) == LPA)
                    || (member && matches!(next, k::Star | k::LBracket))
                    || matches!(next, k::Ident | k::IdentEscaped | k::String | k::StringCooked | k::Number | k::PrivateIdent | k::PrivateIdentEscaped)
                    || (member && next >= 128);
                if modifier && !newline(t, i + 1) { c } else { name }
            }
            VAR if x == k::KwLet && !(identish(next) || matches!(next, k::LBrace | k::LBracket)) => name,
            BREAK | CONTINUE => {
                if identish(next) && !newline(t, i + 1) {
                    *l.c.add(i + 1) = LBL;
                }
                c
            }
            _ => c,
        };
        *l.c.add(i) = new;
    }
}

/// `[key]: value` against `a ? [b] : c`, and `case a: label:` against `a ? b ? c : d : e`. Decides for the colons
/// in `m` whether they close nothing.
#[cold]
#[inline(never)]
unsafe fn colons(kinds: *const u8, i: usize, other: V, mut m: u32) -> V {
    unsafe {
        let mut keep = [0u8; 32];
        sv(keep.as_mut_ptr(), other);
        let kind = |j: usize| *kinds.add(j);
        let is_open = |c: u8| matches!(c, k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked);
        let is_close = |c: u8| matches!(c, k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked);
        while m != 0 {
            let at = m.trailing_zeros() as usize;
            m &= m - 1;
            let colon = i + at;
            let mut j = colon - 1;
            if kind(j) == k::RBracket {
                let mut open = 0i32;
                loop {
                    open += is_close(kind(j)) as i32 - is_open(kind(j)) as i32;
                    if open == 0 || j == 0 {
                        break;
                    }
                    j -= 1;
                }
                if j > 0 && matches!(kind(j - 1), k::LBrace | k::Comma) {
                    keep[at] = 0xFF;
                }
                continue;
            }
            // Behind another colon: a label, unless that one belongs to a conditional.
            let mut pending = 0;
            let mut open = 0i32;
            let mut conditional = false;
            j = colon - 2;
            while j > 0 {
                j -= 1;
                let c = kind(j);
                if is_close(c) {
                    open += 1;
                } else if is_open(c) {
                    open -= 1;
                    if open < 0 {
                        break;
                    }
                } else if open == 0 {
                    match c {
                        k::Colon => pending += 1,
                        k::Question if pending == 0 => {
                            conditional = true;
                            break;
                        }
                        k::Question => pending -= 1,
                        k::Semi | k::KwCase | k::KwDefault | k::Comma => break,
                        _ => {}
                    }
                }
            }
            keep[at] = if conditional { 0 } else { 0xFF };
        }
        ld(keep.as_ptr())
    }
}

/// From raw roles: tokens to look at again, the level of signs, tokens with a right side.
///
/// # Safety
/// As for `classify`.
#[inline(never)]
pub unsafe fn sort(l: L, m: &mut Masks) {
    unsafe {
        const _: () = assert!(ADD | 4 == UNOP && UNOP | 4 == UNOP && KWOP | 4 == KWOP && KWOP == UNOP + 1);
        let words = l.n / 64 + 1;
        for w in 0..words {
            let (mut m_mark, mut m_op) = (0u64, 0u64);
            for half in 0..2 {
                let i = w * 64 + half * 32;
                let r = ld(l.role.add(i));
                // A sign binds tighter than the sum its class stands for.
                let sign = eq(r, b(UNARY));
                let c = or(ld(l.c.add(i)), and(sign, b(4)));
                sv(l.c.add(i), c);
                // `*` and `in` can be other things than operators, `=` and `=>` cannot.
                let o = sub(c, b(EQ));
                let o = or(eq(min(o, b(ARROW - EQ)), o), eq(c, b(COLC)));
                m_op |= (mask(or(o, or(sign, eq(r, b(BIN))))) as u64) << (half * 32);
                m_mark |= (mask(eq(max(r, b(SPECIAL)), r)) as u64) << (half * 32);
            }
            *m.mark.get_unchecked_mut(w) = m_mark;
            *m.op.get_unchecked_mut(w) = m_op;
        }
        // The step behind the last token says whether the input may end there.
        let last = l.n % 64;
        m.mark[words - 1] &= (2u64 << last).wrapping_sub(1);
        m.op[words - 1] &= (1 << last) - 1;
    }
}

/// Links between brackets.
///
/// # Safety
/// As for `classify`.
#[inline(never)]
pub unsafe fn brackets(l: L, m: &mut Masks) {
    unsafe {
        let list = m.list.as_mut_ptr();
        let count = flatten(&m.br[..l.n / 64 + 1], list);
        // The opener of the frame at each depth. Openers write a link to the frame around them, which its closer
        // overwrites; closers leave a slot nobody reads.
        let mut open = [l.n as u32 + 32; 260];
        let open = open.as_mut_ptr();
        for e in 0..count {
            let i = *list.add(e) as usize;
            let d = *l.d.add(i).sub(1) as usize;
            let o = *open.add(d);
            *l.link.add(i) = o;
            *l.link.add(o as usize) = i as u32;
            *open.add(d + 1) = i as u32;
        }
    }
}

/// First token from `j` in the frame at depth `d` whose class is at most `bound`.
#[inline(always)]
pub unsafe fn find(l: L, j: usize, d: u8, bound: u8) -> usize {
    unsafe {
        let same = eq(b(d), ld(l.d.add(j).sub(1)));
        let c = ld(l.c.add(j));
        let m = mask(and(eq(min(c, b(bound)), c), same));
        if likely(m != 0) { j + m.trailing_zeros() as usize } else { far(&{ l }, j, d, bound) }
    }
}
#[cold]
#[inline(never)]
unsafe fn far(l: &L, mut j: usize, d: u8, bound: u8) -> usize {
    unsafe {
        loop {
            let same = eq(b(d), ld(l.d.add(j).sub(1)));
            let c = ld(l.c.add(j));
            let m = mask(and(eq(min(c, b(bound)), c), same));
            if m != 0 {
                return j + m.trailing_zeros() as usize;
            }
            let same = mask(same);
            // Behind the last token of the frame is what that token opens.
            let last = j + 31 - same.leading_zeros() as usize;
            j = if same != 0 && *l.d.add(last) > d { *l.link.add(last) as usize + 1 } else { j + 32 };
        }
    }
}

/// Right sides: up to the next token of the frame that binds no tighter.
///
/// # Safety
/// As for `classify`.
#[inline(never)]
pub unsafe fn operators(l: L, m: &mut Masks) -> Result<(), Stop> {
    unsafe {
        let list = m.list.as_mut_ptr();
        let count = flatten_sparse(&m.op[..l.n / 64 + 1], list);
        let mut bad = false;
        for e in 0..count {
            let i = *list.add(e) as usize;
            let bound = BOUND[*l.c.add(i) as usize];
            let q = find(l, i + 1, *l.d.add(i), bound);
            *l.link.add(i) = q as u32;
            // `=` and `=>` cannot stand behind a tighter operator.
            bad |= bound > COMMA && (*l.c.add(q)).wrapping_sub(EQ) <= ARROW - EQ;
        }
        if bad { Err(Stop(0, "assignment or arrow behind an operator")) } else { Ok(()) }
    }
}

/// The marked tokens with their roles, and what has to be known before right sides are.
///
/// # Safety
/// As for `classify`.
#[inline(never)]
pub unsafe fn unmark(t: &Tape, out: &mut Out, l: L, m: &mut Masks, special: &[(u8, u8)]) -> Result<(), Stop> {
    unsafe {
        let list = m.list.as_mut_ptr();
        let count = flatten_sparse(&m.mark[..l.n / 64 + 1], list);
        let marks = m.marks.as_mut_ptr();
        for e in 0..count {
            let i = *list.add(e) as usize;
            let raw = *l.role.add(i);
            if unlikely(raw == ERROR) {
                return Err(Stop(i, "no such step"));
            }
            let (role, why) = *special.get_unchecked((raw - SPECIAL) as usize);
            *l.role.add(i) = role;
            *marks.add(e) = (i, why);
        }
        m.marks.set_len(count);
        let mut p = P::new(t, out, l);
        for &(i, why) in &m.marks {
            if unlikely(why & LEVEL != 0) {
                p.level(i, why)?;
            }
        }
        Ok(())
    }
}
