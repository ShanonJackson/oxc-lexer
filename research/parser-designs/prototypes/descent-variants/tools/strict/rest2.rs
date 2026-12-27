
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
            let k = k!(self, p);
            if is_name(k, self.ctx) {
                set!(self, p, BIND);
                return p + 1;
            }
            match k {
                LBracket => {
                    set!(self, p, ARRAY_BIND);
                    self.binding_list(p, RBracket)
                }
                LBrace => self.object_binding(p),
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
            self.binding_list(open, RParen)
        }
    }

    /// Elements of an array pattern or a parameter list, holes allowed in the former.
    #[inline(never)]
    unsafe fn binding_list(&mut self, open: usize, closer: u8) -> usize {
        unsafe {
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = k!(self, p);
                if k == closer {
                    break;
                }
                if k == Comma {
                    if closer != RBracket {
                        return self.fail(p);
                    }
                } else if k == Ellipsis {
                    set!(self, p, REST);
                    let q = self.binding(p + 1);
                    link!(self, p, q);
                    p = q;
                    // It is the last one: no default, no comma.
                    if k!(self, p) != closer {
                        return self.fail(p);
                    }
                } else {
                    p = self.binding(p);
                    p = self.default(p);
                }
                link!(self, sep, p);
                if k!(self, p) != Comma {
                    break;
                }
                set!(self, p, SEP);
                sep = p;
                p += 1;
            }
            link!(self, sep, p);
            self.close(open, p, if closer == RParen { c::RP } else { c::RB })
        }
    }

    #[inline(never)]
    unsafe fn object_binding(&mut self, open: usize) -> usize {
        unsafe {
            let literal = open < self.known && get!(self, open) == OBJECT;
            set!(self, open, OBJECT_BIND);
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = k!(self, p);
                if k == RBrace {
                    break;
                }
                if k == Ellipsis {
                    // A name, and the last one.
                    if !is_name(k!(self, p + 1), self.ctx) || k!(self, p + 2) != RBrace {
                        return self.fail(p + 1);
                    }
                    set!(self, p, REST);
                    set!(self, p + 1, BIND);
                    link!(self, p, p + 2);
                    p += 2;
                } else {
                    let colon;
                    if k == LBracket {
                        colon = self.computed_key(p);
                    } else if k!(self, p + 1) != Colon {
                        if !is_name(k, self.ctx) {
                            return self.fail(p);
                        }
                        set!(self, p, SHORT_BIND);
                        p += 1;
                        colon = 0;
                        self.covers = self.covers.wrapping_sub((literal && k!(self, p) == Eq) as u32);
                    } else {
                        if !is!(k, KEYISH) {
                            return self.fail(p);
                        }
                        set!(self, p, KEY);
                        colon = p + 1;
                    }
                    if colon != 0 {
                        if k!(self, colon) != Colon {
                            return self.fail(colon);
                        }
                        set!(self, colon, PROP_COLON);
                        p = self.binding(colon + 1);
                    }
                    p = self.default(p);
                    if colon != 0 {
                        link!(self, colon, p);
                    }
                }
                link!(self, sep, p);
                if k!(self, p) != Comma {
                    break;
                }
                set!(self, p, SEP);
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
            self.statements(open + 1, L_BLOCK, open)
        }
    }

    /// Every statement that has no step of its own. What holds it is on `top`.
    #[inline(never)]
    unsafe fn stmt_rare(&mut self, p: usize, x: u8) -> usize {
        unsafe {
            let level = lv!(self.top);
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
                    let q = self.statements(p + 1, STOP, self.n + 60);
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
                c::BREAK | c::CONTINUE => {
                    let mut q = p + 1;
                    if is_name(k!(self, q), self.ctx) && !self.nl(q) {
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
                c::CLASS => {
                    if is_body(level) {
                        return self.fail(p);
                    }
                    self.class(p, CLASS_DECL)
                }
                c::ASYNC => {
                    if k!(self, p + 1) == KwFunction && !self.nl(p + 1) {
                        if is_body(level) {
                            return self.fail(p);
                        }
                        return self.function(p + 1, p, FN_DECL, AWAIT_CTX);
                    }
                    self.ident_stmt(p)
                }
                c::IMPORT => {
                    let k = k!(self, p + 1);
                    if k == LParen || k == Dot {
                        return EXPRESSION;
                    }
                    if level != L_PROGRAM || !self.module {
                        return self.fail(p);
                    }
                    self.import(p)
                }
                c::EXPORT => {
                    if level != L_PROGRAM || !self.module {
                        return self.fail(p);
                    }
                    self.export(p)
                }
                c::YIELD | c::AWAIT | c::STATIC => self.ident_stmt(p),
                _ => EXPRESSION,
            }
        }
    }

    /// A keyword used as a name starts a statement.
    unsafe fn ident_stmt(&mut self, p: usize) -> usize {
        unsafe {
            if k!(self, p + 1) == Colon {
                if !is_name(k!(self, p), self.ctx) {
                    return self.fail(p);
                }
                set!(self, p, c::ID);
                return LABELED;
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

    /// `var a = 1, {b} = c` in the head of a `for`: everything up to the terminator, which the caller handles.
    #[inline(always)]
    unsafe fn var_decl(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            let mut sep = p;
            loop {
                let start = q;
                q = self.binding(q);
                if get!(self, q) == c::EQ {
                    set!(self, q, INIT);
                    let e = self.value(q + 1, true);
                    link!(self, q, e);
                    q = e;
                } else if q != start + 1 && (sep != p || !matches!(k!(self, q), KwOf | KwIn)) {
                    // A pattern without a value stands only in the head of a for-in or for-of loop.
                    return self.fail(q);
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
            let wait = get!(self, open) == c::AWAIT;
            if wait {
                if self.ctx & AWAIT_CTX == 0 {
                    return self.fail(open);
                }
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
                q = self.var_decl(q);
                link!(self, d, q);
                iter = matches!(k!(self, q), KwOf | KwIn);
                if iter && !self.one_binding(d, q) {
                    return self.fail(q);
                }
            } else {
                let start = q;
                q = self.expression(q, tab!(T_SEQ_NO_IN));
                let k = k!(self, q);
                if k == KwOf || k == KwIn {
                    iter = true;
                    // `for (let.a of b)` and `for (async of b)` are excluded, they look too much like others.
                    let first = k!(self, start);
                    if k == KwOf && (first == KwLet || first == KwAsync && q == start + 1 && !wait) {
                        return self.fail(start);
                    }
                    self.for_target(start, q);
                }
            }
            if wait && k!(self, q) != KwOf {
                return self.fail(q);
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

    /// Whether the declaration at `d` in front of `of` or `in` at `q` is one binding without a value. Annex B adds `for (var a = 1 in b)`.
    unsafe fn one_binding(&self, d: usize, q: usize) -> bool {
        unsafe {
            if self.err != NO {
                return false;
            }
            let e = if matches!(k!(self, d + 1), LBracket | LBrace) { self.linked(d + 1) + 1 } else { d + 2 };
            e == q || e == d + 2 && k!(self, d) == KwVar && k!(self, q) == KwIn && k!(self, e) == Eq && self.linked(e) == q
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
            let mut default = false;
            let mut q = open + 1;
            loop {
                let clause = q;
                match get!(self, q) {
                    c::CASE => q = self.seq(q + 1),
                    c::DEFAULT if default => return self.fail(q),
                    c::DEFAULT => {
                        default = true;
                        q += 1;
                    }
                    _ => break,
                }
                if get!(self, q) != c::COLON {
                    return self.fail(q);
                }
                set!(self, q, CASE_COLON);
                q += 1;
                q = self.statements(q, L_CLAUSE, self.n + 60);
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
            let mut inner = RETURN_CTX | asy;
            if k!(self, q) == Star {
                set!(self, q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            // The name of a declaration belongs to the code around it, that of an expression to the function.
            if is_name(k!(self, q), if role == FN_DECL { self.ctx } else { inner }) {
                set!(self, q, BIND);
                q += 1;
            } else if role == FN_DECL && !self.is_default_export(anchor) {
                return self.fail(q);
            }
            let q = self.params_and_body(q, inner);
            link!(self, p, q);
            link!(self, anchor, q);
            q
        }
    }
    /// `export default` is in front of `p`: the declaration there needs no name.
    unsafe fn is_default_export(&self, p: usize) -> bool {
        unsafe { p > 0 && get!(self, p - 1) == EXPORT_DEFAULT }
    }

    /// Parameters and body of a method whose first modifier is `first`.
    #[inline(never)]
    unsafe fn method(&mut self, first: usize, open: usize, inner: u32) -> usize {
        unsafe {
            match get!(self, first) {
                GET if k!(self, open + 1) != RParen => self.fail(open + 1),
                SET if k!(self, open) == LParen => {
                    // Exactly one parameter and no rest. The comma behind it is not in the grammar, but V8, acorn and oxc take it.
                    set!(self, open, PARAMS);
                    let old = self.ctx;
                    self.ctx = inner;
                    let q = self.binding(open + 1);
                    let mut q = self.default(q);
                    if k!(self, q) == Comma {
                        set!(self, q, SEP);
                        q += 1;
                        link!(self, q - 1, q);
                    }
                    let q = self.close(open, q, c::RP);
                    if k!(self, q) != LBrace {
                        return self.fail(q);
                    }
                    let q = self.block(q, FNBODY);
                    self.ctx = old;
                    q
                }
                _ => self.params_and_body(open, inner),
            }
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
                if !is_name(k!(self, q), self.ctx) {
                    return self.fail(q);
                }
                set!(self, q, BIND);
                q += 1;
            } else if role == CLASS_DECL && !self.is_default_export(p) {
                return self.fail(q);
            }
            if get!(self, q) == c::EXTENDS {
                let e = self.operand(q + 1);
                // Neither `-a`, `await a` nor `a++`: the grammar has a LeftHandSideExpression here.
                if matches!(get!(self, q + 1), UNARY | PREFIX | AWAIT) || get!(self, e - 1) == POSTFIX {
                    return self.fail(q + 1);
                }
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
            let mut inner = RETURN_CTX;
            if k!(self, q) == KwStatic && !Self::ends_name(k!(self, q + 1)) {
                if k!(self, q + 1) == LBrace {
                    let old = self.ctx;
                    // `await` is no name here, although nothing can be awaited either.
                    self.ctx = AWAIT_CTX;
                    let e = self.block(q + 1, STATIC_BLOCK);
                    self.ctx = old;
                    link!(self, q, e);
                    return e;
                }
                q += 1;
            }
            let first = q;
            if k!(self, q) == KwAsync && !Self::ends_name(k!(self, q + 1)) && !self.nl(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if k!(self, q) == Star {
                set!(self, q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if k!(self, q) == Ident && q == first && !Self::ends_name(k!(self, q + 1)) {
                if self.is_word(q, b"get") && k!(self, q + 1) != Star {
                    set!(self, q, GET);
                    q += 1;
                } else if self.is_word(q, b"set") && k!(self, q + 1) != Star {
                    set!(self, q, SET);
                    q += 1;
                }
            }
            let k = k!(self, q);
            let plain = q == first;
            if k == LBracket {
                q = self.computed_key(q);
            } else if is!(k, KEYISH) || k == PrivateIdent || k == PrivateIdentEscaped {
                set!(self, q, KEY);
                q += 1;
            } else {
                return self.fail(q);
            }
            if get!(self, q) == c::LP {
                return if plain { self.params_and_body(q, inner) } else { self.method(first, q, inner) };
            }
            // `get a;`, `async a = 1`, `*a;`: a field has no modifier but `static`.
            if !plain {
                return self.fail(q);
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

    /// The name of an import or export as the other module knows it.
    fn is_module_name(k: u8) -> bool {
        is!(k, NAMEISH) || k == String || k == StringCooked
    }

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
                if !Self::is_module_name(k) {
                    return self.fail(p);
                }
                let k2 = k!(self, p + 2);
                // What an import makes known is a name, what an export makes known can be any word or a string.
                if k!(self, p + 1) == KwAs && k2 != Comma && k2 != RBrace {
                    if !(if import { is_name(k2, self.ctx) } else { Self::is_module_name(k2) }) {
                        return self.fail(p + 2);
                    }
                    set!(self, p, if import { IMPORTED } else { REF });
                    set!(self, p + 1, AS);
                    set!(self, p + 2, if import { BIND } else { EXPORTED });
                    p += 3;
                } else {
                    if import && !is_name(k, self.ctx) {
                        return self.fail(p);
                    }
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
                let with = p;
                let open = p + 1;
                set!(self, open, ATTRS);
                let mut q = open + 1;
                let mut sep = open;
                loop {
                    if k!(self, q) == RBrace {
                        break;
                    }
                    if !Self::is_module_name(k!(self, q)) || k!(self, q + 1) != Colon || !matches!(k!(self, q + 2), String | StringCooked) {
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
                link!(self, with, p);
            }
            self.semicolon(p)
        }
    }

    unsafe fn import(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            let k = k!(self, q);
            if k != String && k != StringCooked {
                // Whether `*` or `{` comes next: at the start or behind the comma after the default import.
                let mut more = true;
                if is_name(k, self.ctx) && !(k == KwFrom && matches!(k!(self, q + 1), String | StringCooked)) {
                    set!(self, q, BIND);
                    q += 1;
                    more = k!(self, q) == Comma;
                    if more {
                        link!(self, q, q + 1);
                        q += 1;
                    }
                }
                if more {
                    match k!(self, q) {
                        Star => {
                            set!(self, q, STAR);
                            if k!(self, q + 1) != KwAs || !is_name(k!(self, q + 2), self.ctx) {
                                return self.fail(q + 1);
                            }
                            set!(self, q + 1, AS);
                            set!(self, q + 2, BIND);
                            q += 3;
                        }
                        LBrace => q = self.specifiers(q, IMPORT_SPECS),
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
            link!(self, p, e);
            e
        }
    }

    unsafe fn export(&mut self, p: usize) -> usize {
        unsafe {
            let q = p + 1;
            let next = k!(self, q + 1);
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
                        // Without `from` the first names are variables of this module.
                        for i in q + 1..e {
                            if matches!(get!(self, i), REF | SHORT) && !is_name(k!(self, i), self.ctx) {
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
                KwVar | KwConst | KwFunction | KwClass => self.statements(q, STOP_FREE, self.n + 60),
                // Declarations only, not the variables `let` and `async`.
                KwLet if is!(next, IDENTISH) || matches!(next, LBracket | LBrace) => self.statements(q, STOP_FREE, self.n + 60),
                KwAsync if next == KwFunction && !self.nl(q + 1) => self.statements(q, STOP_FREE, self.n + 60),
                _ => return self.fail(q),
            };
            link!(self, p, e);
            e
        }
    }
}
