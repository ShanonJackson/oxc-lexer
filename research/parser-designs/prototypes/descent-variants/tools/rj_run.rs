    /// With `STMTS`: statements, as `mode` says. Without: one expression, or one bracket group from its opener; `mode` is
    /// the kind of frame. Returns the position behind what was read.
    ///
    /// This loop has the short ways of the frequent events. Whatever does not fit goes to `step`, which knows everything and
    /// handles one event; no arm may change the state before that is decided.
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
            let base = outer.add(1);
            let mut top = base;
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
            if !STMTS && kind == K_OBJ {
                w = (at << 8) as u32 | MEMBER as u32;
            } else {
                w = *ev;
                ev = ev.add(1);
            }

            macro_rules! leave { ($q:expr) => {{
                let q = $q;
                self.top = outer;
                self.fs = outer_fs;
                return q;
            }}; }
            macro_rules! put { ($i:expr, $e:expr) => { *link.add($i) = $e as u32 }; }
            macro_rules! entry { ($level:expr, $i:expr) => { ($level as u64) << 32 | ($i) as u64 }; }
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
            // Operators that hold at least as tightly as `level` end at `at`.
            macro_rules! pop { ($level:expr, $at:expr) => {
                while lv!(top) >= $level as u32 {
                    put!(pos!(top), $at);
                    top = top.sub(1);
                }
            }; }
            'next: loop {
                // The event behind this one, loaded early: so a jump that was predicted wrong is found out early.
                let ahead = *ev;
                let p = (w >> 8) as usize;
                #[cfg(feature = "trace")]
                self.trace.push((ev.offset_from(self.events.as_ptr()) as u32 - 1, w));
                'slow: {
                    macro_rules! next { () => {{
                        w = ahead;
                        ev = ev.add(1);
                        continue 'next;
                    }}; }
                    // The next event was used up.
                    macro_rules! skip { () => {{
                        w = *ev.add(1);
                        ev = ev.add(2);
                        continue 'next;
                    }}; }
                    macro_rules! ahead { ($i:expr, $class:expr) => { ahead == (($i) << 8) as u32 | $class as u32 }; }
                    // Operators that wait may end at one that `scan` settled, between `q` and the next event.
                    macro_rules! settle { ($q:expr) => {
                        if unlikely(lv!(top) >= INFIX) {
                            top = self.settle($q, (ahead >> 8) as usize, top);
                        }
                    }; }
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
                    // A statement starts at `q`, nothing but this event is behind `ev`.
                    macro_rules! start { ($q:expr) => {{
                        let q = $q;
                        first = q;
                        let how = STARTS[*code.add(q) as usize];
                        if unlikely(how > 1) && !self.starts(q, ev) {
                            leave!(self.fail(q));
                        }
                        ev = ev.add((how & 1) as usize);
                        w = *ev;
                        ev = ev.add(1);
                        continue 'next;
                    }}; }
                    // A statement that `fp` is the entry of ends before `q`. What waits for that: `return`, `var`, `else`, a loop.
                    macro_rules! end { ($q:expr) => {{
                        let q = $q;
                        put!(pos!(fp), q);
                        top = fp.sub((lv!(fp) == PLAIN) as usize);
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
                                    top = top.add(1);
                                    *top = entry!(PLAIN, q);
                                    first = q + 1;
                                    fp = top;
                                    kind = K_STMT;
                                    skip!();
                                }
                                put!(pos!(top), q);
                                top = top.sub(1);
                            }
                        }
                        fp = top;
                        kind = K_STMT;
                    }}; }
                    // A block starts at `q`, which is the next event.
                    macro_rules! enter { ($q:expr) => {{
                        let q = $q;
                        *role.add(q) = BLOCK;
                        top = top.add(1);
                        *top = q as u64;
                        fp = top;
                        first = q + 1;
                        skip!()
                    }}; }
                    macro_rules! statement { () => { if unlikely(p != first) { break 'slow } }; }
                    macro_rules! simple_key { ($q:expr) => { ahead!($q + 1, e::COLON) && is!(k!(self, $q), KEYISH) }; }
                    match w as u8 {
                        e::SEMI => {
                            if !STMTS || unlikely(kind & TOP << 8 == 0 || p == first) {
                                break 'slow;
                            }
                            resolve!(p);
                            end!(p + 1);
                            first = p + 1;
                            next!()
                        }
                        e::CM => {
                            resolve!(p);
                            if likely(kind & LIST << 8 != 0) {
                                top = fp.add(1);
                                *top = entry!(LOW, p);
                                next!()
                            }
                            if kind & OBJ << 8 != 0 {
                                if unlikely(!simple_key!(p + 1)) {
                                    break 'slow;
                                }
                                role.add(p + 1).cast::<u16>().write_unaligned(KEY as u16 | (PROP_COLON as u16) << 8);
                                top = fp.add(1);
                                *top = entry!(LOW, p + 2);
                                put!(p, p + 2);
                                skip!()
                            }
                            break 'slow
                        }
                        e::EQ => {
                            if unlikely(lv!(top) >= INFIX) {
                                break 'slow;
                            }
                            let last = *role.add(p - 1);
                            // The target is alone: `a`, `a.b`, or a longer one
                            let start = p - if last == c::NAME { 3 } else { 1 };
                            let plain = (*code.add(start) & !E).wrapping_sub(c::ID) <= c::SUPER - c::ID;
                            if unlikely(!(plain && FRONT[*code.add(start).sub(1) as usize & 0x7F])) && !self.lone(p) {
                                break 'slow;
                            }
                            if !(last == c::ID || last == c::NAME) && !(last == c::RB && *role.add(*link.add(p - 1) as usize) == INDEX) {
                                break 'slow;
                            }
                            top = top.add(1);
                            *top = entry!(LOW, p);
                            next!()
                        }
                        e::RP | e::RB => {
                            resolve!(p);
                            if unlikely(kind as u8 != w as u8 & !E) {
                                break 'slow;
                            }
                            put!(p, pos!(fp));
                            let was = kind;
                            shut!();
                            if STMTS && was & HEADED << 8 != 0 {
                                if *code.add(p + 1) & !E == c::LC {
                                    enter!(p + 1)
                                }
                                start!(p + 1)
                            }
                            if !STMTS && kind == K_DONE {
                                leave!(p + 1);
                            }
                            settle!(p + 1);
                            next!()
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
                            if unlikely(q > p && *code.add(q + 1) & !E == c::ARROW || *code.add(p + 1) == c::SPREAD) {
                                break 'slow;
                            }
                            open!(K_GROUP, p);
                            next!()
                        }
                        c::RC | e::RC => {
                            if kind & OBJ << 8 != 0 {
                                if unlikely((w as u8) < E) {
                                    break 'slow;
                                }
                                resolve!(p);
                                put!(p, pos!(fp));
                                shut!();
                                if !STMTS && kind == K_DONE {
                                    leave!(p + 1);
                                }
                                settle!(p + 1);
                                next!()
                            }
                            // The last statement may have no semicolon.
                            if !STMTS || unlikely(p != first || lv!(top) != 0) {
                                break 'slow;
                            }
                            let open = pos!(top);
                            if top == base {
                                if mode != BLOCK_BODY {
                                    break 'slow;
                                }
                                put!(open, p);
                                put!(p, open);
                                leave!(p + 1);
                            }
                            put!(open, p);
                            put!(p, open);
                            fp = top.sub(1);
                            end!(p + 1);
                            start!(p + 1)
                        }
                        c::LC | e::LC => {
                            if STMTS && p == first {
                                *role.add(p) = BLOCK;
                                top = top.add(1);
                                *top = p as u64;
                                fp = top;
                                first = p + 1;
                                next!()
                            }
                            if unlikely(w as u8 >= E || !simple_key!(p + 1)) {
                                break 'slow;
                            }
                            *role.add(p) = OBJECT;
                            open!(K_OBJ, p);
                            role.add(p + 1).cast::<u16>().write_unaligned(KEY as u16 | (PROP_COLON as u16) << 8);
                            top = top.add(1);
                            *top = entry!(LOW, p + 2);
                            skip!()
                        }
                        c::VAR | e::VAR if STMTS => {
                            statement!();
                            if unlikely(*role.add(p + 1) != c::ID || !ahead!(p + 2, e::EQ)) {
                                break 'slow;
                            }
                            role.add(p + 1).cast::<u16>().write_unaligned(BIND as u16 | (INIT as u16) << 8);
                            top = top.add(1);
                            *top = entry!(PLAIN, p);
                            fp = top;
                            kind = K_DECL;
                            top = top.add(1);
                            *top = entry!(LOW, p + 2);
                            skip!()
                        }
                        c::IF | e::IF if STMTS => {
                            statement!();
                            if unlikely(*code.add(p + 1) != c::LP) {
                                break 'slow;
                            }
                            *role.add(p + 1) = HEAD;
                            top = top.add(1);
                            *top = entry!(IF_THEN, p);
                            fp = top;
                            if (ahead >> 8) as usize == p + 1 {
                                open!(K_HEAD, p + 1);
                                skip!()
                            }
                            // Settled up to the closer
                            let q = *link.add(p + 1) as usize + 1;
                            if *code.add(q) & !E == c::LC {
                                enter!(q)
                            }
                            start!(q)
                        }
                        c::RETURN | e::RETURN if STMTS => {
                            statement!();
                            let y = *code.add(p + 1);
                            if unlikely(matches!(y, c::SEMI | c::RC | c::EOF) || self.nl(p + 1)) {
                                break 'slow;
                            }
                            top = top.add(1);
                            *top = entry!(PLAIN, p);
                            fp = top;
                            next!()
                        }
                        e::COLON => {
                            if unlikely(kind & COND << 8 == 0) {
                                break 'slow;
                            }
                            resolve!(p);
                            *role.add(p) = COND_C;
                            shut!();
                            top = top.add(1);
                            *top = entry!(LOW, p);
                            next!()
                        }
                        e::QUES => {
                            pop!(INFIX, p);
                            open!(K_COND, p);
                            next!()
                        }
                        e::OROR | e::ANDAND | e::BOR | e::XOR | e::BAND | e::EQL | e::REL | e::SHIFT | e::ADD | e::MUL => {
                            let level = w as u8 & !E;
                            pop!(level, p);
                            if *link.add(p) as usize == p {
                                top = top.add(1);
                                *top = entry!(level, p);
                                settle!(p + 1);
                            }
                            next!()
                        }
                        e::ID | e::STR | e::NUM | e::LIT | e::THIS => {
                            statement!();
                            next!()
                        }
                        // Listed, so that the jump needs no check of the range.
                        REST
                    }
                }
                let mut st = State { ev, top, fp, fs, outer, outer_fs, first, kind, mode, w };
                let q = self.step::<STMTS>(&mut st);
                if q != MORE {
                    return q;
                }
                State { ev, top, fp, fs, first, kind, w, .. } = st;
            }
        }
    }

