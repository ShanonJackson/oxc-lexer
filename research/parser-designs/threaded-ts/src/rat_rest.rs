// Whatever is rare in expressions and statements, for rat.rs. The functions that rdt.rs has word for word are in rat_same.rs.

const NONE_LEFT: usize = 0;

impl Rat {
    /// The last token that may have another than its usual role, after something that was read in vain up to `end`.
    fn how_far(&self, end: usize) -> usize {
        let far = if self.err != NO { self.err as usize } else { end };
        far.max(self.read)
    }
    /// Behind an error everything that waited ends nowhere, as it does where functions call each other.
    fn cut_short(&mut self, base: *mut u64) {
        let mut t = base;
        while t < self.failed {
            // SAFETY: entries between two tops of the stack.
            unsafe {
                t = t.add(1);
                if lv!(t) <= LV_CHAIN && pos!(t) < self.n {
                    link!(self, pos!(t), self.n);
                }
            }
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
    fn in_vain_now(&mut self, p: usize, end: usize, ctx: u32) {
        // What attempts inside of this one have read counts as well, although they were given up.
        self.read = self.read.max(end);
        // Tests keep short attempts too, so that small programs show what gets mixed up.
        if self.read > p + if cfg!(feature = "tiny") { 0 } else { 16 }
            && let Err(at) = self.vain.binary_search(&(p as u32, ctx))
        {
            self.vain.insert(at, (p as u32, ctx));
        }
    }
    /// An attempt that began at `p` and read up to `end` has failed: the tokens get their usual roles back, and what it read does not count as read.
    #[cold]
    #[inline(never)]
    fn give_up(&mut self, p: usize, end: usize, (covers, known): (u32, usize)) {
        self.err = NO;
        self.again(p, end + 1);
        (self.covers, self.known) = (covers, known);
    }

    // ------------------------------------------------------------------------------------------ the engine, for the functions below

    /// An expression (`min` 0) or an assignment expression (`BP_COMMA`).
    #[cfg_attr(feature = "trace", track_caller)]
    fn expr(&mut self, p: usize, min: u8, ctx: u32) -> usize {
        // One simple operand needs no engine.
        // SAFETY: the lane is longer than the tape.
        let w = unsafe { *self.info.add(p) };
        if (w as u8).wrapping_sub(c::COMMA) <= c::CLAUSE - c::COMMA && (w as u8 != c::COMMA || min != 0) {
            return p + (w >> 8) as usize - 1;
        }
        let tab = if ctx & TERN != 0 {
            &T_ONE_TERN
        } else {
            match (min, ctx & IN) {
                (0, 0) => &T_SEQ_NO_IN,
                (0, _) => &T_SEQ,
                (_, 0) => &T_ONE_NO_IN,
                _ => &T_ONE,
            }
        };
        unsafe { self.expression(p, tab, OPEN, ctx) }
    }
    /// Prefix operators, a primary expression and its postfix chain.
    #[cfg_attr(feature = "trace", track_caller)]
    fn operand(&mut self, p: usize, ctx: u32) -> usize {
        let tab = if ctx & TERN != 0 {
            &T_UNIT_TERN
        } else if ctx & IN == 0 {
            &T_UNIT_NO_IN
        } else {
            &T_UNIT
        };
        unsafe { self.expression(p, tab, LV_UNIT, ctx) }
    }
    #[cfg_attr(feature = "trace", track_caller)]
    fn args(&mut self, open: usize, ctx: u32) -> usize {
        unsafe { self.bracket(enter_operand, open, &T_ARGS, ctx) }
    }
    fn array(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, ARRAY);
        unsafe { self.bracket(enter_operand, open, &T_ARRAY, ctx) }
    }
    fn object(&mut self, open: usize, ctx: u32) -> usize {
        set!(self, open, OBJECT);
        unsafe { self.bracket(enter_member, open, &T_OBJ, ctx) }
    }
    fn template(&mut self, head: usize, role: u8, ctx: u32) -> usize {
        set!(self, head, role);
        unsafe { self.bracket(enter_operand, head, &T_TPL, ctx) }
    }
    #[cfg_attr(feature = "trace", track_caller)]
    fn block(&mut self, open: usize, role: u8, ctx: u32) -> usize {
        set!(self, open, role);
        let level = if role == NS_BODY { L_NS } else { L_BLOCK };
        unsafe { self.statements(open + 1, level, open, ctx) }
    }
    /// One statement.
    #[cfg_attr(feature = "trace", track_caller)]
    fn stmt(&mut self, p: usize, ctx: u32) -> usize {
        // The engine does not know whether this place has room for `import` and `export`.
        if matches!(k!(self, p), KwImport | KwExport | At | KwAbstract..=KwUnknown) {
            let q = self.stmt_rare(p, ctx);
            if q != EXPRESSION {
                return q;
            }
        }
        unsafe { self.statements(p, STOP, self.n + 60, ctx) }
    }

    // ------------------------------------------------------------------------------------------ expressions

    /// Every operand that is not a single token, a bracket, a function or a template. `free` tells that no operator is waiting for it.
    #[inline(never)]
    fn primary(&mut self, p: usize, free: bool, ctx: u32) -> usize {
        let k0 = k!(self, p);
        match k0 {
            KwNew => self.new_expr(p, ctx),
            KwClass => self.class(p, CLASS_EXPR, ctx),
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
                if e & WHOLE != 0 && !free {
                    return self.fail(p);
                }
                e
            }
            KwSuper => {
                set!(self, p, SUPER);
                if k!(self, p + 1) != LParen && !self.is_super_property(p) {
                    return self.fail(p + 1);
                }
                p + 1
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
                        BIN => matches!(
                            self.class_of(p - 1),
                            c::REL | c::LT | c::GT | c::SHIFT | c::ADD | c::MUL | c::POW
                        ),
                        UNARY | PREFIX | AWAIT | EXTENDS => true,
                        _ => false,
                    };
                if bound || k!(self, p + 1) != KwIn {
                    return self.fail(p + 1);
                }
                (p + 1) | TAIL
            }
            Lt if self.ts => {
                if free {
                    let e = self.generic_arrow(p, p, ctx, 0);
                    if e != 0 {
                        return e;
                    }
                }
                if self.jsx {
                    return self.fail(p);
                }
                set!(self, p, TASSERT);
                let q = self.ty(p + 1, ctx);
                let q = self.close(p, q, Gt);
                let e = self.operand(q, ctx);
                if k!(self, e) == StarStar {
                    // Like a unary operator it may not stand in front of `**`.
                    return self.fail(e);
                }
                if !matches!(self.class_of(e), c::EQ | c::ASOP) {
                    return e | TAIL;
                }
                if self.err == NO && get!(self, e - 1) == CLOSE && get!(self, self.linked(e - 1)) == INDEX {
                    // `assign_rare` takes everything that ends like this, since a prefix operator or `?.` would wait on the stack.
                    // Here they waited on a stack of their own: `<a>b?.[c] = d`.
                    self.assign_target(e, ctx);
                }
                e
            }
            RegExp => {
                set!(self, p, LIT);
                p + 1
            }
            At => {
                let mut q = p;
                while k!(self, q) == At {
                    q = self.decorator(q, ctx);
                }
                if k!(self, q) == KwClass { self.class(q, CLASS_EXPR, ctx) } else { self.fail(q) }
            }
            _ if is_name(k0, ctx) => {
                set!(self, p, REF);
                p + 1
            }
            _ => self.fail(p),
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
                // Behind `<T>` the engine has not seen what is in front.
                if open > 0
                    && (matches!(get!(self, open - 1), UNARY | PREFIX | AWAIT | NEW)
                        || get!(self, open - 1) == CLOSE && get!(self, self.linked(open - 1)) == TASSERT)
                {
                    self.fail(open);
                    return;
                }
                self.known = p;
                self.target_pattern(open, ctx);
                return;
            }
        }
        let mut start = self.target_start(p);
        if start == NOWHERE {
            self.fail(p);
            return;
        }
        while start > 0 && get!(self, start - 1) == CLOSE && get!(self, self.linked(start - 1)) == TASSERT {
            start = self.linked(start - 1);
        }
        if start > 0 && matches!(get!(self, start - 1), UNARY | PREFIX | AWAIT | NEW) {
            self.fail(p);
        }
    }

    /// Whether something that starts at `i` behind `(a) :` can be the type of an arrow function. Says no only if it is certain.
    #[inline(never)]
    fn may_return(&self, i: usize) -> bool {
        let k = k!(self, i);
        if !TYPE_START[k as usize] {
            return false;
        }
        // SAFETY: the lane is longer than the tape.
        let w = unsafe { *self.info.add(i) };
        let class = w as u8;
        class & SELF != 0
            || matches!(k, KwKeyof | KwReadonly | KwUnique | KwInfer | KwAbstract | KwAsserts)
            || matches!(class, c::ARROW | c::LT | c::LB | c::BOR | c::BAND | c::DOT | c::ERR)
            || class == c::ID && k!(self, i + (w >> 8) as usize - 1) == KwIs
    }
    /// Whether the first thing in the parentheses at `p`, which have been read as an expression, can be a parameter:
    /// `c ? (d.e) : f` and `c ? (<b/>) : null` need no second reading.
    #[inline]
    fn may_be_params(&self, p: usize) -> bool {
        let k = k!(self, p + 1);
        let next = match k {
            LBrace | LBracket => self.linked(p + 1) + 1,
            KwThis => p + 2,
            _ if IDENTISH[k as usize] => p + 2,
            _ => return false,
        };
        matches!(k!(self, next), RParen | Comma | Eq)
    }
    /// Type arguments from the `<` at `p` on, or 0 for a comparison.
    #[inline(never)]
    fn type_arguments(&mut self, p: usize, ctx: u32) -> usize {
        // SAFETY: the lane is longer than the tape.
        let class = unsafe { *self.info.add(p + 1) } as u8;
        if class & SELF == 0
            && !matches!(class, c::GT | c::COMMA | c::LT | c::LB | c::BOR | c::BAND | c::DOT | c::ERR)
            && !matches!(k!(self, p + 1), KwKeyof | KwReadonly | KwUnique | KwInfer | KwAbstract)
        {
            return 0;
        }
        self.try_targs(p, ctx)
    }

    /// `...a`, `a: B`, `a?: B` or `A?` in a tuple type.
    #[inline(never)]
    fn tuple_element(&mut self, first: usize, ctx: u32) -> usize {
        let mut p = first;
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
        if get!(self, first) == REST {
            link!(self, first, p);
        }
        p
    }

    /// The parameters of an arrow function from the parenthesis on, perhaps read for the second time; returns the position of `=>`.
    #[inline(never)]
    fn arrow_head(&mut self, p: usize, ctx: u32, asy: u32) -> usize {
        if self.err != NO {
            return self.n;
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
        q
    }
    /// Reads `( params ) => body` from `(`.
    #[inline(never)]
    fn arrow_params(&mut self, p: usize, ctx: u32, asy: u32, anchor: usize) -> usize {
        let q = self.arrow_head(p, ctx, asy);
        if self.err != NO {
            return self.n | WHOLE;
        }
        let q = self.arrow_body(q, ctx, asy);
        if anchor != p {
            link!(self, anchor, q);
        }
        q | WHOLE
    }

    fn async_expr(&mut self, p: usize, ctx: u32) -> usize {
        let k1 = k!(self, p + 1);
        if k1 == Arrow {
            return self.arrow_ident(p, p, ctx, 0) | WHOLE;
        }
        if !self.nl(p + 1) {
            if k1 == KwFunction {
                set!(self, p, ASYNC);
                return self.function(p + 1, p, FN_EXPR, AWAIT_CTX, ctx);
            }
            if is_name(k1, ctx | AWAIT_CTX) && k!(self, p + 2) == Arrow {
                set!(self, p, ASYNC);
                return self.arrow_ident(p + 1, p, ctx, AWAIT_CTX) | WHOLE;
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
                let base = self.top;
                let mut q = self.args(p + 1, ctx);
                if self.ts && err == NO && (self.err != NO || k!(self, q) == Colon) && !self.in_vain(p, ctx) {
                    // `async (a: T) =>`, `async (a): T =>`
                    let at = self.err;
                    let mut far = self.how_far(q);
                    let afresh = at != NO && self.low;
                    if afresh {
                        // Nothing of it counts as read.
                        self.give_up(p + 2, far, (covers, known.min(p)));
                    } else {
                        if at != NO {
                            self.cut_short(base);
                        }
                        self.err = NO;
                        self.known = if at != NO { at as usize } else { q };
                    }
                    if ctx & AWAIT_CTX != 0 || afresh || !self.has_await(p + 1, self.known) {
                        set!(self, p, ASYNC);
                        let e = self.try_returns(p + 1, ctx, AWAIT_CTX, p);
                        if e != 0 {
                            // The rules that were left out above, for as much as could be arguments. (Behind that, a type may be called `await`.)
                            let at = at as usize;
                            if !afresh || !self.holds(p + 1, at) && (ctx & AWAIT_CTX != 0 || !self.has_await(p + 1, at)) {
                                return e;
                            }
                            self.far = e & !ARROW_BIT;
                        }
                        far = far.max(self.far);
                    }
                    if at != NO {
                        self.in_vain_now(p, far, ctx);
                        return self.fail(at as usize);
                    }
                    self.give_up(p + 2, far, (covers, known));
                    self.in_vain_now(p, far, ctx);
                    set!(self, p, REF);
                    set!(self, p + 1, CALL);
                    q = self.args(p + 1, ctx);
                }
                if k!(self, q) == Arrow {
                    // `await` can be a name in arguments, but not in these parameters.
                    if ctx & AWAIT_CTX == 0 && self.has_await(p + 1, q) {
                        return self.fail(p) | WHOLE;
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

    /// `new a.b(c)`. `TAIL` if there are no arguments: nothing can be attached to `new a`.
    fn new_expr(&mut self, p: usize, ctx: u32) -> usize {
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
            KwNew => self.new_expr(c, ctx) & !TAIL,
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
            JsxLt => self.element(c, ctx),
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
        let mut flag = TAIL;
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
                    flag = 0;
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
        link!(self, p, q);
        q | flag
    }

    /// What stands between `function` at `p` and the parameters; returns the position of the parenthesis.
    #[inline(never)]
    fn function_name(&mut self, p: usize, decl: bool, ctx: u32, asy: u32) -> usize {
        let mut q = p + 1;
        let mut inner = ANY | RETURN_CTX | asy;
        if k!(self, q) == Star {
            set!(self, q, FN_STAR);
            inner |= YIELD_CTX;
            q += 1;
        }
        let k = k!(self, q);
        // The name of a declaration belongs to the code around it, that of an expression to the function.
        if k == Ident || is_name(k, if decl { ctx } else { inner }) {
            set!(self, q, BIND);
            q += 1;
        } else if decl && !self.is_default_export(p) {
            return self.fail(q);
        }
        if self.ts && k!(self, q) == Lt {
            q = self.tparams(q, ctx, T_CONST);
        }
        q
    }
    /// The name or pattern of a parameter with everything in front of it.
    #[inline(never)]
    fn param_name(&mut self, p: usize, ctx: u32) -> usize {
        if self.ts {
            let (mut q, rest) = self.param(p, ctx);
            if rest {
                // It is the last one: no default, no comma, and nothing that marks it as optional.
                if k!(self, q) == Colon {
                    q = self.annot(q, ctx);
                }
                if k!(self, q) != RParen {
                    return self.fail(q);
                }
            }
            return q;
        }
        if k!(self, p) == Ellipsis {
            set!(self, p, REST);
            let q = self.binding(p + 1, ctx);
            link!(self, p, q);
            // It is the last one: no default, no comma.
            return if k!(self, q) == RParen { q } else { self.fail(q) };
        }
        self.binding(p, ctx)
    }

    // ------------------------------------------------------------------------------------------ statements

    #[inline]
    fn semicolon(&mut self, p: usize) -> usize {
        let k = k!(self, p);
        if k == Semi {
            set!(self, p, SEMI);
            return p + 1;
        }
        if k == RBrace || k == Eof || self.last_in_line(p) {
            return p;
        }
        self.fail(p)
    }

    /// Statements that the engine has no steps for, or `EXPRESSION`.
    #[inline(never)]
    fn stmt_rare(&mut self, p: usize, ctx: u32) -> usize {
        let k0 = k!(self, p);
        match k0 {
            Semi => {
                set!(self, p, EMPTY);
                p + 1
            }
            KwBreak | KwContinue => {
                set!(self, p, if k0 == KwBreak { BREAK } else { CONTINUE });
                let mut q = p + 1;
                if is_name(k!(self, q), ctx) && !self.nl(q) {
                    set!(self, q, LABEL);
                    q += 1;
                }
                let q = self.semicolon(q);
                link!(self, p, q);
                q
            }
            KwDebugger => {
                set!(self, p, DEBUGGER);
                let q = self.semicolon(p + 1);
                link!(self, p, q);
                q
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
                    return self.function(p + 1, p, FN_DECL, AWAIT_CTX, ctx);
                }
                self.ident_stmt(p, ctx)
            }
            KwImport => {
                let k = k!(self, p + 1);
                if k == LParen || k == Dot {
                    return EXPRESSION;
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
            KwLet | KwYield | KwAwait | KwOf | KwFrom | KwAs | KwStatic | IdentEscaped | KwUsing => self.ident_stmt(p, ctx),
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
                    NONE_LEFT => EXPRESSION,
                    // `if (a) type b = c`
                    _ if ctx & ALONE != 0 => self.fail(p),
                    q => q,
                }
            }
            _ => EXPRESSION,
        }
    }
    /// A statement that may start with a contextual keyword, which stands at `p`, or 0.
    #[inline(never)]
    fn word_stmt(&mut self, p: usize, ctx: u32) -> usize {
        // JavaScript has no kind for `using`.
        if matches!(k!(self, p), KwUsing | Ident) {
            return if self.is_using(p) { self.using_stmt(p, ctx) } else { 0 };
        }
        match self.ts_stmt(p, ctx) {
            0 => 0,
            _ if ctx & ALONE != 0 => self.fail(p),
            q => q,
        }
    }
    #[cold]
    fn using_stmt(&mut self, p: usize, ctx: u32) -> usize {
        if ctx & ALONE != 0 {
            return self.fail(p);
        }
        let v = p + (k!(self, p) == KwAwait) as usize;
        let q = self.using_decl(p, ctx);
        let q = self.semicolon(q);
        link!(self, v, q);
        q
    }
    fn ident_stmt(&mut self, p: usize, ctx: u32) -> usize {
        if k!(self, p + 1) == Colon {
            if !is_name(k!(self, p), ctx) {
                return self.fail(p);
            }
            return self.labeled(p, ctx);
        }
        EXPRESSION
    }

    /// What a declaration has in front of `=`, if that is more than a name.
    #[inline(never)]
    fn declarator_name(&mut self, start: usize, ctx: u32) -> usize {
        let mut q = self.binding(start, ctx);
        // A pattern needs a value.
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
        if bare && ctx & AMBIENT == 0 && k!(self, q) != Eq { self.fail(q) } else { q }
    }

    /// `for ( ... )`; returns the position after `)`.
    #[inline(never)]
    fn for_head(&mut self, p: usize, ctx: u32) -> usize {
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
            link!(self, d, q);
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
        self.close(open, q, RParen)
    }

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
/// All links are written, see the lean tape in rdt.rs.
macro_rules! xlink { ($s:expr, $i:expr, $e:expr) => { link!($s, $i, $e) }; }
