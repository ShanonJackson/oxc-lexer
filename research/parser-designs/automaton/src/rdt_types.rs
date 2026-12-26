// Types, TypeScript declarations and JSX for rdt.rs.

/// Kinds that are a whole type by themselves or a name that may be qualified.
static TYPE_NAME: [bool; 256] = {
    let mut t = IDENTISH;
    t[KwVoid as usize] = true;
    t[KwConst as usize] = true;
    t[KwKeyof as usize] = false;
    t[KwUnique as usize] = false;
    t[KwReadonly as usize] = false;
    t[KwInfer as usize] = false;
    t[KwAsserts as usize] = false;
    t
};
/// Kinds that end a type of one token.
static TYPE_END: [bool; 256] = {
    let mut t = [false; 256];
    let on = [Comma, RParen, Semi, Eq, Gt, LBrace, RBrace, RBracket, Arrow, Colon, Question, Eof];
    let mut i = 0;
    while i < on.len() {
        t[on[i] as usize] = true;
        i += 1;
    }
    t
};
/// Kinds a type can begin with.
static TYPE_START: [bool; 256] = {
    let mut t = IDENTISH;
    let on = [
        KwVoid, KwConst, KwNull, KwTrue, KwFalse, KwThis, KwTypeof, KwNew, KwImport, LBrace, LBracket, LParen, Lt, Pipe, Amp, Minus, String,
        StringCooked, Number, BigInt, Decimal, Float, Binary, Octal, Hex, TemplateNoSub, TemplateNoSubCooked, TemplateHead, TemplateHeadCooked,
    ];
    let mut i = 0;
    while i < on.len() {
        t[on[i] as usize] = true;
        i += 1;
    }
    t
};

const ARROW_BIT: usize = 1 << 63;

impl Rd<'_> {
    /// `: T`
    #[inline]
    fn annot(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, ANNOT);
        let q = self.ty(p + 1, ctx);
        link!(self, p, q);
        q
    }
    /// `: T` behind parameters, where T may be a predicate.
    #[inline]
    fn returns(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, ANNOT);
        let q = self.return_type(p + 1, ctx);
        link!(self, p, q);
        q
    }
    fn return_type(&mut self, p: usize, ctx: u32) -> usize {
        let (k, n) = (k!(self, p), k!(self, p + 1));
        if n == KwIs && (IDENTISH[k as usize] || k == KwThis) && !self.nl(p + 1) {
            set!(self, p, if k == KwThis { THIS } else { REF });
            set!(self, p + 1, TIS);
            let e = self.ty(p + 2, ctx);
            link!(self, p + 1, e);
            return e;
        }
        if k == KwAsserts && (IDENTISH[n as usize] || n == KwThis) && !self.nl(p + 1) {
            set!(self, p, TASSERTS);
            set!(self, p + 1, if n == KwThis { THIS } else { REF });
            if k!(self, p + 2) == KwIs {
                set!(self, p + 2, TIS);
                let e = self.ty(p + 3, ctx);
                link!(self, p + 2, e);
                return e;
            }
            return p + 2;
        }
        self.ty(p, ctx)
    }

    #[inline]
    fn ty(&mut self, p: usize, ctx: u32) -> usize {
        if TYPE_NAME[k!(self, p) as usize] && TYPE_END[k!(self, p + 1) as usize] {
            set!(self, p, TREF);
            return p + 1;
        }
        self.ty_full(p, ctx, true)
    }

    /// `cond`: a conditional type may stand here without parentheses.
    fn ty_full(&mut self, p: usize, ctx: u32, cond: bool) -> usize {
        if self.full() {
            return self.fail(p);
        }
        match k!(self, p) {
            LParen if self.is_fn_type(p, ctx) => return self.fn_type(p, ctx),
            Lt => {
                let q = self.tparams(p, ctx, T_CONST);
                return self.fn_type(q, ctx);
            }
            KwNew => return self.ctor_type(p, ctx),
            KwAbstract if k!(self, p + 1) == KwNew => {
                set!(self, p, MOD);
                return self.ctor_type(p + 1, ctx);
            }
            _ => {}
        }
        // Unions of intersections
        let mut q = p;
        if k!(self, q) == Pipe {
            set!(self, q, TLEAD);
            q += 1;
        }
        q = self.intersection(q, ctx, cond);
        while k!(self, q) == Pipe {
            set!(self, q, TUNION);
            let e = self.intersection(q + 1, ctx, cond);
            link!(self, q, e);
            q = e;
        }
        if cond && k!(self, q) == KwExtends && !self.nl(q) {
            set!(self, q, TEXTENDS);
            let e = self.ty_full(q + 1, ctx, false);
            if k!(self, e) != Question {
                return self.fail(e);
            }
            link!(self, q, e);
            set!(self, e, TCOND_Q);
            let c = self.ty(e + 1, ctx);
            if k!(self, c) != Colon {
                return self.fail(c);
            }
            link!(self, e, c);
            set!(self, c, TCOND_C);
            q = self.ty(c + 1, ctx);
            link!(self, c, q);
        }
        q
    }

    #[inline]
    fn intersection(&mut self, p: usize, ctx: u32, cond: bool) -> usize {
        let mut q = p;
        if k!(self, q) == Amp {
            set!(self, q, TLEAD);
            q += 1;
        }
        q = self.type_operator(q, ctx, cond);
        while k!(self, q) == Amp {
            set!(self, q, TINTER);
            let e = self.type_operator(q + 1, ctx, cond);
            link!(self, q, e);
            q = e;
        }
        q
    }

    fn type_operator(&mut self, p: usize, ctx: u32, cond: bool) -> usize {
        match k!(self, p) {
            KwKeyof | KwUnique | KwReadonly => {
                set!(self, p, TOP);
                let e = self.type_operator(p + 1, ctx, cond);
                xlink!(self, p, e);
                e
            }
            KwInfer => {
                set!(self, p, TINFER);
                let q = self.named(p + 1, BIND);
                if k!(self, q) == KwExtends && self.err == NO && !(cond && self.in_vain(q, ctx | INFERRED)) {
                    // A constraint, unless `?` shows that this is the condition around it.
                    let before = (self.covers, self.known);
                    set!(self, q, TBOUND);
                    let e = self.ty_full(q + 1, ctx, false);
                    if !cond || self.err == NO && k!(self, e) != Question {
                        link!(self, q, e);
                        return e;
                    }
                    let end = if self.err == NO { e } else { self.err as usize };
                    self.give_up(q, before);
                    self.failed(q, end, ctx | INFERRED);
                }
                q
            }
            _ => self.type_primary(p, ctx),
        }
    }

    /// `( )`, `( ...`, `(a :`, `(a ,`, `(a ?`, `(a = `, `(a) =>`, and the same behind a pattern.
    fn is_fn_type(&mut self, p: usize, ctx: u32) -> bool {
        let k = k!(self, p + 1);
        let mut q = p + 2;
        match k {
            RParen | Ellipsis => return true,
            LBrace | LBracket => {
                if self.in_vain(p, ctx | PATTERN) || self.in_vain(p, ctx | NO_PATTERN) {
                    return self.in_vain(p, ctx | PATTERN);
                }
                let mut depth = 1;
                while depth > 0 {
                    match k!(self, q) {
                        LBrace | LBracket | LParen => depth += 1,
                        RBrace | RBracket | RParen => depth -= 1,
                        Eof => return false,
                        _ => {}
                    }
                    q += 1;
                }
            }
            k if IDENTISH[k as usize] || k == KwThis => {}
            _ => return false,
        }
        let yes = match k!(self, q) {
            Colon | Comma | Question | Eq => true,
            RParen if k!(self, q + 1) == Arrow => {
                if q == p + 2 || self.err != NO {
                    return true;
                }
                // `(a): ({ b: c; d: e }) => f`: the braces have to be a pattern.
                let before = (self.covers, self.known);
                let e = self.binding(p + 1, fresh(ctx));
                let fine = self.err == NO && e == q;
                self.give_up(p + 1, before);
                fine
            }
            _ => false,
        };
        if q > p + 2 && self.err == NO {
            self.failed(p, q, ctx | if yes { PATTERN } else { NO_PATTERN });
        }
        yes
    }

    /// `(params) => T` from the parenthesis on.
    fn fn_type(&mut self, p: usize, ctx: u32) -> usize {
        if k!(self, p) != LParen {
            return self.fail(p);
        }
        set!(self, p, TFNPARAMS);
        let q = self.binding_list(p, RParen, fresh(ctx));
        if k!(self, q) != Arrow {
            return self.fail(q);
        }
        set!(self, q, TARROW);
        let e = self.return_type(q + 1, ctx);
        link!(self, q, e);
        e
    }
    fn ctor_type(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, TNEW);
        let mut q = p + 1;
        if k!(self, q) == Lt {
            q = self.tparams(q, ctx, T_CONST);
        }
        self.fn_type(q, ctx)
    }

    /// `.b.c` and type arguments behind a name.
    #[inline]
    fn qualified(&mut self, mut q: usize, ctx: u32) -> usize {
        while k!(self, q) == Dot {
            set!(self, q, DOT);
            if !NAMEISH[k!(self, q + 1) as usize] {
                return self.fail(q + 1);
            }
            set!(self, q + 1, NAME);
            q += 2;
        }
        if k!(self, q) == Lt && !self.nl(q) {
            return self.targs(q, ctx);
        }
        q
    }

    fn type_primary(&mut self, p: usize, ctx: u32) -> usize {
        let k = k!(self, p);
        let mut q = if TYPE_NAME[k as usize] {
            set!(self, p, TREF);
            // `a as number < b` compares; `number.a` is a name, `void.a` is not.
            if crate::kinds::WORD_TYPE[k as usize] && (k!(self, p + 1) != Dot || k == KwVoid) { p + 1 } else { self.qualified(p + 1, ctx) }
        } else {
            match k {
                String | StringCooked | Number | Decimal | Float | Binary | Octal | Hex | BigInt | KwNull | KwTrue | KwFalse | TemplateNoSub
                | TemplateNoSubCooked => {
                    set!(self, p, LIT);
                    p + 1
                }
                KwThis => {
                    set!(self, p, THIS);
                    p + 1
                }
                LBrace => {
                    if self.is_mapped(p) {
                        self.mapped(p, ctx)
                    } else {
                        self.members(p, TOBJECT, ctx)
                    }
                }
                LBracket => self.tuple(p, ctx),
                LParen => {
                    set!(self, p, TGROUP);
                    let q = self.ty(p + 1, ctx);
                    self.close(p, q, RParen)
                }
                KwTypeof => {
                    set!(self, p, TQUERY);
                    let n = k!(self, p + 1);
                    if n == KwImport {
                        self.import_type(p + 1, ctx)
                    } else {
                        if !(IDENTISH[n as usize] || n == KwThis) {
                            return self.fail(p + 1);
                        }
                        set!(self, p + 1, if n == KwThis { THIS } else { REF });
                        self.qualified(p + 2, ctx)
                    }
                }
                KwImport => self.import_type(p, ctx),
                KwAsserts => {
                    // A predicate, which is no type but where a function returns.
                    let n = k!(self, p + 1);
                    if (IDENTISH[n as usize] || n == KwThis) && !self.nl(p + 1) {
                        return self.fail(p + 1);
                    }
                    set!(self, p, TREF);
                    self.qualified(p + 1, ctx)
                }
                Minus if matches!(k!(self, p + 1), Number | BigInt | Decimal | Float | Binary | Octal | Hex) => {
                    set!(self, p, UNARY);
                    set!(self, p + 1, LIT);
                    link!(self, p, p + 2);
                    p + 2
                }
                TemplateHead | TemplateHeadCooked => self.template_type(p, ctx),
                _ => return self.fail(p),
            }
        };
        while k!(self, q) == LBracket && !self.nl(q) {
            if k!(self, q + 1) == RBracket {
                set!(self, q, TINDEX);
                q = self.close(q, q + 1, RBracket);
            } else {
                set!(self, q, TINDEX);
                let e = self.ty(q + 1, ctx);
                q = self.close(q, e, RBracket);
            }
        }
        q
    }

    fn template_type(&mut self, head: usize, ctx: u32) -> usize {
        set!(self, head, TPL_HEAD);
        let mut part = head;
        let mut p = head;
        loop {
            p = self.ty(p + 1, ctx);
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

    /// `import("a", { with: {} }).b<C>`
    fn import_type(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, TIMPORT);
        if k!(self, p + 1) != LParen || !matches!(k!(self, p + 2), String | StringCooked) {
            return self.fail(p + 1);
        }
        set!(self, p + 1, CALL);
        set!(self, p + 2, LIT);
        let mut q = p + 3;
        if k!(self, q) == Comma {
            set!(self, q, SEP);
            let sep = q;
            q += 1;
            if k!(self, q) == LBrace {
                q = self.object(q, fresh(ctx));
                xlink!(self, sep, q);
                if k!(self, q) == Comma {
                    set!(self, q, SEP);
                    q += 1;
                    xlink!(self, q - 1, q);
                }
            } else {
                xlink!(self, sep, q);
            }
        }
        let q = self.close(p + 1, q, RParen);
        self.qualified(q, ctx)
    }

    fn tuple(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, TTUPLE);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            if k!(self, p) == RBracket {
                break;
            }
            let rest = p;
            if k!(self, p) == Ellipsis {
                set!(self, p, REST);
                p += 1;
            }
            let label = NAMEISH[k!(self, p) as usize];
            if label && k!(self, p + 1) == Colon {
                set!(self, p, KEY);
                p = self.annot(p + 1, ctx);
            } else if label && k!(self, p + 1) == Question && k!(self, p + 2) == Colon {
                set!(self, p, KEY);
                set!(self, p + 1, OPT);
                p = self.annot(p + 2, ctx);
            } else {
                p = self.ty(p, ctx);
                // `infer a?` is no type.
                if k!(self, p) == Question && !self.nl(p) && get!(self, p - 2) != TINFER {
                    set!(self, p, OPT);
                    p += 1;
                }
            }
            if k!(self, rest) == Ellipsis {
                xlink!(self, rest, p);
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

    #[inline]
    fn targs(&mut self, open: usize, ctx: u32) -> usize {
        self.targs_of::<false>(open, ctx)
    }
    /// `EXPR`: behind an operand, where `await` and `yield` can be operators.
    fn targs_of<const EXPR: bool>(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, TARGS);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            if EXPR && matches!(k!(self, p), KwAwait | KwYield) && !is_name(k!(self, p), ctx) {
                return self.fail(p);
            }
            p = self.ty(p, ctx);
            if sep != 0 {
                xlink!(self, sep, p);
            }
            if k!(self, p) != Comma {
                break;
            }
            set!(self, p, SEP);
            sep = p;
            p += 1;
            if k!(self, p) == Gt {
                xlink!(self, sep, p);
                break;
            }
        }
        self.close(open, p, Gt)
    }

    /// Type arguments behind an operand, or 0 for a comparison.
    fn try_targs(&mut self, p: usize, ctx: u32) -> usize {
        if self.err != NO || !TYPE_START[k!(self, p + 1) as usize] || self.in_vain(p, ctx) {
            return 0;
        }
        let before = (self.covers, self.known);
        let q = self.targs_of::<true>(p, ctx);
        if self.err == NO && self.follows_targs(q) {
            // `a<b>` has no members.
            let k = k!(self, q);
            if k == Dot || k == OptionalChain && !matches!(k!(self, q + 1), LParen | LBracket | Lt) {
                return self.fail(q);
            }
            return q;
        }
        let end = if self.err == NO { q } else { self.err as usize };
        self.give_up(p, before);
        self.failed(p, end, ctx);
        0
    }
    fn follows_targs(&self, q: usize) -> bool {
        match k!(self, q) {
            LParen | TemplateNoSub | TemplateNoSubCooked | TemplateHead | TemplateHeadCooked => true,
            Lt | JsxLt | Gt | Ge | RShift | RShiftEq | URShift | URShiftEq | Plus | Minus => false,
            KwIn | KwInstanceof | KwAs | KwSatisfies | Slash => true,
            LBrace | LBracket | Number | BigInt | Decimal | Float | Binary | Octal | Hex | String | StringCooked | RegExp | Bang | Tilde | PlusPlus
            | MinusMinus | PrivateIdent | PrivateIdentEscaped | At => self.nl(q),
            k if k == Ident || k == IdentEscaped || k >= KwBreak => {
                // Keywords that cannot start an expression end it.
                matches!(k, KwExtends | KwCase | KwCatch | KwDefault | KwElse | KwFinally) || self.nl(q)
            }
            _ => true,
        }
    }

    /// `allowed`: `const` belongs to classes and functions, `in` and `out` to classes, interfaces and aliases.
    fn tparams(&mut self, open: usize, ctx: u32, allowed: u8) -> usize {
        set!(self, open, TPARAMS);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let mut k = k!(self, p);
            if k == Gt {
                break;
            }
            let mut left = allowed;
            loop {
                let bit = match k {
                    _ if self.nl(p + 1) => break,
                    KwConst => T_CONST,
                    KwIn => T_IN,
                    KwOut if IDENTISH[k!(self, p + 1) as usize] || k!(self, p + 1) == KwIn => T_OUT,
                    _ => break,
                };
                if left & bit == 0 {
                    return self.fail(p);
                }
                left ^= bit;
                set!(self, p, MOD);
                p += 1;
                k = k!(self, p);
            }
            if !IDENTISH[k as usize] {
                return self.fail(p);
            }
            set!(self, p, BIND);
            p += 1;
            if k!(self, p) == KwExtends {
                set!(self, p, TCONSTRAINT);
                let e = self.ty(p + 1, ctx);
                link!(self, p, e);
                p = e;
            }
            if k!(self, p) == Eq {
                set!(self, p, TDEFAULT);
                let e = self.ty(p + 1, ctx);
                link!(self, p, e);
                p = e;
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
        self.close(open, p, Gt)
    }

    // ---- members of types

    fn is_mapped(&self, open: usize) -> bool {
        let mut q = open + 1;
        if matches!(k!(self, q), Plus | Minus) {
            return k!(self, q + 1) == KwReadonly;
        }
        q += (k!(self, q) == KwReadonly) as usize;
        k!(self, q) == LBracket && IDENTISH[k!(self, q + 1) as usize] && k!(self, q + 2) == KwIn
    }

    /// `{ -readonly [K in T as U]-?: V; }`
    fn mapped(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, TOBJECT);
        let mut q = open + 1;
        if matches!(k!(self, q), Plus | Minus) {
            set!(self, q, MOD);
            q += 1;
        }
        if k!(self, q) == KwReadonly {
            set!(self, q, MOD);
            q += 1;
        }
        if k!(self, q) != LBracket || !IDENTISH[k!(self, q + 1) as usize] || k!(self, q + 2) != KwIn {
            return self.fail(q);
        }
        let key = q;
        set!(self, key, MAPKEY);
        set!(self, q + 1, BIND);
        set!(self, q + 2, MAP_IN);
        let mut e = self.ty(q + 3, ctx);
        link!(self, q + 2, e);
        if k!(self, e) == KwAs {
            set!(self, e, MAP_AS);
            let z = self.ty(e + 1, ctx);
            link!(self, e, z);
            e = z;
        }
        q = self.close(key, e, RBracket);
        if matches!(k!(self, q), Plus | Minus) {
            if k!(self, q + 1) != Question {
                return self.fail(q);
            }
            set!(self, q, MOD);
            q += 1;
        }
        if k!(self, q) == Question {
            set!(self, q, OPT);
            q += 1;
        }
        if k!(self, q) == Colon {
            q = self.annot(q, ctx);
        }
        if k!(self, q) == Semi {
            set!(self, q, SEMI);
            q += 1;
        }
        self.close(open, q, RBrace)
    }

    fn members(&mut self, open: usize, role: u8, ctx: u32) -> usize {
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
            p = self.type_member(p, ctx);
            match k!(self, p) {
                Semi | Comma => {
                    set!(self, p, SEMI);
                    p += 1;
                }
                RBrace => {}
                _ => {
                    if !self.nl(p) {
                        return self.fail(p);
                    }
                    self.mark(p);
                }
            }
        }
        self.close(open, p, RBrace)
    }

    fn type_member(&mut self, p: usize, ctx: u32) -> usize {
        let mut q = p;
        let k = k!(self, q);
        let n = k!(self, q + 1);
        if n == Colon && self.is_key(k) {
            set!(self, q, KEY);
            return self.annot(q + 1, ctx);
        }
        if k == LParen || k == Lt {
            return self.signature(q, ctx);
        }
        if k == KwNew && (n == LParen || n == Lt) {
            set!(self, q, TNEW);
            return self.signature(q + 1, ctx);
        }
        while k!(self, q) == KwReadonly && !Self::ends_name(k!(self, q + 1)) && !self.nl(q + 1) {
            set!(self, q, MOD);
            q += 1;
        }
        let mut accessor = false;
        if k!(self, q) == Ident && !Self::ends_name(k!(self, q + 1)) {
            if self.is_text(q, b"get") {
                set!(self, q, GET);
                accessor = true;
            } else if self.is_text(q, b"set") {
                set!(self, q, SET);
                accessor = true;
            }
            q += accessor as usize;
        }
        let k = k!(self, q);
        if k == LBracket {
            if k!(self, q + 2) == Colon && IDENTISH[k!(self, q + 1) as usize] {
                return self.index_signature(q, ctx);
            }
            q = self.computed_key(q, ctx);
        } else if self.is_key(k) {
            set!(self, q, KEY);
            q += 1;
        } else {
            return self.fail(q);
        }
        if k!(self, q) == Question && !accessor {
            set!(self, q, OPT);
            q += 1;
        }
        match k!(self, q) {
            LParen | Lt => self.signature(q, ctx),
            _ if accessor => self.fail(q),
            Colon => self.annot(q, ctx),
            _ => q,
        }
    }
    /// `<T>(a: B): C`
    fn signature(&mut self, mut q: usize, ctx: u32) -> usize {
        if k!(self, q) == Lt {
            q = self.tparams(q, ctx, T_CONST);
        }
        if k!(self, q) != LParen {
            return self.fail(q);
        }
        set!(self, q, PARAMS);
        let e = self.binding_list(q, RParen, fresh(ctx));
        if k!(self, e) == Colon { self.returns(e, ctx) } else { e }
    }
    /// `[key: T]: U`
    fn index_signature(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, INDEXSIG);
        self.named(open + 1, BIND);
        let q = self.annot(open + 2, ctx);
        let q = self.close(open, q, RBracket);
        if k!(self, q) == Colon { self.annot(q, ctx) } else { q }
    }

    // ---- what declarations gain

    /// A parameter that does not start with a plain name, up to `?`, `:` or `=`; and whether it takes the rest.
    fn param(&mut self, mut p: usize, ctx: u32) -> (usize, bool) {
        let first = p;
        loop {
            match k!(self, p) {
                At => p = self.decorator(p, ctx),
                Ident => {
                    set!(self, p, BIND);
                    return (p + 1, false);
                }
                Ellipsis => {
                    set!(self, p, REST);
                    let q = self.binding(p + 1, ctx);
                    xlink!(self, p, q);
                    return (q, true);
                }
                KwThis if self.ts && p == first && matches!(k!(self, p + 1), Colon | Comma | RParen) => {
                    set!(self, p, TTHIS);
                    return (p + 1, false);
                }
                KwPublic | KwPrivate | KwProtected | KwReadonly | KwOverride
                    if (matches!(k!(self, p + 1), LBrace | LBracket) || IDENTISH[k!(self, p + 1) as usize]) && !self.nl(p + 1) =>
                {
                    set!(self, p, MOD);
                    p += 1;
                }
                _ => return (self.binding(p, ctx), false),
            }
        }
    }
    /// `:`, or a `?` that marks an optional parameter.
    #[inline]
    fn param_mark(&self, q: usize) -> bool {
        k!(self, q) == Colon || k!(self, q) == Question && matches!(k!(self, q + 1), Colon | Comma | RParen | Eq)
    }

    /// `extends A, B<C>` of an interface, `implements A, B<C>`; up to the brace.
    fn heritage(&mut self, p: usize, role: u8, ctx: u32) -> usize {
        set!(self, p, role);
        let mut q = p + 1;
        let mut sep = 0usize;
        loop {
            if !IDENTISH[k!(self, q) as usize] {
                return self.fail(q);
            }
            set!(self, q, TREF);
            q = self.qualified(q + 1, ctx);
            // Unlike in types they may begin a line.
            if k!(self, q) == Lt && get!(self, q - 1) != CLOSE {
                q = self.targs(q, ctx);
            }
            if sep != 0 {
                xlink!(self, sep, q);
            }
            if k!(self, q) != Comma {
                break;
            }
            set!(self, q, HSEP);
            sep = q;
            q += 1;
        }
        if role == EXTENDS {
            link!(self, p, q);
        } else {
            xlink!(self, p, q);
        }
        q
    }

    /// Decorators and modifiers of a class member.
    fn modifiers(&mut self, mut q: usize, ctx: u32) -> usize {
        // Behind one `static` another one is the member's name.
        let mut seen = false;
        loop {
            match k!(self, q) {
                At => q = self.decorator(q, ctx),
                KwPublic | KwPrivate | KwProtected | KwAbstract | KwOverride | KwReadonly | KwDeclare | KwAccessor
                    if (self.ts || k!(self, q) == KwAccessor) && !Self::ends_name(k!(self, q + 1)) && !self.nl(q + 1) =>
                {
                    set!(self, q, MOD);
                    q += 1;
                }
                KwStatic if !seen && !Self::ends_name(k!(self, q + 1)) && k!(self, q + 1) != LBrace => {
                    seen = true;
                    set!(self, q, STATIC);
                    q += 1;
                }
                _ => return q,
            }
        }
    }

    /// `@a.b(c)`, `@(a)`
    fn decorator(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, DECORATOR);
        let mut q = p + 1;
        if k!(self, q) == LParen {
            set!(self, q, GROUP);
            let e = self.expr(q + 1, 0, fresh(ctx));
            q = self.close(q, e, RParen);
        } else if IDENTISH[k!(self, q) as usize] {
            set!(self, q, REF);
            q += 1;
        } else {
            return self.fail(q);
        }
        loop {
            match k!(self, q) {
                Dot if matches!(k!(self, q + 1), PrivateIdent | PrivateIdentEscaped) => {
                    set!(self, q, DOT);
                    set!(self, q + 1, NAME);
                    q += 2;
                }
                Dot => {
                    set!(self, q, DOT);
                    q = self.member_name(q + 1);
                }
                LParen => {
                    set!(self, q, CALL);
                    q = self.args(q, ctx);
                }
                Bang if self.ts && !self.nl(q) => {
                    set!(self, q, NONNULL);
                    q += 1;
                }
                Lt => {
                    let e = self.try_targs(q, ctx);
                    if e == 0 {
                        break;
                    }
                    q = e;
                }
                _ => break,
            }
        }
        xlink!(self, p, q);
        q
    }

    /// `(a): T => b` where only what follows can tell. 0 if it is something else.
    #[inline(never)]
    fn try_returns(&mut self, p: usize, ctx: u32, asy: u32, anchor: usize) -> usize {
        let e = self.arrow_params(p, ctx, asy, anchor);
        if self.err == NO && (ctx & TERN == 0 || k!(self, e & !ARROW_BIT) == Colon) {
            return e;
        }
        self.reached = self.reached.max(if self.err == NO { e & !ARROW_BIT } else { self.err as usize });
        self.err = NO;
        0
    }
    /// `<T>(a: T) => b`, or 0.
    #[inline(never)]
    fn generic_arrow(&mut self, p: usize, anchor: usize, ctx: u32, asy: u32) -> usize {
        let (n, m) = (k!(self, p + 1), k!(self, p + 2));
        // In TSX `async <a>(b) => c` has to be `async <a,>(b) => c`, else TypeScript reads a call.
        if self.jsx && anchor != p && !matches!(k!(self, p + 2 + (n == KwConst) as usize), Comma | Eq | KwExtends) {
            return 0;
        }
        if self.err != NO || !(n == KwConst || IDENTISH[n as usize] && matches!(m, Gt | Comma | KwExtends | Eq)) || self.in_vain(p, ctx | GENERIC) {
            return 0;
        }
        let (covers, known) = (self.covers, self.known);
        let q = self.tparams(p, ctx, T_CONST);
        let end = if self.err == NO { q } else { self.err as usize };
        if self.err == NO && k!(self, q) == LParen {
            let e = self.try_returns(q, ctx, asy, if anchor == p { q } else { anchor });
            if e != 0 {
                return e;
            }
        }
        self.give_up(p, (covers, known));
        self.failed(p, end, ctx | GENERIC);
        0
    }
    /// `get a(this: T)`: whether nothing follows the one parameter.
    #[cold]
    fn only_this(&self, open: usize) -> bool {
        let (mut q, mut deep) = (open + 1, 0);
        loop {
            match k!(self, q) {
                LParen | LBracket | LBrace | Lt => deep += 1,
                RBracket | RBrace | Gt => deep -= 1,
                RParen if deep == 0 => return true,
                RParen => deep -= 1,
                Comma if deep == 0 => return false,
                Eof => return false,
                _ => {}
            }
            q += 1;
        }
    }

    // ---- declarations

    /// `using a = b`, `await using a = b`
    #[inline(never)]
    fn is_using(&self, p: usize) -> bool {
        let q = p + (k!(self, p) == KwAwait) as usize;
        let n = k!(self, q + 1);
        let word = k!(self, q) == KwUsing || !self.ts && k!(self, q) == Ident && self.is_word(q, b"using");
        word && IDENTISH[n as usize] && (n != KwOf || k!(self, q + 2) == Eq) && !self.nl(q) | (q == p) && !self.nl(q + 1)
    }
    #[cold]
    fn using_stmt(&mut self, p: usize, ctx: u32) -> usize {
        if ctx & ALONE != 0 {
            return self.fail(p);
        }
        let v = p + (k!(self, p) == KwAwait) as usize;
        let q = self.using_decl(p, ctx);
        let q = self.semicolon(q);
        xlink!(self, v, q);
        q
    }
    fn using_decl(&mut self, p: usize, ctx: u32) -> usize {
        if k!(self, p) == KwAwait {
            set!(self, p, MOD);
            return self.var_decl(p + 1, ctx);
        }
        self.var_decl(p, ctx)
    }

    fn enum_decl(&mut self, p: usize, ctx: u32) -> usize {
        let mut q = p;
        if k!(self, q) == KwConst {
            set!(self, q, MOD);
            q += 1;
        }
        let kw = q;
        set!(self, kw, ENUM);
        let open = self.named(q + 1, BIND);
        if k!(self, open) != LBrace {
            return self.fail(open);
        }
        set!(self, open, ENUM_BODY);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let k = k!(self, p);
            if k == RBrace {
                break;
            }
            if k == LBracket {
                if !matches!(k!(self, p + 1), String | StringCooked | TemplateNoSub | TemplateNoSubCooked) {
                    return self.fail(p + 1);
                }
                set!(self, p, COMPUTED);
                set!(self, p + 1, LIT);
                p = self.close(p, p + 2, RBracket);
            } else if NAMEISH[k as usize] || k == String || k == StringCooked {
                set!(self, p, if NAMEISH[k as usize] { KEY } else { LIT });
                p += 1;
            } else {
                return self.fail(p);
            }
            if k!(self, p) == Eq {
                set!(self, p, INIT);
                let e = self.expr(p + 1, BP_COMMA, fresh(ctx) & !(AWAIT_CTX | YIELD_CTX));
                link!(self, p, e);
                p = e;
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
        let e = self.close(open, p, RBrace);
        xlink!(self, kw, e);
        e
    }

    /// A statement that starts with a contextual keyword of TypeScript, or 0.
    fn ts_stmt(&mut self, p: usize, ctx: u32) -> usize {
        let n = k!(self, p + 1);
        let named = IDENTISH[n as usize];
        match k!(self, p) {
            KwType if named && !self.nl(p + 1) => {
                set!(self, p, TYPE_DECL);
                set!(self, p + 1, BIND);
                let mut q = p + 2;
                if k!(self, q) == Lt {
                    q = self.tparams(q, ctx, T_IN | T_OUT);
                }
                if k!(self, q) != Eq {
                    return self.fail(q);
                }
                set!(self, q, TASSIGN);
                let e = self.ty(q + 1, ctx);
                link!(self, q, e);
                let e = self.semicolon(e);
                xlink!(self, p, e);
                e
            }
            KwInterface if named && (!self.nl(p + 1) || p > 0 && get!(self, p - 1) == EXPORT_DEFAULT) => {
                set!(self, p, INTERFACE);
                set!(self, p + 1, BIND);
                let mut q = p + 2;
                if k!(self, q) == Lt {
                    q = self.tparams(q, ctx, T_IN | T_OUT);
                }
                if k!(self, q) == KwExtends {
                    q = self.heritage(q, EXTENDS, ctx);
                }
                if k!(self, q) != LBrace {
                    return self.fail(q);
                }
                let e = self.members(q, IFACE_BODY, ctx);
                xlink!(self, p, e);
                e
            }
            KwNamespace | KwModule if (named || k!(self, p) == KwModule && matches!(n, String | StringCooked)) && !self.nl(p + 1) => self.namespace(p, p + 1, ctx),
            KwGlobal if n == LBrace => self.namespace(p, p + 1, ctx),
            KwAbstract if n == KwClass && !self.nl(p + 1) => {
                set!(self, p, MOD);
                if self.nameless == p {
                    self.nameless = p + 1;
                }
                self.class(p + 1, CLASS_DECL, ctx)
            }
            KwDeclare
                if matches!(
                    n,
                    KwConst | KwVar | KwLet | KwFunction | KwClass | KwEnum | KwAbstract | KwType | KwInterface | KwNamespace | KwModule | KwGlobal | KwAsync | KwImport
                ) && !self.nl(p + 1) =>
            {
                set!(self, p, MOD);
                let e = self.stmt(p + 1, ctx | AMBIENT);
                // Not the names `type`, `let` and so on, and `import` only with a `=`.
                let declared = match get!(self, p + 1) {
                    VAR | FN_DECL | CLASS_DECL | ENUM | NAMESPACE | TYPE_DECL | INTERFACE | MOD => true,
                    ASYNC => get!(self, p + 2) == FN_DECL,
                    IMPORT => self.is_import_equals(p + 1, e),
                    _ => false,
                };
                if declared { e } else { self.fail(p + 1) }
            }
            _ => 0,
        }
    }

    /// Whether the statement from the `import` at `p` to `end` is one of the form `import a = b`. Behind the end nothing has been written yet.
    fn is_import_equals(&self, p: usize, end: usize) -> bool {
        let equals = |i: usize| i < end && get!(self, i) == IMPORT_EQ;
        self.err == NO && (equals(p + 2) || get!(self, p + 1) == TYPE_ONLY && equals(p + 3))
    }

    fn namespace(&mut self, p: usize, mut q: usize, ctx: u32) -> usize {
        set!(self, p, NAMESPACE);
        let k = k!(self, q);
        if k == String || k == StringCooked {
            set!(self, q, LIT);
            q = self.attributes(q + 1);
        } else if k != LBrace {
            q = self.named(q, BIND);
            while k!(self, q) == Dot {
                set!(self, q, DOT);
                q = self.member_name(q + 1);
            }
        }
        let e = if k!(self, q) == LBrace {
            self.block(q, NS_BODY, ctx & !(AWAIT_CTX | YIELD_CTX))
        } else if k == String || k == StringCooked {
            self.semicolon(q)
        } else {
            self.fail(q)
        };
        xlink!(self, p, e);
        e
    }

    /// Whether `type` at `p` in an import or export list marks what follows it.
    fn type_only_name(&self, p: usize) -> bool {
        match k!(self, p + 1) {
            Comma | RBrace => false,
            KwAs => {
                let m = k!(self, p + 2);
                if m == KwAs { !matches!(k!(self, p + 3), Comma | RBrace) } else { matches!(m, Comma | RBrace) }
            }
            _ => true,
        }
    }

    /// `import a = b.c;`, `import a = require("b");` from the name on.
    fn import_equals(&mut self, p: usize, _ctx: u32) -> usize {
        self.named(p, BIND);
        set!(self, p + 1, IMPORT_EQ);
        let mut q = self.named(p + 2, REF);
        if k!(self, p + 2) == KwRequire && k!(self, q) == LParen {
            if !matches!(k!(self, q + 1), String | StringCooked) {
                return self.fail(q + 1);
            }
            set!(self, q, CALL);
            set!(self, q + 1, SOURCE);
            q = self.close(q, q + 2, RParen);
        } else {
            while k!(self, q) == Dot {
                set!(self, q, DOT);
                // SAFETY: the spans are those of the text the tape was made from.
                let word = unsafe {
                    let s = *self.spans.add(q + 1);
                    std::slice::from_raw_parts(self.src.add(s.start as usize), (s.end - s.start) as usize)
                };
                q = if reserved(word) { self.fail(q + 1) } else { self.named(q + 1, NAME) };
            }
        }
        self.semicolon(q)
    }

    /// A name that is no reserved word.
    fn named(&mut self, p: usize, role: u8) -> usize {
        if !IDENTISH[k!(self, p) as usize] {
            return self.fail(p);
        }
        set!(self, p, role);
        p + 1
    }
    /// What stands behind a dot.
    fn member_name(&mut self, p: usize) -> usize {
        if !NAMEISH[k!(self, p) as usize] {
            return self.fail(p);
        }
        set!(self, p, NAME);
        p + 1
    }

    /// Exports that only TypeScript has, from the token behind `export`.
    fn ts_export(&mut self, q: usize, ctx: u32) -> usize {
        match k!(self, q) {
            Eq => {
                set!(self, q, EXPORT_EQ);
                let e = self.expr(q + 1, BP_COMMA, fresh(ctx));
                self.semicolon(e)
            }
            KwAs if k!(self, q + 1) == KwNamespace => {
                set!(self, q, AS);
                set!(self, q + 1, NAMESPACE);
                let e = self.named(q + 2, BIND);
                let e = self.semicolon(e);
                xlink!(self, q + 1, e);
                e
            }
            KwImport => {
                let e = self.import(q, ctx);
                if self.is_import_equals(q, e) { e } else { self.fail(q) }
            }
            KwEnum => self.stmt(q, ctx),
            KwAbstract..=KwUnknown => {
                let e = self.ts_stmt(q, ctx);
                if e != 0 { e } else { self.fail(q) }
            }
            _ => self.fail(q),
        }
    }

    // ---- JSX

    /// An element or fragment from its first `<`; position behind its last `>`.
    fn jsx(&mut self, open: usize, ctx: u32) -> usize {
        if self.full() {
            return self.fail(open);
        }
        set!(self, open, JSX_ELEM);
        let mut q = open + 1;
        if k!(self, q) != Gt {
            q = self.jsx_name(q, JSX_NAME);
            if k!(self, q) == Lt {
                q = self.targs(q, ctx);
            }
            loop {
                let k = k!(self, q);
                if NAMEISH[k as usize] {
                    q = self.jsx_name(q, JSX_ATTR);
                    if k!(self, q) == Eq {
                        set!(self, q, JSX_EQ);
                        q += 1;
                        q = match k!(self, q) {
                            String | StringCooked => {
                                set!(self, q, LIT);
                                q + 1
                            }
                            LBrace if !matches!(k!(self, q + 1), RBrace | Ellipsis) => self.jsx_expr(q, ctx),
                            JsxLt => self.jsx(q, ctx),
                            _ => return self.fail(q),
                        };
                    }
                } else if k == LBrace && k!(self, q + 1) == Ellipsis {
                    q = self.jsx_expr(q, ctx);
                } else {
                    break;
                }
            }
        }
        if k!(self, q) == Slash {
            set!(self, q, JSX_SLASH);
            return self.close(open, q + 1, JsxTagEnd);
        }
        if k!(self, q) != Gt {
            return self.fail(q);
        }
        set!(self, q, JSX_GT);
        q += 1;
        loop {
            match k!(self, q) {
                JsxText => {
                    set!(self, q, JSX_TEXT);
                    q += 1;
                }
                LBrace => q = self.jsx_expr(q, ctx),
                JsxLt => {
                    if k!(self, q + 1) != Slash {
                        q = self.jsx(q, ctx);
                        continue;
                    }
                    set!(self, q, JSX_CLOSE_LT);
                    set!(self, q + 1, JSX_SLASH);
                    q += 2;
                    if k!(self, q) != JsxTagEnd {
                        q = self.jsx_name(q, JSX_NAME);
                    }
                    return self.close(open, q, JsxTagEnd);
                }
                _ => return self.fail(q),
            }
        }
    }
    /// `a`, `a:b`, `a.b.c`
    #[inline]
    fn jsx_name(&mut self, p: usize, role: u8) -> usize {
        if !NAMEISH[k!(self, p) as usize] {
            return self.fail(p);
        }
        set!(self, p, role);
        let mut q = p + 1;
        let colon = k!(self, q) == Colon;
        while (colon && q == p + 1 || !colon && role == JSX_NAME && k!(self, q) == Dot) && NAMEISH[k!(self, q + 1) as usize] {
            set!(self, q, if colon { JSX_COLON } else { DOT });
            set!(self, q + 1, NAME);
            q += 2;
        }
        q
    }
    /// `{a}`, `{...a}`, `{}`
    fn jsx_expr(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, JSX_EXPR);
        let mut q = open + 1;
        if k!(self, q) == Ellipsis {
            set!(self, q, SPREAD);
            let e = self.expr(q + 1, BP_COMMA, fresh(ctx));
            xlink!(self, q, e);
            q = e;
        } else if k!(self, q) != RBrace {
            q = self.expr(q, 0, fresh(ctx));
        }
        self.close(open, q, RBrace)
    }
}
