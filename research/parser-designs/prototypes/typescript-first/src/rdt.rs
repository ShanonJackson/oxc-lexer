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
/// In the middle of a conditional, where `(a): b => c` is an arrow function only if a `:` follows.
const TERN: u32 = 8;

#[inline(always)]
const fn fresh(ctx: u32) -> u32 {
    (ctx & !TERN) | IN
}

const BP_COMMA: u8 = 1;
const BP_ASSIGN: u8 = 2;
const BP_COND: u8 = 3;
const BP_COALESCE: u8 = 4;
const BP_AS: u8 = 10;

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
    t[PipePipe as usize] = BP_COALESCE;
    t[AmpAmp as usize] = 5;
    t[Pipe as usize] = 6;
    t[Caret as usize] = 7;
    t[Amp as usize] = 8;
    t[EqEq as usize] = 9;
    t[EqEqEq as usize] = 9;
    t[BangEq as usize] = 9;
    t[BangEqEq as usize] = 9;
    t[Lt as usize] = 10;
    t[Le as usize] = 10;
    t[Gt as usize] = 10;
    t[Ge as usize] = 10;
    t[KwIn as usize] = 10;
    t[KwInstanceof as usize] = 10;
    t[KwAs as usize] = BP_AS;
    t[KwSatisfies as usize] = BP_AS;
    t[LShift as usize] = 11;
    t[RShift as usize] = 11;
    t[URShift as usize] = 11;
    t[Plus as usize] = 12;
    t[Minus as usize] = 12;
    t[Star as usize] = 13;
    t[Slash as usize] = 13;
    t[Percent as usize] = 13;
    t[StarStar as usize] = 14;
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
    /// Position of a `{ a = 1 }` that is only legal if a pattern claims it.
    cover: u32,
    module: bool,
    ts: bool,
    _m: std::marker::PhantomData<&'a ()>,
}

const NO: u32 = u32::MAX;

pub fn parse(t: &Tape, out: &mut Out) -> Result<(), usize> {
    assert!(out.role.len() >= t.n + 8 && out.link.len() >= t.n + 8 && t.kinds.len() >= t.n + 8);
    let mut p = Rd {
        k: t.kinds.as_ptr(),
        role: out.role.as_mut_ptr(),
        link: out.link.as_mut_ptr(),
        spans: t.spans.as_ptr(),
        src: t.src.as_ptr(),
        n: t.n,
        err: NO,
        cover: NO,
        module: t.module,
        ts: t.ts,
        _m: std::marker::PhantomData,
    };
    let ctx = IN | if t.module { AWAIT_CTX } else { 0 };
    let mut i = 0;
    if t.kinds[0] == crate::kinds::Hashbang {
        out.role[0] = HASHBANG;
        i = 1;
    }
    while i < t.n {
        i = p.stmt(i, ctx);
        if p.cover != NO {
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
    let mut p = Rd {
        k: t.kinds.as_ptr(),
        role: out.role.as_mut_ptr(),
        link: out.link.as_mut_ptr(),
        spans: t.spans.as_ptr(),
        src: t.src.as_ptr(),
        n: t.n,
        err: NO,
        cover: NO,
        module: t.module,
        ts: t.ts,
        _m: std::marker::PhantomData,
    };
    let ctx = IN | if t.module { AWAIT_CTX } else { 0 };
    match t.kinds[i] {
        KwImport => p.import(i, ctx),
        KwExport => p.export(i, ctx),
        _ => p.target_pattern(i, ctx),
    };
    if p.err != NO { Err(p.err as usize) } else { Ok(()) }
}

macro_rules! k { ($s:expr, $i:expr) => { unsafe { *$s.k.add($i) } }; }
macro_rules! set { ($s:expr, $i:expr, $r:expr) => { unsafe { *$s.role.add($i) = $r } }; }
macro_rules! get { ($s:expr, $i:expr) => { unsafe { *$s.role.add($i) } }; }
macro_rules! link { ($s:expr, $i:expr, $e:expr) => { unsafe { *$s.link.add($i) = $e as u32 } }; }
/// A link that follows from others and that the lean tape leaves out.
macro_rules! xlink { ($s:expr, $i:expr, $e:expr) => { if !LEAN { link!($s, $i, $e) } }; }
/// This file is compiled twice: as `rd` and, writing the lean tape, as `rdl`.
pub(crate) const LEAN: bool = {
    let m = module_path!().as_bytes();
    m[m.len() - 1] == b'l'
};

impl Rd<'_> {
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
            return p;
        }
        self.fail(p)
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
                let q = self.var_decl(p, ctx);
                let q = self.semicolon(q);
                xlink!(self, p, q);
                q
            }
            KwLet => {
                let n = k!(self, p + 1);
                if IDENTISH[n as usize] || n == LBrace || n == LBracket {
                    let q = self.var_decl(p, ctx);
                    let q = self.semicolon(q);
                    xlink!(self, p, q);
                    return q;
                }
                self.ident_stmt(p, ctx)
            }
            KwIf => {
                set!(self, p, IF);
                let q = self.head(p + 1, ctx);
                let mut q = self.stmt(q, ctx);
                if k!(self, q) == KwElse {
                    set!(self, q, ELSE);
                    let e = self.stmt(q + 1, ctx);
                    xlink!(self, q, e);
                    q = e;
                }
                xlink!(self, p, q);
                q
            }
            KwReturn => {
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
                let q = self.stmt(q, ctx);
                xlink!(self, p, q);
                q
            }
            KwDo => {
                set!(self, p, DO);
                let q = self.stmt(p + 1, ctx);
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
                if IDENTISH[k!(self, q) as usize] && !self.nl(q) {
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
                let q = self.stmt(q, ctx);
                xlink!(self, p, q);
                q
            }
            KwDebugger => {
                set!(self, p, DEBUGGER);
                let q = self.semicolon(p + 1);
                xlink!(self, p, q);
                q
            }
            KwFunction => self.function(p, p, FN_DECL, 0, ctx),
            KwClass => self.class(p, CLASS_DECL, ctx),
            KwAsync => {
                if k!(self, p + 1) == KwFunction && !self.nl(p + 1) {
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
                self.import(p, ctx)
            }
            KwExport => self.export(p, ctx),
            KwUsing | KwAwait if self.ts && self.is_using(p) => {
                let v = p + (k0 == KwAwait) as usize;
                let q = self.using_decl(p, ctx);
                let q = self.semicolon(q);
                xlink!(self, v, q);
                q
            }
            KwYield | KwAwait | KwOf | KwFrom | KwAs | KwStatic | IdentEscaped | KwUsing => self.ident_stmt(p, ctx),
            KwEnum if self.ts => self.enum_decl(p, ctx),
            At => {
                let mut q = p;
                while k!(self, q) == At {
                    q = self.decorator(q, ctx);
                }
                if !matches!(k!(self, q), KwClass | KwExport | KwAbstract | KwDeclare) {
                    return self.fail(q);
                }
                self.stmt(q, ctx)
            }
            KwAbstract..=KwUnknown => {
                if k!(self, p + 1) == Colon {
                    return self.labeled(p, ctx);
                }
                let q = self.ts_stmt(p, ctx);
                if q != 0 { q } else { self.expr_stmt(p, ctx) }
            }
            _ => self.expr_stmt(p, ctx),
        }
    }

    fn ident_stmt(&mut self, p: usize, ctx: u32) -> usize {
        if k!(self, p + 1) == Colon {
            return self.labeled(p, ctx);
        }
        self.expr_stmt(p, ctx)
    }

    #[inline]
    fn expr_stmt(&mut self, p: usize, ctx: u32) -> usize {
        let q = self.expr(p, 0, fresh(ctx));
        self.semicolon(q)
    }

    fn labeled(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, LABEL);
        set!(self, p + 1, LABEL_COLON);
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
    fn var_decl(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, VAR);
        let mut q = p + 1;
        let mut sep = 0usize;
        loop {
            q = self.binding(q, ctx);
            if self.ts {
                if k!(self, q) == Bang {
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
        if k == Ident || IDENTISH[k as usize] {
            set!(self, p, BIND);
            return p + 1;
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
                if k == Ident {
                    set!(self, p, BIND);
                    p += 1;
                } else if closer == RParen && self.ts {
                    p = self.param(p, ctx);
                } else if k == Ellipsis {
                    set!(self, p, REST);
                    let q = self.binding(p + 1, ctx);
                    xlink!(self, p, q);
                    p = q;
                } else {
                    p = self.binding(p, ctx);
                }
                if closer == RParen && self.ts {
                    if k!(self, p) == Question {
                        set!(self, p, OPT);
                        p += 1;
                    }
                    if k!(self, p) == Colon {
                        p = self.annot(p, ctx);
                    }
                }
                if k!(self, p) == Eq {
                    set!(self, p, DEFAULT);
                    let q = self.expr(p + 1, BP_COMMA, fresh(ctx));
                    link!(self, p, q);
                    p = q;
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
        set!(self, open, OBJECT_BIND);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let k = k!(self, p);
            if k == RBrace {
                break;
            }
            if k == Ellipsis {
                set!(self, p, REST);
                let q = self.binding(p + 1, ctx);
                xlink!(self, p, q);
                p = q;
            } else {
                let colon;
                if k == LBracket {
                    colon = self.computed_key(p, ctx);
                } else {
                    if k!(self, p + 1) != Colon {
                        if !IDENTISH[k as usize] {
                            return self.fail(p);
                        }
                        set!(self, p, SHORT_BIND);
                        p += 1;
                        colon = 0;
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
                if k!(self, p) == Eq {
                    set!(self, p, DEFAULT);
                    let q = self.expr(p + 1, BP_COMMA, fresh(ctx));
                    link!(self, p, q);
                    p = q;
                }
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
        set!(self, p, COMPUTED);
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
        if k!(self, open) == KwAwait {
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
        }) || self.ts && matches!(k, KwUsing | KwAwait) && self.is_using(q) {
            let d = q + (k == KwAwait) as usize;
            q = if matches!(k, KwUsing | KwAwait) { self.using_decl(q, noin) } else { self.var_decl(q, noin) };
            xlink!(self, d, q);
            iter = matches!(k!(self, q), KwOf | KwIn);
        } else {
            let start = q;
            q = self.expr(q, 0, noin);
            let k = k!(self, q);
            if k == KwOf || k == KwIn {
                iter = true;
                self.to_target(start, q, ctx);
            }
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
        let q = self.stmt(q, ctx);
        xlink!(self, p, q);
        q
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
        let mut q = open + 1;
        loop {
            let c = q;
            match k!(self, q) {
                KwCase => {
                    set!(self, q, CASE);
                    q = self.expr(q + 1, 0, fresh(ctx));
                }
                KwDefault => {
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
        let mut inner = IN | asy;
        if k!(self, q) == Star {
            set!(self, q, FN_STAR);
            inner |= YIELD_CTX;
            q += 1;
        }
        let k = k!(self, q);
        if IDENTISH[k as usize] {
            set!(self, q, BIND);
            q += 1;
        }
        let q = self.params_and_body(q, inner, ctx, role == FN_DECL);
        xlink!(self, p, q);
        if anchor != p {
            xlink!(self, anchor, q);
        }
        q
    }

    /// `bodyless`: an overload, a declaration or an abstract method may end here.
    fn params_and_body(&mut self, mut open: usize, inner: u32, ctx: u32, bodyless: bool) -> usize {
        if self.ts && k!(self, open) == Lt {
            open = self.tparams(open, ctx);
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
        if k != LBrace && k != KwExtends && k != Lt && !(k == KwImplements && self.ts) {
            if !IDENTISH[k as usize] {
                return self.fail(q);
            }
            set!(self, q, BIND);
            q += 1;
        }
        if self.ts && k!(self, q) == Lt {
            q = self.tparams(q, ctx);
        }
        if k!(self, q) == KwExtends {
            set!(self, q, EXTENDS);
            let mut e = self.operand(q + 1, ctx);
            if self.ts && k!(self, e) == Lt {
                e = self.targs(e, ctx);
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
        matches!(k, LParen | Eq | Semi | RBrace | Comma | Colon | Eof | Question | Bang | Lt)
    }

    fn member(&mut self, p: usize, ctx: u32) -> usize {
        let mut q = p;
        let mut inner = IN;
        if self.ts && k!(self, p) != Ident {
            q = self.modifiers(q, ctx);
        }
        if k!(self, q) == KwStatic && !Self::ends_name(k!(self, q + 1)) {
            if k!(self, q + 1) == LBrace {
                set!(self, q, STATIC);
                let e = self.block(q + 1, STATIC_BLOCK, IN);
                xlink!(self, q, e);
                return e;
            }
            set!(self, q, STATIC);
            q += 1;
        }
        if k!(self, q) == KwAsync && !Self::ends_name(k!(self, q + 1)) && !self.nl(q + 1) {
            set!(self, q, ASYNC);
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
            return self.params_and_body(q, inner, ctx, true);
        }
        if self.ts {
            match k!(self, q) {
                Question => {
                    set!(self, q, OPT);
                    q += 1;
                }
                Bang => {
                    set!(self, q, DEFINITE);
                    q += 1;
                }
                _ => {}
            }
            match k!(self, q) {
                LParen | Lt => return self.params_and_body(q, inner, ctx, true),
                Colon => q = self.annot(q, ctx),
                _ => {}
            }
        }
        if k!(self, q) == Eq {
            set!(self, q, FIELD);
            let e = self.expr(q + 1, BP_COMMA, IN);
            link!(self, q, e);
            q = e;
        }
        self.semicolon(q)
    }

    /// Full Pratt loop. Operators binding tighter than `min` are consumed.
    fn expr(&mut self, start: usize, min: u8, ctx: u32) -> usize {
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
                        if k!(self, start + 1) == Arrow =>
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
        loop {
            let k = k!(self, p);
            let bp = BP[k as usize];
            if bp <= min {
                return p;
            }
            if bp > BP_COND {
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
                    continue;
                }
                set!(self, p, BIN);
                // `**` is right associative.
                let q = self.expr(p + 1, if bp == 14 { 13 } else { bp }, ctx);
                link!(self, p, q);
                p = q;
            } else if bp == BP_ASSIGN {
                if p != lhs_end {
                    return self.fail(p);
                }
                if k == Eq {
                    self.to_target(start, p, ctx);
                } else {
                    self.check_simple_target(start, p);
                }
                set!(self, p, ASSIGN);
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
            } else {
                return self.after_assign(p, min, ctx);
            }
        }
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
            } else if !matches!(k, RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | KwOf | TemplateMiddle | TemplateTail | TemplateMiddleCooked | TemplateTailCooked) {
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
        let inner = (ctx & (IN | YIELD_CTX | TERN)) | asy | if asy == 0 { ctx & AWAIT_CTX } else { 0 };
        let q = if k!(self, p + 1) == LBrace {
            self.block(p + 1, FNBODY, fresh(inner) & !YIELD_CTX)
        } else {
            self.expr(p + 1, BP_COMMA, inner)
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
        let cover = self.cover;
        self.cover = NO;
        let q = self.expr(p + 1, 0, fresh(ctx));
        // A trailing comma, a rest element or a type is only legal before `=>`.
        if k!(self, q) == Comma || k!(self, q) == Ellipsis || self.ts && self.param_mark(q) {
            self.cover = cover;
            self.err = NO;
            return self.arrow_params(p, ctx, 0, p);
        }
        let q = self.close(p, q, RParen);
        if k!(self, q) == Arrow {
            self.cover = cover;
            return self.arrow_params(p, ctx, 0, p);
        }
        if self.ts && k!(self, q) == Colon && self.err == NO && self.may_return(p, q, ctx) {
            let mine = self.cover;
            self.cover = cover;
            let e = self.try_returns(p, ctx, 0, p);
            if e != 0 {
                return e;
            }
            // Read once more as what it was.
            self.cover = NO;
            set!(self, p, GROUP);
            let q = self.expr(p + 1, 0, fresh(ctx));
            self.close(p, q, RParen);
            self.cover = mine;
        }
        if cover != NO {
            self.cover = cover;
        }
        q
    }

    /// Reads (again) `( params ) => body` from `(`.
    #[inline(never)]
    fn arrow_params(&mut self, p: usize, ctx: u32, asy: u32, anchor: usize) -> usize {
        set!(self, p, ARROW_PARAMS);
        let inner = (ctx & (YIELD_CTX | AWAIT_CTX)) | IN | asy;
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
            if IDENTISH[k1 as usize] && k!(self, p + 2) == Arrow {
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
                let cover = self.cover;
                self.cover = NO;
                let err = self.err;
                let mut q = self.args(p + 1, ctx);
                if self.ts && err == NO && (self.err != NO || k!(self, q) == Colon) {
                    // `async (a: T) =>`, `async (a): T =>`
                    let at = self.err;
                    self.err = NO;
                    let mine = self.cover;
                    self.cover = cover;
                    set!(self, p, ASYNC);
                    let e = self.try_returns(p + 1, ctx, AWAIT_CTX, p);
                    if e != 0 {
                        return e;
                    }
                    if at != NO {
                        return self.fail(at as usize);
                    }
                    self.cover = NO;
                    set!(self, p, REF);
                    set!(self, p + 1, CALL);
                    q = self.args(p + 1, ctx);
                    self.cover = mine;
                }
                if k!(self, q) == Arrow {
                    self.cover = cover;
                    set!(self, p, ASYNC);
                    return self.arrow_params(p + 1, ctx, AWAIT_CTX, p);
                }
                if cover != NO {
                    self.cover = cover;
                }
                return q;
            }
        }
        set!(self, p, REF);
        p + 1
    }

    /// Prefix operators, a primary expression and its postfix chain.
    fn operand(&mut self, p: usize, ctx: u32) -> usize {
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
                self.check_simple_target(p + 1, q);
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
                if !matches!(k!(self, p + 1), Dot | LParen | LBracket) {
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
                    p + 1
                } else if k!(self, p + 1) == Dot {
                    set!(self, p, META);
                    set!(self, p + 1, DOT);
                    set!(self, p + 2, NAME);
                    p + 3
                } else {
                    return self.fail(p);
                }
            }
            PrivateIdent | PrivateIdentEscaped => {
                set!(self, p, NAME);
                if k!(self, p + 1) != KwIn {
                    return self.fail(p + 1);
                }
                return p + 1;
            }
            KwLet | KwStatic | KwOf | KwFrom | KwAs | KwUsing | KwAbstract..=KwUnknown => {
                set!(self, p, REF);
                p + 1
            }
            JsxLt => return self.jsx(p, ctx),
            Lt if self.ts => {
                set!(self, p, TASSERT);
                let q = self.ty(p + 1, ctx);
                let q = self.close(p, q, Gt);
                return self.operand(q, ctx);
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
                    let k = k!(self, p + 1);
                    if k == LParen || k == LBracket || k == Lt && self.ts {
                        p += 1;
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
                    if !matches!(get!(self, p - 1), REF | NAME | CLOSE | NONNULL) {
                        return self.fail(p);
                    }
                    set!(self, p, POSTFIX);
                    return p + 1;
                }
                TemplateNoSub | TemplateNoSubCooked => {
                    set!(self, p, TAGGED);
                    p += 1;
                }
                TemplateHead | TemplateHeadCooked => p = self.template(p, TAG_HEAD, ctx),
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
        if IDENTISH[k as usize] {
            if k1 == Comma || k1 == RBrace {
                set!(self, p, SHORT);
                return p + 1;
            }
            if k1 == Eq {
                set!(self, p, SHORT);
                set!(self, p + 1, DEFAULT);
                self.cover = self.cover.min(p as u32 + 1);
                let q = self.expr(p + 2, BP_COMMA, ctx);
                link!(self, p + 1, q);
                return q;
            }
        }
        let mut q = p;
        let mut inner = IN;
        if k == KwAsync && !Self::ends_name(k1) && !self.nl(q + 1) {
            set!(self, q, ASYNC);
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
            q = self.computed_key(q, ctx);
        } else if self.is_key(k) {
            set!(self, q, KEY);
            q += 1;
        } else {
            return self.fail(q);
        }
        if k!(self, q) == Colon {
            set!(self, q, PROP_COLON);
            let e = self.expr(q + 1, BP_COMMA, ctx);
            xlink!(self, q, e);
            return e;
        }
        self.params_and_body(q, inner, ctx, false)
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
        if k!(self, p + 1) == Dot {
            set!(self, p, META);
            set!(self, p + 1, DOT);
            set!(self, p + 2, NAME);
            return p + 3;
        }
        set!(self, p, NEW);
        let c = p + 1;
        let k = k!(self, c);
        let mut q = match k {
            Ident | IdentEscaped | KwLet | KwStatic | KwAsync | KwAwait | KwOf | KwFrom | KwAs | KwUsing | KwAbstract..=KwUnknown => {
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
            LBracket => self.array(c, ctx),
            LBrace => self.object(c, ctx),
            KwSuper => {
                set!(self, c, SUPER);
                c + 1
            }
            KwImport if k!(self, c + 1) == Dot => {
                set!(self, c, META);
                set!(self, c + 1, DOT);
                set!(self, c + 2, NAME);
                c + 3
            }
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
                _ => break,
            }
        }
        xlink!(self, p, q);
        q
    }

    /// The left side of `=` or of a for-in/of head: patterns are read again as targets.
    #[inline]
    fn to_target(&mut self, start: usize, end: usize, ctx: u32) {
        let last = get!(self, end - 1);
        if last == NAME || (last == REF && end == start + 1) {
            return;
        }
        self.to_target_slow(start, end, ctx);
    }

    #[inline(never)]
    fn to_target_slow(&mut self, start: usize, end: usize, ctx: u32) {
        let k = k!(self, start);
        if (k == LBracket || k == LBrace) && unsafe { *self.link.add(start) } as usize == end - 1 {
            let cover = self.cover;
            self.cover = NO;
            let q = self.target_pattern(start, ctx);
            self.cover = if cover != NO && (cover as usize) < start { cover } else { NO };
            if q != end {
                self.fail(end);
            }
            return;
        }
        self.check_simple_target(start, end);
    }

    /// An identifier, a member expression, or either in parentheses.
    fn check_simple_target(&mut self, start: usize, end: usize) {
        let k0 = k!(self, start);
        let last = get!(self, end - 1);
        if last == NONNULL && end > start + 1 {
            return self.check_simple_target(start, end - 1);
        }
        if end == start + 1 {
            if last != REF {
                self.fail(start);
            }
            return;
        }
        // `(a as T) = b`, `<T>a = b`: what stands before the type is not looked at.
        if self.ts && self.cast(start, end) {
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
        if last == CLOSE {
            let open = unsafe { *self.link.add(end - 1) } as usize;
            if get!(self, open) == INDEX {
                return;
            }
            if open == start && k0 == LParen {
                self.check_simple_target(start + 1, end - 1);
                return;
            }
            // Sloppy mode web reality: `f() = 1` is an early ReferenceError, oxc rejects it.
        }
        self.fail(start);
    }

    fn target(&mut self, p: usize, ctx: u32) -> usize {
        let k = k!(self, p);
        if k == LBracket || k == LBrace {
            let q = self.operand(p, ctx);
            if unsafe { *self.link.add(p) } as usize == q - 1 {
                return self.target_pattern(p, ctx);
            }
            self.check_simple_target(p, q);
            return q;
        }
        let q = self.operand(p, ctx);
        self.check_simple_target(p, q);
        q
    }

    fn target_pattern(&mut self, open: usize, ctx: u32) -> usize {
        let array = k!(self, open) == LBracket;
        let closer = if array { RBracket } else { RBrace };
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
                    set!(self, p, KEY);
                    colon = p + 1;
                } else {
                    if !IDENTISH[k as usize] {
                        return self.fail(p);
                    }
                    set!(self, p, SHORT);
                    p += 1;
                    colon = 0;
                }
                if colon != 0 {
                    if k!(self, colon) != Colon {
                        return self.fail(colon);
                    }
                    set!(self, colon, PROP_COLON);
                    p = self.target(colon + 1, ctx);
                }
                if k!(self, p) == Eq {
                    set!(self, p, DEFAULT);
                    let q = self.expr(p + 1, BP_COMMA, ctx);
                    link!(self, p, q);
                    p = q;
                }
                if colon != 0 {
                    xlink!(self, colon, p);
                }
            }
            if array && k!(self, p) == Eq {
                set!(self, p, DEFAULT);
                let q = self.expr(p + 1, BP_COMMA, ctx);
                link!(self, p, q);
                p = q;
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

    fn specifiers(&mut self, open: usize, role: u8) -> usize {
        set!(self, open, role);
        let import = role == IMPORT_SPECS;
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let k = k!(self, p);
            if k == RBrace {
                break;
            }
            if !(NAMEISH[k as usize] || k == String || k == StringCooked) {
                return self.fail(p);
            }
            if k == KwType && self.type_only_name(p) {
                set!(self, p, TYPE_ONLY);
                p += 1;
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
            set!(self, p, WITH);
            let open = p + 1;
            set!(self, open, ATTRS);
            let mut q = open + 1;
            let mut sep = 0usize;
            loop {
                if k!(self, q) == RBrace {
                    break;
                }
                if !self.is_key(k!(self, q)) || k!(self, q + 1) != Colon {
                    return self.fail(q);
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
        }
        p
    }

    fn import(&mut self, p: usize, _ctx: u32) -> usize {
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
                let e = self.import_equals(q, _ctx);
                xlink!(self, p, e);
                return e;
            }
        }
        let k = k!(self, q);
        if k != String && k != StringCooked {
            if IDENTISH[k as usize] && !(k == KwFrom && matches!(k!(self, q + 1), String | StringCooked)) {
                set!(self, q, BIND);
                q += 1;
                if k!(self, q) == Comma {
                    set!(self, q, SEP);
                    xlink!(self, q, q + 1);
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
                match k!(self, d) {
                    KwFunction => self.function(d, d, FN_DECL, 0, ctx),
                    KwAsync if k!(self, d + 1) == KwFunction && !self.nl(d + 1) => {
                        set!(self, d, ASYNC);
                        self.function(d + 1, d, FN_DECL, AWAIT_CTX, ctx)
                    }
                    KwClass => self.class(d, CLASS_DECL, ctx),
                    At => self.stmt(d, ctx),
                    KwAbstract if k!(self, d + 1) == KwClass => self.stmt(d, ctx),
                    KwInterface if IDENTISH[k!(self, d + 1) as usize] => self.stmt(d, ctx),
                    _ => {
                        let e = self.expr(d, BP_COMMA, fresh(ctx));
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
            KwVar | KwLet | KwConst | KwFunction | KwClass | KwAsync => self.stmt(q, ctx),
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
