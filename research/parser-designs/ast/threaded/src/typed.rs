// What only TypeScript and JSX have: steps of engine.rs. Types themselves are functions, see types.rs.

/// Set in the position that a function gives for a statement: it has read the head of a namespace, and the brace is there. `Core::slot` is the node of the body.
pub(crate) const NAMESPACE: usize = 1 << 61;

// ------------------------------------------------------------------------------------------ operands

/// `<` behind an operand: type arguments, or an operator.
step!(less, z => {
    let ctx = ctx!(z);
    let mut v = *val!(z, z.p - 1);
    let i = call!(z, try_type_arguments(z.p, ctx));
    let s = z.s();
    let behind_optional = kind!(z, z.p - 1) == OptionalChain;
    if i == 0 {
        if behind_optional {
            bad!(z, z.p)
        }
        go!(z, (*z.tab.add(E + c::LT as usize)).0)
    }
    let types = (*s).slot;
    let k = kind!(z, i);
    if k == LParen {
        if z.tab == T_NEW.as_ptr() {
            // They belong to the `new`, which finds its operand in front of the parenthesis.
            w64(node(*z.fp), 32, types);
            *val!(z, i - 1) = v;
            event_at!(z, i);
            go!(z, new_arguments)
        }
        let e = new!(z, 64);
        w64(e, 0, start(v) as u64);
        w64(e, 8, id(i, 2) as u64 | (behind_optional as u64) << 32);
        put(&raw const v, e.add(16));
        w64(e, 32, types);
        open!(z, T_ARGS, entry(e, 0, t::CALL));
        from_token!(z, i + 1);
        operand!(z)
    }
    if behind_optional {
        bad!(z, i)
    }
    if matches!(k, TemplateNoSub | TemplateHead) {
        *val!(z, i - 1) = v;
        event_at!(z, i);
        if k == TemplateHead {
            go!(z, tagged_long::<true>)
        }
        go!(z, tagged::<true>)
    }
    // `a<b>` on its own
    if z.tab == T_CHAIN.as_ptr() {
        let tag = chain_tag!(v, bad!(z, i));
        let e = *z.fp;
        put_as(v, node(e).add(16), tag);
        w32(node(e), 4, end!(z, z.p - 1));
        v = e;
        shut!(z);
    }
    let e = new!(z, 40);
    w64(e, 0, start(v) as u64 | (end!(z, i - 1) as u64) << 32);
    w64(e, 8, id(z.p, 3) as u64);
    put(&raw const v, e.add(16));
    w64(e, 32, types);
    *val!(z, i - 1) = entry(e, 0, TS_INSTANTIATION);
    from_token!(z, i);
    after!(z)
});
/// `<` where an operand is due: `<T>(a) => b` or `<T>a`.
step!(generic, z => {
    let ctx = ctx!(z);
    if lv!(z.top) < INFIX {
        let i = call!(z, generic_arrow(z.p, z.p, ctx));
        if i != 0 {
            unmark!(z);
            if lv!(z.top) >= INFIX {
                bad!(z, z.p)
            }
            if i & WHOLE != 0 {
                // Also its body has been read.
                whole!(z, i & !WHOLE)
            }
            event_at!(z, i);
            go!(z, arrow_typed)
        }
    }
    let e = new!(z, 48);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    let i = call!(z, assertion(e, z.p, ctx));
    let s = z.s();
    push!(z, entry(e, UNARY, TS_ASSERTION));
    if unlikely((*s).marked) && (*s).has_pure_assertion(z.top, i) {
        open!(z, T_PURE, entry(i as *const u8, 0, t::PAREN));
    }
    from_token!(z, i);
    operand!(z)
});
/// `as T`, `satisfies T`
step!(as_type, z => {
    let s = z.s();
    if !(*s).goes_on(z.p) {
        other!(z)
    }
    let ctx = ctx!(z);
    let mut v: *const u64 = val!(z, z.p - 1);
    let mut last = 0;
    if lv!(z.top) >= REL {
        let end = end!(z, z.p - 1);
        while lv!(z.top) >= REL {
            // `#a in b` counts as an operand.
            last = if *z.top as u8 == t::PRIVATE_IN { 0 } else { lv!(z.top) };
            give!(z, v, end);
        }
    }
    let v = *v & !LEVEL;
    let i = call!(z, casts(z.p, v, last, ctx));
    if unlikely(i & WHOLE != 0) {
        // In `a || b + c as d * e` all that binds as tightly as `b + c` ends with the type, and the operator behind it takes `a || b + c as d`. `a + b as c * d` is
        // an error.
        let i = i & !WHOLE;
        if lv!(z.top) < INFIX {
            bad!(z, i)
        }
        let mut v: *const u64 = val!(z, i - 1);
        give!(z, v, end!(z, i - 1));
        replace!(z, i - 1, *v & !LEVEL);
        tail!(z, i)
    }
    tail!(z, i)
});
/// `a!`
step!(non_null, z => {
    if !(*z.s()).goes_on(z.p) {
        other!(z)
    }
    let v = val!(z, z.p - 1);
    let e = new!(z, 32);
    w64(e, 0, start(*v) as u64 | (end!(z, z.p) as u64) << 32);
    w64(e, 8, id(z.p, 2) as u64);
    put(v, e.add(16));
    *val!(z, z.p) = entry(e, 0, t::NONNULL);
    after!(z)
});
step!(jsx, z => {
    let ctx = ctx!(z);
    let i = call!(z, jsx_operand(z.p, ctx));
    if (*z.s()).ts {
        tail!(z, i)
    }
    from_token!(z, i);
    after!(z)
});

// ------------------------------------------------------------------------------------------ functions without a body

/// An overload, or a function that is only declared. Its parameters or its return type end with `p`.
step!(no_body, z => {
    let s = z.s();
    let t = z.fp;
    let what = *t as u8;
    let i = (*s).semicolon(z.p + 1);
    if !matches!(what, t::B_DECL | t::B_MEMBER) || i == NO {
        bad!(z, z.p + 1)
    }
    let (v, f) = (*t.sub(2), *t.sub(1) as *mut u8);
    let end = end!(z, i - 1);
    w32(f, 4, end);
    w32(node(v), 4, end);
    w64(f, 80, 0);
    w8(f, 88, if what == t::B_DECL { FunctionType::TSDeclareFunction } else { FunctionType::TSEmptyBodyFunctionExpression } as u8);
    (*s).ctx = *t.sub(3) as u32;
    z.tab = *t.sub(4) as *const F;
    z.fp = *t.sub(5) as *mut u64;
    z.top = t.sub(6);
    from_token!(z, i);
    if what == t::B_DECL {
        deliver!(z, v, i)
    }
    fits!(z, f, *node(v).add(13), MethodDefinitionKind);
    push!(z, v);
    z.p = i - 1;
    class_member!(z)
});

// ------------------------------------------------------------------------------------------ namespaces

/// The brace of a namespace or module is `p`, where its declaration is the value; `Core::slot` is the node of its body.
step!(namespace_open, z => {
    let s = z.s();
    let b = (*s).slot as *mut u8;
    w64(b, 0, from!(z, z.p) as u64);
    w64(b, 8, id(z.p, 2) as u64);
    let t = z.top;
    *t.add(1) = z.fp as u64;
    *t.add(2) = (*s).ctx as u64;
    *t.add(3) = *val!(z, z.p);
    *t.add(4) = entry(b, 0, t::B_NAMESPACE);
    z.fp = t.add(4);
    z.top = z.fp;
    // Behind `export`, `await` keeps its meaning; `declare` has seen to that already.
    let kept = *t as u16 == W_DECLARE as u16 | (PART as u16) << 8 || behind_export(t);
    (*s).ctx &= !(UNDECIDED | if kept { 0 } else { AWAIT_CTX });
    from_token!(z, z.p + 1);
    statement!(z)
});
step!(namespace_end, z => {
    let s = z.s();
    let t = z.fp;
    let (b, v) = (node(*t), *t.sub(1));
    let mut first = t;
    if kind!(z, (*s).token(b) + 1) == String {
        (*s).bump = z.bump;
        first = (*s).directives(t, z.top, b.add(16));
        z.bump = (*s).bump;
    } else {
        nothing!(z, b.add(16));
    }
    list!(z, first, b.add(40));
    let end = end!(z, z.p);
    w32(b, 4, end);
    (*s).ended(v, end);
    (*s).ctx = *t.sub(2) as u32;
    z.fp = *t.sub(3) as *mut u64;
    z.top = t.sub(4);
    deliver!(z, v, z.p + 1)
});

// ------------------------------------------------------------------------------------------ `declare`, `export`

/// Whether a statement on top of the entry `t` stands behind `export`. A comment that says something may be between them.
pub(crate) unsafe fn behind_export(t: *const u64) -> bool {
    let t = t.sub((*t as u16 == W_HINT as u16 | (PART as u16) << 8) as usize);
    lv!(t) == PLAIN && *t as u8 == tag!(Statement::ExportDeclaration)
}
/// The `declare` at token `p` says something about the statement behind it.
step!(declare, z => {
    let s = z.s();
    if z.tab != T_STMT.as_ptr() {
        bad!(z, z.p)
    }
    // Not a node but a token, and what this changes. Behind `export`, `await` keeps its meaning.
    let ctx = if behind_export(z.top) { (*s).ctx } else { (*s).ctx & !AWAIT_CTX } | AMBIENT;
    push!(z, entry((z.p << 17 | ((*s).ctx ^ ctx) as usize) as *const u8, PART, W_DECLARE));
    (*s).ctx = ctx;
    from_token!(z, z.p + 1);
    if unlikely(z.c as u8 == c::MARK | SELF) {
        // Comments here say nothing.
        event_at!(z, z.q);
        z.tab = T_STMT.as_ptr();
        go!(z, marked_start)
    }
    statement!(z)
});
/// `export` at `p` in front of a declaration that only TypeScript has.
step!(export_typed, z => {
    let ctx = statement_ctx!(z) & !OUTER;
    let e = new!(z, 32);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    push!(z, entry(e, PLAIN, tag!(Statement::ExportDeclaration)));
    z.p += 1;
    hint!(z, z.p);
    if (*z.s()).is_declare(z.p) {
        go!(z, declare)
    }
    let i = call!(z, ts_statement(z.p, ctx));
    if i == NO {
        bad!(z, z.p)
    }
    ts_delivered!(z, i)
});
