//! Skeleton parser, sixth version: the passes of `skel3` on an alphabet chosen for them.
//!
//! Class numbers come from a search (`solver/`) that makes every set the parser asks for a rectangle
//! over (high nibble, low nibble), so eight sets cost two shuffles and an `and`:
//! - `scan` decides by eight pair rules at once what a token is next to its left neighbour. A rule that
//!   holds flips one bit of the class.
//! - `roles` adds instead of selecting: class + bits of the pair + code of the frame. The codes come from
//!   a second search and are unambiguous; `NORM6` turns the sum into the canonical role.
//! - one lane serves as class and as level.
use crate::gen6::*;
use crate::roles as canon;
use crate::simd::*;
use crate::skel_tables::{cx, op, st};
use crate::skel6_tables::*;
use crate::tape::{Out, Tape};
use crate::kinds as k;
pub use crate::skel::Stop;

const FRONT: usize = 64;
const BACK: usize = 160;
const MAX_DEPTH: u8 = 120;
const STRIDE: usize = (1 << 23) + 64 * 37;
const MAX_TOKENS: usize = 1 << 23;
const C: usize = FRONT;
const S: usize = STRIDE + FRONT;
const VAL: usize = 2 * STRIDE + FRONT;
const CC: usize = 3 * STRIDE + FRONT;
const LANES: usize = 4;

struct Arena(*mut u8);
impl Arena {
    fn layout() -> std::alloc::Layout {
        std::alloc::Layout::from_size_align(LANES * STRIDE + FRONT + BACK, 4096).unwrap()
    }
}
impl Default for Arena {
    fn default() -> Self {
        // SAFETY: the layout is not empty.
        let p = unsafe { std::alloc::alloc_zeroed(Self::layout()) };
        assert!(!p.is_null());
        Self(p)
    }
}
impl Drop for Arena {
    fn drop(&mut self) {
        // SAFETY: allocated in `default` with the same layout.
        unsafe { std::alloc::dealloc(self.0, Self::layout()) }
    }
}

#[repr(C)]
struct Tables {
    open: [u64; 256],
    closes: [u64; 128],
    ki: [u16; 128],
    la: [u16; 256],
    bound: [u8; 256],
    t: [u8; T_LEN],
}
fn tables() -> &'static Tables {
    static TABLES: std::sync::OnceLock<Box<Tables>> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| Box::new(Tables { open: OPEN6, closes: CLOSES6, ki: KI6, la: LA6, bound: BOUND6, t: **T6 }))
}

/// Bit masks over tokens, one word per 64.
const BR: usize = 0;
const OP: usize = 1;
const EV: usize = 2;
const VARS: usize = 3;
const MARK: usize = 4;

pub struct Skel6 {
    arena: Arena,
    masks: [Vec<u64>; 5],
    list: Vec<u32>,
    patch: Vec<u32>,
    /// The `while` of every `do`.
    late: Vec<u32>,
    fixed: Vec<u8>,
    tables: &'static Tables,
    pub cap: usize,
    /// Files that needed `normalize`.
    pub slow: usize,
}
impl Default for Skel6 {
    fn default() -> Self {
        Self {
            arena: Arena::default(),
            masks: Default::default(),
            list: Vec::new(),
            patch: Vec::new(),
            late: Vec::new(),
            fixed: Vec::new(),
            tables: tables(),
            cap: 0,
            slow: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct L {
    b: *mut u8,
    k: *const u8,
    c: *mut u8,
    s: *mut u8,
    val: *mut u8,
    cc: *mut u8,
    role: *mut u8,
    link: *mut u32,
    list: *mut u32,
    n: usize,
    words: usize,
}

macro_rules! at { ($p:expr, $i:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) } } }; }
macro_rules! put { ($p:expr, $i:expr, $v:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) = $v } } }; }

pub const PASSES: [&str; 7] = ["scan", "brackets", "openers", "roles", "operators", "marks", "patches"];

/// Reason to give up on the fast path and look at every kind again.
const ODD: &str = "odd tokens";

#[inline(always)]
fn high(x: V) -> V {
    unsafe { and(_mm256_srli_epi16::<4>(x), b(15)) }
}
/// Eight sets of classes at once.
#[inline(always)]
fn sets(cols: &[u8; 16], rows: &[u8; 16], x: V, hi: V) -> V {
    and(lut16(cols, x), lut16(rows, hi))
}
/// `KC6[x]` for rows 0, 2 to 5 and 8 to 10.
#[inline(always)]
fn classes(x: V) -> V {
    unsafe {
        let p = KC6.as_ptr();
        let (b4, b5, b6) = (up::<3>(x), up::<2>(x), up::<1>(x));
        macro_rules! r { ($i:expr, $x:expr) => { shuf(row(p.add($i * 16)), $x) }; }
        let a = sel(r!(2, x), r!(3, x), b4);
        let c = sel(r!(4, x), r!(5, x), b4);
        let low = sel(sel(r!(0, x), a, b5), c, b6);
        let y = xor(x, b(0x80));
        let high = sel(sel(r!(8, y), r!(9, y), b4), r!(10, y), b5);
        or(low, high)
    }
}

impl Skel6 {
    pub fn reserve(&mut self, n: usize) {
        if n <= self.cap && self.cap != 0 {
            return;
        }
        for v in &mut self.masks {
            v.clear();
            v.resize(n / 64 + 4, 0);
        }
        self.list.clear();
        self.list.resize(n + 144, 0);
        self.cap = n;
    }

    pub fn depth(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(S) }
    }
    pub fn levels(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(C) }
    }

    fn lanes(&mut self, t: &Tape, out: &mut Out) -> L {
        assert!(t.kinds.len() >= t.n + 8 && out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        let b = self.arena.0;
        // SAFETY: all offsets are inside the arena.
        unsafe {
            L {
                b,
                k: t.padded_kinds(),
                c: b.add(C),
                s: b.add(S),
                val: b.add(VAL),
                cc: b.add(CC),
                role: out.role.as_mut_ptr(),
                link: out.link.as_mut_ptr(),
                list: self.list.as_mut_ptr(),
                n: t.n,
                words: t.n / 64 + 1,
            }
        }
    }

    #[inline(always)]
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        if t.n > MAX_TOKENS {
            return Err(Stop::Fallback(0, "size"));
        }
        self.reserve(t.n);
        let l = self.lanes(t, out);
        mark(0);
        let r = unsafe { self.passes::<false>(l, t, mark) };
        match r {
            Err(Stop::Fallback(_, ODD)) => {}
            Err(e) => return Err(e),
            Ok(()) => {
                unsafe { self.patches(t, out)? };
                mark(7);
                return Ok(());
            }
        }
        unsafe {
            let l = self.normalize(t, l)?;
            self.passes::<true>(l, t, &mut |_| ())?;
            self.patches(t, out)
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_timed(t, out, &mut |_| ())
    }

    #[inline(always)]
    unsafe fn passes<const SLOW: bool>(&mut self, l: L, t: &Tape, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        unsafe {
            self.patch.clear();
            self.late.clear();
            self.scan::<SLOW>(l)?;
            mark(1);
            self.brackets(l);
            mark(2);
            self.openers(l, t)?;
            mark(3);
            self.roles(l, t)?;
            mark(4);
            self.operators(l);
            mark(5);
            self.marks::<SLOW>(l, t)?;
            mark(6);
            Ok(())
        }
    }

    /// Classes, states, first half of the roles and depth of every token. Depth counts `? :` and
    /// `case :` as brackets.
    #[inline(never)]
    unsafe fn scan<const SLOW: bool>(&mut self, l: L) -> Result<(), Stop> {
        unsafe {
            for lane in [l.c, l.val] {
                put!(lane.sub(1), 0, c6::SEMI);
                put!(lane.sub(2), 0, c6::SEMI);
            }
            const FLIP_STATE: u8 = bit::A | bit::B | bit::C | bit::D | bit::E | bit::I;
            const FLIP_ROLE: u8 = bit::C | bit::E | bit::I;
            let mut run = zero();
            let mut deepest = zero();
            let mut odd = zero();
            let mut p_before = b(P_COL[(c6::SEMI & 15) as usize] & P_ROW[(c6::SEMI >> 4) as usize]);
            let mut h_before = zero();
            let mut colons_before = 0u64;
            for w in 0..l.words {
                let mut m = [0u64; 5];
                let mut colons = 0u64;
                for half in 0..2 {
                    let i = w * 64 + half * 32;
                    let x = ld(l.k.add(i));
                    odd = or(odd, lut16(&KNOWN, high(x)));
                    let mut c = classes(x);
                    let mut hi = high(c);
                    let mut p = sets(&P_COL, &P_ROW, c, hi);
                    // Pair rules: what the left neighbour allows and the token itself is.
                    let mut h = and(prev1(p, p_before), sets(&R_COL, &R_ROW, c, hi));
                    let mut more = zero();
                    if !SLOW && unlikely(_mm256_testz_si256(h, b(bit::R)) == 0) {
                        let hits = mask(up::<{ 7 - bit::R.trailing_zeros() as i32 }>(h));
                        (c, more) = self.colons(&l, i, c, hits, &mut m)?;
                        hi = high(c);
                        p = sets(&P_COL, &P_ROW, c, hi);
                        h = and(prev1(p, p_before), sets(&R_COL, &R_ROW, c, hi));
                    }
                    p_before = p;
                    // What depends on a rule that held for the left neighbour.
                    let own = sets(&W_COL, &W_ROW, c, hi);
                    let mut flips = or(or(h, more), and(prev1(h, h_before), own));
                    h_before = h;
                    odd = or(odd, and(h, b(bit::F)));
                    if SLOW {
                        // `normalize` has decided about every colon.
                        flips = andnot(or(eq(c, b(c6::COLON)), eq(c, b(c6::KCOLON))), flips);
                    }
                    let v = xor(c, and(flips, b(FLIP_STATE)));
                    let mut r = xor(c, and(flips, b(FLIP_ROLE)));
                    if SLOW {
                        r = sel(r, b(c6::COLON), eq(c, b(c6::KCOLON)));
                    }

                    let openers = gt(v, b(OPEN_MIN - 1));
                    let delta = sub(lut_low(&DELTA6, v), openers);
                    let s = sum(delta, &mut run);
                    deepest = max(deepest, s);

                    sv(l.c.add(i), v);
                    sv(l.s.add(i), s);
                    sv(l.val.add(i), v);
                    sv(l.cc.add(i), zero());
                    sv(l.role.add(i), r);

                    let events = or(or(own, openers), eq(v, b(c6::QUES)));
                    // Operators lie between `?` and 64.
                    let closing = eq(v, b(c6::COLON));
                    let ops = or(gt(add(c, b(0x40)), b(0x40 + c6::QUES)), closing);
                    let half = half * 32;
                    colons |= (mask(closing) as u64) << half;
                    m[BR] |= (!mask(eq(delta, zero())) as u64) << half;
                    m[OP] |= (mask(ops) as u64) << half;
                    m[EV] |= (mask(events) as u64) << half;
                    m[VARS] |= (mask(up::<VAR_UP>(own)) as u64) << half;
                    m[MARK] |= (mask(up::<MARK_UP>(own)) as u64) << half;
                }
                // `case a: label:` against `a ? b ? c : d : e`
                let twice = colons & (colons << 2 | colons_before >> 62);
                colons_before = colons;
                if !SLOW && unlikely(twice != 0) {
                    let labels = Self::labels(&l, w * 64, twice, &mut m);
                    run = add(run, b(labels));
                }
                for (lane, m) in self.masks.iter_mut().zip(m) {
                    *lane.get_unchecked_mut(w) = m;
                }
            }
            if !SLOW && _mm256_testz_si256(odd, odd) == 0 {
                return Err(Stop::Fallback(0, ODD));
            }
            if mask(gt(b(MAX_DEPTH), deepest)) != !0 || at!(l.s, l.n - 1) != 0 {
                return Err(Stop::Fallback(0, if SLOW { "brackets" } else { ODD }));
            }
            // Reads past the end find depth 0, a boundary, and no token.
            for j in 0..96 {
                put!(l.s, l.n + j, 0);
                put!(l.c, l.n + j, c6::EOF);
            }
            let keep = (1u64 << (l.n % 64)) - 1;
            for m in &mut self.masks {
                m[l.words - 1] &= keep;
            }
            Ok(())
        }
    }

    /// Colons that follow a colon and one token: either both close, or the second is behind a label and closes
    /// nothing. Repairs the lanes of this word and returns how much deeper its end is.
    #[cold]
    #[inline(never)]
    unsafe fn labels(l: &L, i: usize, mut hits: u64, m: &mut [u64; 5]) -> u8 {
        unsafe {
            let mut deeper = 0;
            while hits != 0 {
                let at = hits.trailing_zeros() as usize;
                hits &= hits - 1;
                let kind = |j: usize| at!(l.k, j);
                // Is the colon before the name one of a conditional?
                let mut pending = 0;
                let mut open = 0i32;
                let mut conditional = false;
                let mut j = i + at - 2;
                while j > 0 {
                    j -= 1;
                    match kind(j) {
                        k::RParen | k::RBracket | k::RBrace | k::TemplateTail => open += 1,
                        k::LParen | k::LBracket | k::LBrace | k::TemplateHead => {
                            open -= 1;
                            if open < 0 {
                                break;
                            }
                        }
                        _ if open != 0 => {}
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
                if !conditional {
                    put!(l.c, i + at, c6::KCOLON);
                    put!(l.val, i + at, c6::KCOLON);
                    for j in i + at..i + 64 {
                        put!(l.s, j, at!(l.s, j).wrapping_add(1));
                    }
                    deeper += 1;
                    let keep = !(1u64 << at);
                    m[BR] &= keep;
                    m[OP] &= keep;
                }
            }
            deeper
        }
    }

    /// Colons behind `]` and behind keywords. A keyword that is a key becomes a name. Returns the classes
    /// and the flips for colons that close nothing.
    #[cold]
    #[inline(never)]
    unsafe fn colons(&mut self, l: &L, i: usize, c: V, mut hits: u32, m: &mut [u64; 5]) -> Result<(V, V), Stop> {
        unsafe {
            let mut class = [0u8; 32];
            let mut more = [0u8; 32];
            sv(class.as_mut_ptr(), c);
            let kind = |j: usize| at!(l.k, j);
            while hits != 0 {
                let at = hits.trailing_zeros() as usize;
                hits &= hits - 1;
                let colon = i + at;
                if colon >= l.n || colon < 2 {
                    continue;
                }
                let before = kind(colon - 1);
                if before == k::RBracket {
                    // `{[key]: value` against `a ? [b] : c`
                    let mut j = colon - 1;
                    let mut open = 0i32;
                    loop {
                        let c = kind(j);
                        open += matches!(c, k::RParen | k::RBracket | k::RBrace | k::TemplateTail) as i32
                            - matches!(c, k::LParen | k::LBracket | k::LBrace | k::TemplateHead) as i32;
                        if open == 0 || j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if j > 0 && matches!(kind(j - 1), k::LBrace | k::Comma) {
                        more[at] = bit::A;
                    }
                } else if before >= 128 && matches!(kind(colon - 2), k::LBrace | k::Comma) {
                    if at > 0 {
                        class[at - 1] = c6::ID;
                    } else {
                        // The keyword is in the block before this one.
                        let j = colon - 1;
                        if before == k::KwCase {
                            return Err(Stop::Fallback(colon as u32, ODD));
                        }
                        Self::as_name(l, j);
                        let keep = !(1u64 << (j % 64));
                        for (lane, m) in self.masks.iter_mut().zip(m.iter_mut()) {
                            if i % 64 == 0 { lane[i / 64 - 1] &= keep } else { *m &= keep }
                        }
                        more[at] = bit::A;
                    }
                }
            }
            Ok((ld(class.as_ptr()), ld(more.as_ptr())))
        }
    }

    /// Rewrites the kinds so that the scan needs no exceptions: escaped names, keywords as names and,
    /// with a stack, every colon.
    #[cold]
    #[inline(never)]
    unsafe fn normalize(&mut self, t: &Tape, mut l: L) -> Result<L, Stop> {
        use k::*;
        self.slow += 1;
        let n = t.n;
        self.fixed.clear();
        self.fixed.extend_from_slice(&t.pad[..n + 192]);
        let f = &mut self.fixed[64..];
        let mut stack: Vec<u8> = Vec::new();
        for i in 0..n {
            let mut x = match f[i] {
                IdentEscaped | KwAccessor | KwUsing => Ident,
                PrivateIdentEscaped => PrivateIdent,
                StringCooked => String,
                Decimal | Float | Binary | Octal | Hex => Number,
                TemplateNoSubCooked => TemplateNoSub,
                TemplateHeadCooked => TemplateHead,
                TemplateMiddleCooked => TemplateMiddle,
                TemplateTailCooked => TemplateTail,
                x => x,
            };
            let before = if i > 0 { f[i - 1] } else { Semi };
            let next = f[i + 1];
            if x >= 128 && (matches!(before, Dot | OptionalChain) || matches!(before, LBrace | Comma) && next == Colon && x != KwDefault) {
                x = Ident;
            }
            if x == KwDefault && next == Colon && matches!(before, LBrace | Comma) && stack.last() != Some(&KwSwitch) {
                x = Ident;
            }
            if x == KwLet && !matches!(next, Ident | LBrace | LBracket) {
                if matches!(next, IdentEscaped | KwStatic | KwAsync | KwAwait | KwOf | KwFrom | KwAs | KwYield) {
                    f[i + 1] = if matches!(next, KwOf | KwFrom | KwAs) { next } else { Ident };
                } else {
                    x = Ident;
                }
            }
            match x {
                LParen | LBracket | TemplateHead | Question | KwCase => stack.push(x),
                // A brace behind `switch (...)` opens clauses.
                LBrace => {
                    let mut j = i;
                    let mut open = 0i32;
                    let mut clauses = false;
                    if i > 0 && f[i - 1] == RParen {
                        while j > 0 {
                            j -= 1;
                            open += matches!(f[j], RParen | RBracket | RBrace) as i32 - matches!(f[j], LParen | LBracket | LBrace) as i32;
                            if open == 0 {
                                clauses = j > 0 && f[j - 1] == KwSwitch;
                                break;
                            }
                        }
                    }
                    stack.push(if clauses { KwSwitch } else { LBrace });
                }
                RParen | RBracket | RBrace | TemplateTail => {
                    let open = stack.pop();
                    let fits = match x {
                        RParen => open == Some(LParen),
                        RBracket => open == Some(LBracket),
                        RBrace => matches!(open, Some(LBrace | KwSwitch)),
                        _ => open == Some(TemplateHead),
                    };
                    if !fits {
                        return Err(Stop::Fallback(i as u32, "bracket kinds"));
                    }
                }
                Colon => {
                    if matches!(stack.last(), Some(&(Question | KwCase))) {
                        stack.pop();
                    } else {
                        x = K_COLON;
                    }
                }
                _ => {}
            }
            // What the lookup does not know is an error for the parser, too.
            f[i] = if KNOWN[(x >> 4) as usize] != 0 { At } else { x };
        }
        if stack.is_empty() {
            l.k = f.as_ptr();
            Ok(l)
        } else {
            Err(Stop::Fallback(n as u32, "brackets"))
        }
    }

    /// Links openers and closers through the opener of the frame at each depth.
    #[inline(never)]
    unsafe fn brackets(&mut self, l: L) {
        unsafe {
            let count = flatten(&self.masks[BR][..l.words], l.list);
            let mut open = [(l.n + 32) as u32; 260];
            let open = open.as_mut_ptr();
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let outer = *l.b.add(i).add(S - 1) as usize;
                let o = at!(open, outer);
                put!(l.link, i, o);
                put!(l.link, o as usize, i as u32);
                // An opener's own depth; for a closer a slot nobody reads before it is set again.
                put!(open, outer + 1, i as u32);
            }
        }
    }

    #[inline(never)]
    unsafe fn openers(&mut self, l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let count = flatten(&self.masks[EV][..l.words], l.list);
            let tb = self.tables;
            // Of the frame at each depth: context, shifted to its place in the table index, and additive code << 16.
            let mut ctxs = [0u32; 260];
            ctxs[0] = (cx::STMT as u32) << 7;
            let ctxs = ctxs.as_mut_ptr();
            let mut fits = !0u64;
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let here = l.b.add(i);
                let c = *here.add(C) as usize;
                // Keywords have no link yet; the mask keeps what is read for them inside the arena.
                let q = at!(l.link, i) as usize & (MAX_TOKENS - 1);
                let there = l.b.add(q);
                let d = *here.add(S - 1) as usize;
                let ctx = at!(ctxs, d);
                // The closer and what follows it.
                let tail = there.add(C).cast::<u16>().read_unaligned() as usize;
                let idx = *tb.ki.get_unchecked(c) as usize
                    + *tb.la.get_unchecked(tail >> 8) as usize
                    + (ctx as u16) as usize
                    + *here.add(VAL - 1) as usize;
                let mut o = *tb.t.get_unchecked(idx);
                if unlikely(o.wrapping_sub(op::RARE) < 16) {
                    let copy = l;
                    let cx = (ctx as u16 >> 7) as u8;
                    if o == op::R_KW {
                        self.keyword(&copy, t, i, d, cx)?;
                        continue;
                    }
                    o = self.rare(&copy, t, i, q, o, cx)?;
                }
                fits &= *tb.closes.get_unchecked(c) >> (tail & 63);
                let row = *tb.open.get_unchecked(o as usize);
                put!(l.role, i, row as u8);
                *there.add(VAL) = (row >> 8) as u8;
                put!(ctxs, d + 1, (row >> 16) as u32);
                // Differences, so that a running sum gives every token the code of its frame.
                let step = ((row >> 32) as u8).wrapping_sub((ctx >> 16) as u8);
                *here.add(CC) = step;
                *there.add(CC) = step.wrapping_neg();
            }
            if fits & 1 == 0 {
                return Err(Stop::Fallback(0, "bracket kinds"));
            }
            Ok(())
        }
    }

    #[inline(never)]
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

    /// Abstract state behind token `j`, which may be -1 or -2.
    unsafe fn state(l: &L, j: isize) -> u8 {
        unsafe { canon6(*l.val.offset(j)) }
    }

    /// Makes token `i` end whatever is open to its left.
    unsafe fn boundary(l: &L, i: usize) {
        put!(l.c, i, 0);
    }

    /// State behind a name whose left neighbour has class `left`.
    fn name_state(left: u8) -> u8 {
        let set = P_COL[(left & 15) as usize] & P_ROW[(left >> 4) as usize];
        match left {
            c6::MSTAR => c6::ID_B,
            c6::FN => c6::ID_D,
            c6::FND => c6::ID_DE,
            c6::KCOLON | c6::DCOLON | c6::ADD | c6::PRE => c6::ID,
            c6::ID_A | c6::ID_B | c6::ID_D | c6::ID_DE | c6::SN_A | c6::SN_B | c6::PRIV_A | c6::PRIV_B | c6::POST => c6::ID_A,
            _ => if set & bit::A != 0 { c6::ID_A } else { c6::ID },
        }
    }

    unsafe fn as_name(l: &L, i: usize) {
        unsafe {
            let v = Self::name_state(*l.c.add(i).sub(1));
            put!(l.c, i, v);
            put!(l.val, i, v);
            put!(l.role, i, c6::ID);
        }
    }

    /// Whether `function` token `f` with the state `before` in front of it declares, written to all that depends on it.
    unsafe fn function(l: &L, f: usize, decl: bool) {
        unsafe {
            let (class, name) = if decl { (c6::FND, c6::ID_DE) } else { (c6::FN, c6::ID_D) };
            put!(l.c, f, class);
            put!(l.val, f, class);
            put!(l.role, f, class);
            if base(at!(l.c, f + 1)) == c6::ID {
                put!(l.val, f + 1, name);
            }
        }
    }

    /// The opener table asked for a look around.
    #[inline(never)]
    unsafe fn rare(&mut self, l: &L, t: &Tape, i: usize, q: usize, o: u8, ctx: u8) -> Result<u8, Stop> {
        unsafe {
            let at = i as isize;
            let closer = |c: u8| matches!(c, c6::RP | c6::RB | c6::RC | c6::TT);
            match o {
                op::R_CLASS => {
                    // `class A extends b.c(d) {`
                    let mut j = i - 1;
                    for _ in 0..64 {
                        let c = at!(l.c, j);
                        match c {
                            c6::CLASS => {
                                let decl = Self::statement_start(ctx, Self::state(l, j as isize - 1));
                                put!(l.role, j, if decl { r6::CLASS_DECL } else { r6::CLASS_EXPR });
                                put!(l.link, j, q as u32 + 1);
                                return Ok(if decl { op::CLASS_D } else { op::CLASS_E });
                            }
                            c6::EXTENDS => put!(l.link, j, i as u32),
                            c if closer(c) => j = at!(l.link, j) as usize,
                            c6::SEMI | c6::EOF => break,
                            c if c >= OPEN_MIN => break,
                            _ => {}
                        }
                        if j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if Self::newline(t, i) && (ctx == cx::STMT || ctx == cx::SWITCH) {
                        Self::boundary(l, i);
                        return Ok(op::BLOCK);
                    }
                    Err(Stop::Fallback(i as u32, "brace after a value"))
                }
                op6::R_CASE => {
                    if ctx == cx::SWITCH && Self::newline(t, i) {
                        Self::boundary(l, i);
                        return Ok(op::CASE);
                    }
                    Err(Stop::Fallback(i as u32, "case"))
                }
                op6::R_SWFN => {
                    // `case 1: function f() {}` and `default: async function() {}`
                    let f = if at!(l.c, i - 1) == c6::FN { i - 1 } else { i - 2 };
                    let b = if at!(l.c, f - 1) == c6::ASYNC { f - 1 } else { f };
                    let left = at!(l.c, b - 1);
                    if base(left) == c6::COLON && at!(l.c, at!(l.link, b - 1) as usize) != c6::QUES {
                        Self::function(l, f, true);
                        return Ok(op::PARAMS_D);
                    }
                    Ok(op::PARAMS_E)
                }
                op6::R_GEN => {
                    let named = at!(l.c, i - 1) != c6::MSTAR;
                    let star = i - 1 - named as usize;
                    if base(at!(l.c, star - 1)) == c6::FN {
                        let f = star - 1;
                        let b = if f > 0 && at!(l.c, f - 1) == c6::ASYNC { f as isize - 1 } else { f as isize };
                        let decl = Self::statement_start(ctx, Self::state(l, b - 1));
                        put!(l.role, f, if decl { c6::FND } else { c6::FN });
                        put!(l.role, star, r6::FN_STAR);
                        put!(l.c, star, c6::KCOLON);
                        if named {
                            put!(l.role, i - 1, r6::BIND);
                        }
                        return Ok(if decl { op::PARAMS_D } else { op::PARAMS_E });
                    }
                    if named && at!(l.role, star) != r6::YIELD_STAR && Self::member_start(ctx, Self::state(l, star as isize - 1)) {
                        put!(l.role, star, r6::METHOD_STAR);
                        put!(l.role, i - 1, r6::KEY);
                        return Ok(op::PARAMS_M);
                    }
                    if named { Ok(op::CALL) } else { Err(Stop::Fallback(i as u32, "star")) }
                }
                op::R_COMMA => {
                    // `var a, [b] = c` against `a, [b] = c`
                    let mut j = i - 1;
                    let array = at!(l.c, i) == c6::LB;
                    loop {
                        match at!(l.c, j) {
                            c6::VAR => return Ok(if array { op::ARRBIND } else { op::OBJBIND }),
                            c if closer(c) => j = at!(l.link, j) as usize,
                            c6::SEMI | c6::EOF | c6::ELSE | c6::DO | c6::RETURN | c6::IF => break,
                            c if c >= OPEN_MIN && c != c6::TH && c != c6::CASE => break,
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
                op::R_STAR => {
                    if Self::member_start(ctx, Self::state(l, at - 2)) {
                        put!(l.role, i - 1, r6::METHOD_STAR);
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
                    put!(l.role, i - 1, if text == "get" { r6::GET } else { r6::SET });
                    Ok(op::COMPUTED)
                }
                op::R_KWNAME => {
                    // `delete(key) {` in a class or object
                    if at!(l.k, i - 1) >= 128 && Self::member_start(ctx, Self::state(l, at - 2)) {
                        Self::as_name(l, i - 1);
                        put!(l.role, i - 1, r6::KEY);
                        return Ok(op::PARAMS_M);
                    }
                    let la = (LA6[at!(l.c, q + 1) as usize] >> 11) as u8;
                    let o = crate::skel_tables::open_role(0, la, cx::LIST, Self::state(l, at - 1));
                    if o >= op::RARE { Err(Stop::Fallback(i as u32, "keyword before a parenthesis")) } else { Ok(o) }
                }
                op::R_FORHEAD => {
                    let inner = at!(l.s, i);
                    let link = |j: usize| at!(l.link, j) as usize;
                    let opener = |j: usize| matches!(at!(l.c, j), c6::LP | c6::LB | c6::LC);
                    let mut j = i + 1;
                    if at!(l.c, j) == c6::VAR {
                        j += 1;
                        j = if opener(j) { link(j) + 1 } else { j + 1 };
                    } else {
                        // `a.b[c] of`: stop at anything a target cannot contain
                        loop {
                            match base(at!(l.c, j)) {
                                c6::ID if j > i + 1 && at!(l.k, j) == k::KwOf && !matches!(at!(l.c, j - 1), c6::DOT | c6::QDOT) => break,
                                c6::ID | c6::DOT | c6::QDOT | c6::PRIV | c6::THIS | c6::SUPER => j += 1,
                                _ if opener(j) => j = link(j) + 1,
                                _ => break,
                            }
                        }
                    }
                    let of = at!(l.k, j) == k::KwOf && base(at!(l.c, j)) == c6::ID;
                    if of || at!(l.c, j) == c6::IN {
                        put!(l.role, j, if of { r6::FOR_OF } else { r6::FOR_IN });
                        // From here on a separator that ends whatever is left of it.
                        put!(l.val, j, c6::EQ);
                        put!(l.c, j, 0);
                        put!(l.link, j, q as u32);
                        if matches!(at!(l.c, i + 1), c6::LB | c6::LC) && link(i + 1) + 1 == j {
                            put!(l.val, i, c6::TGTHEAD);
                        }
                        return Ok(op::FORHEAD);
                    }
                    // The two semicolons separate without ending statements.
                    for _ in 0..2 {
                        j = Self::find_class(l, j, inner, c6::SEMI);
                        if j >= q {
                            return Err(Stop::Fallback(i as u32, "for head"));
                        }
                        put!(l.role, j, r6::FOR_SEMI);
                        put!(l.c, j, c6::TM);
                        j += 1;
                    }
                    Ok(op::FORHEAD)
                }
                _ => Err(Stop::Fallback(i as u32, "opener")),
            }
        }
    }

    /// First token of class `c` in the frame at depth `d`, from `j` on, or the end of the file.
    unsafe fn find_class(l: &L, mut j: usize, d: u8, c: u8) -> usize {
        unsafe {
            while j < l.n {
                let m = mask(and(eq(b(d), ld(l.s.add(j).sub(1))), eq(b(c), ld(l.c.add(j)))));
                if m != 0 {
                    return j + m.trailing_zeros() as usize;
                }
                j += 32;
            }
            l.n
        }
    }

    /// Contextual and rare keywords, visited in token order between the openers.
    #[inline(never)]
    unsafe fn keyword(&mut self, l: &L, t: &Tape, i: usize, d: usize, ctx: u8) -> Result<(), Stop> {
        unsafe {
            let next = base(at!(l.c, i + 1));
            let before = Self::state(l, i as isize - 1);
            const ENDS_NAME: [u8; 6] = [c6::LP, c6::EQ, c6::SEMI, c6::RC, c6::COMMA, c6::COLON];
            match at!(l.c, i) {
                c6::DO => {
                    let w = if next == c6::LC { at!(l.link, i + 1) as usize + 1 } else { Self::skip_statement(l, i + 1, 0) };
                    if at!(l.c, w) != c6::WHILE {
                        return Err(Stop::Fallback(w as u32, "do without while"));
                    }
                    put!(l.role, w, r6::DO_WHILE);
                    self.late.push(w as u32);
                }
                c6::ASYNC => {
                    let line = Self::newline(t, i + 1);
                    let member = matches!(ctx, cx::OBJECT | cx::CLASS) && Self::member_start(ctx, before);
                    if !line && next == c6::FN {
                        Self::function(l, i + 1, Self::statement_start(ctx, before));
                    } else if !line && next == c6::ID && at!(l.c, i + 2) == c6::ARROW {
                        put!(l.val, i, c6::EQ);
                    } else if !line && !member && next == c6::LP && at!(l.c, at!(l.link, i + 1) as usize + 1) == c6::ARROW {
                    } else if member && !line && !ENDS_NAME.contains(&next) {
                    } else {
                        Self::as_name(l, i);
                    }
                }
                c6::STATIC => {
                    if !(ctx == cx::CLASS && Self::member_start(ctx, before) && !ENDS_NAME.contains(&next)) {
                        Self::as_name(l, i);
                    }
                }
                c6::IMPORT => match next {
                    c6::LP => {
                        put!(l.role, i, r6::IMPORT_CALL);
                        put!(l.val, i, c6::VALUE);
                    }
                    c6::DOT => {
                        put!(l.role, i, r6::META);
                        put!(l.val, i, c6::VALUE);
                    }
                    _ => self.patch.push(i as u32),
                },
                c6::EXPORT => {
                    if matches!(next, c6::LC | c6::STAR) {
                        self.patch.push(i as u32);
                    }
                }
                c6::DEFAULT => {
                    if before == st::EXPORT {
                        put!(l.role, i, r6::EXPORT_DEFAULT);
                    } else if next == c6::COLON && ctx == cx::SWITCH {
                        if before != st::OPEN && before != st::STMT {
                            if !Self::newline(t, i) {
                                return Err(Stop::Fallback(i as u32, "default"));
                            }
                            Self::boundary(l, i);
                        }
                        put!(l.role, i, r6::DEFAULT_CASE);
                        put!(l.role, i + 1, r6::CASE_COLON);
                        put!(l.val, i + 1, c6::SEMI);
                    } else if next == c6::COLON {
                        Self::as_name(l, i);
                        put!(l.role, i, r6::KEY);
                        put!(l.c, i + 1, c6::KCOLON);
                        put!(l.val, i + 1, c6::KCOLON);
                        put!(l.role, i + 1, c6::COLON);
                    } else if at!(l.k, i + 1) == k::KwAs || *l.k.add(i).sub(1) == k::KwAs {
                        // `export { default as a, b as default }`
                        Self::as_name(l, i);
                    } else {
                        return Err(Stop::Fallback(i as u32, "default"));
                    }
                }
                c6::AWAIT => {
                    if *l.c.add(i).sub(1) == c6::FOR {
                        put!(l.role, i, r6::FOR_AWAIT);
                        put!(l.val, i, c6::FOR);
                    } else if !(t.module || Self::inside(l, i, d, c6::ASYNC)) {
                        return Err(Stop::Fallback(i as u32, "await as a name"));
                    }
                }
                c6::YIELD => {
                    if !Self::inside(l, i, d, c6::STAR) {
                        return Err(Stop::Fallback(i as u32, "yield as a name"));
                    }
                    match next {
                        c6::STAR => {
                            put!(l.role, i + 1, r6::YIELD_STAR);
                            put!(l.val, i + 1, c6::EQ);
                        }
                        // The set that adds the code of the frame wants a finished operand on the left.
                        c6::COMMA if frame(ctx) != add::F0 && ctx != CASE_FRAME => put!(l.role, i + 1, r6::SEP),
                        c6::COLON if ctx == cx::COND => put!(l.role, i + 1, r6::COND_C),
                        c6::COLON => put!(l.role, i + 1, r6::CASE_COLON),
                        _ => {}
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
                c6::LC => link(j) + 1,
                c6::IF => {
                    let e = Self::skip_statement(l, link(j + 1) + 1, nested + 1);
                    if at!(l.c, e) == c6::ELSE { Self::skip_statement(l, e + 1, nested + 1) } else { e }
                }
                c6::FOR | c6::WHILE | c6::WITH => {
                    let open = j + 1 + (at!(l.c, j + 1) == c6::AWAIT) as usize;
                    Self::skip_statement(l, link(open) + 1, nested + 1)
                }
                c6::SWITCH => link(link(j + 1) + 1) + 1,
                c6::TRY => {
                    let mut e = link(j + 1) + 1;
                    if at!(l.c, e) == c6::CATCH {
                        e = if at!(l.c, e + 1) == c6::LP { link(link(e + 1) + 1) + 1 } else { link(e + 1) + 1 };
                    }
                    if at!(l.c, e) == c6::FINALLY { link(e + 1) + 1 } else { e }
                }
                c6::DO => {
                    let w = Self::skip_statement(l, j + 1, nested + 1);
                    let e = link(w + 1) + 1;
                    e + (at!(l.c, e) == c6::SEMI) as usize
                }
                _ => loop {
                    match at!(l.c, j) {
                        c6::SEMI => return j + 1,
                        c6::EOF | c6::RC | c6::WHILE => return j,
                        c if c >= OPEN_MIN && c != c6::CASE => j = link(j) + 1,
                        _ => j += 1,
                    }
                },
            }
        }
    }

    /// Whether the function around token `i` is async (`mark` = `ASYNC`) or a generator (`STAR`).
    unsafe fn inside(l: &L, i: usize, d: usize, mark: u8) -> bool {
        unsafe {
            // The role of a generator's star is known by the time its body is read; its class is not kept.
            let star = |j: usize| base(at!(l.c, j)) == c6::STAR || at!(l.role, j) == r6::FN_STAR;
            let is_mark = |j: usize| if mark == c6::STAR { star(j) } else { at!(l.c, j) == mark };
            let head_part = |j: usize| star(j) || base(at!(l.c, j)) == c6::FN;
            // An arrow without braces shares the frame.
            let arrow = |a: usize| -> bool {
                let head = if at!(l.c, a - 1) == c6::RP { at!(l.link, a - 1) as usize } else { a - 1 };
                head > 0 && is_mark(head - 1)
            };
            let mut j = i;
            let mut comma = false;
            let mut depth = d;
            while j > 0 {
                j -= 1;
                let c = at!(l.c, j);
                match c {
                    c6::RP | c6::RB | c6::RC | c6::TT => {
                        j = at!(l.link, j) as usize;
                        continue;
                    }
                    c6::ARROW if !comma => return arrow(j),
                    c6::SEMI | c6::COMMA => comma = true,
                    _ => {}
                }
                if (at!(l.s, j) as usize) != depth || *l.s.offset(j as isize - 1) as usize != depth - 1 {
                    continue;
                }
                // `j` opens the frame.
                depth -= 1;
                comma = false;
                let r = at!(l.role, j);
                if r == r6::FNBODY {
                    if at!(l.c, j - 1) == c6::ARROW {
                        return arrow(j - 1);
                    }
                    let params = at!(l.link, j - 1) as usize;
                    // `async function* name(`, `async *[key](`, `static async name(`
                    let mut j = params - 1;
                    if at!(l.c, j) == c6::RB {
                        j = at!(l.link, j) as usize - 1;
                    } else if !head_part(j) {
                        j -= 1;
                    }
                    for _ in 0..3 {
                        if is_mark(j) {
                            return true;
                        }
                        if !head_part(j) || j == 0 {
                            return false;
                        }
                        j -= 1;
                    }
                    return false;
                }
                if matches!(r, r6::PARAMS | r6::ARROW_PARAMS | r6::CLASS_BODY | r6::STATIC_BLOCK) {
                    return false;
                }
                if depth == 0 {
                    return false;
                }
            }
            false
        }
    }

    /// Everything that is not a bracket, 32 tokens at a time: a sum of class, pair, frame and neighbours.
    #[inline(never)]
    unsafe fn roles(&mut self, l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let mut run = zero();
            let mut before = zero();
            for i in (0..l.words * 64).step_by(32) {
                let class = ld(l.role.add(i));
                let next = ld(l.c.add(i + 1));
                let left = ld(l.val.add(i).sub(1));
                // Code of the frame in front of the token: a closer sees the frame it closes.
                let frame = sum(ld(l.cc.add(i).sub(1)), &mut run);
                let here = and(sets(&L_COL, &L_ROW, left, high(left)), sets(&Q_COL, &Q_ROW, class, high(class)));
                let ahead = and(lut_low(&NEXT6, next), or(here, b(!set::S)));
                let code = add(and(here, b(set::V | set::B | set::DOT | set::FRESH | set::DECL)), ahead);
                let apart = eq(and(here, b(set::CTX | set::DECL)), zero());
                let code = add(code, andnot(apart, frame));
                // `=` takes over what makes the name in front of it a binding or a key.
                let name = add(prev1(code, before), b(add::EQ));
                before = code;
                let r = add(add(class, code), and(name, eq(class, b(c6::EQ))));
                sv(l.role.add(i), r);
                // Two operands in a row, or a label.
                let odd = or(and(here, b(set::DONE)), eq(r, b(c6::COLON)));
                if unlikely(_mm256_testz_si256(odd, odd) == 0) {
                    self.gaps(&l, t, i, !mask(eq(odd, zero())))?;
                }
            }
            for j in 0..32 {
                put!(l.role, l.n + j, r6::NONE);
            }
            Ok(())
        }
    }

    /// Tokens that start something right after a finished operand, and colons of labels.
    #[inline(never)]
    unsafe fn gaps(&mut self, l: &L, t: &Tape, i: usize, mut m: u32) -> Result<(), Stop> {
        unsafe {
            let done = |p: u8| L_COL[(p & 15) as usize] & L_ROW[(p >> 4) as usize] & set::DONE != 0;
            while m != 0 {
                let j = i + m.trailing_zeros() as usize;
                m &= m - 1;
                if j >= l.n {
                    break;
                }
                let c = at!(l.role, j);
                if c == c6::COLON {
                    put!(l.role, j - 1, r6::LABEL);
                    if matches!(base(at!(l.c, j + 1)), c6::FN | c6::ASYNC) {
                        return Err(Stop::Fallback(j as u32, "labelled function"));
                    }
                    continue;
                }
                if c == c6::TPL {
                    put!(l.role, j, r6::TAGGED);
                    continue;
                }
                if j == 0 {
                    continue;
                }
                let prev = at!(l.role, j - 1);
                if prev == c6::POST {
                    // `a ++ b`: postfix, or prefix on a new line, or prefix after a block
                    if !done(*l.val.offset(j as isize - 2)) {
                        put!(l.role, j - 1, r6::PREFIX);
                        continue;
                    }
                    if c == c6::SIGN {
                        put!(l.role, j, c6::ADD);
                        put!(l.c, j, c6::ADD);
                        continue;
                    }
                    if Self::newline(t, j - 1) {
                        put!(l.role, j - 1, r6::PREFIX);
                        Self::boundary(l, j - 1);
                        continue;
                    }
                } else if matches!(NORM6[prev as usize], canon::KEY | canon::SHORT) {
                    // `get name`; a class field without a semicolon needs a newline
                    let text = t.text(j - 1);
                    if text == "get" || text == "set" {
                        put!(l.role, j - 1, if text == "get" { r6::GET } else { r6::SET });
                        continue;
                    }
                } else if matches!(prev, c6::BREAK | c6::CONTINUE) && base(at!(l.c, j)) == c6::ID && !Self::newline(t, j) {
                    put!(l.role, j, r6::LABEL);
                    continue;
                }
                if !Self::newline(t, j) {
                    // Left to the patches: `import a from "b"`
                    continue;
                }
                Self::boundary(l, j);
            }
            Ok(())
        }
    }

    /// First token from `j` in the frame at depth `d` whose level is at most `bound`.
    #[inline(always)]
    unsafe fn find(l: L, j: usize, d: u8, bound: u8) -> usize {
        unsafe {
            // Depth in front of a token: the frame it belongs to.
            let p = l.b.add(j);
            let same = eq(b(d), ld(p.add(S - 1)));
            let lv = ld(p.add(C));
            let m = mask(and(eq(min(lv, b(bound)), lv), same));
            if likely(m != 0) { j + m.trailing_zeros() as usize } else { Self::far(&{ l }, j, d, bound) }
        }
    }

    /// `find` beyond the first 32 tokens, stepping over brackets.
    #[cold]
    #[inline(never)]
    unsafe fn far(l: &L, mut j: usize, d: u8, bound: u8) -> usize {
        unsafe {
            loop {
                let same = eq(b(d), ld(l.s.add(j).sub(1)));
                let lv = ld(l.c.add(j));
                let m = mask(and(eq(min(lv, b(bound)), lv), same));
                if m != 0 {
                    return j + m.trailing_zeros() as usize;
                }
                // Everything behind the last token of the frame is inside what that token opens.
                let last = j + 31 - mask(same).leading_zeros() as usize;
                j = if at!(l.s, last) > d { at!(l.link, last) as usize + 1 } else { j + 32 };
            }
        }
    }

    /// Right sides of operators, assignments, arrows and conditionals: up to the next operator that
    /// binds no tighter.
    #[inline(never)]
    unsafe fn operators(&mut self, l: L) {
        unsafe {
            let count = flatten_batch::<12>(&self.masks[OP][..l.words], l.list);
            let bound = self.tables.bound.as_ptr();
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let r = at!(l.role, i) as usize;
                let q = Self::find(l, i + 1, *l.b.add(i).add(S), at!(bound, r));
                put!(l.link, i, q as u32);
            }
        }
    }

    /// What is left to do for single statements.
    #[inline(never)]
    unsafe fn marks<const SLOW: bool>(&mut self, l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let count = flatten_sparse(&self.masks[VARS][..l.words], l.list);
            let mut names = true;
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let p = l.b.add(i);
                let d = *p.add(S);
                let first = *p.add(C + 1);
                names &= matches!(first, c6::ID | c6::LB | c6::LC);
                let q = Self::find(l, i + 1, d, c6::COMMA);
                if unlikely(*l.b.add(q + C) == c6::COMMA) {
                    Self::declarators(&{ l }, q, d);
                }
            }
            if !SLOW && unlikely(!names) {
                // `let` as a name, or a keyword of another key: `{ var() {} }`.
                return Err(Stop::Fallback(0, ODD));
            }
            for w in 0..l.words {
                let mut m = *self.masks[MARK].get_unchecked(w);
                while unlikely(m != 0) {
                    let i = w * 64 + m.trailing_zeros() as usize;
                    m &= m - 1;
                    let r = at!(l.role, i);
                    if r == r6::RETURN || r == r6::THROW {
                        // A line break ends `return`.
                        if Self::newline(t, i + 1) && (r == r6::THROW || matches!(base(at!(l.c, i + 1)), c6::LC | c6::FN | c6::CLASS | c6::ASYNC)) {
                            return Err(Stop::Fallback(i as u32, "line break after return"));
                        }
                    } else if r == r6::PREFIX {
                        let q = Self::find(l, i + 1, at!(l.s, i), c6::POW);
                        put!(l.link, i, q as u32);
                    } else if r == r6::NEW {
                        if at!(l.c, i + 1) == c6::DOT {
                            put!(l.role, i, r6::META);
                        } else {
                            Self::callee(&{ l }, i + 1);
                        }
                    }
                }
            }
            for &w in &self.late {
                // The semicolon behind `do ... while (...)` is no empty statement.
                let e = at!(l.link, w as usize + 1) as usize + 1;
                if at!(l.c, e) == c6::SEMI {
                    put!(l.role, e, r6::SEMI);
                }
            }
            Ok(())
        }
    }

    /// The commas of a declaration separate declarators.
    #[inline(never)]
    unsafe fn declarators(l: &L, mut q: usize, d: u8) {
        unsafe {
            while at!(l.c, q) == c6::COMMA {
                put!(l.role, q, r6::DSEP);
                if NORM6[at!(l.role, q + 1) as usize] == canon::REF {
                    put!(l.role, q + 1, r6::BIND);
                    if NORM6[at!(l.role, q + 2) as usize] == canon::ASSIGN {
                        put!(l.role, q + 2, r6::INIT);
                    }
                }
                q = Self::find(*l, q + 1, d, c6::COMMA);
            }
        }
    }

    /// The callee of `new` is a member chain; the first call after it is `new`'s own.
    unsafe fn callee(l: &L, mut j: usize) -> usize {
        unsafe {
            let link = |j: usize| at!(l.link, j) as usize;
            match base(at!(l.c, j)) {
                c6::NEW => j = Self::callee(l, j + 1),
                c6::FN => {
                    // [*] [name] ( params ) { body }
                    while at!(l.c, j) != c6::LP {
                        j += 1;
                    }
                    j = link(link(j) + 1) + 1;
                }
                c6::CLASS => {
                    while at!(l.role, j) != r6::CLASS_BODY {
                        j = if at!(l.c, j) >= OPEN_MIN { link(j) + 1 } else { j + 1 };
                    }
                    j = link(j) + 1;
                }
                c if c >= OPEN_MIN => j = link(j) + 1,
                _ => j += 1,
            }
            loop {
                match at!(l.c, j) {
                    c6::DOT => j += 2,
                    c6::TPL => j += 1,
                    c6::LB | c6::TH => j = link(j) + 1,
                    c6::LP => {
                        put!(l.role, j, r6::NEWARGS);
                        return link(j) + 1;
                    }
                    _ => return j,
                }
            }
        }
    }

    /// Assignment patterns and module declarations go through the recursive descent routines.
    unsafe fn patches(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        for &i in &self.patch {
            crate::rd6::patch(t, out, i as usize).map_err(|e| Stop::Fallback(e as u32, "patch"))?;
        }
        Ok(())
    }
}
