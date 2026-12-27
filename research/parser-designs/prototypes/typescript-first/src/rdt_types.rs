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
            if k!(self, p + 2) == KwIs && !self.nl(p + 2) {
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
        match k!(self, p) {
            LParen if self.is_fn_type(p) => return self.fn_type(p, ctx),
            Lt => {
                let q = self.tparams(p, ctx);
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
            set!(self, e, COND_Q);
            let c = self.ty(e + 1, ctx);
            if k!(self, c) != Colon {
                return self.fail(c);
            }
            link!(self, e, c);
            set!(self, c, COND_C);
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
                set!(self, p + 1, BIND);
                let q = p + 2;
                if k!(self, q) == KwExtends && !self.nl(q) && self.err == NO {
                    // A constraint, unless `?` shows that this is the condition around it.
                    set!(self, q, TCONSTRAINT);
                    let e = self.ty_full(q + 1, ctx, false);
                    if self.err == NO && (!cond || k!(self, e) != Question) {
                        link!(self, q, e);
                        return e;
                    }
                    self.err = NO;
                }
                q
            }
            _ => self.type_primary(p, ctx),
        }
    }

    /// `( )`, `( ...`, `(a :`, `(a ,`, `(a ?`, `(a = `, `(a) =>`, and the same behind a pattern.
    fn is_fn_type(&self, p: usize) -> bool {
        let k = k!(self, p + 1);
        let mut q = p + 2;
        match k {
            RParen | Ellipsis => return true,
            LBrace | LBracket => {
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
        match k!(self, q) {
            Colon | Comma | Question | Eq => true,
            RParen => k!(self, q + 1) == Arrow,
            _ => false,
        }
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
            q = self.tparams(q, ctx);
        }
        self.fn_type(q, ctx)
    }

    /// `.b.c` and type arguments behind a name.
    #[inline]
    fn qualified(&mut self, mut q: usize, ctx: u32) -> usize {
        while k!(self, q) == Dot {
            set!(self, q, DOT);
            let k = k!(self, q + 1);
            if !(NAMEISH[k as usize] || k == PrivateIdent || k == PrivateIdentEscaped) {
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
            self.qualified(p + 1, ctx)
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
                Minus => {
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
                set!(self, q, TARRAY);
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
        if k!(self, p + 1) != LParen {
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
                if k!(self, p) == Question {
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

    fn targs(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, TARGS);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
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
        }
        self.close(open, p, Gt)
    }

    /// Type arguments behind an operand, or 0 for a comparison.
    fn try_targs(&mut self, p: usize, ctx: u32) -> usize {
        if self.err != NO || !TYPE_START[k!(self, p + 1) as usize] {
            return 0;
        }
        let q = self.targs(p, ctx);
        if self.err == NO && self.follows_targs(q) {
            return q;
        }
        self.err = NO;
        0
    }
    fn follows_targs(&self, q: usize) -> bool {
        match k!(self, q) {
            LParen | TemplateNoSub | TemplateNoSubCooked | TemplateHead | TemplateHeadCooked => true,
            Lt | Gt | Plus | Minus => false,
            KwIn | KwInstanceof | KwAs | KwSatisfies => true,
            LBrace | LBracket | Number | BigInt | Decimal | Float | Binary | Octal | Hex | String | StringCooked | RegExp | Bang | Tilde | PlusPlus
            | MinusMinus | PrivateIdent | PrivateIdentEscaped | At | Slash | JsxLt => self.nl(q),
            k if k == Ident || k == IdentEscaped || k >= KwBreak => {
                // Keywords that cannot start an expression end it.
                matches!(k, KwExtends | KwCase | KwCatch | KwDefault | KwElse | KwFinally) || self.nl(q)
            }
            _ => true,
        }
    }

    fn tparams(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, TPARAMS);
        let mut p = open + 1;
        let mut sep = 0usize;
        loop {
            let mut k = k!(self, p);
            if k == Gt {
                break;
            }
            while k == KwConst || k == KwIn || k == KwOut && IDENTISH[k!(self, p + 1) as usize] {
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
        set!(self, open, TMAPPED);
        let mut q = open + 1;
        while matches!(k!(self, q), Plus | Minus | KwReadonly) {
            set!(self, q, MOD);
            q += 1;
        }
        if k!(self, q) != LBracket || k!(self, q + 2) != KwIn {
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
        if matches!(k!(self, q), Semi | Comma) {
            q = self.member_end(q);
        }
        self.close(open, q, RBrace)
    }

    /// `;` or `,` behind a member.
    #[inline(always)]
    fn member_end(&mut self, p: usize) -> usize {
        set!(self, p, if k!(self, p) == Comma { SEP } else { SEMI });
        xlink!(self, p, p + 1);
        p + 1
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
                Semi | Comma => p = self.member_end(p),
                RBrace => {}
                _ => {
                    if !self.nl(p) {
                        return self.fail(p);
                    }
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
        while k!(self, q) == KwReadonly && !Self::ends_name(k!(self, q + 1)) {
            set!(self, q, MOD);
            q += 1;
        }
        if k!(self, q) == Ident && !Self::ends_name(k!(self, q + 1)) && !self.nl(q + 1) {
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
        if k!(self, q) == Question {
            set!(self, q, OPT);
            q += 1;
        }
        match k!(self, q) {
            LParen | Lt => self.signature(q, ctx),
            Colon => self.annot(q, ctx),
            _ => q,
        }
    }
    /// `<T>(a: B): C`
    fn signature(&mut self, mut q: usize, ctx: u32) -> usize {
        if k!(self, q) == Lt {
            q = self.tparams(q, ctx);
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
        set!(self, open + 1, BIND);
        let q = self.annot(open + 2, ctx);
        let q = self.close(open, q, RBracket);
        if k!(self, q) == Colon { self.annot(q, ctx) } else { q }
    }

    // ---- what declarations gain

    /// A parameter that does not start with a plain name, up to `?`, `:` or `=`.
    fn param(&mut self, mut p: usize, ctx: u32) -> usize {
        loop {
            match k!(self, p) {
                At => p = self.decorator(p, ctx),
                Ident => {
                    set!(self, p, BIND);
                    return p + 1;
                }
                Ellipsis => {
                    set!(self, p, REST);
                    let q = self.binding(p + 1, ctx);
                    xlink!(self, p, q);
                    return q;
                }
                KwThis => {
                    set!(self, p, THIS);
                    return p + 1;
                }
                KwPublic | KwPrivate | KwProtected | KwReadonly | KwOverride
                    if matches!(k!(self, p + 1), LBrace | LBracket) || IDENTISH[k!(self, p + 1) as usize] =>
                {
                    set!(self, p, MOD);
                    p += 1;
                }
                _ => return self.binding(p, ctx),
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
            if k!(self, q) == Lt {
                q = self.targs(q, ctx);
            }
            if sep != 0 {
                xlink!(self, sep, q);
            }
            if k!(self, q) != Comma {
                break;
            }
            set!(self, q, SEP);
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
        loop {
            match k!(self, q) {
                At => q = self.decorator(q, ctx),
                KwPublic | KwPrivate | KwProtected | KwAbstract | KwOverride | KwReadonly | KwDeclare | KwAccessor
                    if !Self::ends_name(k!(self, q + 1)) && !self.nl(q + 1) =>
                {
                    set!(self, q, MOD);
                    q += 1;
                }
                KwStatic if !Self::ends_name(k!(self, q + 1)) && k!(self, q + 1) != LBrace => {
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
                Dot => {
                    set!(self, q, DOT);
                    set!(self, q + 1, NAME);
                    q += 2;
                }
                LParen => {
                    set!(self, q, CALL);
                    q = self.args(q, ctx);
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

    /// Whether `(..):` with its ends at `p` and `q` can be the head of an arrow function: a parameter in front, a type and `=>` behind.
    /// Asked before trying, since a failed attempt means to read the parentheses again, and nested ones 2^depth times. JSX is full
    /// of `a ? ( <b/> ) : c`.
    #[inline(never)]
    fn may_return(&mut self, p: usize, q: usize, ctx: u32) -> bool {
        let k = k!(self, p + 1);
        let behind = if k == LBrace || k == LBracket {
            // SAFETY: the expression has been read without an error, so the bracket has its link.
            unsafe { *self.link.add(p + 1) as usize + 1 }
        } else if IDENTISH[k as usize] || k == KwThis {
            p + 2
        } else {
            return false;
        };
        if !matches!(k!(self, behind), RParen | Comma | Eq) {
            return false;
        }
        let cover = self.cover;
        let e = self.returns(q, ctx);
        let yes = self.err == NO && k!(self, e) == Arrow;
        self.err = NO;
        self.cover = cover;
        yes
    }

    /// `(a): T => b` where only what follows can tell. 0 if it is something else.
    #[inline(never)]
    fn try_returns(&mut self, p: usize, ctx: u32, asy: u32, anchor: usize) -> usize {
        let e = self.arrow_params(p, ctx, asy, anchor);
        if self.err == NO && (ctx & TERN == 0 || k!(self, e & !ARROW_BIT) == Colon) {
            return e;
        }
        self.err = NO;
        0
    }
    /// `<T>(a: T) => b`, or 0.
    #[inline(never)]
    fn generic_arrow(&mut self, p: usize, anchor: usize, ctx: u32, asy: u32) -> usize {
        let (n, m) = (k!(self, p + 1), k!(self, p + 2));
        if self.err != NO || !(n == KwConst || IDENTISH[n as usize] && matches!(m, Gt | Comma | KwExtends | Eq)) {
            return 0;
        }
        let cover = self.cover;
        let q = self.tparams(p, ctx);
        if self.err == NO && k!(self, q) == LParen {
            let e = self.try_returns(q, ctx, asy, if anchor == p { q } else { anchor });
            if e != 0 {
                return e;
            }
        }
        self.err = NO;
        self.cover = cover;
        0
    }

    /// Whether the expression is a type assertion, which may stand left of `=` in parentheses.
    #[inline(never)]
    fn cast(&self, start: usize, end: usize) -> bool {
        let mut j = start;
        while j < end {
            match get!(self, j) {
                TAS | TASSERT => return true,
                // Behind an error there may be no link.
                CALL | INDEX | GROUP | OBJECT | ARRAY | TARGS => j = (unsafe { *self.link.add(j) } as usize).max(j) + 1,
                _ => j += 1,
            }
        }
        false
    }

    // ---- declarations

    /// `using a = b`, `await using a = b`
    #[inline(never)]
    fn is_using(&self, p: usize) -> bool {
        let q = p + (k!(self, p) == KwAwait) as usize;
        let n = k!(self, q + 1);
        k!(self, q) == KwUsing && IDENTISH[n as usize] && (n != KwOf || k!(self, q + 2) == Eq) && !self.nl(q) | (q == p) && !self.nl(q + 1)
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
        set!(self, q + 1, BIND);
        let open = q + 2;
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
                set!(self, p, COMPUTED);
                set!(self, p + 1, LIT);
                p = self.close(p, p + 2, RBracket);
            } else if NAMEISH[k as usize] || k == String || k == StringCooked {
                set!(self, p, KEY);
                p += 1;
            } else {
                return self.fail(p);
            }
            if k!(self, p) == Eq {
                set!(self, p, INIT);
                let e = self.expr(p + 1, BP_COMMA, fresh(ctx));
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
                    q = self.tparams(q, ctx);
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
            KwInterface if named && !self.nl(p + 1) => {
                set!(self, p, INTERFACE);
                set!(self, p + 1, BIND);
                let mut q = p + 2;
                if k!(self, q) == Lt {
                    q = self.tparams(q, ctx);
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
            KwNamespace | KwModule if (named || n == String || n == StringCooked) && !self.nl(p + 1) => self.namespace(p, p + 1, ctx),
            KwGlobal if n == LBrace => self.namespace(p, p + 1, ctx),
            KwAbstract if n == KwClass && !self.nl(p + 1) => {
                set!(self, p, MOD);
                self.class(p + 1, CLASS_DECL, ctx)
            }
            KwDeclare
                if matches!(
                    n,
                    KwConst | KwVar | KwLet | KwFunction | KwClass | KwEnum | KwAbstract | KwType | KwInterface | KwNamespace | KwModule | KwGlobal | KwAsync | KwImport
                ) && !self.nl(p + 1) =>
            {
                set!(self, p, MOD);
                self.stmt(p + 1, ctx)
            }
            _ => 0,
        }
    }

    fn namespace(&mut self, p: usize, mut q: usize, ctx: u32) -> usize {
        set!(self, p, NAMESPACE);
        let k = k!(self, q);
        if k == String || k == StringCooked {
            set!(self, q, LIT);
            q = self.attributes(q + 1);
        } else if k != LBrace {
            set!(self, q, BIND);
            q += 1;
            while k!(self, q) == Dot {
                set!(self, q, DOT);
                set!(self, q + 1, NAME);
                q += 2;
            }
        }
        let e = if k!(self, q) == LBrace { self.block(q, NS_BODY, ctx) } else { self.semicolon(q) };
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
        set!(self, p, BIND);
        set!(self, p + 1, IMPORT_EQ);
        set!(self, p + 2, REF);
        let mut q = p + 3;
        if k!(self, p + 2) == KwRequire && k!(self, q) == LParen {
            set!(self, q, CALL);
            set!(self, q + 1, SOURCE);
            q = self.close(q, q + 2, RParen);
        } else {
            while k!(self, q) == Dot {
                set!(self, q, DOT);
                set!(self, q + 1, NAME);
                q += 2;
            }
        }
        self.semicolon(q)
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
                set!(self, q + 2, BIND);
                let e = self.semicolon(q + 3);
                xlink!(self, q + 1, e);
                e
            }
            KwImport => self.import(q, ctx),
            KwEnum | At => self.stmt(q, ctx),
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
                            LBrace => self.jsx_expr(q, ctx),
                            JsxLt => self.jsx(q, ctx),
                            _ => return self.fail(q),
                        };
                    }
                } else if k == LBrace {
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
        while matches!(k!(self, q), Dot | Colon) {
            set!(self, q, if k!(self, q) == Dot { DOT } else { JSX_COLON });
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
