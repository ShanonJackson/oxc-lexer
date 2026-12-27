impl Tail {
    /// Classes again for tokens that are read a second time.
    #[inline(never)]
    unsafe fn again(&mut self, from: usize, to: usize) {
        unsafe {
            for i in from..to {
                self.set(i, class_of(self.kind(i), *self.kinds.add(i).sub(1)));
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn fail(&mut self, i: usize) -> usize {
        if self.err == NONE_AT {
            self.err = i.min(self.n) as u32;
        }
        self.n
    }

    /// Line terminator between tokens `i - 1` and `i`.
    #[inline(never)]
    unsafe fn new_line(&self, i: usize) -> bool {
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

    /// `function name(params)`; returns the position of the brace.
    #[inline(never)]
    unsafe fn function_head(&mut self, p: usize, role: u8) -> usize {
        unsafe {
            self.set(p, role);
            let mut q = p + 1;
            let mut inner = 0;
            if self.kind(q) == Star {
                self.set(q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            if is(self.kind(q), IDENTISH) {
                self.set(q, BIND);
                q += 1;
            }
            if unlikely(self.at(q) != c::LP) {
                return self.fail(q);
            }
            self.set(q, PARAMS);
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
            unlikely(gap > 1 || *self.src.add(end as usize) <= b'\r') && self.new_line(i + 1)
        }
    }

    /// Whether the operand that starts at `i` stands alone: `new a => b` has a longer one.
    unsafe fn alone(&self, i: usize) -> bool {
        unsafe { i == 0 || !matches!(self.at(i - 1), NEW | PREFIX | AWAIT) }
    }

    /// The group from `open` to `end` turned out to be parameters.
    #[inline(never)]
    unsafe fn regroup(&mut self, open: usize, end: usize) {
        unsafe {
            self.again(open + 1, end);
            if self.cover != NONE_AT && self.cover as usize > open {
                self.cover = NONE_AT;
            }
        }
    }

    /// Parameters of an arrow function; returns the position of `=>`.
    #[inline(never)]
    unsafe fn arrow_head(&mut self, open: usize) -> usize {
        unsafe {
            self.set(open, ARROW_PARAMS);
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
                    self.set(p, PREFIX);
                    let q = self.operand(p + 1);
                    self.check_simple_target(p + 1, q);
                    self.link(p, q);
                    q
                }
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => {
                    if free && self.kind(p + 1) == Arrow {
                        self.set(p, c::ID);
                        return p + 1;
                    }
                    let q = self.operand(p + 1);
                    if self.at(q) == c::POW {
                        return self.fail(q);
                    }
                    self.link(p, q);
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
                    if !matches!(self.at(p + 1), c::DOT | c::LP | c::LB) {
                        return self.fail(p + 1);
                    }
                    p + 1
                }
                c::IMPORT => {
                    if self.at(p + 1) == c::LP {
                        self.set(p, IMPORT_CALL);
                        p + 1
                    } else if self.at(p + 1) == c::DOT {
                        self.set(p, META);
                        self.set(p + 2, NAME);
                        p + 3
                    } else {
                        self.fail(p)
                    }
                }
                c::PRIV => {
                    self.set(p, NAME);
                    if self.kind(p + 1) != KwIn {
                        return self.fail(p + 1);
                    }
                    p + 1
                }
                c::LET | c::STATIC | c::YIELD | c::AWAIT => {
                    self.set(p, c::ID);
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
            self.set(p, ARROW_PARAMS);
            let old = self.ctx;
            self.ctx = (old & (YIELD_CTX | AWAIT_CTX)) | asy;
            let q = self.params(p);
            self.ctx = old;
            if self.at(q) != c::ARROW {
                return self.fail(q);
            }
            let q = self.arrow_body(q, asy);
            if anchor != p {
                self.link(anchor, q);
            }
            q | WHOLE
        }
    }

    /// `p` is `=>`.
    unsafe fn arrow_body(&mut self, p: usize, asy: u32) -> usize {
        unsafe {
            if self.new_line(p) {
                return self.fail(p);
            }
            let old = self.ctx;
            self.ctx = (old & YIELD_CTX) | asy | if asy == 0 { old & AWAIT_CTX } else { 0 };
            let q = if self.at(p + 1) == c::LC {
                self.ctx &= !YIELD_CTX;
                self.block(p + 1, FNBODY)
            } else {
                self.one(p + 1)
            };
            self.ctx = old;
            self.link(p, q);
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
            let x = self.at(p);
            let k = self.kind(p);
            let next = self.kind(p + 1);
            if x == c::RC {
                return p;
            }
            if x == c::SPREAD {
                let q = self.one(p + 1);
                self.link(p, q);
                return q;
            }
            if is(k, IDENTISH) {
                if next == Comma || next == RBrace {
                    self.set(p, SHORT);
                    return p + 1;
                }
                if next == Eq {
                    self.set(p, SHORT);
                    self.set(p + 1, DEFAULT);
                    self.cover = self.cover.min(p as u32 + 1);
                    let q = self.one(p + 2);
                    self.link(p + 1, q);
                    return q;
                }
            }
            let mut q = p;
            let mut inner = 0;
            if k == KwAsync && !Self::ends_name(next) && !self.new_line(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if self.kind(q) == Star {
                self.set(q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if self.kind(q) == Ident && !Self::ends_name(self.kind(q + 1)) {
                if self.is_text(q, b"get") {
                    self.set(q, GET);
                    q += 1;
                } else if self.is_text(q, b"set") {
                    self.set(q, SET);
                    q += 1;
                }
            }
            let k = self.kind(q);
            if k == LBracket {
                q = self.computed_key(q);
            } else if is(k, KEYISH) {
                self.set(q, KEY);
                q += 1;
            } else {
                return self.fail(q);
            }
            if self.kind(q) == Colon {
                self.set(q, PROP_COLON);
                let e = self.one(q + 1);
                self.link(q, e);
                return e;
            }
            self.params_and_body(q, inner)
        }
    }

    /// `[ expression ]` as a key, returns the position after `]`.
    unsafe fn computed_key(&mut self, p: usize) -> usize {
        unsafe {
            self.set(p, COMPUTED);
            let q = self.one(p + 1);
            self.close(p, q, c::RB)
        }
    }

    #[inline(always)]
    unsafe fn close(&mut self, open: usize, p: usize, class: u8) -> usize {
        unsafe {
            if unlikely(self.at(p) != class) {
                return self.fail(p);
            }
            self.pair(open, p);
            p + 1
        }
    }

    unsafe fn yield_expr(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            if !self.new_line(q) {
                let k = self.kind(q);
                if k == Star {
                    self.set(q, YIELD_STAR);
                    q = self.one(q + 1);
                } else if !matches!(k, RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | KwOf | TemplateMiddle | TemplateTail | TemplateMiddleCooked | TemplateTailCooked) {
                    q = self.one(q);
                }
            }
            self.link(p, q);
            q
        }
    }

    unsafe fn async_expr(&mut self, p: usize) -> usize {
        unsafe {
            let k1 = self.kind(p + 1);
            if k1 == Arrow {
                self.set(p, BIND);
                return self.arrow_body(p + 1, 0) | WHOLE;
            }
            if !self.new_line(p + 1) {
                if k1 == KwFunction {
                    return self.function(p + 1, p, FN_EXPR, AWAIT_CTX);
                }
                if is(k1, IDENTISH) && self.kind(p + 2) == Arrow {
                    self.set(p + 1, BIND);
                    let q = self.arrow_body(p + 2, AWAIT_CTX);
                    self.link(p, q);
                    return q | WHOLE;
                }
                if k1 == LParen {
                    self.set(p, c::ID);
                    self.set(p + 1, CALL);
                    let cover = self.cover;
                    self.cover = NONE_AT;
                    let q = self.args(p + 1);
                    if self.at(q) == c::ARROW {
                        self.cover = cover;
                        self.again(p + 2, q);
                        self.set(p, ASYNC);
                        return self.arrow_params(p + 1, AWAIT_CTX, p);
                    }
                    if cover != NONE_AT {
                        self.cover = cover;
                    }
                    return q;
                }
            }
            self.set(p, c::ID);
            p + 1
        }
    }

    #[inline(never)]
    unsafe fn template(&mut self, head: usize, role: u8) -> usize {
        unsafe {
            self.set(head, role);
            let mut part = head;
            let mut p = head;
            loop {
                p = self.seq(p + 1);
                if part != head {
                    self.link(part, p);
                }
                match self.at(p) {
                    c::TM => part = p,
                    c::TT => {
                        self.link(p, head);
                        self.link(head, p);
                        return p + 1;
                    }
                    _ => return self.fail(p),
                }
            }
        }
    }

    unsafe fn new_expr(&mut self, p: usize) -> usize {
        unsafe {
            if self.at(p + 1) == c::DOT {
                self.set(p, META);
                self.set(p + 2, NAME);
                return p + 3;
            }
            let c = p + 1;
            let x = self.at(c);
            let mut q = match x {
                c::TPL | c::ID | c::STR | c::NUM | c::LIT | c::THIS => c + 1,
                c::LET | c::STATIC | c::ASYNC | c::AWAIT => {
                    self.set(c, c::ID);
                    c + 1
                }
                c::NEW => self.new_expr(c),
                c::LP => {
                    self.set(c, GROUP);
                    self.group(c)
                }
                c::FN => self.function(c, c, FN_EXPR, 0),
                c::CLASS => self.class(c, CLASS_EXPR),
                c::LB => {
                    self.set(c, ARRAY);
                    self.array(c)
                }
                c::LC => {
                    self.set(c, OBJECT);
                    self.object(c)
                }
                c::SUPER => c + 1,
                c::IMPORT if self.at(c + 1) == c::DOT => {
                    self.set(c, META);
                    self.set(c + 2, NAME);
                    c + 3
                }
                c::TH => self.template(c, TPL_HEAD),
                _ => return self.fail(c),
            };
            loop {
                match self.at(q) {
                    c::DOT => {
                        if self.at(q + 1) != c::NAME {
                            return self.fail(q + 1);
                        }
                        q += 2;
                    }
                    c::LB => q = self.index(q),
                    c::TPL => {
                        self.set(q, TAGGED);
                        q += 1;
                    }
                    c::TH => q = self.template(q, TAG_HEAD),
                    c::LP => {
                        self.set(q, NEWARGS);
                        q = self.args(q);
                        break;
                    }
                    c::QDOT => return self.fail(q),
                    c::EQ | c::ASOP if q == c + 1 => return self.fail(q),
                    _ => break,
                }
            }
            self.link(p, q);
            q
        }
    }

    /// A unary expression for code that needs one alone: prefix operators, a primary expression, its postfix chain.
    #[inline(never)]
    unsafe fn operand(&mut self, p: usize) -> usize {
        unsafe {
            let x = self.at(p);
            let q = match x {
                c::TPL..=c::THIS => p + 1,
                c::UNOP | c::ADD => {
                    self.set(p, UNARY);
                    let q = self.operand(p + 1);
                    if self.at(q) == c::POW {
                        return self.fail(q);
                    }
                    self.link(p, q);
                    return q;
                }
                c::INCDEC | c::PRIV => return self.primary(p, x, false),
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => return self.primary(p, x, false),
                c::LP => {
                    self.set(p, GROUP);
                    self.group(p)
                }
                c::LB => {
                    self.set(p, ARRAY);
                    self.array(p)
                }
                c::LC => {
                    self.set(p, OBJECT);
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
                match self.at(p) {
                    c::DOT => {
                        if self.at(p + 1) != c::NAME {
                            return self.fail(p + 1);
                        }
                        p += 2;
                    }
                    c::LP => {
                        self.set(p, CALL);
                        p = self.args(p);
                    }
                    c::LB => p = self.index(p),
                    c::QDOT => match self.at(p + 1) {
                        c::QNAME => p += 2,
                        c::LP | c::LB => p += 1,
                        _ => return self.fail(p + 1),
                    },
                    c::INCDEC => {
                        if self.new_line(p) {
                            return p;
                        }
                        if !matches!(self.at(p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
                            return self.fail(p);
                        }
                        return p + 1;
                    }
                    c::TPL => {
                        self.set(p, TAGGED);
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
            let last = self.at(p - 1);
            if last == c::NAME {
                return;
            }
            if matches!(last, c::RP | c::RB | c::RC) {
                let open = *self.links.add(p - 1) as usize;
                let what = self.at(open);
                if what == c::LB {
                    return;
                }
                let alone = open == 0 || self.at(open - 1) != NEW;
                if x == c::EQ && alone && matches!(what, ARRAY | OBJECT) {
                    let old = self.cover;
                    self.cover = NONE_AT;
                    self.again(open, p);
                    let q = self.target_pattern(open);
                    self.cover = if old != NONE_AT && (old as usize) < open { old } else { NONE_AT };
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
            let last = self.at(end - 1);
            if end == start + 1 {
                if last != c::ID {
                    self.fail(start);
                }
                return;
            }
            if matches!(self.at(start), UNARY | PREFIX | AWAIT) {
                self.fail(start);
                return;
            }
            if last == c::NAME {
                return;
            }
            if matches!(last, c::RP | c::RB | c::RC) {
                let open = *self.links.add(end - 1) as usize;
                if self.at(open) == c::LB {
                    return;
                }
                if open == start && self.kind(start) == LParen {
                    self.check_simple_target(start + 1, end - 1);
                    return;
                }
            }
            self.fail(start);
        }
    }

    unsafe fn target(&mut self, p: usize) -> usize {
        unsafe {
            let k = self.kind(p);
            let q = self.operand(p);
            if (k == LBracket || k == LBrace) && *self.links.add(p) as usize == q - 1 {
                self.again(p, q);
                return self.target_pattern(p);
            }
            self.check_simple_target(p, q);
            q
        }
    }

    unsafe fn target_pattern(&mut self, open: usize) -> usize {
        unsafe {
            let array = self.kind(open) == LBracket;
            let closer = if array { c::RB } else { c::RC };
            self.set(open, if array { ARRAY_TGT } else { OBJECT_TGT });
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let x = self.at(p);
                if x == closer {
                    break;
                }
                if x == c::SPREAD {
                    self.set(p, REST);
                    let q = self.target(p + 1);
                    self.link(p, q);
                    p = q;
                } else if array {
                    if x != c::COMMA {
                        p = self.target(p);
                    }
                    if self.at(p) == c::EQ {
                        p = self.default_value(p);
                    }
                } else {
                    let colon;
                    if x == c::LB {
                        colon = self.computed_key(p);
                    } else if self.at(p + 1) == c::COLON {
                        self.set(p, KEY);
                        colon = p + 1;
                    } else {
                        if !is(self.kind(p), IDENTISH) {
                            return self.fail(p);
                        }
                        self.set(p, SHORT);
                        p += 1;
                        colon = 0;
                    }
                    if colon != 0 {
                        if self.at(colon) != c::COLON {
                            return self.fail(colon);
                        }
                        self.set(colon, PROP_COLON);
                        p = self.target(colon + 1);
                    }
                    if self.at(p) == c::EQ {
                        p = self.default_value(p);
                    }
                    if colon != 0 {
                        self.link(colon, p);
                    }
                }
                self.link(sep, p);
                if self.at(p) != c::COMMA {
                    break;
                }
                sep = p;
                p += 1;
            }
            self.link(sep, p);
            self.close(open, p, closer)
        }
    }

    /// `= value` of a binding or target.
    #[inline(never)]
    unsafe fn default_value(&mut self, p: usize) -> usize {
        unsafe {
            self.set(p, DEFAULT);
            let q = self.one(p + 1);
            self.link(p, q);
            q
        }
    }

    // ------------------------------------------------------------------------------------------ bindings

    #[inline(always)]
    unsafe fn binding(&mut self, p: usize) -> usize {
        unsafe {
            if likely(self.at(p) == c::ID) {
                self.set(p, BIND);
                return p + 1;
            }
            self.binding_rare(p)
        }
    }

    #[inline(never)]
    unsafe fn binding_rare(&mut self, p: usize) -> usize {
        unsafe {
            if is(self.kind(p), IDENTISH) {
                self.set(p, BIND);
                return p + 1;
            }
            match self.at(p) {
                c::LB => {
                    self.set(p, ARRAY_BIND);
                    self.binding_list(p, c::RB)
                }
                c::LC => self.object_binding(p),
                _ => self.fail(p),
            }
        }
    }

    /// `( a, b )` of a function; returns the position behind it. Almost always up to four plain names, which are read at once.
    #[inline(always)]
    unsafe fn params(&mut self, open: usize) -> usize {
        unsafe {
            // Eight tokens as bytes, the first one lowest
            const NAMES: u64 = u64::from_le_bytes([c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA]);
            const ROLES: u64 = u64::from_le_bytes([BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP]);
            let first = open + 1;
            let to = self.roles.add(first).cast::<u64>();
            let x = u64::from_le(to.read_unaligned());
            // How many tokens fit `a, b, c, ...`; a closer behind a name or behind nothing ends the list
            let differ = x ^ NAMES;
            let bits = differ.trailing_zeros() & !7;
            let len = bits as usize / 8;
            if likely(differ != 0 && (x >> bits) as u8 == c::RP && (len == 0 || len % 2 == 1)) {
                let inside = (1 << bits) - 1;
                to.write_unaligned((x ^ (NAMES ^ ROLES) & inside).to_le());
                // A comma links to the next one. What is written behind the list is written again later.
                for i in first..first + 8 {
                    self.link(i, i + 2);
                }
                let close = first + len;
                self.pair(open, close);
                return close + 1;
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
                let x = self.at(p);
                if x == closer {
                    break;
                }
                if x == c::COMMA {
                    if closer != c::RB {
                        return self.fail(p);
                    }
                } else {
                    if x == c::SPREAD {
                        self.set(p, REST);
                        let q = self.binding(p + 1);
                        self.link(p, q);
                        p = q;
                    } else {
                        p = self.binding(p);
                    }
                    if self.at(p) == c::EQ {
                        p = self.default_value(p);
                    }
                }
                self.link(sep, p);
                if self.at(p) != c::COMMA {
                    break;
                }
                sep = p;
                p += 1;
            }
            self.link(sep, p);
            self.close(open, p, closer)
        }
    }

    #[inline(never)]
    unsafe fn object_binding(&mut self, open: usize) -> usize {
        unsafe {
            self.set(open, OBJECT_BIND);
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let x = self.at(p);
                if x == c::RC {
                    break;
                }
                if x == c::SPREAD {
                    self.set(p, REST);
                    let q = self.binding(p + 1);
                    self.link(p, q);
                    p = q;
                } else {
                    let k = self.kind(p);
                    let colon;
                    if x == c::LB {
                        colon = self.computed_key(p);
                    } else if self.at(p + 1) != c::COLON {
                        if !is(k, IDENTISH) {
                            return self.fail(p);
                        }
                        self.set(p, SHORT_BIND);
                        p += 1;
                        colon = 0;
                    } else {
                        if !is(k, KEYISH) {
                            return self.fail(p);
                        }
                        self.set(p, KEY);
                        colon = p + 1;
                    }
                    if colon != 0 {
                        if self.at(colon) != c::COLON {
                            return self.fail(colon);
                        }
                        self.set(colon, PROP_COLON);
                        p = self.binding(colon + 1);
                    }
                    if self.at(p) == c::EQ {
                        p = self.default_value(p);
                    }
                    if colon != 0 {
                        self.link(colon, p);
                    }
                }
                self.link(sep, p);
                if self.at(p) != c::COMMA {
                    break;
                }
                sep = p;
                p += 1;
            }
            self.link(sep, p);
            self.close(open, p, c::RC)
        }
    }

    // ------------------------------------------------------------------------------------------ statements, the rest

    #[inline(always)]
    unsafe fn semicolon(&mut self, p: usize) -> usize {
        unsafe {
            let x = self.at(p);
            if likely(x == c::SEMI) {
                return p + 1;
            }
            if x == c::RC || x == c::EOF || self.new_line(p) {
                return p;
            }
            self.fail(p)
        }
    }

    #[inline(always)]
    unsafe fn block(&mut self, open: usize, role: u8) -> usize {
        unsafe {
            self.set(open, role);
            self.statements(open + 1, L_BLOCK, open)
        }
    }
    #[inline(always)]
    unsafe fn stmt(&mut self, p: usize) -> usize {
        unsafe { self.statements(p, STOP, self.n + 60) }
    }

    #[inline(never)]
    unsafe fn labeled(&mut self, p: usize) -> usize {
        unsafe {
            self.set(p, LABEL);
            self.set(p + 1, LABEL_COLON);
            let q = self.stmt(p + 2);
            self.link(p + 1, q);
            q
        }
    }

    #[inline(never)]
    unsafe fn statement_rare(&mut self, p: usize, x: u8) -> usize {
        unsafe {
            match x {
                c::SEMI => {
                    self.set(p, EMPTY);
                    p + 1
                }
                c::LET => {
                    self.set(p, c::ID);
                    self.ident_stmt(p)
                }
                c::DO => {
                    let q = self.stmt(p + 1);
                    if self.at(q) != c::WHILE {
                        return self.fail(q);
                    }
                    self.set(q, DO_WHILE);
                    let mut e = self.head(q + 1);
                    if self.at(e) == c::SEMI {
                        e += 1;
                    }
                    self.link(q, e);
                    self.link(p, e);
                    e
                }
                c::THROW => {
                    if self.new_line(p + 1) {
                        return self.fail(p + 1);
                    }
                    let q = self.seq(p + 1);
                    let q = self.semicolon(q);
                    self.link(p, q);
                    q
                }
                c::BREAK | c::CONTINUE => {
                    let mut q = p + 1;
                    if is(self.kind(q), IDENTISH) && !self.new_line(q) {
                        self.set(q, LABEL);
                        q += 1;
                    }
                    let q = self.semicolon(q);
                    self.link(p, q);
                    q
                }
                c::TRY => self.try_stmt(p),
                c::SWITCH => self.switch_stmt(p),
                c::DEBUGGER => {
                    let q = self.semicolon(p + 1);
                    self.link(p, q);
                    q
                }
                c::CLASS => self.class(p, CLASS_DECL),
                c::ASYNC => {
                    if self.kind(p + 1) == KwFunction && !self.new_line(p + 1) {
                        return self.function(p + 1, p, FN_DECL, AWAIT_CTX);
                    }
                    self.ident_stmt(p)
                }
                c::IMPORT => {
                    let k = self.kind(p + 1);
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
            if self.kind(p + 1) == Colon {
                return self.labeled(p);
            }
            EXPRESSION
        }
    }

    /// `( expression )`, returns the position after `)`.
    unsafe fn head(&mut self, p: usize) -> usize {
        unsafe {
            if unlikely(self.at(p) != c::LP) {
                return self.fail(p);
            }
            self.set(p, HEAD);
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
                if self.at(q) == c::EQ {
                    self.set(q, INIT);
                    let e = if noin { self.one_no_in(q + 1) } else { self.one(q + 1) };
                    self.link(q, e);
                    q = e;
                }
                self.link(sep, q);
                if self.at(q) != c::COMMA {
                    return q;
                }
                self.set(q, DSEP);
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
            if self.at(open) == c::AWAIT {
                self.set(open, FOR_AWAIT);
                open += 1;
            }
            if self.at(open) != c::LP {
                return self.fail(open);
            }
            self.set(open, FOR_HEAD);
            let mut q = open + 1;
            let k = self.kind(q);
            let mut iter = false;
            if k == Semi {
            } else if k == KwVar || k == KwConst || (k == KwLet && {
                let n = self.kind(q + 1);
                (is(n, IDENTISH) && n != KwOf) || n == LBrace || n == LBracket || (n == KwOf && self.kind(q + 2) != RParen)
            }) {
                let d = q;
                self.set(d, VAR);
                q = self.var_decl(q, true);
                self.link(d, q);
                iter = matches!(self.kind(q), KwOf | KwIn);
            } else {
                let start = q;
                q = self.seq_no_in(q);
                let k = self.kind(q);
                if k == KwOf || k == KwIn {
                    iter = true;
                    self.for_target(start, q);
                }
            }
            if iter {
                let of = self.kind(q) == KwOf;
                self.set(q, if of { FOR_OF } else { FOR_IN });
                let e = if of { self.one(q + 1) } else { self.seq(q + 1) };
                self.link(q, e);
                q = e;
            } else {
                if self.at(q) != c::SEMI {
                    return self.fail(q);
                }
                self.set(q, FOR_SEMI);
                q += 1;
                if self.at(q) != c::SEMI {
                    q = self.seq(q);
                }
                if self.at(q) != c::SEMI {
                    return self.fail(q);
                }
                self.set(q, FOR_SEMI);
                q += 1;
                if self.at(q) != c::RP {
                    q = self.seq(q);
                }
            }
            self.close(open, q, c::RP)
        }
    }

    /// The left side of a for-in or for-of head: patterns are read again as targets.
    unsafe fn for_target(&mut self, start: usize, end: usize) {
        unsafe {
            let last = self.at(end - 1);
            if last == c::NAME || (last == c::ID && end == start + 1) {
                return;
            }
            let k = self.kind(start);
            if (k == LBracket || k == LBrace) && *self.links.add(start) as usize == end - 1 {
                let cover = self.cover;
                self.cover = NONE_AT;
                self.again(start, end);
                let q = self.target_pattern(start);
                self.cover = if cover != NONE_AT && (cover as usize) < start { cover } else { NONE_AT };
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
            if self.at(p + 1) != c::LC {
                return self.fail(p + 1);
            }
            let mut q = self.block(p + 1, BLOCK);
            let mut ok = false;
            if self.at(q) == c::CATCH {
                let head = q;
                q += 1;
                if self.at(q) == c::LP {
                    self.set(q, CATCH_HEAD);
                    let e = self.binding(q + 1);
                    q = self.close(q, e, c::RP);
                }
                if self.at(q) != c::LC {
                    return self.fail(q);
                }
                q = self.block(q, BLOCK);
                self.link(head, q);
                ok = true;
            }
            if self.at(q) == c::FINALLY {
                let f = q;
                if self.at(q + 1) != c::LC {
                    return self.fail(q + 1);
                }
                q = self.block(q + 1, BLOCK);
                self.link(f, q);
                ok = true;
            }
            if !ok {
                return self.fail(q);
            }
            self.link(p, q);
            q
        }
    }

    unsafe fn switch_stmt(&mut self, p: usize) -> usize {
        unsafe {
            let open = self.head(p + 1);
            if self.at(open) != c::LC {
                return self.fail(open);
            }
            self.set(open, SWITCH_BODY);
            let mut q = open + 1;
            loop {
                let clause = q;
                match self.at(q) {
                    c::CASE => q = self.seq(q + 1),
                    c::DEFAULT => q += 1,
                    _ => break,
                }
                if self.at(q) != c::COLON {
                    return self.fail(q);
                }
                self.set(q, CASE_COLON);
                q += 1;
                q = self.statements(q, L_CLAUSE, self.n + 60);
                self.link(clause, q);
            }
            let q = self.close(open, q, c::RC);
            self.link(p, q);
            q
        }
    }

    /// `p` is the `function` keyword, `anchor` the first token of the node.
    #[inline(never)]
    unsafe fn function(&mut self, p: usize, anchor: usize, role: u8, asy: u32) -> usize {
        unsafe {
            self.set(p, role);
            let mut q = p + 1;
            let mut inner = asy;
            if self.kind(q) == Star {
                self.set(q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            if is(self.kind(q), IDENTISH) {
                self.set(q, BIND);
                q += 1;
            }
            let q = self.params_and_body(q, inner);
            self.link(p, q);
            self.link(anchor, q);
            q
        }
    }

    #[inline(always)]
    unsafe fn params_and_body(&mut self, open: usize, inner: u32) -> usize {
        unsafe {
            if unlikely(self.at(open) != c::LP) {
                return self.fail(open);
            }
            self.set(open, PARAMS);
            let old = self.ctx;
            self.ctx = inner;
            let q = self.params(open);
            if unlikely(self.at(q) != c::LC) {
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
            self.set(p, role);
            let mut q = p + 1;
            let x = self.at(q);
            if x != c::LC && x != c::EXTENDS {
                if !is(self.kind(q), IDENTISH) {
                    return self.fail(q);
                }
                self.set(q, BIND);
                q += 1;
            }
            if self.at(q) == c::EXTENDS {
                let e = self.operand(q + 1);
                self.link(q, e);
                q = e;
            }
            if self.at(q) != c::LC {
                return self.fail(q);
            }
            let open = q;
            self.set(open, CLASS_BODY);
            q += 1;
            loop {
                let x = self.at(q);
                if x == c::RC {
                    break;
                }
                if x == c::SEMI {
                    self.set(q, EMPTY);
                    q += 1;
                    continue;
                }
                if x == c::EOF {
                    return self.fail(q);
                }
                q = self.member(q);
            }
            let q = self.close(open, q, c::RC);
            self.link(p, q);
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
            if self.kind(q) == KwStatic && !Self::ends_name(self.kind(q + 1)) {
                if self.kind(q + 1) == LBrace {
                    let old = self.ctx;
                    self.ctx = 0;
                    let e = self.block(q + 1, STATIC_BLOCK);
                    self.ctx = old;
                    self.link(q, e);
                    return e;
                }
                q += 1;
            }
            if self.kind(q) == KwAsync && !Self::ends_name(self.kind(q + 1)) && !self.new_line(q + 1) {
                inner |= AWAIT_CTX;
                q += 1;
            }
            if self.kind(q) == Star {
                self.set(q, METHOD_STAR);
                inner |= YIELD_CTX;
                q += 1;
            } else if self.kind(q) == Ident && !Self::ends_name(self.kind(q + 1)) {
                if self.is_text(q, b"get") && self.kind(q + 1) != Star {
                    self.set(q, GET);
                    q += 1;
                } else if self.is_text(q, b"set") && self.kind(q + 1) != Star {
                    self.set(q, SET);
                    q += 1;
                }
            }
            let k = self.kind(q);
            if k == LBracket {
                q = self.computed_key(q);
            } else if is(k, KEYISH) || k == PrivateIdent || k == PrivateIdentEscaped {
                self.set(q, KEY);
                q += 1;
            } else {
                return self.fail(q);
            }
            if self.at(q) == c::LP {
                return self.params_and_body(q, inner);
            }
            if self.at(q) == c::EQ {
                self.set(q, FIELD);
                let old = self.ctx;
                self.ctx = 0;
                let e = self.one(q + 1);
                self.ctx = old;
                self.link(q, e);
                q = e;
            }
            self.semicolon(q)
        }
    }

    // ------------------------------------------------------------------------------------------ modules

    unsafe fn specifiers(&mut self, open: usize, role: u8) -> usize {
        unsafe {
            self.set(open, role);
            let import = role == IMPORT_SPECS;
            let mut p = open + 1;
            let mut sep = open;
            loop {
                let k = self.kind(p);
                if k == RBrace {
                    break;
                }
                if !(is(k, NAMEISH) || k == String || k == StringCooked) {
                    return self.fail(p);
                }
                if self.kind(p + 1) == KwAs && self.kind(p + 2) != Comma && self.kind(p + 2) != RBrace {
                    self.set(p, if import { IMPORTED } else { REF });
                    self.set(p + 1, AS);
                    self.set(p + 2, if import { BIND } else { EXPORTED });
                    p += 3;
                } else {
                    self.set(p, if import { SHORT_BIND } else { SHORT });
                    p += 1;
                }
                self.link(sep, p);
                if self.kind(p) != Comma {
                    break;
                }
                sep = p;
                p += 1;
            }
            self.link(sep, p);
            self.close(open, p, c::RC)
        }
    }

    /// `"module" with { type: "json" };` after `from` or a bare `import`.
    unsafe fn source(&mut self, p: usize) -> usize {
        unsafe {
            let k = self.kind(p);
            if k != String && k != StringCooked {
                return self.fail(p);
            }
            self.set(p, SOURCE);
            let mut p = p + 1;
            if self.kind(p) == KwWith && self.kind(p + 1) == LBrace {
                let open = p + 1;
                self.set(open, ATTRS);
                let mut q = open + 1;
                let mut sep = open;
                loop {
                    if self.kind(q) == RBrace {
                        break;
                    }
                    if !is(self.kind(q), KEYISH) || self.kind(q + 1) != Colon {
                        return self.fail(q);
                    }
                    self.set(q, KEY);
                    self.set(q + 1, PROP_COLON);
                    self.set(q + 2, LIT);
                    q += 3;
                    self.link(q - 2, q);
                    self.link(sep, q);
                    if self.kind(q) != Comma {
                        break;
                    }
                    sep = q;
                    q += 1;
                }
                self.link(sep, q);
                p = self.close(open, q, c::RC);
            }
            self.semicolon(p)
        }
    }

    unsafe fn import(&mut self, p: usize) -> usize {
        unsafe {
            let mut q = p + 1;
            let k = self.kind(q);
            if k != String && k != StringCooked {
                if is(k, IDENTISH) && !(k == KwFrom && matches!(self.kind(q + 1), String | StringCooked)) {
                    self.set(q, BIND);
                    q += 1;
                    if self.kind(q) == Comma {
                        self.link(q, q + 1);
                        q += 1;
                    }
                }
                if self.kind(q) == Star {
                    self.set(q, STAR);
                    if self.kind(q + 1) != KwAs {
                        return self.fail(q + 1);
                    }
                    self.set(q + 1, AS);
                    self.set(q + 2, BIND);
                    q += 3;
                } else if self.kind(q) == LBrace {
                    q = self.specifiers(q, IMPORT_SPECS);
                }
                if self.kind(q) != KwFrom {
                    return self.fail(q);
                }
                self.set(q, FROM);
                q += 1;
            }
            let e = self.source(q);
            self.link(p, e);
            e
        }
    }

    unsafe fn export(&mut self, p: usize) -> usize {
        unsafe {
            let q = p + 1;
            let e = match self.kind(q) {
                KwDefault => {
                    self.set(q, EXPORT_DEFAULT);
                    let d = q + 1;
                    match self.kind(d) {
                        KwFunction => self.function(d, d, FN_DECL, 0),
                        KwAsync if self.kind(d + 1) == KwFunction && !self.new_line(d + 1) => self.function(d + 1, d, FN_DECL, AWAIT_CTX),
                        KwClass => self.class(d, CLASS_DECL),
                        _ => {
                            let e = self.one(d);
                            self.semicolon(e)
                        }
                    }
                }
                LBrace => {
                    let e = self.specifiers(q, EXPORT_SPECS);
                    if self.kind(e) == KwFrom {
                        self.set(e, FROM);
                        self.source(e + 1)
                    } else {
                        self.semicolon(e)
                    }
                }
                Star => {
                    self.set(q, STAR);
                    let mut e = q + 1;
                    if self.kind(e) == KwAs {
                        self.set(e, AS);
                        self.set(e + 1, EXPORTED);
                        e += 2;
                    }
                    if self.kind(e) != KwFrom {
                        return self.fail(e);
                    }
                    self.set(e, FROM);
                    self.source(e + 1)
                }
                KwVar | KwLet | KwConst | KwFunction | KwClass | KwAsync => self.stmt(q),
                _ => return self.fail(q),
            };
            self.link(p, e);
            e
        }
    }
}
