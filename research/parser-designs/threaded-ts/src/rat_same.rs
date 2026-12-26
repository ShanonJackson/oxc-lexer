// Functions taken over from the plain recursive descent (`rdt.rs` in the automaton's crate) nearly as they are.

impl Rat {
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
    fn close(&mut self, open: usize, p: usize, kind: u8) -> usize {
        if k!(self, p) != kind {
            return self.fail(p);
        }
        link!(self, open, p);
        link!(self, p, open);
        set!(self, p, CLOSE);
        p + 1
    }

    fn binding(&mut self, p: usize, ctx: u32) -> usize {
        let k = k!(self, p);
        if k == Ident || is_name(k, ctx) {
            set!(self, p, BIND);
            return p + 1;
        }
        match k {
            LBracket => {
                set!(self, p, ARRAY_BIND);
                let e = unsafe { self.names(p, BIND, RBracket) };
                if e != 0 { e + 1 } else { self.binding_list(p, RBracket, ctx) }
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
        if p < self.known {
            let e = self.linked(p);
            // A value that reaches further than what is known holds the error that ended the first reading.
            return if e > self.known { self.fail(self.known) } else { e };
        }
        let q = self.expr(p + 1, BP_COMMA, fresh(ctx));
        link!(self, p, q);
        q
    }

    /// Elements of an array pattern or a parameter list, holes allowed in the former.
    fn binding_list(&mut self, open: usize, closer: u8, ctx: u32) -> usize {
        if closer == RParen {
            let e = unsafe { if self.ts { self.plain_params(open) } else { self.names(open, BIND, RParen) } };
            if e != 0 {
                return e + 1;
            }
        }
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
        let e = unsafe { self.names(open, SHORT_BIND, RBrace) };
        if e != 0 {
            return e + 1;
        }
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
        if p < self.known {
            let e = self.linked(p);
            // A key without its bracket holds the error, and its link was never written.
            return if e >= self.known || k!(self, e) != RBracket || self.linked(e) != p { self.fail(self.known) } else { e + 1 };
        }
        set!(self, p, COMPUTED);
        let q = self.expr(p + 1, BP_COMMA, fresh(ctx));
        self.close(p, q, RBracket)
    }

    #[inline]
    fn is_key(&self, k: u8) -> bool {
        NAMEISH[k as usize] || matches!(k, String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex)
    }

    /// Whether the declaration at `d` in front of `of` or `in` at `q` is one binding without a value.
    /// Annex B adds `for (var a = 1 in b)`.
    fn one_binding(&self, d: usize, q: usize) -> bool {
        let e = if matches!(k!(self, d + 1), LBracket | LBrace) { self.linked(d + 1) + 1 } else { d + 2 };
        e == q || e == d + 2 && k!(self, d) == KwVar && k!(self, q) == KwIn && k!(self, e) == Eq && self.linked(e) == q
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
                // JavaScript has no kind for it.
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

    /// Whether a value or a key in brackets between `open` and `at` reaches further than `at`, the end of the first reading. Then it holds the
    /// error that ended it, see `default` and `computed_key`.
    fn holds(&self, open: usize, at: usize) -> bool {
        (open + 1..at).any(|i| match get!(self, i) {
            DEFAULT => self.linked(i) > at,
            COMPUTED => self.linked(i) >= at,
            _ => false,
        })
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
        // The arguments are not in the middle of the conditional around them.
        let ctx = fresh(ctx);
        let mut q = self.expr(open + 1, BP_COMMA, ctx);
        if k!(self, q) == Comma && k!(self, q + 1) != RParen {
            let c = q;
            set!(self, c, SEP);
            q = self.expr(c + 1, BP_COMMA, ctx);
            xlink!(self, c, q);
        }
        if k!(self, q) == Comma {
            set!(self, q, SEP);
            q += 1;
            xlink!(self, q - 1, q);
        }
        self.close(open, q, RParen)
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
                // Types can hold expressions.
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
            return NOWHERE; // behind an error the tape has links that were never written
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
                    return if inside && !(open > 0 && get!(self, open - 1) == NEW) { open } else { NOWHERE };
                }
                get!(self, open) == INDEX
            }
            _ => false,
        };
        if member { self.chain_start(end) } else { NOWHERE }
    }

    /// Where the operand starts whose chain of `.a`, `[b]`, `(c)` and templates ends in front of `end`.
    /// `NONE` if there is a `?.` in it, or a `new` that is not over yet. Reads the tree backwards.
    fn chain_start(&self, end: usize) -> usize {
        let mut i = end - 1;
        let mut args = 0;
        loop {
            match get!(self, i) {
                NAME if i > 1 && get!(self, i - 1) == DOT => i -= 2,
                NAME => return NOWHERE,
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
                        return NOWHERE;
                    }
                }
                _ => break,
            }
        }
        while i > 0 && get!(self, i - 1) == NEW {
            if args == 0 {
                return NOWHERE;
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
                Eq | Comma | RBracket | RBrace => return p,
                LParen | LBracket | LBrace | TemplateHead | TemplateHeadCooked | JsxLt => self.linked(p) + 1,
                // With type parameters and `implements`, whose commas do not end the element.
                Lt if matches!(get!(self, p), TARGS | TASSERT | TPARAMS) => self.linked(p) + 1,
                KwImplements if get!(self, p) == IMPLEMENTS => {
                    while get!(self, p) != CLASS_BODY {
                        p = if get!(self, p) == TARGS { self.linked(p) + 1 } else { p + 1 };
                    }
                    p
                }
                _ => p + 1,
            };
        }
    }

    fn target_pattern(&mut self, open: usize, ctx: u32) -> usize {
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
        let e = unsafe { self.names(open, if import { SHORT_BIND } else { SHORT }, RBrace) };
        if e != 0 {
            return e + 1;
        }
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

    fn labeled(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, LABEL);
        set!(self, p + 1, LABEL_COLON);
        // A label may name a function, but not where the labelled statement itself could not be one.
        let ctx = if ctx & ALONE == 0 { ctx | ALONE | FN_OK } else { ctx };
        let q = self.stmt(p + 2, ctx);
        xlink!(self, p + 1, q);
        q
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

    /// `a`, `a.b.c` and `this.a`, given that one operand reaches from `start` to `end`.
    #[inline]
    fn is_plain_target(&self, start: usize, end: usize) -> bool {
        let first = get!(self, start);
        if end == start + 1 {
            return first == REF;
        }
        get!(self, end - 1) == NAME && (first == REF || first == THIS) && self.chain <= start as u32
    }

    /// The left side of `+=` and the like, the operand of `++`.
    fn check_target(&mut self, start: usize, end: usize) {
        if !self.is_plain_target(start, end) && !self.is_target(start, end) {
            self.fail(start);
        }
    }
}
