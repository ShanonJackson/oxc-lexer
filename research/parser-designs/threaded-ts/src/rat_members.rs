// Members of object literals, `async` and `export default`: steps of rat.rs.

// ------------------------------------------------------------------------------------------ members of an object

/// `a,`
step!(short_comma, z => {
    let i = z.p - 1;
    if unlikely(role!(z, i) != REF) {
        go!(z, member_rare::<true>)
    }
    role!(z, i) = SHORT;
    put!(z, pos!(z.top), z.p);
    at!(z.top, LOW, z.p);
    member!(z)
});
/// `a }`
step!(short_close, z => {
    let i = z.p - 1;
    if unlikely(role!(z, i) != REF) {
        go!(z, member_rare::<true>)
    }
    role!(z, i) = SHORT;
    go!(z, close)
});
/// `a = 1`, which only a pattern may have.
step!(short_default, z => {
    let i = z.p - 1;
    if unlikely(role!(z, i) != REF) {
        go!(z, member_rare::<true>)
    }
    role_pair!(z, i, SHORT, DEFAULT);
    let s = z.s();
    (*s).covers += 1;
    (*s).cover = z.p as u32;
    wait!(z, LOW, z.p);
    operand!(z)
});
/// A method whose key ends in front of the parenthesis or `<`, with the context of its body in `$bits`.
macro_rules! object_method { ($z:ident, $key:expr, $bits:expr, $open:expr) => {{
    let (key, open) = ($key, $open);
    frame!($z, L_ARROW, $bits, key, key);
    if unlikely(kind!($z, open) == Lt) {
        $z.p = open;
        from_token!($z, open + 1);
        function_tparams!($z)
    }
    params!($z, open)
}}; }
/// `a(`, `a<T>(`
step!(object_method, z => {
    let i = z.p - 1;
    if unlikely(!is!(kind!(z, i), KEYED) || role!(z, i) == NAME || kind!(z, z.p) == Lt && !(*z.s()).ts) {
        go!(z, member_rare::<true>)
    }
    role!(z, i) = KEY;
    object_method!(z, i, 0, z.p)
});
/// `get a()`
step!(object_accessor, z => {
    let i = z.p - 1;
    if likely(kind!(z, i) == Ident && role!(z, i) == REF)
        && is!(kind!(z, z.p), KEYED)
        && kind!(z, z.p + 1) == LParen
        && kind!(z, z.p + 2) == RParen
        && (*z.s()).is_text(i, b"get")
    {
        role_pair!(z, i, GET, KEY);
        object_method!(z, z.p, 0, z.p + 1)
    }
    go!(z, member_rare::<true>)
});
step!(object_spread, z => {
    wait!(z, LOW, z.p);
    same!(z)
});
step!(object_computed, z => {
    role!(z, z.p) = COMPUTED;
    if likely(z.c == c::RB as usize) {
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        z.p = z.q;
        go!(z, computed_end)
    }
    open!(z, T_KEY, z.p);
    operand!(z)
});
step!(computed_close, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    go!(z, computed_end)
});
/// Behind the bracket at `p`.
step!(computed_end, z => {
    let i = z.p + 1;
    if likely(kind!(z, i) == Colon) {
        wait!(z, LOW, i);
        from_token!(z, i + 1);
        operand!(z)
    }
    if kind!(z, i) == LParen || kind!(z, i) == Lt && (*z.s()).ts {
        object_method!(z, (*z.s()).n + 60, 0, i)
    }
    bad!(z, i)
});
/// A keyword as a key, or something rare.
step!(object_word, z => {
    let i = z.p + 1;
    if is!(kind!(z, z.p), NAMED) && kind!(z, i) == Colon {
        role!(z, z.p) = KEY;
        wait!(z, LOW, i);
        from_token!(z, i + 1);
        operand!(z)
    }
    go!(z, member_rare::<false>)
});
step!(object_async, z => {
    let i = z.p + 1;
    if is!(kind!(z, i), KEYED) && kind!(z, i + 1) == LParen && (*z.s()).goes_on(i) {
        role!(z, i) = KEY;
        object_method!(z, i, AWAIT_CTX, i + 1)
    }
    go!(z, object_word)
});
step!(member_rare<const LEAF: bool>, z => {
    let i = if LEAF { (*z.s()).before(z.p) } else { z.p };
    let ctx = (*z.s()).ctx | IN;
    let i = call!(z, property(i, ctx));
    if !matches!(kind!(z, i), Comma | RBrace) {
        bad!(z, i)
    }
    from_token!(z, i);
    after!(z)
});
/// A value, and in the parts `S` and `R` the start of a member that is not `a: b`.
static T_OBJ: T = {
    let mut t = with(with(WRONG, c::COMMA, F(comma_object)), c::RC, F(close));
    let mut i = 0;
    while i < 128 {
        t[S + i] = F(member_rare::<true>);
        t[R + i] = F(object_word);
        i += 1;
    }
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = F($f);)+ } }
    m! { S; COMMA => short_comma, RC => short_close, EQ => short_default, LP => object_method, LT => object_method, ID => object_accessor,
        LIT => object_accessor }
    m! { R; RC => close, SPREAD => object_spread, LB => object_computed, ASYNC => object_async }
    t
};
static T_KEY: T = with(WRONG, c::RB, F(computed_close));

// ------------------------------------------------------------------------------------------ async

step!(async_, z => {
    let s = z.s();
    let i = z.p + 1;
    let k = kind!(z, i);
    if likely((k == LParen || k == KwFunction || role!(z, i) == REF) && (*s).goes_on(i)) {
        if k == LParen {
            let e = (*s).params_ahead(i);
            // `async ()` and `async (...a)` can be calls.
            if likely(e != 0 && (e != LONG || !matches!(*z.info.add(i + 1) as u8 ^ SELF, c::RP | c::SPREAD))) {
                if lv!(z.top) >= INFIX {
                    bad!(z, z.p)
                }
                role!(z, i) = ARROW_PARAMS;
                if likely(e != LONG) {
                    event_at!(z, e + 1);
                    go!(z, async_arrow)
                }
                let t = z.top;
                *t.add(1) = z.tab as u64;
                at!(t.add(2), (*s).ctx, i);
                z.top = t.add(2);
                (*s).ctx |= AWAIT_CTX;
                z.tab = T_ASYNC_TAIL.as_ptr();
                open!(z, T_PARAMS, i);
                z.p = i;
                from_token!(z, i + 1);
                param!(z)
            }
        } else if k == KwFunction {
            go!(z, async_function::<false>)
        } else if kind!(z, i + 1) == Arrow {
            if lv!(z.top) >= INFIX {
                bad!(z, z.p)
            }
            role!(z, i) = BIND;
            event_at!(z, i + 1);
            go!(z, async_arrow)
        }
    }
    go!(z, primary)
});
/// `async` at the start of a statement.
step!(async_statement, z => {
    let k = kind!(z, z.p + 1);
    if k == KwFunction && (*z.s()).goes_on(z.p + 1) {
        if z.tab != T_STMT.as_ptr() {
            bad!(z, z.p)
        }
        go!(z, async_function::<true>)
    }
    if k == Colon {
        go!(z, statement_rare)
    }
    go!(z, async_)
});
step!(async_function<const DECL: bool>, z => {
    let s = z.s();
    let (first, fun) = (z.p, z.p + 1);
    let i = fun + 1;
    let level = if DECL { L_DECL } else { L_EXPR };
    role!(z, fun) = if DECL { FN_DECL } else { FN_EXPR };
    if likely(*z.info.add(i) == c::LP as u16 | 2 << 8 && role!(z, i) == REF) {
        role!(z, i) = BIND;
        frame!(z, level, AWAIT_CTX, first, fun);
        params!(z, i + 1)
    }
    if !DECL && kind!(z, i) == LParen {
        frame!(z, level, AWAIT_CTX, first, fun);
        params!(z, i)
    }
    let bits = AWAIT_CTX | if kind!(z, i) == Star { YIELD_CTX } else { 0 };
    let ctx = (*s).ctx | IN;
    let i = call!(z, function_name(fun, DECL, ctx, AWAIT_CTX));
    if kind!(z, i) != LParen {
        bad!(z, i)
    }
    frame!(z, level, bits, first, fun);
    params!(z, i)
});
/// Behind the parameters of an async arrow function. Below them: the table around, the context there and the parenthesis.
step!(async_params_end, z => {
    let s = z.s();
    let t = z.top;
    let open = pos!(t);
    (*s).ctx = lv!(t);
    z.tab = *t.sub(1) as *const F;
    z.top = t.sub(2);
    if (*s).ctx & AWAIT_CTX == 0 && (open..z.p).any(|i| kind!(z, i) == KwAwait) {
        // `await` can be a name in the arguments of a call, but not in these parameters. That is for the functions to sort out.
        (*s).again(open, z.p + 1);
        z.p = open - 1;
        from_token!(z, open);
        go!(z, primary)
    }
    go!(z, async_arrow)
});
step!(async_returns, z => {
    if !(*z.s()).ts {
        bad!(z, z.p)
    }
    // Types belong to the code around.
    (*z.s()).ctx = lv!(z.top);
    role!(z, z.p) = ANNOT;
    open!(z, T_ASYNC_RET, z.p);
    to_type!(z)
});
step!(async_returned, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    shut!(z);
    go!(z, async_params_end)
});
/// `=>` of an async function at `p`.
step!(async_arrow, z => {
    let s = z.s();
    if !(*s).goes_on(z.p) {
        bad!(z, z.p)
    }
    let old = (*s).ctx;
    if likely(z.c as u8 == c::LC | SELF) {
        (*s).ctx = ANY | RETURN_CTX | AWAIT_CTX;
        body!(z, L_ARROW, z.p, z.p, z.p + 1, old);
        statement!(z)
    }
    let around = place(z.tab);
    if around != IN {
        let ctx = old | around;
        let i = call!(z, arrow_body(z.p, ctx, AWAIT_CTX));
        whole!(z, i)
    }
    open!(z, T_APART, z.p);
    at!(z.fp, old, z.p);
    (*s).ctx = ANY | AWAIT_CTX;
    operand!(z)
});
static T_ASYNC_TAIL: T = {
    let mut t = [F(wrong); SIZE];
    t[D + c::ARROW as usize] = F(async_params_end);
    t[D + c::COLON as usize] = F(async_returns);
    t
};
static T_ASYNC_RET: T = with(TYPES, c::ARROW, F(async_returned));

// ------------------------------------------------------------------------------------------ export

step!(export_async, z => {
    if kind!(z, z.p + 2) != KwFunction || !(*z.s()).goes_on(z.p + 2) {
        go!(z, statement_rare)
    }
    exported!(z, async_function::<true>)
});
step!(export_default, z => {
    let i = z.p + 2;
    let k = kind!(z, i);
    if matches!(k, KwAbstract | KwInterface | At) || k == KwAsync && kind!(z, i + 1) == KwFunction {
        go!(z, statement_rare)
    }
    role!(z, i - 1) = EXPORT_DEFAULT;
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    if k == KwFunction || k == KwClass {
        // The declaration needs no name.
        (*z.s()).nameless = i;
        z.tab = T_STMT.as_ptr();
        z.p = i;
        from_token!(z, i + 1);
        if k == KwClass {
            go!(z, class_decl)
        }
        go!(z, function::<true>)
    }
    z.tab = T_DEFAULT.as_ptr();
    from_token!(z, i);
    operand!(z)
});
static T_DEFAULT: T = statements::<true>(F(wrong));

/// Answer of `params_ahead`: they are not plain.
const LONG: usize = 1;
impl Rat {
    /// What the parenthesis at `open` starts, if the tokens behind it say so at once: the end of plain parameters of an arrow function,
    /// which are read now, or `LONG` for others. 0 if nothing is known.
    #[inline(always)]
    unsafe fn params_ahead(&self, open: usize) -> usize {
        unsafe {
            let next = *self.info.add(open + 1) as u8;
            if matches!(next, c::COMMA | c::RP | c::COLON | c::QUES) || next == c::RP | SELF {
                // The closest parenthesis is the end of a plain list, so what follows it tells.
                if k!(self, self.closer(open) + 1) == Arrow {
                    let e = if self.ts { self.plain_params(open) } else { self.names(open, BIND, RParen) };
                    if likely(e != 0) {
                        return e;
                    }
                }
            }
            if next == c::LC | SELF && self.is_pattern(open + 1) {
                return LONG;
            }
            if next & 0x7F == c::RP || next == c::COMMA || next == c::SPREAD | SELF || next == c::COLON || next == c::QUES {
                // `() =>`, `(...a) =>`, `(a, b) =>`, `(a: T`, `(a?: T`
                const ONE: u16 = 2 << 8;
                let mut i = open + 1;
                while *self.info.add(i) == c::COMMA as u16 | ONE && get!(self, i) == REF {
                    i += 2;
                }
                let y = *self.info.add(i);
                let behind = *self.info.add(i + 2) as u8 ^ SELF;
                if (i == open + 1 && (y as u8 == c::RP | SELF || y as u8 == c::SPREAD | SELF))
                    || get!(self, i) == REF
                        && (y == c::RP as u16 | ONE && behind == c::ARROW
                            || y == c::COLON as u16 | ONE
                            || y == c::QUES as u16 | ONE && matches!(behind, c::COLON | c::COMMA | c::RP | c::EQ))
                {
                    return LONG;
                }
            }
            0
        }
    }
    /// Whether what starts with `<T extends`, whose constraint starts at `p`, can only be type parameters. A type assertion can start like that as well,
    /// `<T extends A ? B : C>d`, but it needs a `?` outside of all brackets. False also if the end of the constraint is not near.
    #[inline(never)]
    fn no_condition(&self, p: usize) -> bool {
        // One bit for each open bracket, set for `<`. In the expression of a computed name it can be a comparison, which nothing closes.
        let (mut open, mut depth) = (0u64, 0u32);
        for i in p..p + 62 {
            match k!(self, i) {
                Question | Eof if depth == 0 => return false,
                Comma | Eq | Gt if depth == 0 => return true,
                Lt => (open, depth) = (open << 1 | 1, depth + 1),
                LParen | LBracket | LBrace | TemplateHead | TemplateHeadCooked => (open, depth) = (open << 1, depth + 1),
                Gt if open & 1 != 0 => (open, depth) = (open >> 1, depth - 1),
                RParen | RBracket | RBrace | TemplateTail | TemplateTailCooked => {
                    while open & 1 != 0 {
                        (open, depth) = (open >> 1, depth - 1);
                    }
                    if depth == 0 {
                        return false;
                    }
                    (open, depth) = (open >> 1, depth - 1);
                }
                _ => {}
            }
        }
        false
    }
}
