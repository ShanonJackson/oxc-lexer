    /// `function name(params)`; returns the position of the brace.
    #[inline(never)]
    unsafe fn function_head(&mut self, p: usize, role: u8) -> usize {
        unsafe {
            set!(self, p, role);
            let mut q = p + 1;
            let mut inner = RETURN_CTX;
            if k!(self, q) == Star {
                set!(self, q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            // The name of a declaration belongs to the code around it, that of an expression to the function.
            if get!(self, q) == c::ID || is_name(k!(self, q), if role == FN_DECL { self.ctx } else { inner }) {
                set!(self, q, BIND);
                q += 1;
            } else if role == FN_DECL {
                return self.fail(q);
            }
            if unlikely(get!(self, q) != c::LP) {
                return self.fail(q);
            }
            set!(self, q, PARAMS);
            self.ctx = inner;
            self.params(q)
        }
    }

    /// Line terminator behind token `i`; a space or nothing is the usual case.
    #[inline(always)]
    unsafe fn new_line_behind(&self, i: usize) -> bool {
        unsafe {
            let end = (*self.spans.add(i)).end;
            let gap = (*self.spans.add(i + 1)).start - end;
            unlikely(gap > 1 || *self.src.add(end as usize) <= b'\r') && self.nl(i + 1)
        }
    }

    /// Parameters of an arrow function; returns the position of `=>`.
    #[inline(never)]
    unsafe fn arrow_head(&mut self, open: usize) -> usize {
        unsafe {
            if self.err != NO {
                return self.n;
            }
            set!(self, open, ARROW_PARAMS);
            self.params(open)
        }
    }

    /// The expression behind the `=>` at `p`, where the code around it is async or a generator: `yield` and `await` end here.
    #[inline(never)]
    unsafe fn arrow_value(&mut self, p: usize, no_in: bool) -> usize {
        unsafe { self.arrow_body(p, 0, no_in) }
    }

    /// Every operand that is not a single token or a bracket. `level` is that of the operator that waits for it. `no_in`: the head of a
    /// `for` around it is over at an `in`.
    #[inline(never)]
    unsafe fn primary(&mut self, p: usize, x: u8, level: u32, no_in: bool) -> usize {
        unsafe {
            let free = level < INFIX;
            match x {
                c::NEW => self.new_expr(p),
                c::TH => self.template(p, TPL_HEAD),
                c::CLASS => self.class(p, CLASS_EXPR),
                c::INCDEC => {
                    set!(self, p, PREFIX);
                    let q = self.operand(p + 1);
                    self.check_target(p + 1, q);
                    link!(self, p, q);
                    self.no_target(q)
                }
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => {
                    let q = self.operand(p + 1);
                    if get!(self, q) == c::POW {
                        return self.fail(q);
                    }
                    link!(self, p, q);
                    // Behind `await a++` the operand cannot go on.
                    if get!(self, q - 1) == c::INCDEC && matches!(get!(self, q), c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC | c::TPL) {
                        return q | WHOLE;
                    }
                    self.no_target(q)
                }
                c::YIELD if self.ctx & YIELD_CTX != 0 => {
                    if !free {
                        return self.fail(p);
                    }
                    self.yield_expr(p, no_in) | WHOLE
                }
                c::ASYNC => {
                    let e = self.async_expr(p, no_in);
                    if e & WHOLE != 0 && !free {
                        return self.fail(p);
                    }
                    e
                }
                c::SUPER => {
                    if k!(self, p + 1) != LParen && !self.is_super_property(p) {
                        return self.fail(p + 1);
                    }
                    p + 1
                }
                c::IMPORT => {
                    if k!(self, p + 1) == LParen {
                        set!(self, p, IMPORT_CALL);
                        self.import_args(p + 1)
                    } else {
                        self.meta(p, b"meta")
                    }
                }
                c::PRIV => {
                    set!(self, p, NAME);
                    // `#a in b` stands where a comparison may start, so not behind a tighter operator.
                    if level >= c::REL as u32 && level != COALESCE || k!(self, p + 1) != KwIn {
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
    /// Behind an operand that is no target and no parameter, whatever its last token looks like: `new a`, `await a`, `++a`.
    #[inline(always)]
    unsafe fn no_target(&mut self, q: usize) -> usize {
        unsafe { if matches!(get!(self, q), c::EQ | c::ASOP | c::ARROW) { self.fail(q) } else { q } }
    }

    /// `super.a` or `super[a]`, but not `super.#a`.
    unsafe fn is_super_property(&self, p: usize) -> bool {
        unsafe { k!(self, p + 1) == LBracket || k!(self, p + 1) == Dot && !matches!(k!(self, p + 2), PrivateIdent | PrivateIdentEscaped) }
    }

    /// `new.target` or `import.meta`.
    unsafe fn meta(&mut self, p: usize, name: &[u8]) -> usize {
        unsafe {
            if k!(self, p + 1) != Dot || !self.is_word(p + 2, name) {
                return self.fail(p + 1);
            }
            set!(self, p, META);
            set!(self, p + 1, DOT);
            set!(self, p + 2, NAME);
            p + 3
        }
    }

    /// The arguments of `import(..)`: one or two, without spread.
    unsafe fn import_args(&mut self, open: usize) -> usize {
        unsafe {
            set!(self, open, CALL);
            let mut q = self.one(open + 1);
            if k!(self, q) == Comma && k!(self, q + 1) != RParen {
                let c = q;
                set!(self, c, SEP);
                q = self.one(c + 1);
                link!(self, c, q);
            }
            if k!(self, q) == Comma {
                set!(self, q, SEP);
                q += 1;
                link!(self, q - 1, q);
            }
            self.close(open, q, c::RP)
        }
    }

    /// Reads `( params ) => body` from `(`; `anchor` is `async`. The parameters have been read as arguments before.
    #[inline(never)]
    unsafe fn arrow_params(&mut self, p: usize, asy: u32, anchor: usize, no_in: bool) -> usize {
        unsafe {
            if self.err != NO {
                return self.n | WHOLE;
            }
            set!(self, p, ARROW_PARAMS);
            let old = self.ctx;
            self.ctx = (old & (YIELD_CTX | AWAIT_CTX)) | asy;
            let q = self.params(p);
            self.ctx = old;
            if get!(self, q) != c::ARROW {
                return self.fail(q);
            }
            let q = self.arrow_body(q, asy, no_in);
            link!(self, anchor, q);
            q | WHOLE
        }
    }

    /// `p` is `=>`.
    unsafe fn arrow_body(&mut self, p: usize, asy: u32, no_in: bool) -> usize {
        unsafe {
            if self.nl(p) {
                return self.fail(p);
            }
            let old = self.ctx;
            // `yield` and, unless the arrow is async, `await` of the code around it end here.
            let q = if get!(self, p + 1) == c::LC {
                self.ctx = RETURN_CTX | asy;
                self.block(p + 1, FNBODY)
            } else {
                self.ctx = asy;
                self.value(p + 1, no_in)
            };
            self.ctx = old;
            link!(self, p, q);
            q
        }
    }

    /// Whether the arguments from `open` to `end` use `await` as a name, leaving out the places where it is one in any case: functions,
    /// the bodies of arrow functions, class fields.
    #[cold]
    unsafe fn has_await(&self, open: usize, end: usize) -> bool {
        unsafe {
            let mut i = if self.err == NO { open + 1 } else { end };
            while i < end {
                let role = self.norm(i);
                if k!(self, i) == KwAwait && role != NAME && role != KEY {
                    return true;
                }
                i = match role {
                    FN_EXPR => {
                        while self.norm(i) != PARAMS {
                            i += 1;
                        }
                        i
                    }
                    PARAMS => self.linked(self.linked(i) + 1) + 1,
                    // Those of an async arrow function have been searched when it was read.
                    ARROW_PARAMS if self.norm(i - 1) == ASYNC => self.linked(i) + 1,
                    ARROW | FIELD => self.linked(i),
                    STATIC_BLOCK => self.linked(i) + 1,
                    _ => i + 1,
                };
            }
            false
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
            if is_name(k, self.ctx) {
                if next == Comma || next == RBrace {
                    set!(self, p, SHORT);
                    return p + 1;
                }
                if next == Eq {
                    set!(self, p, SHORT);
                    set!(self, p + 1, DEFAULT);
                    self.covers += 1;
                    self.cover = p as u32 + 1;
                    let q = self.one(p + 2);
                    link!(self, p + 1, q);
                    return q;
                }
            }
            let mut q = p;
            let mut inner = RETURN_CTX;
            if k == KwAsync && !Self::ends_name(next) && !self.nl(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if k!(self, q) == Star {
                set!(self, q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if k!(self, q) == Ident && q == p && !Self::ends_name(k!(self, q + 1)) {
                if self.is_word(q, b"get") {
                    set!(self, q, GET);
                    q += 1;
                } else if self.is_word(q, b"set") {
                    set!(self, q, SET);
                    q += 1;
                }
            }
            let k = k!(self, q);
            let plain = q == p;
            if k == LBracket {
                q = self.computed_key(q);
            } else if is!(k, KEYISH) {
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
                let e = self.one(q + 1);
                link!(self, q, e);
                return e;
            }
            if plain { self.params_and_body(q, inner) } else { self.method(p, q, inner) }
        }
    }

    /// `[ expression ]` as a key, returns the position after `]`.
    unsafe fn computed_key(&mut self, p: usize) -> usize {
        unsafe {
            if p < self.known {
                return self.linked(p) + 1;
            }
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

    unsafe fn yield_expr(&mut self, p: usize, no_in: bool) -> usize {
        unsafe {
            let mut q = p + 1;
            if !self.nl(q) {
                let k = k!(self, q);
                if k == Star {
                    set!(self, q, YIELD_STAR);
                    q = self.value(q + 1, no_in);
                } else if !matches!(k, RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | TemplateMiddle | TemplateTail | TemplateMiddleCooked | TemplateTailCooked) {
                    q = self.value(q, no_in);
                }
            }
            link!(self, p, q);
            q
        }
    }

    unsafe fn async_expr(&mut self, p: usize, no_in: bool) -> usize {
        unsafe {
            let k1 = k!(self, p + 1);
            if k1 == Arrow {
                set!(self, p, BIND);
                return self.arrow_body(p + 1, 0, no_in) | WHOLE;
            }
            if !self.nl(p + 1) {
                if k1 == KwFunction {
                    return self.function(p + 1, p, FN_EXPR, AWAIT_CTX);
                }
                if is_name(k1, self.ctx | AWAIT_CTX) && k!(self, p + 2) == Arrow {
                    set!(self, p + 1, BIND);
                    let q = self.arrow_body(p + 2, AWAIT_CTX, no_in);
                    link!(self, p, q);
                    return q | WHOLE;
                }
                if k1 == LParen {
                    set!(self, p, c::ID);
                    set!(self, p + 1, CALL);
                    let q = self.args(p + 1);
                    if get!(self, q) == c::ARROW {
                        // `await` can be a name in arguments, but not in these parameters.
                        if self.ctx & AWAIT_CTX == 0 && self.has_await(p + 1, q) {
                            return self.fail(p);
                        }
                        self.known = q;
                        set!(self, p, ASYNC);
                        return self.arrow_params(p + 1, AWAIT_CTX, p, no_in);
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
                return self.meta(p, b"target");
            }
            let c = p + 1;
            let x = get!(self, c);
            let mut q = match x {
                c::TPL | c::ID | c::STR | c::NUM | c::LIT | c::THIS => c + 1,
                c::ASYNC if k!(self, c + 1) == KwFunction && !self.nl(c + 1) => self.function(c + 1, c, FN_EXPR, AWAIT_CTX),
                c::LET | c::STATIC | c::ASYNC | c::AWAIT | c::YIELD if is_name(k!(self, c), self.ctx) => {
                    set!(self, c, c::ID);
                    c + 1
                }
                c::NEW => self.new_expr(c),
                c::LP => {
                    set!(self, c, GROUP);
                    self.group(c)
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
                c::SUPER if self.is_super_property(c) => c + 1,
                c::IMPORT => self.meta(c, b"meta"),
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
                    c::LB => q = self.index(q),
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
                    // `new a` is nothing to assign to.
                    c::INCDEC if !self.nl(q) => return self.fail(q),
                    _ => {
                        self.no_target(q);
                        break;
                    }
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
                c::INCDEC | c::PRIV => return self.primary(p, x, UNARY_LV, false),
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => return self.primary(p, x, UNARY_LV, false) & !WHOLE,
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
                    let q = self.primary(p, x, UNARY_LV, false);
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
            let mut chain = false;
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
                    c::LB => p = self.index(p),
                    c::QDOT => {
                        chain = true;
                        match get!(self, p + 1) {
                            c::QNAME => p += 2,
                            c::LP | c::LB => p += 1,
                            _ => return self.fail(p + 1),
                        }
                    }
                    c::INCDEC => {
                        if self.nl(p) {
                            return p;
                        }
                        if get!(self, p - 1) != c::ID && self.target_start(p) == NONE {
                            return self.fail(p);
                        }
                        return p + 1;
                    }
                    // `a?.b` cannot be a tag
                    c::TPL | c::TH if chain => return self.fail(p),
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

    // ------------------------------------------------------------------------------------------ targets

    /// The left side of the `=` or `op=` at `p`, with no operator in front of it, if it does not end with a name or an index.
    #[inline(never)]
    unsafe fn target_of(&mut self, p: usize, x: u8) {
        unsafe {
            if self.err != NO {
                return;
            }
            if x == c::EQ && matches!(get!(self, p - 1), c::RB | c::RC) {
                let open = self.linked(p - 1);
                if matches!(get!(self, open), ARRAY | OBJECT) {
                    self.known = p;
                    self.target_pattern(open);
                    return;
                }
            }
            if self.target_start(p) == NONE {
                self.fail(p);
            }
        }
    }

    /// Any target behind `for (`, where all kinds of expressions can reach from `start` to `end`.
    unsafe fn for_target(&mut self, start: usize, end: usize) {
        unsafe {
            if self.err != NO {
                return;
            }
            let k = k!(self, start);
            if (k == LBracket || k == LBrace) && self.linked(start) == end - 1 {
                self.known = end;
                self.target_pattern(start);
            } else if self.target_start(end) != start {
                self.fail(start);
            }
        }
    }

    /// The operand of `++`.
    unsafe fn check_target(&mut self, start: usize, end: usize) {
        unsafe {
            if !(end == start + 1 && get!(self, start) == c::ID) && self.target_start(end) != start {
                self.fail(start);
            }
        }
    }

    /// Where the target in front of `end` starts: an identifier, a member expression, or either in parentheses. `NONE` if there is no such
    /// thing.
    #[inline(never)]
    unsafe fn target_start(&self, mut end: usize) -> usize {
        unsafe {
            if self.err != NO {
                return NONE; // behind an error the tape has links that were never written
            }
            // `((a.b))`
            let whole = end;
            while self.norm(end - 1) == CLOSE && self.norm(self.linked(end - 1)) == GROUP {
                end -= 1;
            }
            let member = match self.norm(end - 1) {
                REF => true,
                NAME => end > 2 && self.norm(end - 2) == DOT && self.norm(end - 3) != META,
                CLOSE => self.norm(self.linked(end - 1)) == INDEX,
                _ => false,
            };
            let mut start = if member { self.chain_start(end) } else { NONE };
            while end != whole && start != NONE {
                let open = self.linked(end);
                start = if open + 1 == start && !(open > 0 && self.norm(open - 1) == NEW) { open } else { NONE };
                end += 1;
            }
            start
        }
    }

    /// Where the operand starts whose chain of `.a`, `[b]`, `(c)` and templates ends in front of `end`. `NONE` if there is a `?.` in it, or a
    /// `new` that is not over yet. Reads the tree backwards.
    unsafe fn chain_start(&self, end: usize) -> usize {
        unsafe {
            let mut i = end - 1;
            let mut args = 0;
            loop {
                match self.norm(i) {
                    NAME if i > 1 && self.norm(i - 1) == DOT => i -= 2,
                    NAME => return NONE,
                    TAGGED => i -= 1,
                    CLOSE | TPL_TAIL => {
                        let open = self.linked(i);
                        match self.norm(open) {
                            INDEX | CALL | TAG_HEAD => {}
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
                        if self.norm(i) == QDOT {
                            return NONE;
                        }
                    }
                    _ => break,
                }
            }
            while i > 0 && self.norm(i - 1) == NEW {
                if args == 0 {
                    return NONE;
                }
                args -= 1;
                i -= 1;
            }
            i
        }
    }

    /// The first token of the function whose body opens at `open`.
    unsafe fn function_start(&self, open: usize) -> usize {
        unsafe {
            let mut i = self.linked(open - 1) - 1;
            while self.norm(i) != FN_EXPR {
                i -= 1;
            }
            if i > 0 && self.norm(i - 1) == ASYNC { i - 1 } else { i }
        }
    }

    /// The `class` whose body opens at `open`.
    unsafe fn class_start(&self, open: usize) -> usize {
        unsafe {
            let end = self.linked(open) + 1;
            let mut i = open - 1;
            while self.norm(i) != CLASS_EXPR || self.linked(i) != end {
                if matches!(self.norm(i), CLOSE | TPL_TAIL) {
                    i = self.linked(i);
                }
                i -= 1;
            }
            i
        }
    }

    /// An element of an assignment pattern; the literal around it has been read.
    unsafe fn target(&mut self, p: usize) -> usize {
        unsafe {
            let q = self.element_end(p);
            let k = k!(self, p);
            if (k == LBracket || k == LBrace) && self.linked(p) == q - 1 {
                // A pattern itself. With a default value it has been one before.
                return if matches!(get!(self, p), ARRAY_TGT | OBJECT_TGT) { q } else { self.target_pattern(p) };
            }
            if self.target_start(q) != p { self.fail(p) } else { q }
        }
    }

    /// Where the element of a literal that starts at `p` ends, or where its `=` is.
    unsafe fn element_end(&self, mut p: usize) -> usize {
        unsafe {
            loop {
                p = match k!(self, p) {
                    Eq | Comma | RBracket | RBrace => return p,
                    LParen | LBracket | LBrace | TemplateHead | TemplateHeadCooked => self.linked(p) + 1,
                    _ => p + 1,
                };
            }
        }
    }

    /// The literal at `open`, which has been read, as an assignment pattern.
    unsafe fn target_pattern(&mut self, open: usize) -> usize {
        unsafe {
            if self.err != NO {
                return self.n;
            }
            let array = k!(self, open) == LBracket;
            let closer = if array { RBracket } else { RBrace };
            let literal = get!(self, open) == OBJECT;
            set!(self, open, if array { ARRAY_TGT } else { OBJECT_TGT });
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = k!(self, p);
                if k == closer {
                    break;
                }
                if k == Ellipsis {
                    set!(self, p, REST);
                    let q = self.target(p + 1);
                    link!(self, p, q);
                    // Nothing may follow, and an object's rest is no pattern.
                    if k!(self, q) != closer || !array && matches!(get!(self, p + 1), ARRAY_TGT | OBJECT_TGT) {
                        return self.fail(q);
                    }
                    p = q;
                } else if array {
                    if k != Comma {
                        p = self.target(p);
                    }
                    p = self.default(p);
                } else {
                    let colon;
                    if k == LBracket {
                        colon = self.computed_key(p);
                    } else if k!(self, p + 1) == Colon {
                        if !is!(k, KEYISH) {
                            return self.fail(p);
                        }
                        set!(self, p, KEY);
                        colon = p + 1;
                    } else {
                        if !is_name(k, self.ctx) {
                            return self.fail(p);
                        }
                        set!(self, p, SHORT);
                        p += 1;
                        colon = 0;
                        self.covers = self.covers.wrapping_sub((literal && k!(self, p) == Eq) as u32);
                    }
                    if colon != 0 {
                        if k!(self, colon) != Colon {
                            return self.fail(colon);
                        }
                        set!(self, colon, PROP_COLON);
                        p = self.target(colon + 1);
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
            self.close(open, p, if array { c::RB } else { c::RC })
        }
    }

    /// The `= value` that may follow an element of a pattern.
    #[inline(always)]
    unsafe fn default(&mut self, p: usize) -> usize {
        unsafe { if k!(self, p) == Eq { self.default_value(p) } else { p } }
    }
    #[inline(never)]
    unsafe fn default_value(&mut self, p: usize) -> usize {
        unsafe {
            set!(self, p, DEFAULT);
            if p < self.known {
                return self.linked(p);
            }
            let q = self.one(p + 1);
            link!(self, p, q);
            q
        }
    }
