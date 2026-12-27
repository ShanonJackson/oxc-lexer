    // ------------------------------------------------------------------------------------------ the loop

    /// The first event at or behind token `p`.
    #[inline(always)]
    unsafe fn seek(&self, p: usize) -> *mut u32 {
        unsafe {
            let w = p / 64;
            let below = _bzhi_u64(*self.masks.as_ptr().add(w), (p % 64) as u32);
            self.events.as_ptr().cast_mut().add(*self.ranks.as_ptr().add(w) as usize + below.count_ones() as usize)
        }
    }

    /// With `STMTS`: statements, as `mode` says. Without: one expression, or one bracket group from its opener; `mode` is
    /// the kind of frame. Returns the position behind what was read.
    #[inline(never)]
    unsafe fn run<const STMTS: bool>(&mut self, at: usize, mode: u32) -> usize {
        unsafe {
            let role = self.role;
            let link = self.link;
            let code = self.code;
            let nobody = self.n as u64 + 60;
            let mut ev = self.seek(at);
            let mut fs = self.fs;
            // The last waiting entry, the entry below the current expression, its frame.
            let (outer, outer_fs) = (self.top, self.fs);
            let mut top = outer.add(1);
            let mut fp = top;
            let mut kind = mode;
            // Where the current statement starts.
            let mut first = at;
            let mut w = *ev;
            if STMTS {
                *top = match mode {
                    BLOCK_BODY => at as u64,
                    SINGLE => (STOP as u64) << 32 | nobody,
                    _ => nobody,
                };
                kind = K_STMT;
                if mode == BLOCK_BODY {
                    first += 1;
                    ev = ev.add(1);
                }
            } else {
                first = usize::MAX;
                if kind as u8 != 0xFF {
                    if (w >> 8) as usize != at {
                        // Settled by `scan`
                        return *link.add(at) as usize + 1;
                    }
                    *top = at as u64;
                    ev = ev.add(1);
                    *fs = Frame { fp, kind: K_DONE };
                    fs = fs.add(1);
                } else {
                    *top = nobody;
                    let x = *code.add(at);
                    if unlikely(x >= E) {
                        // Behind `of`, which is a name to `scan`
                        if x.wrapping_sub(e::ID) <= e::THIS - e::ID {
                            ev = ev.add(1);
                        } else if GOES_ON[x as usize] {
                            if !self.starts(at, ev) {
                                return self.fail(at);
                            }
                        } else {
                            *ev &= !(E as u32);
                        }
                    }
                }
            }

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
            // Operators that hold at least as tightly as `level` end at `at`.
            macro_rules! pop { ($level:expr, $at:expr) => {
                while lv!(top) >= $level as u32 {
                    put!(pos!(top), $at);
                    top = top.sub(1);
                }
            }; }
            // Everything that waits in this frame, its opener included, ends at `at`.
            macro_rules! resolve { ($at:expr) => {{
                let at = $at;
                put!(pos!(top), at);
                put!(pos!(top.sub(1)), at);
                put!(pos!(top.sub(2)), at);
                if unlikely(top > fp.add(2)) {
                    let mut t = top.sub(3);
                    while t >= fp {
                        put!(pos!(t), at);
                        t = t.sub(1);
                    }
                }
            }}; }
            macro_rules! open { ($kind:expr, $i:expr) => {{
                *fs = Frame { fp, kind };
                fs = fs.add(1);
                top = top.add(1);
                *top = ($i) as u64;
                fp = top;
                kind = $kind;
            }}; }
            macro_rules! shut { () => {{
                top = fp.sub(1);
                fs = fs.sub(1);
                fp = (*fs).fp;
                kind = (*fs).kind;
            }}; }
            // Calls something that may use the stacks.
            macro_rules! call { ($($e:tt)+) => {{
                self.top = top;
                self.fs = fs;
                self.$($e)+
            }}; }
            macro_rules! event { ($i:expr, $class:expr) => { *ev == (($i) << 8) as u32 | $class as u32 }; }

            if !STMTS && kind == K_OBJ {
                w = (at << 8) as u32 | MEMBER as u32;
            } else {
                w = *ev;
                ev = ev.add(1);
            }
            'next: loop {
                macro_rules! next { () => {{
                    w = *ev;
                    ev = ev.add(1);
                    continue 'next;
                }}; }
                // Operators that wait may end at one that `scan` settled, between `q` and the next event.
                macro_rules! settle { ($q:expr) => {
                    if unlikely(lv!(top) >= INFIX) {
                        top = self.settle($q, (*ev >> 8) as usize, top);
                    }
                }; }
                // An operand that was read elsewhere ends before `q`.
                macro_rules! done { ($q:expr) => {{
                    let q = $q;
                    ev = self.seek(q);
                    settle!(q);
                    next!()
                }}; }
                // A statement starts at `q`, `ev` is the event at `q` or the one behind.
                macro_rules! start { ($q:expr) => {{
                    let q = $q;
                    let x = *code.add(q);
                    first = q;
                    // Behind a bracket a plain operand is an event, but needs nothing.
                    ev = ev.add((x.wrapping_sub(e::ID) <= e::THIS - e::ID) as usize);
                    if unlikely(GOES_ON[x as usize]) && !self.starts(q, ev) {
                        leave!(self.fail(q));
                    }
                    next!()
                }}; }
                // A statement ends before `q`. What waits for that: `return`, `var`, `else`, a loop.
                macro_rules! end { ($q:expr) => {{
                    let q = $q;
                    put!(pos!(top), q);
                    top = top.sub((lv!(top) == PLAIN) as usize);
                    if unlikely(lv!(top) != 0) {
                        loop {
                            let level = lv!(top);
                            if level == 0 {
                                break;
                            }
                            if level == STOP {
                                leave!(q);
                            }
                            if level == IF_THEN && *code.add(q) & !E == c::ELSE {
                                *top.cast::<u32>().add(1) = PLAIN;
                                wait!(PLAIN, q);
                                ev = ev.add(1);
                                first = q + 1;
                                fp = top;
                                kind = K_STMT;
                                next!();
                            }
                            put!(pos!(top), q);
                            top = top.sub(1);
                        }
                    }
                    fp = top;
                    kind = K_STMT;
                }}; }
                macro_rules! end_block { ($q:expr) => {{
                    let q = $q;
                    ev = self.seek(q);
                    end!(q);
                    start!(q)
                }}; }
                // The token at `q` does not continue the expression, a line break has to end the statement. `ev` is the event
                // at `q` or the one behind.
                macro_rules! other { ($q:expr) => {{
                    let q = $q;
                    resolve!(q);
                    if kind & TOP << 8 == 0 {
                        leave!(self.fail(q));
                    }
                    if !STMTS {
                        leave!(q);
                    }
                    top = fp;
                    if !self.nl(q) {
                        leave!(self.fail(q));
                    }
                    end!(q);
                    start!(q)
                }}; }
                // Behind an arrow function with braces, `yield` or `a++`: a comma or an end.
                macro_rules! whole { ($q:expr) => {{
                    let q = $q;
                    ev = self.seek(q);
                    let x = *code.add(q) & !E;
                    if x == c::CM || x.wrapping_sub(c::CASE) <= c::TM - c::CASE {
                        next!()
                    }
                    self.cut(q);
                    other!(q)
                }}; }
                macro_rules! arrow { ($p:expr) => {{
                    let p = $p;
                    if self.nl(p) {
                        leave!(self.fail(p));
                    }
                    if *code.add(p + 1) != c::LC {
                        wait!(LOW, p);
                        ev = self.seek(p + 1);
                        next!()
                    }
                    let q = call!(body(p + 1, self.ctx & AWAIT_CTX));
                    put!(p, q);
                    whole!(q)
                }}; }
                // An object member starts at `q`.
                macro_rules! key { ($q:expr) => {{
                    let q = $q;
                    if likely(event!(q + 1, e::COLON) && is!(k!(self, q), KEYISH)) {
                        role.add(q).cast::<u16>().write_unaligned(KEY as u16 | (PROP_COLON as u16) << 8);
                        wait!(LOW, q + 1);
                        ev = ev.add(1);
                        next!()
                    }
                    let q = call!(property(q));
                    if !matches!(*code.add(q) & !E, c::CM | c::RC) {
                        leave!(self.fail(q));
                    }
                    ev = self.seek(q);
                    next!()
                }}; }
                // A declarator starts at `q`: `a =`, `a,`, `a;` or a pattern.
                macro_rules! declarator { ($q:expr) => {{
                    let mut q = $q;
                    if likely(*role.add(q) == c::ID) {
                        *role.add(q) = BIND;
                        q += 1;
                    } else {
                        q = call!(binding_rare(q));
                        ev = self.seek(q);
                    }
                    if likely(event!(q, e::EQ)) {
                        *role.add(q) = INIT;
                        wait!(LOW, q);
                        ev = ev.add(1);
                        next!()
                    }
                    let x = *code.add(q) & !E;
                    if x == c::CM || x.wrapping_sub(c::CASE) <= c::TM - c::CASE {
                        next!()
                    }
                    ev = self.seek(q);
                    self.cut(q);
                    other!(q)
                }}; }
                // A closer that fits its frame.
                macro_rules! close { ($p:expr) => {{
                    let p = $p;
                    resolve!(p);
                    if unlikely(kind as u8 != w as u8 & !E) {
                        if !STMTS && kind & TOP << 8 != 0 {
                            leave!(p);
                        }
                        leave!(self.fail(p));
                    }
                    put!(p, pos!(fp));
                    let was = kind;
                    shut!();
                    if STMTS && was & HEADED << 8 != 0 {
                        if *code.add(p + 1) & !E == c::LC {
                            end_block!(call!(block(p + 1, BLOCK)))
                        }
                        start!(p + 1)
                    }
                    if !STMTS && kind == K_DONE {
                        leave!(p + 1);
                    }
                    settle!(p + 1);
                    next!()
                }}; }

                let p = (w >> 8) as usize;
                #[cfg(feature = "trace")]
                self.trace.push((ev.offset_from(self.events.as_ptr()) as u32 - 1, w));
                // Statements start here, nowhere else.
                macro_rules! statement { () => {
                    if unlikely(p != first) {
                        if w as u8 >= E {
                            ev = ev.sub(1);
                            other!(p)
                        }
                        leave!(self.fail(p));
                    }
                }; }
                match w as u8 {
                    e::CM => {
                        resolve!(p);
                        top = fp.add(1);
                        *top = (LOW as u64) << 32 | p as u64;
                        if likely(kind & LIST << 8 != 0) {
                            next!()
                        }
                        if kind & OBJ << 8 != 0 {
                            key!(p + 1)
                        }
                        if STMTS && kind == K_DECL {
                            *role.add(p) = DSEP;
                            declarator!(p + 1)
                        }
                        if kind & COMMA_ENDS << 8 != 0 {
                            leave!(if kind & TOP << 8 != 0 { p } else { self.fail(p) });
                        }
                        if kind == K_GROUP && matches!(*code.add(p + 1), c::RP | c::SPREAD) {
                            // Only legal in front of `=>`: the group is read again as parameters.
                            let open = pos!(fp);
                            shut!();
                            if lv!(top) >= INFIX || !self.front(open) {
                                leave!(self.fail(p));
                            }
                            self.regroup(open, p);
                            let q = call!(arrow_head(open));
                            arrow!(q)
                        }
                        *role.add(p) = SEQ;
                        next!()
                    }
                    c::CM => {
                        // `[a, , b]`
                        if kind != K_ARRAY || !(p - 1 == pos!(fp) || *role.add(p - 1) == SEP) {
                            leave!(self.fail(p));
                        }
                        resolve!(p);
                        top = fp.add(1);
                        *top = (LOW as u64) << 32 | p as u64;
                        next!()
                    }
                    e::SEMI => {
                        resolve!(p);
                        if unlikely(kind & TOP << 8 == 0) {
                            leave!(self.fail(p));
                        }
                        if !STMTS {
                            leave!(p);
                        }
                        top = fp;
                        if unlikely(p == first) {
                            *role.add(p) = EMPTY;
                        }
                        end!(p + 1);
                        first = p + 1;
                        next!()
                    }
                    c::SEMI => {
                        if p != first {
                            leave!(self.fail(p));
                        }
                        *role.add(p) = EMPTY;
                        end!(p + 1);
                        first = p + 1;
                        next!()
                    }
                    e::RP | e::RB => close!(p),
                    c::RP | c::RB => {
                        // `f(a, )`, `[]`
                        if kind & LIST << 8 == 0 || !(p - 1 == pos!(fp) || *role.add(p - 1) == SEP) {
                            leave!(self.fail(p));
                        }
                        close!(p)
                    }
                    e::LP => {
                        open!(K_ARGS, p);
                        next!()
                    }
                    e::LB => {
                        open!(K_INDEX, p);
                        next!()
                    }
                    c::LB => {
                        open!(K_ARRAY, p);
                        next!()
                    }
                    c::LP => {
                        let q = *link.add(p) as usize;
                        if q > p && *code.add(q + 1) & !E == c::ARROW || *code.add(p + 1) == c::SPREAD {
                            if lv!(top) >= INFIX || !self.front(p) {
                                leave!(self.fail(p));
                            }
                            let q = call!(arrow_head(p));
                            arrow!(q)
                        }
                        open!(K_GROUP, p);
                        next!()
                    }
                    x @ (e::EQ | e::ASOP) => {
                        if lv!(top) >= INFIX {
                            leave!(self.fail(p));
                        }
                        let last = *role.add(p - 1);
                        // The target is alone: `a`, `a.b`, or a longer one
                        let start = p - if last == c::NAME { 3 } else { 1 };
                        let plain = (*code.add(start) & !E).wrapping_sub(c::ID) <= c::SUPER - c::ID;
                        if unlikely(!(plain && FRONT[*code.add(start).sub(1) as usize & 0x7F])) && !self.lone(p) {
                            leave!(self.fail(p));
                        }
                        if !(last == c::ID || last == c::NAME && x == e::EQ)
                            && !(last == c::RB && *role.add(*link.add(p - 1) as usize) == INDEX)
                        {
                            call!(target_of(p, x & !E));
                        }
                        wait!(LOW, p);
                        next!()
                    }
                    c::VAR | e::VAR => {
                        statement!();
                        wait!(PLAIN, p);
                        fp = top;
                        kind = K_DECL;
                        declarator!(p + 1)
                    }
                    x @ (c::IF | c::WHILE | c::WITH | e::IF | e::WHILE | e::WITH) => {
                        statement!();
                        if *code.add(p + 1) != c::LP {
                            leave!(self.fail(p + 1));
                        }
                        wait!(if x & !E == c::IF { IF_THEN } else { PLAIN }, p);
                        fp = top;
                        *role.add(p + 1) = HEAD;
                        open!(K_HEAD, p + 1);
                        ev = ev.add(1);
                        next!()
                    }
                    c::RETURN | e::RETURN => {
                        statement!();
                        let y = *code.add(p + 1);
                        if matches!(y, c::SEMI | c::RC | c::EOF) || self.nl(p + 1) {
                            let q = self.semicolon(p + 1);
                            put!(p, q);
                            end_block!(q)
                        }
                        wait!(PLAIN, p);
                        fp = top;
                        next!()
                    }
                    c::LC | e::LC => {
                        if p == first {
                            end_block!(call!(block(p, BLOCK)))
                        }
                        if w as u8 >= E {
                            self.cut(p);
                            ev = ev.sub(1);
                            other!(p)
                        }
                        *role.add(p) = OBJECT;
                        open!(K_OBJ, p);
                        key!(p + 1)
                    }
                    MEMBER => key!(p + 1),
                    c::FN | e::FN => {
                        if p == first {
                            end_block!(call!(function(p, p, FN_DECL, 0)))
                        }
                        if w as u8 >= E {
                            ev = ev.sub(1);
                            other!(p)
                        }
                        done!(call!(function(p, p, FN_EXPR, 0)))
                    }
                    x @ (c::RC | e::RC) => {
                        if kind & OBJ << 8 != 0 {
                            if x < E && !(p - 1 == pos!(fp) || *role.add(p - 1) == SEP) {
                                leave!(self.fail(p));
                            }
                            close!(p)
                        }
                        if p != first {
                            // The last statement has no semicolon.
                            resolve!(p);
                            if x < E || kind & TOP << 8 == 0 {
                                leave!(self.fail(p));
                            }
                            if !STMTS {
                                leave!(p);
                            }
                            top = fp;
                            end!(p);
                        }
                        if lv!(top) != 0 || mode > CLAUSE {
                            leave!(self.fail(p));
                        }
                        if mode == CLAUSE {
                            leave!(p);
                        }
                        let open = pos!(top);
                        put!(open, p);
                        put!(p, open);
                        leave!(p + 1);
                    }
                    c::EOF | e::EOF => {
                        if p != first {
                            resolve!(p);
                            if (w as u8) < E || kind & TOP << 8 == 0 {
                                leave!(self.fail(p));
                            }
                            if !STMTS {
                                leave!(p);
                            }
                            top = fp;
                            end!(p);
                        }
                        leave!(if mode == PROGRAM && lv!(top) == 0 { p } else { self.fail(p) });
                    }
                    e::COLON => {
                        resolve!(p);
                        if kind & COND << 8 != 0 {
                            *role.add(p) = COND_C;
                            shut!();
                            wait!(LOW, p);
                            next!()
                        }
                        if !STMTS && kind & TOP << 8 != 0 {
                            leave!(p);
                        }
                        if STMTS && kind == K_STMT && p == first + 1 && is!(k!(self, first), IDENTISH) {
                            *role.add(first) = LABEL;
                            *role.add(p) = LABEL_COLON;
                            top = fp;
                            wait!(PLAIN, p);
                            fp = top;
                            first = p + 1;
                            next!()
                        }
                        leave!(self.fail(p));
                    }
                    e::QUES => {
                        pop!(INFIX, p);
                        open!(K_COND, p);
                        next!()
                    }
                    e::ID | e::STR | e::NUM | e::LIT | e::THIS => {
                        if p == first {
                            next!()
                        }
                        ev = ev.sub(1);
                        other!(p)
                    }
                    c::FOR | e::FOR => {
                        statement!();
                        let q = call!(for_head(p));
                        wait!(PLAIN, p);
                        fp = top;
                        if *code.add(q) & !E == c::LC {
                            end_block!(call!(block(q, BLOCK)))
                        }
                        ev = self.seek(q);
                        start!(q)
                    }
                    x @ (e::OROR..=e::IN) => {
                        let x = x & !E;
                        if !STMTS && x == c::IN && (kind >> 16) as u8 == NOIN {
                            resolve!(p);
                            leave!(p);
                        }
                        let level = if x == c::IN { c::REL } else { x };
                        pop!(level, p);
                        if *link.add(p) as usize == p {
                            wait!(level, p);
                            settle!(p + 1);
                        }
                        next!()
                    }
                    c::UNOP => {
                        wait!(UNARY_LV, p);
                        settle!(p + 1);
                        next!()
                    }
                    e::UNOP => {
                        if p != first {
                            ev = ev.sub(1);
                            other!(p)
                        }
                        if *link.add(p) as usize == p {
                            wait!(UNARY_LV, p);
                            settle!(p + 1);
                        }
                        next!()
                    }
                    e::ARROW => {
                        if lv!(top) >= INFIX {
                            leave!(self.fail(p));
                        }
                        if *role.add(p - 1) == c::RP {
                            let open = *link.add(p - 1) as usize;
                            if *role.add(open) != GROUP || !self.front(open) {
                                leave!(self.fail(p));
                            }
                            self.regroup(open, p);
                            let q = call!(arrow_head(open));
                            arrow!(q)
                        }
                        if *role.add(p - 1) != c::ID || !is!(k!(self, p - 1), IDENTISH) || !self.front(p - 1) {
                            leave!(self.fail(p));
                        }
                        *role.add(p - 1) = BIND;
                        arrow!(p)
                    }
                    c::SPREAD => {
                        if kind & LIST << 8 == 0 || !(p - 1 == pos!(fp) || *role.add(p - 1) == SEP) {
                            leave!(self.fail(p));
                        }
                        wait!(LOW, p);
                        next!()
                    }
                    e::TPL => {
                        *role.add(p) = TAGGED;
                        settle!(p + 1);
                        next!()
                    }
                    c::TPL => next!(),
                    e::TH => done!(call!(template(p, TAG_HEAD))),
                    e::DOT => {
                        if *code.add(p + 1) & !E != c::NAME {
                            leave!(self.fail(p + 1));
                        }
                        settle!(p + 1);
                        next!()
                    }
                    e::QDOT => {
                        if !matches!(*code.add(p + 1) & !E, c::NAME | c::LP | c::LB) {
                            leave!(self.fail(p + 1));
                        }
                        settle!(p + 1);
                        next!()
                    }
                    e::INCDEC => {
                        if self.nl(p) {
                            self.cut(p);
                            ev = ev.sub(1);
                            other!(p)
                        }
                        if !matches!(*role.add(p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
                            leave!(self.fail(p));
                        }
                        let x = *code.add(p + 1);
                        if matches!(x, e::LP | e::LB | e::TH | e::DOT | e::QDOT | e::INCDEC | e::TPL) {
                            ev = self.seek(p + 1);
                            self.cut(p + 1);
                            other!(p + 1)
                        }
                        settle!(p + 1);
                        next!()
                    }
                    e::POW => {
                        // Right associative, and nothing prefixed on its left
                        if lv!(top) >= UNARY_LV || *code.add(self.operand_start(p - 1)).sub(1) & !E == c::UNOP {
                            leave!(self.fail(p));
                        }
                        if *link.add(p) as usize == p {
                            wait!(c::POW, p);
                            settle!(p + 1);
                        }
                        next!()
                    }
                    e::TT | e::TM => {
                        resolve!(p);
                        if !STMTS && kind & TOP << 8 != 0 {
                            leave!(p);
                        }
                        leave!(self.fail(p));
                    }
                    x => {
                        let had = x >= E;
                        let x = x & !E;
                        if matches!(x, c::CASE | c::DEFAULT) {
                            statement!();
                            leave!(if mode == CLAUSE && lv!(top) == 0 { p } else { self.fail(p) });
                        }
                        if x == c::IN && *code.add(p).sub(1) & !E == c::PRIV {
                            w |= E as u32;
                            continue 'next;
                        }
                        if x < c::AWAIT && x != c::TH || x >= c::INCDEC && had || x == c::ERR {
                            leave!(self.fail(p));
                        }
                        if p == first {
                            if x == c::LET && {
                                let n = k!(self, p + 1);
                                is!(n, IDENTISH) || n == LBrace || n == LBracket
                            } {
                                *role.add(p) = VAR;
                                wait!(PLAIN, p);
                                fp = top;
                                kind = K_DECL;
                                declarator!(p + 1)
                            }
                            let q = call!(stmt_rare(p, x));
                            if q != EXPRESSION {
                                end_block!(q)
                            }
                        } else if had {
                            ev = ev.sub(1);
                            other!(p)
                        }
                        let free = lv!(top) < INFIX && self.front(p);
                        let q = call!(primary(p, x, free));
                        if q & WHOLE != 0 {
                            whole!(q & !WHOLE)
                        }
                        if q == p + 1 && matches!(x, c::LET | c::STATIC | c::YIELD | c::AWAIT) {
                            // A name after all: what `scan` thought of the next token is wrong.
                            let y = *code.add(q);
                            ev = self.seek(q);
                            if y == c::UNOP && matches!(k!(self, q), Plus | Minus) {
                                self.cut_at(q, c::ADD);
                                *role.add(q) = c::ADD;
                                ev = self.seek(q + 1);
                                pop!(c::ADD, q);
                                wait!(c::ADD, q);
                                settle!(q + 1);
                                next!()
                            }
                            if (*ev >> 8) as usize == q {
                                if y <= c::LB {
                                    *role.add(q) = if y == c::LP { CALL } else { INDEX };
                                }
                                w = *ev | E as u32;
                                ev = ev.add(1);
                                continue 'next;
                            }
                            other!(q)
                        }
                        done!(q)
                    }
                }
            }
        }
    }

    /// Operators that wait on the stack end at settled ones between `from` and `to`. Returns the top of the stack.
    #[cold]
    #[inline(never)]
    unsafe fn settle(&mut self, from: usize, to: usize, mut top: *mut u64) -> *mut u64 {
        unsafe {
            let mut i = from;
            while i < to && lv!(top) >= INFIX {
                let x = *self.code.add(i);
                if x & !E <= c::LB {
                    i = *self.link.add(i) as usize + 1;
                    continue;
                }
                if (e::OROR..=e::MUL).contains(&x) {
                    while lv!(top) >= (x & !E) as u32 {
                        link!(self, pos!(top), i);
                        top = top.sub(1);
                    }
                }
                i += 1;
            }
            top
        }
    }

    /// Whether an operand that starts at `i` may be all there is in front of `=` or `=>`.
    #[inline(always)]
    unsafe fn front(&self, i: usize) -> bool {
        unsafe {
            let x = *self.code.add(i).sub(1) & !E;
            let r = *self.role.add(i).sub(1);
            // `++` in front may be the end of the statement before, `await` a name, `in` part of a loop.
            FRONT[x as usize] || x == c::INCDEC && r != PREFIX || x == c::AWAIT && r == c::ID || x == c::IN && r == FOR_IN
        }
    }

    /// The first token of the operand that ends with token `i`, without prefix operators.
    #[inline(never)]
    unsafe fn operand_start(&self, mut i: usize) -> usize {
        unsafe {
            loop {
                match get!(self, i) {
                    NAME if i >= 2 && matches!(cls!(self, i - 1), c::DOT | c::QDOT) => i -= 2,
                    TAGGED => i -= 1,
                    c::INCDEC => i -= 1,
                    c::RP | c::RB | c::RC | c::TT => {
                        let open = *self.link.add(i) as usize;
                        match get!(self, open) {
                            CALL | INDEX | TAG_HEAD | NEWARGS => {
                                i = open - 1;
                                if cls!(self, i) == c::QDOT {
                                    i -= 1;
                                }
                            }
                            _ => return open,
                        }
                    }
                    _ => return i,
                }
            }
        }
    }
    /// Whether what stands before the `=` at `p` is not itself the right side of an operator.
    #[cold]
    #[inline(never)]
    unsafe fn lone(&self, p: usize) -> bool {
        unsafe {
            let start = self.operand_start(p - 1);
            self.front(start) || cls!(self, start - 1) == c::NEW
        }
    }

    /// A statement ends before `q` although nothing at `q` shows it: settled operators must not reach over it.
    #[cold]
    #[inline(never)]
    unsafe fn cut(&mut self, q: usize) {
        unsafe { self.cut_at(q, 0) }
    }
    /// The same for an operator at `q` that was not taken for one: all that hold at least as tightly as `level` end there.
    #[cold]
    #[inline(never)]
    unsafe fn cut_at(&mut self, q: usize, level: u8) {
        unsafe {
            let mut i = q;
            while i > 0 {
                i -= 1;
                let x = cls!(self, i);
                if (c::RP..=c::TT).contains(&x) {
                    i = (*self.link.add(i) as usize).min(i);
                    continue;
                }
                if x < c::OROR {
                    break;
                }
                if x <= c::UNOP && x >= level && *self.link.add(i) as usize > q {
                    link!(self, i, q);
                }
            }
        }
    }

    /// Token `q` starts a statement although an operand ends in front of it, and `scan` took it for the operand's
    /// continuation. `ev` is its event, if it has one.
    #[cold]
    #[inline(never)]
    unsafe fn starts(&mut self, q: usize, ev: *mut u32) -> bool {
        unsafe {
            let x = cls!(self, q);
            let own = (*ev >> 8) as usize == q;
            match x {
                c::LP | c::LB => {
                    set!(self, q, if x == c::LP { GROUP } else { ARRAY });
                    if !own && x == c::LP && *self.link.add(q) as usize == q + 1 && cls!(self, q + 2) != c::ARROW {
                        return false;
                    }
                }
                c::ADD => {
                    set!(self, q, UNARY);
                    *self.code.add(q) = c::UNOP;
                    if own {
                        *ev = (q << 8) as u32 | c::UNOP as u32;
                    } else {
                        let (mut i, mut depth) = (q + 1, 0);
                        loop {
                            let y = *self.code.add(i);
                            let z = y & !E;
                            if depth == 0 && i > q + 1 && ((c::CASE..=c::POW).contains(&z) || y >= e::UNOP && y <= e::EXTENDS && y != e::TPL) {
                                break;
                            }
                            depth += (z <= c::TH) as i32 - (c::RP..=c::TT).contains(&z) as i32;
                            i += 1;
                        }
                        link!(self, q, i);
                    }
                    return true;
                }
                c::TPL | c::TH | c::INCDEC => {}
                _ => return false,
            }
            if own {
                *ev = (q << 8) as u32 | x as u32;
            }
            true
        }
    }
