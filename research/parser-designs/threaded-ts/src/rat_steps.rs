// The steps of rat.rs for parameters, types and the declarations of TypeScript.

/// In the tables of types: what to do if an event does not continue the type.
const OTHER: usize = 127;


// ------------------------------------------------------------------------------------------ types

step!(t_union, z => {
    pop!(z, LV_BOR);
    role!(z, z.p) = TUNION;
    wait!(z, LV_BOR, z.p);
    same_type!(z)
});
step!(t_inter, z => {
    pop!(z, LV_BAND);
    role!(z, z.p) = TINTER;
    wait!(z, LV_BAND, z.p);
    same_type!(z)
});
/// `|` or `&` in front of a type.
step!(t_lead, z => {
    let before = role!(z, z.p - 1);
    let wrong = if kind!(z, z.p) == Pipe {
        inner_type!(before)
    } else {
        matches!(before, TINTER | TOP) || before == TLEAD && kind!(z, z.p - 1) == Amp
    };
    if wrong {
        bad!(z, z.p)
    }
    role!(z, z.p) = TLEAD;
    same_type!(z)
});
/// `T[]`, `T[K]`
step!(t_index, z => {
    if unlikely(!(*z.s()).goes_on(z.p)) {
        other_type!(z)
    }
    role!(z, z.p) = TINDEX;
    if likely(z.c == c::RB as usize | SELF as usize) {
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        behind_type!(z, z.q + 1)
    }
    open!(z, T_TINDEX, z.p);
    to_type!(z)
});
/// `<` behind a name.
step!(t_args, z => {
    let last = role!(z, z.p - 1);
    if unlikely(last == LIT || last == THIS && role!(z, z.p - 2) != TQUERY || last == TREF && WORD_TYPE[kind!(z, z.p - 1) as usize] || !(*z.s()).goes_on(z.p)) {
        other_type!(z)
    }
    role!(z, z.p) = TARGS;
    if likely(z.c == c::GT as usize) {
        // One simple type
        let first = z.role.add(z.p + 1);
        let r = if *first == REF { TREF } else { *first };
        *first = r;
        if unlikely(z.q > z.p + 2 && r != TREF) {
            bad!(z, z.p + 2)
        }
        no_private!(z);
        role!(z, z.q) = CLOSE;
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        behind_type!(z, z.q + 1)
    }
    open!(z, T_TARGS, z.p);
    to_type!(z)
});
step!(comma_type, z => {
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same_type!(z)
});
step!(close_angle, z => {
    role!(z, z.p) = CLOSE;
    go!(z, close)
});
/// `>` behind the last comma of type arguments.
step!(targs_end, z => {
    if role!(z, z.p - 1) != SEP {
        bad!(z, z.p)
    }
    go!(z, close_angle)
});
/// `keyof`, `readonly`, `unique` and `infer`.
step!(t_word, z => {
    if kind!(z, z.p) == KwInfer || kind!(z, z.p + 1) == KwIs {
        go!(z, t_primary)
    }
    role!(z, z.p) = TOP;
    wait!(z, LV_UNARY, z.p);
    same_type!(z)
});
/// `typeof a`, `void`
step!(t_unop, z => {
    let k = kind!(z, z.p);
    if likely(k == KwVoid) {
        if unlikely(matches!(z.c as u8, 0x94 | 0x97)) {
            // `void.a` and `void<A>`, which nobody writes
            go!(z, t_primary)
        }
        role!(z, z.p) = TREF;
        after!(z)
    }
    if k == KwTypeof && z.c as u8 & SELF == 0 && matches!(role!(z, z.p + 1), REF | THIS) {
        role!(z, z.p) = TQUERY;
        no_private!(z);
        same!(z)
    }
    go!(z, t_primary)
});
const _: () = assert!(c::DOT | SELF == 0x94 && c::LT | SELF == 0x97);
step!(t_object, z => {
    let next = kind!(z, z.p + 1);
    if unlikely(matches!(next, LBracket | Plus | Minus | KwReadonly) && (*z.s()).is_mapped(z.p)) {
        let ctx = ctx!(z);
        let i = call!(z, mapped(z.p, ctx));
        behind_type!(z, i)
    }
    role!(z, z.p) = TOBJECT;
    open!(z, T_TMEM, z.p);
    type_member!(z)
});
step!(t_paren, z => {
    if !inner_type!(role!(z, z.p - 1)) {
        let next = z.c as u8;
        let function = if next & SELF != 0 {
            matches!(next ^ SELF, c::RP | c::SPREAD) || {
                let ctx = ctx!(z);
                call!(z, is_fn_type(z.p, ctx))
            }
        } else {
            z.q == z.p + 2
                && matches!(role!(z, z.p + 1), REF | THIS)
                && (matches!(next, c::COLON | c::COMMA | c::QUES | c::EQ) || next == c::RP && kind!(z, z.p + 3) == Arrow)
        };
        if function {
            role!(z, z.p) = TFNPARAMS;
            let e = (*z.s()).plain_params(z.p);
            if likely(e != 0) {
                if kind!(z, e + 1) != Arrow {
                    bad!(z, e + 1)
                }
                z.p = e + 1;
                from_token!(z, z.p + 1);
                go!(z, t_arrow_here)
            }
            z.top = z.top.add(1);
            *z.top = z.tab as u64;
            z.tab = T_FTAIL.as_ptr();
            open!(z, T_PARAMS, z.p);
            param!(z)
        }
    }
    role!(z, z.p) = TGROUP;
    open!(z, T_TGROUP, z.p);
    to_type!(z)
});
/// `=>` behind the parameters of a function type.
step!(t_arrow, z => {
    z.tab = *z.top as *const F;
    z.top = z.top.sub(1);
    go!(z, t_arrow_here)
});
step!(t_arrow_here, z => {
    role!(z, z.p) = TARROW;
    wait!(z, LOW, z.p);
    to_type!(z)
});
/// `<` where a type is due: the type parameters of a function type.
step!(t_generic, z => {
    if inner_type!(role!(z, z.p - 1)) {
        bad!(z, z.p)
    }
    z.top = z.top.add(1);
    *z.top = z.tab as u64;
    z.tab = T_FHEAD.as_ptr();
    tparams!(z)
});
/// `(` behind them.
step!(fn_params, z => {
    role!(z, z.p) = TFNPARAMS;
    z.tab = T_FTAIL.as_ptr();
    let e = (*z.s()).plain_params(z.p);
    if likely(e != 0) {
        from_token!(z, e + 1);
        after!(z)
    }
    open!(z, T_PARAMS, z.p);
    param!(z)
});
/// `new (a) => T`
step!(t_new, z => {
    let i = z.p + 1;
    let k = kind!(z, i);
    if inner_type!(role!(z, z.p - 1)) || k != LParen && k != Lt {
        bad!(z, i)
    }
    role!(z, z.p) = TNEW;
    z.top = z.top.add(1);
    *z.top = z.tab as u64;
    z.p = i;
    from_token!(z, i + 1);
    z.tab = T_FHEAD.as_ptr();
    if k == Lt {
        tparams!(z)
    }
    go!(z, fn_params)
});
/// `import("a").b<C>`
step!(t_import, z => {
    let i = z.p;
    if unlikely(kind!(z, i + 1) != LParen || !matches!(kind!(z, i + 2), String | StringCooked) || kind!(z, i + 3) != RParen) {
        go!(z, t_primary)
    }
    role_pair!(z, i, TIMPORT, CALL);
    role_pair!(z, i + 2, LIT, CLOSE);
    put!(z, i + 1, i + 3);
    put!(z, i + 3, i + 1);
    let mut e = i + 4;
    while kind!(z, e) == Dot {
        if role!(z, e + 1) != NAME || is_private(kind!(z, e + 1)) {
            bad!(z, e + 1)
        }
        e += 2;
    }
    if kind!(z, e) == Lt {
        z.p = e;
        from_token!(z, e + 1);
        z.h = *z.tab.add(z.c);
        go!(z, t_args)
    }
    behind_type!(z, e)
});
/// `[a, b: c]`
step!(t_tuple, z => {
    role!(z, z.p) = TTUPLE;
    open!(z, T_TUPLE, z.p);
    element!(z)
});
step!(tuple_comma, z => {
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    element!(z)
});
/// `a?` in a tuple, without a name in front.
step!(tuple_optional, z => {
    if !matches!(kind!(z, z.p + 1), Comma | RBracket) || !(*z.s()).goes_on(z.p) || role!(z, z.p - 2) == TINFER {
        bad!(z, z.p + 1)
    }
    role!(z, z.p) = OPT;
    let first = z.fp.add(2);
    if z.top >= first && role!(z, pos!(first)) == ANNOT {
        bad!(z, z.p)
    }
    while z.top >= first {
        put!(z, pos!(z.top), z.p);
        z.top = z.top.sub(1);
    }
    behind_type!(z, z.p + 1)
});
/// Any other element, which starts behind `p`.
step!(tuple_rare, z => {
    let ctx = ctx!(z);
    let i = call!(z, tuple_element(z.p + 1, ctx));
    if !matches!(kind!(z, i), Comma | RBracket) {
        bad!(z, i)
    }
    behind_type!(z, i)
});
/// Everything else that a type can start with.
step!(t_primary, z => {
    let ctx = ctx!(z);
    let i = if inner_type!(role!(z, z.p - 1)) || kind!(z, z.p) == KwInfer && !(kind!(z, z.p + 1) == KwIs && (*z.s()).returns_at(z.p)) {
        let cond = conditional!(z);
        call!(z, type_operator(z.p, ctx, cond))
    } else if (*z.s()).returns_at(z.p) {
        call!(z, return_type(z.p, ctx))
    } else {
        let cond = conditional!(z);
        call!(z, ty_full(z.p, ctx, cond))
    };
    if kind!(z, i) == LBracket && !(*z.s()).nl(i) {
        // `infer A[]`
        bad!(z, i)
    }
    behind_type!(z, i)
});
/// Behind a simple type something that does not continue it, unless the two make a predicate or `abstract new`.
step!(t_other, z => {
    let s = z.s();
    let i = z.p - 1;
    if kind!(z, z.p) == KwIs {
        if matches!(role!(z, i), TREF | THIS) && (*s).returns_at(i) && (*s).goes_on(z.p) {
            role!(z, i) = if role!(z, i) == THIS { THIS } else { REF };
            role!(z, z.p) = TIS;
            wait!(z, LOW, z.p);
            same_type!(z)
        }
    } else if matches!(kind!(z, i), KwAsserts | KwAbstract) && role!(z, i) == TREF {
        let ctx = ctx!(z);
        if kind!(z, i) == KwAsserts && (*s).returns_at(i) {
            let e = call!(z, return_type(i, ctx));
            if e != z.p {
                // `asserts a` is no part of a larger type.
                tail!(z, e)
            }
            role!(z, i) = TREF;
        } else if kind!(z, i) == KwAsserts {
            // `a as asserts as`: a predicate, which is no type but where a function returns.
            if (IDENTISH[kind!(z, z.p) as usize] || kind!(z, z.p) == KwThis) && (*s).goes_on(z.p) {
                bad!(z, z.p)
            }
        } else if kind!(z, z.p) == KwNew && !inner_type!(role!(z, i - 1)) && role!(z, i - 1) != DOT {
            let e = call!(z, ty_full(i, ctx, true));
            if kind!(z, e) == LBracket && !(*s).nl(e) {
                // `abstract new () => infer A[]`
                bad!(z, e)
            }
            behind_type!(z, e)
        }
    }
    other_type!(z)
});
/// `extends` behind a type: a conditional one.
step!(t_extends, z => {
    if kind!(z, z.p) != KwExtends || !(*z.s()).goes_on(z.p) {
        other_type!(z)
    }
    if !conditional!(z) {
        bad!(z, z.p)
    }
    pop!(z, LV_BOR);
    role!(z, z.p) = TEXTENDS;
    open!(z, T_EXTENDS, z.p);
    to_type!(z)
});
/// `?` behind that
step!(cond_then, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    role!(z, z.p) = TCOND_Q;
    *z.fp = z.p as u64;
    z.top = z.fp.add(1);
    *z.top = z.p as u64;
    z.tab = T_THEN.as_ptr();
    to_type!(z)
});
/// and `:`
step!(cond_else, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    role!(z, z.p) = TCOND_C;
    shut!(z);
    wait!(z, LOW, z.p);
    to_type!(z)
});

// ------------------------------------------------------------------------------------------ parameters

step!(p_rare, z => {
    let s = z.s();
    let i = (*s).before(z.p);
    let ctx = ctx!(z);
    let i = call!(z, param_name(i, ctx));
    behind_param!(z, i)
});
/// `...a: T`
step!(p_rest, z => {
    let i = z.p + 1;
    if unlikely(*z.info.add(i) != COLON_BEHIND || role!(z, i) != REF || !(*z.s()).ts) {
        go!(z, p_rare)
    }
    role_pair!(z, z.p, REST, BIND);
    put!(z, z.p, i + 1);
    annotation!(z, T_PREST, i + 1)
});
step!(p_name_comma, z => {
    if unlikely(role!(z, z.p - 1) != REF) {
        go!(z, p_rare)
    }
    role!(z, z.p - 1) = BIND;
    put!(z, pos!(z.fp.add(1)), z.p);
    at!(z.fp.add(1), LOW, z.p);
    param!(z)
});
step!(p_name_close, z => {
    if unlikely(role!(z, z.p - 1) != REF) {
        go!(z, p_rare)
    }
    role!(z, z.p - 1) = BIND;
    go!(z, close)
});
step!(p_name_mark, z => {
    if unlikely(role!(z, z.p - 1) != REF) {
        if role!(z, z.p - 1) == THIS && kind!(z, z.p) == Colon && (*z.s()).ts {
            role!(z, z.p - 1) = TTHIS;
            annotation!(z, T_PTYPE, z.p)
        }
        go!(z, p_rare)
    }
    role!(z, z.p - 1) = BIND;
    behind_param!(z, z.p)
});
/// `()`, or `)` behind a comma.
step!(p_empty, z => { go!(z, close) });
/// Behind the type or the default value of a parameter.
step!(p_comma, z => {
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    param!(z)
});
step!(p_default, z => {
    while z.top > z.fp.add(1) {
        put!(z, pos!(z.top), z.p);
        z.top = z.top.sub(1);
    }
    role!(z, z.p) = DEFAULT;
    wait!(z, LOW, z.p);
    z.tab = T_PDEFAULT.as_ptr();
    operand!(z)
});

// ------------------------------------------------------------------------------------------ functions

step!(function<const DECL: bool>, z => {
    let s = z.s();
    let i = z.p + 1;
    let level = if DECL { L_DECL } else { L_EXPR };
    role!(z, z.p) = if DECL { FN_DECL } else { FN_EXPR };
    if likely(*z.info.add(i) == c::LP as u16 | 2 << 8 && role!(z, i) == REF) {
        role!(z, i) = BIND;
        frame!(z, level, 0, z.p, z.p);
        params!(z, i + 1)
    }
    if *z.info.add(i) == c::LT as u16 | 2 << 8 && role!(z, i) == REF {
        role!(z, i) = BIND;
        frame!(z, level, 0, z.p, z.p);
        z.p = i + 1;
        from_token!(z, i + 2);
        function_tparams!(z)
    }
    if !DECL && z.c as u8 == c::LP | SELF {
        frame!(z, level, 0, z.p, z.p);
        params!(z, i)
    }
    let star = kind!(z, i) == Star;
    let ctx = (*s).ctx | IN;
    let i = call!(z, function_name(z.p, DECL, ctx, 0));
    if kind!(z, i) != LParen {
        bad!(z, i)
    }
    frame!(z, level, if star { YIELD_CTX } else { 0 }, z.p, z.p);
    params!(z, i)
});
step!(f_body, z => { function_body!(z) });
step!(f_none, z => { no_body!(z, z.p) });
step!(f_none_behind, z => {
    let i = (*z.s()).before(z.p);
    no_body!(z, i)
});
/// `:` behind the parameters. Types belong to the code around the function.
step!(f_returns, z => {
    let s = z.s();
    if !(*s).ts {
        bad!(z, z.p)
    }
    (*s).ctx = lv!(z.top.sub(1));
    role!(z, z.p) = ANNOT;
    open!(z, T_RET, z.p);
    to_type!(z)
});
step!(r_body, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    shut!(z);
    function_body!(z)
});
step!(r_none, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    shut!(z);
    no_body!(z, z.p)
});
step!(r_semicolon, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    shut!(z);
    let t = z.top;
    let level = lv!(t) & 0xFF;
    if unlikely(!matches!(level, L_DECL | L_METHOD)) {
        bad!(z, z.p)
    }
    role!(z, z.p) = SEMI;
    bodyless!(z, level, z.p + 1)
});
step!(r_none_behind, z => {
    z.p = (*z.s()).before(z.p);
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    shut!(z);
    no_body!(z, z.p)
});
/// `=>` behind them.
step!(a_arrow, z => {
    z.tab = *z.top as *const F;
    z.top = z.top.sub(1);
    z.h = *z.tab.add(z.c);
    go!(z, arrow)
});
step!(a_returns, z => {
    if !(*z.s()).ts {
        bad!(z, z.p)
    }
    role!(z, z.p) = ANNOT;
    open!(z, T_ARET, z.p);
    to_type!(z)
});
/// `=>` behind a return type.
step!(a_returned, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    shut!(z);
    go!(z, a_arrow)
});

// ------------------------------------------------------------------------------------------ members of interfaces and object types

step!(m_semicolon, z => {
    settle!(z);
    role!(z, z.p) = SEMI;
    type_member!(z)
});
step!(m_line, z => { member_line!(z, z.p) });
step!(m_line_behind, z => {
    let i = (*z.s()).before(z.p);
    member_line!(z, i)
});
step!(m_close, z => {
    settle!(z);
    let open = pos!(z.fp);
    let level = lv!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    if level == OPEN {
        after!(z)
    }
    let i = z.p + 1;
    put!(z, pos!(z.top), i);
    z.top = z.top.sub(1);
    next_statement!(z, i)
});
/// `a?`
step!(m_optional, z => {
    let i = z.p - 1;
    if kind!(z, z.p + 1) != Colon || !is!(kind!(z, i), KEYED) || role!(z, i) == NAME {
        go!(z, m_rare::<true>)
    }
    role!(z, i) = KEY;
    role!(z, z.p) = OPT;
    let i = z.p + 1;
    role!(z, i) = ANNOT;
    at!(z.top, LOW, i);
    z.p = i;
    from_token!(z, i + 1);
    to_type!(z)
});
/// `a(`
step!(m_method, z => {
    let i = z.p - 1;
    if !is!(kind!(z, i), KEYED) || role!(z, i) == NAME {
        go!(z, m_rare::<true>)
    }
    role!(z, i) = KEY;
    role!(z, z.p) = PARAMS;
    signature_params!(z)
});
/// `a<T>(`
step!(m_generic, z => {
    let i = z.p - 1;
    if !is!(kind!(z, i), KEYED) || role!(z, i) == NAME {
        go!(z, m_rare::<true>)
    }
    role!(z, i) = KEY;
    z.tab = T_SIG_HEAD.as_ptr();
    tparams!(z)
});
step!(m_returns, z => {
    role!(z, z.p) = ANNOT;
    wait!(z, LOW, z.p);
    z.tab = T_TMEM.as_ptr();
    to_type!(z)
});
step!(m_word, z => {
    let i = z.p + 1;
    if kind!(z, z.p) == KwReadonly
        && matches!(*z.info.add(i), COLON_BEHIND | QUES_BEHIND)
        && is!(kind!(z, i), KEYED)
        && (*z.s()).goes_on(z.p + 1)
    {
        role!(z, z.p) = MOD;
        type_member!(z)
    }
    go!(z, m_rare::<false>)
});
const COLON_BEHIND: u16 = c::COLON as u16 | 2 << 8;
const QUES_BEHIND: u16 = c::QUES as u16 | 2 << 8;
/// `[a: b]: T`
step!(m_index, z => {
    let i = z.p;
    if unlikely(*z.info.add(i + 1) != COLON_BEHIND || role!(z, i + 1) != REF || *z.info.add(i + 3) != c::RB as u16 | 2 << 8
        || role!(z, i + 3) != REF || kind!(z, i + 5) != Colon)
    {
        go!(z, m_rare::<false>)
    }
    role_pair!(z, i, INDEXSIG, BIND);
    role_pair!(z, i + 2, ANNOT, TREF);
    role_pair!(z, i + 4, CLOSE, ANNOT);
    put!(z, i, i + 4);
    put!(z, i + 2, i + 4);
    put!(z, i + 4, i);
    z.p = i + 5;
    at!(z.top, LOW, z.p);
    from_token!(z, i + 6);
    to_type!(z)
});
/// `(` or `<` at the start of a member, or `new` in front of them
step!(m_call, z => {
    role!(z, z.p) = PARAMS;
    signature_params!(z)
});
step!(m_call_generic, z => {
    z.tab = T_SIG_HEAD.as_ptr();
    tparams!(z)
});
step!(m_new, z => {
    let i = z.p + 1;
    let k = kind!(z, i);
    if k != LParen && k != Lt {
        go!(z, m_rare::<false>)
    }
    role!(z, z.p) = TNEW;
    z.p = i;
    from_token!(z, i + 1);
    if k == Lt {
        go!(z, m_call_generic)
    }
    go!(z, m_call)
});
/// Any other member. It starts at `p`, or with the simple operand in front.
step!(m_rare<const LEAF: bool>, z => {
    let s = z.s();
    let i = if LEAF { (*s).before(z.p) } else { z.p };
    let ctx = ctx!(z);
    let i = call!(z, type_member(i, ctx));
    match kind!(z, i) {
        Semi | Comma => {
            role!(z, i) = SEMI;
            z.p = i;
        }
        RBrace => z.p = i - 1,
        _ => {
            if (*s).err != NO || !(*s).last_in_line(i) {
                bad!(z, i)
            }
            z.p = i - 1;
        }
    }
    from_token!(z, z.p + 1);
    type_member!(z)
});

// ------------------------------------------------------------------------------------------ declarations

/// `=` behind the type of a variable.
step!(d_init, z => {
    // A comma in front waits until the value ends.
    loop {
        let i = pos!(z.top);
        put!(z, i, z.p);
        z.top = z.top.sub(1);
        if likely(role!(z, i) == ANNOT) {
            break;
        }
    }
    role!(z, z.p) = INIT;
    wait!(z, LOW, z.p);
    z.tab = T_DECL.as_ptr();
    operand!(z)
});
step!(d_comma, z => {
    z.tab = T_DECL.as_ptr();
    go!(z, comma_declaration)
});
step!(line_behind<const OWN: bool>, z => {
    let i = (*z.s()).before(z.p);
    if !(*z.s()).last_in_line(i) {
        bad!(z, i)
    }
    end!(z, i)
});
// ------------------------------------------------------------------------------------------ tables

/// What all places of types have in common; `other` and `other_behind` as for `expression`.
const fn types(other: F, other_behind: F) -> T {
    let mut t = [other; SIZE];
    let mut i = 0;
    while i < 128 {
        t[A + i] = F(t_other);
        t[B + i] = F(t_primary);
        t[C + i] = other_behind;
        i += 1;
    }
    t[OTHER] = other;
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = F($f);)+ } }
    m! { A; BOR => t_union, BAND => t_inter, LB => t_index, ERR => t_extends, LT => t_args, DOT => t_dot }
    m! { D; BOR => t_union, BAND => t_inter, LB => t_index, ERR => t_extends }
    m! { B; BOR => t_lead, BAND => t_lead, LC => t_object, LP => t_paren, UNOP => t_unop, LT => t_generic,
        NEW => t_new, IMPORT => t_import, LB => t_tuple }
    t[B + c::TW as usize] = F(t_word);
    t
}
const TYPES: T = types(F(wrong), F(wrong));
static T_TARGS: T = starting(with(with(TYPES, c::COMMA, F(comma_type)), c::GT, F(close_angle)), c::GT, F(targs_end));
static T_TINDEX: T = with(TYPES, c::RB, F(close));
static T_TGROUP: T = with(TYPES, c::RP, F(close));
static T_TUPLE: T = starting(with(with(with(TYPES, c::COMMA, F(tuple_comma)), c::RB, F(close)), c::QUES, F(tuple_optional)), c::RB, F(close_empty));
/// Behind `extends`, and between `?` and `:`.
static T_EXTENDS: T = with(TYPES, c::QUES, F(cond_then));
static T_THEN: T = with(TYPES, c::COLON, F(cond_else));
static T_FHEAD: T = only_params(F(fn_params));
/// Behind the parameters of a function type.
static T_FTAIL: T = {
    let mut t = [F(wrong); SIZE];
    t[D + c::ARROW as usize] = F(t_arrow);
    t
};
/// The name of a parameter.
static T_PARAMS: T = {
    let mut t = [F(p_rare); SIZE];
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = F($f);)+ } }
    m! { A; COMMA => p_name_comma, RP => p_name_close, EQ => p_name_mark, QUES => p_name_mark, COLON => p_name_mark }
    m! { B; RP => p_empty, SPREAD => p_rest }
    t
};
/// The type of a parameter, or the end of its name.
static T_PTYPE: T = with(with(with(TYPES, c::COMMA, F(p_comma)), c::RP, F(close)), c::EQ, F(p_default));
/// The type of the last one behind `...`, which has no default value, and no comma behind it.
static T_PREST: T = with(TYPES, c::RP, F(close));
static T_PDEFAULT: T = with(with(WRONG, c::COMMA, F(p_comma)), c::RP, F(close));
/// Behind the parameters of a function or method.
static T_TAIL: T = {
    let mut t = [F(f_none); SIZE];
    let mut i = 0;
    while i < 128 {
        t[C + i] = F(f_none_behind);
        i += 1;
    }
    t[D + c::LC as usize] = F(f_body);
    t[D + c::COLON as usize] = F(f_returns);
    t
};
static T_RET: T = with(with(types(F(r_none), F(r_none_behind)), c::LC, F(r_body)), c::SEMI, F(r_semicolon));
/// Behind the parameters of an arrow function.
static T_ATAIL: T = {
    let mut t = [F(wrong); SIZE];
    t[D + c::ARROW as usize] = F(a_arrow);
    t[D + c::COLON as usize] = F(a_returns);
    t
};
static T_ARET: T = with(TYPES, c::ARROW, F(a_returned));
/// The type of a member. The parts `S` and `R` are for its start.
static T_TMEM: T = {
    let t = types(F(m_line), F(m_line_behind));
    let t = with(with(with(t, c::SEMI, F(m_semicolon)), c::COMMA, F(m_semicolon)), c::RC, F(m_close));
    let mut t = t;
    let mut i = 0;
    while i < 128 {
        t[S + i] = F(m_rare::<true>);
        t[R + i] = F(m_rare::<false>);
        i += 1;
    }
    t[S + c::QUES as usize] = F(m_optional);
    t[S + c::LP as usize] = F(m_method);
    t[S + c::LT as usize] = F(m_generic);
    t[R + c::TW as usize] = F(m_word);
    t[R + c::RC as usize] = F(m_close);
    t[R + c::LB as usize] = F(m_index);
    t[R + c::LP as usize] = F(m_call);
    t[R + c::LT as usize] = F(m_call_generic);
    t[R + c::NEW as usize] = F(m_new);
    t[R + c::EOF as usize] = F(wrong);
    t
};
/// Behind the parameters of a member.
static T_MTAIL: T = {
    let mut t = [F(m_line); SIZE];
    let mut i = 0;
    while i < 128 {
        t[C + i] = F(m_line_behind);
        i += 1;
    }
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = F($f);)+ } }
    m! { D; SEMI => m_semicolon, COMMA => m_semicolon, RC => m_close, COLON => m_returns }
    t
};
const fn type_statement(equals: F, comma: F) -> T {
    let t = types(F(new_line::<true>), F(line_behind::<true>));
    let t = with(with(with(t, c::SEMI, F(semicolon::<true>)), c::RC, F(end_here::<true>)), c::EOF, F(end_here::<true>));
    with(with(t, c::EQ, equals), c::COMMA, comma)
}
/// The type of a variable.
static T_TDECL: T = type_statement(F(d_init), F(d_comma));
/// `type A =`
static T_ALIAS: T = type_statement(F(new_line::<true>), F(new_line::<true>));
