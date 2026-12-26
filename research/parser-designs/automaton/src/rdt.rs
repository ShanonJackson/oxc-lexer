//! `rd` with TypeScript and JSX: made from rd.rs by scripts/mk_rdt.py, types and JSX in rdt_types.rs.
//! Speculation only where the grammar has it: `<` behind an operand, `):` that may start a return type,
//! and the cover grammar of arrow functions.
use crate::kinds::*;
use crate::roles::*;
use crate::tape::{Out, Tape};
use oxc_span::Span;

pub const IN: u32 = 1;
pub const YIELD_CTX: u32 = 2;
pub const AWAIT_CTX: u32 = 4;
/// Inside a function, where `return` may stand.
const RETURN_CTX: u32 = 8;
/// The top level of a module, the only place for `import` and `export`.
const OUTER: u32 = 16;
/// The body of `if`, a loop, `with` or a label: a statement, not a declaration.
const ALONE: u32 = 32;
/// Added to `ALONE` where a plain function may stand all the same: behind `if (..)`, `else` and a label.
const FN_OK: u32 = 64;
/// Set in every context, see `RESERVED`.
const ANY: u32 = 128;
/// In the middle of a conditional, where `(a): b => c` is an arrow function only if a `:` follows.
const TERN: u32 = 256;
/// Behind `declare`, where a pattern needs no value.
const AMBIENT: u32 = 512;
/// No context: with it `vain` keeps attempts to read a generic arrow function apart from those to read type arguments, since behind `async`
/// both begin at the same `<`.
const GENERIC: u32 = 1 << 16;
/// The same for the constraint in `infer a extends b`, at `extends`, where the type may be that of a condition.
const INFERRED: u32 = 1 << 17;
/// Not a failure but what came of a look: `({a}) => b` in a type is one of a function, or it is not.
const PATTERN: u32 = 1 << 18;
const NO_PATTERN: u32 = 1 << 19;

#[inline(always)]
const fn fresh(ctx: u32) -> u32 {
    (ctx & !TERN) | IN
}

/// Modifiers of a type parameter.
const T_CONST: u8 = 1;
const T_IN: u8 = 2;
const T_OUT: u8 = 4;
const BP_COMMA: u8 = 1;
const BP_ASSIGN: u8 = 2;
const BP_COND: u8 = 3;
const BP_COALESCE: u8 = 4;
const BP_RELATION: u8 = 11;
const BP_POWER: u8 = 15;
const BP_AS: u8 = BP_RELATION;

/// Binding power of an infix operator, 0 for every other kind.
static BP: [u8; 256] = {
    let mut t = [0u8; 256];
    t[Comma as usize] = BP_COMMA;
    let assign = [
        Eq, PlusEq, MinusEq, StarEq, StarStarEq, SlashEq, PercentEq, AmpEq, AmpAmpEq, PipeEq, PipePipeEq,
        CaretEq, LShiftEq, RShiftEq, URShiftEq, NullishEq,
    ];
    let mut i = 0;
    while i < assign.len() {
        t[assign[i] as usize] = BP_ASSIGN;
        i += 1;
    }
    t[Question as usize] = BP_COND;
    t[Nullish as usize] = BP_COALESCE;
    t[PipePipe as usize] = 5; // cannot be mixed with `??`, see `coalesce`
    t[AmpAmp as usize] = 6;
    t[Pipe as usize] = 7;
    t[Caret as usize] = 8;
    t[Amp as usize] = 9;
    t[EqEq as usize] = 10;
    t[EqEqEq as usize] = 10;
    t[BangEq as usize] = 10;
    t[BangEqEq as usize] = 10;
    t[Lt as usize] = BP_RELATION;
    t[Le as usize] = BP_RELATION;
    t[Gt as usize] = BP_RELATION;
    t[Ge as usize] = BP_RELATION;
    t[KwIn as usize] = BP_RELATION;
    t[KwInstanceof as usize] = BP_RELATION;
    t[KwAs as usize] = BP_AS;
    t[KwSatisfies as usize] = BP_AS;
    t[LShift as usize] = 12;
    t[RShift as usize] = 12;
    t[URShift as usize] = 12;
    t[Plus as usize] = 13;
    t[Minus as usize] = 13;
    t[Star as usize] = 14;
    t[Slash as usize] = 14;
    t[Percent as usize] = 14;
    t[StarStar as usize] = BP_POWER;
    t
};

/// Kinds that can stand as an identifier reference or binding in some context.
const fn is_ident_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || matches!(k, KwLet | KwStatic | KwAsync | KwAwait | KwOf | KwFrom | KwAs | KwYield | KwUsing) || (k >= KwAbstract && k <= KwUnknown)
}

/// Kinds with a name: identifiers and every keyword.
const fn is_name_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || (k >= KwBreak && k != Invalid)
}

static IDENTISH: [bool; 256] = {
    let mut t = [false; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = is_ident_kind(i as u8);
        i += 1;
    }
    t
};

/// The contexts in which a kind cannot be a name: `yield` in generators, `await` in async code and at the top
/// of modules, anything that is no identifier in all of them.
static RESERVED: [u8; 256] = {
    let mut t = [ANY as u8; 256];
    let mut i = 0;
    while i < 256 {
        if is_ident_kind(i as u8) {
            t[i] = match i as u8 {
                KwYield => YIELD_CTX as u8,
                KwAwait => AWAIT_CTX as u8,
                _ => 0,
            };
        }
        i += 1;
    }
    t
};

/// Whether kind `k` can be a name in `ctx`.
#[inline]
fn is_name(k: u8, ctx: u32) -> bool {
    RESERVED[k as usize] as u32 & ctx == 0
}

static NAMEISH: [bool; 256] = {
    let mut t = [false; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = is_name_kind(i as u8);
        i += 1;
    }
    t
};

pub struct Rd<'a> {
    k: *const u8,
    role: *mut u8,
    link: *mut u32,
    spans: *const Span,
    src: *const u8,
    n: usize,
    pub err: u32,
    /// The number of `{ a = 1 }` that no pattern has claimed yet, which they need to be legal, and the place
    /// of the last one read.
    covers: u32,
    cover: u32,
    /// Every token in front of this one has been read. A literal or a group that turns out to be a pattern or
    /// a parameter list takes its default values and computed keys from there: reading them again would
    /// double the work with every level of `(a = (b = (c = 1) => 1) => 1) => 1`.
    known: usize,
    /// One past the last `?.` seen. No target may have one in its chain.
    chain: u32,
    /// A template behind a chain without `?.`: the next one in the same chain does not look further back.
    tagged: u32,
    /// The declaration behind `export default`, which needs no name.
    nameless: usize,
    module: bool,
    ts: bool,
    jsx: bool,
    /// With `MARKS`, a byte per token: whether a statement or member without a `;` ends in front of it.
    marks: *mut u8,
    /// One past the last mark.
    marked: usize,
    /// Tokens where an attempt has failed, with its context, in order.
    vain: Vec<(u32, u32)>,
    /// The furthest token that any attempt has read that failed.
    reached: usize,
    /// With `MARKS`, the address the stack must not grow beyond.
    floor: usize,
    _m: std::marker::PhantomData<&'a ()>,
}

const NO: u32 = u32::MAX;
/// No token.
const NONE: usize = usize::MAX;

pub fn parse(t: &Tape, out: &mut Out) -> Result<(), usize> {
    assert!(!MARKS);
    // SAFETY: the marks are not used.
    unsafe { parse_marking(t, out, std::ptr::null_mut()) }
}

/// `parse` that also fills `marks`, if this is the variant that does.
///
/// # Safety
/// With `MARKS`, `marks` has to have room for a byte per token.
pub unsafe fn parse_marking(t: &Tape, out: &mut Out, marks: *mut u8) -> Result<(), usize> {
    assert!(out.role.len() >= t.n + 8 && out.link.len() >= t.n + 8 && t.kinds.len() >= t.n + 8);
    let mut p = Rd {
        k: t.kinds.as_ptr(),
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
        tagged: 0,
        nameless: 0,
        module: t.module,
        ts: t.ts,
        jsx: t.jsx,
        marks,
        marked: 0,
        vain: Vec::new(),
        reached: 0,
        floor: address().saturating_sub(STACK),
        _m: std::marker::PhantomData,
    };
    // The tape does not tell a script from a CommonJS module, whose top level is a function body: `return`
    // passes there.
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

/// Re-reads one region over lanes that are otherwise finished: an assignment pattern or a
/// module declaration starting at token `i`.
pub fn patch(t: &Tape, out: &mut Out, i: usize) -> Result<(), usize> {
    assert!(i < t.n && out.role.len() >= t.n + 8 && out.link.len() >= t.n + 8 && t.kinds.len() >= t.n + 8);
    let mut p = Rd {
        k: t.kinds.as_ptr(),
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
        tagged: 0,
        nameless: 0,
        module: t.module,
        ts: t.ts,
        jsx: t.jsx,
        marks: std::ptr::null_mut(),
        marked: 0,
        vain: Vec::new(),
        reached: 0,
        floor: address().saturating_sub(STACK),
        _m: std::marker::PhantomData,
    };
    let ctx = IN | ANY | if t.module { AWAIT_CTX } else { 0 };
    match t.kinds[i] {
        KwImport => p.import(i, ctx),
        KwExport => p.export(i, ctx),
        _ => p.target_pattern(i, ctx),
    };
    if p.covers != 0 {
        let c = p.cover as usize;
        p.fail(c);
    }
    if p.err != NO { Err(p.err as usize) } else { Ok(()) }
}

macro_rules! k { ($s:expr, $i:expr) => { unsafe { *$s.k.add($i) } }; }
macro_rules! set { ($s:expr, $i:expr, $r:expr) => { unsafe { *$s.role.add($i) = $r } }; }
macro_rules! get { ($s:expr, $i:expr) => { unsafe { *$s.role.add($i) } }; }
macro_rules! link { ($s:expr, $i:expr, $e:expr) => { unsafe { *$s.link.add($i) = $e as u32 } }; }
/// A link that follows from others and that the lean tape leaves out.
macro_rules! xlink { ($s:expr, $i:expr, $e:expr) => { if !LEAN { link!($s, $i, $e) } }; }
/// This file can be compiled several times: as `rdt`; as `rdtl`, writing the lean tape; and as `rdtm`, which also marks
/// where a statement ends without a `;`.
const LETTER: u8 = {
    let m = module_path!().as_bytes();
    m[m.len() - 1]
};
const LEAN: bool = LETTER == b'l';
const MARKS: bool = LETTER == b'm';
/// What the variant that others fall back to may use of the stack. It refuses what needs more, thousands of levels of
/// nesting, instead of ending the process.
const STACK: usize = 1 << 20;

/// An address in the current stack frame.
#[inline(always)]
fn address() -> usize {
    let here = std::mem::MaybeUninit::<u8>::uninit();
    here.as_ptr().addr()
}

impl Rd<'_> {
    /// Whether the stack is used up.
    #[inline(always)]
    fn full(&self) -> bool {
        MARKS && address() < self.floor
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
    #[inline]
    fn nl(&self, i: usize) -> bool {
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

    /// The link written for token `i`.
    #[inline]
    fn linked(&self, i: usize) -> usize {
        unsafe { *self.link.add(i) as usize }
    }

    /// Whether token `i` is the plain identifier `t`.
    fn is_word(&self, i: usize, t: &[u8]) -> bool {
        unsafe {
            let s = &*self.spans.add(i);
            k!(self, i) == Ident && std::slice::from_raw_parts(self.src.add(s.start as usize), (s.end - s.start) as usize) == t
        }
    }

    #[inline]
    fn is_text(&self, i: usize, t: &[u8; 3]) -> bool {
        unsafe {
            let s = &*self.spans.add(i);
            let p = self.src.add(s.start as usize);
            s.end - s.start == 3 && *p == t[0] && *p.add(1) == t[1] && *p.add(2) == t[2]
        }
    }

    #[inline]
    fn semicolon(&mut self, p: usize) -> usize {
        let k = k!(self, p);
        if k == Semi {
            set!(self, p, SEMI);
            return p + 1;
        }
        if k == RBrace || k == Eof || self.nl(p) {
            if k != RBrace && k != Eof {
                self.mark(p);
            }
            return p;
        }
        self.fail(p)
    }
    #[inline(always)]
    fn mark(&mut self, p: usize) {
        if MARKS {
            // SAFETY: a token, see `parse_marking`.
            unsafe { *self.marks.add(p) = 1 };
            self.marked = self.marked.max(p + 1);
        }
    }
    /// Whether the same attempt at `p` has failed before.
    #[inline]
    fn in_vain(&self, p: usize, ctx: u32) -> bool {
        !self.vain.is_empty() && self.vain.binary_search(&(p as u32, ctx)).is_ok()
    }
    /// The attempt at `p` got as far as `end` and has failed. Whoever tries to read something around it in another way will come
    /// here again: without this list the work would double with every level of `a ? (b, a ? (b, a ? (b, c) : d) : d) : d`.
    #[cold]
    fn failed(&mut self, p: usize, end: usize, ctx: u32) {
        // What attempts inside of this one have read counts as well, although they were given up: `(a): b => <a>(b = (a): b => <a>(b = c`.
        self.reached = self.reached.max(end);
        // Tests keep short attempts too, so that small programs show what gets mixed up.
        if self.reached > p + if cfg!(feature = "tiny") { 0 } else { 16 }
            && let Err(at) = self.vain.binary_search(&(p as u32, ctx))
        {
            self.vain.insert(at, (p as u32, ctx));
        }
    }
    /// An attempt that began at `p` has failed: its marks mean nothing, and what it read does not count as read.
    #[cold]
    fn give_up(&mut self, p: usize, (covers, known): (u32, usize)) {
        self.err = NO;
        (self.covers, self.known) = (covers, known);
        if MARKS {
            // The one at `p` is that of what stands in front of it.
            for i in p + 1..self.marked {
                // SAFETY: as above.
                unsafe { *self.marks.add(i) = 0 };
            }
            self.marked = self.marked.min(p + 1);
        }
    }

    #[inline]
    fn close(&mut self, open: usize, p: usize, kind: u8) -> usize {
        if k!(self, p) != kind {
            return self.fail(p);
        }
        link!(self, open, p);
        link!(self, p, open);
        set!(self, p, CLOSE);
        p + 1
    }

    fn block(&mut self, open: usize, role: u8, ctx: u32) -> usize {
        set!(self, open, role);
        let ctx = ctx & !(OUTER | ALONE | FN_OK) | if role == NS_BODY { OUTER } else { 0 };
        let mut p = open + 1;
        loop {
            let k = k!(self, p);
            if k == RBrace {
                break;
            }
            if k == Eof {
                return self.fail(p);
            }
            p = self.stmt(p, ctx);
        }
        self.close(open, p, RBrace)
    }

    fn stmt(&mut self, p: usize, ctx: u32) -> usize {
        if self.full() {
            return self.fail(p);
        }
        let k0 = k!(self, p);
        if k0 == Ident {
            if k!(self, p + 1) == Colon {
                return self.labeled(p, ctx);
            }
            return self.expr_stmt(p, ctx);
        }
        match k0 {
            LBrace => self.block(p, BLOCK, ctx),
            Semi => {
                set!(self, p, EMPTY);
                p + 1
            }
            KwConst if self.ts && k!(self, p + 1) == KwEnum => self.enum_decl(p, ctx),
            KwVar | KwConst => {
                if ctx & ALONE != 0 && k0 == KwConst {
                    return self.fail(p);
                }
                let q = self.var_decl(p, ctx);
                let q = self.semicolon(q);
                xlink!(self, p, q);
                q
            }
            KwLet => {
                let n = k!(self, p + 1);
                if ctx & ALONE == 0 {
                    if IDENTISH[n as usize] || n == LBrace || n == LBracket {
                        let q = self.var_decl(p, ctx);
                        let q = self.semicolon(q);
                        xlink!(self, p, q);
                        return q;
                    }
                } else if n == LBracket {
                    return self.fail(p);
                }
                // A name. `if (a) let` needs a line break or `;` behind it like any expression.
                self.ident_stmt(p, ctx)
            }
            KwIf => {
                set!(self, p, IF);
                let q = self.head(p + 1, ctx);
                let mut q = self.stmt(q, ctx | ALONE | FN_OK);
                if k!(self, q) == KwElse {
                    set!(self, q, ELSE);
                    let e = self.stmt(q + 1, ctx | ALONE | FN_OK);
                    xlink!(self, q, e);
                    q = e;
                }
                xlink!(self, p, q);
                q
            }
            KwReturn => {
                if ctx & RETURN_CTX == 0 {
                    return self.fail(p);
                }
                set!(self, p, RETURN);
                let k = k!(self, p + 1);
                let mut q = p + 1;
                if k != Semi && k != RBrace && k != Eof && !self.nl(q) {
                    q = self.expr(q, 0, fresh(ctx));
                }
                let q = self.semicolon(q);
                xlink!(self, p, q);
                q
            }
            KwFor => self.for_stmt(p, ctx),
            KwWhile => {
                set!(self, p, WHILE);
                let q = self.head(p + 1, ctx);
                let q = self.stmt(q, ctx & !FN_OK | ALONE);
                xlink!(self, p, q);
                q
            }
            KwDo => {
                set!(self, p, DO);
                let q = self.stmt(p + 1, ctx & !FN_OK | ALONE);
                if k!(self, q) != KwWhile {
                    return self.fail(q);
                }
                set!(self, q, DO_WHILE);
                let mut e = self.head(q + 1, ctx);
                if k!(self, e) == Semi {
                    set!(self, e, SEMI);
                    e += 1;
                }
                xlink!(self, q, e);
                xlink!(self, p, e);
                e
            }
            KwThrow => {
                set!(self, p, THROW);
                if self.nl(p + 1) {
                    return self.fail(p + 1);
                }
                let q = self.expr(p + 1, 0, fresh(ctx));
                let q = self.semicolon(q);
                xlink!(self, p, q);
                q
            }
            KwBreak | KwContinue => {
                set!(self, p, if k0 == KwBreak { BREAK } else { CONTINUE });
                let mut q = p + 1;
                if is_name(k!(self, q), ctx) && !self.nl(q) {
                    set!(self, q, LABEL);
                    q += 1;
                }
                let q = self.semicolon(q);
                xlink!(self, p, q);
                q
            }
            KwTry => self.try_stmt(p, ctx),
            KwSwitch => self.switch_stmt(p, ctx),
            KwWith => {
                set!(self, p, WITH);
                let q = self.head(p + 1, ctx);
                let q = self.stmt(q, ctx & !FN_OK | ALONE);
                xlink!(self, p, q);
                q
            }
            KwDebugger => {
                set!(self, p, DEBUGGER);
                let q = self.semicolon(p + 1);
                xlink!(self, p, q);
                q
            }
            KwFunction => {
                if ctx & ALONE != 0 && (ctx & FN_OK == 0 || k!(self, p + 1) == Star) {
                    return self.fail(p);
                }
                self.function(p, p, FN_DECL, 0, ctx)
            }
            KwClass => {
                if ctx & ALONE != 0 {
                    return self.fail(p);
                }
                self.class(p, CLASS_DECL, ctx)
            }
            KwAsync => {
                if k!(self, p + 1) == KwFunction && !self.nl(p + 1) {
                    if ctx & ALONE != 0 {
                        return self.fail(p);
                    }
                    set!(self, p, ASYNC);
                    let q = self.function(p + 1, p, FN_DECL, AWAIT_CTX, ctx);
                    return q;
                }
                self.ident_stmt(p, ctx)
            }
            KwImport => {
                let k = k!(self, p + 1);
                if k == LParen || k == Dot {
                    return self.expr_stmt(p, ctx);
                }
                if ctx & (OUTER | ALONE) != OUTER {
                    return self.fail(p);
                }
                self.import(p, ctx)
            }
            KwExport => {
                if ctx & (OUTER | ALONE) != OUTER {
                    return self.fail(p);
                }
                self.export(p, ctx)
            }
            KwUsing | KwAwait if self.is_using(p) => self.using_stmt(p, ctx),
            KwYield | KwAwait | KwOf | KwFrom | KwAs | KwStatic | IdentEscaped | KwUsing => self.ident_stmt(p, ctx),
            KwEnum if self.ts => if ctx & ALONE != 0 { self.fail(p) } else { self.enum_decl(p, ctx) },
            At => {
                let mut q = p;
                while k!(self, q) == At {
                    q = self.decorator(q, ctx);
                }
                // Decorators stand in front of `export` or behind it, and always in front of a class.
                let mut c = q;
                if k!(self, c) == KwExport && !(p > 0 && matches!(get!(self, p - 1), EXPORT | EXPORT_DEFAULT)) {
                    c += 1 + (k!(self, c + 1) == KwDefault) as usize;
                }
                while matches!(k!(self, c), KwAbstract | KwDeclare) && !self.nl(c + 1) {
                    c += 1;
                }
                if k!(self, c) != KwClass {
                    return self.fail(q);
                }
                if self.nameless == p {
                    self.nameless = q;
                }
                self.stmt(q, ctx)
            }
            KwAbstract..=KwUnknown => {
                if k!(self, p + 1) == Colon {
                    return self.labeled(p, ctx);
                }
                match self.ts_stmt(p, ctx) {
                    0 => self.expr_stmt(p, ctx),
                    // `if (a) type b = c`
                    _ if ctx & ALONE != 0 => self.fail(p),
                    q => q,
                }
            }
            _ => self.expr_stmt(p, ctx),
        }
    }

    fn ident_stmt(&mut self, p: usize, ctx: u32) -> usize {
        if k!(self, p + 1) == Colon {
            if !is_name(k!(self, p), ctx) {
                return self.fail(p);
            }
            return self.labeled(p, ctx);
        }
        self.expr_stmt(p, ctx)
    }

    #[inline]
    fn expr_stmt(&mut self, p: usize, ctx: u32) -> usize {
        let q = self.expr(p, 0, fresh(ctx));
        // JavaScript has no kind for `using`.
        if q == p + 1 && IDENTISH[k!(self, q) as usize] && self.is_using(p) {
            return self.using_stmt(p, ctx);
        }
        self.semicolon(q)
    }

    fn labeled(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, LABEL);
        set!(self, p + 1, LABEL_COLON);
        // A label may name a function, but not where the labelled statement itself could not be one.
        let ctx = if ctx & ALONE == 0 { ctx | ALONE | FN_OK } else { ctx };
        let q = self.stmt(p + 2, ctx);
        xlink!(self, p + 1, q);
        q
    }

    /// `( expression )`, returns the position after `)`.
    #[inline]
    fn head(&mut self, p: usize, ctx: u32) -> usize {
        if k!(self, p) != LParen {
            return self.fail(p);
        }
        set!(self, p, HEAD);
        let q = self.expr(p + 1, 0, fresh(ctx));
        self.close(p, q, RParen)
    }

    /// `var a = 1, {b} = c`: everything up to the terminator, which the caller handles.
    #[inline]
    fn var_decl(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, VAR);
        let mut q = p + 1;
        let mut sep = 0usize;
        loop {
            let start = q;
            q = self.binding(q, ctx);
            // A pattern needs a value unless it stands in the head of a for-in or for-of loop.
            let bare = q != start + 1 && k!(self, q) != Colon;
            if self.ts {
                if k!(self, q) == Bang && k!(self, q + 1) == Colon && q == start + 1 && !self.nl(q) {
                    set!(self, q, DEFINITE);
                    q += 1;
                }
                if k!(self, q) == Colon {
                    q = self.annot(q, ctx);
                }
            }
            if k!(self, q) == Eq {
                set!(self, q, INIT);
                let e = self.expr(q + 1, BP_COMMA, ctx);
                link!(self, q, e);
                q = e;
            } else if bare && ctx & AMBIENT == 0 && (ctx & IN != 0 || sep != 0 || !matches!(k!(self, q), KwOf | KwIn)) {
                return self.fail(q);
            }
            if sep != 0 {
                xlink!(self, sep, q);
            }
            if k!(self, q) != Comma {
                return q;
            }
            set!(self, q, DSEP);
            sep = q;
            q += 1;
        }
    }

    fn binding(&mut self, p: usize, ctx: u32) -> usize {
        let k = k!(self, p);
        if k == Ident || is_name(k, ctx) {
            set!(self, p, BIND);
            return p + 1;
        }
        if self.full() {
            return self.fail(p);
        }
        match k {
            LBracket => {
                set!(self, p, ARRAY_BIND);
                self.binding_list(p, RBracket, ctx)
            }
            LBrace => self.object_binding(p, ctx),
            _ => self.fail(p),
        }
    }

    /// The `= value` that may follow an element of a pattern.
    #[inline]
    fn default(&mut self, p: usize, ctx: u32) -> usize {
        if k!(self, p) != Eq {
            return p;
        }
        set!(self, p, DEFAULT);
        if p < self.known && self.linked(p) != 0 {
            let e = self.linked(p);
            // A value that reaches further than what is known holds the error that ended the first reading.
            return if e > self.known { self.fail(self.known) } else { e };
        }
        link!(self, p, 0);
        let q = self.expr(p + 1, BP_COMMA, fresh(ctx));
        link!(self, p, q);
        q
    }

    /// Elements of an array pattern or a parameter list, holes allowed in the former.
    fn binding_list(&mut self, open: usize, closer: u8, ctx: u32) -> usize {
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let k = k!(self, p);
            if k == closer {
                break;
            }
            if k == Comma {
                if closer != RBracket {
                    return self.fail(p);
                }
            } else {
                let mut rest = false;
                if k == Ident {
                    set!(self, p, BIND);
                    p += 1;
                } else if closer == RParen && self.ts {
                    (p, rest) = self.param(p, ctx);
                } else if k == Ellipsis {
                    set!(self, p, REST);
                    let q = self.binding(p + 1, ctx);
                    xlink!(self, p, q);
                    p = q;
                    // It is the last one: no default, no comma.
                    if k!(self, p) != closer {
                        return self.fail(p);
                    }
                } else {
                    p = self.binding(p, ctx);
                }
                if closer == RParen && self.ts {
                    let maybe = k!(self, p) == Question && !rest;
                    if maybe {
                        set!(self, p, OPT);
                        p += 1;
                    }
                    if k!(self, p) == Colon {
                        p = self.annot(p, ctx);
                    }
                    if maybe && k!(self, p) == Eq && get!(self, p - 1) == OPT {
                        return self.fail(p);
                    }
                }
                if !rest {
                    p = self.default(p, ctx);
                } else if k!(self, p) != closer {
                    return self.fail(p);
                }
            }
            if sep != 0 {
                xlink!(self, sep, p);
            }
            if k!(self, p) != Comma {
                sep = 0;
                break;
            }
            set!(self, p, SEP);
            sep = p;
            p += 1;
        }
        if sep != 0 {
            xlink!(self, sep, p);
        }
        self.close(open, p, closer)
    }

    fn object_binding(&mut self, open: usize, ctx: u32) -> usize {
        let literal = open < self.known && get!(self, open) == OBJECT;
        set!(self, open, OBJECT_BIND);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let k = k!(self, p);
            if k == RBrace {
                break;
            }
            if k == Ellipsis {
                // A name, and the last one.
                if !is_name(k!(self, p + 1), ctx) || k!(self, p + 2) != RBrace {
                    return self.fail(p + 1);
                }
                set!(self, p, REST);
                set!(self, p + 1, BIND);
                xlink!(self, p, p + 2);
                p += 2;
            } else {
                let colon;
                if k == LBracket {
                    colon = self.computed_key(p, ctx);
                } else {
                    if k!(self, p + 1) != Colon {
                        if !is_name(k, ctx) {
                            return self.fail(p);
                        }
                        set!(self, p, SHORT_BIND);
                        p += 1;
                        colon = 0;
                        self.covers -= (literal && k!(self, p) == Eq) as u32;
                    } else {
                        if !self.is_key(k) {
                            return self.fail(p);
                        }
                        set!(self, p, KEY);
                        colon = p + 1;
                    }
                }
                if colon != 0 {
                    if k!(self, colon) != Colon {
                        return self.fail(colon);
                    }
                    set!(self, colon, PROP_COLON);
                    p = self.binding(colon + 1, ctx);
                }
                p = self.default(p, ctx);
                if colon != 0 {
                    xlink!(self, colon, p);
                }
            }
            if sep != 0 {
                xlink!(self, sep, p);
            }
            if k!(self, p) != Comma {
                sep = 0;
                break;
            }
            set!(self, p, SEP);
            sep = p;
            p += 1;
        }
        if sep != 0 {
            xlink!(self, sep, p);
        }
        self.close(open, p, RBrace)
    }

    /// `[ expression ]` as a key, returns the position after `]`.
    fn computed_key(&mut self, p: usize, ctx: u32) -> usize {
        // An error may have cut short what was read before; the link is 0 then.
        if p < self.known && self.linked(p) != 0 {
            let e = self.linked(p);
            return if e > self.known { self.fail(self.known) } else { e + 1 };
        }
        set!(self, p, COMPUTED);
        link!(self, p, 0);
        let q = self.expr(p + 1, BP_COMMA, fresh(ctx));
        self.close(p, q, RBracket)
    }

    #[inline]
    fn is_key(&self, k: u8) -> bool {
        NAMEISH[k as usize] || matches!(k, String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex)
    }

    fn for_stmt(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, FOR);
        let mut open = p + 1;
        let wait = k!(self, open) == KwAwait;
        if wait {
            if ctx & AWAIT_CTX == 0 {
                return self.fail(open);
            }
            set!(self, open, FOR_AWAIT);
            open += 1;
        }
        if k!(self, open) != LParen {
            return self.fail(open);
        }
        set!(self, open, FOR_HEAD);
        let mut q = open + 1;
        let k = k!(self, q);
        let mut iter = false;
        let noin = ctx & !IN;
        if k == Semi {
        } else if k == KwVar || k == KwConst || (k == KwLet && {
            let n = k!(self, q + 1);
            (IDENTISH[n as usize] && n != KwOf) || n == LBrace || n == LBracket || (n == KwOf && k!(self, q + 2) != RParen)
        }) || (matches!(k, KwUsing | KwAwait) || k == Ident && IDENTISH[k!(self, q + 1) as usize]) && self.is_using(q) {
            let d = q + (k == KwAwait) as usize;
            q = if matches!(k, KwUsing | KwAwait | Ident) { self.using_decl(q, noin) } else { self.var_decl(q, noin) };
            xlink!(self, d, q);
            iter = matches!(k!(self, q), KwOf | KwIn);
            if iter && !self.one_binding(d, q) {
                return self.fail(q);
            }
        } else {
            let start = q;
            q = self.expr(q, 0, noin);
            let k = k!(self, q);
            if k == KwOf || k == KwIn {
                iter = true;
                // `for (let.a of b)` and `for (async of b)` are excluded, they look too much like others.
                let first = k!(self, start);
                if k == KwOf && (first == KwLet || first == KwAsync && q == start + 1 && !wait) {
                    return self.fail(start);
                }
                self.to_target_slow(start, q, ctx);
            }
        }
        if wait && k!(self, q) != KwOf {
            return self.fail(q);
        }
        if iter {
            let of = k!(self, q) == KwOf;
            set!(self, q, if of { FOR_OF } else { FOR_IN });
            let e = self.expr(q + 1, if of { BP_COMMA } else { 0 }, fresh(ctx));
            link!(self, q, e);
            q = e;
        } else {
            if k!(self, q) != Semi {
                return self.fail(q);
            }
            set!(self, q, FOR_SEMI);
            q += 1;
            if k!(self, q) != Semi {
                q = self.expr(q, 0, fresh(ctx));
            }
            if k!(self, q) != Semi {
                return self.fail(q);
            }
            set!(self, q, FOR_SEMI);
            q += 1;
            if k!(self, q) != RParen {
                q = self.expr(q, 0, fresh(ctx));
            }
        }
        let q = self.close(open, q, RParen);
        let q = self.stmt(q, ctx & !FN_OK | ALONE);
        xlink!(self, p, q);
        q
    }

    /// Whether the declaration at `d` in front of `of` or `in` at `q` is one binding without a value.
    /// Annex B adds `for (var a = 1 in b)`.
    fn one_binding(&self, d: usize, q: usize) -> bool {
        let e = if matches!(k!(self, d + 1), LBracket | LBrace) { self.linked(d + 1) + 1 } else { d + 2 };
        e == q || e == d + 2 && k!(self, d) == KwVar && k!(self, q) == KwIn && k!(self, e) == Eq && self.linked(e) == q
    }

    fn try_stmt(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, TRY);
        if k!(self, p + 1) != LBrace {
            return self.fail(p + 1);
        }
        let mut q = self.block(p + 1, BLOCK, ctx);
        let mut ok = false;
        if k!(self, q) == KwCatch {
            let c = q;
            set!(self, c, CATCH);
            q += 1;
            if k!(self, q) == LParen {
                set!(self, q, CATCH_HEAD);
                let mut e = self.binding(q + 1, ctx);
                if self.ts && k!(self, e) == Colon {
                    e = self.annot(e, ctx);
                }
                q = self.close(q, e, RParen);
            }
            if k!(self, q) != LBrace {
                return self.fail(q);
            }
            q = self.block(q, BLOCK, ctx);
            xlink!(self, c, q);
            ok = true;
        }
        if k!(self, q) == KwFinally {
            let f = q;
            set!(self, f, FINALLY);
            if k!(self, q + 1) != LBrace {
                return self.fail(q + 1);
            }
            q = self.block(q + 1, BLOCK, ctx);
            xlink!(self, f, q);
            ok = true;
        }
        if !ok {
            return self.fail(q);
        }
        xlink!(self, p, q);
        q
    }

    fn switch_stmt(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, SWITCH);
        let open = self.head(p + 1, ctx);
        if k!(self, open) != LBrace {
            return self.fail(open);
        }
        set!(self, open, SWITCH_BODY);
        let ctx = ctx & !(OUTER | ALONE | FN_OK);
        let mut default = false;
        let mut q = open + 1;
        loop {
            let c = q;
            match k!(self, q) {
                KwCase => {
                    set!(self, q, CASE);
                    q = self.expr(q + 1, 0, fresh(ctx));
                }
                KwDefault => {
                    if default {
                        return self.fail(q);
                    }
                    default = true;
                    set!(self, q, DEFAULT_CASE);
                    q += 1;
                }
                _ => break,
            }
            if k!(self, q) != Colon {
                return self.fail(q);
            }
            set!(self, q, CASE_COLON);
            q += 1;
            loop {
                let k = k!(self, q);
                if k == KwCase || k == KwDefault || k == RBrace {
                    break;
                }
                if k == Eof {
                    return self.fail(q);
                }
                q = self.stmt(q, ctx);
            }
            xlink!(self, c, q);
        }
        let q = self.close(open, q, RBrace);
        xlink!(self, p, q);
        q
    }

    /// `p` is the `function` keyword, `anchor` the first token of the node.
    fn function(&mut self, p: usize, anchor: usize, role: u8, asy: u32, ctx: u32) -> usize {
        set!(self, p, role);
        let mut q = p + 1;
        let mut inner = IN | ANY | RETURN_CTX | asy;
        if k!(self, q) == Star {
            set!(self, q, FN_STAR);
            inner |= YIELD_CTX;
            q += 1;
        }
        let k = k!(self, q);
        // The name of a declaration belongs to the code around it, that of an expression to the function.
        if k == Ident || is_name(k, if role == FN_DECL { ctx } else { inner }) {
            set!(self, q, BIND);
            q += 1;
        } else if role == FN_DECL && !self.is_default_export(anchor) {
            return self.fail(q);
        }
        let q = self.params_and_body(q, inner, ctx, role == FN_DECL);
        xlink!(self, p, q);
        if anchor != p {
            xlink!(self, anchor, q);
        }
        q
    }

    /// `export default` is in front of `p`: the declaration there needs no name.
    fn is_default_export(&self, p: usize) -> bool {
        p > 0 && self.nameless == p
    }

    /// Parameters and body of a method whose first modifier is `first`.
    fn method(&mut self, first: usize, open: usize, inner: u32, ctx: u32, bodyless: bool) -> usize {
        match get!(self, first) {
            GET if k!(self, open + 1) != RParen && !(self.ts && k!(self, open + 1) == KwThis && self.only_this(open)) => self.fail(open + 1),
            SET if k!(self, open) == LParen => {
                // Exactly one parameter and no rest. The comma behind it is not in the grammar, but V8, acorn
                // and oxc take it.
                set!(self, open, PARAMS);
                let mut q = open + 1;
                let mut sep = 0usize;
                if self.ts && k!(self, q) == KwThis {
                    // `set a(this: T, b) {}`
                    set!(self, q, TTHIS);
                    q = if k!(self, q + 1) == Colon { self.annot(q + 1, inner) } else { q + 1 };
                    if k!(self, q) != Comma {
                        return self.fail(q);
                    }
                    set!(self, q, SEP);
                    sep = q;
                    q += 1;
                }
                while self.ts && k!(self, q) == At {
                    q = self.decorator(q, inner);
                }
                q = self.binding(q, inner);
                if self.ts && k!(self, q) == Colon {
                    q = self.annot(q, inner);
                }
                let mut q = self.default(q, inner);
                if sep != 0 {
                    xlink!(self, sep, q);
                }
                if k!(self, q) == Comma {
                    set!(self, q, SEP);
                    q += 1;
                    xlink!(self, q - 1, q);
                }
                let q = self.close(open, q, RParen);
                if k!(self, q) != LBrace {
                    return if self.ts && bodyless { self.semicolon(q) } else { self.fail(q) };
                }
                self.block(q, FNBODY, inner)
            }
            _ => self.params_and_body(open, inner, ctx, bodyless),
        }
    }

    /// `bodyless`: an overload, a declaration or an abstract method may end here.
    fn params_and_body(&mut self, mut open: usize, inner: u32, ctx: u32, bodyless: bool) -> usize {
        if self.ts && k!(self, open) == Lt {
            open = self.tparams(open, ctx, T_CONST);
        }
        if k!(self, open) != LParen {
            return self.fail(open);
        }
        set!(self, open, PARAMS);
        let mut q = self.binding_list(open, RParen, inner);
        if k!(self, q) != LBrace {
            if self.ts && k!(self, q) == Colon {
                q = self.returns(q, ctx);
            }
            if k!(self, q) != LBrace {
                return if self.ts && bodyless { self.semicolon(q) } else { self.fail(q) };
            }
        }
        self.block(q, FNBODY, inner)
    }

    fn class(&mut self, p: usize, role: u8, ctx: u32) -> usize {
        set!(self, p, role);
        let mut q = p + 1;
        let k = k!(self, q);
        if k != LBrace && k != KwExtends && k != Lt && !(k == KwImplements && self.ts && IDENTISH[k!(self, q + 1) as usize]) {
            if !is_name(k, ctx) {
                return self.fail(q);
            }
            set!(self, q, BIND);
            q += 1;
        } else if role == CLASS_DECL && !self.is_default_export(p) && !(p > 0 && get!(self, p - 1) == MOD) {
            return self.fail(q);
        }
        if self.ts && k!(self, q) == Lt {
            q = self.tparams(q, ctx, T_CONST | T_IN | T_OUT);
        }
        if k!(self, q) == KwExtends {
            set!(self, q, EXTENDS);
            let mut e = self.operand(q + 1, ctx);
            // Neither `-a`, `<a>b`, `await a` nor `a++`: the grammar has a LeftHandSideExpression here.
            if matches!(get!(self, q + 1), UNARY | PREFIX | AWAIT | TASSERT) || get!(self, e - 1) == POSTFIX {
                return self.fail(q + 1);
            }
            if self.ts && k!(self, e) == Lt {
                e = self.targs_of::<true>(e, ctx);
            }
            link!(self, q, e);
            q = e;
        }
        if self.ts && k!(self, q) == KwImplements {
            q = self.heritage(q, IMPLEMENTS, ctx);
        }
        if k!(self, q) != LBrace {
            return self.fail(q);
        }
        let open = q;
        set!(self, open, CLASS_BODY);
        q += 1;
        loop {
            let k = k!(self, q);
            if k == RBrace {
                break;
            }
            if k == Semi {
                set!(self, q, EMPTY);
                q += 1;
                continue;
            }
            if k == Eof {
                return self.fail(q);
            }
            q = self.member(q, ctx);
        }
        let q = self.close(open, q, RBrace);
        link!(self, p, q);
        q
    }

    /// Whether the token after a would-be modifier shows it is the member's own name instead.
    #[inline]
    fn ends_name(k: u8) -> bool {
        matches!(k, LParen | Eq | Semi | RBrace | Comma | Colon | Eof | Question | Bang | Lt | At)
    }

    fn member(&mut self, p: usize, ctx: u32) -> usize {
        let mut q = p;
        let mut inner = IN | ANY | RETURN_CTX;
        if k!(self, p) != Ident && (self.ts || matches!(k!(self, p), At | KwStatic | KwAccessor)) {
            q = self.modifiers(q, ctx);
        }
        let seen = k!(self, q) == KwStatic && (p..q).any(|j| get!(self, j) == STATIC);
        if !seen && k!(self, q) == KwStatic && !Self::ends_name(k!(self, q + 1)) {
            if k!(self, q + 1) == LBrace {
                set!(self, q, STATIC);
                // `await` is no name here, although nothing can be awaited either.
                let e = self.block(q + 1, STATIC_BLOCK, IN | ANY | AWAIT_CTX);
                xlink!(self, q, e);
                return e;
            }
            set!(self, q, STATIC);
            q += 1;
        }
        let mut first = q;
        let mut field = false;
        if k!(self, q) == KwAsync && !Self::ends_name(k!(self, q + 1)) && !self.nl(q + 1) {
            set!(self, q, ASYNC);
            inner |= AWAIT_CTX;
            q += 1;
        }
        if k!(self, q) == Star {
            set!(self, q, METHOD_STAR);
            inner |= YIELD_CTX;
            q += 1;
        } else if k!(self, q) == Ident && q == first && !Self::ends_name(k!(self, q + 1)) {
            if self.is_text(q, b"get") && k!(self, q + 1) != Star {
                set!(self, q, GET);
                q += 1;
            } else if self.is_text(q, b"set") && k!(self, q + 1) != Star {
                set!(self, q, SET);
                q += 1;
            } else if !self.nl(q + 1) && self.is_word(q, b"accessor") {
                set!(self, q, MOD);
                q += 1;
                first = q;
                field = true;
            }
        }
        let k = k!(self, q);
        let plain = q == first;
        if k == LBracket {
            if self.ts && k!(self, q + 2) == Colon && IDENTISH[k!(self, q + 1) as usize] {
                let q = self.index_signature(q, ctx);
                return self.semicolon(q);
            }
            q = self.computed_key(q, ctx);
        } else if self.is_key(k) || k == PrivateIdent || k == PrivateIdentEscaped {
            set!(self, q, KEY);
            q += 1;
        } else {
            return self.fail(q);
        }
        if k!(self, q) == LParen {
            if field {
                return self.fail(q);
            }
            return if plain { self.params_and_body(q, inner, ctx, true) } else { self.method(first, q, inner, ctx, true) };
        }
        if self.ts {
            match k!(self, q) {
                Question if plain || !matches!(get!(self, first), GET | SET) => {
                    set!(self, q, OPT);
                    q += 1;
                }
                Bang if k!(self, q + 1) == Colon => {
                    set!(self, q, DEFINITE);
                    q += 1;
                }
                _ => {}
            }
            match k!(self, q) {
                LParen | Lt if plain => return self.params_and_body(q, inner, ctx, true),
                LParen | Lt => return self.method(first, q, inner, ctx, true),
                Colon => q = self.annot(q, ctx),
                _ => {}
            }
        }
        // `get a;`, `async a = 1`, `*a;`: a field has no modifier but `static`.
        if !plain {
            return self.fail(q);
        }
        if k!(self, q) == Eq {
            set!(self, q, FIELD);
            let e = self.expr(q + 1, BP_COMMA, IN | ANY);
            link!(self, q, e);
            q = e;
        }
        self.semicolon(q)
    }

    /// Full Pratt loop. Operators binding tighter than `min` are consumed.
    fn expr(&mut self, start: usize, min: u8, ctx: u32) -> usize {
        if self.full() {
            return self.fail(start);
        }
        let mut p;
        let k0 = k!(self, start);
        // Arrow functions and yield live at assignment level only.
        'operand: {
            if k0 == Ident {
                let k1 = k!(self, start + 1);
                if k1 == Arrow && min <= BP_COMMA {
                    p = self.arrow_ident(start, start, ctx, 0);
                    return self.after_assign(p, min, ctx);
                }
                set!(self, start, REF);
                p = self.postfix(start + 1, ctx);
                break 'operand;
            }
            if min <= BP_COMMA {
                match k0 {
                    LParen => {
                        let e = self.paren(start, ctx);
                        if e >> 63 != 0 {
                            return self.after_assign(e & (usize::MAX >> 1), min, ctx);
                        }
                        p = self.postfix(e, ctx);
                        break 'operand;
                    }
                    KwYield if ctx & YIELD_CTX != 0 => {
                        p = self.yield_expr(start, ctx);
                        return self.after_assign(p, min, ctx);
                    }
                    KwAsync => {
                        let e = self.async_expr(start, ctx);
                        if e >> 63 != 0 {
                            return self.after_assign(e & (usize::MAX >> 1), min, ctx);
                        }
                        p = self.postfix(e, ctx);
                        break 'operand;
                    }
                    Lt if self.ts => {
                        let e = self.generic_arrow(start, start, ctx, 0);
                        if e != 0 {
                            return self.after_assign(e & (usize::MAX >> 1), min, ctx);
                        }
                    }
                    KwLet | KwStatic | KwAwait | KwOf | KwFrom | KwAs | KwYield | IdentEscaped | KwUsing | KwAbstract..=KwUnknown
                        if k!(self, start + 1) == Arrow && is_name(k0, ctx) =>
                    {
                        p = self.arrow_ident(start, start, ctx, 0);
                        return self.after_assign(p, min, ctx);
                    }
                    _ => {}
                }
            }
            p = self.operand(start, ctx);
        }
        let lhs_end = p;
        // The operator that made the operand in front of `p`, if one did.
        let mut last = 0;
        loop {
            let k = k!(self, p);
            let bp = BP[k as usize];
            if bp <= min {
                return p;
            }
            if bp > BP_COALESCE {
                if k == KwIn && ctx & IN == 0 {
                    return p;
                }
                if k == KwAs || k == KwSatisfies {
                    if !self.ts || self.nl(p) {
                        return p;
                    }
                    set!(self, p, TAS);
                    let q = self.ty(p + 1, ctx);
                    link!(self, p, q);
                    p = q;
                    let k = k!(self, q);
                    if k == Question && !self.nl(q) && !starts_type(unsafe { std::slice::from_raw_parts(self.k, self.n + 8) }, q + 1) {
                        return self.fail(q); // `b?` is a type
                    }
                    // Without the types everything has to bind as it does with them: `a + b as c * d` is an error.
                    let next = BP[k as usize];
                    if last != 0 && (next > last || next == BP_POWER && last == BP_POWER) {
                        return self.fail(q);
                    }
                    continue;
                }
                set!(self, p, BIN);
                // `**` is right associative.
                let q = self.expr(p + 1, if bp == BP_POWER { BP_POWER - 1 } else { bp }, ctx);
                link!(self, p, q);
                p = q;
                last = bp;
            } else if bp == BP_ASSIGN {
                if p != lhs_end {
                    return self.fail(p);
                }
                if k == Eq {
                    self.to_target(start, p, ctx);
                } else {
                    self.check_target(start, p);
                }
                set!(self, p, ASSIGN);
                link!(self, p, 0);
                let q = self.expr(p + 1, BP_COMMA, ctx);
                link!(self, p, q);
                p = q;
                return self.after_assign(p, min, ctx);
            } else if bp == BP_COND {
                // `(a?: T)`, `(a?, b)`: the caller turns the group into parameters.
                if self.ts && matches!(k!(self, p + 1), Colon | Comma | RParen) {
                    return p;
                }
                set!(self, p, COND_Q);
                let c = self.expr(p + 1, BP_COMMA, fresh(ctx) | TERN);
                if k!(self, c) != Colon {
                    return self.fail(c);
                }
                link!(self, p, c);
                set!(self, c, COND_C);
                let q = self.expr(c + 1, BP_COMMA, ctx);
                link!(self, c, q);
                p = q;
                return self.after_assign(p, min, ctx);
            } else if bp == BP_COALESCE {
                p = self.coalesce(start, p, ctx);
                last = bp;
            } else {
                return self.after_assign(p, min, ctx);
            }
        }
    }

    /// `a ?? b` with `??` at `p`. Neither side may be an unparenthesised `&&` or `||`.
    fn coalesce(&mut self, start: usize, p: usize, ctx: u32) -> usize {
        set!(self, p, BIN);
        let q = self.expr(p + 1, BP_COALESCE, ctx);
        link!(self, p, q);
        if self.err == NO && (self.is_logical(start, p) || self.is_logical(p + 1, q)) {
            return self.fail(p);
        }
        q
    }

    /// Whether the operand of `??` between `start` and `end` has `&&` or `||` outside of brackets.
    fn is_logical(&self, start: usize, end: usize) -> bool {
        let mut i = end;
        while i > start {
            i -= 1;
            match k!(self, i) {
                RParen | RBracket | RBrace | TemplateTail | TemplateTailCooked => i = self.linked(i),
                AmpAmp | PipePipe => return true,
                Nullish => return false, // its left side has been looked at
                _ => {}
            }
        }
        false
    }

    /// Only commas can follow a complete assignment expression.
    #[inline]
    fn after_assign(&mut self, mut p: usize, min: u8, ctx: u32) -> usize {
        while min == 0 && k!(self, p) == Comma {
            // `(a, ...b) =>` and `(a,) =>`: the caller turns the group into parameters.
            if matches!(k!(self, p + 1), Ellipsis | RParen) {
                return p;
            }
            set!(self, p, SEQ);
            let q = self.expr(p + 1, BP_COMMA, ctx);
            xlink!(self, p, q);
            p = q;
        }
        p
    }

    fn yield_expr(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, YIELD);
        let mut q = p + 1;
        if !self.nl(q) {
            let k = k!(self, q);
            if k == Star {
                set!(self, q, YIELD_STAR);
                q = self.expr(q + 1, BP_COMMA, ctx);
            } else if !matches!(k, RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | TemplateMiddle | TemplateTail | TemplateMiddleCooked | TemplateTailCooked) {
                q = self.expr(q, BP_COMMA, ctx);
            }
        }
        link!(self, p, q);
        q
    }

    /// `x => body`; `anchor` is `async` or the parameter.
    fn arrow_ident(&mut self, p: usize, anchor: usize, ctx: u32, asy: u32) -> usize {
        set!(self, p, BIND);
        let q = self.arrow_body(p + 1, ctx, asy);
        if anchor != p {
            xlink!(self, anchor, q);
        }
        q
    }

    /// `p` is `=>`.
    fn arrow_body(&mut self, p: usize, ctx: u32, asy: u32) -> usize {
        if self.nl(p) {
            return self.fail(p);
        }
        set!(self, p, ARROW);
        // `yield` and, unless the arrow is async, `await` of the code around it end here.
        let q = if k!(self, p + 1) == LBrace {
            self.block(p + 1, FNBODY, IN | ANY | RETURN_CTX | asy)
        } else {
            self.expr(p + 1, BP_COMMA, ctx & (IN | TERN) | ANY | asy)
        };
        link!(self, p, q);
        q
    }

    /// A parenthesised expression or an arrow function (top bit set). Position after it.
    fn paren(&mut self, p: usize, ctx: u32) -> usize {
        let k1 = k!(self, p + 1);
        if k1 == RParen || k1 == Ellipsis {
            return self.arrow_params(p, ctx, 0, p);
        }
        if k1 == Ident {
            // `(a, b, c) =>` without parsing twice, `(a: T`, `(a?: T`.
            let mut q = p + 2;
            while k!(self, q) == Comma && k!(self, q + 1) == Ident {
                q += 2;
            }
            if k!(self, q) == RParen && k!(self, q + 1) == Arrow || self.ts && self.param_mark(q) {
                return self.arrow_params(p, ctx, 0, p);
            }
        }
        set!(self, p, GROUP);
        let (covers, known) = (self.covers, self.known);
        let q = self.expr(p + 1, 0, fresh(ctx));
        // A trailing comma, a rest element or a type is only legal before `=>`.
        if k!(self, q) == Comma || k!(self, q) == Ellipsis || self.ts && self.param_mark(q) {
            self.known = q;
            return self.arrow_params(p, ctx, 0, p);
        }
        let q = self.close(p, q, RParen);
        if k!(self, q) == Arrow {
            self.known = q;
            return self.arrow_params(p, ctx, 0, p);
        }
        if self.ts && k!(self, q) == Colon && self.err == NO && self.may_be_params(p) && !self.in_vain(p, ctx) {
            self.known = q;
            let e = self.try_returns(p, ctx, 0, p);
            if e != 0 {
                return e;
            }
            // Read once more as what it was.
            self.give_up(p, (covers, known));
            self.failed(p, q, ctx);
            set!(self, p, GROUP);
            let q = self.expr(p + 1, 0, fresh(ctx));
            self.close(p, q, RParen);
        }
        q
    }

    /// Whether the first thing in the parentheses at `p`, which have been read as an expression, can be a parameter:
    /// `c ? (d.e) : f` and `c ? (<b/>) : null` need no second reading.
    #[inline]
    fn may_be_params(&self, p: usize) -> bool {
        let k = k!(self, p + 1);
        let next = match k {
            LBrace | LBracket => self.linked(p + 1) + 1,
            KwThis => p + 2,
            _ if IDENTISH[k as usize] || k == KwAwait || k == KwYield => p + 2,
            _ => return false,
        };
        matches!(k!(self, next), RParen | Comma | Eq)
    }

    /// Reads `( params ) => body` from `(`, the parameters perhaps for the second time.
    #[inline(never)]
    fn arrow_params(&mut self, p: usize, ctx: u32, asy: u32, anchor: usize) -> usize {
        if self.err != NO {
            return self.n | 1 << 63;
        }
        set!(self, p, ARROW_PARAMS);
        let inner = (ctx & (YIELD_CTX | AWAIT_CTX)) | IN | ANY | asy;
        let mut q = self.binding_list(p, RParen, inner);
        if k!(self, q) != Arrow {
            if self.ts && k!(self, q) == Colon {
                q = self.returns(q, ctx);
            }
            if k!(self, q) != Arrow {
                return self.fail(q);
            }
        }
        let q = self.arrow_body(q, ctx, asy);
        if anchor != p {
            xlink!(self, anchor, q);
        }
        q | 1 << 63
    }

    /// Whether the arguments from `open` to `end` use `await` as a name, leaving out the places where it is
    /// one in any case: functions, the bodies of arrow functions, class fields.
    fn has_await(&self, open: usize, end: usize) -> bool {
        let mut i = if self.err == NO { open + 1 } else { end };
        while i < end {
            let role = get!(self, i);
            if k!(self, i) == KwAwait && role != NAME && role != KEY {
                return true;
            }
            let next = match role {
                // `(` of the parameters, or the name first
                FN_EXPR => (i + 1..end).find(|&j| get!(self, j) == PARAMS).unwrap_or(end),
                PARAMS => (self.linked(i)..end).find(|&j| get!(self, j) == FNBODY).map_or(end, |j| self.linked(j) + 1),
                ARROW | FIELD => self.linked(i),
                STATIC_BLOCK => self.linked(i) + 1,
                _ => i + 1,
            };
            if next <= i {
                return false; // an error cut this short, the link was never written
            }
            i = next;
        }
        false
    }

    fn async_expr(&mut self, p: usize, ctx: u32) -> usize {
        let k1 = k!(self, p + 1);
        if k1 == Arrow {
            return self.arrow_ident(p, p, ctx, 0) | 1 << 63;
        }
        if !self.nl(p + 1) {
            if k1 == KwFunction {
                set!(self, p, ASYNC);
                return self.function(p + 1, p, FN_EXPR, AWAIT_CTX, ctx);
            }
            if is_name(k1, ctx | AWAIT_CTX) && k!(self, p + 2) == Arrow {
                set!(self, p, ASYNC);
                return self.arrow_ident(p + 1, p, ctx, AWAIT_CTX) | 1 << 63;
            }
            if k1 == Lt && self.ts {
                set!(self, p, ASYNC);
                let e = self.generic_arrow(p + 1, p, ctx, AWAIT_CTX);
                if e != 0 {
                    return e;
                }
            }
            if k1 == LParen {
                set!(self, p, REF);
                set!(self, p + 1, CALL);
                let (covers, known, err) = (self.covers, self.known, self.err);
                let mut q = self.args(p + 1, ctx);
                if self.ts && err == NO && (self.err != NO || k!(self, q) == Colon) && !self.in_vain(p, ctx) {
                    // `async (a: T) =>`, `async (a): T =>`
                    let at = self.err;
                    self.err = NO;
                    self.reached = self.reached.max(q);
                    self.known = if at != NO { at as usize } else { q };
                    if ctx & AWAIT_CTX != 0 || !self.has_await(p + 1, self.known) {
                        set!(self, p, ASYNC);
                        let e = self.try_returns(p + 1, ctx, AWAIT_CTX, p);
                        if e != 0 {
                            return e;
                        }
                    }
                    if at != NO {
                        self.failed(p, at as usize, ctx);
                        return self.fail(at as usize);
                    }
                    self.give_up(p, (covers, known));
                    self.failed(p, q, ctx);
                    set!(self, p, REF);
                    set!(self, p + 1, CALL);
                    q = self.args(p + 1, ctx);
                }
                if k!(self, q) == Arrow {
                    // `await` can be a name in arguments, but not in these parameters.
                    if ctx & AWAIT_CTX == 0 && self.has_await(p + 1, q) {
                        return self.fail(p) | 1 << 63;
                    }
                    self.known = q;
                    set!(self, p, ASYNC);
                    return self.arrow_params(p + 1, ctx, AWAIT_CTX, p);
                }
                return q;
            }
        }
        set!(self, p, REF);
        p + 1
    }

    /// Prefix operators, a primary expression and its postfix chain.
    fn operand(&mut self, p: usize, ctx: u32) -> usize {
        if self.full() {
            return self.fail(p);
        }
        let k0 = k!(self, p);
        let q = match k0 {
            Ident | IdentEscaped => {
                set!(self, p, REF);
                p + 1
            }
            String | StringCooked | Number | Decimal | Float | Binary | Octal | Hex | BigInt | RegExp | KwNull | KwTrue | KwFalse
            | TemplateNoSub | TemplateNoSubCooked => {
                set!(self, p, LIT);
                p + 1
            }
            KwThis => {
                set!(self, p, THIS);
                p + 1
            }
            LParen => {
                let e = self.paren(p, ctx);
                if e >> 63 != 0 {
                    return self.fail(p);
                }
                e
            }
            LBracket => self.array(p, ctx),
            LBrace => self.object(p, ctx),
            KwFunction => self.function(p, p, FN_EXPR, 0, ctx),
            KwNew => self.new_expr(p, ctx),
            Bang | Tilde | Plus | Minus | KwTypeof | KwVoid | KwDelete => {
                set!(self, p, UNARY);
                let q = self.operand(p + 1, ctx);
                if k!(self, q) == StarStar {
                    return self.fail(q);
                }
                link!(self, p, q);
                return q;
            }
            PlusPlus | MinusMinus => {
                set!(self, p, PREFIX);
                let q = self.operand(p + 1, ctx);
                self.check_target(p + 1, q);
                link!(self, p, q);
                return q;
            }
            KwAwait => {
                if ctx & AWAIT_CTX == 0 {
                    set!(self, p, REF);
                    p + 1
                } else {
                    set!(self, p, AWAIT);
                    let q = self.operand(p + 1, ctx);
                    if k!(self, q) == StarStar {
                        return self.fail(q);
                    }
                    link!(self, p, q);
                    return q;
                }
            }
            KwSuper => {
                set!(self, p, SUPER);
                if k!(self, p + 1) != LParen && !self.is_super_property(p) {
                    return self.fail(p + 1);
                }
                p + 1
            }
            TemplateHead | TemplateHeadCooked => self.template(p, TPL_HEAD, ctx),
            KwClass => self.class(p, CLASS_EXPR, ctx),
            KwAsync => {
                let e = self.async_expr(p, ctx);
                if e >> 63 != 0 {
                    return self.fail(p);
                }
                e
            }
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
            PrivateIdent | PrivateIdentEscaped => {
                // `#a in b` stands where a comparison may start, so not behind a tighter operator.
                set!(self, p, NAME);
                let bound = p > 0
                    && match get!(self, p - 1) {
                        BIN => BP[k!(self, p - 1) as usize] >= BP_RELATION,
                        UNARY | PREFIX | AWAIT | EXTENDS => true,
                        _ => false,
                    };
                if bound || k!(self, p + 1) != KwIn {
                    return self.fail(p + 1);
                }
                return p + 1;
            }
            KwLet | KwStatic | KwOf | KwFrom | KwAs | KwUsing | KwAbstract..=KwUnknown => {
                set!(self, p, REF);
                p + 1
            }
            JsxLt => {
                let q = self.jsx(p, ctx);
                // For TypeScript an element is more than an operand.
                if self.ts {
                    return q;
                }
                q
            }
            Lt if self.ts && !self.jsx => {
                set!(self, p, TASSERT);
                let q = self.ty(p + 1, ctx);
                let q = self.close(p, q, Gt);
                let e = self.operand(q, ctx);
                // Like a unary operator it may not stand in front of `**`.
                return if k!(self, e) == StarStar { self.fail(e) } else { e };
            }
            At => {
                let q = self.decorator(p, ctx);
                return if matches!(k!(self, q), At | KwClass) { self.operand(q, ctx) } else { self.fail(q) };
            }
            KwYield if ctx & YIELD_CTX == 0 => {
                set!(self, p, REF);
                p + 1
            }
            _ => return self.fail(p),
        };
        self.postfix(q, ctx)
    }

    /// `super.a` or `super[a]`, but not `super.#a`.
    fn is_super_property(&self, p: usize) -> bool {
        k!(self, p + 1) == LBracket || k!(self, p + 1) == Dot && !matches!(k!(self, p + 2), PrivateIdent | PrivateIdentEscaped)
    }

    /// `new.target` or `import.meta`.
    fn meta(&mut self, p: usize, name: &[u8]) -> usize {
        if k!(self, p + 1) != Dot || !self.is_word(p + 2, name) {
            return self.fail(p + 1);
        }
        set!(self, p, META);
        set!(self, p + 1, DOT);
        set!(self, p + 2, NAME);
        p + 3
    }

    /// The arguments of `import(..)`: one or two, without spread.
    fn import_args(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, CALL);
        let mut q = self.expr(open + 1, BP_COMMA, fresh(ctx));
        if k!(self, q) == Comma && k!(self, q + 1) != RParen {
            let c = q;
            set!(self, c, SEP);
            q = self.expr(c + 1, BP_COMMA, fresh(ctx));
            xlink!(self, c, q);
        }
        if k!(self, q) == Comma {
            set!(self, q, SEP);
            q += 1;
            xlink!(self, q - 1, q);
        }
        self.close(open, q, RParen)
    }

    #[inline]
    fn postfix(&mut self, mut p: usize, ctx: u32) -> usize {
        loop {
            match k!(self, p) {
                Dot => {
                    set!(self, p, DOT);
                    let k = k!(self, p + 1);
                    if !(k == Ident || NAMEISH[k as usize] || k == PrivateIdent || k == PrivateIdentEscaped) {
                        return self.fail(p + 1);
                    }
                    set!(self, p + 1, NAME);
                    p += 2;
                }
                LParen => {
                    set!(self, p, CALL);
                    p = self.args(p, ctx);
                }
                LBracket => {
                    set!(self, p, INDEX);
                    let q = self.expr(p + 1, 0, fresh(ctx));
                    p = self.close(p, q, RBracket);
                }
                OptionalChain => {
                    set!(self, p, QDOT);
                    self.chain = p as u32 + 1;
                    let k = k!(self, p + 1);
                    if k == LParen || k == LBracket {
                        p += 1;
                        continue;
                    }
                    if k == Lt && self.ts {
                        // Here they can only be the types of a call.
                        p = self.targs_of::<true>(p + 1, ctx);
                        if k!(self, p) != LParen {
                            return self.fail(p);
                        }
                        continue;
                    }
                    if !(NAMEISH[k as usize] || k == PrivateIdent || k == PrivateIdentEscaped) {
                        return self.fail(p + 1);
                    }
                    set!(self, p + 1, NAME);
                    p += 2;
                }
                PlusPlus | MinusMinus => {
                    if self.nl(p) {
                        return p;
                    }
                    // `a++` or `a.b++`, or a longer look. (`new a++` does not get here.)
                    let last = get!(self, p - 1);
                    if last != REF && !(last == NAME && get!(self, p - 2) == DOT && matches!(get!(self, p - 3), REF | THIS)) && self.target_start(p) == NONE {
                        return self.fail(p);
                    }
                    set!(self, p, POSTFIX);
                    return p + 1;
                }
                TemplateNoSub | TemplateNoSubCooked | TemplateHead | TemplateHeadCooked => {
                    if self.chain != 0 {
                        if self.chain_start(p, self.tagged as usize) == NONE {
                            return self.fail(p); // `a?.b` cannot be a tag
                        }
                        self.tagged = p as u32;
                    }
                    if matches!(k!(self, p), TemplateHead | TemplateHeadCooked) {
                        p = self.template(p, TAG_HEAD, ctx);
                    } else {
                        set!(self, p, TAGGED);
                        p += 1;
                    }
                }
                Bang if self.ts => {
                    if self.nl(p) {
                        return p;
                    }
                    set!(self, p, NONNULL);
                    p += 1;
                }
                Lt if self.ts => {
                    let q = self.try_targs(p, ctx);
                    if q == 0 {
                        return p;
                    }
                    p = q;
                }
                _ => return p,
            }
        }
    }

    fn args(&mut self, open: usize, ctx: u32) -> usize {
        let ctx = fresh(ctx);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let k = k!(self, p);
            if k == RParen {
                break;
            }
            if k == Ellipsis {
                set!(self, p, SPREAD);
                let q = self.expr(p + 1, BP_COMMA, ctx);
                xlink!(self, p, q);
                p = q;
            } else {
                p = self.expr(p, BP_COMMA, ctx);
            }
            if sep != 0 {
                xlink!(self, sep, p);
            }
            if k!(self, p) != Comma {
                sep = 0;
                break;
            }
            set!(self, p, SEP);
            sep = p;
            p += 1;
        }
        if sep != 0 {
            xlink!(self, sep, p);
        }
        self.close(open, p, RParen)
    }

    fn array(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, ARRAY);
        let ctx = fresh(ctx);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let k = k!(self, p);
            if k == RBracket {
                break;
            }
            if k == Ellipsis {
                set!(self, p, SPREAD);
                let q = self.expr(p + 1, BP_COMMA, ctx);
                xlink!(self, p, q);
                p = q;
            } else if k != Comma {
                p = self.expr(p, BP_COMMA, ctx);
            }
            if sep != 0 {
                xlink!(self, sep, p);
            }
            if k!(self, p) != Comma {
                sep = 0;
                break;
            }
            set!(self, p, SEP);
            sep = p;
            p += 1;
        }
        if sep != 0 {
            xlink!(self, sep, p);
        }
        self.close(open, p, RBracket)
    }

    fn object(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, OBJECT);
        let ctx = fresh(ctx);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let k = k!(self, p);
            if k == RBrace {
                break;
            }
            let k1 = k!(self, p + 1);
            if k1 == Colon && self.is_key(k) {
                set!(self, p, KEY);
                set!(self, p + 1, PROP_COLON);
                let q = self.expr(p + 2, BP_COMMA, ctx);
                xlink!(self, p + 1, q);
                p = q;
            } else {
                p = self.property(p, ctx);
            }
            if sep != 0 {
                xlink!(self, sep, p);
            }
            if k!(self, p) != Comma {
                sep = 0;
                break;
            }
            set!(self, p, SEP);
            sep = p;
            p += 1;
        }
        if sep != 0 {
            xlink!(self, sep, p);
        }
        self.close(open, p, RBrace)
    }

    /// Every property that is not `key: value`.
    fn property(&mut self, p: usize, ctx: u32) -> usize {
        let k = k!(self, p);
        let k1 = k!(self, p + 1);
        if k == Ellipsis {
            set!(self, p, SPREAD);
            let q = self.expr(p + 1, BP_COMMA, ctx);
            xlink!(self, p, q);
            return q;
        }
        if is_name(k, ctx) {
            if k1 == Comma || k1 == RBrace {
                set!(self, p, SHORT);
                return p + 1;
            }
            if k1 == Eq {
                set!(self, p, SHORT);
                set!(self, p + 1, DEFAULT);
                self.covers += 1;
                self.cover = p as u32 + 1;
                link!(self, p + 1, 0);
                let q = self.expr(p + 2, BP_COMMA, ctx);
                link!(self, p + 1, q);
                return q;
            }
        }
        let mut q = p;
        let mut inner = IN | ANY | RETURN_CTX;
        if k == KwAsync && !Self::ends_name(k1) && !self.nl(q + 1) {
            set!(self, q, ASYNC);
            inner |= AWAIT_CTX;
            q += 1;
        }
        if k!(self, q) == Star {
            set!(self, q, METHOD_STAR);
            inner |= YIELD_CTX;
            q += 1;
        } else if k!(self, q) == Ident && q == p && !Self::ends_name(k!(self, q + 1)) {
            if self.is_text(q, b"get") {
                set!(self, q, GET);
                q += 1;
            } else if self.is_text(q, b"set") {
                set!(self, q, SET);
                q += 1;
            }
        }
        let k = k!(self, q);
        let plain = q == p;
        if k == LBracket {
            q = self.computed_key(q, ctx);
        } else if self.is_key(k) {
            set!(self, q, KEY);
            q += 1;
        } else {
            return self.fail(q);
        }
        if k!(self, q) == Colon {
            if !plain {
                return self.fail(q); // `{ get a: 1 }`
            }
            set!(self, q, PROP_COLON);
            let e = self.expr(q + 1, BP_COMMA, ctx);
            xlink!(self, q, e);
            return e;
        }
        if plain { self.params_and_body(q, inner, ctx, false) } else { self.method(p, q, inner, ctx, false) }
    }

    fn template(&mut self, head: usize, role: u8, ctx: u32) -> usize {
        set!(self, head, role);
        let mut part = head;
        let mut p = head;
        loop {
            p = self.expr(p + 1, 0, fresh(ctx));
            if part != head {
                xlink!(self, part, p);
            }
            match k!(self, p) {
                TemplateMiddle | TemplateMiddleCooked => {
                    set!(self, p, TPL_MID);
                    part = p;
                }
                TemplateTail | TemplateTailCooked => {
                    set!(self, p, TPL_TAIL);
                    link!(self, p, head);
                    link!(self, head, p);
                    return p + 1;
                }
                _ => return self.fail(p),
            }
        }
    }

    fn new_expr(&mut self, p: usize, ctx: u32) -> usize {
        if self.full() {
            return self.fail(p);
        }
        if k!(self, p + 1) == Dot {
            return self.meta(p, b"target");
        }
        set!(self, p, NEW);
        let c = p + 1;
        let k = k!(self, c);
        let mut q = match k {
            KwAsync if k!(self, c + 1) == KwFunction && !self.nl(c + 1) => {
                set!(self, c, ASYNC);
                self.function(c + 1, c, FN_EXPR, AWAIT_CTX, ctx)
            }
            _ if is_name(k, ctx) => {
                set!(self, c, REF);
                c + 1
            }
            KwThis => {
                set!(self, c, THIS);
                c + 1
            }
            KwNew => self.new_expr(c, ctx),
            LParen => {
                set!(self, c, GROUP);
                let e = self.expr(c + 1, 0, fresh(ctx));
                self.close(c, e, RParen)
            }
            KwFunction => self.function(c, c, FN_EXPR, 0, ctx),
            KwClass => self.class(c, CLASS_EXPR, ctx),
            At => {
                let mut q = c;
                while k!(self, q) == At {
                    q = self.decorator(q, ctx);
                }
                if k!(self, q) != KwClass {
                    return self.fail(q);
                }
                self.class(q, CLASS_EXPR, ctx)
            }
            JsxLt => self.jsx(c, ctx),
            LBracket => self.array(c, ctx),
            LBrace => self.object(c, ctx),
            KwSuper if self.is_super_property(c) => {
                set!(self, c, SUPER);
                c + 1
            }
            KwImport => self.meta(c, b"meta"),
            String | StringCooked | Number | Decimal | Float | Binary | Octal | Hex | BigInt | RegExp | KwNull | KwTrue | KwFalse
            | TemplateNoSub | TemplateNoSubCooked => {
                set!(self, c, LIT);
                c + 1
            }
            TemplateHead | TemplateHeadCooked => self.template(c, TPL_HEAD, ctx),
            _ => return self.fail(c),
        };
        loop {
            match k!(self, q) {
                Dot => {
                    set!(self, q, DOT);
                    let k = k!(self, q + 1);
                    if !(NAMEISH[k as usize] || k == PrivateIdent || k == PrivateIdentEscaped) {
                        return self.fail(q + 1);
                    }
                    set!(self, q + 1, NAME);
                    q += 2;
                }
                LBracket => {
                    set!(self, q, INDEX);
                    let e = self.expr(q + 1, 0, fresh(ctx));
                    q = self.close(q, e, RBracket);
                }
                TemplateNoSub | TemplateNoSubCooked => {
                    set!(self, q, TAGGED);
                    q += 1;
                }
                TemplateHead | TemplateHeadCooked => q = self.template(q, TAG_HEAD, ctx),
                LParen => {
                    set!(self, q, NEWARGS);
                    q = self.args(q, ctx);
                    break;
                }
                Bang if self.ts && !self.nl(q) => {
                    set!(self, q, NONNULL);
                    q += 1;
                }
                Lt if self.ts => {
                    let e = self.try_targs(q, ctx);
                    if e == 0 {
                        break;
                    }
                    q = e;
                }
                OptionalChain => return self.fail(q),
                // `new a` is nothing to assign to.
                PlusPlus | MinusMinus if !self.nl(q) => return self.fail(q),
                _ => break,
            }
        }
        xlink!(self, p, q);
        q
    }

    /// The left side of `=`, one operand: patterns are read again as targets.
    #[inline]
    fn to_target(&mut self, start: usize, end: usize, ctx: u32) {
        if !self.is_plain_target(start, end) {
            self.to_target_slow(start, end, ctx);
        }
    }

    /// `a`, `a.b.c` and `this.a`, given that one operand reaches from `start` to `end`.
    #[inline]
    fn is_plain_target(&self, start: usize, end: usize) -> bool {
        let first = get!(self, start);
        if end == start + 1 {
            return first == REF;
        }
        get!(self, end - 1) == NAME && (first == REF || first == THIS) && self.chain <= start as u32
    }

    /// Any target, also behind `for (`, where all kinds of expressions can reach from `start` to `end`.
    #[inline(never)]
    fn to_target_slow(&mut self, start: usize, end: usize, ctx: u32) {
        if self.err != NO {
            return;
        }
        let k = k!(self, start);
        if (k == LBracket || k == LBrace) && self.linked(start) == end - 1 {
            self.known = end;
            self.target_pattern(start, ctx);
        } else if !self.is_target(start, self.in_front_of_as(start, end)) {
            self.fail(start);
        }
    }

    /// The left side of `+=` and the like, the operand of `++`.
    fn check_target(&mut self, start: usize, end: usize) {
        if !self.is_plain_target(start, end) && !self.is_target(start, end) {
            self.fail(start);
        }
    }

    /// Whether the operand from `start` to `end` is a target, in TypeScript also behind `<T>`.
    fn is_target(&self, mut start: usize, end: usize) -> bool {
        while self.err == NO && get!(self, start) == TASSERT {
            start = self.linked(start) + 1;
        }
        start < end && self.target_start(end) == start
    }
    /// Where the first `as` or `satisfies` between `start` and `end` stands, or `end`. If more than types follow it, as in
    /// `a as b && c`, this is no target: `start`.
    fn in_front_of_as(&self, start: usize, end: usize) -> usize {
        let (mut i, mut first) = (start, end);
        while self.ts && self.err == NO && i < end {
            i = match get!(self, i) {
                TAS => {
                    first = first.min(i);
                    i + 1
                }
                BIN | COND_Q | ASSIGN | SEQ if first != end => return start,
                CALL | INDEX | GROUP | OBJECT | ARRAY | TARGS | TASSERT | PARAMS | FNBODY | CLASS_BODY | TPL_HEAD | TAG_HEAD | NEWARGS | TPARAMS | TOBJECT
                | TTUPLE | TGROUP | TFNPARAMS | TINDEX => self.linked(i) + 1,
                _ => i + 1,
            };
        }
        first
    }

    /// Where the target in front of `end` starts: an identifier, a member expression, or either in
    /// parentheses. `NONE` if there is no such thing.
    #[inline(never)]
    fn target_start(&self, end: usize) -> usize {
        if self.err != NO {
            return NONE; // behind an error the tape has links that were never written
        }
        let last = get!(self, end - 1);
        let member = match last {
            REF => true,
            NONNULL => return self.target_start(end - 1),
            NAME => end > 2 && get!(self, end - 2) == DOT && get!(self, end - 3) != META,
            CLOSE => {
                let open = self.linked(end - 1);
                if get!(self, open) == GROUP {
                    let inside = self.is_target(open + 1, self.in_front_of_as(open + 1, end - 1));
                    return if inside && !(open > 0 && get!(self, open - 1) == NEW) { open } else { NONE };
                }
                get!(self, open) == INDEX
            }
            _ => false,
        };
        if member { self.chain_start(end, 0) } else { NONE }
    }

    /// Where the operand starts whose chain of `.a`, `[b]`, `(c)` and templates ends in front of `end`.
    /// `NONE` if there is a `?.` in it, or a `new` that is not over yet. Reads the tree backwards, and not beyond `known`.
    fn chain_start(&self, end: usize, known: usize) -> usize {
        let mut i = end - 1;
        let mut args = 0;
        loop {
            if i + 1 == known && known < end {
                return known;
            }
            match get!(self, i) {
                NAME if i > 1 && get!(self, i - 1) == DOT => i -= 2,
                NAME => return NONE,
                TAGGED | NONNULL => i -= 1,
                CLOSE | TPL_TAIL => {
                    let open = self.linked(i);
                    match get!(self, open) {
                        INDEX | CALL | TAG_HEAD | TARGS => {}
                        NEWARGS => args += 1,
                        role => {
                            i = match role {
                                FNBODY => self.function_start(open),
                                CLASS_BODY => self.class_start(open),
                                _ => open,
                            };
                            break;
                        }
                    }
                    i = open - 1;
                    if get!(self, i) == QDOT {
                        return NONE;
                    }
                }
                _ => break,
            }
        }
        while i > 0 && get!(self, i - 1) == NEW {
            if args == 0 {
                return NONE;
            }
            args -= 1;
            i -= 1;
        }
        i
    }

    /// The first token of the function whose body opens at `open`.
    fn function_start(&self, open: usize) -> usize {
        let mut i = open - 1;
        // The list of parameters is the last thing in front of the body but for a return type. Whatever else is in brackets
        // is stepped over: functions among the default values have parameters too.
        while get!(self, i) != PARAMS {
            i = if matches!(get!(self, i), CLOSE | TPL_TAIL) && get!(self, self.linked(i)) != PARAMS { self.linked(i) - 1 } else if get!(self, i) == CLOSE { self.linked(i) } else { i - 1 };
        }
        // In front of that are type parameters, whose types can have default values as well, and a name.
        if get!(self, i - 1) == CLOSE {
            i = self.linked(i - 1);
        }
        while get!(self, i) != FN_EXPR {
            i -= 1;
        }
        if i > 0 && get!(self, i - 1) == ASYNC { i - 1 } else { i }
    }

    /// The first token of the class whose body opens at `open`: `class`, or the first decorator.
    fn class_start(&self, open: usize) -> usize {
        let end = self.linked(open) + 1;
        let mut i = open - 1;
        while get!(self, i) != CLASS_EXPR || self.linked(i) != end {
            i -= 1;
        }
        let mut j = i;
        while j > 0 {
            match get!(self, j - 1) {
                CLOSE => j = self.linked(j - 1),
                REF | DOT | NAME => j -= 1,
                DECORATOR => {
                    j -= 1;
                    i = j;
                }
                _ => break,
            }
        }
        i
    }

    /// An element of an assignment pattern.
    fn target(&mut self, p: usize, ctx: u32) -> usize {
        let q = if p < self.known {
            self.element_end(p)
        } else {
            // Only `patch` starts from nothing. Otherwise the literal around it has been read.
            let mut q = self.operand(p, ctx);
            while self.ts && matches!(k!(self, q), KwAs | KwSatisfies) && !self.nl(q) && self.err == NO {
                set!(self, q, TAS);
                let end = self.ty(q + 1, ctx);
                link!(self, q, end);
                q = end;
            }
            if self.err != NO {
                return q;
            }
            self.known = q;
            q
        };
        let k = k!(self, p);
        if (k == LBracket || k == LBrace) && self.linked(p) == q - 1 {
            // A pattern itself. With a default value it has been one before.
            return if matches!(get!(self, p), ARRAY_TGT | OBJECT_TGT) { q } else { self.target_pattern(p, ctx) };
        }
        if !self.is_target(p, self.in_front_of_as(p, q)) { self.fail(p) } else { q }
    }

    /// Where the element of a literal that starts at `p` ends, or where its `=` is.
    fn element_end(&self, mut p: usize) -> usize {
        loop {
            p = match k!(self, p) {
                Comma if get!(self, p) == HSEP => p + 1,
                Eq | Comma | RBracket | RBrace => return p,
                LParen | LBracket | LBrace | TemplateHead | TemplateHeadCooked | JsxLt => self.linked(p) + 1,
                Lt if matches!(get!(self, p), TARGS | TPARAMS | TASSERT) => self.linked(p) + 1,
                _ => p + 1,
            };
        }
    }

    fn target_pattern(&mut self, open: usize, ctx: u32) -> usize {
        if self.full() {
            return self.fail(open);
        }
        let array = k!(self, open) == LBracket;
        let closer = if array { RBracket } else { RBrace };
        let literal = open < self.known && get!(self, open) == OBJECT;
        set!(self, open, if array { ARRAY_TGT } else { OBJECT_TGT });
        let ctx = fresh(ctx);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let k = k!(self, p);
            if k == closer {
                break;
            }
            if k == Ellipsis {
                set!(self, p, REST);
                let q = self.target(p + 1, ctx);
                xlink!(self, p, q);
                // Nothing may follow, and an object's rest is no pattern.
                if k!(self, q) != closer || !array && matches!(get!(self, p + 1), ARRAY_TGT | OBJECT_TGT) {
                    return self.fail(q);
                }
                p = q;
            } else if array {
                if k != Comma {
                    p = self.target(p, ctx);
                }
            } else {
                let colon;
                if k == LBracket {
                    colon = self.computed_key(p, ctx);
                } else if k!(self, p + 1) == Colon {
                    if !self.is_key(k) {
                        return self.fail(p);
                    }
                    set!(self, p, KEY);
                    colon = p + 1;
                } else {
                    if !is_name(k, ctx) {
                        return self.fail(p);
                    }
                    set!(self, p, SHORT);
                    p += 1;
                    colon = 0;
                    self.covers -= (literal && k!(self, p) == Eq) as u32;
                }
                if colon != 0 {
                    if k!(self, colon) != Colon {
                        return self.fail(colon);
                    }
                    set!(self, colon, PROP_COLON);
                    p = self.target(colon + 1, ctx);
                }
                p = self.default(p, ctx);
                if colon != 0 {
                    xlink!(self, colon, p);
                }
            }
            if array {
                p = self.default(p, ctx);
            }
            if sep != 0 {
                xlink!(self, sep, p);
            }
            if k!(self, p) != Comma {
                sep = 0;
                break;
            }
            set!(self, p, SEP);
            sep = p;
            p += 1;
        }
        if sep != 0 {
            xlink!(self, sep, p);
        }
        self.close(open, p, closer)
    }

    fn specifiers(&mut self, open: usize, role: u8, ctx: u32) -> usize {
        set!(self, open, role);
        let import = role == IMPORT_SPECS;
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let mut k = k!(self, p);
            if k == RBrace {
                break;
            }
            if k == KwType && self.type_only_name(p) {
                set!(self, p, TYPE_ONLY);
                p += 1;
                k = k!(self, p);
            }
            if !Self::is_module_name(k) {
                return self.fail(p);
            }
            let k2 = k!(self, p + 2);
            // What an import makes known is a name, what an export makes known can be any word or a string.
            if k!(self, p + 1) == KwAs && k2 != Comma && k2 != RBrace {
                if !(if import { is_name(k2, ctx) } else { Self::is_module_name(k2) }) {
                    return self.fail(p + 2);
                }
                set!(self, p, if import { IMPORTED } else { REF });
                set!(self, p + 1, AS);
                set!(self, p + 2, if import { BIND } else { EXPORTED });
                p += 3;
            } else {
                if import && !is_name(k, ctx) {
                    return self.fail(p);
                }
                set!(self, p, if import { SHORT_BIND } else { SHORT });
                p += 1;
            }
            if sep != 0 {
                xlink!(self, sep, p);
            }
            if k!(self, p) != Comma {
                sep = 0;
                break;
            }
            set!(self, p, SEP);
            sep = p;
            p += 1;
        }
        if sep != 0 {
            xlink!(self, sep, p);
        }
        self.close(open, p, RBrace)
    }

    /// The name of an import or export as the other module knows it.
    fn is_module_name(k: u8) -> bool {
        NAMEISH[k as usize] || k == String || k == StringCooked
    }

    /// `"module" with { type: "json" };` after `from` or a bare `import`.
    fn source(&mut self, p: usize) -> usize {
        let k = k!(self, p);
        if k != String && k != StringCooked {
            return self.fail(p);
        }
        set!(self, p, SOURCE);
        let p = self.attributes(p + 1);
        self.semicolon(p)
    }
    fn attributes(&mut self, mut p: usize) -> usize {
        if k!(self, p) == KwWith && k!(self, p + 1) == LBrace {
            let with = p;
            set!(self, with, WITH);
            let open = p + 1;
            set!(self, open, ATTRS);
            let mut q = open + 1;
            let mut sep = 0usize;
            loop {
                if k!(self, q) == RBrace {
                    break;
                }
                if !Self::is_module_name(k!(self, q)) || k!(self, q + 1) != Colon || !matches!(k!(self, q + 2), String | StringCooked) {
                    return self.fail(q);
                }
                if !matches!(k!(self, q + 2), String | StringCooked) {
                    return self.fail(q + 2);
                }
                set!(self, q, KEY);
                set!(self, q + 1, PROP_COLON);
                set!(self, q + 2, LIT);
                q += 3;
                xlink!(self, q - 2, q);
                if sep != 0 {
                    xlink!(self, sep, q);
                }
                if k!(self, q) != Comma {
                    sep = 0;
                    break;
                }
                set!(self, q, SEP);
                sep = q;
                q += 1;
            }
            if sep != 0 {
                xlink!(self, sep, q);
            }
            p = self.close(open, q, RBrace);
            xlink!(self, with, p);
        }
        p
    }

    fn import(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, IMPORT);
        let mut q = p + 1;
        if self.ts {
            if k!(self, q) == KwType && {
                let n = k!(self, q + 1);
                n == LBrace || n == Star || IDENTISH[n as usize] && (n != KwFrom || matches!(k!(self, q + 2), KwFrom | Eq))
            } {
                set!(self, q, TYPE_ONLY);
                q += 1;
            }
            if IDENTISH[k!(self, q) as usize] && k!(self, q + 1) == Eq {
                let e = self.import_equals(q, ctx);
                xlink!(self, p, e);
                return e;
            }
        }
        let mut k = k!(self, q);
        // `import source a from "m"`, `import defer * as a from "m"`; not behind `type`
        let star = k!(self, q + 1) == Star;
        if k == Ident && q == p + 1 && (star || is_name(k!(self, q + 1), ctx)) && self.is_word(q, if star { b"defer" } else { b"source" }) && (k!(self, q + 1) != KwFrom || k!(self, q + 2) == KwFrom) {
            set!(self, q, MOD);
            q += 1;
            k = k!(self, q);
            if !star && k!(self, q + 1) != KwFrom {
                return self.fail(q + 1);
            }
        }
        if k != String && k != StringCooked {
            // Whether `*` or `{` comes next: at the start or behind the comma after the default import.
            let mut more = true;
            if is_name(k, ctx) && !(k == KwFrom && matches!(k!(self, q + 1), String | StringCooked)) {
                set!(self, q, BIND);
                q += 1;
                more = k!(self, q) == Comma;
                if more {
                    set!(self, q, SEP);
                    xlink!(self, q, q + 1);
                    q += 1;
                }
            }
            if more {
                match k!(self, q) {
                    Star => {
                        set!(self, q, STAR);
                        if k!(self, q + 1) != KwAs || !is_name(k!(self, q + 2), ctx) {
                            return self.fail(q + 1);
                        }
                        set!(self, q + 1, AS);
                        set!(self, q + 2, BIND);
                        q += 3;
                    }
                    LBrace => q = self.specifiers(q, IMPORT_SPECS, ctx),
                    _ => return self.fail(q),
                }
            }
            if k!(self, q) != KwFrom {
                return self.fail(q);
            }
            set!(self, q, FROM);
            q += 1;
        }
        let e = self.source(q);
        xlink!(self, p, e);
        e
    }

    fn export(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, EXPORT);
        let mut q = p + 1;
        if self.ts && k!(self, q) == KwType && matches!(k!(self, q + 1), LBrace | Star) {
            set!(self, q, TYPE_ONLY);
            q += 1;
        }
        let e = match k!(self, q) {
            KwDefault => {
                set!(self, q, EXPORT_DEFAULT);
                let d = q + 1;
                self.nameless = d;
                match k!(self, d) {
                    KwFunction => self.function(d, d, FN_DECL, 0, ctx),
                    KwAsync if k!(self, d + 1) == KwFunction && !self.nl(d + 1) => {
                        set!(self, d, ASYNC);
                        self.function(d + 1, d, FN_DECL, AWAIT_CTX, ctx)
                    }
                    KwClass => self.class(d, CLASS_DECL, ctx),
                    At => self.stmt(d, ctx),
                    KwAbstract if k!(self, d + 1) == KwClass => self.stmt(d, ctx),
                    // Even if a line ends behind `interface`.
                    KwInterface => {
                        let e = self.ts_stmt(d, ctx);
                        if e != 0 { e } else { self.fail(d) }
                    }
                    _ => {
                        let e = self.expr(d, BP_COMMA, fresh(ctx));
                        self.semicolon(e)
                    }
                }
            }
            LBrace => {
                let e = self.specifiers(q, EXPORT_SPECS, ctx);
                if k!(self, e) == KwFrom {
                    set!(self, e, FROM);
                    self.source(e + 1)
                } else {
                    // Without `from` the first names are variables of this module.
                    for i in q + 1..e {
                        if matches!(get!(self, i), REF | SHORT) && !is_name(k!(self, i), ctx) {
                            return self.fail(i);
                        }
                    }
                    self.semicolon(e)
                }
            }
            Star => {
                set!(self, q, STAR);
                let mut e = q + 1;
                if k!(self, e) == KwAs {
                    if !Self::is_module_name(k!(self, e + 1)) {
                        return self.fail(e + 1);
                    }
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
            KwVar | KwConst | KwFunction | KwClass | At => self.stmt(q, ctx),
            // Declarations only, not the variables `let` and `async`.
            KwLet if IDENTISH[k!(self, q + 1) as usize] || matches!(k!(self, q + 1), LBracket | LBrace) => self.stmt(q, ctx),
            KwAsync if k!(self, q + 1) == KwFunction && !self.nl(q + 1) => self.stmt(q, ctx),
            _ if self.ts => self.ts_export(q, ctx),
            _ => return self.fail(q),
        };
        xlink!(self, p, e);
        e
    }
}

impl Rd<'_> {
    #[expect(dead_code)]
    fn is_module(&self) -> bool {
        self.module
    }
}
include!("rdt_types.rs");
