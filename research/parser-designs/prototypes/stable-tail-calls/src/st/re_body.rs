// `rd` with the first two ideas of `ra` and nothing else: token classes and the way to the next event come from one SIMD pass, and simple
// operands (`a`, `a.b.c`, literals) are not visited. The control is that of `rd`: functions that call each other, a loop over operators.
// Included by `mod.rs` twice: with `EVERY`, simple operands are visited, too, and only the classes come from the first pass.
include!("common.rs");

/// Levels below those of the operators, which are the classes themselves.
const COMMA_LV: u8 = 1;
const ASSIGN_LV: u8 = 2;
const COND_LV: u8 = 3;
const PREFIX_LV: u8 = 100;
/// What a token behind an operand binds with; 0 if it ends the expression. Postfix operators bind most tightly.
static BP: [u8; 128] = {
    let mut t = [0; 128];
    t[c::CM as usize] = COMMA_LV;
    t[c::EQ as usize] = ASSIGN_LV;
    t[c::ASOP as usize] = ASSIGN_LV;
    t[c::ARROW as usize] = ASSIGN_LV;
    t[c::QUES as usize] = COND_LV;
    let mut i = c::OROR as usize;
    while i <= c::MUL as usize {
        t[i] = i as u8;
        i += 1;
    }
    t[c::POW as usize] = c::POW;
    let post = [c::DOT, c::QDOT, c::LP, c::LB, c::TPL, c::TH, c::INCDEC];
    let mut i = 0;
    while i < post.len() {
        t[post[i] as usize] = 127;
        i += 1;
    }
    t
};
const _: () = assert!(c::POW < PREFIX_LV && c::POW > c::MUL);

impl Cx {
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.expr(p, COMMA_LV, false) }
    }
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.expr(p, 0, false) }
    }
    unsafe fn one_no_in(&mut self, p: usize) -> usize {
        unsafe { self.expr(p, COMMA_LV, true) }
    }
    unsafe fn seq_no_in(&mut self, p: usize) -> usize {
        unsafe { self.expr(p, 0, true) }
    }

    /// An expression that starts with token `i`, up to the first operator that does not bind more tightly than `min`.
    unsafe fn expr(&mut self, i: usize, min: u8, noin: bool) -> usize {
        unsafe {
            let (mut p, x) = if EVERY { (i, (get!(self, i) | SELF) as usize) } else { Lane::next(self.info, i) };
            let mut x = x as u8;
            if x & SELF != 0 {
                let q = match x & 0x7F {
                    c::LP => {
                        let q = self.paren(p, min);
                        if get!(self, q) == c::ARROW {
                            return self.arrow(q, min, noin);
                        }
                        q
                    }
                    c::LB => {
                        set!(self, p, ARRAY);
                        self.array(p)
                    }
                    c::LC => {
                        set!(self, p, OBJECT);
                        self.object(p)
                    }
                    c::UNOP | c::ADD => {
                        set!(self, p, UNARY);
                        let q = self.expr(p + 1, PREFIX_LV, false);
                        if get!(self, q) == c::POW {
                            return self.fail(q);
                        }
                        link!(self, p, q);
                        q
                    }
                    c::FN => self.function(p, p, FN_EXPR, 0),
                    c::TPL..=c::THIS if EVERY => p + 1,
                    x => {
                        let q = self.primary(p, x, min < c::OROR);
                        if q & WHOLE != 0 {
                            return self.whole(q & !WHOLE, min, noin);
                        }
                        q
                    }
                };
                p = q;
                x = get!(self, q);
            }
            loop {
                // `p` follows an operand.
                let bp = BP[x as usize & 0x7F];
                if bp <= min {
                    if unlikely(bp == ASSIGN_LV && min >= c::OROR) {
                        return self.fail(p);
                    }
                    return p;
                }
                match x {
                    c::DOT => {
                        if get!(self, p + 1) != c::NAME {
                            return self.fail(p + 1);
                        }
                        let (q, y) = if EVERY { (p + 2, get!(self, p + 2) as usize) } else { Lane::next(self.info, p + 1) };
                        p = q;
                        x = y as u8;
                    }
                    c::LP => {
                        p = self.args(p);
                        x = get!(self, p);
                    }
                    c::LB => {
                        p = self.index(p);
                        x = get!(self, p);
                    }
                    c::QDOT => {
                        match get!(self, p + 1) {
                            c::QNAME => p += 2,
                            c::LP | c::LB => p += 1,
                            _ => return self.fail(p + 1),
                        }
                        x = get!(self, p);
                    }
                    c::TPL => {
                        set!(self, p, TAGGED);
                        p += 1;
                        x = get!(self, p);
                    }
                    c::TH => {
                        p = self.template(p, TAG_HEAD);
                        x = get!(self, p);
                    }
                    c::INCDEC => {
                        if self.nl(p) {
                            return p;
                        }
                        if !matches!(get!(self, p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
                            return self.fail(p);
                        }
                        p += 1;
                        x = get!(self, p);
                        if BP[x as usize & 0x7F] == 127 {
                            return p;
                        }
                    }
                    c::OROR..=c::MUL => {
                        if noin && x == c::REL && k!(self, p) == KwIn {
                            return p;
                        }
                        let q = self.expr(p + 1, x, noin);
                        link!(self, p, q);
                        p = q;
                        x = get!(self, q);
                    }
                    c::POW => {
                        let q = self.expr(p + 1, c::POW - 1, noin);
                        link!(self, p, q);
                        p = q;
                        x = get!(self, q);
                    }
                    c::EQ | c::ASOP => {
                        if get!(self, p - 1) | (c::ID ^ c::NAME) != c::NAME {
                            self.target_of(p, x);
                        }
                        let q = self.expr(p + 1, COMMA_LV, noin);
                        link!(self, p, q);
                        p = q;
                        x = get!(self, q);
                    }
                    c::QUES => {
                        let q = self.expr(p + 1, COMMA_LV, false);
                        if get!(self, q) != c::COLON {
                            return self.fail(q);
                        }
                        link!(self, p, q);
                        set!(self, q, COND_C);
                        let e = self.expr(q + 1, COMMA_LV, noin);
                        link!(self, q, e);
                        p = e;
                        x = get!(self, e);
                    }
                    c::ARROW => {
                        // `a =>`
                        if get!(self, p - 1) != c::ID || (if EVERY { i + 1 } else { Lane::next(self.info, i).0 }) != p {
                            return self.fail(p);
                        }
                        set!(self, p - 1, BIND);
                        return self.arrow(p, min, noin);
                    }
                    _ => {
                        // A comma. `(a, )` and `(a, ...b)` are only legal in front of `=>`: `paren` reads them again.
                        if matches!(get!(self, p + 1), c::RP | c::SPREAD) {
                            return p;
                        }
                        set!(self, p, SEQ);
                        let q = self.expr(p + 1, COMMA_LV, noin);
                        link!(self, p, q);
                        p = q;
                        x = get!(self, q);
                    }
                }
            }
        }
    }

    /// `p` is `=>`, its parameters are done.
    unsafe fn arrow(&mut self, p: usize, min: u8, noin: bool) -> usize {
        unsafe {
            if self.nl(p) {
                return self.fail(p);
            }
            if get!(self, p + 1) == c::LC {
                let old = self.ctx;
                self.ctx = old & AWAIT_CTX;
                let q = self.block(p + 1, FNBODY);
                self.ctx = old;
                link!(self, p, q);
                return self.whole(q, min, noin);
            }
            let q = self.expr(p + 1, COMMA_LV, noin);
            link!(self, p, q);
            self.whole(q, min, noin)
        }
    }

    /// Behind something that only a comma can follow.
    unsafe fn whole(&mut self, mut p: usize, min: u8, noin: bool) -> usize {
        unsafe {
            while min < COMMA_LV && get!(self, p) == c::CM && !matches!(get!(self, p + 1), c::RP | c::SPREAD) {
                set!(self, p, SEQ);
                let q = self.expr(p + 1, COMMA_LV, noin);
                link!(self, p, q);
                p = q;
            }
            p
        }
    }

    /// `( ... )`; returns the position behind it, or that of `=>` if it was a list of parameters.
    unsafe fn paren(&mut self, p: usize, min: u8) -> usize {
        unsafe {
            let mut i = p + 1;
            let x = get!(self, i);
            let mut parameters = matches!(x, c::RP | c::SPREAD);
            if x == c::ID {
                while get!(self, i) == c::ID && get!(self, i + 1) == c::CM {
                    i += 2;
                }
                parameters = get!(self, i) == c::ID && get!(self, i + 1) == c::RP && get!(self, i + 2) == c::ARROW;
            }
            if !parameters {
                set!(self, p, GROUP);
                let q = self.expr(p + 1, 0, false);
                match get!(self, q) {
                    c::RP => {
                        link!(self, p, q);
                        link!(self, q, p);
                        if get!(self, q + 1) != c::ARROW {
                            return q + 1;
                        }
                        if !self.alone(p) {
                            return self.fail(q + 1);
                        }
                        self.regroup(p, q + 1);
                    }
                    c::CM => self.regroup(p, q),
                    _ => return self.fail(q),
                }
            }
            if min >= c::OROR {
                return self.fail(p);
            }
            self.arrow_head(p)
        }
    }

    unsafe fn closed(&mut self, open: usize, p: usize, class: u8) -> usize {
        unsafe {
            if unlikely(get!(self, p) != class) {
                return self.fail(p);
            }
            link!(self, open, p);
            link!(self, p, open);
            p + 1
        }
    }
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.list(open, c::RP) }
    }
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.list(open, c::RB) }
    }
    /// Elements separated by commas, up to `closer`; holes are allowed in arrays.
    unsafe fn list(&mut self, open: usize, closer: u8) -> usize {
        unsafe {
            let mut sep = open;
            loop {
                let mut p = sep + 1;
                let x = get!(self, p);
                if x == c::SPREAD {
                    let q = self.expr(p + 1, COMMA_LV, false);
                    link!(self, p, q);
                    p = q;
                } else if x != closer && (x != c::CM || closer != c::RB) {
                    p = self.expr(p, COMMA_LV, false);
                }
                link!(self, sep, p);
                if get!(self, p) != c::CM {
                    return self.closed(open, p, closer);
                }
                sep = p;
            }
        }
    }
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe {
            let q = self.expr(open + 1, 0, false);
            self.closed(open, q, c::RB)
        }
    }
    /// `(a)` where no arrow function can be.
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe {
            let q = self.expr(open + 1, 0, false);
            self.closed(open, q, c::RP)
        }
    }
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe {
            let mut sep = open;
            loop {
                let p = sep + 1;
                let x = get!(self, p);
                let q;
                if likely(get!(self, p + 1) == c::COLON && x.wrapping_sub(c::ID) <= c::NUM - c::ID) {
                    set!(self, p, KEY);
                    q = self.expr(p + 2, COMMA_LV, false);
                    link!(self, p + 1, q);
                } else {
                    q = self.property(p);
                }
                link!(self, sep, q);
                if get!(self, q) != c::CM {
                    return self.closed(open, q, c::RC);
                }
                sep = q;
            }
        }
    }

    /// Statements up to what ends them. `level` says what they are the body of, `open` is their brace.
    unsafe fn statements(&mut self, mut p: usize, level: u32, open: usize) -> usize {
        unsafe {
            if level == STOP {
                return self.statement(p);
            }
            loop {
                match get!(self, p) {
                    c::RC => {
                        if level == L_BLOCK {
                            return self.closed(open, p, c::RC);
                        }
                        return if level == L_CLAUSE { p } else { self.fail(p) };
                    }
                    c::CASE | c::DEFAULT => return if level == L_CLAUSE { p } else { self.fail(p) },
                    c::EOF => return if level == L_PROGRAM { p } else { self.fail(p) },
                    _ => p = self.statement(p),
                }
            }
        }
    }

    unsafe fn statement(&mut self, p: usize) -> usize {
        unsafe {
            let (q, x) = if !EVERY {
                Lane::next(self.info, p)
            } else if get!(self, p).wrapping_sub(c::TPL) <= c::THIS - c::TPL {
                (p + 1, get!(self, p + 1) as usize)
            } else {
                (p, (get!(self, p) | SELF) as usize)
            };
            let mut x = x as u8;
            if x & SELF == 0 {
                if x == c::COLON {
                    if q != p + 1 || get!(self, p) != c::ID {
                        return self.fail(q);
                    }
                    set!(self, p, LABEL);
                    set!(self, q, LABEL_COLON);
                    let e = self.statement(q + 1);
                    link!(self, q, e);
                    return e;
                }
                return self.expression_statement(p);
            }
            x &= 0x7F;
            if x == c::LET {
                let next = k!(self, p + 1);
                if is!(next, IDENTISH) || next == LBrace || next == LBracket {
                    set!(self, p, VAR);
                    x = c::VAR;
                }
            }
            let q = match x {
                c::LP | c::LB | c::UNOP | c::ADD | c::TH | c::INCDEC | c::NEW | c::SUPER => return self.expression_statement(p),
                c::LC => return self.statements(p + 1, L_BLOCK, p),
                c::VAR => {
                    let q = self.var_decl(p, false);
                    self.semicolon(q)
                }
                c::IF => {
                    let q = self.head(p + 1);
                    let mut q = self.statement(q);
                    if get!(self, q) == c::ELSE {
                        let e = self.statement(q + 1);
                        link!(self, q, e);
                        q = e;
                    }
                    q
                }
                c::WHILE | c::WITH => {
                    let q = self.head(p + 1);
                    self.statement(q)
                }
                c::FOR => {
                    let q = self.for_head(p);
                    self.statement(q)
                }
                c::RETURN => {
                    let mut q = p + 1;
                    if !matches!(get!(self, q), c::SEMI | c::RC | c::EOF) && !self.nl(q) {
                        q = self.expr(q, 0, false);
                    }
                    self.semicolon(q)
                }
                c::FN => return self.function(p, p, FN_DECL, 0),
                x => {
                    let q = self.stmt_rare(p, x);
                    if q == EXPRESSION {
                        return self.expression_statement(p);
                    }
                    return q;
                }
            };
            link!(self, p, q);
            q
        }
    }
    unsafe fn expression_statement(&mut self, p: usize) -> usize {
        unsafe {
            let q = self.expr(p, 0, false);
            self.semicolon(q)
        }
    }
}
