//! Skeleton parser on bit planes: 256 tokens per register, one bit per token.
//!
//! 1. `planes1`: the token kinds as eight planes; what a token is and where brackets open and close, as
//!    boolean equations; the depth of every token as bytes.
//! 2. `links`: closers find their opener in an array indexed by depth.
//! 3. `openers`: one table lookup per opener decides what the bracket is. Openers leave the context they open,
//!    closers the one they return to and what the next token may assume.
//! 4. `planes2`: contexts spread over the tokens of their frame by a carry; roles and levels follow by
//!    equations and go back to bytes.
//! 5. `operators`, `marks`, `patches`: as in `skel3`.
use crate::kinds as k;
use crate::planes::*;
use crate::rb::*;
use crate::simd::*;
pub use crate::skel::Stop;
use crate::skel_tables::{cx, op, open_role, st};
use crate::skel2_tables::{KC, canon, cls};
use crate::tape::{Out, Tape};

const FRONT: usize = 64;
const BACK: usize = 1024;
/// Deeper files go to the fallback: depths are bytes.
const MAX_DEPTH: u8 = 120;
const MAX_TOKENS: usize = 1 << 23;
/// Bytes between two lanes: enough for the longest input, and not a multiple of 4096.
const STRIDE: usize = (1 << 23) + 64 * 37;
/// Offsets of token 0 of each lane.
const CL: usize = FRONT;
const S: usize = STRIDE + FRONT;
const LV: usize = 2 * STRIDE + FRONT;
const PL: usize = 3 * STRIDE + 64;

/// Planes that `planes1` leaves for `planes2`, per block.
mod pl {
    pub const C: usize = 0; // canonical kind, eight planes
    pub const NAME: usize = 8; // identifiers, property names, literals that can be keys
    pub const DONE: usize = 9; // a complete operand, closers aside
    pub const CLOSING: usize = 10; // colons of `? :` and `case`
    pub const DOTTED: usize = 11; // names behind a dot
    pub const PNK: usize = 12; // behind a name that can be a key or modifier
    pub const OF: usize = 13; // `of` behind an operand
    pub const POC: usize = 14; // behind an opener or comma
    pub const PBIND: usize = 15; // behind `var`, `function`, `class`, or in front of `=>`
    pub const ALONE: usize = 16; // in front of `}` `,` `=`
    pub const START: usize = 17; // cannot continue an expression
    pub const MEMBER: usize = 18; // a statement or member may follow
    pub const TAKE: usize = 19; // role comes from the opener loop
    pub const ASI: usize = 20; // a statement ends in front
    pub const BAD: usize = 21; // errors that `planes1` sees; only with the error plane
    pub const COUNT: usize = 22;
}
/// Words from one block to the next.
const PS: usize = pl::COUNT * WORDS;

/// Codes of the state behind a token in the `CL` lane beyond the kinds: `STATE | s` for closers.
mod sc {
    pub const STATE: u8 = 0xB0;
    pub const EXPR: u8 = 0;
    pub const SWBODY: u8 = 1;
    pub const STMT: u8 = 4;
    pub const VALUE: u8 = 8;
    pub const ARROWEND: u8 = 9;
    pub const KEYEND: u8 = 10;
    pub const BINDEND: u8 = 11;
    pub const BODYD: u8 = 12;
    pub const BODYE: u8 = 13;
    pub const BODYM: u8 = 14;
    pub const FND: u8 = 0xC0;
    pub const FNE: u8 = 0xC1;
    /// `function` with a star.
    pub const FNG: u8 = 0xC2;
    pub const NAME: u8 = 0x01;
    pub const KEYNAME: u8 = 0x61;
    pub const STARNAME: u8 = 0x71;
}
/// State of `of` behind an operand: a name, or in a loop head a separator.
const ST_OF: u8 = 47;

struct Arena(*mut u8);
impl Arena {
    fn layout() -> std::alloc::Layout {
        std::alloc::Layout::from_size_align(PL + (MAX_TOKENS / WIDE + 8) * PS * 8, 4096).unwrap()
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

const T_LEN: usize = 8 * 4 * 16 * 64;
#[repr(C)]
struct Tables {
    /// By code: state behind it; group as an opener; lookahead class behind a closer. Shifted into place.
    st: [u16; 256],
    ki: [u16; 256],
    la: [u16; 256],
    /// By opener kind: kinds that close it, modulo 64.
    closes: [u64; 256],
    /// By result: role | code of the closer << 8.
    row: [u16; 64],
    /// By role: lowest level that ends the right side.
    bound: [u8; 256],
    /// By group, lookahead, state and context: a `row`, or a rare result << 8.
    t: [u16; T_LEN],
}

/// Levels: the tighter a token binds, the lower; 0 for what ends nothing.
mod lvl {
    pub const TERM: u8 = 15;
    pub const COMMA: u8 = 14;
    pub const OR: u8 = 12;
    pub const AND: u8 = 11;
    pub const BOR: u8 = 10;
    pub const XOR: u8 = 9;
    pub const BAND: u8 = 8;
    pub const EQL: u8 = 7;
    pub const REL: u8 = 6;
    pub const SHIFT: u8 = 5;
    pub const ADD: u8 = 4;
    pub const MUL: u8 = 3;
    pub const POW: u8 = 2;
}
/// From levels here to those of `lean.rs`, for the checks.
pub static LEVEL_OF: [u8; 16] = [0xFF, 0xFF, 26, 25, 23, 22, 20, 19, 18, 17, 16, 15, 14, 9, 8, 1];

/// Context of the tables of `skel_tables` for ours, and back.
const CX: [u8; 16] = [
    cx::GROUP, cx::COND, crate::skel2_tables::CASE_FRAME, cx::GROUP, cx::STMT, cx::SWITCH, cx::FORHEAD, 0, cx::LIST, cx::CLASS, cx::OBJECT,
    cx::SPECS, cx::ARRTGT, cx::PARAMS, cx::OBJTGT, cx::OBJBIND,
];

fn tables() -> &'static Tables {
    static TABLES: std::sync::OnceLock<Box<Tables>> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| {
        let mut b = Box::new(Tables { st: [(st::ERR as u16) << 4; 256], ki: [7 << 12; 256], la: [0; 256], closes: [!0; 256], row: [0; 64], bound: [0; 256], t: [0; T_LEN] });
        for c in 0..=255u8 {
            let e = &mut b.st[c as usize];
            *e = (canon(KC[c as usize]) as u16) << 4;
            // Names, by what stands in front of them
            if matches!(KC[c as usize], cls::ID | cls::STR | cls::NUM | cls::PRIV) {
                *e = (st::VALUE as u16) << 4;
            }
            if (0x60..0x7C).contains(&c) {
                *e = (st::N1 as u16) << 4;
            }
            if matches!(c, 0x71 | 0x72 | 0x73 | 0x75) {
                *e = (st::NSTAR as u16) << 4;
            }
        }
        for (c, s) in [
            (k::KwOf, ST_OF), (0x5B, st::VALUE), (0x5E, st::VALUE), (sc::FND, st::FND), (sc::FNE, st::FNE), (sc::FNG, st::FNX),
            (sc::STATE | sc::EXPR, st::EXPR), (sc::STATE | sc::SWBODY, st::SWBODY), (sc::STATE | sc::STMT, st::STMT),
            (sc::STATE | sc::VALUE, st::VALUE), (sc::STATE | sc::ARROWEND, st::ARROWEND), (sc::STATE | sc::KEYEND, st::KEYEND),
            (sc::STATE | sc::BINDEND, st::BINDEND), (sc::STATE | sc::BODYD, st::BODYD), (sc::STATE | sc::BODYE, st::BODYE),
            (sc::STATE | sc::BODYM, st::BODYM),
        ] {
            b.st[c as usize] = (s as u16) << 4;
        }
        b.st[k::Dot as usize] = (st::ERR as u16) << 4;
        for (c, g) in [
            (k::LParen, 0), (k::LBracket, 1), (k::LBrace, 2), (k::TemplateHead, 3), (k::TemplateHeadCooked, 3), (k::Question, 4), (k::KwCase, 5),
            (k::KwFunction, 6),
        ] {
            b.ki[c as usize] = g << 12;
        }
        for (c, a) in [(k::Arrow, 1), (k::Eq, 2), (k::KwIn, 3), (k::KwOf, 3)] {
            b.la[c as usize] = a << 10;
        }
        let bit = |c: u8| 1u64 << (c & 63);
        for (o, m) in [
            (k::LParen, bit(k::RParen)), (k::LBracket, bit(k::RBracket)), (k::LBrace, bit(k::RBrace)), (k::Question, bit(k::Colon)),
            (k::KwCase, bit(k::Colon)), (k::TemplateHead, bit(k::TemplateTail) | bit(k::TemplateTailCooked)),
            (k::TemplateHeadCooked, bit(k::TemplateTail) | bit(k::TemplateTailCooked)),
        ] {
            b.closes[o as usize] = m;
        }
        let old = &crate::skel_tables::OPEN;
        for o in 0..op::RARE {
            let [_, _, after, _] = old[o as usize];
            let role = ROLE[o as usize];
            let s = match after {
                st::VALUE => sc::VALUE,
                st::STMT | st::MEMBER | st::DWEND => sc::STMT,
                st::EXPR => sc::EXPR,
                st::BODYD => sc::BODYD,
                st::BODYE => sc::BODYE,
                st::BODYM => sc::BODYM,
                st::SWBODY => sc::SWBODY,
                st::ARROWEND => sc::ARROWEND,
                st::BINDEND => sc::BINDEND,
                st::KEYEND => sc::KEYEND,
                _ => sc::EXPR,
            };
            let code = match o {
                op::FND => sc::FND,
                op::FNE => sc::FNE,
                _ => sc::STATE | s,
            };
            b.row[o as usize] = role as u16 | (code as u16) << 8;
        }
        for i in 0..T_LEN {
            let (g, la, p, ctx) = ((i >> 12) as u8, (i >> 10 & 3) as u8, (i >> 4 & 63) as u8, CX[i & 15]);
            // `of` ends the target of a loop, or is a name like any other.
            let p = if p != ST_OF { p } else if ctx == cx::FORHEAD { st::EXPR } else { st::N1 };
            let o = match (g, open_role(g, la, ctx, p)) {
                (5, _) if !matches!(p, st::OPEN | st::STMT) => crate::skel2_tables::op2::R_CASE,
                (_, op::R_FORHEAD) => op::FORHEAD,
                (_, o) => o,
            };
            b.t[i] = if o < op::RARE { b.row[o as usize] } else { (o as u16) << 8 };
        }
        for r in 0..256 {
            use lvl::*;
            b.bound[r] = match KC[r] {
                cls::OROR | cls::NULLISH => OR,
                cls::ANDAND => AND,
                cls::BOR => BOR,
                cls::XOR => XOR,
                cls::BAND => BAND,
                cls::EQL => EQL,
                cls::REL | cls::IN => REL,
                cls::SHIFT => SHIFT,
                cls::ADD => ADD,
                cls::STAR | cls::MUL | cls::POW => MUL,
                cls::EQ | cls::ASOP | cls::ARROW => COMMA,
                _ => POW,
            };
        }
        for r in [COND_C, INIT, DEFAULT, FIELD, YIELD, VAR] {
            b.bound[r as usize] = lvl::COMMA;
        }
        for r in [FOR_IN, FOR_OF] {
            b.bound[r as usize] = lvl::TERM;
        }
        b
    })
}

/// Role of each opener result.
static ROLE: [u8; 64] = {
    let mut t = [ERROR; 64];
    macro_rules! m { ($($o:ident => $r:ident,)+) => { $(t[op::$o as usize] = $r;)+ } }
    m! {
        GROUP => GROUP, CALL => CALL, PARAMS_D => PARAMS, PARAMS_E => PARAMS, PARAMS_M => PARAMS, ARROWP => ARROW_PARAMS, HEAD => HEAD,
        SWHEAD => HEAD, FORHEAD => FOR_HEAD, CATCHH => CATCH_HEAD, DWHEAD => HEAD, ARRAY => ARRAY, INDEX => INDEX, COMPUTED => COMPUTED,
        ARRBIND => ARRAY_BIND, ARRTGT => ARRAY_TGT, OBJECT => OBJECT, OBJBIND => OBJECT_BIND, OBJTGT => OBJECT_TGT, BLOCK => BLOCK,
        FNB_D => FNBODY, FNB_E => FNBODY, FNB_M => FNBODY, FNB_A => FNBODY, CLASS_D => CLASS_BODY, CLASS_E => CLASS_BODY,
        SWBODY => SWITCH_BODY, STATICB => STATIC_BLOCK, TPL => TPL_HEAD, TAG => TAG_HEAD, ISPECS => IMPORT_SPECS, ESPECS => EXPORT_SPECS,
        ATTRS => ATTRS, CONDQ => COND_Q, CASE => CASE, FND => FN_DECL, FNE => FN_EXPR,
    }
    t
};

pub struct Bits {
    arena: Arena,
    open: Vec<u64>,
    close: Vec<u64>,
    brackets: Vec<u64>,
    events: Vec<u64>,
    fns: Vec<u64>,
    m_op: Vec<u64>,
    m_kw: Vec<u64>,
    list: Vec<u32>,
    patch: Vec<u32>,
    late: Vec<u32>,
    tables: &'static Tables,
    /// Level lane in the numbering of `lean.rs`, made on demand for the checks.
    level: Vec<u8>,
    n: usize,
    cap: usize,
    /// 0 without error plane, 1 with, 2 with, and `fired` tells which rules saw something.
    pub check: u8,
    pub fired: u32,
    /// Rule and token.
    pub seen: Vec<(u8, u32)>,
}
impl Default for Bits {
    fn default() -> Self {
        let v = Vec::new;
        Self {
            arena: Arena::default(),
            open: v(),
            close: v(),
            brackets: v(),
            events: v(),
            fns: v(),
            m_op: v(),
            m_kw: v(),
            list: Vec::new(),
            patch: Vec::new(),
            late: Vec::new(),
            tables: tables(),
            level: Vec::new(),
            n: 0,
            cap: 0,
            check: 0,
            fired: 0,
            seen: Vec::new(),
        }
    }
}

#[derive(Clone, Copy)]
struct L {
    b: *mut u8,
    k: *const u8,
    cl: *mut u8,
    s: *mut u8,
    x: *mut u8,
    lv: *mut u8,
    pl: *mut u64,
    open: *mut u64,
    close: *mut u64,
    brackets: *mut u64,
    events: *mut u64,
    fns: *mut u64,
    m_op: *mut u64,
    m_kw: *mut u64,
    role: *mut u8,
    link: *mut u32,
    list: *mut u32,
    n: usize,
    /// Words of 64 tokens, and blocks of 256.
    words: usize,
    blocks: usize,
}

macro_rules! at { ($p:expr, $i:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) } } }; }
macro_rules! put { ($p:expr, $i:expr, $v:expr) => { { #[allow(unused_unsafe)] unsafe { *$p.add($i) = $v } } }; }

pub const PASSES: [&str; 7] = ["planes1", "links", "openers", "planes2", "operators", "marks", "patches"];

impl L {
    /// Class of a token as `skel2_tables` numbers them, after names have been told from keywords.
    unsafe fn c(&self, j: usize) -> u8 {
        let kind = at!(self.k, j);
        match at!(self.cl, j) {
            sc::NAME | sc::KEYNAME | sc::STARNAME | k::KwOf => cls::ID,
            sc::FND | sc::FNE if kind != k::KwFunction && kind != k::Star => cls::ID,
            _ => KC[kind as usize],
        }
    }
    unsafe fn state(&self, j: usize) -> u8 {
        let s = (tables().st[at!(self.cl, j) as usize] >> 4) as u8;
        if s == ST_OF { st::N1 } else { s }
    }
    unsafe fn plane(&self, p: usize, j: usize) -> *mut u64 {
        unsafe { self.pl.add(j / WIDE * PS + p * WORDS + j % WIDE / 64) }
    }
    unsafe fn set(&self, p: usize, j: usize, on: bool) {
        unsafe {
            let w = self.plane(p, j);
            *w = *w & !(1 << (j % 64)) | (on as u64) << (j % 64);
        }
    }
    /// A role that the equations do not find.
    unsafe fn set_role(&self, j: usize, role: u8) {
        unsafe {
            put!(self.x, j, role);
            self.set(pl::TAKE, j, true);
        }
    }
    /// Makes token `j` end whatever is open to its left.
    unsafe fn boundary(&self, j: usize) {
        unsafe { self.set(pl::ASI, j, true) }
    }
    /// A keyword that is a name after all.
    unsafe fn as_name(&self, j: usize) {
        unsafe {
            let before = self.state(j.wrapping_sub(1));
            let prev = self.c(j.wrapping_sub(1));
            let key = matches!(before, st::STMT | st::VALUE | st::N1 | st::N2 | st::NSTAR | st::COMMA | st::ARROWEND | st::BINDEND | st::KEYEND | st::ASYNC | st::STATIC)
                || matches!(prev, cls::LC | cls::EOF | cls::RP | cls::RB | cls::RC | cls::TT);
            put!(self.cl, j, if prev == cls::STAR { sc::STARNAME } else if key { sc::KEYNAME } else { sc::NAME });
            for b in 0..8 {
                self.set(pl::C + b, j, b == 0);
            }
            self.set(pl::NAME, j, true);
            self.set(pl::DONE, j, true);
            self.set(pl::MEMBER, j, false);
            self.set(pl::START, j, true);
            self.set(pl::PNK, j + 1, key);
        }
    }
}

/// How tightly infix operators, `,`, `=>` and `?` bind, by the low half of the kind in the rows 0x20 to 0x50; see `lvl`.
#[inline(always)]
fn levels([k0, k1, k2, k3]: [P; 4], p2: P, p3: P, p4: P, p5: P) -> [P; 4] {
    let k12 = k1 & k2;
    let odd = k0 ^ k1;
    let two = p2 & k3 & (k0 | k12);
    let comma = p2 & k3 & k0 & !(k1 | k2);
    // 0x40: `* ** *= **= / /= % %= & && &= &&= | || |= ||=`
    let m = (k1 & !k2) | (k0 & k2);
    let v3 = two | (p3 & k2 & !odd & (k3 | !k1)) | (p4 & (k3 | m)) | (p5 & ((k2 & !k0) | !(k1 | k2)));
    let v2 = two
        | (p3 & !((k3 & ((k1 & k0 & !k2) | (k12 & !k0))) | (k12 & k0 & !k3)))
        | (p4 & (m | (k3 & k1)))
        | (p5 & (k0 | k2 | k3));
    let v1 = comma
        | (p3 & ((!k3 & !(k2 & !odd)) | (k3 & !(k1 | k2))))
        | (p4 & ((k3 & !k1 & (k0 ^ k2)) | !(k3 | m)));
    let v0 = (two & k1)
        | (p3 & ((!k3 & k2 & !(k0 & k1)) | (k3 & (!(k1 | k2) | (k2 & !odd)))))
        | (p4 & !((k3 & !k1 & (k2 | !k0)) | (!(k3 | k2 | k1) & k0)))
        | (p5 & !(k1 & !(k0 | k2)));
    [v0, v1, v2, v3]
}

/// Planes of the block before that `planes1` still needs.
struct Before {
    dot: P,
    lead: P,
    lbrace: P,
    end: P,
    list: P,
    star: P,
    key: P,
    rbrack: P,
    colon: P,
    openc: P,
    decl: P,
}

impl Bits {
    pub fn reserve(&mut self, n: usize) {
        if n <= self.cap && self.cap != 0 {
            return;
        }
        for v in [&mut self.open, &mut self.close, &mut self.brackets, &mut self.events, &mut self.fns, &mut self.m_op, &mut self.m_kw] {
            v.clear();
            v.resize(n / 64 + 16, 0);
        }
        self.list.clear();
        self.list.resize(n + 144, 0);
        self.cap = n;
    }

    pub fn depth(&self) -> *const u8 {
        // SAFETY: inside the arena.
        unsafe { self.arena.0.add(S) }
    }

    /// Levels of the last file, numbered as `lean.rs` wants them. Not part of the parse.
    pub fn levels(&mut self) -> *const u8 {
        let n = self.n;
        self.level.clear();
        // SAFETY: the lane is written up to 96 tokens behind the last one.
        self.level.extend((0..n + 96).map(|i| LEVEL_OF[unsafe { *self.arena.0.add(LV + i) } as usize]));
        self.level.extend([0; 64]);
        self.level.as_ptr()
    }

    fn lanes(&mut self, t: &Tape, out: &mut Out) -> L {
        assert!(t.kinds.len() >= t.n + 8 && out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        let b = self.arena.0;
        // SAFETY: all offsets are inside the arena.
        unsafe {
            L {
                b,
                k: t.padded_kinds(),
                cl: b.add(CL),
                s: b.add(S),
                // Until `planes2` the role lane holds what the openers decide.
                x: out.role.as_mut_ptr(),
                lv: b.add(LV),
                pl: b.add(PL).cast(),
                open: self.open.as_mut_ptr(),
                close: self.close.as_mut_ptr(),
                brackets: self.brackets.as_mut_ptr(),
                events: self.events.as_mut_ptr(),
                fns: self.fns.as_mut_ptr(),
                m_op: self.m_op.as_mut_ptr(),
                m_kw: self.m_kw.as_mut_ptr(),
                role: out.role.as_mut_ptr(),
                link: out.link.as_mut_ptr(),
                list: self.list.as_mut_ptr(),
                n: t.n,
                words: t.n / 64 + 1,
                blocks: t.n / WIDE + 1,
            }
        }
    }

    /// `parse`, calling `mark` before the first and after every pass.
    #[inline(always)]
    pub fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        if t.n > MAX_TOKENS {
            return Err(Stop::Fallback(0, "size"));
        }
        self.reserve(t.n);
        self.patch.clear();
        self.late.clear();
        self.n = t.n;
        // The last block writes whole registers.
        if out.role.len() < t.n / WIDE * WIDE + WIDE {
            out.role.resize(t.n + 2 * WIDE, 0);
        }
        let l = self.lanes(t, out);
        unsafe {
            mark(0);
            if self.check == 0 { self.planes1::<false>(l)? } else { self.planes1::<true>(l)? }
            mark(1);
            self.links(l);
            mark(2);
            self.openers(l, t)?;
            mark(3);
            match self.check {
                0 => self.planes2::<0>(l, t)?,
                1 => self.planes2::<1>(l, t)?,
                _ => {
                    self.planes2::<2>(l, t)?;
                    return self.patches(t, out);
                }
            }
            mark(4);
            self.operators(l);
            mark(5);
            self.marks(l, t)?;
            mark(6);
            self.patches(t, out)?;
            mark(7);
            Ok(())
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_timed(t, out, &mut |_| ())
    }

    #[inline(never)]
    unsafe fn planes1<const CHECK: bool>(&mut self, l: L) -> Result<(), Stop> {
        unsafe {
            // In front of the file: semicolons.
            let first = P::last();
            let no = P::none();
            let mut w = Before { dot: no, lead: no, lbrace: no, end: no, list: first, star: no, key: no, rbrack: no, colon: no, openc: no, decl: no };
            put!(l.cl.sub(1), 0, k::Semi);
            put!(l.cl.sub(2), 0, k::Semi);
            put!(l.s.sub(1), 0, 0);
            let mut run = run0();
            let mut deepest = zero();
            // Kinds end 128 tokens behind the last one.
            let mut tail = [0u8; WIDE + 8];
            for j in 0..l.blocks {
                let i = j * WIDE;
                let mut src = l.k.add(i);
                if i + WIDE + 8 > l.n + 128 {
                    core::ptr::copy_nonoverlapping(src, tail.as_mut_ptr(), l.n - i);
                    src = tail.as_ptr();
                }
                let mut r = s2p(src).map(P);
                if i == 0 && at!(l.k, 0) == k::Hashbang {
                    // Like an empty statement
                    let one = P::first();
                    for (q, p) in r.iter_mut().enumerate() {
                        *p = if k::Semi >> q & 1 == 1 { *p | one } else { *p & !one };
                    }
                }
                let [k0, k1, k2, k3, k4, k5, k6, k7] = r;
                let ahead = _mm256_set1_epi64x(src.add(WIDE).cast::<i64>().read_unaligned());
                let ahead = |c: u8| eq(ahead, b(c));

                // Punctuation 0x20 to 0x2F
                let k12 = k1 & k2;
                let low = !(k5 | k6 | k7);
                let p2 = k5 & !(k4 | k7);
                let bracket = p2 & !(k3 | k12);
                let bopen = bracket & !k0;
                let bclose = bracket & k0;
                let lbrace = bopen & !(k1 | k2);
                let lbrack = bopen & k2;
                let rbrace = bclose & !(k1 | k2);
                let rbrack = bclose & k2;
                let dot = p2 & k2 & (k1 ^ k3) & !k0;
                let four = p2 & k3 & !k2;
                let semi = four & !(k0 | k1);
                let comma = four & k0 & !k1;
                let colon = four & k1 & !k0;
                let ques = four & k0 & k1;
                let last4 = p2 & k12 & k0;
                let arrow = last4 & k3;
                let spread = last4 & !k3;
                // Names, literals, templates 0x00 to 0x1F
                let q = low & ((k3 & !k4) | (k4 & k2));
                let headmid = q & !k1;
                let thead = headmid & !k0;
                let ttail = q & k1 & !k0;
                let ident1 = !(k1 | k2 | k3);
                let eof = low & ident1 & !(k0 | k4);
                let operand = low & !(headmid | ttail | eof);
                let k01 = k0 & k1;
                let lit = (k12 & !k4) | (k4 & k01 & !(k2 | k3));
                let eqs = k5 & k4 & k2 & !(k0 | k1 | k3) & !k7;
                let incdec = k5 & k4 & !k7 & k3 & k1 & (k0 ^ k2);
                let star = k6 & ident1 & !(k0 | k4 | k7);
                // Keywords
                let r8 = k7 & !(k4 | k5);
                let r9 = k7 & k4 & !k5;
                let ra = k7 & k5;
                let hi3 = k3 & !k2;
                let named = k7 & (k6 | (k5 & k3 & (k0 | k1)));
                let litkw = (r9 & k0 & (k3 ^ k12)) | (r8 & k3 & k12 & !k0);
                let modifier = ra & !k3 & k12;
                let default = r8 & !k3 & k12 & k0;
                let doelse = r8 & hi3 & (k0 ^ k1);
                let first_of_row = ident1 & k0;
                let case = r8 & first_of_row;
                let function = r9 & first_of_row;
                let lett = ra & !k3 & k2 & !k1 & k0;

                // Keywords behind a dot or as keys are names. `{default: 1}` may be a switch clause.
                let pdot = dot.next(&mut w.dot);
                let plead = (comma | lbrace).next(&mut w.lead);
                let plbrace = lbrace.next(&mut w.lbrace);
                let ncolon = colon.back(ahead(k::Colon));
                let mut kname = k7 & (pdot | (plead & ncolon & !(default & plbrace)));
                let usual = ((low & first_of_row & !k4) | lbrace | lbrack).back(or(ahead(k::Ident), or(ahead(k::LBrace), ahead(k::LBracket))));
                let odd = lett & !usual;
                if unlikely(odd.any()) {
                    kname = Self::lets(&l, i, kname, odd);
                }
                let real = !kname;
                let id = named | kname;
                let name = (operand & !lit) | id;
                let operand = operand | id | (litkw & real);
                let end = operand | bclose | ttail | (modifier & real);
                let pend = end.next(&mut w.end);
                let doelse = doelse & real;
                let plist = (lbrace | comma | semi | doelse).next(&mut w.list);
                // Names that can be keys, labels or modifiers
                let key = name & (pend | plist);
                let default = default & real;
                let pkey = (key | default).next(&mut w.key);
                let of = ra & hi3 & k0 & !k1 & pend & !pdot;
                let mut closing = colon & !pkey;
                let odd = closing & (rbrack.next(&mut w.rbrack) | colon.next2(&mut w.colon));
                if unlikely(odd.any()) {
                    count!("odd colons");
                    closing = Self::colons(&l, i, closing, odd);
                }
                let openc = bopen | thead;
                let open = openc | ques | (case & real);
                let close = bclose | ttail | closing;
                let brackets = open | close;
                open.store(l.open.add(j * WORDS));
                close.store(l.close.add(j * WORDS));
                brackets.store(l.brackets.add(j * WORDS));
                deepest = max(deepest, depth_bytes(l.open.add(j * WORDS), l.close.add(j * WORDS), l.s.add(i), &mut run));

                // Codes for the opener loop
                let post = incdec & pend;
                let sname = name & star.next(&mut w.star);
                let toid = (id | (low & first_of_row)) & !of;
                let keep = !toid;
                let flag = (key & !of) | sname;
                let code = [
                    k0 | toid,
                    k1 & keep,
                    k2 & keep,
                    k3 & keep,
                    (k4 & keep) | sname,
                    (k5 & keep & !post) | flag,
                    (k6 & keep) | flag | post,
                    k7 & keep,
                ];
                p2s(code.map(|p| p.0), l.cl.add(i), |a, _| a);
                // Contextual and rare keywords
                let loose = (r8 & ((hi3 & k0 & !k1) | (k3 & k2 & !(k0 | k1)))) | (r9 & k01 & !(k2 | k3)) | (ra & ((!k3 & k2 & (k1 | !k0)) | (hi3 & !(k0 | k1))));
                let function = function & real;
                (open | function | default | (loose & real)).store(l.events.add(j * WORDS));
                function.store(l.fns.add(j * WORDS));

                // For the second pass
                let p = l.pl.add(j * PS);
                let toid = id | (low & first_of_row);
                let keep = !toid;
                for (q, v) in [k0 | toid, k1 & keep, k2 & keep, k3 & keep, k4 & keep, k5 & keep, k6 & keep, k7 & keep].into_iter().enumerate() {
                    v.store(p.add((pl::C + q) * WORDS));
                }
                let lost = r8 & !k3 & ((k2 & (k0 ^ k1)) | !(k0 | k1 | k2)) & real;
                name.store(p.add(pl::NAME * WORDS));
                ((operand & !of) | lost).store(p.add(pl::DONE * WORDS));
                closing.store(p.add(pl::CLOSING * WORDS));
                (name & pdot).store(p.add(pl::DOTTED * WORDS));
                pkey.store(p.add(pl::PNK * WORDS));
                of.store(p.add(pl::OF * WORDS));
                (openc | comma).next(&mut w.openc).store(p.add(pl::POC * WORDS));
                let class = r8 & k01 & !(k2 | k3);
                let var = (r8 & !k3 & k2 & !(k0 | k1)) | (ra & ident1 & !k0) | lett;
                let pdecl = (((var | class) & real) | function).next(&mut w.decl);
                (pdecl | arrow.back(ahead(k::Arrow))).store(p.add(pl::PBIND * WORDS));
                (rbrace | comma | eqs).back(or(ahead(k::RBrace), or(ahead(k::Comma), ahead(k::Eq)))).store(p.add(pl::ALONE * WORDS));
                // `in instanceof case extends default` and templates continue or end something.
                let goes_on = (r9 & k2 & !(k3 | k1)) | case | default | (r8 & k3 & k2 & k0 & !k1);
                let bang = !k7 & ((k5 & k4 & !k3 & k12 & k0) | (k6 & k4 & k1 & !(k0 | k2 | k3)));
                let tpl = low & lit & !(k12 & !k0);
                ((operand & !tpl) | (k7 & !goes_on) | bang | spread).store(p.add(pl::START * WORDS));
                let member = openc | ques | case | semi | doelse | (colon & !closing) | (modifier & real);
                if CHECK {
                    let export = r8 & k3 & k2 & !(k0 | k1);
                    (member | (export & real)).store(p.add(pl::MEMBER * WORDS));
                    let word = toid | (low & k1 & !(k0 | k2 | k3));
                    let nodot = pdot & !(word | (bopen & (k1 ^ k2)));
                    let extends = r8 & k3 & k2 & k0 & !k1;
                    let nodecl = pdecl & !(word | bopen | star | extends);
                    (nodot | nodecl).store(p.add(pl::BAD * WORDS));
                } else {
                    member.store(p.add(pl::MEMBER * WORDS));
                }
                (open | function).store(p.add(pl::TAKE * WORDS));
                P::none().store(p.add(pl::ASI * WORDS));
            }
            if mask(eq(max(deepest, b(MAX_DEPTH)), b(MAX_DEPTH))) != !0 || at!(l.s, l.n - 1) != 0 {
                return Err(Stop::Fallback(0, "brackets"));
            }
            for j in l.n..l.n + 96 {
                put!(l.s, j, 0);
            }
            Ok(())
        }
    }

    /// `let` as a name: which of the tokens in `odd` join the names.
    #[cold]
    #[inline(never)]
    unsafe fn lets(l: &L, i: usize, names: P, odd: P) -> P {
        unsafe {
            let (mut v, mut m) = ([0u64; WORDS], [0u64; WORDS]);
            names.store(v.as_mut_ptr());
            odd.store(m.as_mut_ptr());
            for (w, m) in m.iter_mut().enumerate() {
                while *m != 0 {
                    let j = w * 64 + m.trailing_zeros() as usize;
                    let a = at!(l.k, i + j + 1);
                    if !(a == k::IdentEscaped || matches!(a, k::KwStatic | k::KwAsync | k::KwAwait | k::KwOf | k::KwFrom | k::KwAs | k::KwYield)) {
                        v[w] |= 1 << (j % 64);
                    }
                    *m &= *m - 1;
                }
            }
            P::load(v.as_ptr())
        }
    }

    /// `[key]: value` against `a ? [b] : c`, `case a: label:` against `a ? b ? c : d : e`.
    /// Takes the colons that close nothing out of `closing`.
    #[cold]
    #[inline(never)]
    unsafe fn colons(l: &L, i: usize, closing: P, odd: P) -> P {
        unsafe {
            let (mut keep, mut ms) = ([0u64; WORDS], [0u64; WORDS]);
            closing.store(keep.as_mut_ptr());
            odd.store(ms.as_mut_ptr());
            let kind = |j: usize| at!(l.k, j);
            let is_open = |c: u8| matches!(c, k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked);
            let is_close = |c: u8| matches!(c, k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked);
            for w in 0..WORDS {
                while ms[w] != 0 {
                    let at = ms[w].trailing_zeros() as usize;
                    ms[w] &= ms[w] - 1;
                    let colon = i + w * 64 + at;
                    if colon == 0 {
                        continue;
                    }
                    if kind(colon - 1) == k::RBracket {
                        let mut j = colon - 1;
                        let mut open = 0i32;
                        loop {
                            open += is_close(kind(j)) as i32 - is_open(kind(j)) as i32;
                            if open == 0 || j == 0 {
                                break;
                            }
                            j -= 1;
                        }
                        if j > 0 && matches!(kind(j - 1), k::LBrace | k::Comma) {
                            keep[w] &= !(1 << at);
                        }
                    } else {
                        // Is the colon before the name one of a conditional?
                        let mut pending = 0;
                        let mut open = 0i32;
                        let mut conditional = false;
                        let mut j = colon.saturating_sub(2);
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
                        if !conditional {
                            keep[w] &= !(1 << at);
                        }
                    }
                }
            }
            P::load(keep.as_ptr())
        }
    }

    /// Links openers and closers, see `skel3`, and functions to the token in front of their parameters.
    #[inline(never)]
    unsafe fn links(&mut self, l: L) {
        unsafe {
            let count = flatten(&self.brackets[..l.words], l.list);
            let mut open = [(l.n + 32) as u32; 260];
            let open = open.as_mut_ptr();
            // Three stores per event. Two would do, one of them to an address that depends on the kind of event; that is
            // 2.4 times slower, because the next load from `open` has to wait until the address is known.
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let outer = *l.b.add(i).add(S - 1) as usize;
                let o = at!(open, outer);
                put!(l.link, i, o);
                put!(l.link, o as usize, i as u32);
                put!(open, outer + 1, i as u32);
            }
            let fns = flatten_sparse(&self.fns[..l.words], l.list);
            for e in 0..fns {
                let i = at!(l.list, e) as usize;
                let (a, c) = (at!(l.k, i + 1), at!(l.k, i + 2));
                let star = a == k::Star;
                put!(l.link, i, (i + (a != k::LParen) as usize + (star & (c != k::LParen)) as usize) as u32);
                put!(l.cl, i, if star { sc::FNG } else { k::KwFunction });
            }
        }
    }

    #[inline(never)]
    unsafe fn openers(&mut self, l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let count = flatten(&self.events[..l.words], l.list);
            let tb = self.tables;
            let mut ctxs = [0u32; 260];
            ctxs[0] = cb::STMT as u32;
            let ctxs = ctxs.as_mut_ptr();
            let mut fits = !0u64;
            count!("openers and keywords", count);
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let here = l.b.add(i);
                // Keywords have no link yet; the mask keeps what is read for them inside the arena.
                let q = at!(l.link, i) as usize & (MAX_TOKENS - 1);
                let there = l.b.add(q);
                let d = *here.add(S - 1) as usize;
                let ctx = at!(ctxs, d);
                // Two loads: the first byte may just have been stored.
                let before = *here.add(CL - 1) as usize;
                let own = *here.add(CL) as usize;
                let idx = *tb.st.get_unchecked(before) as usize
                    + *tb.ki.get_unchecked(own) as usize
                    + *tb.la.get_unchecked(*there.add(CL + 1) as usize) as usize
                    + ctx as usize;
                let mut row = *tb.t.get_unchecked(idx) as u32;
                if unlikely(row & 255 == 0) {
                    let copy = l;
                    let o = (row >> 8) as u8;
                    count!(if o == op::R_KW { crate::count::kind_name(at!(l.k, i)) } else { crate::count::RARE_NAMES[(o - op::RARE) as usize & 15] });
                    if o == op::R_KW {
                        self.keyword(&copy, t, i, d, CX[(ctx & 15) as usize])?;
                        continue;
                    }
                    row = tb.row[self.rare(&copy, t, i, q, o, CX[(ctx & 15) as usize])? as usize & 63] as u32;
                }
                fits &= *tb.closes.get_unchecked(own) >> (at!(l.k, q) & 63);
                // In this order: `function (` has both in one place.
                put!(l.x, q, (row >> 4) as u8 & 0xF0 | ctx as u8);
                put!(l.x, i, row as u8);
                *there.add(CL) = (row >> 8) as u8;
                put!(ctxs, d + 1, row & 15);
            }
            if fits & 1 == 0 {
                return Err(Stop::Fallback(0, "bracket kinds"));
            }
            Ok(())
        }
    }

    #[inline(never)]
    fn newline(t: &Tape, i: usize) -> bool {
        count!("newline checks");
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
                st::OPEN | st::SEMI | st::STMT | st::COLON | st::EXPORT | st::EXPDEF | st::VALUE | st::N1 | st::N2 | st::NSTAR | st::DWEND | st::ARROWEND
            )
    }

    /// The opener table asked for a look around.
    #[inline(never)]
    unsafe fn rare(&mut self, l: &L, t: &Tape, i: usize, q: usize, o: u8, ctx: u8) -> Result<u8, Stop> {
        unsafe {
            let link = |j: usize| at!(l.link, j) as usize;
            match o {
                op::R_CLASS => {
                    // `class A extends b.c(d) {`
                    let mut j = i - 1;
                    for _ in 0..64 {
                        match l.c(j) {
                            cls::CLASS => {
                                let decl = Self::statement_start(ctx, l.state(j.wrapping_sub(1)));
                                l.set_role(j, if decl { CLASS_DECL } else { CLASS_EXPR });
                                put!(l.link, j, q as u32 + 1);
                                return Ok(if decl { op::CLASS_D } else { op::CLASS_E });
                            }
                            cls::EXTENDS => put!(l.link, j, i as u32),
                            cls::RP | cls::RB | cls::RC | cls::TT => j = link(j),
                            cls::SEMI | cls::LP | cls::LB | cls::LC | cls::TH | cls::EOF => break,
                            _ => {}
                        }
                        if j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if Self::newline(t, i) && (ctx == cx::STMT || ctx == cx::SWITCH) {
                        l.boundary(i);
                        return Ok(op::BLOCK);
                    }
                    if at!(l.k, i - 1) == k::RParen && (ctx == cx::OBJECT || ctx == cx::CLASS) {
                        let o = link(i - 1);
                        if at!(l.k, o - 1) >= 128
                            && Self::member_start(ctx, l.state(o - 2))
                            && (o + 1..i - 1).all(|j| l.c(j) > cls::TT)
                        {
                            l.as_name(o - 1);
                            l.set_role(o - 1, KEY);
                            put!(l.x, o, PARAMS);
                            return Ok(op::FNB_M);
                        }
                    }
                    Err(Stop::Fallback(i as u32, "brace after a value"))
                }
                crate::skel2_tables::op2::R_CASE => {
                    if ctx == cx::SWITCH && Self::newline(t, i) {
                        l.boundary(i);
                        return Ok(op::CASE);
                    }
                    Err(Stop::Fallback(i as u32, "case"))
                }
                op::R_COMMA => {
                    // `var a, [b] = c` against `a, [b] = c`
                    let mut j = i - 1;
                    let array = at!(l.k, i) == k::LBracket;
                    loop {
                        match l.c(j) {
                            cls::VAR => return Ok(if array { op::ARRBIND } else { op::OBJBIND }),
                            cls::RP | cls::RB | cls::RC | cls::TT => j = link(j),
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
                    if at!(l.k, i - 2) != k::Star {
                        return Ok(op::PARAMS_M);
                    }
                    if Self::member_start(ctx, l.state(i - 3)) {
                        l.set_role(i - 2, METHOD_STAR);
                        l.set_role(i - 1, KEY);
                        return Ok(op::PARAMS_M);
                    }
                    Ok(op::CALL)
                }
                op::R_STAR => {
                    if Self::member_start(ctx, l.state(i - 2)) {
                        l.set_role(i - 1, METHOD_STAR);
                        return Ok(op::COMPUTED);
                    }
                    Ok(op::ARRAY)
                }
                op::R_GETSET => {
                    // `get [key]() {`
                    let text = t.text(i - 1);
                    if ctx == cx::CLASS && Self::newline(t, i) && text != "get" && text != "set" {
                        l.boundary(i);
                        return Ok(op::COMPUTED);
                    }
                    if text != "get" && text != "set" {
                        return Err(Stop::Fallback(i as u32, "bracket after a member name"));
                    }
                    l.set_role(i - 1, if text == "get" { GET } else { SET });
                    Ok(op::COMPUTED)
                }
                op::R_KWNAME => {
                    // `delete(key) {` in a class or object
                    if at!(l.k, i - 1) >= 128 && Self::member_start(ctx, l.state(i - 2)) {
                        l.as_name(i - 1);
                        l.set_role(i - 1, KEY);
                        return Ok(op::PARAMS_M);
                    }
                    let la = (self.tables.la[at!(l.cl, q + 1) as usize] >> 10) as u8;
                    let o = open_role(0, la, cx::LIST, l.state(i - 1));
                    if o >= op::RARE { Err(Stop::Fallback(i as u32, "keyword before a parenthesis")) } else { Ok(o) }
                }
                _ => Err(Stop::Fallback(i as u32, "opener")),
            }
        }
    }

    /// Contextual and rare keywords, visited in token order between the openers.
    #[inline(never)]
    unsafe fn keyword(&mut self, l: &L, t: &Tape, i: usize, d: usize, ctx: u8) -> Result<(), Stop> {
        unsafe {
            let next = l.c(i + 1);
            let raw_before = at!(l.cl, i.wrapping_sub(1));
            let before = l.state(i.wrapping_sub(1));
            const ENDS_NAME: [u8; 6] = [cls::LP, cls::EQ, cls::SEMI, cls::RC, cls::COMMA, cls::COLON];
            match l.c(i) {
                cls::FN => {
                    // With a star
                    let decl = Self::statement_start(ctx, before);
                    let state = if decl { sc::FND } else { sc::FNE };
                    let named = at!(l.k, i + 2) != k::LParen;
                    l.set_role(i, if decl { FN_DECL } else { FN_EXPR });
                    l.set_role(i + 1, FN_STAR);
                    put!(l.cl, i + 1, state);
                    if named {
                        put!(l.cl, i + 2, state);
                        l.set_role(i + 2, BIND);
                    }
                }
                cls::DO if next == cls::LP && matches!(ctx, cx::OBJECT | cx::CLASS) => {
                    if !Self::member_start(ctx, before) {
                        return Err(Stop::Fallback(i as u32, "do"));
                    }
                    l.as_name(i);
                    l.set_role(i, KEY);
                }
                cls::DO => {
                    let w = if next == cls::LC { at!(l.link, i + 1) as usize + 1 } else { Self::skip_statement(l, i + 1, 0) };
                    if at!(l.k, w) != k::KwWhile || at!(l.k, w + 1) != k::LParen {
                        return Err(Stop::Fallback(w as u32, "do without while"));
                    }
                    l.set_role(w, DO_WHILE);
                    let e = at!(l.link, w + 1) as usize + 1;
                    if at!(l.k, e) == k::Semi {
                        l.set_role(e, SEMI);
                    }
                }
                cls::ASYNC if l.c(i - 1) == cls::FN || at!(l.k, i - 1) == k::Star && l.c(i - 2) == cls::FN => {
                    // The name of a function; its state has been set with the function's.
                    let state = at!(l.cl, i);
                    l.as_name(i);
                    put!(l.cl, i, state);
                }
                cls::ASYNC => {
                    let line = Self::newline(t, i + 1);
                    let member = matches!(ctx, cx::OBJECT | cx::CLASS) && Self::member_start(ctx, before);
                    if !line && next == cls::FN {
                        put!(l.cl, i, raw_before);
                    } else if !line && next == cls::ID && l.c(i + 2) == cls::ARROW {
                        put!(l.cl, i, k::Eq);
                    } else if !line && !member && next == cls::LP && l.c(at!(l.link, i + 1) as usize + 1) == cls::ARROW {
                    } else if member && !line && !ENDS_NAME.contains(&next) {
                        if ctx == cx::OBJECT && matches!(next, cls::ID | cls::STR | cls::NUM | cls::PRIV) {
                            l.set_role(i + 1, KEY);
                        }
                    } else {
                        l.as_name(i);
                    }
                }
                cls::STATIC => {
                    if !(ctx == cx::CLASS && Self::member_start(ctx, before) && !ENDS_NAME.contains(&next)) {
                        l.as_name(i);
                    }
                }
                cls::IMPORT => match next {
                    cls::LP => {
                        l.set_role(i, IMPORT_CALL);
                        put!(l.cl, i, sc::STATE | sc::VALUE);
                    }
                    cls::DOT => {
                        l.set_role(i, META);
                        put!(l.cl, i, sc::STATE | sc::VALUE);
                    }
                    _ => {
                        if !Self::statement_start(ctx, before) {
                            return Err(Stop::Fallback(i as u32, "import"));
                        }
                        self.patch.push(i as u32)
                    }
                },
                cls::EXPORT => {
                    if !matches!(next, cls::LC | cls::STAR | cls::VAR | cls::FN | cls::CLASS | cls::ASYNC | cls::DEFAULT) {
                        return Err(Stop::Fallback(i as u32, "export"));
                    }
                    if matches!(next, cls::LC | cls::STAR) {
                        self.patch.push(i as u32);
                    }
                }
                cls::DEFAULT => {
                    if before == st::EXPORT {
                        l.set_role(i, EXPORT_DEFAULT);
                    } else if next == cls::COLON && ctx == cx::SWITCH {
                        if before != st::OPEN && before != st::STMT {
                            if !Self::newline(t, i) {
                                return Err(Stop::Fallback(i as u32, "default"));
                            }
                            l.boundary(i);
                        }
                        l.set_role(i, DEFAULT_CASE);
                        l.set_role(i + 1, CASE_COLON);
                        put!(l.cl, i + 1, sc::STATE | sc::STMT);
                    } else if next == cls::COLON {
                        l.as_name(i);
                        l.set_role(i, KEY);
                    } else if at!(l.k, i + 1) == k::KwAs
                        || *l.k.add(i).sub(1) == k::KwAs
                        || matches!(next, cls::COMMA | cls::RC) && matches!(l.c(i - 1), cls::COMMA | cls::LC) && ctx == cx::SPECS
                    {
                        // `export { default as a, b as default, default }`
                        l.as_name(i);
                    } else if next == cls::LP && matches!(ctx, cx::OBJECT | cx::CLASS) && Self::member_start(ctx, before)
                        || ctx == cx::CLASS && Self::member_start(ctx, before) && matches!(next, cls::EQ | cls::SEMI | cls::RC)
                    {
                        // `{ default() {} }`, `class { default = 1 }`
                        l.as_name(i);
                        l.set_role(i, KEY);
                    } else {
                        return Err(Stop::Fallback(i as u32, "default"));
                    }
                }
                cls::AWAIT => {
                    if l.c(i.wrapping_sub(1)) == cls::FOR {
                        l.set_role(i, FOR_AWAIT);
                        put!(l.cl, i, k::KwFor);
                    } else if !(t.module || Self::inside(l, t, i, d, cls::ASYNC)) {
                        return Err(Stop::Fallback(i as u32, "await as a name"));
                    }
                }
                cls::YIELD => {
                    if !Self::inside(l, t, i, d, cls::STAR) {
                        return Err(Stop::Fallback(i as u32, "yield as a name"));
                    }
                    if next == cls::STAR {
                        l.set_role(i + 1, YIELD_STAR);
                        put!(l.cl, i + 1, k::Eq);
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
            match l.c(j) {
                cls::LC => link(j) + 1,
                cls::IF => {
                    let e = Self::skip_statement(l, link(j + 1) + 1, nested + 1);
                    if l.c(e) == cls::ELSE { Self::skip_statement(l, e + 1, nested + 1) } else { e }
                }
                cls::FOR | cls::WHILE | cls::WITH => {
                    let open = j + 1 + (l.c(j + 1) == cls::AWAIT) as usize;
                    Self::skip_statement(l, link(open) + 1, nested + 1)
                }
                cls::SWITCH => link(link(j + 1) + 1) + 1,
                cls::TRY => {
                    let mut e = link(j + 1) + 1;
                    if l.c(e) == cls::CATCH {
                        e = if l.c(e + 1) == cls::LP { link(link(e + 1) + 1) + 1 } else { link(e + 1) + 1 };
                    }
                    if l.c(e) == cls::FINALLY { link(e + 1) + 1 } else { e }
                }
                cls::DO => {
                    let w = Self::skip_statement(l, j + 1, nested + 1);
                    let e = link(w + 1) + 1;
                    e + (l.c(e) == cls::SEMI) as usize
                }
                _ => loop {
                    match l.c(j) {
                        cls::SEMI => return j + 1,
                        cls::EOF | cls::RC | cls::WHILE => return j,
                        cls::LP..=cls::TH => j = link(j) + 1,
                        _ => j += 1,
                    }
                },
            }
        }
    }

    /// Whether an operand is complete behind token `j`.
    unsafe fn done(l: &L, j: usize) -> bool {
        unsafe {
            matches!(
                l.state(j),
                st::VALUE | st::N1 | st::N2 | st::NSTAR | st::KEYEND | st::BINDEND | st::ARROWEND | st::BRK
            )
        }
    }

    /// Whether the body of the arrow function at `a` ends before `i` in the same frame.
    unsafe fn ended(l: &L, t: &Tape, a: usize, i: usize) -> bool {
        unsafe {
            if l.c(a + 1) == cls::LC {
                return true;
            }
            let mut j = a + 1;
            loop {
                let c = l.c(j);
                j = if c <= cls::CASE || c == cls::QUES { at!(l.link, j) as usize + 1 } else { j + 1 };
                if j > i {
                    return false;
                }
                let c = l.c(j);
                if Self::done(l, j - 1) && c > cls::POW && c < cls::LBL && Self::newline(t, j) {
                    return true;
                }
            }
        }
    }

    /// Whether the function around token `i` is async (`mark` = `ASYNC`) or a generator (`STAR`).
    unsafe fn inside(l: &L, t: &Tape, i: usize, d: usize, mark: u8) -> bool {
        unsafe {
            let is_mark = |j: usize| l.c(j) == mark;
            // An arrow without braces shares the frame.
            let arrow = |a: usize| -> bool {
                let head = if l.c(a - 1) == cls::RP { at!(l.link, a - 1) as usize } else { a - 1 };
                head > 0 && is_mark(head - 1)
            };
            let mut j = i;
            let mut comma = false;
            let mut depth = d;
            while j > 0 {
                j -= 1;
                let c = l.c(j);
                match c {
                    cls::RP | cls::RB | cls::RC | cls::TT => {
                        j = at!(l.link, j) as usize;
                        continue;
                    }
                    cls::ARROW if !comma && !Self::ended(l, t, j, i) => return arrow(j),
                    cls::SEMI | cls::COMMA => comma = true,
                    _ => {}
                }
                if (at!(l.s, j) as usize) != depth || *l.s.offset(j as isize - 1) as usize != depth.wrapping_sub(1) {
                    continue;
                }
                // `j` opens the frame.
                depth -= 1;
                comma = false;
                let r = at!(l.x, j);
                if r == FNBODY {
                    if l.c(j - 1) == cls::ARROW {
                        return arrow(j - 1);
                    }
                    let params = at!(l.link, j - 1) as usize;
                    // `async function* name(`, `async *[key](`, `static async name(`
                    let mut j = params - 1;
                    if l.c(j) == cls::RB {
                        j = at!(l.link, j) as usize - 1;
                    } else if !matches!(l.c(j), cls::STAR | cls::FN) {
                        j -= 1;
                    }
                    for _ in 0..3 {
                        if is_mark(j) {
                            return true;
                        }
                        if !matches!(l.c(j), cls::STAR | cls::FN) || j == 0 {
                            return false;
                        }
                        j -= 1;
                    }
                    return false;
                }
                if matches!(r, PARAMS | ARROW_PARAMS | CLASS_BODY | STATIC_BLOCK) {
                    return false;
                }
            }
            false
        }
    }

    /// Everything that is not a bracket, 256 tokens at a time.
    #[inline(never)]
    unsafe fn planes2<const MODE: u8>(&mut self, l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            // The file is a frame of statements.
            let (mut c0, mut c1, mut c2, mut c3) = (0, 0, 1, 0);
            let no = P::none();
            let first = P::last();
            let (mut w_oper, mut w_done, mut w_start, mut w_spread, mut w_colon, mut w_decl) = (no, no, first, no, no, no);
            let (mut w_ret, mut w_heads, mut w_needb, mut w_f3, mut w_seq, mut w_lit, mut errors) = (no, no, no, no, no, no, no);
            for j in 0..l.blocks {
                let i = j * WIDE;
                let p = l.pl.add(j * PS);
                let ld = |q: usize| P::load(p.add(q * WORDS));
                let [k0, k1, k2, k3, k4, k5, k6, k7]: [P; 8] = core::array::from_fn(ld);
                let open = P::load(l.open.add(j * WORDS));
                let close = P::load(l.close.add(j * WORDS));
                let x = s2p(l.x.add(i)).map(P);
                let events = open | close;
                let others = !events;
                // The context every token stands in
                let f0 = (x[0] & events).fill(others, &mut c0);
                let f1 = (x[1] & events).fill(others, &mut c1);
                let f2 = (x[2] & events).fill(others, &mut c2);
                let f3 = (x[3] & events).fill(others, &mut c3);
                let keyed = f3 & f1;
                let rests = f3 & f2;
                let binds = rests & f0;
                let bind_object = binds & f1;
                let class = f3 & f0 & !(f1 | f2);
                let object = keyed & !f2;
                let decl = f2 & !f3;
                let forhead = decl & f1;
                // What closers leave behind
                let value = close & x[7] & !x[6];
                let fresh = close & x[6] & !x[7];
                let target = value & x[5];

                let p2 = k5 & !(k4 | k7);
                let four = p2 & k3 & !k2;
                let semi = four & !(k0 | k1);
                let comma = four & k0 & !k1;
                let closing = ld(pl::CLOSING);
                let colon = four & k1 & !(k0 | closing);
                let ques = four & k0 & k1;
                let spread = p2 & k0 & k1 & k2 & !k3;
                let p3 = k5 & k4;
                let k03 = !(k0 | k1);
                let eqs = p3 & k2 & !k3 & k03;
                let incdec = p3 & k3 & k1 & (k0 ^ k2);
                let sign = p3 & k3 & (k0 ^ k1) & (k1 ^ k2);

                let of = ld(pl::OF);
                let for_of = of & forhead;
                let name = ld(pl::NAME) & !for_of;
                // Operands that are complete behind a token
                let operand = ld(pl::DONE) | (of & !forhead) | value;
                let post = incdec & operand.next(&mut w_oper);
                let done = (operand | post).next(&mut w_done);
                let start = (ld(pl::MEMBER) | fresh).next(&mut w_start);
                let behind = ld(pl::POC);

                let key = name & ((behind & keyed) | ((done | start) & class) | (ld(pl::PNK) & object));
                let pcolon = (colon & !decl).next(&mut w_colon);
                let bind = name
                    & ((behind & binds & !f1)
                        | (spread.next(&mut w_spread) & binds)
                        | (pcolon & bind_object)
                        | ld(pl::PBIND));
                let short = name & behind & keyed & ld(pl::ALONE);
                let short_bind = short & bind_object;
                let tpl = !(k5 | k6 | k7) & ((k1 & k2 & k0 & !(k3 | k4)) | (k4 & k1 & k0 & !(k2 | k3)));
                let tagged = tpl & done;
                let given = eqs & (key | bind | short | target).next(&mut w_decl);

                // Roles: the kind, unless something above applies
                let named = ld(pl::DOTTED) | key | bind | short | tagged;
                let take = ld(pl::TAKE);
                let clear = !(named | take);
                let r0 = (k0 & clear) | (key & !short_bind) | tagged | closing;
                let r1 = (k1 & clear) | ((bind | short) & !short_bind);
                let r2 = (k2 & clear) | short_bind | tagged;
                let r3 = k3 & clear;
                let r4 = k4 & clear;
                let r5 = (k5 & clear) | named;
                let r6 = (k6 & clear) | named;
                let r7 = k7 & !take;
                let for_semi = semi & forhead;
                let init = given & decl;
                let field = given & class;
                let r0 = r0 ^ (given & !(init | field)) | for_of;
                let r1 = r1 ^ (for_semi | field);
                let r2 = r2 ^ for_semi;
                let signed = sign & !done;
                let r6 = r6
                    | (comma & f3)
                    | (spread & rests)
                    | (semi & (start | forhead))
                    | (colon & decl)
                    | given
                    | signed
                    | (incdec & !post)
                    | (closing & fresh);
                // `in` and `of` of a loop head
                let relin = k7 & k4 & k2 & !(k5 | k3 | k1);
                let mut for_in = relin & !k0 & forhead;
                if unlikely(for_in.any()) {
                    count!("for in");
                    for_in = Self::heads(&l, i, for_in);
                }
                let loops = for_in | for_of;
                let r2 = r2 & !for_in;
                let r7 = r7 & !for_in;
                let r5 = r5 | loops;
                let r6 = r6 | loops;
                let r4 = r4 | for_of;
                let role = [
                    r0 | (x[0] & take),
                    r1 | (x[1] & take),
                    r2 | (x[2] & take),
                    r3 | (x[3] & take),
                    r4 | (x[4] & take),
                    (r5 & !take) | (x[5] & take),
                    (r6 & !take) | (x[6] & take),
                    r7 | (x[7] & take),
                ];
                p2s(role.map(|p| p.0), l.role.add(i), |a, _| a);

                // How tightly a token binds
                let middle = !(k5 | k6 | k7) & k0 & !k1 & ((k3 & !k4) | (k4 & k2));
                let term = close | semi | loops | middle | ld(pl::ASI);
                let m = levels([k0, k1, k2, k3], p2, p3, k6 & !k4, k6 & k4);
                let v0 = m[0] | term;
                let v1 = m[1] | relin | term;
                let v2 = (m[2] & !signed) | relin | term;
                let v3 = m[3] | term;
                p2s([v0.0, v1.0, v2.0, v3.0, no.0, no.0, no.0, no.0], l.lv.add(i), |a, _| a);

                // Work for the scalar passes
                let infix = (v0 | v1 | v2 | v3) & !(term | comma | ques);
                let bang = (p3 & !k3 & k2 & k1 & k0) | (k6 & k4 & !(k3 | k2) & k1 & !k0);
                let r8 = k7 & !(k4 | k5);
                let r9 = k7 & k4 & !k5;
                let ra = k7 & k5;
                let unary = bang | signed | (incdec & !post) | (r8 & k3 & !k2 & k03) | (r9 & k3 & k2 & k1 & k0) | (ra & !(k1 | k2) & (k0 ^ k3));
                (infix | unary | (closing & !fresh) | loops).store(l.m_op.add(j * WORDS));
                let var = (r8 & !k3 & k2 & k03) | (ra & !(k3 | k1) & !(k0 ^ k2));
                let kws = var | (r9 & k3 & k03) | (r9 & !k3 & k2 & k1 & !k0) | (ra & !k3 & k2 & k03) | (colon & decl & !take);
                kws.store(l.m_kw.add(j * WORDS));

                // Two operands in a row: a statement ended without a semicolon, or a modifier.
                let gap = ld(pl::START) & done & !for_of;
                if MODE > 0 {
                    let p4 = k6 & !k4;
                    let p5 = k6 & k4;
                    let k01 = k0 & k1;
                    // Operators that need an operand in front
                    let infix = (p3 & !(k1 ^ k3 ^ (!(k0 & k2) & (k1 | k3))))
                        | (p4 & (k0 | k1 | k2 | k3))
                        | (p5 & (k2 | !(k0 ^ k1) | (k0 ^ k3)))
                        | (p2 & (k2 | k01) & (k3 | (!k0 & k1)))
                        | relin;
                    let after_ret = ((r9 & k3 & !k2 & k03) | (ra & k2 & !k3 & k03)).next(&mut w_ret);
                    let frame = decl & !f1;
                    let rbrace = close & k5 & !(k1 | k2 | k3);
                    let ends = close | middle;
                    let free = done | behind;
                    let round = f3 | (x[3] & events);
                    let round = round.next(&mut w_f3);
                    // Statement keywords; `import` can be more
                    let kst = (r8 & !(k0 ^ k3 ^ ((k1 ^ k2) & (k3 | (k0 & !k1))))) | (r9 & !k0 & (!k2 | k3)) | (ra & !k3 & !(k2 ^ (k0 & !k1)));
                    let heads = ((r9 & !(k0 | k2) & (k1 | !k3)) | (ra & k1 & !k2)).next(&mut w_heads);
                    let body = (close & ((x[7] & x[6]) | (x[4] & !(x[5] | x[6] | x[7])))) | (r9 & k3 & k2 & k1 & !k0) | (r8 & k3 & k2 & k01);
                    let needb = body.next(&mut w_needb);
                    let lparen = open & k5 & k1;
                    let lbrace = open & k5 & !(k1 | k2 | k3);
                    let eof = !(k0 | k1 | k2 | k3 | k4 | k5 | k6 | k7);
                    let assign = (p3 & k2 & !(k0 ^ (k1 & (!k0 | k3)))) | (p4 & (k0 ^ ((k0 ^ k1) & (!k2 | k3)))) | (p5 & (k0 ^ k3 ^ (k2 | k01))) | (p2 & k3 & k2 & k1 & !k0) | incdec;
                    let low = !(k5 | k6 | k7);
                    let literal = (low & operand & !((k0 ^ k1) & !(k2 | k3))) | (r9 & k0 & (k3 ^ (k1 & k2))) | (r8 & k3 & k2 & k1 & !k0);
                    let behind_literal = literal.next(&mut w_lit);
                    let rules = [
                        ld(pl::BAD),
                        semi & !(done | start | after_ret),
                        semi & !(decl | class),
                        comma & class,
                        ends & !(free | start | after_ret),
                        ends & behind & !(rbrace | round),
                        kst & !(start | done | after_ret),
                        kst & !(frame | (forhead & var & behind)),
                        spread & !(behind & f3 & (f2 | !f0)),
                        colon & !(decl & !f1 | keyed),
                        needb & !lbrace,
                        // An operand is missing behind the colon of a property or the comma operator
                        ends & (pcolon | (comma & !f3).next(&mut w_seq)),
                        // `1 = a`, `"a": b`
                        behind_literal & (assign | (colon & decl)),
                        binds & !f1 & behind & literal,
                        object & behind & others & !(name | spread | (p4 & !(k0 | k1 | k2 | k3)) | (ra & k2 & k01)),
                        eof & !(done | start | after_ret | ld(pl::CLOSING)),
                    ];
                    // Where a closer look decides
                    let odd = (infix & !done)
                        | (comma & !(done | (object & start & !(behind | pcolon))))
                        | (ends & start & !(behind | rbrace))
                        | (ends & after_ret & !rbrace)
                        | (colon & !ld(pl::PNK))
                        | (heads & !lparen)
                        | (p4 & !(k0 | k1 | k2 | k3 | done))
                        | (kst & after_ret);
                    let mut bad = rules.into_iter().fold(no, |a, b| a | b);
                    if unlikely(odd.any()) {
                        bad = bad | self.look(&l, t, i, odd);
                    }
                    if i + WIDE > l.n {
                        bad = bad & P::upto(l.n - i);
                    }
                    if MODE == 2 {
                        for (r, p) in rules.into_iter().enumerate() {
                            let p = if i + WIDE > l.n { p & P::upto(l.n - i) } else { p };
                            self.fired |= (p.any() as u32) << r;
                            let mut v = [0u64; WORDS];
                            p.store(v.as_mut_ptr());
                            for (w, mut v) in v.into_iter().enumerate() {
                                while v != 0 {
                                    self.seen.push((r as u8, (i + w * 64) as u32 + v.trailing_zeros()));
                                    v &= v - 1;
                                }
                            }
                        }
                    }
                    errors = errors | bad;
                    // The patches check what is between the braces of imports and exports.
                    let gap = gap & !(keyed & f0 & !f2);
                    if unlikely(gap.any()) {
                        self.gaps::<true>(&l, t, i, gap, frame | class)?;
                    }
                } else if unlikely(gap.any()) {
                    self.gaps::<false>(&l, t, i, gap, no)?;
                }
            }
            if MODE > 0 && errors.any() {
                return Err(Stop::Fallback(0, "error plane"));
            }
            for j in 0..96 {
                put!(l.lv, l.n + j, lvl::TERM);
            }
            for j in 0..32 {
                put!(l.role, l.n + j, NONE);
            }
            let keep = (1u64 << (l.n % 64)) - 1;
            for m in [l.m_op, l.m_kw] {
                *m.add(l.words - 1) &= keep;
            }
            Ok(())
        }
    }

    /// Which `in` of a loop head belong to the loop: the first one, unless a semicolon is in front.
    #[inline(never)]
    unsafe fn heads(l: &L, i: usize, all: P) -> P {
        unsafe {
            let mut v = [0u64; WORDS];
            all.store(v.as_mut_ptr());
            for w in 0..WORDS {
                let mut m = v[w];
                while m != 0 {
                    let mut j = i + w * 64 + m.trailing_zeros() as usize;
                    while j > 0 {
                        j -= 1;
                        let (inner, outer) = (at!(l.s, j), *l.s.add(j).sub(1));
                        if inner > outer {
                            break;
                        }
                        if inner < outer {
                            j = at!(l.link, j) as usize;
                        } else if matches!(at!(l.k, j), k::Semi | k::KwIn) || *l.plane(pl::OF, j) >> (j % 64) & 1 == 1 {
                            v[w] &= !(m & m.wrapping_neg());
                            break;
                        }
                    }
                    m &= m - 1;
                }
            }
            P::load(v.as_ptr())
        }
    }

    /// Tokens that start something right after a finished operand.
    #[inline(never)]
    unsafe fn gaps<const CHECK: bool>(&mut self, l: &L, t: &Tape, i: usize, gap: P, lines: P) -> Result<(), Stop> {
        unsafe {
            let (mut ms, mut may) = ([0u64; WORDS], [0u64; WORDS]);
            gap.store(ms.as_mut_ptr());
            if CHECK {
                lines.store(may.as_mut_ptr());
            }
            count!("gap blocks");
            for (w, m) in ms.iter_mut().enumerate() {
                while *m != 0 {
                    let j = i + w * 64 + m.trailing_zeros() as usize;
                    *m &= *m - 1;
                    if j >= l.n {
                        return Ok(());
                    }
                    count!("gaps");
                    let prev = *l.k.add(j).sub(1);
                    if matches!(prev, k::PlusPlus | k::MinusMinus) {
                        // `a ++ b`: postfix, or prefix on a new line
                        if Self::newline(t, j - 1) {
                            put!(l.role, j - 1, if prev == k::PlusPlus { PREFIX } else { DECREMENT });
                            self.late.push(j as u32 - 1);
                            put!(l.lv, j - 1, lvl::TERM);
                            continue;
                        }
                    } else if matches!(*l.role.add(j).sub(1), KEY | SHORT) && at!(l.cl, j - 1) & 0x7F & !0x70 == 1 {
                        // `get name`; a class field without a semicolon needs a newline
                        let text = t.text(j - 1);
                        if text == "get" || text == "set" {
                            put!(l.role, j - 1, if text == "get" { GET } else { SET });
                            continue;
                        }
                    } else if matches!(prev, k::KwBreak | k::KwContinue) && l.c(j) == cls::ID && !Self::newline(t, j) {
                        put!(l.role, j, LABEL);
                        continue;
                    }
                    if CHECK && (may[w] >> (j - i - w * 64) & 1 == 0 || !Self::newline(t, j)) {
                        if !Self::in_module_declaration(l, j) {
                            self.fired |= 1 << 31;
                            self.seen.push((31, j as u32));
                            if self.check == 1 {
                                return Err(Stop::Fallback(j as u32, "two operands"));
                            }
                        }
                        continue;
                    }
                    if !CHECK && !Self::newline(t, j) {
                        // Left to the patches: `import a from "b"`
                        continue;
                    }
                    put!(l.lv, j, lvl::TERM);
                }
            }
            Ok(())
        }
    }

    /// `a as b`, `a from "b"` and `"b" with {` in an import or export; those are checked by the patches.
    #[inline(never)]
    unsafe fn in_module_declaration(l: &L, j: usize) -> bool {
        unsafe {
            let (a, b) = (at!(l.k, j - 1), at!(l.k, j));
            if !matches!(a, k::KwAs | k::KwFrom) && !matches!(b, k::KwAs | k::KwFrom | k::KwWith) {
                return false;
            }
            let mut j = j - 1;
            let d = at!(l.s, j);
            for _ in 0..1000 {
                if at!(l.s, j) < d || at!(l.k, j) == k::LBrace {
                    // Out of the braces
                    return j > 0 && matches!(at!(l.k, j - 1), k::KwImport | k::KwExport | k::Comma);
                }
                match at!(l.k, j) {
                    k::KwImport | k::KwExport => return true,
                    k::RBrace => j = at!(l.link, j) as usize,
                    k::Semi => return false,
                    _ => {}
                }
                if j == 0 {
                    return false;
                }
                j -= 1;
            }
            false
        }
    }

    /// Tokens the rules cannot judge: those that are wrong.
    #[cold]
    #[inline(never)]
    unsafe fn look(&mut self, l: &L, t: &Tape, i: usize, odd: P) -> P {
        unsafe {
            let mut ms = [0u64; WORDS];
            odd.store(ms.as_mut_ptr());
            count!("blocks with odd tokens");
            let kind = |j: usize| at!(l.k, j);
            for (w, m) in ms.iter_mut().enumerate() {
                let mut rest = *m;
                while rest != 0 {
                    let bit = rest & rest.wrapping_neg();
                    let j = i + w * 64 + rest.trailing_zeros() as usize;
                    rest &= rest - 1;
                    if j > l.n {
                        *m &= !bit;
                        continue;
                    }
                    if j == 0 {
                        self.fired |= 1 << 30;
                        continue;
                    }
                    count!("odd tokens");
                    let prev = kind(j - 1);
                    let fine = match kind(j) {
                        _ if prev == k::KwReturn && l.c(j) != cls::RP && at!(l.k, j) >= 128 => Self::newline(t, j),
                        k::Dot => matches!(prev, k::KwNew | k::KwImport),
                        k::Star => matches!(prev, k::KwFunction | k::KwYield | k::KwExport | k::KwImport | k::KwAsync | k::KwStatic | k::LBrace | k::RBrace | k::Comma | k::Semi),
                        k::Arrow => prev == k::RParen,
                        k::Comma => prev == k::KwYield || matches!(prev, k::Comma | k::LBracket) && {
                            // A hole: is the frame an array?
                            let d = at!(l.s, j);
                            let mut o = j - 1;
                            while o > 0 && at!(l.s, o) >= d && at!(l.s, o.wrapping_sub(1)) >= d {
                                o = if at!(l.s, o) < at!(l.s, o - 1) { at!(l.link, o) as usize } else { o - 1 };
                            }
                            kind(o) == k::LBracket && at!(l.role, o) & 8 != 0
                        },
                        k::RParen if prev == k::Semi => {
                            let o = at!(l.link, j) as usize;
                            o > 0 && matches!(kind(o - 1), k::KwFor | k::KwAwait)
                        }
                        k::RParen | k::RBracket | k::TemplateMiddle | k::TemplateTail | k::TemplateMiddleCooked | k::TemplateTailCooked | k::Colon
                            if prev == k::KwYield => true,
                        // `[a]: b` and a label behind another colon
                        k::Colon => prev == k::RBracket || j > 1 && prev == k::Ident && kind(j - 2) == k::Colon,
                        k::KwAwait => prev == k::KwFor && kind(j + 1) == k::LParen,
                        k::LBrace => prev == k::KwCatch,
                        _ => false,
                    };
                    if fine {
                        *m &= !bit;
                    } else {
                        self.fired |= 1 << 30;
                        self.seen.push((30, j as u32));
                    }
                }
            }
            P::load(ms.as_ptr())
        }
    }

    /// First token from `j` in the frame at depth `d` whose level is at least `bound`.
    #[inline(always)]
    unsafe fn find(l: L, j: usize, d: u8, bound: u8) -> usize {
        unsafe {
            let p = l.b.add(j);
            let same = eq(b(d), ld(p.add(S - 1)));
            let lv = ld(p.add(LV));
            let m = mask(and(eq(max(lv, b(bound)), lv), same));
            if likely(m != 0) { j + m.trailing_zeros() as usize } else { Self::far(&{ l }, j, d, bound) }
        }
    }

    /// `find` beyond the first 32 tokens, stepping over brackets.
    #[cold]
    #[inline(never)]
    unsafe fn far(l: &L, mut j: usize, d: u8, bound: u8) -> usize {
        unsafe {
            count!("far searches");
            loop {
                let same = eq(b(d), ld(l.s.add(j).sub(1)));
                let lv = ld(l.lv.add(j));
                let m = mask(and(eq(max(lv, b(bound)), lv), same));
                if m != 0 {
                    return j + m.trailing_zeros() as usize;
                }
                // Everything behind the last token of the frame is inside what that token opens.
                let last = j + 31 - mask(same).leading_zeros() as usize;
                j = if at!(l.s, last) > d { at!(l.link, last) as usize + 1 } else { j + 32 };
            }
        }
    }

    /// Right sides of operators, assignments, arrows and conditionals.
    #[inline(never)]
    unsafe fn operators(&mut self, l: L) {
        unsafe {
            let count = flatten_sparse(&self.m_op[..l.words], l.list);
            count!("operators", count);
            let bound = self.tables.bound.as_ptr();
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let q = Self::find(l, i + 1, *l.b.add(i).add(S), at!(bound, at!(l.role, i) as usize));
                put!(l.link, i, q as u32);
            }
            for &i in &self.late {
                let i = i as usize;
                let q = Self::find(l, i + 1, at!(l.s, i), lvl::POW);
                put!(l.link, i, q as u32);
            }
        }
    }

    /// What is left to do for single statements.
    #[inline(never)]
    unsafe fn marks(&mut self, l: L, t: &Tape) -> Result<(), Stop> {
        unsafe {
            let count = flatten_sparse(&self.m_kw[..l.words], l.list);
            count!("marks", count);
            let spans = t.spans.as_ptr();
            for e in 0..count {
                let i = at!(l.list, e) as usize;
                let kind = at!(l.k, i);
                count!(crate::count::mark_name(kind));
                match kind {
                    k::KwVar | k::KwLet | k::KwConst => {
                        let d = at!(l.s, i);
                        let q = Self::find(l, i + 1, d, lvl::COMMA);
                        if unlikely(at!(l.k, q) == k::Comma) {
                            Self::declarators(&{ l }, q, d);
                        }
                    }
                    k::KwReturn | k::KwThrow => {
                        if unlikely((*spans.add(i + 1)).start - (*spans.add(i)).end > 1) && Self::newline(t, i + 1) {
                            // A line break ends `return`.
                            if kind == k::KwThrow || matches!(l.c(i + 1), cls::LC | cls::FN | cls::CLASS | cls::ASYNC) {
                                return Err(Stop::Fallback(i as u32, "line break after return"));
                            }
                        }
                    }
                    k::KwNew => {
                        if at!(l.k, i + 1) == k::Dot {
                            put!(l.role, i, META);
                        } else {
                            Self::callee(&{ l }, i + 1);
                        }
                    }
                    k::KwYield => {
                        let q = Self::find(l, i + 1, at!(l.s, i), lvl::COMMA);
                        put!(l.link, i, q as u32);
                    }
                    k::Colon => put!(l.role, i - 1, LABEL),
                    _ => {}
                }
            }
            Ok(())
        }
    }

    /// The commas of a declaration separate declarators.
    #[inline(never)]
    unsafe fn declarators(l: &L, mut q: usize, d: u8) {
        unsafe {
            count!("declarations with commas");
            while at!(l.k, q) == k::Comma {
                put!(l.role, q, DSEP);
                if at!(l.role, q + 1) == REF {
                    put!(l.role, q + 1, BIND);
                    if at!(l.role, q + 2) == ASSIGN {
                        put!(l.role, q + 2, INIT);
                    }
                }
                q = Self::find(*l, q + 1, d, lvl::COMMA);
            }
        }
    }

    /// The callee of `new` is a member chain; the first call after it is `new`'s own.
    unsafe fn callee(l: &L, mut j: usize) -> usize {
        unsafe {
            let link = |j: usize| at!(l.link, j) as usize;
            match l.c(j) {
                cls::NEW => j = Self::callee(l, j + 1),
                cls::FN => {
                    // [*] [name] ( params ) { body }
                    while at!(l.k, j) != k::LParen {
                        j += 1;
                    }
                    j = link(link(j) + 1) + 1;
                }
                cls::CLASS => {
                    while at!(l.role, j) != CLASS_BODY {
                        j = if l.c(j) <= cls::TH { link(j) + 1 } else { j + 1 };
                    }
                    j = link(j) + 1;
                }
                cls::LP..=cls::TH => j = link(j) + 1,
                _ => j += 1,
            }
            loop {
                match at!(l.k, j) {
                    k::Dot => j += 2,
                    k::TemplateNoSub | k::TemplateNoSubCooked => j += 1,
                    k::LBracket | k::TemplateHead | k::TemplateHeadCooked => j = link(j) + 1,
                    k::LParen => {
                        put!(l.role, j, NEWARGS);
                        return link(j) + 1;
                    }
                    _ => return j,
                }
            }
        }
    }

    /// Assignment patterns and module declarations go through the recursive descent routines.
    unsafe fn patches(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        if t.kinds[0] == k::Hashbang {
            out.role[0] = HASHBANG;
        }
        for &i in &self.patch {
            count!("patches");
            crate::rdbl::patch(t, out, i as usize).map_err(|e| Stop::Fallback(e as u32, "patch"))?;
        }
        Ok(())
    }
}
