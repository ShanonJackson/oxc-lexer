    // ------------------------------------------------------------------------------------------ the loop

    /// With `STMTS`: statements, as `mode` says. Without: one expression, or one bracket group from its opener; `mode` is
    /// the kind of frame. Returns the position behind what was read.
    #[inline(never)]
    unsafe fn run<const STMTS: bool>(&mut self, at: usize, mode: u32) -> usize {
        unsafe {
            let role = self.role;
            let link = self.link;
            let act = self.act;
            let skip = self.skip;
            let nobody = self.n as u64 + 60;
            let mut p = at;
            let mut fs = self.fs;
            // The last waiting entry, the entry below the current expression, its frame.
            let (outer, outer_fs) = (self.top, self.fs);
            let mut top = outer.add(1);
            let mut fp = top;
            let mut kind = mode;
            let mut at_key = false;
            if STMTS {
                *top = match mode {
                    BLOCK_BODY => at as u64,
                    SINGLE => (STOP as u64) << 32 | nobody,
                    _ => nobody,
                };
                p += (mode == BLOCK_BODY) as usize;
            } else if kind as u8 != 0xFF {
                *top = at as u64;
                p += 1;
                *fs = Frame { fp, kind: K_DONE };
                fs = fs.add(1);
                at_key = kind == K_OBJ;
            } else {
                *top = nobody;
            }
            let mut lim = (kind >> 16) as u8;

            macro_rules! leave { ($q:expr) => {{
                let q = $q;
                self.top = outer;
                self.fs = outer_fs;
                return q;
            }}; }
            macro_rules! put { ($i:expr, $e:expr) => { *link.add($i) = $e as u32 }; }
            macro_rules! wait { ($level:expr, $i:expr) => {{
                top = top.add(1);
                *top = ($level as u64) << 32 | ($i) as u64;
            }}; }
            macro_rules! pop { ($level:expr) => {
                while lv!(top) >= $level as u32 {
                    put!(pos!(top), p);
                    top = top.sub(1);
                }
            }; }
            // Everything that waits in this frame, its opener included, ends here.
            macro_rules! resolve { () => {
                put!(pos!(top), p);
                put!(pos!(top.sub(1)), p);
                put!(pos!(top.sub(2)), p);
                if unlikely(top > fp.add(2)) {
                    let mut t = top.sub(3);
                    while t >= fp {
                        put!(pos!(t), p);
                        t = t.sub(1);
                    }
                }
            }; }
            macro_rules! open { ($kind:expr, $i:expr) => {{
                *fs = Frame { fp, kind };
                fs = fs.add(1);
                top = top.add(1);
                *top = ($i) as u64;
                fp = top;
                kind = $kind;
                lim = (kind >> 16) as u8;
            }}; }
            // Calls something that may use the stacks.
            macro_rules! call { ($($e:tt)+) => {{
                self.top = top;
                self.fs = fs;
                self.$($e)+
            }}; }

            'stmts: loop {
                'one: {
                    let first = p;
                    let mut fresh = STMTS;
                    'operand: loop {
                        let mut x: u8;
                        // What starts a declarator: `a =`, `a,`, `a;` or a pattern.
                        macro_rules! declarator { ($after:block) => {{
                            let y = *act.add(p);
                            if likely(*role.add(p) == c::ID && *skip.add(p) == 1) {
                                if likely(y == c::EQ) {
                                    role.add(p).cast::<u16>().write_unaligned(BIND as u16 | (INIT as u16) << 8);
                                    wait!(LOW, p + 1);
                                    p += 2;
                                    continue 'operand;
                                }
                                *role.add(p) = BIND;
                                p += 1;
                                x = y;
                            } else {
                                p = call!(binding_rare(p));
                                if *role.add(p) == c::EQ {
                                    *role.add(p) = INIT;
                                    wait!(LOW, p);
                                    p += 1;
                                    continue 'operand;
                                }
                                x = *act.add(p) ^ SELF;
                            }
                            if x != c::CM && x.wrapping_sub(c::CASE) > c::TM - c::CASE {
                                x = c::ERR;
                            }
                            $after
                        }}; }
                        'load: {
                            if STMTS && fresh {
                                fresh = false;
                                fp = top;
                                kind = K_STMT;
                                lim = c::OROR;
                                let y = *act.add(p);
                                if y >= SELF {
                                    match y & 0x7F {
                                        c::RC => {
                                            if lv!(top) != 0 || mode > CLAUSE {
                                                leave!(self.fail(p));
                                            }
                                            if mode == BLOCK_BODY {
                                                let open = pos!(top);
                                                put!(open, p);
                                                put!(p, open);
                                                p += 1;
                                            }
                                            leave!(p);
                                        }
                                        c::VAR => {
                                            wait!(PLAIN, p);
                                            fp = top;
                                            kind = K_DECL;
                                            p += 1;
                                            declarator!({ break 'load })
                                        }
                                        z @ (c::IF | c::WHILE | c::WITH) => {
                                            if *act.add(p + 1) != c::LP | SELF {
                                                leave!(self.fail(p + 1));
                                            }
                                            wait!(if z == c::IF { IF_THEN } else { PLAIN }, p);
                                            fp = top;
                                            *role.add(p + 1) = HEAD;
                                            open!(K_HEAD, p + 1);
                                            p += 2;
                                        }
                                        c::RETURN => {
                                            let y = *act.add(p + 1);
                                            if matches!(y ^ SELF, c::SEMI | c::RC | c::EOF) || self.nl(p + 1) {
                                                let q = self.semicolon(p + 1);
                                                put!(p, q);
                                                p = q;
                                                break 'one;
                                            }
                                            wait!(PLAIN, p);
                                            fp = top;
                                            p += 1;
                                        }
                                        c::LC => {
                                            p = call!(block(p, BLOCK));
                                            break 'one;
                                        }
                                        c::FN => {
                                            p = call!(function(p, p, FN_DECL, 0));
                                            break 'one;
                                        }
                                        c::FOR => {
                                            let q = call!(for_head(p));
                                            wait!(PLAIN, p);
                                            p = q;
                                            if *act.add(p) == c::LC | SELF {
                                                p = call!(block(p, BLOCK));
                                                break 'one;
                                            }
                                            continue 'stmts;
                                        }
                                        c::LP | c::LB | c::UNOP | c::ADD | c::TH | c::INCDEC | c::NEW | c::SUPER => {}
                                        c::EOF => {
                                            leave!(if mode == PROGRAM && lv!(top) == 0 { p } else { self.fail(p) });
                                        }
                                        c::CASE | c::DEFAULT => {
                                            leave!(if mode == CLAUSE && lv!(top) == 0 { p } else { self.fail(p) });
                                        }
                                        z => {
                                            if z == c::LET && {
                                                let n = k!(self, p + 1);
                                                is!(n, IDENTISH) || n == LBrace || n == LBracket
                                            } {
                                                *role.add(p) = VAR;
                                                wait!(PLAIN, p);
                                                fp = top;
                                                kind = K_DECL;
                                                p += 1;
                                                declarator!({ break 'load })
                                            }
                                            let q = call!(stmt_rare(p, z));
                                            if q != EXPRESSION {
                                                p = q;
                                                break 'one;
                                            }
                                        }
                                    }
                                }
                            }
                            x = *act.add(p);
                            p += *skip.add(p) as usize;
                        }
                        'after: loop {
                            // What starts an object member.
                            macro_rules! key { () => {{
                                if likely(*act.add(p) == c::COLON && *skip.add(p) == 1 && is!(k!(self, p), KEYISH)) {
                                    role.add(p).cast::<u16>().write_unaligned(KEY as u16 | (PROP_COLON as u16) << 8);
                                    wait!(LOW, p + 1);
                                    p += 2;
                                    continue 'operand;
                                }
                                p = call!(property(p));
                                x = *act.add(p) ^ SELF;
                                if x != c::CM && x != c::RC {
                                    leave!(self.fail(p));
                                }
                                continue 'after;
                            }}; }
                            // The token at `p` does not continue the expression.
                            macro_rules! other { () => {{
                                resolve!();
                                if kind & TOP << 8 == 0 {
                                    leave!(self.fail(p));
                                }
                                if !STMTS {
                                    leave!(p);
                                }
                                top = fp;
                                if self.nl(p) {
                                    break 'one;
                                }
                                leave!(self.fail(p));
                            }}; }
                            // After an arrow function with braces or `yield`: a comma or an end.
                            macro_rules! whole { ($q:expr) => {{
                                p = $q;
                                x = *act.add(p) ^ SELF;
                                if x == c::CM || x.wrapping_sub(c::CASE) <= c::TM - c::CASE {
                                    continue 'after;
                                }
                                other!()
                            }}; }
                            macro_rules! arrow { () => {{
                                if self.nl(p) {
                                    leave!(self.fail(p));
                                }
                                if *act.add(p + 1) != c::LC | SELF {
                                    wait!(LOW, p);
                                    p += 1;
                                    continue 'operand;
                                }
                                let q = call!(body(p + 1, self.ctx & AWAIT_CTX));
                                put!(p, q);
                                whole!(q)
                            }}; }

                            if !STMTS && at_key {
                                at_key = false;
                                p = at + 1;
                                key!()
                            }
                            if x.wrapping_sub(lim) <= 10 {
                                // An infix operator, or a comma in a list
                                pop!(x);
                                wait!(x, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x.wrapping_sub(c::CASE) <= c::TM - c::CASE {
                                resolve!();
                                if likely(x == kind as u8) {
                                    if STMTS && x == c::SEMI {
                                        top = fp;
                                        p += 1;
                                        break 'one;
                                    }
                                    put!(p, pos!(fp));
                                    top = fp.sub(1);
                                    fs = fs.sub(1);
                                    let was = kind;
                                    fp = (*fs).fp;
                                    kind = (*fs).kind;
                                    lim = (kind >> 16) as u8;
                                    p += 1;
                                    if unlikely(was & (HEADED | COND) << 8 != 0) {
                                        if was & COND << 8 != 0 {
                                            *role.add(p - 1) = COND_C;
                                            wait!(LOW, p - 1);
                                            continue 'operand;
                                        }
                                        if *act.add(p) == c::LC | SELF {
                                            p = call!(block(p, BLOCK));
                                            break 'one;
                                        }
                                        continue 'stmts;
                                    }
                                    if !STMTS && kind == K_DONE {
                                        leave!(p);
                                    }
                                    x = *act.add(p) ^ SELF;
                                    continue 'after;
                                }
                                if kind & TOP << 8 != 0 {
                                    if !STMTS {
                                        leave!(p);
                                    }
                                    top = fp;
                                    if x == c::RC || x == c::EOF {
                                        break 'one;
                                    }
                                    if x == c::COLON && kind == K_STMT && p == first + 1 && is!(k!(self, first), IDENTISH) {
                                        *role.add(first) = LABEL;
                                        *role.add(p) = LABEL_COLON;
                                        wait!(PLAIN, p);
                                        p += 1;
                                        continue 'stmts;
                                    }
                                    if self.nl(p) {
                                        break 'one;
                                    }
                                }
                                leave!(self.fail(p));
                            }
                            if x == c::LP {
                                *role.add(p) = CALL;
                                if *act.add(p + 1) & 0x7F == c::RP {
                                    // `f()`, `f(a)`, `f(a.b)`
                                    let q = p + 1 + *skip.add(p + 1) as usize;
                                    put!(p, q);
                                    put!(q, p);
                                    p = q + 1;
                                    x = *act.add(p) ^ SELF;
                                    continue 'after;
                                }
                                open!(K_ARGS, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x | 1 == c::ASOP {
                                let last = *role.add(p - 1);
                                if lv!(top) >= INFIX {
                                    leave!(self.fail(p));
                                }
                                if !(last == c::ID || last == c::NAME && x == c::EQ)
                                    && !(last == c::RB && *role.add(*link.add(p - 1) as usize) == INDEX)
                                {
                                    call!(target_of(p, x));
                                }
                                wait!(LOW, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x >= SELF {
                                if *act.add(p) != x {
                                    // A simple operand where an operator should be
                                    if *role.add(p) == c::TPL {
                                        *role.add(p) = TAGGED;
                                        p += 1;
                                        x = *act.add(p) ^ SELF;
                                        continue 'after;
                                    }
                                    other!()
                                }
                                let y = x & 0x7F;
                                if y == c::LP {
                                    // `() =>`, `(...a) =>`, `(a, b) =>`
                                    let mut q = p + 1;
                                    while *act.add(q) == c::CM && *skip.add(q) == 1 && *role.add(q) == c::ID {
                                        q += 2;
                                    }
                                    let z = *act.add(q);
                                    if (z == c::RP && *skip.add(q) == 1 && *role.add(q) == c::ID && *act.add(q + 2) == c::ARROW | SELF)
                                        || (q == p + 1 && (z == c::RP | SELF || z == c::SPREAD | SELF))
                                    {
                                        if lv!(top) >= INFIX {
                                            leave!(self.fail(p));
                                        }
                                        p = call!(arrow_head(p));
                                        arrow!()
                                    }
                                    *role.add(p) = GROUP;
                                    open!(K_GROUP, p);
                                    p += 1;
                                    continue 'operand;
                                }
                                if y == c::UNOP || y == c::ADD {
                                    *role.add(p) = UNARY;
                                    wait!(UNARY_LV, p);
                                    p += 1;
                                    continue 'operand;
                                }
                                if y == c::LC {
                                    *role.add(p) = OBJECT;
                                    open!(K_OBJ, p);
                                    p += 1;
                                    key!()
                                }
                                if y == c::LB {
                                    *role.add(p) = ARRAY;
                                    open!(K_ARRAY, p);
                                    p += 1;
                                    continue 'operand;
                                }
                                if y == c::FN {
                                    p = call!(function(p, p, FN_EXPR, 0));
                                    x = *act.add(p) ^ SELF;
                                    continue 'after;
                                }
                                if kind & LIST << 8 != 0 && (p - 1 == pos!(fp) || *role.add(p - 1) == SEP) {
                                    // `[]`, `f(a, )`, `[a, , b]`, `f(...a)`
                                    if y == kind as u8 || (y == c::CM && kind == K_ARRAY) {
                                        x = y;
                                        continue 'after;
                                    }
                                    if y == c::SPREAD {
                                        wait!(LOW, p);
                                        p += 1;
                                        continue 'operand;
                                    }
                                }
                                let free = lv!(top) < INFIX;
                                let q = call!(primary(p, y, free));
                                if q & WHOLE != 0 {
                                    whole!(q & !WHOLE)
                                }
                                p = q;
                                x = *act.add(p) ^ SELF;
                                continue 'after;
                            }
                            if x == c::CM {
                                if kind & OBJ << 8 != 0 {
                                    pop!(LOW);
                                    wait!(LOW, p);
                                    p += 1;
                                    key!()
                                }
                                if STMTS && kind == K_DECL {
                                    pop!(LOW);
                                    *role.add(p) = DSEP;
                                    wait!(LOW, p);
                                    p += 1;
                                    declarator!({ continue 'after })
                                }
                                if kind & COMMA_ENDS << 8 != 0 {
                                    resolve!();
                                    leave!(if kind & TOP << 8 != 0 { p } else { self.fail(p) });
                                }
                                if kind == K_GROUP && matches!(*act.add(p + 1) ^ SELF, c::RP | c::SPREAD) {
                                    // Only legal in front of `=>`: the group is read again as parameters.
                                    let open = pos!(fp);
                                    top = fp.sub(1);
                                    fs = fs.sub(1);
                                    fp = (*fs).fp;
                                    kind = (*fs).kind;
                                    lim = (kind >> 16) as u8;
                                    if lv!(top) >= INFIX {
                                        leave!(self.fail(p));
                                    }
                                    self.regroup(open, p);
                                    p = call!(arrow_head(open));
                                    arrow!()
                                }
                                pop!(LOW);
                                *role.add(p) = SEQ;
                                wait!(LOW, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x == c::LB {
                                *role.add(p) = INDEX;
                                if *act.add(p + 1) == c::RB {
                                    let q = p + 1 + *skip.add(p + 1) as usize;
                                    put!(p, q);
                                    put!(q, p);
                                    p = q + 1;
                                    x = *act.add(p) ^ SELF;
                                    continue 'after;
                                }
                                open!(K_INDEX, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x == c::DOT {
                                if unlikely(*role.add(p + 1) != c::NAME) {
                                    leave!(self.fail(p + 1));
                                }
                                p += 2;
                                x = *act.add(p) ^ SELF;
                                continue 'after;
                            }
                            if x == c::QUES {
                                pop!(INFIX);
                                open!(K_COND, p);
                                p += 1;
                                continue 'operand;
                            }
                            // From here on everything is rare.
                            if x == c::ARROW {
                                if lv!(top) >= INFIX {
                                    leave!(self.fail(p));
                                }
                                if *role.add(p - 1) == c::RP {
                                    let open = *link.add(p - 1) as usize;
                                    if *role.add(open) != GROUP || !self.alone(open) {
                                        leave!(self.fail(p));
                                    }
                                    self.regroup(open, p);
                                    p = call!(arrow_head(open));
                                } else {
                                    if *role.add(p - 1) != c::ID || !is!(k!(self, p - 1), IDENTISH) || !self.alone(p - 1) {
                                        leave!(self.fail(p));
                                    }
                                    *role.add(p - 1) = BIND;
                                }
                                arrow!()
                            }
                            if x == c::QDOT {
                                let y = *role.add(p + 1);
                                if y == c::NAME {
                                    p += 2;
                                } else if y == c::LP || y == c::LB {
                                    p += 1;
                                } else {
                                    leave!(self.fail(p + 1));
                                }
                                x = *act.add(p) ^ SELF;
                                continue 'after;
                            }
                            if x == c::TPL {
                                *role.add(p) = TAGGED;
                                p += 1;
                                x = *act.add(p) ^ SELF;
                                continue 'after;
                            }
                            if x == c::TH {
                                p = call!(template(p, TAG_HEAD));
                                x = *act.add(p) ^ SELF;
                                continue 'after;
                            }
                            if x == c::INCDEC && !self.nl(p) {
                                if !matches!(*role.add(p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
                                    leave!(self.fail(p));
                                }
                                p += 1;
                                x = *act.add(p) ^ SELF;
                                if matches!(x, c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC) || (x >= SELF && *role.add(p) == c::TPL) {
                                    x = c::ERR;
                                }
                                continue 'after;
                            }
                            if x == c::POW {
                                // Right associative, and nothing prefixed on its left
                                if lv!(top) >= UNARY_LV {
                                    leave!(self.fail(p));
                                }
                                wait!(c::POW, p);
                                p += 1;
                                continue 'operand;
                            }
                            if x.wrapping_sub(c::OROR) <= c::MUL - c::OROR && k!(self, p) != KwIn {
                                // In the head of a `for`
                                pop!(x);
                                wait!(x, p);
                                p += 1;
                                continue 'operand;
                            }
                            other!()
                        }
                    }
                }
                // A statement ends before `p`. What waits for that: `return`, `var`, `else`, a loop.
                put!(pos!(top), p);
                top = top.sub((lv!(top) == PLAIN) as usize);
                if unlikely(lv!(top) != 0) {
                    loop {
                        let level = lv!(top);
                        if level == 0 {
                            break;
                        }
                        if level == STOP {
                            leave!(p);
                        }
                        if level == IF_THEN && *act.add(p) == c::ELSE | SELF {
                            *top.cast::<u32>().add(1) = PLAIN;
                            wait!(PLAIN, p);
                            p += 1;
                            continue 'stmts;
                        }
                        put!(pos!(top), p);
                        top = top.sub(1);
                    }
                }
            }
        }
    }
