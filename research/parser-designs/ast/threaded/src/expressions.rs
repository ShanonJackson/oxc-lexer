// Expressions: steps of engine.rs.

// ------------------------------------------------------------------------------------------ operators

step!(infix<const LEVEL: u8, const TAG: u8>, z => {
    // `&&` and `||` cannot be mixed with `??`.
    let least = if LEVEL == OROR { NULLISH } else { LEVEL };
    if unlikely(lv!(z.top) >= least || LEVEL == ANDAND && lv!(z.top) == NULLISH) {
        go!(z, infix_after::<LEVEL, TAG>)
    }
    let f = ahead!(z, A);
    infix_node!(z, LEVEL, TAG, val!(z, z.p - 1));
    then!(z, f)
});
/// The operator in front holds at least as tightly.
step!(infix_after<const LEVEL: u8, const TAG: u8>, z => {
    let f = ahead!(z, A);
    let mut v: *const u64 = val!(z, z.p - 1);
    let end = end!(z, z.p - 1);
    while lv!(z.top) >= LEVEL {
        if LEVEL == NULLISH && matches!(lv!(z.top), OROR | ANDAND) {
            bad!(z, z.p)
        }
        give!(z, v, end);
    }
    if (LEVEL == OROR || LEVEL == ANDAND) && lv!(z.top) == NULLISH {
        bad!(z, z.p)
    }
    infix_node!(z, LEVEL, TAG, v);
    then!(z, f)
});
step!(power, z => {
    // Right associative, and nothing prefixed on its left
    if lv!(z.top) >= UNARY {
        bad!(z, z.p)
    }
    infix_node!(z, POW, t::BINARY, val!(z, z.p - 1));
    operand!(z)
});
step!(question, z => {
    let f = ahead!(z, A, T_COND.as_ptr());
    let mut v: *const u64 = val!(z, z.p - 1);
    if lv!(z.top) >= INFIX {
        let end = end!(z, z.p - 1);
        while lv!(z.top) >= INFIX {
            give!(z, v, end);
        }
    }
    let e = new!(z, 64);
    w64(e, 0, start(*v) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    put(v, e.add(16));
    open!(z, T_COND, entry(e, 0, t::CONDITIONAL));
    then!(z, f)
});
step!(cond_colon, z => {
    let f = ahead!(z, A, (*z.fp.sub(1) as *const F));
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    let e = *z.fp;
    put(v, node(e).add(32));
    shut!(z);
    push!(z, e | (LOW as u64) << 8);
    then!(z, f)
});
/// `a ? :`, `a ? ,` or `a ? )`: perhaps an optional parameter.
step!(cond_empty, z => {
    if kind!(z, z.p - 1) != Question || z.top != z.fp {
        bad!(z, z.p)
    }
    shut!(z);
    go!(z, only_parameters)
});
/// `=` or `op=`.
step!(assign, z => {
    let f = ahead!(z, A);
    let v = *val!(z, z.p - 1);
    let tag = target_tag!(v, go!(z, assign_rare));
    if unlikely(lv!(z.top) >= INFIX) {
        bad!(z, z.p)
    }
    let e = new!(z, 48);
    w64(e, 0, start(v) as u64);
    w64(e, 8, id(z.p, 2) as u64 | (*OPERATOR.as_ptr().add(kind!(z, z.p) as usize) as u64) << 32);
    put_as(v, e.add(16), tag);
    push!(z, entry(e, LOW, t::ASSIGN));
    then!(z, f)
});
/// The same behind anything but a name or a member: a pattern, a target in parentheses, or nothing that could be one.
step!(assign_rare, z => {
    if lv!(z.top) >= INFIX {
        bad!(z, z.p)
    }
    let ctx = ctx!(z);
    let v = *val!(z, z.p - 1);
    let from = start(v);
    call!(z, assign_target(z.p, ctx));
    let e = new!(z, 48);
    w64(e, 0, from as u64);
    w64(e, 8, id(z.p, 2) as u64 | (*OPERATOR.as_ptr().add(kind!(z, z.p) as usize) as u64) << 32);
    put(val!(z, z.p - 1), e.add(16));
    push!(z, entry(e, LOW, t::ASSIGN));
    operand!(z)
});
step!(unary, z => {
    let f = ahead!(z, A);
    let e = new!(z, 32);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64 | (*PREFIX.as_ptr().add(kind!(z, z.p) as usize) as u64) << 32);
    push!(z, entry(e, UNARY, t::UNARY));
    then!(z, f)
});
step!(await_, z => {
    let s = z.s();
    let ctx = (*s).ctx & (AWAIT_CTX | UNDECIDED);
    if unlikely(ctx != AWAIT_CTX) {
        // Behind the name of a decorator there is something else.
        let surely = z.tab != T_DECORATOR.as_ptr() && (*s).surely_awaits(z.p);
        if ctx & AWAIT_CTX == 0 && !surely {
            // A name
            after!(z)
        }
        if ctx & UNDECIDED == 0 {
            bad!(z, z.p + 1)
        }
        (*s).found |= if surely { MODULE } else { AWAITS };
    }
    let e = new!(z, 32);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    push!(z, entry(e, UNARY, t::AWAIT));
    operand!(z)
});
/// `await a` as a statement; `await using a = b` is none.
step!(await_statement, z => {
    let s = z.s();
    if unlikely((*s).ctx & AWAIT_CTX == 0 && kind!(z, z.p + 1) == Colon) {
        go!(z, label_word)
    }
    if unlikely(is!(kind!(z, z.p + 2), IDENT)) && (*s).ctx & AWAIT_CTX != 0 && (*s).is_using(z.p) {
        go!(z, statement_rare)
    }
    go!(z, await_)
});
/// `a++`
step!(postfix, z => {
    let s = z.s();
    if !(*s).goes_on(z.p) {
        other!(z)
    }
    let mut v = *val!(z, z.p - 1);
    let from = start(v);
    let tag = target_tag!(v, {
        let ctx = ctx!(z);
        call!(z, simple_target(z.p, ctx));
        v = *val!(z, z.p - 1);
        v as u8
    });
    let e = new!(z, 32);
    w64(e, 0, from as u64 | (end!(z, z.p) as u64) << 32);
    w64(e, 8, id(z.p, 2) as u64 | (*PREFIX.as_ptr().add(kind!(z, z.p) as usize) as u64) << 32);
    put_as(v, e.add(16), tag);
    *val!(z, z.p) = entry(e, 0, t::UPDATE);
    tail!(z, z.p + 1)
});
/// `++a`, `++a.b`. What a call or an index may follow is a place of its own.
step!(prefix, z => {
    let e = new!(z, 32);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64 | (*PREFIX.as_ptr().add(kind!(z, z.p) as usize) as u64 | 1 << 8) << 32);
    open!(z, T_PREFIX, entry(e, UNARY, t::UPDATE));
    operand!(z)
});
/// The target of `++` ends in front of `p`, or where the simple operand in front of that starts.
step!(prefix_end<const BEHIND: bool>, z => {
    let mut i = z.p;
    if BEHIND {
        i = behind!(z);
    }
    asserted!(z, i);
    let ctx = ctx!(z);
    let mut v = *val!(z, i - 1);
    let tag = target_tag!(v, {
        call!(z, simple_target(i, ctx));
        v = *val!(z, i - 1);
        v as u8
    });
    let e = *z.fp & !LEVEL;
    put_as(v, node(e).add(16), tag);
    w32(node(e), 4, end!(z, i - 1));
    replace!(z, i - 1, e);
    shut!(z);
    if BEHIND {
        event_at!(z, i);
        other!(z)
    }
    after_tail!(z)
});
step!(primary, z => {
    let free = lv!(z.top) < INFIX;
    let ctx = ctx!(z);
    let i = call!(z, primary(z.p, free, ctx));
    if unlikely(i & (WHOLE | TAIL) != 0) {
        if i & WHOLE != 0 {
            whole!(z, i & !WHOLE)
        }
        tail!(z, i & !TAIL)
    }
    from_token!(z, i);
    after!(z)
});
/// Set in a position: a complete assignment expression ends there, no operator can follow.
pub(crate) const WHOLE: usize = 1 << 63;
/// Set in a position: an operand ends there that no call, member or `=` can follow.
pub(crate) const TAIL: usize = 1 << 62;

// ------------------------------------------------------------------------------------------ calls and members

/// `.a`
step!(dot, z => {
    sure!(z);
    if unlikely(!is!(kind!(z, z.p + 1), DOTTED)) {
        bad!(z, z.p + 1)
    }
    attach!(z);
    operand!(z)
});
/// `?.`. All of the chain is in one expression that ends with the last call or member.
step!(optional, z => {
    let v = *val!(z, z.p - 1);
    if z.tab != T_CHAIN.as_ptr() {
        let e = new!(z, 32);
        w64(e, 0, start(v) as u64);
        w64(e, 8, id(z.p, 2) as u64);
        open!(z, T_CHAIN, entry(e, 0, t::CHAIN));
    }
    sure!(z);
    if z.c as u8 & SELF != 0 {
        if !matches!(z.c as u8 ^ SELF, c::LP | c::LB | c::LT) {
            bad!(z, z.p + 1)
        }
        // The call finds what is called in front of the parenthesis.
        *val!(z, z.p) = v;
        after!(z)
    }
    if !is!(kind!(z, z.p + 1), DOTTED) {
        bad!(z, z.p + 1)
    }
    attach!(z);
    operand!(z)
});
/// The chain ends in front of `p`, or where the simple operand in front of that starts.
step!(chain_end<const BEHIND: bool>, z => {
    let mut i = z.p;
    if BEHIND {
        i = (*z.s()).before(i);
        if matches!(kind!(z, i), TemplateNoSub | TemplateNoSubCooked) {
            bad!(z, i)
        }
    }
    let v = *val!(z, i - 1);
    let tag = chain_tag!(v, bad!(z, i));
    let e = *z.fp;
    put_as(v, node(e).add(16), tag);
    w32(node(e), 4, end!(z, i - 1));
    replace!(z, i - 1, e);
    shut!(z);
    if BEHIND {
        event_at!(z, i);
        other!(z)
    }
    again!(z)
});
/// `(` of a call. `CHAIN`: there is a `?.` in front of it or further on the left.
step!(call_open<const CHAIN: bool>, z => {
    let f = ahead!(z, A, T_ARGS.as_ptr());
    let v = val!(z, z.p - 1);
    let e = new!(z, 64);
    let optional = CHAIN && kind!(z, z.p - 1) == OptionalChain;
    w64(e, 0, start(*v) as u64);
    w64(e, 8, id(z.p, 2) as u64 | (optional as u64) << 32);
    put(v, e.add(16));
    w64(e, 32, 0);
    if z.c & 0x7F == c::RP as usize {
        // `f()`, `f(a)`, `f(a.b)`
        let (q, n) = (z.q, z.c as u64 >> 7 ^ 1);
        put(val!(z, q - 1), e.sub(16));
        w64(e, 40, e as u64 - 16);
        w64(e, 48, n | n << 32);
        w64(e, 56, (*z.s()).arena);
        z.bump = e.sub(16 * n as usize);
        w32(e, 4, end!(z, q));
        *val!(z, q) = entry(e, 0, t::CALL);
        from_token!(z, q + 1);
        after!(z)
    }
    open!(z, T_ARGS, entry(e, 0, t::CALL));
    then!(z, f)
});
step!(comma_list, z => {
    let f = ahead!(z, A);
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    element!(z, v);
    then!(z, f)
});
/// A list of expressions ends at `p`, its vector lies `AT` bytes behind the start of the node.
step!(close_list<const AT: usize>, z => {
    let f = ahead!(z, C, (*z.fp.sub(1) as *const F));
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    element!(z, v);
    list_end!(z, AT);
    then!(z, f)
});
/// `[]`, `f(a, )`, `[a, ]`
step!(close_empty<const AT: usize>, z => {
    if unlikely(!matches!(kind!(z, z.p - 1), Comma | LParen | LBracket) || lv!(z.top) != 0) {
        bad!(z, z.p)
    }
    list_end!(z, AT);
    after!(z)
});
/// `[, a]`
step!(hole, z => {
    if unlikely(!matches!(kind!(z, z.p - 1), Comma | LBracket) || lv!(z.top) != 0) {
        bad!(z, z.p)
    }
    let e = new!(z, 16);
    w64(e, 0, *z.spans.add(z.p));
    w64(e, 8, id(z.p, 2) as u64);
    push!(z, entry(e, 0, tag!(ArrayExpressionElement::Elision)));
    operand!(z)
});
step!(spread_element<const TAG: u8>, z => {
    if unlikely(!matches!(kind!(z, z.p - 1), Comma | LParen | LBracket | LBrace) || lv!(z.top) != 0) {
        bad!(z, z.p)
    }
    let e = new!(z, 32);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    push!(z, entry(e, LOW, TAG));
    operand!(z)
});
step!(index_open<const CHAIN: bool>, z => {
    let v = val!(z, z.p - 1);
    let e = new!(z, 48);
    let optional = CHAIN && kind!(z, z.p - 1) == OptionalChain;
    w64(e, 0, start(*v) as u64);
    w64(e, 8, id(z.p, 2) as u64 | (optional as u64) << 32);
    put(v, e.add(16));
    if likely(z.c == c::RB as usize) {
        let q = z.q;
        put(val!(z, q - 1), e.add(32));
        w32(e, 4, end!(z, q));
        *val!(z, q) = entry(e, 0, t::COMPUTED);
        from_token!(z, q + 1);
        after!(z)
    }
    open!(z, T_INDEX, entry(e, 0, t::COMPUTED));
    operand!(z)
});
step!(index_close, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    let e = *z.fp;
    put(v, node(e).add(32));
    w32(node(e), 4, end!(z, z.p));
    *val!(z, z.p) = e;
    shut!(z);
    after!(z)
});
/// `new A(`. Everything else that can stand behind `new` is rare.
step!(new, z => {
    let v = val!(z, z.q - 1);
    if likely(z.c == c::LP as usize && matches!(*v as u8, t::IDENT | t::STATIC | t::THIS | t::PRIVATE)) {
        let open = z.q;
        let e = new!(z, 64);
        w64(e, 0, from!(z, z.p) as u64);
        w64(e, 8, id(z.p, 2) as u64);
        put(v, e.add(16));
        w64(e, 32, 0);
        let w = info!(z, open + 1);
        if w as u8 & !SELF == c::RP {
            let (q, n) = (open + (w >> 8) as usize, (w >> 7 & 1 ^ 1) as u64);
            put(val!(z, q - 1), e.sub(16));
            w64(e, 40, e as u64 - 16);
            w64(e, 48, n | n << 32);
            w64(e, 56, (*z.s()).arena);
            z.bump = e.sub(16 * n as usize);
            w32(e, 4, end!(z, q));
            *val!(z, q) = entry(e, 0, t::NEW);
            from_token!(z, q + 1);
            after!(z)
        }
        from_token!(z, open + 1);
        open!(z, T_ARGS, entry(e, 0, t::NEW));
        operand!(z)
    }
    if unlikely(kind!(z, z.p + 1) == Dot) {
        // `new.target`
        go!(z, primary)
    }
    let e = new!(z, 64);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    w64(e, 32, 0);
    open!(z, T_NEW, entry(e, UNARY, t::NEW));
    operand!(z)
});
/// `(` behind what is made: its arguments.
step!(new_arguments, z => {
    if unlikely(z.top != z.fp || *val!(z, z.p - 1) as u8 == t::SUPER) {
        bad!(z, z.p)
    }
    let e = *z.fp & !LEVEL;
    put(val!(z, z.p - 1), node(e).add(16));
    *z.fp = e;
    z.tab = T_ARGS.as_ptr();
    operand!(z)
});
/// There are none.
step!(new_end<const BEHIND: bool>, z => {
    let mut i = z.p;
    if BEHIND {
        i = behind!(z);
    }
    if unlikely(z.top != z.fp || kind!(z, i) == OptionalChain) {
        bad!(z, i)
    }
    let e = *z.fp & !LEVEL;
    let (v, types) = Core::<true>::unwrapped(*val!(z, i - 1));
    if v as u8 == t::UPDATE {
        bad!(z, i)
    }
    put(&raw const v, node(e).add(16));
    w64(node(e), 32, types);
    nothing!(z, node(e).add(40));
    w32(node(e), 4, end!(z, i - 1));
    replace!(z, i - 1, e);
    shut!(z);
    if BEHIND {
        event_at!(z, i);
        other!(z)
    }
    again!(z)
});
/// `super`, `yield`, `#a in b`.
step!(odd, z => {
    let s = z.s();
    let (k, i) = (kind!(z, z.p), z.p + 1);
    if likely(k == KwSuper) && (matches!(kind!(z, i), LParen | LBracket) || kind!(z, i) == Dot && !is_private(kind!(z, i + 1))) {
        after!(z)
    }
    if k == KwYield {
        if (*s).ctx & YIELD_CTX == 0 {
            // A name
            after!(z)
        }
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        let e = new!(z, 32);
        w64(e, 0, from!(z, z.p) as u64);
        w64(e, 8, id(z.p, 2) as u64);
        if !(*s).goes_on(i) || matches!(kind!(z, i), RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | TemplateMiddle | TemplateTail) {
            w32(e, 4, end!(z, z.p));
            w64(e, 16, NONE_EXPRESSION as u64);
            replace!(z, z.p, entry(e, 0, t::YIELD));
            whole!(z, i)
        }
        push!(z, entry(e, LOW, t::YIELD));
        if kind!(z, i) == Star {
            w8(e, 12, 1);
            from_token!(z, i + 1);
        }
        operand!(z)
    }
    if is_private(k) && kind!(z, i) == KwIn && lv!(z.top) < REL && place(z.tab, z.fp) & IN != 0 {
        let e = new!(z, 64);
        w64(e, 0, from!(z, z.p) as u64);
        w64(e, 8, id(i, 2) as u64);
        copy32(node(*val!(z, z.p)), e.add(16));
        push!(z, entry(e, REL, t::PRIVATE_IN));
        from_token!(z, i + 1);
        operand!(z)
    }
    go!(z, primary)
});
/// `import(a)`, `import.meta`
step!(import_operand, z => {
    let i = z.p + 1;
    if likely(kind!(z, i) == LParen) {
        if z.tab == T_NEW.as_ptr() {
            bad!(z, z.p)
        }
        let e = new!(z, 48);
        w64(e, 0, from!(z, z.p) as u64);
        w64(e, 8, id(z.p, 2) as u64 | (NO_PHASE as u64) << 32);
        open!(z, T_IMPORT, entry(e, 0, tag!(Expression::ImportExpression)));
        from_token!(z, i + 1);
        operand!(z)
    }
    if kind!(z, i) == Dot && (*z.s()).is_word(i + 1, b"meta") {
        let e = new!(z, 16);
        w64(e, 0, from!(z, z.p) as u64 | (end!(z, i + 1) as u64) << 32);
        w64(e, 8, id(z.p, 2) as u64);
        replace!(z, i + 1, entry(e, 0, tag!(Expression::ImportMeta)));
        (*z.s()).found |= MODULE;
        from_token!(z, i + 2);
        after!(z)
    }
    go!(z, primary)
});
/// `)` behind `import(a` or a comma there.
step!(import_close, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    element!(z, v);
    go!(z, import_end)
});
step!(import_end, z => {
    let n = z.top.offset_from_unsigned(z.fp);
    if !matches!(n, 1 | 2) || lv!(z.top) != 0 {
        bad!(z, z.p)
    }
    let e = *z.fp;
    put(z.fp.add(1), node(e).add(16));
    if n == 2 {
        put(z.fp.add(2), node(e).add(32));
    } else {
        w64(node(e), 32, NONE_EXPRESSION as u64);
    }
    w32(node(e), 4, end!(z, z.p));
    *val!(z, z.p) = e;
    shut!(z);
    after!(z)
});

// ------------------------------------------------------------------------------------------ brackets

step!(array, z => {
    let e = new!(z, 40);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    open!(z, T_ARRAY, entry(e, 0, t::ARRAY));
    operand!(z)
});
/// The names in the parenthesis at `p` are parameters of an arrow function, or it is a group.
step!(group, z => {
    let s = z.s();
    let e = (*s).params_ahead(z.p);
    if e != 0 {
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        if likely(e != LONG) {
            let f = new!(z, 48);
            z.bump = (*s).plain_params(z.p, e, FormalParameterKind::ArrowFormalParameters as u32, f, z.bump);
            *val!(z, e) = entry(f, 0, t::PARAMS);
            event_at!(z, e + 1);
            go!(z, (*z.tab.add(D + c::ARROW as usize)).0)
        }
        go!(z, arrow_params)
    }
    let e = new!(z, 32);
    w64(e, 0, from!(z, z.p) as u64);
    // The node has nothing in the last four bytes. This is for the case that it turns out to be something else.
    w64(e, 8, id(z.p, 2) as u64 | ((*s).covers as u64) << 32);
    open!(z, T_GROUP, entry(e, 0, t::PAREN));
    operand!(z)
});
/// `)` of a group. In TypeScript `:` may start a return type.
step!(close_group, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    let e = *z.fp;
    // Bundlers put functions into parentheses that are called at once.
    let x = *v;
    if unlikely(matches!(x as u8, t::FUNCTION | t::ARROW)) {
        w8(node(x), if x as u8 == t::ARROW { 58 } else { 93 }, 1);
        if unlikely((*z.s()).marked) {
            (*z.s()).pure_in_group(node(e), x);
        }
    }
    put(v, node(e).add(16));
    w32(node(e), 4, end!(z, z.p));
    *val!(z, z.p) = e;
    shut!(z);
    if unlikely(z.c as u8 == c::COLON | SELF || z.c as u8 == c::MARK | SELF && kind!(z, z.q) == Colon) {
        go!(z, group_colon)
    }
    after!(z)
});
/// `(a) :` with `p` at the parenthesis: in TypeScript perhaps `(a): T => b`.
step!(group_colon, z => {
    let s = z.s();
    if !(*s).ts {
        after!(z)
    }
    if !free!(z) {
        after!(z)
    }
    let ctx = ctx!(z);
    let e = node(*val!(z, z.p));
    let open = (*s).token(e);
    let i = call!(z, arrow_with_type(z.p, ctx));
    if i == 0 {
        after!(z)
    }
    if i == AGAIN {
        z.bump = e.add(GROUP_SIZE);
        event_at!(z, open);
        go!(z, group)
    }
    arrow_there!(z, i)
});
/// The comma in a group: a sequence, or a list of parameters.
step!(comma_group, z => {
    if unlikely(matches!(z.c as u8 ^ SELF, c::RP | c::SPREAD)) {
        // Only legal in front of `=>`: the group is read again as parameters.
        go!(z, group_params)
    }
    go!(z, comma_seq)
});
/// `:` in a group: in TypeScript a parameter.
step!(group_mark, z => {
    if !(*z.s()).ts {
        bad!(z, z.p)
    }
    go!(z, group_params)
});
/// The same further back in a sequence, or where an expression is due: what stands there is legal only in front of `=>`.
step!(only_parameters, z => {
    if z.tab == T_SEQ.as_ptr() {
        shut!(z);
    }
    if z.tab != T_GROUP.as_ptr() {
        bad!(z, z.p)
    }
    go!(z, group_params)
});
/// The group around `p` turned out to be a list of parameters. Nothing of it but its place is needed any more.
step!(group_params, z => {
    let e = node(*z.fp);
    shut!(z);
    read_again!(z, e)
});
/// The parenthesis at `p` opens the parameters of an arrow function.
step!(arrow_params, z => {
    unmark!(z);
    if lv!(z.top) >= INFIX {
        bad!(z, z.p)
    }
    let ctx = ctx!(z);
    let i = call!(z, arrow_head(z.p, ctx));
    if kind!(z, i) != Arrow {
        bad!(z, i)
    }
    event_at!(z, i);
    go!(z, arrow_typed)
});

// ------------------------------------------------------------------------------------------ sequences

/// The first comma of a sequence, wherever one can stand. What ends it is an event for the place around.
step!(comma_seq, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    let first = *v & !LEVEL;
    let e = new!(z, 40);
    w64(e, 0, start(first) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    let no_in = place(z.tab, z.fp) & IN == 0;
    open!(z, T_SEQ, entry(e, 0, t::SEQUENCE));
    if unlikely(no_in) {
        z.tab = T_SEQ_NO_IN.as_ptr();
    }
    push!(z, first);
    operand!(z)
});
step!(seq_end<const BEHIND: bool>, z => {
    let mut i = z.p;
    if BEHIND {
        i = behind!(z);
    }
    let mut v: *const u64 = val!(z, i - 1);
    settle!(z, v, i - 1);
    element!(z, v);
    let e = *z.fp;
    list!(z, z.fp, node(e).add(16));
    w32(node(e), 4, end!(z, i - 1));
    replace!(z, i - 1, e);
    shut!(z);
    if BEHIND {
        event_at!(z, i);
        other!(z)
    }
    // What stands here did not belong to the last part: `(a, () => {} + b)` is an error, and in `a, b++⏎(c)` the next line starts a statement.
    let x = *CLASS[(*z.s()).ts as usize].as_ptr().add(kind!(z, z.p) as usize);
    if unlikely(!ends!(x | SELF)) {
        other!(z)
    }
    go!(z, (*z.tab.add(E + x as usize)).0)
});
/// `in` ends an expression in the head of `for`.
step!(seq_relation, z => {
    if kind!(z, z.p) == KwIn {
        go!(z, seq_end::<false>)
    }
    go!(z, infix::<REL, { t::BINARY }>)
});

// ------------------------------------------------------------------------------------------ templates

step!(template, z => {
    let e = new!(z, 64);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    open!(z, T_TPL, entry(e, 0, t::TEMPLATE));
    push!(z, *val!(z, z.p));
    operand!(z)
});
/// A template without a substitution behind an operand, or behind type arguments, which `Core` has.
step!(tagged<const TYPED: bool>, z => {
    // `a?.b` cannot be a tag.
    if z.tab == T_CHAIN.as_ptr() {
        bad!(z, z.p)
    }
    if unlikely((*z.s()).escapes) {
        (*(*z.s()).tagged).push(z.p as u32);
    }
    let v = val!(z, z.p - 1);
    let e = new!(z, 104);
    w64(e, 0, start(*v) as u64 | (end!(z, z.p) as u64) << 32);
    w64(e, 8, id(z.p, 2) as u64);
    put(v, e.add(16));
    w64(e, 32, if TYPED { (*z.s()).slot } else { 0 });
    let literal = node(*val!(z, z.p));
    copy32(literal, e.add(40));
    copy32(literal.add(32), e.add(72));
    replace!(z, z.p, entry(e, 0, t::TAGGED));
    after!(z)
});
step!(tagged_long<const TYPED: bool>, z => {
    if z.tab == T_CHAIN.as_ptr() {
        bad!(z, z.p)
    }
    if unlikely((*z.s()).escapes) {
        (*(*z.s()).tagged).push(z.p as u32);
    }
    let v = val!(z, z.p - 1);
    let e = new!(z, 104);
    w64(e, 0, start(*v) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    put(v, e.add(16));
    w64(e, 32, if TYPED { (*z.s()).slot } else { 0 });
    w64(e, 40, from!(z, z.p) as u64);
    w64(e, 48, id(z.p, 0) as u64);
    open!(z, T_TPL, entry(e, 0, t::TAGGED));
    push!(z, *val!(z, z.p));
    operand!(z)
});
step!(template_middle, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    element!(z, v);
    push!(z, *val!(z, z.p));
    operand!(z)
});
/// The parts and the expressions between them have taken turns on the stack.
step!(template_close, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    element!(z, v);
    push!(z, *val!(z, z.p));
    let e = *z.fp;
    let literal = if e as u8 == t::TAGGED { node(e).add(40) } else { node(e) };
    let n = (z.top.offset_from_unsigned(z.fp) - 1) / 2;
    let parts = new!(z, 48 * (n + 1) + 16 * n);
    let values = parts.add(48 * (n + 1));
    let mut from: *const u64 = z.fp.add(1);
    for i in 0..n {
        let part = node(*from);
        copy32(part, parts.add(48 * i));
        copy32(part.add(16), parts.add(48 * i + 16));
        put(from.add(1), values.add(16 * i));
        from = from.add(2);
    }
    let part = node(*from);
    copy32(part, parts.add(48 * n));
    copy32(part.add(16), parts.add(48 * n + 16));
    let end = end!(z, z.p);
    let arena = (*z.s()).arena;
    w32(node(e), 4, end);
    w32(literal, 4, end);
    w64(literal, 16, parts as u64);
    w64(literal, 24, (n as u64 + 1) | (n as u64 + 1) << 32);
    w64(literal, 32, arena);
    w64(literal, 40, values as u64);
    w64(literal, 48, n as u64 | (n as u64) << 32);
    w64(literal, 56, arena);
    replace!(z, z.p, e);
    shut!(z);
    after!(z)
});

// ------------------------------------------------------------------------------------------ comments that say something

/// An operand with a comment `/* @__PURE__ */` or `/* @__NO_SIDE_EFFECTS__ */` in front of it: what is attached to it, up to the last call, belongs to it.
step!(mark, z => {
    border!(z, A);
    go!(z, mark_there)
});
step!(mark_there, z => {
    let s = z.s();
    let x = (*s).class_of(z.p);
    // Such a comment in front of an operator says nothing, and neither does one in front of the class that `new` makes something of.
    if z.tab == T_NEW.as_ptr() && x.wrapping_sub(c::TPL) <= c::NAME - c::TPL {
        go!(z, mark_operand)
    }
    // Nor one where no operand is.
    if z.tab == T_NEW.as_ptr() || (*s).is_prefix(z.p) || ends!(x | SELF) {
        go!(z, (*z.tab.add(B + x as usize)).0)
    }
    let decorator = z.tab == T_DECORATOR.as_ptr();
    // Not a node but a token
    open!(z, T_PURE, entry(z.p as *const u8, 0, t::PAREN));
    if decorator {
        z.tab = T_PURE_DECORATOR.as_ptr();
    }
    go!(z, mark_operand)
});
/// The same at the start of a statement, which need not be an expression.
step!(mark_statement, z => {
    border!(z, S);
    let s = z.s();
    let x = (*s).class_of(z.p) as usize;
    if !ends!(x as u8 | SELF) {
        // The statement as a whole may be what the comment is about.
        hint!(z, z.p);
    }
    if x.wrapping_sub(c::TPL as usize) <= (c::NAME - c::TPL) as usize {
        let e = (*s).operand_end(z.p);
        let k = (*s).class_of(e) as usize;
        if (*z.tab.add(S + k)).0 as usize == (*z.tab.add(A + k)).0 as usize {
            go!(z, mark_there)
        }
        // A label, or a word that starts a declaration
        z.p = e;
        need!(z, e + 1);
        from_token!(z, e + 1);
        go!(z, (*z.tab.add(S + k)).0)
    }
    let (k, next) = (kind!(z, z.p), kind!(z, z.p + 1));
    let expression = match x as u8 {
        c::LP | c::LB | c::NEW | c::TH => true,
        c::ASYNC => !matches!(next, KwFunction | Colon),
        c::IMPORT => matches!(next, LParen | Dot),
        c::LET => !(is!(next, IDENT) || matches!(next, LBrace | LBracket | Colon)),
        // `await` and `yield` as names
        c::AWAIT | c::ODD => matches!(k, KwSuper | RegExp) || is_name(k, (*s).ctx) && next != Colon,
        _ => false,
    };
    if expression {
        go!(z, mark_there)
    }
    go!(z, (*z.tab.add(R + x)).0)
});
/// There is such a comment in front of the event at hand, which does not care.
step!(marked<const PART_: usize>, z => {
    if PART_ == D {
        border!(z, C);
    } else if likely((*z.s()).no_mark(z.p)) {
        tail!(z, z.p)
    }
    let x = (*z.s()).class_of(z.p) as usize;
    go!(z, (*z.tab.add(PART_ + x)).0)
});
/// The same in front of a member of an object or a class.
step!(marked_start, z => {
    border!(z, S);
    let s = z.s();
    let x = (*s).class_of(z.p) as usize;
    if x.wrapping_sub(c::TPL as usize) <= (c::NAME - c::TPL) as usize {
        let e = (*s).operand_end(z.p);
        let k = (*s).class_of(e) as usize;
        z.p = e;
        need!(z, e + 1);
        from_token!(z, e + 1);
        go!(z, (*z.tab.add(S + k)).0)
    }
    go!(z, (*z.tab.add(R + x)).0)
});
step!(mark_operand, z => {
    let s = z.s();
    let x = (*s).class_of(z.p) as usize;
    if x.wrapping_sub(c::TPL as usize) <= (c::NAME - c::TPL) as usize {
        // The event is the one behind the operand.
        let e = (*s).operand_end(z.p);
        let k = (*s).class_of(e) as usize;
        z.p = e;
        need!(z, e + 1);
        from_token!(z, e + 1);
        go!(z, (*z.tab.add(A + k)).0)
    }
    go!(z, (*z.tab.add(B + x)).0)
});
step!(mark_end<const BEHIND: bool>, z => {
    let mut i = z.p;
    if BEHIND {
        i = behind!(z);
    }
    asserted!(z, i);
    let token = node(*z.fp) as usize;
    let s = z.s();
    let v = *val!(z, i - 1);
    shut!(z);
    // Nothing belongs to the operand any more: an expression ends there, or what follows starts the next statement.
    let x = (*s).class_of(i);
    let alone = ends!(x | SELF) || x > c::TPL || matches!(x, c::BANG | c::INCDEC | c::AS) && !(*s).goes_on(i);
    (*s).pure(token, v, lv!(z.top) < INFIX && alone);
    if unlikely(*z.top as u8 == TS_ASSERTION) {
        (*s).pure_assertions(z.top, v);
    }
    if BEHIND {
        event_at!(z, i);
        other!(z)
    }
    again!(z)
});

// ------------------------------------------------------------------------------------------ expressions that a function asks for

step!(enter_operand, z => { operand!(z) });
/// The expression ends in front of `p`, or where the simple operand in front of that starts.
step!(leave<const BEHIND: bool>, z => {
    let mut i = z.p;
    if BEHIND {
        i = behind!(z);
    }
    let mut v: *const u64 = val!(z, i - 1);
    settle!(z, v, i - 1);
    if z.top != z.fp {
        bad!(z, i)
    }
    let v = *v & !LEVEL;
    if *val!(z, i - 1) != v {
        replace!(z, i - 1, v);
    }
    (*z.s()).bump = z.bump;
    return i;
});
/// The same for an operand on its own.
step!(leave_unit<const BEHIND: bool>, z => {
    let mut i = z.p;
    if BEHIND {
        i = behind!(z);
    }
    if z.top != z.fp {
        bad!(z, i)
    }
    (*z.s()).bump = z.bump;
    return i;
});
step!(leave_relation, z => {
    if kind!(z, z.p) == KwIn {
        go!(z, leave::<false>)
    }
    go!(z, infix::<REL, { t::BINARY }>)
});
/// Behind a class that a function has asked for.
step!(done<const BEHIND: bool>, z => {
    let mut i = z.p;
    if BEHIND {
        i = (*z.s()).before(i);
    }
    (*z.s()).bump = z.bump;
    return i;
});
/// A word that is a name here.
step!(name, z => { after!(z) });
