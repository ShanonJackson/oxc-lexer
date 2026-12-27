//! Recursive descent, third generation: `ry` plus
//!
//! * blocks and the bodies of `function` live on the explicit stack too, so nesting costs no call;
//! * a table of statements. Before a statement of up to 16 tokens is parsed, its token classes are looked up; if the same
//!   sequence was parsed before, roles and links are copied. The descent itself fills the table: it stays the only authority.
use crate::kinds::*;
use crate::roles::*;
use crate::simd::{V, and, eq, ld, likely, lut_kind, min, or, sel, sub, sv, unlikely};
use crate::tape::{Out, Tape};
use core::arch::x86_64::*;
use oxc_span::Span;

pub const YIELD_CTX: u32 = 2;
pub const AWAIT_CTX: u32 = 4;

use crate::ry::{RC, c};
const fn is_ident_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || matches!(k, KwLet | KwStatic | KwAsync | KwAwait | KwOf | KwFrom | KwAs | KwYield | KwAccessor | KwUsing)
}
const fn is_name_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || (k >= KwBreak && k != Invalid)
}
const IDENTISH: u8 = 1;
const NAMEISH: u8 = 2;
const KEYISH: u8 = 4;
static IS: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let k = i as u8;
        if is_ident_kind(k) {
            t[i] |= IDENTISH;
        }
        if is_name_kind(k) {
            t[i] |= NAMEISH | KEYISH;
        }
        if matches!(k, String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex) {
            t[i] |= KEYISH;
        }
        i += 1;
    }
    t
};

const NO: u32 = u32::MAX;
/// Set in a position: a complete assignment expression ends there, no operator can follow.
const WHOLE: usize = 1 << 63;
/// Set in a class of the `act` lane: the token is not a simple operand but this itself.
const SELF: u8 = 0x80;

/// Levels of waiting entries: `level << 32 | position`. Operators wait at their class; `LOW` are commas and everything
/// that ends where an assignment expression ends.
const PLAIN: u32 = 1;
const IF_THEN: u32 = 2;
const STOP: u32 = 3;
const LOW: u32 = c::CM as u32;
const INFIX: u32 = c::OROR as u32;
const UNARY_LV: u32 = 33;

/// Frames: expected closer, type, and the lowest class that is a plain binary operator in it.
const fn kind(closer: u8, ty: u32, lim: u8) -> u32 {
    closer as u32 | ty << 8 | (lim as u32) << 16
}
const LIST: u32 = 1;
const OBJ: u32 = 2;
const HEADED: u32 = 4;
const COND: u32 = 8;
const GROUPED: u32 = 16;
const TOP: u32 = 32;
const DECLS: u32 = 64;
const COMMA_ENDS: u32 = 128;
const K_ARGS: u32 = kind(c::RP, LIST, c::CM);
const K_ARRAY: u32 = kind(c::RB, LIST, c::CM);
const K_INDEX: u32 = kind(c::RB, 0, c::OROR);
const K_GROUP: u32 = kind(c::RP, GROUPED, c::OROR);
const K_HEAD: u32 = kind(c::RP, HEADED, c::OROR);
const K_OBJ: u32 = kind(c::RC, OBJ, c::OROR);
const K_PAREN: u32 = kind(c::RP, 0, c::OROR);
const K_COND: u32 = kind(c::COLON, COND | COMMA_ENDS, c::OROR);
const K_STMT: u32 = kind(c::SEMI, TOP, c::OROR);
const K_DECL: u32 = kind(c::SEMI, TOP | DECLS, c::OROR);
const K_SEQ: u32 = kind(0xFF, TOP, c::OROR);
const K_ONE: u32 = kind(0xFF, TOP | COMMA_ENDS, c::OROR);
/// No operator is plain here: `in` ends the expression.
const NOIN: u8 = 0xE0;
const K_SEQ_NOIN: u32 = kind(0xFF, TOP, NOIN);
const K_ONE_NOIN: u32 = kind(0xFF, TOP | COMMA_ENDS, NOIN);
/// Outside of a bracket that was read on its own.
const K_DONE: u32 = kind(0xFE, 0, 0);

/// What `run::<true>` reads: a block from its brace, the statements of a `case`, the file, one statement.
const BLOCK_BODY: u32 = 0;
const CLAUSE: u32 = 1;
const PROGRAM: u32 = 2;
const SINGLE: u32 = 3;
/// Answer of `stmt_rare`: it is an expression.
const EXPRESSION: usize = usize::MAX;

#[derive(Clone, Copy)]
struct Frame {
    fp: *mut u64,
    kind: u32,
    ctx: u32,
}

/// What parsing a statement of up to 15 tokens gave: its key (the `act` lane, zero behind the end), roles (zero: keep
/// what the first pass wrote), links relative to its start, and 0xFF for every token that need not be a plain identifier.
/// The last byte of `link` says how the statement ends and what else to check.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Known {
    key: [u8; 16],
    role: [u8; 16],
    link: [u8; 16],
    free: [u8; 16],
}
const LOG_KNOWN: u32 = 12;
/// Tokens a known statement may have.
const LONGEST: usize = 15;
/// It opens a block that belongs to `if` or `while`, or is the head of a function.
const M_IF: u8 = 1;
const M_WHILE: u8 = 2;
const M_FN: u8 = 3;
const M_KIND: u8 = 3;
/// It holds a whole `if`: no `else` may follow.
const M_NO_ELSE: u8 = 4;
/// It starts with `return` or `throw`: no line break may follow that.
const M_RETURN: u8 = 8;
static FIRST: [u8; 32] = {
    let mut t = [0; 32];
    let mut i = 0;
    while i < 16 {
        t[i] = 0xFF;
        i += 1;
    }
    t
};

pub struct Rm {
    /// One bit per token: `;`, `{`, `}`.
    ends: Vec<u32>,
    known: Vec<Known>,
    role: *mut u8,
    link: *mut u32,
    act: *const u8,
    skip: *const u8,
    k: *const u8,
    spans: *const Span,
    src: *const u8,
    n: usize,
    err: u32,
    /// Position of a `{ a = 1 }` that is only legal if a pattern claims it.
    cover: u32,
    ctx: u32,
    /// The stacks as they are outside of the function being called.
    top: *mut u64,
    fs: *mut Frame,
    pending: Vec<u64>,
    frames: Vec<Frame>,
    lanes: Vec<u8>,
}
impl Default for Rm {
    fn default() -> Self {
        use std::ptr::{null, null_mut};
        Self {
            ends: Vec::new(),
            known: vec![Known { key: [0; 16], role: [0; 16], link: [0; 16], free: [0; 16] }; 1 << LOG_KNOWN],
            role: null_mut(),
            link: null_mut(),
            act: null(),
            skip: null(),
            k: null(),
            spans: null(),
            src: null(),
            n: 0,
            err: NO,
            cover: NO,
            ctx: 0,
            top: null_mut(),
            fs: null_mut(),
            pending: Vec::new(),
            frames: Vec::new(),
            lanes: Vec::new(),
        }
    }
}

macro_rules! k { ($s:expr, $i:expr) => { *$s.k.add($i) }; }
macro_rules! get { ($s:expr, $i:expr) => { *$s.role.add($i) }; }
macro_rules! set { ($s:expr, $i:expr, $r:expr) => { *$s.role.add($i) = $r }; }
macro_rules! link { ($s:expr, $i:expr, $e:expr) => { *$s.link.add($i) = $e as u32 }; ($s:expr, $i:expr) => { *$s.link.add($i) }; }
macro_rules! is { ($k:expr, $w:expr) => { *IS.as_ptr().add($k as usize) & $w != 0 }; }
/// Position and level of a waiting entry.
macro_rules! pos { ($t:expr) => { *($t).cast::<u32>() as usize }; }
macro_rules! lv { ($t:expr) => { *($t).cast::<u32>().add(1) }; }

impl Rm {
    pub fn reserve(&mut self, n: usize) {
        if self.pending.len() < n + 64 {
            self.pending = vec![0; n + 64];
            self.frames = vec![Frame { fp: std::ptr::null_mut(), kind: 0, ctx: 0 }; n + 16];
            self.lanes = vec![0; 2 * (n + 256)];
            self.ends = vec![0; n / 32 + 16];
        }
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        assert!(out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        self.reserve(t.n);
        let room = self.lanes.len() / 2;
        self.role = out.role.as_mut_ptr();
        self.link = out.link.as_mut_ptr();
        self.act = self.lanes.as_ptr();
        self.skip = self.lanes[room..].as_ptr();
        self.k = t.padded_kinds();
        self.spans = t.spans.as_ptr();
        self.src = t.src.as_ptr();
        self.n = t.n;
        self.err = NO;
        self.cover = NO;
        self.ctx = if t.module { AWAIT_CTX } else { 0 };
        self.fs = self.frames.as_mut_ptr();
        // Links written for nobody go to a slot behind the last token.
        self.pending[..8].fill(t.n as u64 + 60);
        // SAFETY: all lanes were checked to be long enough; the lanes end in `EOF`, which every loop stops at.
        unsafe {
            self.top = self.pending.as_mut_ptr().add(7);
            Self::lanes(self.k, self.role, self.lanes.as_mut_ptr(), room, self.n, self.ends.as_mut_ptr());
            self.run::<true>(0, PROGRAM);
            if self.cover != NO {
                let c = self.cover as usize;
                self.fail(c);
            }
        }
        if self.err != NO { Err(self.err as usize) } else { Ok(()) }
    }

    /// Classes of all tokens, names behind a dot recognised, and for every token what follows if it starts a simple operand.
    #[inline(never)]
    unsafe fn lanes(k: *const u8, role: *mut u8, act: *mut u8, room: usize, n: usize, ends: *mut u32) {
        unsafe {
            let b = crate::simd::b;
            let mut x = Self::classes(k);
            let mut c0 = sel(x, b(c::CM), eq(x, b(c::COMMA)));
            let mut i = 0;
            while i < n + 8 {
                sv(role.add(i), x);
                *ends.add(i / 32) = crate::simd::mask(or(or(eq(x, b(c::SEMI)), eq(x, b(c::LC))), eq(x, b(c::RC))));
                x = Self::classes(k.add(i + 32));
                let c1 = sel(x, b(c::CM), eq(x, b(c::COMMA)));
                let far = _mm256_permute2x128_si256::<0x21>(c0, c1);
                let s1 = _mm256_alignr_epi8::<1>(far, c0);
                let s2 = _mm256_alignr_epi8::<2>(far, c0);
                let s3 = _mm256_alignr_epi8::<3>(far, c0);
                let s4 = _mm256_alignr_epi8::<4>(far, c0);
                let s5 = _mm256_alignr_epi8::<5>(far, c0);
                let one = eq(s2, b(c::NAME));
                let two = and(one, eq(s4, b(c::NAME)));
                let after = sel(sel(s1, s3, one), s5, two);
                let y = sub(c0, b(c::TPL));
                let leaf = eq(min(y, b(6)), y);
                let hops = _mm256_add_epi8(one, two);
                sv(act.add(i), sel(or(c0, b(SELF)), after, leaf));
                sv(act.add(room + i), and(leaf, sub(b(1), _mm256_add_epi8(hops, hops))));
                c0 = c1;
                i += 32;
            }
            for j in 0..32 {
                *role.add(n + j) = c::EOF;
            }
        }
    }
    #[inline(always)]
    unsafe fn classes(k: *const u8) -> V {
        unsafe {
            let x = ld(k);
            let before = ld(k.sub(1));
            let dot = or(eq(before, crate::simd::b(Dot)), eq(before, crate::simd::b(OptionalChain)));
            // Identifiers and private names, plain or escaped, and keywords
            let y = and(x, crate::simd::b(!16));
            let name = or(or(eq(y, crate::simd::b(Ident)), eq(y, crate::simd::b(PrivateIdent))), x);
            sel(lut_kind(&RC, x), crate::simd::b(c::NAME), and(dot, name))
        }
    }
    /// Classes again for tokens that are read a second time.
    #[inline(never)]
    unsafe fn again(&mut self, from: usize, to: usize) {
        unsafe {
            for i in from..to {
                let mut v = RC[k!(self, i) as usize];
                let before = *self.k.add(i).sub(1);
                if (before == Dot || before == OptionalChain) && (is!(k!(self, i), NAMEISH) || matches!(k!(self, i), PrivateIdent | PrivateIdentEscaped)) {
                    v = c::NAME;
                }
                set!(self, i, v);
            }
        }
    }

    #[inline(always)]
    unsafe fn slot(key: __m128i) -> usize {
        unsafe {
            let h = _mm_crc32_u64(_mm_cvtsi128_si64(key) as u64, _mm_extract_epi64::<1>(key) as u64) as u32;
            (h >> (32 - LOG_KNOWN)) as usize
        }
    }
    /// Remembers the statement `from..till`, which was parsed just now, unless its meaning depends on more than the classes.
    #[inline(never)]
    unsafe fn learn(&mut self, from: usize, till: usize, how: u8) {
        unsafe {
            let len = till - from;
            debug_assert!(len <= LONGEST);
            if self.err != NO || self.cover != NO {
                return;
            }
            let mut e = Known { key: [0; 16], role: [0; 16], link: [0; 16], free: [0xFF; 16] };
            let mut meta = how;
            for i in 0..len {
                let x = *self.act.add(from + i);
                e.key[i] = x;
                let r = get!(self, from + i);
                let class = RC[k!(self, from + i) as usize];
                match class {
                    c::AWAIT | c::YIELD | c::ASYNC | c::LET | c::STATIC | c::IMPORT | c::EXPORT | c::CLASS | c::INCDEC | c::ERR | c::CASE | c::DEFAULT
                    | c::FOR | c::BREAK | c::CONTINUE | c::DO | c::ELSE | c::TRY | c::SWITCH | c::NEW | c::TM | c::TT | c::TH => return,
                    c::IF if how == 0 => meta |= M_NO_ELSE,
                    c::RETURN | c::THROW if r != c::NAME => {
                        if i != 0 {
                            return;
                        }
                        meta |= M_RETURN;
                    }
                    _ => {}
                }
                if r == LABEL || r == LABEL_COLON {
                    return;
                }
                if !matches!(r, c::TPL..=c::THIS) {
                    e.role[i] = r;
                }
                if class == c::ID && r != c::NAME && (r != c::ID || matches!(get!(self, from + i + 1), c::EQ | c::ASOP | INIT | ARROW)) {
                    e.free[i] = 0;
                }
                if HAS_LINK[NORM[r as usize] as usize] && !(how != 0 && (i == 0 || i == len - 1)) {
                    let l = (link!(self, from + i) as usize).wrapping_sub(from);
                    if l > LONGEST {
                        return;
                    }
                    e.link[i] = l as u8;
                }
            }
            e.link[15] = meta;
            let key = _mm_loadu_si128(e.key.as_ptr().cast());
            *self.known.as_mut_ptr().add(Self::slot(key)) = e;
        }
    }

    #[cold]
    #[inline(never)]
    fn fail(&mut self, i: usize) -> usize {
        if self.err == NO {
            self.err = i.min(self.n) as u32;
        }
        self.n
    }

    /// Line terminator between tokens `i - 1` and `i`.
    #[inline(never)]
    unsafe fn nl(&self, i: usize) -> bool {
        if i == 0 {
            return true;
        }
        unsafe {
            let mut a = (*self.spans.add(i - 1)).end as usize;
            let b = (*self.spans.add(i)).start as usize;
            while a < b {
                let c = *self.src.add(a);
                if c == b'\n' || c == b'\r' {
                    return true;
                }
                if c == 0xE2 && *self.src.add(a + 1) == 0x80 && (*self.src.add(a + 2) & 0xFE) == 0xA8 {
                    return true;
                }
                a += 1;
            }
            false
        }
    }

    unsafe fn is_text(&self, i: usize, t: &[u8; 3]) -> bool {
        unsafe {
            let s = &*self.spans.add(i);
            let p = self.src.add(s.start as usize);
            s.end - s.start == 3 && *p == t[0] && *p.add(1) == t[1] && *p.add(2) == t[2]
        }
    }

    // ------------------------------------------------------------------------------------------ the loop

    /// With `STMTS`: statements, as `mode` says. Without: one expression, or one bracket group from its opener; `mode` is
    /// the kind of frame. Returns the position behind what was read.
    #[inline(never)]
    unsafe fn run<const STMTS: bool>(&mut self, at: usize, mode: u32) -> usize {
        unsafe {
            let role = self.role;
            let link = self.link;
            let act = self.act;
            let skip = self.skip;
            let nobody = self.n as u64 + 60;
            let mut p = at;
            let mut fs = self.fs;
            // The last waiting entry, the entry below the current expression, its frame.
            let (outer, outer_fs) = (self.top, self.fs);
            let mut top = outer.add(1);
            let base = top;
            let mut fp = top;
            let mut kind = mode;
            let mut at_key = false;
            if STMTS {
                *top = match mode {
                    BLOCK_BODY => at as u64,
                    SINGLE => (STOP as u64) << 32 | nobody,
                    _ => nobody,
                };
                p += (mode == BLOCK_BODY) as usize;
            } else if kind as u8 != 0xFF {
                *top = at as u64;
                p += 1;
                *fs = Frame { fp, kind: K_DONE, ctx: 0 };
                fs = fs.add(1);
                at_key = kind == K_OBJ;
            } else {
                *top = nobody;
            }
            let mut lim = (kind >> 16) as u8;
            let ends = self.ends.as_ptr().cast::<u8>();
            let known = self.known.as_mut_ptr();
            // The last statement that was not in the table: where it starts and ends, and the stack before it.
            let (mut from, mut till, mut low) = (0, 0, top);

            macro_rules! leave { ($q:expr) => {{
                let q = $q;
                self.top = outer;
                self.fs = outer_fs;
                return q;
            }}; }
            macro_rules! put { ($i:expr, $e:expr) => { *link.add($i) = $e as u32 }; }
            macro_rules! wait { ($level:expr, $i:expr) => {{
                top = top.add(1);
                *top = ($level as u64) << 32 | ($i) as u64;
            }}; }
            macro_rules! pop { ($level:expr) => {
                while lv!(top) >= $level as u32 {
                    put!(pos!(top), p);
                    top = top.sub(1);
                }
            }; }
            // Everything that waits in this frame, its opener included, ends here.
            macro_rules! resolve { () => {
                put!(pos!(top), p);
                put!(pos!(top.sub(1)), p);
                put!(pos!(top.sub(2)), p);
                if unlikely(top > fp.add(2)) {
                    let mut t = top.sub(3);
                    while t >= fp {
                        put!(pos!(t), p);
                        t = t.sub(1);
                    }
                }
            }; }
            macro_rules! open { ($kind:expr, $i:expr) => {{
                *fs = Frame { fp, kind, ctx: 0 };
                fs = fs.add(1);
                top = top.add(1);
                *top = ($i) as u64;
                fp = top;
                kind = $kind;
                lim = (kind >> 16) as u8;
            }}; }
            // Calls something that may use the stacks.
            macro_rules! call { ($($e:tt)+) => {{
                self.top = top;
                self.fs = fs;
                self.$($e)+
            }}; }

            'stmts: loop {
            // `{` at `$i` starts a block of statements.
            macro_rules! block { ($i:expr) => {{
                *role.add($i) = BLOCK;
                top = top.add(1);
                *top = $i as u64;
                p = $i + 1;
                if p == till && top == low.add(2) && pos!(low.add(1)) == from {
                    self.learn(from, till, if *act.add(from) == c::IF | SELF { M_IF } else { M_WHILE });
                }
                continue 'stmts;
            }}; }
            // `function` at `p`; goes on with the statements of the body.
            macro_rules! function { ($role:expr, $level:expr, $kind:expr) => {{
                let old = self.ctx;
                let q = call!(function_head(p, $role));
                wait!($level, p);
                *fs = Frame { fp, kind: $kind, ctx: old };
                fs = fs.add(1);
                top = top.add(1);
                *top = q as u64;
                p = q + 1;
                if p == till && top == low.add(2) && pos!(low.add(1)) == from && old == 0 {
                    self.learn(from, till, M_FN);
                }
                continue 'stmts;
            }}; }
                'one: {
                    let first = p;
                    let mut fresh = STMTS;
                    'operand: loop {
                        let mut x: u8;
                        // What starts a declarator: `a =`, `a,`, `a;` or a pattern.
                        macro_rules! declarator { ($after:block) => {{
                            let y = *act.add(p);
                            if likely(*role.add(p) == c::ID && *skip.add(p) == 1) {
                                if likely(y == c::EQ) {
                                    role.add(p).cast::<u16>().write_unaligned(BIND as u16 | (INIT as u16) << 8);
                                    wait!(LOW, p + 1);
                                    p += 2;
                                    continue 'operand;
                                }
                                *role.add(p) = BIND;
                                p += 1;
                                x = y;
                            } else {
                                p = call!(binding_rare(p));
                                if *role.add(p) == c::EQ {
                                    *role.add(p) = INIT;
                                    wait!(LOW, p);
                                    p += 1;
                                    continue 'operand;
                                }
                                x = *act.add(p) ^ SELF;
                            }
                            if x != c::CM && x.wrapping_sub(c::CASE) > c::TM - c::CASE {
                                x = c::ERR;
                            }
                            $after
                        }}; }
                        'load: {
                            if STMTS && fresh {
                                fresh = false;
                                fp = top;
                                kind = K_STMT;
                                lim = c::OROR;
                                let len = (ends.add(p >> 3).cast::<u64>().read_unaligned() >> (p & 7)).trailing_zeros() as usize;
                                if len.wrapping_sub(2) < LONGEST - 2 && p >= till {
                                    let key = _mm_and_si128(_mm_loadu_si128(act.add(p).cast()), _mm_loadu_si128(FIRST.as_ptr().add(15 - len).cast()));
                                    let slot = known.add(Self::slot(key));
                                    let e = slot.cast::<__m128i>();
                                    let now = _mm_loadu_si128(role.add(p).cast());
                                    let plain = _mm_or_si128(_mm_cmpeq_epi8(now, _mm_set1_epi8(c::ID as i8)), _mm_load_si128(e.add(3)));
                                    if _mm_movemask_epi8(_mm_and_si128(_mm_cmpeq_epi8(key, _mm_load_si128(e)), plain)) == 0xFFFF {
                                        let how = (*slot).link[15];
                                        if likely(how & (M_NO_ELSE | M_RETURN) == 0
                                            || !(how & M_NO_ELSE != 0 && *act.add(p + len + 1) == c::ELSE | SELF || how & M_RETURN != 0 && self.nl(p + 1)))
                                        {
                                            let new = _mm_load_si128(e.add(1));
                                            _mm_storeu_si128(role.add(p).cast(), _mm_blendv_epi8(new, now, _mm_cmpeq_epi8(new, _mm_setzero_si128())));
                                            let start = _mm256_set1_epi32(p as i32);
                                            let l = e.add(2).cast::<u8>();
                                            _mm256_storeu_si256(link.add(p).cast(), _mm256_add_epi32(start, _mm256_cvtepu8_epi32(_mm_loadl_epi64(l.cast()))));
                                            _mm256_storeu_si256(link.add(p + 8).cast(), _mm256_add_epi32(start, _mm256_cvtepu8_epi32(_mm_loadl_epi64(l.add(8).cast()))));
                                            let how = how & M_KIND;
                                            *top.add(1) = (if how == M_IF { IF_THEN } else { PLAIN } as u64) << 32 | p as u64;
                                            *top.add(2) = (p + len) as u64;
                                            top = top.add(2 * (how != 0) as usize);
                                            p += len + 1;
                                            if how == M_FN {
                                                *fs = Frame { fp, kind: 0, ctx: self.ctx };
                                                fs = fs.add(1);
                                                self.ctx = 0;
                                            }
                                            break 'one;
                                        }
                                    } else {
                                        from = p;
                                        till = p + len + 1;
                                        low = top;
                                    }
                                }
                                let y = *act.add(p);
                                if y >= SELF {
                                    match y & 0x7F {
                                        c::RC => {
                                            if lv!(top) != 0 {
                                                leave!(self.fail(p));
                                            }
                                            let open = pos!(top);
                                            if unlikely(top == base) {
                                                if mode == BLOCK_BODY {
                                                    put!(open, p);
                                                    put!(p, open);
                                                    leave!(p + 1);
                                                }
                                                leave!(if mode == CLAUSE { p } else { self.fail(p) });
                                            }
                                            put!(open, p);
                                            put!(p, open);
                                            top = top.sub(1);
                                            p += 1;
                                            if *role.add(open) != BLOCK {
                                                // A function: its context ends, an expression goes on
                                                fs = fs.sub(1);
                                                self.ctx = (*fs).ctx;
                                                if (*fs).kind != 0 {
                                                    put!(pos!(top), p);
                                                    top = top.sub(1);
                                                    fp = (*fs).fp;
                                                    kind = (*fs).kind;
                                                    lim = (kind >> 16) as u8;
                                                    x = *act.add(p) ^ SELF;
                                                    break 'load;
                                                }
                                            }
                                            break 'one;
                                        }
                                        c::VAR => {
                                            wait!(PLAIN, p);
                                            fp = top;
                                            kind = K_DECL;
                                            p += 1;
                                            declarator!({ break 'load })
                                        }
                                        z @ (c::IF | c::WHILE | c::WITH) => {
                                            if *act.add(p + 1) != c::LP | SELF {
                                                leave!(self.fail(p + 1));
                                            }
                                            wait!(if z == c::IF { IF_THEN } else { PLAIN }, p);
                                            fp = top;
                                            *role.add(p + 1) = HEAD;
                                            open!(K_HEAD, p + 1);
                                            p += 2;
                                        }
                                        c::RETURN => {
                                            let y = *act.add(p + 1);
                                            if matches!(y ^ SELF, c::SEMI | c::RC | c::EOF) || self.nl(p + 1) {
                                                till = 0;
                                                let q = self.semicolon(p + 1);
                                                put!(p, q);
                                                p = q;
                                                break 'one;
                                            }
                                            wait!(PLAIN, p);
                                            fp = top;
                                            p += 1;
                                        }
                                        c::LC => block!(p),
                                        c::FN => function!(FN_DECL, PLAIN, 0),
                                        c::FOR => {
                                            let q = call!(for_head(p));
                                            wait!(PLAIN, p);
                                            p = q;
                                            if *act.add(p) == c::LC | SELF {
                                                block!(p)
                                            }
                                            continue 'stmts;
                                        }
                                        c::LP | c::LB | c::UNOP | c::ADD | c::TH | c::INCDEC | c::NEW | c::SUPER => {}
                                        c::EOF => {
                                            leave!(if mode == PROGRAM && top == base { p } else { self.fail(p) });
                                        }
                                        c::CASE | c::DEFAULT => {
                                            leave!(if mode == CLAUSE && top == base { p } else { self.fail(p) });
                                        }
                                        z => {
                                            if z == c::LET && {
                                                let n = k!(self, p + 1);
                                                is!(n, IDENTISH) || n == LBrace || n == LBracket
                                            } {
                                                *role.add(p) = VAR;
                                                wait!(PLAIN, p);
                                                fp = top;
                                                kind = K_DECL;
                                                p += 1;
                                                declarator!({ break 'load })
                                            }
                                            let q = call!(stmt_rare(p, z));
                                            if q != EXPRESSION {
                                                p = q;
                                                break 'one;
                                            }
                                        }
                                    }
                                }
                            }
                            x = *act.add(p);
                            p += *skip.add(p) as usize;
                        }
                        'after: loop {
                            // What starts an object member.
                            macro_rules! key { () => {{
                                if likely(*act.add(p) == c::COLON && *skip.add(p) == 1 && is!(k!(self, p), KEYISH)) {
                                    role.add(p).cast::<u16>().write_unaligned(KEY as u16 | (PROP_COLON as u16) << 8);
                                    wait!(LOW, p + 1);
                                    p += 2;
                                    continue 'operand;
                                }
                                p = call!(property(p));
                                x = *act.add(p) ^ SELF;
                                if x != c::CM && x != c::RC {
                                    leave!(self.fail(p));
                                }
                                continue 'after;
                            }}; }
                            // The token at `p` does not continue the expression.
                            macro_rules! other { () => {{
                                resolve!();
                                if kind & TOP << 8 == 0 {
                                    leave!(self.fail(p));
                                }
                                if !STMTS {
                                    leave!(p);
                                }
                                top = fp;
                                if self.nl(p) {
                                    till = 0;
                                    break 'one;
                                }
                                leave!(self.fail(p));
                            }}; }
                            // After an arrow function with braces or `yield`: a comma or an end.
                            macro_rules! whole { ($q:expr) => {{
                                p = $q;
                                x = *act.add(p) ^ SELF;
                                if x == c::CM || x.wrapping_sub(c::CASE) <= c::TM - c::CASE {
                                    continue 'after;
                                }
                                other!()
                            }}; }
                            macro_rules! arrow { () => {{
                                if self.nl(p) {
                                    leave!(self.fail(p));
                                }
                                if *act.add(p + 1) != c::LC | SELF {
                                    wait!(LOW, p);
                                    p += 1;
                                    continue 'operand;
                                }
                                let q = call!(body(p + 1, self.ctx & AWAIT_CTX));
                                put!(p, q);
                                whole!(q)
                            }}; }

                            if !STMTS && at_key {
                                at_key = false;
                                p = at + 1;
                                key!()
                            }
                            if x.wrapping_sub(lim) <= 10 {
                                // An infix operator, or a comma in a list
                                pop!(x);
                                wait!(x, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x.wrapping_sub(c::CASE) <= c::TM - c::CASE {
                                resolve!();
                                if likely(x == kind as u8) {
                                    if STMTS && x == c::SEMI {
                                        top = fp;
                                        p += 1;
                                        break 'one;
                                    }
                                    put!(p, pos!(fp));
                                    top = fp.sub(1);
                                    fs = fs.sub(1);
                                    let was = kind;
                                    fp = (*fs).fp;
                                    kind = (*fs).kind;
                                    lim = (kind >> 16) as u8;
                                    p += 1;
                                    if unlikely(was & (HEADED | COND) << 8 != 0) {
                                        if was & COND << 8 != 0 {
                                            *role.add(p - 1) = COND_C;
                                            wait!(LOW, p - 1);
                                            continue 'operand;
                                        }
                                        if *act.add(p) == c::LC | SELF {
                                            block!(p)
                                        }
                                        continue 'stmts;
                                    }
                                    if !STMTS && kind == K_DONE {
                                        leave!(p);
                                    }
                                    x = *act.add(p) ^ SELF;
                                    continue 'after;
                                }
                                if kind & TOP << 8 != 0 {
                                    if !STMTS {
                                        leave!(p);
                                    }
                                    top = fp;
                                    if x == c::RC || x == c::EOF {
                                        break 'one;
                                    }
                                    if x == c::COLON && kind == K_STMT && p == first + 1 && is!(k!(self, first), IDENTISH) {
                                        *role.add(first) = LABEL;
                                        *role.add(p) = LABEL_COLON;
                                        wait!(PLAIN, p);
                                        p += 1;
                                        continue 'stmts;
                                    }
                                    if self.nl(p) {
                                        till = 0;
                                        break 'one;
                                    }
                                }
                                leave!(self.fail(p));
                            }
                            if x == c::LP {
                                *role.add(p) = CALL;
                                if *act.add(p + 1) & 0x7F == c::RP {
                                    // `f()`, `f(a)`, `f(a.b)`
                                    let q = p + 1 + *skip.add(p + 1) as usize;
                                    put!(p, q);
                                    put!(q, p);
                                    p = q + 1;
                                    x = *act.add(p) ^ SELF;
                                    continue 'after;
                                }
                                open!(K_ARGS, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x | 1 == c::ASOP {
                                let last = *role.add(p - 1);
                                if lv!(top) >= INFIX {
                                    leave!(self.fail(p));
                                }
                                if !(last == c::ID || last == c::NAME && x == c::EQ)
                                    && !(last == c::RB && *role.add(*link.add(p - 1) as usize) == INDEX)
                                {
                                    call!(target_of(p, x));
                                }
                                wait!(LOW, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x >= SELF {
                                if *act.add(p) != x {
                                    // A simple operand where an operator should be
                                    if *role.add(p) == c::TPL {
                                        *role.add(p) = TAGGED;
                                        p += 1;
                                        x = *act.add(p) ^ SELF;
                                        continue 'after;
                                    }
                                    other!()
                                }
                                let y = x & 0x7F;
                                if y == c::LP {
                                    // `() =>`, `(...a) =>`, `(a, b) =>`
                                    let mut q = p + 1;
                                    while *act.add(q) == c::CM && *skip.add(q) == 1 && *role.add(q) == c::ID {
                                        q += 2;
                                    }
                                    let z = *act.add(q);
                                    if (z == c::RP && *skip.add(q) == 1 && *role.add(q) == c::ID && *act.add(q + 2) == c::ARROW | SELF)
                                        || (q == p + 1 && (z == c::RP | SELF || z == c::SPREAD | SELF))
                                    {
                                        if lv!(top) >= INFIX {
                                            leave!(self.fail(p));
                                        }
                                        p = call!(arrow_head(p));
                                        arrow!()
                                    }
                                    *role.add(p) = GROUP;
                                    open!(K_GROUP, p);
                                    p += 1;
                                    continue 'operand;
                                }
                                if y == c::UNOP || y == c::ADD {
                                    *role.add(p) = UNARY;
                                    wait!(UNARY_LV, p);
                                    p += 1;
                                    continue 'operand;
                                }
                                if y == c::LC {
                                    *role.add(p) = OBJECT;
                                    open!(K_OBJ, p);
                                    p += 1;
                                    key!()
                                }
                                if y == c::LB {
                                    *role.add(p) = ARRAY;
                                    open!(K_ARRAY, p);
                                    p += 1;
                                    continue 'operand;
                                }
                                if y == c::FN {
                                    if STMTS {
                                        function!(FN_EXPR, LOW, kind)
                                    }
                                    p = call!(function(p, p, FN_EXPR, 0));
                                    x = *act.add(p) ^ SELF;
                                    continue 'after;
                                }
                                if kind & LIST << 8 != 0 && (p - 1 == pos!(fp) || *role.add(p - 1) == SEP) {
                                    // `[]`, `f(a, )`, `[a, , b]`, `f(...a)`
                                    if y == kind as u8 || (y == c::CM && kind == K_ARRAY) {
                                        x = y;
                                        continue 'after;
                                    }
                                    if y == c::SPREAD {
                                        wait!(LOW, p);
                                        p += 1;
                                        continue 'operand;
                                    }
                                }
                                let free = lv!(top) < INFIX;
                                let q = call!(primary(p, y, free));
                                if q & WHOLE != 0 {
                                    whole!(q & !WHOLE)
                                }
                                p = q;
                                x = *act.add(p) ^ SELF;
                                continue 'after;
                            }
                            if x == c::CM {
                                if kind & OBJ << 8 != 0 {
                                    pop!(LOW);
                                    wait!(LOW, p);
                                    p += 1;
                                    key!()
                                }
                                if STMTS && kind == K_DECL {
                                    pop!(LOW);
                                    *role.add(p) = DSEP;
                                    wait!(LOW, p);
                                    p += 1;
                                    declarator!({ continue 'after })
                                }
                                if kind & COMMA_ENDS << 8 != 0 {
                                    resolve!();
                                    leave!(if kind & TOP << 8 != 0 { p } else { self.fail(p) });
                                }
                                if kind == K_GROUP && matches!(*act.add(p + 1) ^ SELF, c::RP | c::SPREAD) {
                                    // Only legal in front of `=>`: the group is read again as parameters.
                                    let open = pos!(fp);
                                    top = fp.sub(1);
                                    fs = fs.sub(1);
                                    fp = (*fs).fp;
                                    kind = (*fs).kind;
                                    lim = (kind >> 16) as u8;
                                    if lv!(top) >= INFIX {
                                        leave!(self.fail(p));
                                    }
                                    self.regroup(open, p);
                                    p = call!(arrow_head(open));
                                    arrow!()
                                }
                                pop!(LOW);
                                *role.add(p) = SEQ;
                                wait!(LOW, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x == c::LB {
                                *role.add(p) = INDEX;
                                if *act.add(p + 1) == c::RB {
                                    let q = p + 1 + *skip.add(p + 1) as usize;
                                    put!(p, q);
                                    put!(q, p);
                                    p = q + 1;
                                    x = *act.add(p) ^ SELF;
                                    continue 'after;
                                }
                                open!(K_INDEX, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x == c::DOT {
                                if unlikely(*role.add(p + 1) != c::NAME) {
                                    leave!(self.fail(p + 1));
                                }
                                p += 2;
                                x = *act.add(p) ^ SELF;
                                continue 'after;
                            }
                            if x == c::QUES {
                                pop!(INFIX);
                                open!(K_COND, p);
                                p += 1;
                                continue 'operand;
                            }
                            // From here on everything is rare.
                            if x == c::ARROW {
                                if lv!(top) >= INFIX {
                                    leave!(self.fail(p));
                                }
                                if *role.add(p - 1) == c::RP {
                                    let open = *link.add(p - 1) as usize;
                                    if *role.add(open) != GROUP || !self.alone(open) {
                                        leave!(self.fail(p));
                                    }
                                    self.regroup(open, p);
                                    p = call!(arrow_head(open));
                                } else {
                                    if *role.add(p - 1) != c::ID || !is!(k!(self, p - 1), IDENTISH) || !self.alone(p - 1) {
                                        leave!(self.fail(p));
                                    }
                                    *role.add(p - 1) = BIND;
                                }
                                arrow!()
                            }
                            if x == c::QDOT {
                                let y = *role.add(p + 1);
                                if y == c::NAME {
                                    p += 2;
                                } else if y == c::LP || y == c::LB {
                                    p += 1;
                                } else {
                                    leave!(self.fail(p + 1));
                                }
                                x = *act.add(p) ^ SELF;
                                continue 'after;
                            }
                            if x == c::TPL {
                                *role.add(p) = TAGGED;
                                p += 1;
                                x = *act.add(p) ^ SELF;
                                continue 'after;
                            }
                            if x == c::TH {
                                p = call!(template(p, TAG_HEAD));
                                x = *act.add(p) ^ SELF;
                                continue 'after;
                            }
                            if x == c::INCDEC && !self.nl(p) {
                                if !matches!(*role.add(p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
                                    leave!(self.fail(p));
                                }
                                p += 1;
                                x = *act.add(p) ^ SELF;
                                if matches!(x, c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC) || (x >= SELF && *role.add(p) == c::TPL) {
                                    x = c::ERR;
                                }
                                continue 'after;
                            }
                            if x == c::POW {
                                // Right associative, and nothing prefixed on its left
                                if lv!(top) >= UNARY_LV {
                                    leave!(self.fail(p));
                                }
                                wait!(c::POW, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x.wrapping_sub(c::OROR) <= c::MUL - c::OROR && k!(self, p) != KwIn {
                                // In the head of a `for`
                                pop!(x);
                                wait!(x, p);
                                p += 1;
                                continue 'operand;
                            }
                            other!()
                        }
                    }
                }
                // A statement ends before `p`. What waits for that: `return`, `var`, `else`, a loop.
                put!(pos!(top), p);
                top = top.sub((lv!(top) == PLAIN) as usize);
                if unlikely(lv!(top) != 0) {
                    loop {
                        let level = lv!(top);
                        if level == 0 {
                            break;
                        }
                        if level == STOP {
                            leave!(p);
                        }
                        if level == IF_THEN && *act.add(p) == c::ELSE | SELF {
                            *top.cast::<u32>().add(1) = PLAIN;
                            wait!(PLAIN, p);
                            p += 1;
                            continue 'stmts;
                        }
                        put!(pos!(top), p);
                        top = top.sub(1);
                    }
                }
                if STMTS && p == till && top == low {
                    self.learn(from, till, 0);
                }
            }
        }
    }

    // ------------------------------------------------------------------------------------------ expressions, the rest

    /// An assignment expression, up to whatever ends it.
    #[inline(always)]
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.run::<false>(p, K_ONE) }
    }
    #[inline(always)]
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.run::<false>(p, K_SEQ) }
    }
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_ARGS) }
    }
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_ARRAY) }
    }
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_INDEX) }
    }
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_OBJ) }
    }
    /// `(a)` where no arrow function can be.
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_PAREN) }
    }

    /// Whether the operand that starts at `i` stands alone: `new a => b` has a longer one.
    unsafe fn alone(&self, i: usize) -> bool {
        unsafe { i == 0 || !matches!(get!(self, i - 1), NEW | PREFIX | AWAIT) }
    }

    /// The group from `open` to `end` turned out to be parameters.
    #[inline(never)]
    unsafe fn regroup(&mut self, open: usize, end: usize) {
        unsafe {
            self.again(open + 1, end);
            if self.cover != NO && self.cover as usize > open {
                self.cover = NO;
            }
        }
    }

    /// Parameters of an arrow function; returns the position of `=>`.
    #[inline(never)]
    unsafe fn arrow_head(&mut self, open: usize) -> usize {
        unsafe {
            set!(self, open, ARROW_PARAMS);
            self.params(open)
        }
    }

    /// Every operand that is not a single token or a bracket. `free` tells that no operator is waiting for it.
    #[inline(never)]
    unsafe fn primary(&mut self, p: usize, x: u8, free: bool) -> usize {
        unsafe {
            match x {
                c::NEW => self.new_expr(p),
                c::TH => self.template(p, TPL_HEAD),
                c::CLASS => self.class(p, CLASS_EXPR),
                c::INCDEC => {
                    set!(self, p, PREFIX);
                    let q = self.operand(p + 1);
                    self.check_simple_target(p + 1, q);
                    link!(self, p, q);
                    q
                }
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => {
                    if free && k!(self, p + 1) == Arrow {
                        set!(self, p, c::ID);
                        return p + 1;
                    }
                    let q = self.operand(p + 1);
                    if get!(self, q) == c::POW {
                        return self.fail(q);
                    }
                    link!(self, p, q);
                    q
                }
                c::YIELD if self.ctx & YIELD_CTX != 0 => {
                    if !free {
                        return self.fail(p);
                    }
                    self.yield_expr(p) | WHOLE
                }
                c::ASYNC => {
                    let e = self.async_expr(p);
                    if e & WHOLE != 0 && !free {
                        return self.fail(p);
                    }
                    e
                }
                c::SUPER => {
                    if !matches!(get!(self, p + 1), c::DOT | c::LP | c::LB) {
                        return self.fail(p + 1);
                    }
                    p + 1
                }
                c::IMPORT => {
                    if get!(self, p + 1) == c::LP {
                        set!(self, p, IMPORT_CALL);
                        p + 1
                    } else if get!(self, p + 1) == c::DOT {
                        set!(self, p, META);
                        set!(self, p + 2, NAME);
                        p + 3
                    } else {
                        self.fail(p)
                    }
                }
                c::PRIV => {
                    set!(self, p, NAME);
                    if k!(self, p + 1) != KwIn {
                        return self.fail(p + 1);
                    }
                    p + 1
                }
                c::LET | c::STATIC | c::YIELD | c::AWAIT => {
                    set!(self, p, c::ID);
                    p + 1
                }
                _ => self.fail(p),
            }
        }
    }

    /// Reads `( params ) => body` from `(`; `anchor` is `async` or the parenthesis.
    #[inline(never)]
    unsafe fn arrow_params(&mut self, p: usize, asy: u32, anchor: usize) -> usize {
        unsafe {
            set!(self, p, ARROW_PARAMS);
            let old = self.ctx;
            self.ctx = (old & (YIELD_CTX | AWAIT_CTX)) | asy;
            let q = self.params(p);
            self.ctx = old;
            if get!(self, q) != c::ARROW {
                return self.fail(q);
            }
            let q = self.arrow_body(q, asy);
            if anchor != p {
                link!(self, anchor, q);
            }
            q | WHOLE
        }
    }

    /// `p` is `=>`.
    unsafe fn arrow_body(&mut self, p: usize, asy: u32) -> usize {
        unsafe {
            if self.nl(p) {
                return self.fail(p);
            }
            let old = self.ctx;
            self.ctx = (old & YIELD_CTX) | asy | if asy == 0 { old & AWAIT_CTX } else { 0 };
            let q = if get!(self, p + 1) == c::LC {
                self.ctx &= !YIELD_CTX;
                self.block(p + 1, FNBODY)
            } else {
                self.one(p + 1)
            };
            self.ctx = old;
            link!(self, p, q);
            q
        }
    }

    /// The braces of an arrow function.
    #[inline(never)]
    unsafe fn body(&mut self, open: usize, inner: u32) -> usize {
        unsafe {
            let old = self.ctx;
            self.ctx = inner;
            let q = self.block(open, FNBODY);
            self.ctx = old;
            q
        }
    }
    /// An object member that is not `key: value`.
    #[inline(never)]
    unsafe fn property(&mut self, p: usize) -> usize {
        unsafe {
            let x = get!(self, p);
            let k = k!(self, p);
            let next = k!(self, p + 1);
            if x == c::RC {
                return p;
            }
            if x == c::SPREAD {
                let q = self.one(p + 1);
                link!(self, p, q);
                return q;
            }
            if is!(k, IDENTISH) {
                if next == Comma || next == RBrace {
                    set!(self, p, SHORT);
                    return p + 1;
                }
                if next == Eq {
                    set!(self, p, SHORT);
                    set!(self, p + 1, DEFAULT);
                    self.cover = self.cover.min(p as u32 + 1);
                    let q = self.one(p + 2);
                    link!(self, p + 1, q);
                    return q;
                }
            }
            let mut q = p;
            let mut inner = 0;
            if k == KwAsync && !Self::ends_name(next) && !self.nl(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if k!(self, q) == Star {
                set!(self, q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if k!(self, q) == Ident && !Self::ends_name(k!(self, q + 1)) {
                if self.is_text(q, b"get") {
                    set!(self, q, GET);
                    q += 1;
                } else if self.is_text(q, b"set") {
                    set!(self, q, SET);
                    q += 1;
                }
            }
            let k = k!(self, q);
            if k == LBracket {
                q = self.computed_key(q);
            } else if is!(k, KEYISH) {
                set!(self, q, KEY);
                q += 1;
            } else {
                return self.fail(q);
            }
            if k!(self, q) == Colon {
                set!(self, q, PROP_COLON);
                let e = self.one(q + 1);
                link!(self, q, e);
                return e;
            }
            self.params_and_body(q, inner)
        }
    }

    /// `[ expression ]` as a key, returns the position after `]`.
    unsafe fn computed_key(&mut self, p: usize) -> usize {
        unsafe {
            set!(self, p, COMPUTED);
            let q = self.one(p + 1);
            self.close(p, q, c::RB)
        }
    }

    #[inline(always)]
    unsafe fn close(&mut self, open: usize, p: usize, class: u8) -> usize {
        unsafe {
            if unlikely(get!(self, p) != class) {
                return self.fail(p);
            }
            link!(self, open, p);
            link!(self, p, open);
            p + 1
        }
    }

    unsafe fn yield_expr(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            if !self.nl(q) {
                let k = k!(self, q);
                if k == Star {
                    set!(self, q, YIELD_STAR);
                    q = self.one(q + 1);
                } else if !matches!(k, RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | KwOf | TemplateMiddle | TemplateTail | TemplateMiddleCooked | TemplateTailCooked) {
                    q = self.one(q);
                }
            }
            link!(self, p, q);
            q
        }
    }

    unsafe fn async_expr(&mut self, p: usize) -> usize {
        unsafe {
            let k1 = k!(self, p + 1);
            if k1 == Arrow {
                set!(self, p, BIND);
                return self.arrow_body(p + 1, 0) | WHOLE;
            }
            if !self.nl(p + 1) {
                if k1 == KwFunction {
                    return self.function(p + 1, p, FN_EXPR, AWAIT_CTX);
                }
                if is!(k1, IDENTISH) && k!(self, p + 2) == Arrow {
                    set!(self, p + 1, BIND);
                    let q = self.arrow_body(p + 2, AWAIT_CTX);
                    link!(self, p, q);
                    return q | WHOLE;
                }
                if k1 == LParen {
                    set!(self, p, c::ID);
                    set!(self, p + 1, CALL);
                    let cover = self.cover;
                    self.cover = NO;
                    let q = self.args(p + 1);
                    if get!(self, q) == c::ARROW {
                        self.cover = cover;
                        self.again(p + 2, q);
                        set!(self, p, ASYNC);
                        return self.arrow_params(p + 1, AWAIT_CTX, p);
                    }
                    if cover != NO {
                        self.cover = cover;
                    }
                    return q;
                }
            }
            set!(self, p, c::ID);
            p + 1
        }
    }

    #[inline(never)]
    unsafe fn template(&mut self, head: usize, role: u8) -> usize {
        unsafe {
            set!(self, head, role);
            let mut part = head;
            let mut p = head;
            loop {
                p = self.seq(p + 1);
                if part != head {
                    link!(self, part, p);
                }
                match get!(self, p) {
                    c::TM => part = p,
                    c::TT => {
                        link!(self, p, head);
                        link!(self, head, p);
                        return p + 1;
                    }
                    _ => return self.fail(p),
                }
            }
        }
    }

    unsafe fn new_expr(&mut self, p: usize) -> usize {
        unsafe {
            if get!(self, p + 1) == c::DOT {
                set!(self, p, META);
                set!(self, p + 2, NAME);
                return p + 3;
            }
            let c = p + 1;
            let x = get!(self, c);
            let mut q = match x {
                c::TPL | c::ID | c::STR | c::NUM | c::LIT | c::THIS => c + 1,
                c::LET | c::STATIC | c::ASYNC | c::AWAIT => {
                    set!(self, c, c::ID);
                    c + 1
                }
                c::NEW => self.new_expr(c),
                c::LP => {
                    set!(self, c, GROUP);
                    let e = self.seq(c + 1);
                    self.close(c, e, c::RP)
                }
                c::FN => self.function(c, c, FN_EXPR, 0),
                c::CLASS => self.class(c, CLASS_EXPR),
                c::LB => {
                    set!(self, c, ARRAY);
                    self.array(c)
                }
                c::LC => {
                    set!(self, c, OBJECT);
                    self.object(c)
                }
                c::SUPER => c + 1,
                c::IMPORT if get!(self, c + 1) == c::DOT => {
                    set!(self, c, META);
                    set!(self, c + 2, NAME);
                    c + 3
                }
                c::TH => self.template(c, TPL_HEAD),
                _ => return self.fail(c),
            };
            loop {
                match get!(self, q) {
                    c::DOT => {
                        if get!(self, q + 1) != c::NAME {
                            return self.fail(q + 1);
                        }
                        q += 2;
                    }
                    c::LB => {
                        set!(self, q, INDEX);
                        q = self.index(q);
                    }
                    c::TPL => {
                        set!(self, q, TAGGED);
                        q += 1;
                    }
                    c::TH => q = self.template(q, TAG_HEAD),
                    c::LP => {
                        set!(self, q, NEWARGS);
                        q = self.args(q);
                        break;
                    }
                    c::QDOT => return self.fail(q),
                    c::EQ | c::ASOP if q == c + 1 => return self.fail(q),
                    _ => break,
                }
            }
            link!(self, p, q);
            q
        }
    }

    /// A unary expression for code that needs one alone: prefix operators, a primary expression, its postfix chain.
    #[inline(never)]
    unsafe fn operand(&mut self, p: usize) -> usize {
        unsafe {
            let x = get!(self, p);
            let q = match x {
                c::TPL..=c::THIS => p + 1,
                c::UNOP | c::ADD => {
                    set!(self, p, UNARY);
                    let q = self.operand(p + 1);
                    if get!(self, q) == c::POW {
                        return self.fail(q);
                    }
                    link!(self, p, q);
                    return q;
                }
                c::INCDEC | c::PRIV => return self.primary(p, x, false),
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => return self.primary(p, x, false),
                c::LP => {
                    set!(self, p, GROUP);
                    self.group(p)
                }
                c::LB => {
                    set!(self, p, ARRAY);
                    self.array(p)
                }
                c::LC => {
                    set!(self, p, OBJECT);
                    self.object(p)
                }
                c::FN => self.function(p, p, FN_EXPR, 0),
                _ => {
                    let q = self.primary(p, x, false);
                    if q & WHOLE != 0 {
                        return self.fail(p);
                    }
                    q
                }
            };
            self.postfix(q)
        }
    }

    unsafe fn postfix(&mut self, mut p: usize) -> usize {
        unsafe {
            loop {
                match get!(self, p) {
                    c::DOT => {
                        if get!(self, p + 1) != c::NAME {
                            return self.fail(p + 1);
                        }
                        p += 2;
                    }
                    c::LP => {
                        set!(self, p, CALL);
                        p = self.args(p);
                    }
                    c::LB => {
                        set!(self, p, INDEX);
                        p = self.index(p);
                    }
                    c::QDOT => match get!(self, p + 1) {
                        c::NAME => p += 2,
                        c::LP | c::LB => p += 1,
                        _ => return self.fail(p + 1),
                    },
                    c::INCDEC => {
                        if self.nl(p) {
                            return p;
                        }
                        if !matches!(get!(self, p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
                            return self.fail(p);
                        }
                        return p + 1;
                    }
                    c::TPL => {
                        set!(self, p, TAGGED);
                        p += 1;
                    }
                    c::TH => p = self.template(p, TAG_HEAD),
                    _ => return p,
                }
            }
        }
    }

    /// The left side of the `=` or `op=` at `p` that is not just a name.
    #[inline(never)]
    unsafe fn target_of(&mut self, p: usize, x: u8) {
        unsafe {
            let last = get!(self, p - 1);
            if last == c::NAME {
                // `a?.b += 1`, `new.target += 1`
                if p >= 2 && get!(self, p - 2) == QDOT || p >= 3 && get!(self, p - 3) == META {
                    self.fail(p);
                }
                return;
            }
            if matches!(last, c::RP | c::RB | c::RC) {
                let open = *self.link.add(p - 1) as usize;
                let what = get!(self, open);
                if what == INDEX {
                    return;
                }
                let alone = open == 0 || get!(self, open - 1) != NEW;
                if x == c::EQ && alone && matches!(what, ARRAY | OBJECT) {
                    let old = self.cover;
                    self.cover = NO;
                    self.again(open, p);
                    let q = self.target_pattern(open);
                    self.cover = if old != NO && (old as usize) < open { old } else { NO };
                    if q != p {
                        self.fail(p);
                    }
                    return;
                }
                if alone && what == GROUP {
                    self.check_simple_target(open + 1, p - 1);
                    return;
                }
            }
            self.fail(p);
        }
    }

    /// An identifier, a member expression, or either in parentheses.
    unsafe fn check_simple_target(&mut self, start: usize, end: usize) {
        unsafe {
            let last = get!(self, end - 1);
            if end == start + 1 {
                if last != c::ID {
                    self.fail(start);
                }
                return;
            }
            if matches!(get!(self, start), UNARY | PREFIX | AWAIT) {
                self.fail(start);
                return;
            }
            if last == NAME {
                if get!(self, end - 2) == QDOT || get!(self, start) == META && end == start + 3 {
                    self.fail(start);
                }
                return;
            }
            if matches!(last, c::RP | c::RB | c::RC) {
                let open = *self.link.add(end - 1) as usize;
                if get!(self, open) == INDEX {
                    return;
                }
                if open == start && k!(self, start) == LParen {
                    self.check_simple_target(start + 1, end - 1);
                    return;
                }
            }
            self.fail(start);
        }
    }

    unsafe fn target(&mut self, p: usize) -> usize {
        unsafe {
            let k = k!(self, p);
            let q = self.operand(p);
            if (k == LBracket || k == LBrace) && *self.link.add(p) as usize == q - 1 {
                self.again(p, q);
                return self.target_pattern(p);
            }
            self.check_simple_target(p, q);
            q
        }
    }

    unsafe fn target_pattern(&mut self, open: usize) -> usize {
        unsafe {
            let array = k!(self, open) == LBracket;
            let closer = if array { c::RB } else { c::RC };
            set!(self, open, if array { ARRAY_TGT } else { OBJECT_TGT });
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let x = get!(self, p);
                if x == closer {
                    break;
                }
                if x == c::SPREAD {
                    set!(self, p, REST);
                    let q = self.target(p + 1);
                    link!(self, p, q);
                    p = q;
                } else if array {
                    if x != c::COMMA {
                        p = self.target(p);
                    }
                    if get!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                } else {
                    let colon;
                    if x == c::LB {
                        colon = self.computed_key(p);
                    } else if get!(self, p + 1) == c::COLON {
                        set!(self, p, KEY);
                        colon = p + 1;
                    } else {
                        if !is!(k!(self, p), IDENTISH) {
                            return self.fail(p);
                        }
                        set!(self, p, SHORT);
                        p += 1;
                        colon = 0;
                    }
                    if colon != 0 {
                        if get!(self, colon) != c::COLON {
                            return self.fail(colon);
                        }
                        set!(self, colon, PROP_COLON);
                        p = self.target(colon + 1);
                    }
                    if get!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                    if colon != 0 {
                        link!(self, colon, p);
                    }
                }
                link!(self, sep, p);
                if get!(self, p) != c::COMMA {
                    break;
                }
                sep = p;
                p += 1;
            }
            link!(self, sep, p);
            self.close(open, p, closer)
        }
    }

    /// `= value` of a binding or target.
    #[inline(never)]
    unsafe fn default_value(&mut self, p: usize) -> usize {
        unsafe {
            set!(self, p, DEFAULT);
            let q = self.one(p + 1);
            link!(self, p, q);
            q
        }
    }

    // ------------------------------------------------------------------------------------------ bindings

    #[inline(always)]
    unsafe fn binding(&mut self, p: usize) -> usize {
        unsafe {
            if likely(get!(self, p) == c::ID) {
                set!(self, p, BIND);
                return p + 1;
            }
            self.binding_rare(p)
        }
    }

    #[inline(never)]
    unsafe fn binding_rare(&mut self, p: usize) -> usize {
        unsafe {
            if is!(k!(self, p), IDENTISH) {
                set!(self, p, BIND);
                return p + 1;
            }
            match get!(self, p) {
                c::LB => {
                    set!(self, p, ARRAY_BIND);
                    self.binding_list(p, c::RB)
                }
                c::LC => self.object_binding(p),
                _ => self.fail(p),
            }
        }
    }

    /// `( a, b )` of a function: almost always plain names.
    #[inline(always)]
    unsafe fn params(&mut self, open: usize) -> usize {
        unsafe {
            const NAMES: [u8; 16] = [c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA];
            const OUT: [u8; 16] = [BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP];
            const AT: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
            let to = self.role.add(open + 1);
            let x = _mm_loadu_si128(to.cast());
            let fits = _mm_movemask_epi8(_mm_cmpeq_epi8(x, _mm_loadu_si128(NAMES.as_ptr().cast()))) as u32;
            let ends = _mm_movemask_epi8(_mm_cmpeq_epi8(x, _mm_set1_epi8(c::RP as i8))) as u32;
            let first = !fits & fits.wrapping_add(1);
            if likely(first & ends & 0xAAAB != 0) {
                let at = open + 1;
                let len = first.trailing_zeros();
                let inside = _mm_cmpgt_epi8(_mm_set1_epi8(len as i8), _mm_loadu_si128(AT.as_ptr().cast()));
                _mm_storeu_si128(to.cast(), _mm_blendv_epi8(x, _mm_loadu_si128(OUT.as_ptr().cast()), inside));
                let step = _mm256_add_epi32(_mm256_set1_epi32(at as i32 + 2), _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7));
                _mm256_storeu_si256(self.link.add(at).cast(), step);
                _mm256_storeu_si256(self.link.add(at + 8).cast(), _mm256_add_epi32(step, _mm256_set1_epi32(8)));
                let q = at + len as usize;
                link!(self, open, q);
                link!(self, q, open);
                return q + 1;
            }
            self.binding_list(open, c::RP)
        }
    }

    /// Elements of an array pattern or a parameter list, holes allowed in the former.
    #[inline(never)]
    unsafe fn binding_list(&mut self, open: usize, closer: u8) -> usize {
        unsafe {
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let x = get!(self, p);
                if x == closer {
                    break;
                }
                if x == c::COMMA {
                    if closer != c::RB {
                        return self.fail(p);
                    }
                } else {
                    if x == c::SPREAD {
                        set!(self, p, REST);
                        let q = self.binding(p + 1);
                        link!(self, p, q);
                        p = q;
                    } else {
                        p = self.binding(p);
                    }
                    if get!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                }
                link!(self, sep, p);
                if get!(self, p) != c::COMMA {
                    break;
                }
                sep = p;
                p += 1;
            }
            link!(self, sep, p);
            self.close(open, p, closer)
        }
    }

    #[inline(never)]
    unsafe fn object_binding(&mut self, open: usize) -> usize {
        unsafe {
            set!(self, open, OBJECT_BIND);
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let x = get!(self, p);
                if x == c::RC {
                    break;
                }
                if x == c::SPREAD {
                    set!(self, p, REST);
                    let q = self.binding(p + 1);
                    link!(self, p, q);
                    p = q;
                } else {
                    let k = k!(self, p);
                    let colon;
                    if x == c::LB {
                        colon = self.computed_key(p);
                    } else if get!(self, p + 1) != c::COLON {
                        if !is!(k, IDENTISH) {
                            return self.fail(p);
                        }
                        set!(self, p, SHORT_BIND);
                        p += 1;
                        colon = 0;
                    } else {
                        if !is!(k, KEYISH) {
                            return self.fail(p);
                        }
                        set!(self, p, KEY);
                        colon = p + 1;
                    }
                    if colon != 0 {
                        if get!(self, colon) != c::COLON {
                            return self.fail(colon);
                        }
                        set!(self, colon, PROP_COLON);
                        p = self.binding(colon + 1);
                    }
                    if get!(self, p) == c::EQ {
                        p = self.default_value(p);
                    }
                    if colon != 0 {
                        link!(self, colon, p);
                    }
                }
                link!(self, sep, p);
                if get!(self, p) != c::COMMA {
                    break;
                }
                sep = p;
                p += 1;
            }
            link!(self, sep, p);
            self.close(open, p, c::RC)
        }
    }

    // ------------------------------------------------------------------------------------------ statements, the rest

    #[inline(always)]
    unsafe fn semicolon(&mut self, p: usize) -> usize {
        unsafe {
            let x = get!(self, p);
            if likely(x == c::SEMI) {
                return p + 1;
            }
            if x == c::RC || x == c::EOF || self.nl(p) {
                return p;
            }
            self.fail(p)
        }
    }

    #[inline(always)]
    unsafe fn block(&mut self, open: usize, role: u8) -> usize {
        unsafe {
            set!(self, open, role);
            self.run::<true>(open, BLOCK_BODY)
        }
    }
    #[inline(always)]
    unsafe fn stmt(&mut self, p: usize) -> usize {
        unsafe { self.run::<true>(p, SINGLE) }
    }

    #[inline(never)]
    unsafe fn labeled(&mut self, p: usize) -> usize {
        unsafe {
            set!(self, p, LABEL);
            set!(self, p + 1, LABEL_COLON);
            let q = self.stmt(p + 2);
            link!(self, p + 1, q);
            q
        }
    }

    #[inline(never)]
    unsafe fn stmt_rare(&mut self, p: usize, x: u8) -> usize {
        unsafe {
            match x {
                c::SEMI => {
                    set!(self, p, EMPTY);
                    p + 1
                }
                c::LET => {
                    set!(self, p, c::ID);
                    self.ident_stmt(p)
                }
                c::DO => {
                    let q = self.stmt(p + 1);
                    if get!(self, q) != c::WHILE {
                        return self.fail(q);
                    }
                    set!(self, q, DO_WHILE);
                    let mut e = self.head(q + 1);
                    if get!(self, e) == c::SEMI {
                        e += 1;
                    }
                    link!(self, q, e);
                    link!(self, p, e);
                    e
                }
                c::THROW => {
                    if self.nl(p + 1) {
                        return self.fail(p + 1);
                    }
                    let q = self.seq(p + 1);
                    let q = self.semicolon(q);
                    link!(self, p, q);
                    q
                }
                c::BREAK | c::CONTINUE => {
                    let mut q = p + 1;
                    if is!(k!(self, q), IDENTISH) && !self.nl(q) {
                        set!(self, q, LABEL);
                        q += 1;
                    }
                    let q = self.semicolon(q);
                    link!(self, p, q);
                    q
                }
                c::TRY => self.try_stmt(p),
                c::SWITCH => self.switch_stmt(p),
                c::DEBUGGER => {
                    let q = self.semicolon(p + 1);
                    link!(self, p, q);
                    q
                }
                c::CLASS => self.class(p, CLASS_DECL),
                c::ASYNC => {
                    if k!(self, p + 1) == KwFunction && !self.nl(p + 1) {
                        return self.function(p + 1, p, FN_DECL, AWAIT_CTX);
                    }
                    self.ident_stmt(p)
                }
                c::IMPORT => {
                    let k = k!(self, p + 1);
                    if k == LParen || k == Dot {
                        return EXPRESSION;
                    }
                    self.import(p)
                }
                c::EXPORT => self.export(p),
                c::YIELD | c::AWAIT | c::STATIC => self.ident_stmt(p),
                _ => EXPRESSION,
            }
        }
    }

    /// A keyword used as a name starts a statement.
    unsafe fn ident_stmt(&mut self, p: usize) -> usize {
        unsafe {
            if k!(self, p + 1) == Colon {
                return self.labeled(p);
            }
            EXPRESSION
        }
    }

    /// `( expression )`, returns the position after `)`.
    unsafe fn head(&mut self, p: usize) -> usize {
        unsafe {
            if unlikely(get!(self, p) != c::LP) {
                return self.fail(p);
            }
            set!(self, p, HEAD);
            self.group(p)
        }
    }

    /// `var a = 1, {b} = c`: everything up to the terminator, which the caller handles.
    #[inline(always)]
    unsafe fn var_decl(&mut self, p: usize, noin: bool) -> usize {
        unsafe {
            let mut q = p + 1;
            let mut sep = p;
            loop {
                q = self.binding(q);
                if get!(self, q) == c::EQ {
                    set!(self, q, INIT);
                    let e = if noin { self.run::<false>(q + 1, K_ONE_NOIN) } else { self.one(q + 1) };
                    link!(self, q, e);
                    q = e;
                }
                link!(self, sep, q);
                if get!(self, q) != c::COMMA {
                    return q;
                }
                set!(self, q, DSEP);
                sep = q;
                q += 1;
            }
        }
    }

    /// `for ( ... )`; returns the position after `)`.
    #[inline(never)]
    unsafe fn for_head(&mut self, p: usize) -> usize {
        unsafe {
            let mut open = p + 1;
            if get!(self, open) == c::AWAIT {
                set!(self, open, FOR_AWAIT);
                open += 1;
            }
            if get!(self, open) != c::LP {
                return self.fail(open);
            }
            set!(self, open, FOR_HEAD);
            let mut q = open + 1;
            let k = k!(self, q);
            let mut iter = false;
            if k == Semi {
            } else if k == KwVar || k == KwConst || (k == KwLet && {
                let n = k!(self, q + 1);
                (is!(n, IDENTISH) && n != KwOf) || n == LBrace || n == LBracket || (n == KwOf && k!(self, q + 2) != RParen)
            }) {
                let d = q;
                set!(self, d, VAR);
                q = self.var_decl(q, true);
                link!(self, d, q);
                iter = matches!(k!(self, q), KwOf | KwIn);
            } else {
                let start = q;
                q = self.run::<false>(q, K_SEQ_NOIN);
                let k = k!(self, q);
                if k == KwOf || k == KwIn {
                    iter = true;
                    self.for_target(start, q);
                }
            }
            if iter {
                let of = k!(self, q) == KwOf;
                set!(self, q, if of { FOR_OF } else { FOR_IN });
                let e = if of { self.one(q + 1) } else { self.seq(q + 1) };
                link!(self, q, e);
                q = e;
            } else {
                if get!(self, q) != c::SEMI {
                    return self.fail(q);
                }
                set!(self, q, FOR_SEMI);
                q += 1;
                if get!(self, q) != c::SEMI {
                    q = self.seq(q);
                }
                if get!(self, q) != c::SEMI {
                    return self.fail(q);
                }
                set!(self, q, FOR_SEMI);
                q += 1;
                if get!(self, q) != c::RP {
                    q = self.seq(q);
                }
            }
            self.close(open, q, c::RP)
        }
    }

    /// The left side of a for-in or for-of head: patterns are read again as targets.
    unsafe fn for_target(&mut self, start: usize, end: usize) {
        unsafe {
            let last = get!(self, end - 1);
            if last == NAME || (last == c::ID && end == start + 1) {
                return;
            }
            let k = k!(self, start);
            if (k == LBracket || k == LBrace) && *self.link.add(start) as usize == end - 1 {
                let cover = self.cover;
                self.cover = NO;
                self.again(start, end);
                let q = self.target_pattern(start);
                self.cover = if cover != NO && (cover as usize) < start { cover } else { NO };
                if q != end {
                    self.fail(end);
                }
                return;
            }
            self.check_simple_target(start, end);
        }
    }

    unsafe fn try_stmt(&mut self, p: usize) -> usize {
        unsafe {
            if get!(self, p + 1) != c::LC {
                return self.fail(p + 1);
            }
            let mut q = self.block(p + 1, BLOCK);
            let mut ok = false;
            if get!(self, q) == c::CATCH {
                let head = q;
                q += 1;
                if get!(self, q) == c::LP {
                    set!(self, q, CATCH_HEAD);
                    let e = self.binding(q + 1);
                    q = self.close(q, e, c::RP);
                }
                if get!(self, q) != c::LC {
                    return self.fail(q);
                }
                q = self.block(q, BLOCK);
                link!(self, head, q);
                ok = true;
            }
            if get!(self, q) == c::FINALLY {
                let f = q;
                if get!(self, q + 1) != c::LC {
                    return self.fail(q + 1);
                }
                q = self.block(q + 1, BLOCK);
                link!(self, f, q);
                ok = true;
            }
            if !ok {
                return self.fail(q);
            }
            link!(self, p, q);
            q
        }
    }

    unsafe fn switch_stmt(&mut self, p: usize) -> usize {
        unsafe {
            let open = self.head(p + 1);
            if get!(self, open) != c::LC {
                return self.fail(open);
            }
            set!(self, open, SWITCH_BODY);
            let mut q = open + 1;
            loop {
                let clause = q;
                match get!(self, q) {
                    c::CASE => q = self.seq(q + 1),
                    c::DEFAULT => q += 1,
                    _ => break,
                }
                if get!(self, q) != c::COLON {
                    return self.fail(q);
                }
                set!(self, q, CASE_COLON);
                q += 1;
                q = self.run::<true>(q, CLAUSE);
                link!(self, clause, q);
            }
            let q = self.close(open, q, c::RC);
            link!(self, p, q);
            q
        }
    }

    /// `p` is the `function` keyword, `anchor` the first token of the node.
    #[inline(never)]
    unsafe fn function(&mut self, p: usize, anchor: usize, role: u8, asy: u32) -> usize {
        unsafe {
            set!(self, p, role);
            let mut q = p + 1;
            let mut inner = asy;
            if k!(self, q) == Star {
                set!(self, q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            if is!(k!(self, q), IDENTISH) {
                set!(self, q, BIND);
                q += 1;
            }
            let q = self.params_and_body(q, inner);
            link!(self, p, q);
            link!(self, anchor, q);
            q
        }
    }

    /// A plain function up to its body; returns the position of the brace. The context is that of the body then.
    #[inline(never)]
    unsafe fn function_head(&mut self, p: usize, role: u8) -> usize {
        unsafe {
            set!(self, p, role);
            let mut q = p + 1;
            self.ctx = 0;
            if k!(self, q) == Star {
                set!(self, q, FN_STAR);
                self.ctx = YIELD_CTX;
                q += 1;
            }
            if is!(k!(self, q), IDENTISH) {
                set!(self, q, BIND);
                q += 1;
            }
            if unlikely(get!(self, q) != c::LP) {
                return self.fail(q);
            }
            set!(self, q, PARAMS);
            let q = self.params(q);
            if unlikely(get!(self, q) != c::LC) {
                return self.fail(q);
            }
            set!(self, q, FNBODY);
            q
        }
    }

    #[inline(always)]
    unsafe fn params_and_body(&mut self, open: usize, inner: u32) -> usize {
        unsafe {
            if unlikely(get!(self, open) != c::LP) {
                return self.fail(open);
            }
            set!(self, open, PARAMS);
            let old = self.ctx;
            self.ctx = inner;
            let q = self.params(open);
            if unlikely(get!(self, q) != c::LC) {
                return self.fail(q);
            }
            let q = self.block(q, FNBODY);
            self.ctx = old;
            q
        }
    }

    #[inline(never)]
    unsafe fn class(&mut self, p: usize, role: u8) -> usize {
        unsafe {
            set!(self, p, role);
            let mut q = p + 1;
            let x = get!(self, q);
            if x != c::LC && x != c::EXTENDS {
                if !is!(k!(self, q), IDENTISH) {
                    return self.fail(q);
                }
                set!(self, q, BIND);
                q += 1;
            }
            if get!(self, q) == c::EXTENDS {
                let e = self.operand(q + 1);
                link!(self, q, e);
                q = e;
            }
            if get!(self, q) != c::LC {
                return self.fail(q);
            }
            let open = q;
            set!(self, open, CLASS_BODY);
            q += 1;
            loop {
                let x = get!(self, q);
                if x == c::RC {
                    break;
                }
                if x == c::SEMI {
                    set!(self, q, EMPTY);
                    q += 1;
                    continue;
                }
                if x == c::EOF {
                    return self.fail(q);
                }
                q = self.member(q);
            }
            let q = self.close(open, q, c::RC);
            link!(self, p, q);
            q
        }
    }

    /// Whether the token after a would-be modifier shows it is the member's own name instead.
    fn ends_name(k: u8) -> bool {
        matches!(k, LParen | Eq | Semi | RBrace | Comma | Colon | Eof)
    }

    unsafe fn member(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p;
            let mut inner = 0;
            if k!(self, q) == KwStatic && !Self::ends_name(k!(self, q + 1)) {
                if k!(self, q + 1) == LBrace {
                    let old = self.ctx;
                    self.ctx = 0;
                    let e = self.block(q + 1, STATIC_BLOCK);
                    self.ctx = old;
                    link!(self, q, e);
                    return e;
                }
                q += 1;
            }
            if k!(self, q) == KwAsync && !Self::ends_name(k!(self, q + 1)) && !self.nl(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if k!(self, q) == Star {
                set!(self, q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if k!(self, q) == Ident && !Self::ends_name(k!(self, q + 1)) {
                if self.is_text(q, b"get") && k!(self, q + 1) != Star {
                    set!(self, q, GET);
                    q += 1;
                } else if self.is_text(q, b"set") && k!(self, q + 1) != Star {
                    set!(self, q, SET);
                    q += 1;
                }
            }
            let k = k!(self, q);
            if k == LBracket {
                q = self.computed_key(q);
            } else if is!(k, KEYISH) || k == PrivateIdent || k == PrivateIdentEscaped {
                set!(self, q, KEY);
                q += 1;
            } else {
                return self.fail(q);
            }
            if get!(self, q) == c::LP {
                return self.params_and_body(q, inner);
            }
            if get!(self, q) == c::EQ {
                set!(self, q, FIELD);
                let old = self.ctx;
                self.ctx = 0;
                let e = self.one(q + 1);
                self.ctx = old;
                link!(self, q, e);
                q = e;
            }
            self.semicolon(q)
        }
    }

    // ------------------------------------------------------------------------------------------ modules

    unsafe fn specifiers(&mut self, open: usize, role: u8) -> usize {
        unsafe {
            set!(self, open, role);
            let import = role == IMPORT_SPECS;
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = k!(self, p);
                if k == RBrace {
                    break;
                }
                if !(is!(k, NAMEISH) || k == String || k == StringCooked) {
                    return self.fail(p);
                }
                if k!(self, p + 1) == KwAs && k!(self, p + 2) != Comma && k!(self, p + 2) != RBrace {
                    set!(self, p, if import { IMPORTED } else { REF });
                    set!(self, p + 1, AS);
                    set!(self, p + 2, if import { BIND } else { EXPORTED });
                    p += 3;
                } else {
                    set!(self, p, if import { SHORT_BIND } else { SHORT });
                    p += 1;
                }
                link!(self, sep, p);
                if k!(self, p) != Comma {
                    break;
                }
                sep = p;
                p += 1;
            }
            link!(self, sep, p);
            self.close(open, p, c::RC)
        }
    }

    /// `"module" with { type: "json" };` after `from` or a bare `import`.
    unsafe fn source(&mut self, p: usize) -> usize {
        unsafe {
            let k = k!(self, p);
            if k != String && k != StringCooked {
                return self.fail(p);
            }
            set!(self, p, SOURCE);
            let mut p = p + 1;
            if k!(self, p) == KwWith && k!(self, p + 1) == LBrace {
                let open = p + 1;
                set!(self, open, ATTRS);
                let mut q = open + 1;
                let mut sep = open;
                loop {
                    if k!(self, q) == RBrace {
                        break;
                    }
                    if !is!(k!(self, q), KEYISH) || k!(self, q + 1) != Colon {
                        return self.fail(q);
                    }
                    set!(self, q, KEY);
                    set!(self, q + 1, PROP_COLON);
                    set!(self, q + 2, LIT);
                    q += 3;
                    link!(self, q - 2, q);
                    link!(self, sep, q);
                    if k!(self, q) != Comma {
                        break;
                    }
                    sep = q;
                    q += 1;
                }
                link!(self, sep, q);
                p = self.close(open, q, c::RC);
            }
            self.semicolon(p)
        }
    }

    unsafe fn import(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            let k = k!(self, q);
            if k != String && k != StringCooked {
                if is!(k, IDENTISH) && !(k == KwFrom && matches!(k!(self, q + 1), String | StringCooked)) {
                    set!(self, q, BIND);
                    q += 1;
                    if k!(self, q) == Comma {
                        link!(self, q, q + 1);
                        q += 1;
                    }
                }
                if k!(self, q) == Star {
                    set!(self, q, STAR);
                    if k!(self, q + 1) != KwAs {
                        return self.fail(q + 1);
                    }
                    set!(self, q + 1, AS);
                    set!(self, q + 2, BIND);
                    q += 3;
                } else if k!(self, q) == LBrace {
                    q = self.specifiers(q, IMPORT_SPECS);
                }
                if k!(self, q) != KwFrom {
                    return self.fail(q);
                }
                set!(self, q, FROM);
                q += 1;
            }
            let e = self.source(q);
            link!(self, p, e);
            e
        }
    }

    unsafe fn export(&mut self, p: usize) -> usize {
        unsafe {
            let q = p + 1;
            let e = match k!(self, q) {
                KwDefault => {
                    set!(self, q, EXPORT_DEFAULT);
                    let d = q + 1;
                    match k!(self, d) {
                        KwFunction => self.function(d, d, FN_DECL, 0),
                        KwAsync if k!(self, d + 1) == KwFunction && !self.nl(d + 1) => self.function(d + 1, d, FN_DECL, AWAIT_CTX),
                        KwClass => self.class(d, CLASS_DECL),
                        _ => {
                            let e = self.one(d);
                            self.semicolon(e)
                        }
                    }
                }
                LBrace => {
                    let e = self.specifiers(q, EXPORT_SPECS);
                    if k!(self, e) == KwFrom {
                        set!(self, e, FROM);
                        self.source(e + 1)
                    } else {
                        self.semicolon(e)
                    }
                }
                Star => {
                    set!(self, q, STAR);
                    let mut e = q + 1;
                    if k!(self, e) == KwAs {
                        set!(self, e, AS);
                        set!(self, e + 1, EXPORTED);
                        e += 2;
                    }
                    if k!(self, e) != KwFrom {
                        return self.fail(e);
                    }
                    set!(self, e, FROM);
                    self.source(e + 1)
                }
                KwVar | KwLet | KwConst | KwFunction | KwClass | KwAsync => self.stmt(q),
                _ => return self.fail(q),
            };
            link!(self, p, e);
            e
        }
    }
}
