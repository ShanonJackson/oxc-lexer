//! Skeleton parser: the same tree as `rd`, without descending.
//!
//! 1. `classes`, `skeleton`: per-token byte lanes in SIMD, among them the bracket depth.
//! 2. `brackets`: every opener finds its closer by searching the depth lane, no stack.
//! 3. `openers`: one table lookup per opener decides what the bracket is; its closer inherits
//!    the state the next token sees.
//! 4. `roles`: with frames known, every other token's role is a function of its neighbours.
//! 5. `extents`: "where does this end" is a search in the depth lane again.
use core::arch::x86_64::*;
use std::hint::cold_path;

use crate::kinds as k;
use crate::roles::*;
use crate::skel_tables::*;
use crate::tape::{Out, Tape};

type V = __m256i;

#[inline(always)]
fn likely(c: bool) -> bool {
    if !c {
        cold_path();
    }
    c
}
#[inline(always)]
fn unlikely(c: bool) -> bool {
    if c {
        cold_path();
    }
    c
}

#[inline(always)]
unsafe fn ld(p: *const u8) -> V {
    unsafe { _mm256_loadu_si256(p.cast()) }
}
#[inline(always)]
unsafe fn sv(p: *mut u8, v: V) {
    unsafe { _mm256_storeu_si256(p.cast(), v) }
}
#[inline(always)]
fn b(x: u8) -> V {
    unsafe { _mm256_set1_epi8(x as i8) }
}
#[inline(always)]
fn eq(a: V, c: V) -> V {
    unsafe { _mm256_cmpeq_epi8(a, c) }
}
/// Signed `a > c`; every lane here stays below 128.
#[inline(always)]
fn gt(a: V, c: V) -> V {
    unsafe { _mm256_cmpgt_epi8(a, c) }
}
#[inline(always)]
fn or(a: V, c: V) -> V {
    unsafe { _mm256_or_si256(a, c) }
}
#[inline(always)]
fn and(a: V, c: V) -> V {
    unsafe { _mm256_and_si256(a, c) }
}
/// `!a & c`
#[inline(always)]
fn andnot(a: V, c: V) -> V {
    unsafe { _mm256_andnot_si256(a, c) }
}
/// `m ? c : a` by the sign bit of each byte of `m`.
#[inline(always)]
fn sel(a: V, c: V, m: V) -> V {
    unsafe { _mm256_blendv_epi8(a, c, m) }
}
#[inline(always)]
fn mask(v: V) -> u32 {
    unsafe { _mm256_movemask_epi8(v) as u32 }
}
/// Any of the bits `m` set in each byte.
#[inline(always)]
fn tst(v: V, m: u8) -> V {
    unsafe { _mm256_xor_si256(eq(and(v, b(m)), _mm256_setzero_si256()), _mm256_set1_epi8(-1)) }
}
#[inline(always)]
unsafe fn row(t: *const u8) -> V {
    unsafe { _mm256_broadcastsi128_si256(_mm_loadu_si128(t.cast())) }
}
#[inline(always)]
fn shuf(t: V, x: V) -> V {
    unsafe { _mm256_shuffle_epi8(t, x) }
}
#[inline(always)]
fn lut16(t: &[u8; 16], x: V) -> V {
    unsafe { shuf(row(t.as_ptr()), x) }
}
#[inline(always)]
fn lut64(t: &[u8; 64], x: V) -> V {
    unsafe {
        let p = t.as_ptr();
        let b4 = _mm256_slli_epi16::<3>(x);
        let b5 = _mm256_slli_epi16::<2>(x);
        let a = sel(shuf(row(p), x), shuf(row(p.add(16)), x), b4);
        let c = sel(shuf(row(p.add(32)), x), shuf(row(p.add(48)), x), b4);
        sel(a, c, b5)
    }
}
#[inline(always)]
fn lut96(t: &[u8; 96], x: V) -> V {
    unsafe {
        let p = t.as_ptr();
        let b4 = _mm256_slli_epi16::<3>(x);
        let b5 = _mm256_slli_epi16::<2>(x);
        let b6 = _mm256_slli_epi16::<1>(x);
        let a = sel(shuf(row(p), x), shuf(row(p.add(16)), x), b4);
        let c = sel(shuf(row(p.add(32)), x), shuf(row(p.add(48)), x), b4);
        let d = sel(shuf(row(p.add(64)), x), shuf(row(p.add(80)), x), b4);
        sel(sel(a, c, b5), d, b6)
    }
}
/// Token kinds use 0..96 and 128..208.
#[inline(always)]
fn lut_kind(t: &[u8; 256], x: V) -> V {
    unsafe {
        let p = t.as_ptr();
        let lo = and(x, b(15));
        let b4 = _mm256_slli_epi16::<3>(x);
        let b5 = _mm256_slli_epi16::<2>(x);
        let b6 = _mm256_slli_epi16::<1>(x);
        macro_rules! r { ($i:expr) => { shuf(row(p.add($i * 16)), lo) }; }
        let a = sel(r!(0), r!(1), b4);
        let c = sel(r!(2), r!(3), b4);
        let d = sel(r!(4), r!(5), b4);
        let low = sel(sel(a, c, b5), d, b6);
        let e = sel(r!(8), r!(9), b4);
        let f = sel(r!(10), r!(11), b4);
        let high = sel(sel(e, f, b5), r!(12), b6);
        sel(low, high, x)
    }
}
/// `v` moved up one token, filled from the block before it.
#[inline(always)]
fn prev1(v: V, before: V) -> V {
    unsafe { _mm256_alignr_epi8::<15>(v, _mm256_permute2x128_si256::<0x21>(before, v)) }
}
/// Running sum of the bytes of `x`, continued from `run` (its last sum in every byte).
#[inline(always)]
fn sum(x: V, run: &mut V) -> V {
    unsafe {
        let x = _mm256_add_epi8(x, _mm256_slli_si256::<1>(x));
        let x = _mm256_add_epi8(x, _mm256_slli_si256::<2>(x));
        let x = _mm256_add_epi8(x, _mm256_slli_si256::<4>(x));
        let x = _mm256_add_epi8(x, _mm256_slli_si256::<8>(x));
        let c = shuf(_mm256_permute2x128_si256::<0x08>(x, x), b(15));
        let x = _mm256_add_epi8(_mm256_add_epi8(x, c), *run);
        *run = shuf(_mm256_permute4x64_epi64::<0xFF>(x), b(7));
        x
    }
}

/// Tokens before position 0 and after the last one that the lanes may be read at.
const FRONT: usize = 64;
const BACK: usize = 160;
/// Deeper files go to the fallback: depths are bytes.
const MAX_DEPTH: u8 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// Not handled here (or not valid): the recursive descent parser decides.
    Fallback(u32, &'static str),
}

#[derive(Default)]
pub struct Skel {
    c0: Vec<u8>,
    c: Vec<u8>,
    lv: Vec<u8>,
    s: Vec<u8>,
    key: Vec<u8>,
    val: Vec<u8>,
    cc: Vec<u8>,
    m_open: Vec<u64>,
    m_ev: Vec<u64>,
    m_mu: Vec<u64>,
    m_op: Vec<u64>,
    m_kw: Vec<u64>,
    patch: Vec<u32>,
    pub cap: usize,
}

struct L {
    k: *const u8,
    c0: *mut u8,
    c: *mut u8,
    lv: *mut u8,
    s: *mut u8,
    key: *mut u8,
    val: *mut u8,
    cc: *mut u8,
    role: *mut u8,
    link: *mut u32,
    n: usize,
}

macro_rules! at { ($p:expr, $i:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) } } }; }
macro_rules! put { ($p:expr, $i:expr, $v:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) = $v } } }; }

impl Skel {
    pub fn reserve(&mut self, n: usize) {
        if n <= self.cap && self.cap != 0 {
            return;
        }
        let len = n + FRONT + BACK;
        for v in [&mut self.c0, &mut self.c, &mut self.lv, &mut self.s, &mut self.key, &mut self.val, &mut self.cc] {
            v.clear();
            v.resize(len, 0);
        }
        for v in [&mut self.m_open, &mut self.m_ev, &mut self.m_mu, &mut self.m_op, &mut self.m_kw] {
            v.clear();
            v.resize(n / 64 + 4, 0);
        }
        self.cap = n;
    }

    pub fn depth_lane(&self) -> &[u8] {
        &self.s[FRONT..]
    }

    fn lanes(&mut self, t: &Tape, out: &mut Out) -> L {
        assert!(t.kinds.len() >= t.n + 8 && out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        unsafe {
            L {
                k: t.padded_kinds(),
                c0: self.c0.as_mut_ptr().add(FRONT),
                c: self.c.as_mut_ptr().add(FRONT),
                lv: self.lv.as_mut_ptr().add(FRONT),
                s: self.s.as_mut_ptr().add(FRONT),
                key: self.key.as_mut_ptr().add(FRONT),
                val: self.val.as_mut_ptr().add(FRONT),
                cc: self.cc.as_mut_ptr().add(FRONT),
                role: out.role.as_mut_ptr(),
                link: out.link.as_mut_ptr(),
                n: t.n,
            }
        }
    }

    /// `parse`, calling `mark` after every pass.
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        self.reserve(t.n);
        self.patch.clear();
        let l = self.lanes(t, out);
        unsafe {
            mark(0);
            self.classes(&l);
            mark(1);
            self.skeleton(&l)?;
            mark(2);
            self.brackets(&l);
            mark(3);
            self.openers(&l, t)?;
            mark(4);
            self.roles(&l, t)?;
            mark(5);
            self.extents(&l);
            mark(6);
            self.structure(&l)?;
            mark(7);
            self.patches(t, out)?;
            mark(8);
            Ok(())
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.reserve(t.n);
        self.patch.clear();
        let l = self.lanes(t, out);
        unsafe {
            self.classes(&l);
            self.skeleton(&l)?;
            self.brackets(&l);
            self.openers(&l, t)?;
            self.roles(&l, t)?;
            self.extents(&l);
            self.structure(&l)?;
            self.patches(t, out)
        }
    }

    /// Kind to class, with the corrections that only need the kinds next door.
    #[inline(never)]
    pub unsafe fn classes(&mut self, l: &L) {
        unsafe {
            let mut i = 0;
            while i <= l.n {
                let x = ld(l.k.add(i));
                let before = ld(l.k.add(i).sub(1));
                let after = ld(l.k.add(i + 1));
                let mut c = lut_kind(&KC, x);
                // Keywords are names after a dot and as keys (`{default: 1}` may be a switch clause).
                let dot = or(eq(before, b(k::Dot)), eq(before, b(k::OptionalChain)));
                let lead = or(eq(before, b(k::Comma)), andnot(eq(x, b(k::KwDefault)), eq(before, b(k::LBrace))));
                let name = or(dot, and(lead, eq(after, b(k::Colon))));
                c = sel(c, b(cls::ID), and(x, name));
                c = sel(c, b(cls::FNG), and(eq(x, b(k::KwFunction)), eq(after, b(k::Star))));
                sv(l.c0.add(i), c);
                let let_ = eq(x, b(k::KwLet));
                let usual = or(eq(after, b(k::Ident)), or(eq(after, b(k::LBrace)), eq(after, b(k::LBracket))));
                let mut odd = mask(andnot(usual, let_));
                if unlikely(odd != 0) {
                    while odd != 0 {
                        let j = i + odd.trailing_zeros() as usize;
                        odd &= odd - 1;
                        let a = at!(l.k, j + 1);
                        if !(a == k::IdentEscaped || matches!(a, k::KwStatic | k::KwAsync | k::KwAwait | k::KwOf | k::KwFrom | k::KwAs | k::KwYield)) {
                            put!(l.c0, j, cls::ID);
                        }
                    }
                }
                i += 32;
            }
        }
    }

    /// Depth, left states, boundaries. Depth counts `? :` and `case :` as brackets.
    #[inline(never)]
    pub unsafe fn skeleton(&mut self, l: &L) -> Result<(), Stop> {
        unsafe {
            put!(l.c0.sub(1), 0, cls::SEMI);
            put!(l.c.sub(1), 0, cls::SEMI);
            put!(l.val.sub(1), 0, st::SEMI);
            put!(l.val.sub(2), 0, st::SEMI);
            let mut run = _mm256_setzero_si256();
            let mut deepest = run;
            let mut val_before = b(st::SEMI);
            let mut i = 0;
            let mut w = 0;
            while i <= l.n {
                let mut m_open = 0u64;
                let mut m_ev = 0u64;
                for half in 0..2 {
                    let i = i + half * 32;
                    let c = ld(l.c0.add(i));
                    let p = ld(l.c0.add(i).sub(1));
                    let vn = lut96(&VALN, p);
                    let is_name = eq(and(c, b(0xFC)), b(cls::ID));
                    let v = sel(lut96(&VALC, c), vn, is_name);
                    let unary = andnot(or(eq(vn, b(st::N1)), eq(p, b(cls::INCDEC))), eq(c, b(cls::ADD)));
                    let c = sel(c, b(cls::UNOP), unary);
                    let vp = prev1(v, val_before);
                    val_before = v;
                    // The colon of a key, a label or `default` closes nothing.
                    let colon = eq(c, b(cls::COLON));
                    let free = or(eq(or(vp, b(1)), b(st::N2)), eq(p, b(cls::DEFAULT)));
                    let mut closing = andnot(free, colon);
                    // `[key]:` and `case a: label:` need a look further back.
                    let odd = mask(and(closing, or(eq(p, b(cls::RB)), eq(ld(l.c0.add(i).sub(2)), b(cls::COLON)))));
                    if unlikely(odd != 0) {
                        closing = and(closing, self.colons(l, i, odd));
                    }
                    let open = or(eq(and(c, b(0xFC)), b(cls::LP)), or(eq(c, b(cls::QUES)), eq(c, b(cls::CASE))));
                    let close = or(eq(and(_mm256_sub_epi8(c, b(1)), b(0xFC)), _mm256_setzero_si256()), closing);
                    let delta = _mm256_sub_epi8(close, open);
                    let s = sum(delta, &mut run);
                    deepest = _mm256_max_epu8(deepest, s);
                    let key = or(or(_mm256_sub_epi8(s, delta), gt(c, b(cls::COMMA))), andnot(closing, colon));
                    sv(l.s.add(i), s);
                    sv(l.key.add(i), key);
                    sv(l.c.add(i), c);
                    sv(l.lv.add(i), c);
                    sv(l.val.add(i), v);
                    sv(l.cc.add(i), _mm256_setzero_si256());
                    sv(l.role.add(i), _mm256_setzero_si256());
                    let ev = or(open, and(gt(c, b(cls::CASE)), gt(b(cls::ID), c)));
                    m_open |= (mask(open) as u64) << (half * 32);
                    m_ev |= (mask(ev) as u64) << (half * 32);
                }
                *self.m_open.get_unchecked_mut(w) = m_open;
                *self.m_ev.get_unchecked_mut(w) = m_ev;
                w += 1;
                i += 64;
            }
            if mask(gt(b(MAX_DEPTH), deepest)) != !0 || at!(l.s, l.n - 1) != 0 {
                return Err(Stop::Fallback(0, "brackets"));
            }
            // Reads past the end find depth 0, a boundary, and no token.
            for j in 0..96 {
                put!(l.s, l.n + j, 0);
                put!(l.key, l.n + j, 0);
                put!(l.lv, l.n + j, 0);
                put!(l.c, l.n + j, 0);
            }
            // The masks must not name anything past the end.
            let last = l.n / 64;
            let keep = (1u64 << (l.n % 64)) - 1;
            self.m_open[last] &= keep;
            self.m_ev[last] &= keep;
            Ok(())
        }
    }

    /// `[key]: value` against `a ? [b] : c`, `case a: label:` against `a ? b ? c : d : e`.
    /// Returns zero bytes at colons that close nothing.
    #[cold]
    #[inline(never)]
    unsafe fn colons(&self, l: &L, i: usize, mut m: u32) -> V {
        unsafe {
            let mut keep = [0xFFu8; 32];
            while m != 0 {
                let at = m.trailing_zeros() as usize;
                m &= m - 1;
                // Walks left over whole brackets; `stop` sees every token at this level.
                let back = |mut j: usize, stop: &mut dyn FnMut(u8) -> bool| -> usize {
                    let mut open = 0i32;
                    loop {
                        let c = *l.c0.offset(j as isize);
                        if (cls::RP..=cls::TT).contains(&c) {
                            open += 1;
                        } else if (cls::LP..=cls::TH).contains(&c) {
                            open -= 1;
                            if open <= 0 {
                                return j;
                            }
                        } else if open == 0 && stop(c) {
                            return j;
                        }
                        if j == 0 {
                            return 0;
                        }
                        j -= 1;
                    }
                };
                let colon = i + at;
                if at!(l.c0, colon - 1) == cls::RB {
                    let j = back(colon - 1, &mut |_| false);
                    if matches!(*l.c0.add(j).sub(1), cls::LC | cls::COMMA) {
                        keep[at] = 0;
                    }
                } else if (at!(l.c0, colon - 1) & 0xFC) == cls::ID {
                    // Is the colon before the name one of a conditional?
                    let mut pending = 0;
                    let mut conditional = false;
                    let mut j = colon - 3;
                    loop {
                        j = back(j, &mut |c| match c {
                            cls::COLON => {
                                pending += 1;
                                false
                            }
                            cls::QUES if pending == 0 => {
                                conditional = true;
                                true
                            }
                            cls::QUES => {
                                pending -= 1;
                                false
                            }
                            cls::SEMI | cls::CASE | cls::DEFAULT | cls::COMMA | cls::EOF => true,
                            _ => false,
                        });
                        // `back` also stops at the opener of a bracket it walked over.
                        let c = at!(l.c0, j);
                        if j == 0 || conditional || matches!(c, cls::SEMI | cls::CASE | cls::DEFAULT | cls::COMMA | cls::EOF) {
                            break;
                        }
                        // An opener: the frame's own if nothing closed it on the way.
                        let mut open = 0i32;
                        for q in j + 1..colon {
                            let c = at!(l.c0, q);
                            open += (cls::LP..=cls::TH).contains(&c) as i32 - (cls::RP..=cls::TT).contains(&c) as i32;
                        }
                        if open >= 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if !conditional {
                        keep[at] = 0;
                    }
                }
            }
            ld(keep.as_ptr())
        }
    }

    /// First token from `j` on whose lane byte is `d`.
    #[inline(never)]
    unsafe fn far(lane: *const u8, mut j: usize, d: u8) -> usize {
        unsafe {
            loop {
                let m = mask(eq(b(d), ld(lane.add(j))));
                if m != 0 {
                    return j + m.trailing_zeros() as usize;
                }
                j += 32;
            }
        }
    }

    #[inline(always)]
    unsafe fn find(lane: *const u8, j: usize, d: u8) -> usize {
        unsafe {
            let m = mask(eq(b(d), ld(lane.add(j))));
            if likely(m != 0) { j + m.trailing_zeros() as usize } else { Self::far(lane, j + 32, d) }
        }
    }

    /// An opener's closer is the first token after it that brings the depth back.
    #[inline(never)]
    pub unsafe fn brackets(&mut self, l: &L) {
        unsafe {
            for (w, &m) in self.m_open.iter().take(l.n / 64 + 1).enumerate() {
                let mut m = m;
                while m != 0 {
                    let i = w * 64 + m.trailing_zeros() as usize;
                    m &= m - 1;
                    let q = Self::find(l.s, i + 1, *l.s.add(i).sub(1));
                    put!(l.link, i, q as u32);
                    put!(l.link, q, i as u32);
                }
            }
        }
    }

    #[inline(never)]
    pub unsafe fn openers(&mut self, l: &L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let table = T.as_ptr();
            let mut ctxs = [0u8; 256];
            let mut frames = [0u32; 256];
            ctxs[0] = cx::STMT;
            for w in 0..l.n / 64 + 1 {
                let mut m = *self.m_ev.get_unchecked(w);
                while m != 0 {
                    let i = w * 64 + m.trailing_zeros() as usize;
                    m &= m - 1;
                    let c = at!(l.c, i);
                    // A function hands its state to the token before its parameters.
                    let q = if c == cls::FN { i + (at!(l.c, i + 1) != cls::LP) as usize } else { at!(l.link, i) as usize };
                    let d = *l.s.add(i).sub(1) as usize;
                    let ctx = ctxs[d];
                    let p = *l.val.add(i).sub(1);
                    let la = LA[at!(l.c, q + 1) as usize];
                    let idx = (KI[c as usize] as usize) << 12 | (la as usize) << 10 | (ctx as usize) << 6 | p as usize;
                    let mut o = at!(table, idx);
                    if unlikely(o >= op::RARE) {
                        cold_path();
                        if o == op::R_KW {
                            self.keyword(l, t, i, d, ctx, &frames)?;
                            continue;
                        }
                        o = self.rare(l, t, i, q, o, d, ctx)?;
                    }
                    let [role, child, after, _] = OPEN[o as usize];
                    let child = if c == cls::FN { ctx } else { child };
                    put!(l.role, i, role);
                    put!(l.val, q, after);
                    ctxs[d + 1] = child;
                    frames[d + 1] = i as u32;
                    // Differences, so that a running sum gives every token its context.
                    let step = child.wrapping_sub(ctx);
                    if c != cls::FN {
                        put!(l.cc, i, step);
                        put!(l.cc, q, step.wrapping_neg());
                    }
                }
            }
            Ok(())
        }
    }

    fn newline(t: &Tape, i: usize) -> bool {
        if i == 0 {
            return true;
        }
        let a = t.spans[i - 1].end as usize;
        let e = t.spans[i].start as usize;
        let s = &t.src[a..e];
        s.iter().enumerate().any(|(j, &c)| {
            c == b'\n' || c == b'\r' || (c == 0xE2 && s.get(j + 1) == Some(&0x80) && matches!(s.get(j + 2), Some(0xA8 | 0xA9)))
        })
    }

    /// Whether a member can start right of a token that leaves state `p`.
    fn member_start(ctx: u8, p: u8) -> bool {
        if ctx == cx::CLASS {
            matches!(p, st::OPEN | st::SEMI | st::STMT | st::MEMBER | st::STATIC | st::ASYNC | st::VALUE | st::N1 | st::N2 | st::KEYEND)
        } else {
            matches!(p, st::OPEN | st::COMMA | st::ASYNC) || (ctx == cx::OBJECT && matches!(p, st::N1 | st::N2))
        }
    }

    fn statement_start(ctx: u8, p: u8) -> bool {
        (ctx == cx::STMT || ctx == cx::SWITCH)
            && matches!(
                p,
                st::OPEN | st::SEMI | st::STMT | st::COLON | st::EXPORT | st::EXPDEF | st::VALUE | st::N1 | st::N2 | st::DWEND | st::ARROWEND
            )
    }

    /// The opener table asked for a look around.
    #[inline(never)]
    unsafe fn rare(&mut self, l: &L, t: &Tape, i: usize, q: usize, o: u8, d: usize, ctx: u8) -> Result<u8, Stop> {
        unsafe {
            match o {
                op::R_CLASS => {
                    // `class A extends b.c(d) {`
                    let mut j = i - 1;
                    for _ in 0..64 {
                        let c = at!(l.c, j);
                        match c {
                            cls::CLASS => {
                                let decl = Self::statement_start(ctx, *l.val.add(j).sub(1));
                                put!(l.role, j, if decl { CLASS_DECL } else { CLASS_EXPR });
                                put!(l.link, j, q as u32 + 1);
                                return Ok(if decl { op::CLASS_D } else { op::CLASS_E });
                            }
                            cls::EXTENDS => put!(l.link, j, i as u32),
                            cls::RP | cls::RB | cls::RC | cls::TT => j = at!(l.link, j) as usize,
                            cls::SEMI | cls::LP | cls::LB | cls::LC | cls::TH | cls::EOF => break,
                            _ => {}
                        }
                        if j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if Self::newline(t, i) && (ctx == cx::STMT || ctx == cx::SWITCH) {
                        return Ok(op::BLOCK);
                    }
                    Err(Stop::Fallback(i as u32, "brace after a value"))
                }
                op::R_COMMA => {
                    // `var a, [b] = c` against `a, [b] = c`
                    let mut j = i - 1;
                    let array = at!(l.c, i) == cls::LB;
                    loop {
                        match at!(l.c, j) {
                            cls::VAR => return Ok(if array { op::ARRBIND } else { op::OBJBIND }),
                            cls::RP | cls::RB | cls::RC | cls::TT => j = at!(l.link, j) as usize,
                            cls::SEMI | cls::LP | cls::LB | cls::LC | cls::EOF | cls::ELSE | cls::DO | cls::RETURN | cls::IF => break,
                            _ => {}
                        }
                        if j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    self.patch.push(i as u32);
                    Ok(if array { op::ARRTGT } else { op::OBJTGT })
                }
                op::R_TGT_ARR => {
                    self.patch.push(i as u32);
                    Ok(op::ARRTGT)
                }
                op::R_TGT_OBJ => {
                    self.patch.push(i as u32);
                    Ok(op::OBJTGT)
                }
                op::R_NSTAR => {
                    // `*name(` in an object or class: a generator method or a product
                    if Self::member_start(ctx, *l.val.add(i).sub(3)) {
                        put!(l.role, i - 2, METHOD_STAR);
                        put!(l.val, i - 2, st::MSTAR);
                        return Ok(op::PARAMS_M);
                    }
                    Ok(op::CALL)
                }
                op::R_STAR => {
                    if Self::member_start(ctx, *l.val.add(i).sub(2)) {
                        put!(l.role, i - 1, METHOD_STAR);
                        put!(l.val, i - 1, st::MSTAR);
                        return Ok(op::COMPUTED);
                    }
                    Ok(op::ARRAY)
                }
                op::R_GETSET => {
                    // `get [key]() {`
                    let text = t.text(i - 1);
                    if text != "get" && text != "set" {
                        return Err(Stop::Fallback(i as u32, "bracket after a member name"));
                    }
                    put!(l.role, i - 1, if text == "get" { GET } else { SET });
                    Ok(op::COMPUTED)
                }
                op::R_KWNAME => {
                    // `delete(key) {` in a class or object
                    if at!(l.k, i - 1) >= 128 && Self::member_start(ctx, *l.val.add(i).sub(2)) {
                        put!(l.c, i - 1, cls::ID);
                        put!(l.lv, i - 1, cls::ID);
                        put!(l.role, i - 1, KEY);
                        return Ok(op::PARAMS_M);
                    }
                    let la = LA[at!(l.c, q + 1) as usize];
                    let o = open_role(0, la, cx::LIST, *l.val.add(i).sub(1));
                    if o >= op::RARE { Err(Stop::Fallback(i as u32, "keyword before a parenthesis")) } else { Ok(o) }
                }
                op::R_FORHEAD => {
                    let mut j = i + 1;
                    if at!(l.c, j) == cls::VAR {
                        j += 1;
                        j = if (cls::LP..=cls::TH).contains(&at!(l.c, j)) { at!(l.link, j) as usize + 1 } else { j + 1 };
                    } else {
                        // `a.b[c] of`: stop at anything a target cannot contain
                        loop {
                            match at!(l.c, j) {
                                cls::LB | cls::LC | cls::LP => j = at!(l.link, j) as usize + 1,
                                cls::ID if j > i + 1 && at!(l.k, j) == k::KwOf && !matches!(at!(l.c, j - 1), cls::DOT | cls::QDOT) => break,
                                cls::ID | cls::DOT | cls::PRIV | cls::THIS | cls::SUPER => j += 1,
                                _ => break,
                            }
                        }
                    }
                    let of = at!(l.k, j) == k::KwOf && at!(l.c, j) == cls::ID;
                    if of || at!(l.c, j) == cls::IN {
                        put!(l.role, j, if of { FOR_OF } else { FOR_IN });
                        put!(l.val, j, st::EXPR);
                        // From here on a separator that ends whatever is left of it.
                        put!(l.c, j, cls::EOF);
                        put!(l.link, j, q as u32);
                        put!(l.lv, j, 0);
                        put!(l.key, j, at!(l.s, j));
                        if (cls::LB..=cls::LC).contains(&at!(l.c, i + 1)) && at!(l.link, i + 1) as usize + 1 == j {
                            put!(l.val, i, st::TGTHEAD);
                        }
                    }
                    Ok(op::FORHEAD)
                }
                _ => {
                    let _ = d;
                    Err(Stop::Fallback(i as u32, "opener"))
                }
            }
        }
    }

    /// Contextual and rare keywords, visited in token order between the openers.
    #[inline(never)]
    unsafe fn keyword(&mut self, l: &L, t: &Tape, i: usize, d: usize, ctx: u8, frames: &[u32; 256]) -> Result<(), Stop> {
        unsafe {
            let next = at!(l.c, i + 1);
            let before = *l.val.add(i).sub(1);
            let as_name = |l: &L| {
                put!(l.c, i, cls::ID);
                put!(l.lv, i, cls::ID);
                put!(l.val, i, VALN[*l.c.add(i).sub(1) as usize]);
            };
            match at!(l.c, i) {
                cls::FNG => {
                    let decl = Self::statement_start(ctx, before);
                    let state = if decl { st::FND } else { st::FNE };
                    put!(l.role, i, if decl { FN_DECL } else { FN_EXPR });
                    put!(l.role, i + 1, FN_STAR);
                    put!(l.val, i + 1, state);
                    if at!(l.c, i + 2) != cls::LP {
                        put!(l.val, i + 2, state);
                    }
                }
                cls::DO => {
                    let w = if next == cls::LC { at!(l.link, i + 1) as usize + 1 } else { Self::skip_statement(l, i + 1, 0) };
                    if at!(l.c, w) != cls::WHILE {
                        return Err(Stop::Fallback(w as u32, "do without while"));
                    }
                    put!(l.role, w, DO_WHILE);
                    put!(l.val, w, st::DWKW);
                }
                cls::ASYNC => {
                    let line = Self::newline(t, i + 1);
                    let member = matches!(ctx, cx::OBJECT | cx::CLASS) && Self::member_start(ctx, before);
                    if !line && (next == cls::FN || next == cls::FNG) {
                        put!(l.role, i, ASYNC);
                        put!(l.val, i, before);
                    } else if !line && next == cls::ID && at!(l.c, i + 2) == cls::ARROW {
                        put!(l.role, i, ASYNC);
                        put!(l.val, i, st::EXPR);
                    } else if !line && !member && next == cls::LP && at!(l.c, at!(l.link, i + 1) as usize + 1) == cls::ARROW {
                        put!(l.role, i, ASYNC);
                    } else if member && !line && !matches!(next, cls::LP | cls::EQ | cls::SEMI | cls::RC | cls::COMMA | cls::COLON) {
                        put!(l.role, i, ASYNC);
                    } else {
                        as_name(l);
                    }
                }
                cls::STATIC => {
                    if ctx == cx::CLASS
                        && Self::member_start(ctx, before)
                        && !matches!(next, cls::LP | cls::EQ | cls::SEMI | cls::RC | cls::COMMA | cls::COLON)
                    {
                        put!(l.role, i, STATIC);
                    } else {
                        as_name(l);
                    }
                }
                cls::IMPORT => match next {
                    cls::LP => {
                        put!(l.role, i, IMPORT_CALL);
                        put!(l.val, i, st::VALUE);
                    }
                    cls::DOT => {
                        put!(l.role, i, META);
                        put!(l.val, i, st::VALUE);
                    }
                    _ => self.patch.push(i as u32),
                },
                cls::EXPORT => {
                    if next == cls::DEFAULT {
                        put!(l.role, i + 1, EXPORT_DEFAULT);
                    } else if matches!(next, cls::LC | cls::STAR) {
                        self.patch.push(i as u32);
                    }
                }
                cls::AWAIT => {
                    if *l.c.add(i).sub(1) == cls::FOR {
                        put!(l.role, i, FOR_AWAIT);
                        put!(l.val, i, st::FORKW);
                    } else if !(t.module || Self::inside(l, i, d, frames, cls::ASYNC)) {
                        return Err(Stop::Fallback(i as u32, "await as a name"));
                    }
                }
                cls::YIELD => {
                    if !Self::inside(l, i, d, frames, cls::STAR) {
                        return Err(Stop::Fallback(i as u32, "yield as a name"));
                    }
                    if next == cls::STAR {
                        put!(l.role, i + 1, YIELD_STAR);
                        put!(l.val, i + 1, st::EXPR);
                    }
                }
                _ => return Err(Stop::Fallback(i as u32, "keyword")),
            }
            Ok(())
        }
    }

    /// End of the statement at `j`, before any roles are known. Only for `do` without braces.
    unsafe fn skip_statement(l: &L, mut j: usize, nested: usize) -> usize {
        unsafe {
            if nested > 50 {
                return l.n;
            }
            let link = |j: usize| at!(l.link, j) as usize;
            match at!(l.c, j) {
                cls::LC => link(j) + 1,
                cls::IF => {
                    let e = Self::skip_statement(l, link(j + 1) + 1, nested + 1);
                    if at!(l.c, e) == cls::ELSE { Self::skip_statement(l, e + 1, nested + 1) } else { e }
                }
                cls::FOR | cls::WHILE | cls::WITH => {
                    let open = j + 1 + (at!(l.c, j + 1) == cls::AWAIT) as usize;
                    Self::skip_statement(l, link(open) + 1, nested + 1)
                }
                cls::SWITCH => link(link(j + 1) + 1) + 1,
                cls::TRY => {
                    let mut e = link(j + 1) + 1;
                    if at!(l.c, e) == cls::CATCH {
                        e = if at!(l.c, e + 1) == cls::LP { link(link(e + 1) + 1) + 1 } else { link(e + 1) + 1 };
                    }
                    if at!(l.c, e) == cls::FINALLY { link(e + 1) + 1 } else { e }
                }
                cls::DO => {
                    let w = Self::skip_statement(l, j + 1, nested + 1);
                    let e = link(w + 1) + 1;
                    e + (at!(l.c, e) == cls::SEMI) as usize
                }
                _ => loop {
                    match at!(l.c, j) {
                        cls::SEMI => return j + 1,
                        cls::EOF | cls::RC | cls::WHILE => return j,
                        cls::LP..=cls::TH => j = link(j) + 1,
                        _ => j += 1,
                    }
                },
            }
        }
    }

    /// Whether the function around token `i` is async (`mark` = `ASYNC`) or a generator (`STAR`).
    unsafe fn inside(l: &L, i: usize, d: usize, frames: &[u32; 256], mark: u8) -> bool {
        unsafe {
            let is_mark = |j: usize| at!(l.c, j) == mark || (mark == cls::STAR && at!(l.c, j) == cls::STAR);
            // An arrow without braces shares the frame.
            let arrow = |a: usize| -> bool {
                let head = if at!(l.c, a - 1) == cls::RP { at!(l.link, a - 1) as usize } else { a - 1 };
                head > 0 && is_mark(head - 1)
            };
            let mut at = i;
            for depth in (0..=d).rev() {
                let frame = if depth == 0 { usize::MAX } else { frames[depth] as usize };
                let mut j = at;
                while j > 0 && j - 1 != frame {
                    j -= 1;
                    match at!(l.c, j) {
                        cls::RP | cls::RB | cls::RC | cls::TT => j = at!(l.link, j) as usize,
                        cls::ARROW => return arrow(j),
                        cls::SEMI | cls::COMMA => break,
                        _ => {}
                    }
                }
                if depth == 0 {
                    return false;
                }
                let r = at!(l.role, frame);
                if r == FNBODY {
                    if at!(l.c, frame - 1) == cls::ARROW {
                        return arrow(frame - 1);
                    }
                    let params = at!(l.link, frame - 1) as usize;
                    // `async function* name(`, `async *[key](`, `static async name(`
                    let mut j = params - 1;
                    if at!(l.c, j) == cls::RB {
                        j = at!(l.link, j) as usize - 1;
                    } else if !matches!(at!(l.c, j), cls::STAR | cls::FN | cls::FNG) {
                        j -= 1;
                    }
                    for _ in 0..3 {
                        if is_mark(j) {
                            return true;
                        }
                        if !matches!(at!(l.c, j), cls::STAR | cls::FN | cls::FNG) || j == 0 {
                            return false;
                        }
                        j -= 1;
                    }
                    return false;
                }
                if matches!(r, PARAMS | ARROW_PARAMS | CLASS_BODY | STATIC_BLOCK) {
                    return false;
                }
                at = frame;
            }
            false
        }
    }

    /// Everything that is not a bracket, 32 tokens at a time.
    #[inline(never)]
    pub unsafe fn roles(&mut self, l: &L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let mut run = b(cx::STMT);
            let mut side_before = _mm256_setzero_si256();
            let mut i = 0;
            let mut w = 0;
            while i <= l.n {
                let mut m_mu = 0u64;
                let mut m_op = 0u64;
                let mut m_kw = 0u64;
                for half in 0..2 {
                    let i = i + half * 32;
                    let c = ld(l.c.add(i));
                    let cp = ld(l.c.add(i).sub(1));
                    let cn = ld(l.c.add(i + 1));
                    let p = ld(l.val.add(i).sub(1));
                    let ctx = sum(ld(l.cc.add(i)), &mut run);
                    let fixed = ld(l.role.add(i));
                    let mut r = lut96(&R0, c);

                    let side = lut64(&PS, p);
                    let frame = lut16(&PC, ctx);
                    let at = and(side, frame);
                    let name = eq(and(c, b(0xFC)), b(cls::ID));
                    let colon_next = eq(cn, b(cls::COLON));

                    // Names
                    let bind = or(tst(at, pos::BND1 | pos::BND2 | pos::BND3), eq(cn, b(cls::ARROW)));
                    let mut nr = sel(r, b(BIND), bind);
                    nr = sel(nr, b(KEY), tst(at, pos::KEYP | pos::KEYC | pos::KEYM));
                    let alone = andnot(colon_next, gt(b(cls::ASOP), cn));
                    let short = _mm256_sub_epi8(b(SHORT), eq(ctx, b(cx::OBJBIND)));
                    nr = sel(nr, short, and(tst(at, pos::KEYP), alone));
                    nr = sel(nr, b(NAME), tst(at, pos::NAM));
                    nr = sel(nr, b(LABEL), or(and(tst(at, pos::LBL), colon_next), eq(p, b(st::BRK))));
                    r = sel(r, nr, name);

                    // Operators whose meaning depends on an operand to the left
                    let props = lut64(&PP, p);
                    let operand = tst(props, 1);
                    r = sel(r, b(PREFIX), andnot(operand, eq(c, b(cls::INCDEC))));
                    r = sel(r, b(TAGGED), and(operand, eq(c, b(cls::TPL))));

                    // Separators, by frame
                    r = sel(r, lut16(&COMMA_ROLE, ctx), eq(c, b(cls::COMMA)));
                    r = sel(r, lut16(&SPREAD_ROLE, ctx), eq(c, b(cls::SPREAD)));
                    let semi = sel(lut16(&SEMI_ROLE, ctx), b(EMPTY), andnot(eq(ctx, b(cx::FORHEAD)), tst(props, 2)));
                    r = sel(r, semi, eq(c, b(cls::SEMI)));
                    let v = ld(l.val.add(i));
                    let mut colon = sel(b(COND_C), lut16(&COLON_ROLE, ctx), eq(v, b(st::COLON)));
                    colon = sel(colon, b(CASE_COLON), or(eq(v, b(st::STMT)), and(eq(cp, b(cls::DEFAULT)), eq(ctx, b(cx::SWITCH)))));
                    r = sel(r, colon, eq(c, b(cls::COLON)));

                    // `=`: what the name to its left was decides
                    let left = and(prev1(side, side_before), frame);
                    side_before = side;
                    let left_name = eq(and(cp, b(0xFC)), b(cls::ID));
                    let declares = or(
                        and(left_name, tst(left, pos::KEYP | pos::KEYC | pos::BND1 | pos::BND2 | pos::BND3)),
                        or(eq(p, b(st::BINDEND)), eq(p, b(st::KEYEND))),
                    );
                    r = sel(r, lut16(&INIT_ROLE, ctx), and(declares, eq(c, b(cls::EQ))));

                    // Whatever the opener loop decided stands.
                    let open = eq(fixed, _mm256_setzero_si256());
                    let r = or(fixed, and(r, open));
                    sv(l.role.add(i), r);

                    // Two operands in a row: a statement ended without a semicolon, or a modifier.
                    let mut gap = mask(and(lut96(&START, c), props).shl5());
                    let inc = eq(c, b(cls::INCDEC));
                    gap |= mask(and(inc, operand));
                    gap |= mask(and(eq(c, b(cls::ADD)), tst(props, 2)));
                    gap |= mask(and(eq(cp, b(cls::INCDEC)), tst(lut96(&START, c), 4)));
                    if unlikely(gap != 0) {
                        self.gaps(l, t, i, gap)?;
                    }

                    let users = or(and(gt(c, b(cls::SEMI)), gt(b(cls::QUES), c)), or(eq(c, b(cls::SPREAD)), eq(c, b(cls::YIELD))));
                    let jumps = or(and(gt(c, b(cls::WHILE)), gt(b(cls::TRY), c)), eq(c, b(cls::DEBUGGER)));
                    let ops = or(and(gt(c, b(cls::QUES)), gt(b(cls::SPREAD), c)), or(or(eq(c, b(cls::UNOP)), eq(c, b(cls::AWAIT))), or(eq(r, b(PREFIX)), jumps)));
                    let kws = or(
                        or(and(gt(c, b(cls::STATIC)), gt(b(cls::ID), c)), and(gt(c, b(cls::TH)), gt(b(cls::YIELD), c))),
                        andnot(jumps, and(gt(c, b(cls::VAR - 1)), gt(b(cls::CLASS), c))),
                    );
                    let kws = or(kws, eq(r, b(LABEL_COLON)));
                    let kws = or(kws, eq(r, b(ASYNC)));
                    m_mu |= (mask(users) as u64) << (half * 32);
                    m_op |= (mask(ops) as u64) << (half * 32);
                    m_kw |= (mask(kws) as u64) << (half * 32);
                }
                *self.m_mu.get_unchecked_mut(w) = m_mu;
                *self.m_op.get_unchecked_mut(w) = m_op;
                *self.m_kw.get_unchecked_mut(w) = m_kw;
                w += 1;
                i += 64;
            }
            let last = l.n / 64;
            let keep = (1u64 << (l.n % 64)) - 1;
            self.m_mu[last] &= keep;
            self.m_op[last] &= keep;
            self.m_kw[last] &= keep;
            for j in 0..32 {
                put!(l.role, l.n + j, NONE);
            }
            Ok(())
        }
    }

    /// Tokens that start something right after a finished operand.
    #[inline(never)]
    unsafe fn gaps(&mut self, l: &L, t: &Tape, i: usize, mut m: u32) -> Result<(), Stop> {
        unsafe {
            while m != 0 {
                let j = i + m.trailing_zeros() as usize;
                m &= m - 1;
                if j >= l.n {
                    break;
                }
                let c = at!(l.c, j);
                let prev = at!(l.c, j.wrapping_sub(1));
                if c == cls::ADD {
                    // `} -1 !== a && b()`: the class was chosen before `}` was known to end a block
                    put!(l.c, j, cls::UNOP);
                    put!(l.lv, j, cls::UNOP);
                    put!(l.role, j, UNARY);
                    continue;
                }
                if c == cls::INCDEC {
                    if !Self::newline(t, j) {
                        continue;
                    }
                    put!(l.role, j, PREFIX);
                } else if prev == cls::INCDEC && at!(l.role, j - 1) == PREFIX {
                    continue;
                } else if prev == cls::ID && matches!(at!(l.role, j - 1), KEY | SHORT) && at!(l.role, j) != ERROR {
                    // `get name`, `set [key]`; a class field without a semicolon needs a newline
                    let text = t.text(j - 1);
                    if (text == "get" || text == "set") && !matches!(c, cls::LC) {
                        put!(l.role, j - 1, if text == "get" { GET } else { SET });
                        continue;
                    }
                }
                let depth = *l.s.add(j).sub(1);
                if !Self::newline(t, j) {
                    // Only between declarations and what `import`/`export` patches cover.
                    if at!(l.val, j - 1) == st::VALUE || at!(l.val, j - 1) == st::N1 || at!(l.val, j - 1) == st::N2 {
                        continue;
                    }
                    continue;
                }
                put!(l.key, j, depth);
                put!(l.lv, j, 0);
            }
            Ok(())
        }
    }

    /// Ends of right sides: the next boundary at the same depth.
    #[inline(never)]
    pub unsafe fn extents(&mut self, l: &L) {
        unsafe {
            for w in 0..l.n / 64 + 1 {
                let mut m = *self.m_mu.get_unchecked(w);
                while m != 0 {
                    let i = w * 64 + m.trailing_zeros() as usize;
                    m &= m - 1;
                    let q = Self::find(l.key, i + 1, at!(l.s, i));
                    put!(l.link, i, q as u32);
                }
                let mut m = *self.m_op.get_unchecked(w);
                while m != 0 {
                    let i = w * 64 + m.trailing_zeros() as usize;
                    m &= m - 1;
                    let c = at!(l.c, i);
                    let jump = c > cls::WHILE;
                    let bound = if jump { cls::TM } else { BOUND[c as usize] };
                    let q = Self::find2(l, i + 1, at!(l.s, i), bound);
                    put!(l.link, i, (q + (jump && at!(l.c, q) == cls::SEMI) as usize) as u32);
                }
            }
        }
    }

    /// First token from `j` in the frame at depth `d` whose class is at most `bound`.
    #[inline(always)]
    unsafe fn find2(l: &L, mut j: usize, d: u8, bound: u8) -> usize {
        unsafe {
            loop {
                // Depth in front of a token: the frame it belongs to.
                let same = eq(b(d), ld(l.s.add(j).sub(1)));
                let m = mask(andnot(gt(ld(l.lv.add(j)), b(bound)), same));
                if likely(m != 0) {
                    return j + m.trailing_zeros() as usize;
                }
                j += 32;
            }
        }
    }

    /// End of the statement that starts at `j`; everything to the right is linked already.
    #[inline(always)]
    unsafe fn statement_end(l: &L, j: usize) -> usize {
        unsafe {
            match at!(l.role, j) {
                BLOCK => at!(l.link, j) as usize + 1,
                EMPTY => j + 1,
                VAR | IF | FOR | WHILE | DO | RETURN | THROW | BREAK | CONTINUE | TRY | SWITCH | WITH | DEBUGGER | FN_DECL | CLASS_DECL => {
                    at!(l.link, j) as usize
                }
                LABEL => at!(l.link, j + 1) as usize,
                _ => {
                    let q = Self::find2(l, j, *l.s.add(j).sub(1), cls::TM);
                    q + (at!(l.c, q) == cls::SEMI) as usize
                }
            }
        }
    }

    /// Statements that contain statements, from the last to the first.
    #[inline(never)]
    pub unsafe fn structure(&mut self, l: &L) -> Result<(), Stop> {
        unsafe {
            // Per depth, the next `case` to the right and the last one of the switch.
            let mut next_case = [0u32; 256];
            let mut last_case = [0u32; 256];
            for w in (0..l.n / 64 + 1).rev() {
                let mut m = *self.m_kw.get_unchecked(w);
                while m != 0 {
                    let top = 63 - m.leading_zeros() as usize;
                    m ^= 1 << top;
                    let i = w * 64 + top;
                    let link = |j: usize| at!(l.link, j) as usize;
                    let end = match at!(l.c, i) {
                        cls::VAR => {
                            let mut q = Self::find(l.key, i + 1, at!(l.s, i));
                            while at!(l.c, q) == cls::COMMA {
                                put!(l.role, q, DSEP);
                                if at!(l.role, q + 1) == REF {
                                    put!(l.role, q + 1, BIND);
                                    if at!(l.role, q + 2) == ASSIGN {
                                        put!(l.role, q + 2, INIT);
                                    }
                                }
                                q = link(q);
                            }
                            q + (at!(l.role, q) == SEMI) as usize
                        }
                        cls::IF => {
                            let e = Self::statement_end(l, link(i + 1) + 1);
                            if at!(l.c, e) == cls::ELSE { link(e) } else { e }
                        }
                        cls::ELSE => Self::statement_end(l, i + 1),
                        cls::WHILE => {
                            let e = link(i + 1) + 1;
                            if at!(l.role, i) == DO_WHILE {
                                if at!(l.c, e) == cls::SEMI {
                                    put!(l.role, e, SEMI);
                                }
                                e + (at!(l.c, e) == cls::SEMI) as usize
                            } else {
                                Self::statement_end(l, e)
                            }
                        }
                        cls::FOR | cls::WITH => {
                            let open = i + 1 + (at!(l.c, i + 1) == cls::AWAIT) as usize;
                            Self::statement_end(l, link(open) + 1)
                        }
                        cls::DO => link(Self::statement_end(l, i + 1)),
                        cls::FN | cls::FNG => {
                            let mut j = i + 1 + (at!(l.c, i) == cls::FNG) as usize;
                            j += (at!(l.c, j) != cls::LP) as usize;
                            link(link(j) + 1) + 1
                        }
                        cls::TRY => {
                            let mut e = link(i + 1) + 1;
                            if at!(l.c, e) == cls::CATCH {
                                e = link(e);
                            }
                            if at!(l.c, e) == cls::FINALLY {
                                e = link(e);
                            }
                            e
                        }
                        cls::CATCH => {
                            let j = if at!(l.c, i + 1) == cls::LP { link(i + 1) + 1 } else { i + 1 };
                            link(j) + 1
                        }
                        cls::FINALLY => link(i + 1) + 1,
                        cls::CASE | cls::DEFAULT => {
                            if at!(l.role, i) == EXPORT_DEFAULT {
                                continue;
                            }
                            if at!(l.role, i + 1) == PROP_COLON {
                                put!(l.role, i, KEY);
                                continue;
                            }
                            let d = *l.s.add(i).sub(1) as usize;
                            let e = next_case[d];
                            next_case[d] = i as u32;
                            if e == 0 {
                                last_case[d] = i as u32;
                            }
                            e as usize
                        }
                        cls::SWITCH => {
                            let open = link(i + 1) + 1;
                            let d = at!(l.s, open) as usize;
                            if next_case[d] != 0 {
                                put!(l.link, last_case[d] as usize, at!(l.link, open));
                                next_case[d] = 0;
                            }
                            link(open) + 1
                        }
                        cls::NEW => {
                            if at!(l.c, i + 1) == cls::DOT {
                                put!(l.role, i, META);
                                continue;
                            }
                            // The callee is a member chain; the first call after it is `new`'s own.
                            let mut j = i + 1;
                            if at!(l.c, j) == cls::NEW {
                                j = link(j);
                            } else if matches!(at!(l.role, j), FN_EXPR | CLASS_EXPR) {
                                j = link(j);
                            } else if (cls::LP..=cls::TH).contains(&at!(l.c, j)) {
                                j = link(j) + 1;
                            } else {
                                j += 1;
                            }
                            loop {
                                match at!(l.c, j) {
                                    cls::DOT => j += 2,
                                    cls::LB => j = link(j) + 1,
                                    cls::TPL => j += 1,
                                    cls::TH => j = link(j) + 1,
                                    cls::LP => {
                                        put!(l.role, j, NEWARGS);
                                        j = link(j) + 1;
                                        break;
                                    }
                                    _ => break,
                                }
                            }
                            j
                        }
                        cls::COLON => Self::statement_end(l, i + 1),
                        cls::EXPORT => {
                            let mut j = i + 1;
                            if at!(l.c, j) == cls::DEFAULT {
                                j += 1;
                            }
                            if matches!(at!(l.role, j), FN_DECL | CLASS_DECL | VAR) {
                                link(j)
                            } else if at!(l.role, j) == ASYNC && at!(l.role, j + 1) == FN_DECL {
                                link(j + 1)
                            } else {
                                let q = Self::find2(l, j, *l.s.add(j).sub(1), cls::TM);
                                q + (at!(l.c, q) == cls::SEMI) as usize
                            }
                        }
                        cls::ASYNC => match at!(l.c, i + 1) {
                            cls::FN | cls::FNG => link(i + 1),
                            cls::LP => link(link(i + 1) + 1),
                            _ => link(i + 2),
                        },
                        _ => continue,
                    };
                    put!(l.link, i, end as u32);
                }
            }
            Ok(())
        }
    }

    /// Assignment patterns and module declarations go through the recursive descent routines.
    unsafe fn patches(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        for &i in &self.patch {
            crate::rd::patch(t, out, i as usize).map_err(|e| Stop::Fallback(e as u32, "patch"))?;
        }
        Ok(())
    }
}

trait Shl5 {
    fn shl5(self) -> V;
}
impl Shl5 for V {
    /// Moves bit 2 of every byte to the sign bit.
    #[inline(always)]
    fn shl5(self) -> V {
        unsafe { _mm256_slli_epi16::<5>(self) }
    }
}
