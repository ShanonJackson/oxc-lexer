// ---------------------------------------------------------------------------------------------- expressions in loops

use crate::simd::{V, and, eq, ld, likely, lut_kind, or, sel, sv, unlikely};
use core::arch::x86_64::*;

/// Token classes. A complete operand has the number of its role (`REF`, `LIT`, `THIS`), what ends an expression lies between `EOF` and `TM`,
/// and infix operators ascend by precedence from `QQ` to `MUL`.
mod c {
    macro_rules! consts { ($($n:ident = $v:expr),+ $(,)?) => { $(pub const $n: u8 = $v;)+ } }
    consts! {
        COMMA = 1, EOF = 2, CLAUSE = 3, RP = 4, RB = 5, RC = 6, COLON = 7, SEMI = 8, TT = 9, TM = 10,
        ID = 12, LIT = 13, THIS = 14, EQ = 15, ASOP = 16, ARROW = 17,
        QQ = 18, OROR = 19, ANDAND = 20, BOR = 21, XOR = 22, BAND = 23, EQL = 24, REL = 25, SHIFT = 26, ADD = 27, MUL = 28,
        QUES = 29, POW = 31, UNOP = 32, BANG = 33, DOT = 34, LP = 35, LB = 36, LC = 37, QDOT = 38, TH = 39, INCDEC = 40, AS = 41,
        FN = 42, NEW = 43, SPREAD = 44, AWAIT = 45, NAME = 46, ODD = 47,
    }
}
const _: () = assert!(c::ID == REF && c::LIT == LIT && c::THIS == THIS);

const fn classes(ts: bool) -> [u8; 256] {
    let mut t = [c::ODD; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = c::$c;)+)+ } }
    m! {
        Eof => EOF, Ident | IdentEscaped | KwOf | KwFrom | KwAs | KwStatic | KwUsing => ID,
        String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex | RegExp | KwNull | KwTrue | KwFalse
            | TemplateNoSub | TemplateNoSubCooked => LIT,
        TemplateHead | TemplateHeadCooked => TH, TemplateMiddle | TemplateMiddleCooked => TM,
        TemplateTail | TemplateTailCooked => TT, LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB,
        RBracket => RB, Dot => DOT, Ellipsis => SPREAD, Semi => SEMI, Comma => COMMA, Colon => COLON, Question => QUES,
        OptionalChain => QDOT, Nullish => QQ, PipePipe => OROR, Arrow => ARROW, Lt | Le | Gt | Ge | KwInstanceof | KwIn => REL,
        Eq => EQ, EqEq | EqEqEq | BangEq | BangEqEq => EQL, Bang | Tilde | KwTypeof | KwVoid | KwDelete => UNOP,
        Plus | Minus => ADD, PlusPlus | MinusMinus => INCDEC, Star | Slash | Percent => MUL, StarStar => POW, Amp => BAND,
        AmpAmp => ANDAND, Pipe => BOR, Caret => XOR, LShift | RShift | URShift => SHIFT,
        PlusEq | MinusEq | StarEq | StarStarEq | SlashEq | PercentEq | AmpEq | AmpAmpEq | PipeEq | PipePipeEq | CaretEq | LShiftEq
            | RShiftEq | URShiftEq | NullishEq => ASOP,
        KwThis => THIS, KwNew => NEW, KwFunction => FN, KwAwait => AWAIT, KwCase | KwDefault => CLAUSE,
    }
    if ts {
        let mut i = KwAbstract;
        while i <= KwUnknown {
            t[i as usize] = c::ID;
            i += 1;
        }
        m! { Bang => BANG, KwAs | KwSatisfies => AS, }
    }
    t
}
static CLASS: [[u8; 256]; 2] = [classes(false), classes(true)];

static KEYISH: [bool; 256] = {
    let mut t = [false; 256];
    let mut i = 0;
    while i < 256 {
        let k = i as u8;
        t[i] = is_name_kind(k) || matches!(k, String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex);
        i += 1;
    }
    t
};

/// Set in a position: a complete assignment expression ends there, no operator can follow.
const WHOLE: usize = 1 << 63;
/// Set in a position: an operand ends there that no call, member or type arguments can follow.
const TAIL: usize = 1 << 62;
/// Set in a position: there is a `=>`, and the parameters in front of it have been read.
const ARROWED: usize = 1 << 61;
/// Set in the position that a group returns if it is not closed there: `(a, ...b)`, `(a,)`, `(a: B` or an error.
const OPEN: usize = 1 << 62;

/// A waiting operator is `(frame + level) << 32 | position`. Levels are classes; these are not infix operators.
const L_SEQ: u64 = 13 << 32;
const L_ASSIGN: u64 = 14 << 32;
const L_INFIX: u64 = (c::QQ as u64) << 32;
const L_AND: u64 = (c::ANDAND as u64) << 32;
const L_REL: u64 = (c::REL as u64) << 32;
const L_POW: u64 = (c::POW as u64) << 32;
const L_UNARY: u64 = 33 << 32;
/// The `?.` of an operand: above all operators, so that nothing can be assigned to it.
const L_CHAIN: u64 = 41 << 32;
/// Distance between the levels of nested frames.
const FRAME: u64 = 64 << 32;

/// Kinds of frame.
mod f {
    /// `f(a, b)`, `new F(a, b)`
    pub const ARGS: u8 = 0;
    /// `[a, b]`
    pub const ARRAY: u8 = 1;
    /// `a[b]`
    pub const INDEX: u8 = 2;
    /// `(a)`
    pub const GROUP: u8 = 3;
    /// An expression up to whatever ends it
    pub const SEQ: u8 = 4;
    /// An assignment expression: a comma ends it
    pub const ONE: u8 = 5;
    /// `{a: b}`
    pub const OBJECT: u8 = 6;
}

/// What is kept between files.
#[derive(Default)]
pub struct Rst {
    lane: Vec<u8>,
    waiting: Vec<u64>,
}
impl Rst {
    pub fn reserve(&mut self, n: usize) {
        if self.lane.len() < n + 96 {
            self.lane = vec![0; n + 96];
            self.waiting = vec![0; n + 96];
        }
    }
    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        assert!(out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        self.reserve(t.n);
        self.waiting[0] = 0; // less than every operator
        let k = t.padded_kinds();
        // SAFETY: there is room for 64 more kinds in front and behind, and for 96 more classes.
        unsafe {
            if t.ts { lanes::<true>(k, self.lane.as_mut_ptr(), t.n) } else { lanes::<false>(k, self.lane.as_mut_ptr(), t.n) }
        }
        let mut p = Rd {
            k,
            c: self.lane.as_ptr(),
            top: self.waiting.as_mut_ptr(),
            base: FRAME,
            role: out.role.as_mut_ptr(),
            link: out.link.as_mut_ptr(),
            spans: t.spans.as_ptr(),
            src: t.src.as_ptr(),
            n: t.n,
            err: NO,
            covers: 0,
            cover: 0,
            known: 0,
            chain: 0,
            nameless: 0,
            module: t.module,
            ts: t.ts,
            jsx: t.jsx,
            marks: std::ptr::null_mut(),
            marked: 0,
            vain: Vec::new(),
            reached: 0,
            floor: 0,
            _m: std::marker::PhantomData,
        };
        // The tape does not tell a script from a CommonJS module, whose top level is a function body: `return` passes there.
        let ctx = IN | ANY | if t.module { AWAIT_CTX | OUTER } else { RETURN_CTX };
        let mut i = 0;
        if t.kinds[0] == Hashbang {
            out.role[0] = HASHBANG;
            i = 1;
        }
        while i < t.n {
            i = p.stmt(i, ctx);
            if p.covers != 0 {
                let c = p.cover as usize;
                p.fail(c);
            }
            if p.err != NO {
                return Err(p.err as usize);
            }
        }
        Ok(())
    }
}

/// Classes of all tokens, 32 at a time.
#[inline(never)]
unsafe fn lanes<const TS: bool>(k: *const u8, out: *mut u8, n: usize) {
    unsafe {
        let b = crate::simd::b;
        let mut i = 0;
        while i < n {
            let x = ld(k.add(i));
            let before = ld(k.add(i).sub(1));
            // Identifiers and private names, plain or escaped, and keywords
            let y = and(x, b(!16));
            let name = or(or(eq(y, b(Ident)), eq(y, b(PrivateIdent))), _mm256_cmpgt_epi8(_mm256_setzero_si256(), x));
            let behind = or(eq(before, b(Dot)), eq(before, b(OptionalChain)));
            let v: V = lut_kind(&CLASS[TS as usize], x);
            sv(out.add(i), sel(v, b(c::NAME), and(behind, name)));
            i += 32;
        }
        for j in 0..32 {
            *out.add(n + j) = c::EOF;
        }
    }
}

macro_rules! c { ($s:expr, $i:expr) => { unsafe { *$s.c.add($i) } }; }
#[inline(always)]
fn is_leaf(x: u8) -> bool {
    x.wrapping_sub(c::ID) <= c::THIS - c::ID
}

impl Rd<'_> {
    /// Reads operands and operators until something ends the frame `F`. Frames with a bracket start at `open + 1`, link the bracket and
    /// return the position behind it; the others return the position of the token that ends them.
    #[inline(always)]
    fn frame<const F: u8>(&mut self, open: usize, mut p: usize, mut top: *mut u64, base: u64, ctx: u32) -> usize {
        // SAFETY: the lanes are longer than the tape and end in `EOF`, at which every loop stops. An operator waits once per token at most.
        unsafe {
            let (cl, role, link) = (self.c, self.role, self.link);
            let bracket = matches!(F, f::ARGS | f::ARRAY | f::INDEX | f::GROUP | f::OBJECT);
            let list = matches!(F, f::ARGS | f::ARRAY);
            let closer = match F {
                f::ARGS | f::GROUP => c::RP,
                f::OBJECT => c::RC,
                _ => c::RB,
            };
            // The comma (or opener) in front of the current element, and in objects the colon in front of the value.
            let mut sep = open;
            let mut colon = open;
            // The token behind an operand that no call, member or type arguments can follow.
            let mut tail = 0usize;
            macro_rules! pop { ($level:expr) => {
                let level: u64 = $level;
                let mut t = *top;
                while t >= level {
                    *link.add(t as u32 as usize) = p as u32;
                    top = top.sub(1);
                    t = *top;
                }
            }; }
            macro_rules! push { ($level:expr) => {
                top = top.add(1);
                *top = ($level) | p as u64;
            }; }
            macro_rules! close { () => {{
                if F == f::OBJECT {
                    *link.add(colon) = p as u32;
                }
                if list || F == f::OBJECT {
                    *link.add(sep) = p as u32;
                }
                *link.add(open) = p as u32;
                *link.add(p) = open as u32;
                *role.add(p) = CLOSE;
                return p + 1;
            }}; }
            // The expression is over in front of `p`, whatever stands there.
            macro_rules! leave { () => {{
                pop!(base + L_SEQ);
                return if F == f::GROUP { p | OPEN } else if bracket { self.fail(p) } else { p };
            }}; }
            // Behind something that no operator can follow.
            macro_rules! whole { () => {{
                let after = *cl.add(p);
                if !(after == c::COMMA || after.wrapping_sub(c::EOF) <= c::TM - c::EOF) {
                    leave!();
                }
            }}; }
            // Behind something that only operators can follow.
            macro_rules! tail { () => {{
                tail = p;
                let after = *cl.add(p);
                if after == c::EQ || after == c::ASOP {
                    return self.fail(p);
                }
                if matches!(after, c::LP | c::LB | c::LIT | c::TH | c::DOT | c::QDOT | c::INCDEC | c::BANG | c::ARROW) {
                    leave!();
                }
            }}; }
            'k: loop {
                if F == f::OBJECT {
                    let after = *cl.add(p + 1);
                    if likely(after == c::COLON && KEYISH[k!(self, p) as usize]) {
                        role.add(p).cast::<u16>().write_unaligned(KEY as u16 | (PROP_COLON as u16) << 8);
                        colon = p + 1;
                        p += 2;
                    } else {
                        colon = open;
                        let x = *cl.add(p);
                        if x == c::RC {
                            close!();
                        }
                        if x == c::ID && (after == c::COMMA || after == c::RC) {
                            *role.add(p) = SHORT;
                            p += 1;
                        } else {
                            p = self.within(top, base, |s| s.property(p, ctx));
                        }
                        let after = *cl.add(p);
                        if after == c::COMMA {
                            *role.add(p) = SEP;
                            *link.add(sep) = p as u32;
                            sep = p;
                            p += 1;
                            continue 'k;
                        }
                        if after == c::RC {
                            close!();
                        }
                        return self.fail(p);
                    }
                }
                'operand: loop {
                    macro_rules! arrow { () => {{
                        if self.nl(p) {
                            return self.fail(p);
                        }
                        *role.add(p) = ARROW;
                        // `yield` and `await` of the code around it end here.
                        if *cl.add(p + 1) == c::LC {
                            let q = self.within(top, base, |s| s.block(p + 1, FNBODY, IN | ANY | RETURN_CTX));
                            *link.add(p) = q as u32;
                            p = q;
                        } else if likely(ctx & (YIELD_CTX | AWAIT_CTX | AMBIENT) == 0) {
                            push!(base + L_ASSIGN);
                            p += 1;
                            continue 'operand;
                        } else {
                            let q = self.one_at(p + 1, top, base + FRAME, ctx & (IN | TERN) | ANY);
                            *link.add(p) = q as u32;
                            p = q;
                        }
                        whole!();
                    }}; }
                    let x = *cl.add(p);
                    if likely(is_leaf(x)) {
                        *role.add(p) = x;
                        p += 1;
                    } else if x == c::UNOP || x == c::ADD || x == c::BANG {
                        *role.add(p) = UNARY;
                        push!(base + L_UNARY);
                        p += 1;
                        continue 'operand;
                    } else if x == c::AWAIT && ctx & AWAIT_CTX != 0 {
                        *role.add(p) = AWAIT;
                        push!(base + L_UNARY);
                        p += 1;
                        continue 'operand;
                    } else {
                        if list && sep + 1 == p {
                            if x == closer {
                                // `f()`, `[a, ]`
                                close!();
                            }
                            if x == c::SPREAD {
                                *role.add(p) = SPREAD;
                                push!(base + L_ASSIGN);
                                p += 1;
                                continue 'operand;
                            }
                            if F == f::ARRAY && x == c::COMMA {
                                *role.add(p) = SEP;
                                *link.add(sep) = p as u32;
                                sep = p;
                                p += 1;
                                continue 'operand;
                            }
                        }
                        p = self.prim(p, x, top, base, ctx);
                        if unlikely(p >= ARROWED) {
                            if p & WHOLE != 0 {
                                p &= !WHOLE;
                                whole!();
                            } else if p & TAIL != 0 {
                                p &= !TAIL;
                                tail!();
                            } else {
                                p &= !ARROWED;
                                arrow!();
                            }
                        }
                    }
                    'after: loop {
                        let x = *cl.add(p);
                        if x == c::DOT {
                            if unlikely(*cl.add(p + 1) != c::NAME) {
                                return self.fail(p + 1);
                            }
                            role.add(p).cast::<u16>().write_unaligned(DOT as u16 | (NAME as u16) << 8);
                            p += 2;
                            continue 'after;
                        }
                        if x == c::LP {
                            *role.add(p) = CALL;
                            p = self.args_at(p, top, base + FRAME, fresh(ctx));
                            continue 'after;
                        }
                        if x.wrapping_sub(c::EOF) <= c::TM - c::EOF {
                            pop!(base + L_SEQ);
                            if !bracket {
                                return p;
                            }
                            if unlikely(x != closer) {
                                return if F == f::GROUP { p | OPEN } else { self.fail(p) };
                            }
                            close!();
                        }
                        if x == c::COMMA {
                            pop!(base + L_SEQ);
                            if F == f::ONE {
                                return p;
                            }
                            if list || F == f::OBJECT {
                                *role.add(p) = SEP;
                                if F == f::OBJECT {
                                    *link.add(colon) = p as u32;
                                }
                                *link.add(sep) = p as u32;
                                sep = p;
                                p += 1;
                                if F == f::OBJECT { continue 'k } else { continue 'operand }
                            }
                            // `(a, ...b) =>` and `(a,) =>`: the caller turns the group into parameters.
                            if matches!(*cl.add(p + 1), c::SPREAD | c::RP) {
                                return if F == f::GROUP { p | OPEN } else if bracket { self.fail(p) } else { p };
                            }
                            *role.add(p) = SEQ;
                            push!(base + L_SEQ);
                            p += 1;
                            continue 'operand;
                        }
                        if x.wrapping_sub(c::QQ) <= c::MUL - c::QQ {
                            if x == c::REL {
                                let k = k!(self, p);
                                if k == KwIn && ctx & IN == 0 {
                                    leave!();
                                }
                                if k == Lt && self.ts && tail != p && self.may_be_targs(p) {
                                    if TYPE_NAME[k!(self, p + 1) as usize] && k!(self, p + 2) == Gt && *cl.add(p + 3) == c::LP {
                                        // `a<T>(`
                                        role.add(p).cast::<u32>().write_unaligned(u32::from_le_bytes([TARGS, TREF, CLOSE, CALL]));
                                        *link.add(p) = p as u32 + 2;
                                        *link.add(p + 2) = p as u32;
                                        p += 3;
                                        continue 'after;
                                    }
                                    let q = self.within(top, base, |s| s.try_targs(p, ctx));
                                    if q != 0 {
                                        p = q;
                                        continue 'after;
                                    }
                                }
                            }
                            let level = base + ((x as u64) << 32);
                            if unlikely(x <= c::ANDAND) {
                                // `??` does not mix with `&&` and `||`.
                                let mut t = *top;
                                while t >= level {
                                    if x == c::QQ && t >= base + L_INFIX + (1 << 32) && t < base + L_AND + (1 << 32) {
                                        return self.fail(p);
                                    }
                                    *link.add(t as u32 as usize) = p as u32;
                                    top = top.sub(1);
                                    t = *top;
                                }
                                if x != c::QQ && t >= base + L_INFIX && t < base + L_INFIX + (1 << 32) {
                                    return self.fail(p);
                                }
                            } else {
                                pop!(level);
                            }
                            *role.add(p) = BIN;
                            push!(level);
                            p += 1;
                            continue 'operand;
                        }
                        if x == c::LB {
                            *role.add(p) = INDEX;
                            let y = *cl.add(p + 1);
                            if *cl.add(p + 2) == c::RB && is_leaf(y) {
                                role.add(p + 1).cast::<u16>().write_unaligned(y as u16 | (CLOSE as u16) << 8);
                                *link.add(p) = p as u32 + 2;
                                *link.add(p + 2) = p as u32;
                                p += 3;
                            } else {
                                p = self.index_at(p, top, base + FRAME, fresh(ctx));
                            }
                            continue 'after;
                        }
                        if x == c::EQ || x == c::ASOP {
                            if *top >= base + L_INFIX {
                                return self.fail(p);
                            }
                            let last = *role.add(p - 1);
                            // `a =`, `a.b =`, `a[b] =`, anything else
                            if !(last == REF
                                || last == NAME && *role.add(p - 3) != META
                                || last == CLOSE && *role.add(*link.add(p - 1) as usize) == INDEX)
                            {
                                self.within(top, base, |s| {
                                    s.assign_target(p, ctx);
                                    0
                                });
                                if self.err != NO {
                                    return self.n;
                                }
                            }
                            *role.add(p) = ASSIGN;
                            // Its value is not finished, see `default`.
                            *link.add(p) = 0;
                            push!(base + L_ASSIGN);
                            p += 1;
                            continue 'operand;
                        }
                        if x == c::QUES {
                            pop!(base + L_INFIX);
                            let y = *cl.add(p + 1);
                            // `(a?: T)`, `(a?, b)`: the caller turns the group into parameters.
                            if unlikely(self.ts && matches!(y, c::COLON | c::COMMA | c::RP)) {
                                leave!();
                            }
                            *role.add(p) = COND_Q;
                            let q = if is_leaf(y) && *cl.add(p + 2) == c::COLON {
                                *role.add(p + 1) = y;
                                p + 2
                            } else {
                                self.one_at(p + 1, top, base + FRAME, fresh(ctx) | TERN)
                            };
                            if *cl.add(q) != c::COLON {
                                return self.fail(q);
                            }
                            *link.add(p) = q as u32;
                            *role.add(q) = COND_C;
                            p = q;
                            push!(base + L_ASSIGN);
                            p += 1;
                            continue 'operand;
                        }
                        if x == c::ARROW {
                            // `a => b`: the parameter was read as a reference.
                            if *role.add(p - 1) != REF || *top >= base + L_INFIX {
                                leave!();
                            }
                            *role.add(p - 1) = BIND;
                            arrow!();
                            continue 'after;
                        }
                        // Rare operators
                        if x == c::AS {
                            if self.nl(p) {
                                leave!();
                            }
                            // The operators in front that bind at least as tightly are complete.
                            let mut last = 0;
                            let mut t = *top;
                            while t >= base + L_REL {
                                let i = t as u32 as usize;
                                if *role.add(i) == BIN {
                                    last = BP[k!(self, i) as usize];
                                }
                                *link.add(i) = p as u32;
                                top = top.sub(1);
                                t = *top;
                            }
                            p = self.within(top, base, |s| s.casts(p, last, ctx));
                            tail!();
                            continue 'after;
                        }
                        if x == c::QDOT {
                            *role.add(p) = QDOT;
                            self.chain = p as u32 + 1;
                            push!(base + L_CHAIN);
                            p += 1;
                            match *cl.add(p) {
                                c::NAME => {
                                    *role.add(p) = NAME;
                                    p += 1;
                                }
                                c::LP | c::LB => {}
                                c::REL if self.ts && k!(self, p) == Lt => {
                                    // Here they can only be the types of a call.
                                    p = self.within(top, base, |s| s.targs_of::<true>(p, ctx));
                                    if *cl.add(p) != c::LP {
                                        return self.fail(p);
                                    }
                                }
                                _ => return self.fail(p),
                            }
                            continue 'after;
                        }
                        if x == c::BANG {
                            if self.nl(p) {
                                leave!();
                            }
                            *role.add(p) = NONNULL;
                            p += 1;
                            continue 'after;
                        }
                        if x == c::TH || x == c::LIT && matches!(k!(self, p), TemplateNoSub | TemplateNoSubCooked) {
                            // `a?.b` cannot be a tag.
                            if *top >= base + L_CHAIN {
                                return self.fail(p);
                            }
                            if x == c::LIT {
                                *role.add(p) = TAGGED;
                                p += 1;
                            } else {
                                p = self.within(top, base, |s| s.template(p, TAG_HEAD, ctx));
                            }
                            continue 'after;
                        }
                        if x == c::INCDEC {
                            if self.nl(p) {
                                leave!();
                            }
                            // `a++` or `a.b++`, or a longer look.
                            let last = *role.add(p - 1);
                            if last != REF
                                && !(last == NAME && *role.add(p - 2) == DOT && matches!(*role.add(p - 3), REF | THIS))
                                && self.target_start(p) == NONE
                            {
                                return self.fail(p);
                            }
                            *role.add(p) = POSTFIX;
                            p += 1;
                            tail!();
                            continue 'after;
                        }
                        if x == c::POW {
                            while *top >= base + L_CHAIN {
                                top = top.sub(1);
                            }
                            // Right associative, and nothing prefixed on its left.
                            if *top >= base + L_UNARY {
                                return self.fail(p);
                            }
                            *role.add(p) = BIN;
                            push!(base + L_POW);
                            p += 1;
                            continue 'operand;
                        }
                        // Anything else starts the next statement or is an error.
                        leave!();
                    }
                }
            }
        }
    }

    /// `( ... )` of a call or `new`, from the opener, whose role is set.
    #[inline(never)]
    fn args_at(&mut self, open: usize, top: *mut u64, base: u64, ctx: u32) -> usize {
        if let Some(q) = self.flat_list(open, c::RP) {
            return q;
        }
        self.frame::<{ f::ARGS }>(open, open + 1, top, base, ctx)
    }
    #[inline(never)]
    fn array_at(&mut self, open: usize, top: *mut u64, base: u64, ctx: u32) -> usize {
        if let Some(q) = self.flat_list(open, c::RB) {
            return q;
        }
        self.frame::<{ f::ARRAY }>(open, open + 1, top, base, ctx)
    }
    #[inline(never)]
    fn index_at(&mut self, open: usize, top: *mut u64, base: u64, ctx: u32) -> usize {
        self.frame::<{ f::INDEX }>(open, open + 1, top, base, ctx)
    }
    /// Links its brackets, or returns the position of what does not fit and `OPEN`.
    #[inline(never)]
    fn group_at(&mut self, open: usize, top: *mut u64, base: u64, ctx: u32) -> usize {
        self.frame::<{ f::GROUP }>(open, open + 1, top, base, ctx)
    }
    #[inline(never)]
    fn object_at(&mut self, open: usize, top: *mut u64, base: u64, ctx: u32) -> usize {
        self.frame::<{ f::OBJECT }>(open, open + 1, top, base, ctx)
    }
    #[inline(never)]
    fn one_at(&mut self, p: usize, top: *mut u64, base: u64, ctx: u32) -> usize {
        self.frame::<{ f::ONE }>(0, p, top, base, ctx)
    }
    #[inline(never)]
    fn seq_at(&mut self, p: usize, top: *mut u64, base: u64, ctx: u32) -> usize {
        self.frame::<{ f::SEQ }>(0, p, top, base, ctx)
    }

    /// An expression (`min` 0) or an assignment expression (`BP_COMMA`), for code that keeps no operators waiting itself.
    #[inline(always)]
    fn expr(&mut self, p: usize, min: u8, ctx: u32) -> usize {
        if min == 0 { self.seq_at(p, self.top, self.base, ctx) } else { self.one_at(p, self.top, self.base, ctx) }
    }
    #[inline(always)]
    fn args(&mut self, open: usize, ctx: u32) -> usize {
        self.args_at(open, self.top, self.base, fresh(ctx))
    }
    #[inline(always)]
    fn array(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, ARRAY);
        self.array_at(open, self.top, self.base, fresh(ctx))
    }
    #[inline(always)]
    fn object(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, OBJECT);
        self.object_at(open, self.top, self.base, fresh(ctx))
    }

    /// Brackets around single operands with commas between them: roles and links of everything; returns the position behind the closer.
    #[inline(always)]
    fn flat_list(&mut self, open: usize, closer: u8) -> Option<usize> {
        const LO: [u8; 16] = {
            let mut t = [c::ID; 16];
            let mut i = 1;
            while i < 16 {
                t[i] = c::COMMA;
                i += 2;
            }
            t
        };
        const SPAN: [u8; 16] = {
            let mut t = [c::THIS - c::ID; 16];
            let mut i = 1;
            while i < 16 {
                t[i] = 0;
                i += 2;
            }
            t
        };
        const USUAL: [u8; 16] = {
            let mut t = [0; 16];
            t[c::ID as usize] = REF;
            t[c::LIT as usize] = LIT;
            t[c::THIS as usize] = THIS;
            t[c::COMMA as usize] = SEP;
            t[c::RP as usize] = CLOSE;
            t[c::RB as usize] = CLOSE;
            t
        };
        // SAFETY: there is room for 32 more tokens in every lane. Whatever is written behind the closer is written again when it is read.
        unsafe {
            let at = open + 1;
            let x = _mm_loadu_si128(self.c.add(at).cast());
            let d = _mm_sub_epi8(x, _mm_loadu_si128(LO.as_ptr().cast()));
            let fits = _mm_movemask_epi8(_mm_cmpeq_epi8(_mm_min_epu8(d, _mm_loadu_si128(SPAN.as_ptr().cast())), d)) as u32;
            let ends = _mm_movemask_epi8(_mm_cmpeq_epi8(x, _mm_set1_epi8(closer as i8))) as u32;
            // The first token that breaks the pattern, if it is a closer not behind a comma.
            let first = !fits & fits.wrapping_add(1);
            if first & ends & 0xAAAB == 0 {
                return None;
            }
            let q = at + first.trailing_zeros() as usize;
            _mm_storeu_si128(self.role.add(at).cast(), _mm_shuffle_epi8(_mm_loadu_si128(USUAL.as_ptr().cast()), x));
            let step = _mm256_add_epi32(_mm256_set1_epi32(at as i32 + 2), _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7));
            _mm256_storeu_si256(self.link.add(at).cast(), step);
            _mm256_storeu_si256(self.link.add(at + 8).cast(), _mm256_add_epi32(step, _mm256_set1_epi32(8)));
            link!(self, open, q);
            link!(self, q, open);
            Some(q + 1)
        }
    }

    /// Runs `g` with the waiting operators of the calling frame put away.
    #[inline(always)]
    fn within(&mut self, top: *mut u64, base: u64, g: impl FnOnce(&mut Self) -> usize) -> usize {
        let (old_top, old_base) = (self.top, self.base);
        self.top = top;
        self.base = base + FRAME;
        let q = g(self);
        self.top = old_top;
        self.base = old_base;
        q
    }

    /// `a < b` is a comparison if nothing that a type could go on with follows `b`.
    #[inline(always)]
    fn may_be_targs(&self, p: usize) -> bool {
        !(is_leaf(c!(self, p + 1))
            && (matches!(c!(self, p + 2), c::RP | c::SEMI | c::ANDAND | c::OROR | c::QUES | c::ADD | c::MUL | c::RC | c::COLON)
                && !matches!(k!(self, p + 1), KwKeyof | KwReadonly | KwUnique | KwInfer | KwAbstract)))
    }

    /// Every operand that is not a single token. `x` is its class.
    #[inline(never)]
    fn prim(&mut self, p: usize, x: u8, top: *mut u64, base: u64, ctx: u32) -> usize {
        match x {
            c::LP => self.paren_at(p, top, base, ctx),
            c::LC => {
                set!(self, p, OBJECT);
                self.object_at(p, top, base + FRAME, fresh(ctx))
            }
            c::LB => {
                set!(self, p, ARRAY);
                self.array_at(p, top, base + FRAME, fresh(ctx))
            }
            c::NEW => {
                if c!(self, p + 1) == c::ID && c!(self, p + 2) == c::LP {
                    set!(self, p, NEW);
                    set!(self, p + 1, REF);
                    set!(self, p + 2, NEWARGS);
                    let q = self.args_at(p + 2, top, base + FRAME, fresh(ctx));
                    link!(self, p, q);
                    return q;
                }
                let q = self.within(top, base, |s| s.new_expr(p, ctx));
                // Nothing can be attached to `new a`.
                if get!(self, p) == META || self.err != NO || get!(self, q - 1) == CLOSE && get!(self, self.linked(q - 1)) == NEWARGS { q } else { q | TAIL }
            }
            c::FN => self.within(top, base, |s| s.function(p, p, FN_EXPR, 0, ctx)),
            c::TH => self.within(top, base, |s| s.template(p, TPL_HEAD, ctx)),
            _ => {
                // SAFETY: an entry of the stack.
                let free = unsafe { *top } < base + L_INFIX;
                self.within(top, base, |s| s.primary(p, free, ctx))
            }
        }
    }

    /// `( ... )` where an operand is expected: a group, an arrow function (`WHOLE`), or the parameters of one (`ARROWED`).
    #[inline(never)]
    fn paren_at(&mut self, p: usize, top: *mut u64, base: u64, ctx: u32) -> usize {
        let x = c!(self, p + 1);
        if x == c::RP || x == c::SPREAD {
            return self.arrow_head(p, top, base, ctx);
        }
        if x == c::ID {
            // `(a, b, c) =>` without parsing twice, `(a: T`, `(a?: T`.
            let mut q = p + 2;
            while c!(self, q) == c::COMMA && c!(self, q + 1) == c::ID {
                q += 2;
            }
            if c!(self, q) == c::RP && c!(self, q + 1) == c::ARROW || self.ts && self.param_mark(q) {
                return self.arrow_head(p, top, base, ctx);
            }
        }
        set!(self, p, GROUP);
        let (covers, known) = (self.covers, self.known);
        let q = self.group_at(p, top, base + FRAME, fresh(ctx));
        if unlikely(q & OPEN != 0) {
            // A trailing comma, a rest element or a type is only legal before `=>`.
            let q = q & !OPEN;
            if self.err == NO && (c!(self, q) == c::COMMA || c!(self, q) == c::SPREAD || self.ts && self.param_mark(q)) {
                self.known = q;
                return self.arrow_head(p, top, base, ctx);
            }
            return self.fail(q);
        }
        if c!(self, q) == c::ARROW {
            self.known = q;
            return self.arrow_head(p, top, base, ctx);
        }
        if self.ts && c!(self, q) == c::COLON && self.err == NO && self.may_be_params(p) && !self.in_vain(p, ctx) {
            self.known = q;
            let e = self.within(top, base, |s| s.try_returns(p, ctx, 0, p));
            if e != 0 {
                // SAFETY: an entry of the stack.
                return if unsafe { *top } >= base + L_INFIX { self.fail(p) } else { e };
            }
            // Read once more as what it was.
            self.give_up(p, (covers, known));
            self.failed(p, q, ctx);
            set!(self, p, GROUP);
            let q = self.group_at(p, top, base + FRAME, fresh(ctx));
            return if q & OPEN != 0 { self.fail(q & !OPEN) } else { q };
        }
        q
    }
    /// The same for code that keeps no operators waiting itself and has no use for an arrow function.
    fn paren(&mut self, p: usize, ctx: u32) -> usize {
        let q = self.paren_at(p, self.top, self.base, ctx);
        if q >= ARROWED { self.fail(p) } else { q }
    }
    /// The parameters of an arrow function and what it returns; the position of `=>`.
    #[inline(never)]
    fn arrow_head(&mut self, p: usize, top: *mut u64, base: u64, ctx: u32) -> usize {
        // Nothing binds tighter than an arrow function.
        // SAFETY: an entry of the stack.
        if self.err != NO || unsafe { *top } >= base + L_INFIX {
            return self.fail(p);
        }
        set!(self, p, ARROW_PARAMS);
        let inner = (ctx & (YIELD_CTX | AWAIT_CTX)) | IN | ANY;
        let q = self.within(top, base, |s| {
            let q = s.binding_list(p, RParen, inner);
            if s.ts && k!(s, q) == Colon { s.returns(q, ctx) } else { q }
        });
        if k!(self, q) != Arrow { self.fail(q) } else { q | ARROWED }
    }

    /// Every operand that is not a single token, a bracket, a function or a template. `free` tells that no operator is waiting for it.
    #[inline(never)]
    fn primary(&mut self, p: usize, free: bool, ctx: u32) -> usize {
        let k0 = k!(self, p);
        match k0 {
            PlusPlus | MinusMinus => {
                set!(self, p, PREFIX);
                let q = self.operand(p + 1, ctx);
                self.check_target(p + 1, q);
                link!(self, p, q);
                q | TAIL
            }
            KwYield if ctx & YIELD_CTX != 0 => {
                if !free {
                    return self.fail(p);
                }
                self.yield_expr(p, ctx) | WHOLE
            }
            KwAsync => {
                let e = self.async_expr(p, ctx);
                if e & WHOLE != 0 && !free { self.fail(p) } else { e }
            }
            JsxLt => {
                let q = self.jsx(p, ctx);
                // For TypeScript an element is more than an operand.
                if self.ts { q | TAIL } else { q }
            }
            Lt if self.ts => {
                if free {
                    let e = self.generic_arrow(p, p, ctx, 0);
                    if e != 0 {
                        return e;
                    }
                }
                let e = self.operand(p, ctx);
                if self.err != NO || !matches!(c!(self, e), c::EQ | c::ASOP) {
                    return e | TAIL;
                }
                // `<a>b = c`
                if !free {
                    return self.fail(e);
                }
                if k!(self, e) == Eq {
                    self.to_target(p, e, ctx);
                } else {
                    self.check_target(p, e);
                }
                e
            }
            PrivateIdent | PrivateIdentEscaped => self.operand(p, ctx) | TAIL,
            At => {
                let mut q = self.decorator(p, ctx);
                while k!(self, q) == At {
                    q = self.decorator(q, ctx);
                }
                if k!(self, q) == KwClass { self.class(q, CLASS_EXPR, ctx) } else { self.fail(q) }
            }
            KwSuper => {
                set!(self, p, SUPER);
                if k!(self, p + 1) != LParen && !self.is_super_property(p) {
                    return self.fail(p + 1);
                }
                p + 1
            }
            KwClass => self.class(p, CLASS_EXPR, ctx),
            KwImport => {
                if k!(self, p + 1) == LParen {
                    set!(self, p, IMPORT_CALL);
                    self.import_args(p + 1, ctx)
                } else if k!(self, p + 3) == LParen && k!(self, p + 1) == Dot && (self.is_word(p + 2, b"defer") || self.is_word(p + 2, b"source")) {
                    set!(self, p, IMPORT_CALL);
                    set!(self, p + 1, DOT);
                    set!(self, p + 2, NAME);
                    self.import_args(p + 3, ctx)
                } else {
                    self.meta(p, b"meta")
                }
            }
            _ if is_name(k0, ctx) => {
                set!(self, p, REF);
                p + 1
            }
            _ => self.fail(p),
        }
    }

    /// `as a as b` at `p`, `last` being the binding power of the operator that made the operand in front of it, if one did.
    #[inline(never)]
    fn casts(&mut self, mut p: usize, last: u8, ctx: u32) -> usize {
        loop {
            set!(self, p, TAS);
            let q = self.ty(p + 1, ctx);
            link!(self, p, q);
            let k = k!(self, q);
            if k == Question && !self.nl(q) && !starts_type(unsafe { std::slice::from_raw_parts(self.k, self.n + 8) }, q + 1) {
                return self.fail(q); // `b?` is a type
            }
            // Without the types everything has to bind as it does with them: `a + b as c * d` is an error.
            let next = BP[k as usize];
            if last != 0 && (next > last || next == BP_POWER && last == BP_POWER) {
                return self.fail(q);
            }
            p = q;
            if !matches!(k, KwAs | KwSatisfies) || self.nl(q) {
                return q;
            }
        }
    }

    /// The left side of the `=` or `op=` at `p`, which is more than a name. No operator is in front of it.
    #[inline(never)]
    fn assign_target(&mut self, p: usize, ctx: u32) {
        if self.err != NO {
            return;
        }
        if get!(self, p - 1) == CLOSE && k!(self, p) == Eq {
            let open = self.linked(p - 1);
            if matches!(get!(self, open), ARRAY | OBJECT) {
                self.known = p;
                self.target_pattern(open, ctx);
                return;
            }
        }
        if self.target_start(p) == NONE {
            self.fail(p);
        }
    }

    fn template(&mut self, head: usize, role: u8, ctx: u32) -> usize {
        set!(self, head, role);
        let mut part = head;
        let mut p = head;
        loop {
            let x = c!(self, p + 1);
            if is_leaf(x) && matches!(c!(self, p + 2), c::TM | c::TT) {
                set!(self, p + 1, x);
                p += 2;
            } else {
                p = self.expr(p + 1, 0, fresh(ctx));
            }
            if part != head {
                link!(self, part, p);
            }
            match c!(self, p) {
                c::TM => {
                    set!(self, p, TPL_MID);
                    part = p;
                }
                c::TT => {
                    set!(self, p, TPL_TAIL);
                    link!(self, p, head);
                    link!(self, head, p);
                    return p + 1;
                }
                _ => return self.fail(p),
            }
        }
    }
