//! Plain lists in one go: a few vector operations tell whether a list is plain, so that the only branch asks for the shape of the whole list.
use crate::engine::*;
use crate::simd::*;
use ast_common::kinds::*;
use oxc_ast::ast::FormalParameterKind;

/// Answer of `params_ahead`: they are parameters, but not plain ones.
pub(crate) const LONG: usize = 1;

impl<const LEAVES: bool> Core<LEAVES> {
    /// The closest `)` behind token `open`, or 31 tokens further.
    #[inline(always)]
    unsafe fn closer(&self, open: usize) -> usize {
        open + 1 + (_mm256_movemask_epi8(eq(ld(self.k.add(open + 1)), b(RParen))) as u32 | 1 << 31).trailing_zeros() as usize
    }
    /// Names and commas alone between the bracket at `open` and `closer`, at most 31 tokens: the position of the closer. 0 for any other list.
    #[inline(always)]
    pub(crate) unsafe fn names(&self, open: usize, closer: u8) -> usize {
        let i = open + 1;
        let good = eq(ld(self.k.add(i)), sel(b(Ident), b(Comma), _mm256_set1_epi16(0xFF00u16 as i16)));
        let len = (!(_mm256_movemask_epi8(good) as u32)).trailing_zeros() as usize;
        if len == 32 || self.kind(i + len) != closer { 0 } else { i + len }
    }
    /// The same for the parameters of a function: the position of the parenthesis if they are plain names.
    #[inline(always)]
    pub(crate) unsafe fn plain(&self, open: usize) -> usize {
        self.names(open, RParen)
    }
    /// Writes `FormalParameters` for a plain list from `open` to `e` at `f`, and the parameters in front of `end`, where they start then.
    #[inline(always)]
    pub(crate) unsafe fn plain_params(&self, open: usize, e: usize, kind: u32, f: *mut u8, end: *mut u8) -> *mut u8 {
        let n = (e - open) / 2;
        let items = end.sub(72 * n);
        w64(f, 0, *self.spans.add(open) as u32 as u64 | (*self.spans.add(e) >> 32) << 32);
        w64(f, 8, id(open, 2) as u64 | (kind as u64) << 32);
        w64(f, 16, if n == 0 { 8 } else { items as u64 });
        w64(f, 24, n as u64 | (n as u64) << 32);
        w64(f, 32, self.arena);
        w64(f, 40, 0);
        let mut x = items;
        let mut i = open + 1;
        while i < e {
            parameter(x, *self.spans.add(i), id(i, 3), *self.near(i) >> 16, self.arena);
            x = x.add(72);
            i += 2;
        }
        items
    }
    /// What the parenthesis at `open` starts: the end of plain parameters of an arrow function, or `LONG` for others. 0 if it does not look like
    /// parameters; if it is some all the same, that comes out at `=>`.
    #[inline(always)]
    pub(crate) unsafe fn params_ahead(&mut self, open: usize) -> usize {
        let next = self.info(open + 1) as u8;
        if next == c::RP || next == c::RP | SELF || next == c::COMMA {
            // The closest parenthesis is the end of a plain list, so what follows it tells.
            if self.kind(self.closer(open) + 1) == Arrow {
                let e = self.plain(open);
                if likely(e != 0) {
                    return e;
                }
            } else if next == c::RP {
                return 0;
            }
        }
        if unlikely(matches!(next, c::COMMA | c::EQ) || matches!(next ^ SELF, c::LC | c::LB)) {
            return if self.ts { self.far_ahead::<true>(open) } else { self.far_ahead::<false>(open) };
        }
        // `(a: b`, `()`, `(...a`
        if unlikely(next == c::COLON || matches!(next ^ SELF, c::SPREAD | c::RP) || next == c::QUES && self.is_optional(open + 2)) {
            return LONG;
        }
        0
    }
    /// Whether the `?` at token `i` stands behind the name of a parameter and does not start the middle of a conditional.
    #[inline(always)]
    unsafe fn is_optional(&self, i: usize) -> bool {
        matches!(self.kind(i + 1), Colon | Comma | RParen | Eq)
    }
    /// The parenthesis at `open` is known to open the parameters of an arrow function from now on.
    pub(crate) unsafe fn known(&mut self, open: usize) {
        let list = &mut *self.known;
        if let Err(at) = list.binary_search(&(open as u32)) {
            list.insert(at, open as u32);
        }
        if open >= self.low {
            self.opens_parameters(open);
        }
    }
    pub(crate) unsafe fn opens_parameters(&mut self, open: usize) {
        #[cfg(feature = "checks")]
        self.there(open);
        let w = self.base.cast::<u16>().add(open);
        if *w as u8 == c::LP | SELF {
            *w = (c::KNOWN | SELF) as u16 | 1 << 8;
        }
    }
    /// The token that closes the parenthesis at `open`, or 0 if something is wrong with the brackets. Notes the same for all parentheses in it, so that no token
    /// is looked at again for each of them.
    #[inline(never)]
    pub(crate) unsafe fn closing(&self, open: usize) -> usize {
        let list = &mut *self.parens;
        if list.last().is_some_and(|x| x.open >= open as u32) {
            return match list.binary_search_by_key(&(open as u32), |x| x.open) {
                Ok(at) => list[at].close as usize,
                Err(_) => self.matching(open),
            };
        }
        let first = list.len();
        list.push(Paren { open: open as u32, close: 0, depth: 0, around: 0 });
        // The innermost one that is open, and how many brackets are open in the first one
        let (mut last, mut depth) = (first, 0);
        let mut i = open + 1;
        while i < self.n {
            let (opens, closes) = self.brackets(i);
            let mut m = opens | closes;
            while m != 0 {
                let j = m.trailing_zeros();
                let at = i + j as usize;
                m &= m - 1;
                if opens >> j & 1 != 0 {
                    depth += 1;
                    if self.kind(at) == LParen {
                        list.push(Paren { open: at as u32, close: 0, depth, around: last as u32 });
                        last = list.len() - 1;
                    }
                    continue;
                }
                let x = &mut list[last];
                if x.depth == depth {
                    x.close = at as u32;
                    if last == first {
                        return at;
                    }
                    last = x.around as usize;
                }
                depth -= 1;
            }
            i += 32;
        }
        0
    }
    /// The token that closes the bracket at `open`, or 0 if something is wrong with the brackets.
    #[inline(never)]
    pub(crate) unsafe fn matching(&self, open: usize) -> usize {
        let mut i = open + 1;
        let mut depth = 0usize;
        while i < self.n {
            let (opens, closes) = self.brackets(i);
            let mut m = opens | closes;
            while m != 0 {
                let j = m.trailing_zeros();
                m &= m - 1;
                if opens >> j & 1 != 0 {
                    depth += 1;
                } else if depth == 0 {
                    return i + j as usize;
                } else {
                    depth -= 1;
                }
            }
            i += 32;
        }
        0
    }
    /// The brackets among the 32 tokens from `i` on, as masks of those that open and close.
    #[inline(always)]
    unsafe fn brackets(&self, i: usize) -> (u32, u32) {
        let x = ld(self.k.add(i));
        let is = |k: u8| _mm256_movemask_epi8(eq(x, b(k))) as u32;
        (is(LParen) | is(LBrace) | is(LBracket) | is(TemplateHead), is(RParen) | is(RBrace) | is(RBracket) | is(TemplateTail))
    }
    /// Whether `=>` follows the parenthesis that closes the one at `open`. In TypeScript also whether something not too far away in it is what only
    /// parameters have: a `:` behind a pattern or a name that a parameter starts with, or a `?` with nothing behind it. There is also the `:` of `a ? b : c`, that
    /// in front of a return type, and the one in `<a b:c/>`.
    #[inline(never)]
    unsafe fn far_ahead<const TS: bool>(&self, open: usize) -> usize {
        let mut i = open + 1;
        let mut depth = 0usize;
        let mut questions = 0usize;
        // The last bracket that opened and is not in another one
        let mut bracket = 0usize;
        let far = (open + 200).min(self.n);
        while i < far {
            let (opens, closes) = self.brackets(i);
            let mut m = opens | closes;
            if TS {
                let x = ld(self.k.add(i));
                m |= _mm256_movemask_epi8(or(eq(x, b(Colon)), eq(x, b(Question)))) as u32;
            }
            while m != 0 {
                let j = m.trailing_zeros();
                m &= m - 1;
                if opens >> j & 1 != 0 {
                    if TS && depth == 0 {
                        bracket = i + j as usize;
                    }
                    depth += 1;
                } else if TS && closes >> j & 1 == 0 {
                    let e = i + j as usize;
                    if depth != 0 {
                        continue;
                    }
                    if self.kind(e) == Question {
                        if self.is_optional(e) {
                            return LONG;
                        }
                        questions += 1;
                    } else if questions != 0 {
                        questions -= 1;
                    } else if self.kind(e - 1) != RParen {
                        let start = if matches!(self.kind(e - 1), RBrace | RBracket) { bracket } else { e - 1 };
                        if matches!(self.kind(start - 1), LParen | Comma | Ellipsis) {
                            return LONG;
                        }
                    }
                } else if depth == 0 {
                    let e = i + j as usize;
                    return if self.kind(e) == RParen && self.kind(e + 1) == Arrow { LONG } else { 0 };
                } else {
                    depth -= 1;
                }
            }
            i += 32;
        }
        let e = self.closing(open);
        if e != 0 && self.kind(e + 1) == Arrow { LONG } else { 0 }
    }
}
/// A parenthesis that `Core::closing` has seen: its token and the one that closes it, how deep it stands, and which one in the list is around it.
pub(crate) struct Paren {
    open: u32,
    close: u32,
    depth: u32,
    around: u32,
}
/// A parameter that is a name and nothing else.
#[inline(always)]
pub(crate) unsafe fn parameter(x: *mut u8, span: u64, id: u32, name: u64, arena: u64) {
    w64(x, 0, span);
    w64(x, 8, id as u64 | NO_ACCESS << 40);
    w64(x, 16, 8);
    w64(x, 24, 0);
    w64(x, 32, arena);
    w64(x, 40, t::BIND as u64);
    w64(x, 48, name);
    w64(x, 56, 0);
    w64(x, 64, 0);
}
const _: () = assert!(FormalParameterKind::FormalParameter as u8 == 0);
