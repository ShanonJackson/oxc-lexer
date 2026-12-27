// Statements: steps of engine.rs.

// ------------------------------------------------------------------------------------------ how statements end

/// What a statement that ends behind an expression makes of it: `a;`, `return a;` or `var b = a;`.
const PLAINLY: u8 = 0;
const GIVEN: u8 = 1;
const DECLARED_: u8 = 2;

#[inline(always)]
unsafe fn gather<const SIZE: usize>(mut from: *const u64, n: usize, mut to: *mut u8) {
    for _ in 0..n {
        let x = node(*from);
        copy32(x, to);
        if SIZE > 64 {
            copy32(x.add(32), to.add(32));
        }
        copy32(x.add(SIZE - 32), to.add(SIZE - 32));
        from = from.add(1);
        to = to.add(SIZE);
    }
}
const _: () = assert!(TemplateNoSub == 7 && TemplateHead == 8 && TemplateMiddle == 9 && TemplateTail == 10);

step!(semicolon<const KIND: u8>, z => { finish!(z, z.p, end!(z, z.p), id(z.p, 3), z.p + 1) });
/// The statement ends in front of `p` without a semicolon.
step!(end_here<const KIND: u8>, z => {
    from_token!(z, z.p);
    finish!(z, z.p, end!(z, z.p - 1), id_at_last!(z, z.p - 1), z.p)
});
step!(new_line<const KIND: u8>, z => {
    if !(*z.s()).last_in_line(z.p) {
        bad!(z, z.p)
    }
    go!(z, end_here::<KIND>)
});
step!(new_line_or_tagged<const KIND: u8>, z => {
    let i = behind!(z);
    if !(*z.s()).last_in_line(i) {
        bad!(z, i)
    }
    z.p = i;
    go!(z, end_here::<KIND>)
});
/// What waits for the end of a statement in front of token `p`: `if`, `else`, loops, labels. Its value lies in front of `p`.
step!(unwind, z => {
    let f = ahead!(z, S, T_STMT.as_ptr());
    let mut v = val!(z, z.p - 1);
    let end = end!(z, z.p - 1);
    loop {
        let e = *z.top;
        let level = (e >> 8) as u8;
        if level != PLAIN {
            if level < PLAIN {
                break;
            }
            if level == PART {
                replace!(z, z.p - 1, *v);
                go!(z, part_end)
            }
            // `if`
            put(v, node(e).add(32));
            if class!(z) == c::ELSE | SELF {
                *z.top = entry(node(e), PLAIN, t::S_IF);
                from_token!(z, z.p + 1);
                statement!(z, T_ALONE_FN)
            }
        } else {
            put(v, node(e).add(*BODY.as_ptr().add(e as u8 as usize) as usize));
        }
        w32(node(e), 4, end);
        v = z.top;
        z.top = z.top.sub(1);
    }
    element!(z, v);
    z.tab = T_STMT.as_ptr();
    then!(z, f)
});
step!(empty, z => {
    if !(kind!(z, z.p) == Semi) {
        bad!(z, z.p)
    }
    let e = new!(z, 16);
    w64(e, 0, *z.spans.add(z.p));
    w64(e, 8, id(z.p, 2) as u64);
    deliver!(z, entry(e, 0, t::S_EMPTY), z.p + 1)
});
step!(end_of_file, z => {
    if lv!(z.top) != 0 || *z.fp as u8 != t::B_PROGRAM {
        bad!(z, z.p)
    }
    let s = z.s();
    (*s).bump = z.bump;
    (*s).end = z.top;
    return z.p
});

// ------------------------------------------------------------------------------------------ blocks and heads

step!(block_open, z => {
    let f = ahead!(z, S, T_STMT.as_ptr());
    let e = new!(z, 40);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    let t = z.top;
    *t.add(1) = z.fp as u64;
    *t.add(2) = entry(e, 0, t::B_BLOCK);
    z.fp = t.add(2);
    z.top = z.fp;
    z.tab = T_STMT.as_ptr();
    then!(z, f)
});
/// `}` where a statement could start. The tag of what it closes says how to go on.
step!(block_end, z => {
    let e = *z.fp;
    if unlikely(lv!(z.top) != 0) {
        bad!(z, z.p)
    }
    if e as u8 != t::B_BLOCK {
        go!(z, (*ENDS.as_ptr().add(e as u8 as usize)).0)
    }
    list!(z, z.fp, node(e).add(16));
    w32(node(e), 4, end!(z, z.p));
    z.top = z.fp.sub(2);
    z.fp = *z.fp.sub(1) as *mut u64;
    deliver!(z, entry(node(e), 0, t::S_BLOCK), z.p + 1)
});
static ENDS: [F; 256] = {
    let mut t = [F(wrong); 256];
    t[t::B_DECL as usize] = F(function_end::<{ t::B_DECL }>);
    t[t::B_EXPR as usize] = F(function_end::<{ t::B_EXPR }>);
    t[t::B_ARROW as usize] = F(function_end::<{ t::B_ARROW }>);
    t[t::B_METHOD as usize] = F(method_end);
    t[t::B_MEMBER as usize] = F(member_end);
    t[t::B_CLAUSE as usize] = F(switch_end);
    t[t::B_STATIC as usize] = F(static_end);
    t[t::B_NAMESPACE as usize] = F(namespace_end);
    t
};
step!(wrong, z => { bad!(z, z.p) });
step!(wrong_or_tagged, z => {
    let i = behind!(z);
    bad!(z, i)
});
step!(if_, z => { head!(z, 64, IF_THEN, t::S_IF, T_ALONE_FN, T_IF) });
step!(while_, z => {
    if unlikely(kind!(z, z.p) == KwWith) {
        head!(z, 48, PLAIN, t::S_WITH, T_ALONE, T_HEAD)
    }
    head!(z, 48, PLAIN, t::S_WHILE, T_ALONE, T_HEAD)
});
step!(head_end<const LEVEL_: u8>, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    let e = *z.fp;
    put(v, node(e).add(16));
    shut!(z);
    push!(z, e | (LEVEL_ as u64) << 8);
    if LEVEL_ == IF_THEN {
        statement!(z, T_ALONE_FN)
    }
    statement!(z, T_ALONE)
});

// ------------------------------------------------------------------------------------------ declarations

step!(var, z => {
    declaration!(z);
    z.tab = T_DECL.as_ptr();
    declarator!(z)
});
/// `var` in place of a declaration; the others cannot stand there.
step!(var_alone, z => {
    if kind!(z, z.p) == KwConst && !((*z.s()).ts && kind!(z, z.p + 1) == KwEnum) {
        bad!(z, z.p)
    }
    go!(z, var)
});
step!(let_, z => {
    let next = kind!(z, z.p + 1);
    if is!(next, IDENT) || next == LBrace || next == LBracket {
        go!(z, var)
    }
    go!(z, let_operand)
});
step!(let_alone, z => {
    if kind!(z, z.p + 1) == LBracket {
        bad!(z, z.p)
    }
    go!(z, let_operand)
});
/// `let` as a name at the start of a statement.
step!(let_operand, z => {
    if kind!(z, z.p + 1) == Colon {
        go!(z, label_word)
    }
    after!(z)
});
step!(comma_declaration, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    element!(z, v);
    declarator!(z)
});
/// Anything but `a =`.
step!(declarator_rare, z => {
    let i = z.p + 1;
    let d = new!(z, 56);
    w64(d, 0, from!(z, i) as u64);
    w64(d, 8, id(i, 3) as u64);
    w64(d, 32, 0);
    let mut i = i;
    if likely(*val!(z, i) as u8 == t::IDENT && is_name(kind!(z, i), (*z.s()).ctx)) && matches!(kind!(z, i + 1), Comma | Semi | Eq | KwOf | KwIn) {
        put_as(*val!(z, i), d.add(16), t::BIND);
        i += 1;
    } else {
        if (*z.s()).ts && kind!(z, i) == KwEnum && kind!(z, z.p) == KwConst {
            // `const enum A`
            z.top = z.fp.sub(2);
            z.fp = *z.fp.sub(1) as *mut u64;
            go!(z, statement_rare)
        }
        let ctx = ctx!(z);
        i = call!(z, declarator_name(d, i, ctx));
    }
    if kind!(z, i) == Eq {
        push!(z, entry(d, LOW, t::DECLARATOR));
        from_token!(z, i + 1);
        operand!(z)
    }
    w64(d, 40, NONE_EXPRESSION as u64);
    w32(d, 4, end!(z, i - 1));
    replace!(z, i - 1, entry(d, 0, t::DECLARATOR));
    // What binds needs a value unless something else gives it one: a loop, or another file.
    let word = *node(*z.fp).add(12);
    if (word == VariableDeclarationKind::Const as u8 || *d.add(16) != t::BIND) && !(*z.s()).needs_no_value(z.tab == T_FOR_DECL.as_ptr(), i) {
        bad!(z, i)
    }
    whole!(z, i)
});

// ------------------------------------------------------------------------------------------ return, throw, break, continue, labels

step!(return_, z => {
    let f = ahead!(z, A, T_GIVEN.as_ptr());
    let s = z.s();
    if unlikely((*s).ctx & RETURN_CTX == 0) {
        bad!(z, z.p)
    }
    let e = new!(z, 32);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    if unlikely(matches!(class!(z) ^ SELF, c::SEMI | c::RC | c::EOF) || !(*s).goes_on(z.p + 1)) {
        w64(e, 16, NONE_EXPRESSION as u64);
        let i = (*s).semicolon(z.p + 1);
        if i == NO {
            bad!(z, z.p + 1)
        }
        w32(e, 4, end!(z, i - 1));
        from_token!(z, i);
        deliver!(z, entry(e, 0, t::S_RETURN), i)
    }
    push!(z, entry(e, OWN, t::S_RETURN));
    z.tab = T_GIVEN.as_ptr();
    then!(z, f)
});
step!(throw, z => {
    if unlikely(!(*z.s()).goes_on(z.p + 1)) {
        bad!(z, z.p + 1)
    }
    let e = new!(z, 32);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    push!(z, entry(e, OWN, t::S_THROW));
    z.tab = T_GIVEN.as_ptr();
    operand!(z)
});
step!(jump, z => {
    let s = z.s();
    let e = new!(z, 48);
    let tag = if kind!(z, z.p) == KwContinue { t::S_CONTINUE } else { t::S_BREAK };
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    // No label
    w64(e, 32, 0);
    let mut i = z.p + 2;
    if unlikely(z.c as u8 != c::SEMI | SELF) {
        i = z.p + 1;
        if is!(kind!(z, i), IDENT) && (*s).goes_on(i) {
            if !is_name(kind!(z, i), (*s).ctx) {
                bad!(z, i)
            }
            copy32(node(*val!(z, i)), e.add(16));
            i += 1;
        }
        i = (*s).semicolon(i);
        if i == NO {
            bad!(z, z.p + 1)
        }
    }
    w32(e, 4, end!(z, i - 1));
    from_token!(z, i);
    deliver!(z, entry(e, 0, tag), i)
});
step!(debugger, z => {
    let i = (*z.s()).semicolon(z.p + 1);
    if i == NO {
        bad!(z, z.p + 1)
    }
    let e = new!(z, 16);
    w64(e, 0, from!(z, z.p) as u64 | (end!(z, i - 1) as u64) << 32);
    w64(e, 8, id(z.p, 2) as u64);
    from_token!(z, i);
    deliver!(z, entry(e, 0, t::S_DEBUGGER), i)
});
/// `a:` with `p` at the colon.
step!(label, z => {
    let v = *val!(z, z.p - 1);
    if v as u8 != t::IDENT {
        bad!(z, z.p)
    }
    let e = new!(z, 64);
    w64(e, 0, start(v) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    copy32(node(v), e.add(16));
    push!(z, entry(e, PLAIN, t::S_LABELED));
    // A label may name a function, but not where the labelled statement itself could not be one.
    if z.tab == T_STMT.as_ptr() {
        z.tab = T_ALONE_FN.as_ptr();
    }
    next!(z, S)
});
/// The same with a contextual keyword at `p`, which is no simple operand.
step!(label_word, z => {
    if !is_name(kind!(z, z.p), (*z.s()).ctx) {
        bad!(z, z.p)
    }
    event_at!(z, z.p + 1);
    go!(z, label)
});

// ------------------------------------------------------------------------------------------ switch

/// `switch (a) {`: `fp` is the entry of the statement, the finished clauses lie behind it. The one at hand has a frame of its own on top.
step!(switch_, z => { head!(z, 56, 0, t::S_SWITCH, T_SWITCH_BODY, T_SWITCH) });
step!(switch_open, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    let e = *z.fp;
    put(v, node(e).add(16));
    shut!(z);
    push!(z, e);
    statement!(z, T_SWITCH_BODY)
});
/// `{` at `p`, the statement is on top of the stack.
step!(switch_body, z => {
    let e = *z.top;
    *z.top = z.fp as u64;
    push!(z, e);
    z.fp = z.top;
    // The clause or brace is the event at hand then.
    let first = class!(z);
    if first != c::CLAUSE | SELF && first != c::RC | SELF {
        bad!(z, z.p + 1)
    }
    event_at!(z, z.p + 1);
    if likely(first == c::CLAUSE | SELF) {
        go!(z, clause_open)
    }
    nothing!(z, node(e).add(32));
    go!(z, switch_done)
});
/// `case` or `default`, the end of the clause in front.
step!(clause, z => {
    if unlikely(lv!(z.top) != 0 || *z.fp as u8 != t::B_CLAUSE) {
        bad!(z, z.p)
    }
    clause_close!(z);
    go!(z, clause_open)
});
step!(clause_open, z => {
    let e = new!(z, 56);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    let t = z.top;
    *t.add(1) = z.fp as u64;
    *t.add(2) = entry(e, 0, t::B_CLAUSE);
    if unlikely(kind!(z, z.p) == KwDefault) {
        // The entry of the statement remembers it.
        if lv!(z.fp) != 0 || class!(z) != c::COLON | SELF {
            bad!(z, z.p)
        }
        lv!(z.fp) = 1;
        w64(e, 16, NONE_EXPRESSION as u64);
        z.fp = t.add(2);
        z.top = z.fp;
        from_token!(z, z.q + 1);
        statement!(z)
    }
    z.fp = t.add(2);
    z.top = z.fp;
    if likely(z.c == c::COLON as usize) {
        put(val!(z, z.q - 1), e.add(16));
        from_token!(z, z.q + 1);
        statement!(z)
    }
    z.tab = T_CASE.as_ptr();
    operand!(z)
});
step!(case_colon, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    put(v, node(*z.fp).add(16));
    statement!(z)
});
step!(switch_end, z => {
    clause_close!(z);
    let e = *z.fp;
    gathered!(z, z.fp, 56, node(e).add(32));
    go!(z, switch_done)
});
step!(switch_done, z => {
    let e = node(*z.fp);
    w32(e, 4, end!(z, z.p));
    z.top = z.fp.sub(2);
    z.fp = *z.fp.sub(1) as *mut u64;
    deliver!(z, entry(e, 0, t::S_SWITCH), z.p + 1)
});

// ------------------------------------------------------------------------------------------ for

/// The tag of an entry that waits for nothing.
const NONE_: u64 = NONE_EXPRESSION as u64;

/// `for (`. The node has room for each of the three kinds of loops.
step!(for_, z => {
    let s = z.s();
    let mut i = z.p + 1;
    let e = new!(z, 80);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    let mut wait = false;
    if unlikely(z.c as u8 != c::LP | SELF) && kind!(z, i) != LParen {
        // `for await (a of b)`
        if kind!(z, i) != KwAwait || kind!(z, i + 1) != LParen || (*s).ctx & AWAIT_CTX == 0 {
            bad!(z, i)
        }
        i += 1;
        wait = true;
        if (*s).ctx & UNDECIDED != 0 {
            (*s).found |= MODULE;
        }
    }
    open!(z, T_FOR_INIT, entry(e, 0, t::S_FOR));
    w64(e, 64, wait as u64);
    z.p = i;
    i += 1;
    from_token!(z, i);
    let k = kind!(z, i);
    let next = kind!(z, i + 1);
    let declares = matches!(k, KwVar | KwConst) || k == KwLet && (is!(next, IDENT) && !(next == KwOf && !matches!(kind!(z, i + 2), Eq | Semi | Comma | Colon | KwOf | KwIn))
        || matches!(next, LBrace | LBracket));
    if likely(declares) {
        event_at!(z, i);
        declaration!(z);
        z.tab = T_FOR_DECL.as_ptr();
        declarator!(z)
    }
    if unlikely(matches!(k, KwUsing | KwAwait) || k == Ident && is!(next, IDENT)) && (*s).is_using(i) {
        go!(z, for_using)
    }
    if k == Semi {
        w64(e, 16, NONE_);
        event_at!(z, i);
        go!(z, for_test)
    }
    if k == KwAsync && next == KwOf && !wait && kind!(z, i + 2) != Arrow {
        // `for (async of` looks too much like an arrow function.
        bad!(z, i)
    }
    operand!(z)
});
/// The next part of the head starts behind the semicolon at `p`.
step!(for_test, z => {
    if (*node(*z.fp).add(64)) != 0 {
        bad!(z, z.p)
    }
    z.tab = T_FOR_TEST.as_ptr();
    operand!(z)
});
/// `;` behind an expression in front.
step!(for_first, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    put(v, node(*z.fp).add(16));
    go!(z, for_test)
});
/// `;` behind a declaration in front.
step!(for_declared, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    element!(z, v);
    let end = end!(z, z.p - 1);
    let x = declaration_end!(z, end);
    put_as(x, node(*z.fp).add(16), tag!(ForStatementInit::VariableDeclaration));
    go!(z, for_test)
});
step!(for_second, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    put(v, node(*z.fp).add(32));
    z.tab = T_FOR_STEP.as_ptr();
    operand!(z)
});
step!(for_second_empty, z => {
    if kind!(z, z.p - 1) != Semi || z.top != z.fp {
        bad!(z, z.p)
    }
    w64(node(*z.fp), 32, NONE_);
    z.tab = T_FOR_STEP.as_ptr();
    operand!(z)
});
step!(for_end, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    put(v, node(*z.fp).add(48));
    go!(z, for_body)
});
step!(for_end_empty, z => {
    if kind!(z, z.p - 1) != Semi || z.top != z.fp {
        bad!(z, z.p)
    }
    w64(node(*z.fp), 48, NONE_);
    go!(z, for_body)
});
step!(for_body, z => {
    let e = *z.fp;
    shut!(z);
    push!(z, e | (PLAIN as u64) << 8);
    statement!(z, T_ALONE)
});
/// `)` behind what `for (a of` goes through.
step!(for_each_end, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    put(v, node(*z.fp).add(32));
    go!(z, for_body)
});
/// `of` or `in` at `p`; what is in front of it is in the node.
step!(for_each, z => {
    let e = node(*z.fp);
    if kind!(z, z.p) == KwOf {
        *z.fp = entry(e, 0, t::S_FOR_OF);
        z.tab = T_FOR_OF.as_ptr();
    } else {
        if *e.add(64) != 0 {
            bad!(z, z.p)
        }
        *z.fp = entry(e, 0, t::S_FOR_IN);
        z.tab = T_FOR_IN.as_ptr();
    }
    operand!(z)
});
/// The same behind a declaration, which must have one name or pattern and no value.
step!(for_each_declared, z => {
    let k = kind!(z, z.p);
    if !matches!(k, KwOf | KwIn) {
        bad!(z, z.p)
    }
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    element!(z, v);
    let d = node(*z.top);
    if z.top != z.fp.add(1) || *d.add(40) != NONE_EXPRESSION && !(k == KwIn && *d.add(16) == t::BIND && *node(*z.fp).add(12) == VariableDeclarationKind::Var as u8) {
        // Annex B: `for (var a = 1 in b)`
        bad!(z, z.p)
    }
    let end = end!(z, z.p - 1);
    let x = declaration_end!(z, end);
    put_as(x, node(*z.fp).add(16), tag!(ForStatementLeft::VariableDeclaration));
    go!(z, for_each)
});
step!(for_each_declared_behind, z => {
    // `of` starts a simple operand like any name.
    let i = behind!(z);
    event_at!(z, i);
    go!(z, for_each_declared)
});
/// The same behind an expression, which has to be a target. Everything else is wrong here.
step!(for_target, z => {
    let k = kind!(z, z.p);
    if k != KwOf && k != KwIn {
        bad!(z, z.p)
    }
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    let x = *v;
    // `for (let.a of b)` looks too much like a declaration.
    if k == KwOf && from!(z, (*z.s()).token(node(*z.fp)) + 2) == start(x) && kind!(z, (*z.s()).token(node(*z.fp)) + 2) == KwLet {
        bad!(z, z.p)
    }
    let mut tag = x as u8;
    if tag == t::IDENT {
        tag = t::TO_IDENT;
        put_as(x, node(*z.fp).add(16), tag);
    } else {
        replace!(z, z.p - 1, x);
        if tag.wrapping_sub(t::COMPUTED) > t::PRIVATE - t::COMPUTED {
            let ctx = (*z.s()).ctx | IN;
            call!(z, assign_target(z.p, ctx));
        }
        put(val!(z, z.p - 1), node(*z.fp).add(16));
    }
    go!(z, for_each)
});
step!(for_target_behind, z => {
    let i = behind!(z);
    event_at!(z, i);
    go!(z, for_target)
});
step!(for_relation<const DECL: bool>, z => {
    if kind!(z, z.p) == KwIn {
        if DECL {
            go!(z, for_each_declared)
        }
        go!(z, for_target)
    }
    go!(z, infix::<REL, { t::BINARY }>)
});
/// `for (using a of b)`, `for (await using a of b)`
step!(for_using, z => {
    let ctx = (*z.s()).ctx;
    let i = call!(z, for_using(node(*z.fp), z.p + 1, ctx));
    if kind!(z, i) == Semi {
        event_at!(z, i);
        go!(z, for_test)
    }
    event_at!(z, i);
    go!(z, for_each)
});

// ------------------------------------------------------------------------------------------ try and do

// What the entry of a level `PART` waits for, as its tag
const W_TRY: u8 = 0;
const W_CATCH: u8 = 1;
const W_FINALLY: u8 = 2;
const W_DO: u8 = 3;
const W_DEFAULT: u8 = 4;
/// No part of a statement but all of one, with a comment `/* @__NO_SIDE_EFFECTS__ */` in front of it: the address is its first token.
pub(crate) const W_HINT: u8 = 5;
/// The same with `declare` in front of it, see there.
pub(crate) const W_DECLARE: u8 = 6;
/// All that a function has started the engine for.
const W_ONE: u8 = 7;

step!(try_, z => {
    let e = new!(z, 40);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    w64(e, 24, 0);
    w64(e, 32, 0);
    push!(z, entry(e, PART, W_TRY));
    part_block!(z, z.p + 1)
});
step!(do_, z => {
    let e = new!(z, 48);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    push!(z, entry(e, PART, W_DO));
    statement!(z, T_ALONE)
});
/// A block of `try`, or the statement of `do`, ended in front of token `p`.
step!(part_end, z => {
    let v = val!(z, z.p - 1);
    let e = *z.top;
    let (part, next) = (e as u8, kind!(z, z.p));
    let e = node(e);
    if part == W_ONE {
        (*z.s()).bump = z.bump;
        return z.p;
    }
    if part == W_DO {
        put(v, e.add(16));
        if next != KwWhile || kind!(z, z.p + 1) != LParen {
            bad!(z, z.p)
        }
        z.top = z.top.sub(1);
        open!(z, T_WHILE, entry(e, 0, t::S_DO));
        from_token!(z, z.p + 2);
        operand!(z)
    }
    if part == W_DEFAULT {
        // `export default function () {}`
        let k = *v as u8;
        let end = end!(z, z.p - 1);
        put_as(*v, e.add(16), if k == t::S_FUNCTION { tag!(ExportDefaultDeclarationKind::FunctionDeclaration) } else { tag!(ExportDefaultDeclarationKind::ClassDeclaration) });
        w32(e, 4, end);
        z.top = z.top.sub(1);
        deliver!(z, entry(e, 0, tag!(Statement::ExportDefaultDeclaration)), z.p)
    }
    if part == W_HINT {
        let v = *v & !LEVEL;
        z.top = z.top.sub(1);
        (*z.s()).pure_statement(e as usize, v);
        deliver!(z, v, z.p)
    }
    if part == W_DECLARE {
        let (v, s, x) = (*v & !LEVEL, z.s(), e as usize);
        z.top = z.top.sub(1);
        (*s).ctx ^= x as u32 & 0x1FFFF;
        if !(*s).declared(v, x >> 17) {
            bad!(z, x >> 17)
        }
        deliver!(z, v, z.p)
    }
    let block = *v >> 16;
    let end = end!(z, z.p - 1);
    if part == W_TRY {
        w64(e, 16, block);
        if next == KwCatch {
            let h = new!(z, 64);
            w64(h, 0, from!(z, z.p) as u64);
            w64(h, 8, id(z.p, 2) as u64);
            w64(e, 24, h as u64);
            *z.top = entry(e, PART, W_CATCH);
            let mut i = z.p + 1;
            if likely(kind!(z, i) == LParen) {
                let name = *val!(z, i + 1);
                if likely(name as u8 == t::IDENT && kind!(z, i + 2) == RParen && is_name(kind!(z, i + 1), (*z.s()).ctx)) {
                    w64(h, 16, *z.spans.add(i + 1));
                    w64(h, 24, id(i + 1, 3) as u64);
                    put_as(name, h.add(32), t::BIND);
                    w64(h, 48, 0);
                    i += 3;
                } else {
                    let ctx = (*z.s()).ctx | IN;
                    i = call!(z, catch_head(h.add(16), i, ctx));
                }
            } else {
                w64(h, 32, NO_PARAM);
            }
            part_block!(z, i)
        }
        if next != KwFinally {
            bad!(z, z.p)
        }
    } else if part == W_CATCH {
        let h = *e.add(24).cast::<*mut u8>();
        w64(h, 56, block);
        w32(h, 4, end);
    } else {
        w64(e, 32, block);
    }
    if next == KwFinally && part != W_FINALLY {
        *z.top = entry(e, PART, W_FINALLY);
        part_block!(z, z.p + 1)
    }
    w32(e, 4, end);
    z.top = z.top.sub(1);
    deliver!(z, entry(e, 0, t::S_TRY), z.p)
});
/// `)` behind `do a while (b`.
step!(while_end, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    let e = *z.fp;
    put(v, node(e).add(32));
    shut!(z);
    let i = z.p + 1 + (kind!(z, z.p + 1) == Semi) as usize;
    w32(node(e), 4, end!(z, i - 1));
    from_token!(z, i);
    deliver!(z, e, i)
});

// ------------------------------------------------------------------------------------------ imports and exports

step!(import, z => {
    if matches!(kind!(z, z.p + 1), LParen | Dot) {
        go!(z, import_operand)
    }
    let ctx = statement_ctx!(z);
    if ctx & OUTER == 0 {
        bad!(z, z.p)
    }
    let i = call!(z, import_statement(z.p, ctx));
    delivered!(z, i)
});
step!(import_alone, z => {
    if matches!(kind!(z, z.p + 1), LParen | Dot) {
        go!(z, import_operand)
    }
    bad!(z, z.p)
});
/// `export`: the declaration behind it is a statement in this one.
step!(export, z => {
    let ctx = statement_ctx!(z);
    if ctx & OUTER == 0 {
        bad!(z, z.p)
    }
    let i = z.p + 1;
    let k = kind!(z, i);
    if k == KwDefault {
        go!(z, export_default)
    }
    if !(matches!(k, KwConst | KwVar | KwLet | KwFunction | KwClass) || k == KwAsync && kind!(z, i + 1) == KwFunction) {
        let declares = matches!(k, KwInterface | KwEnum | KwDeclare | KwAbstract | KwNamespace | KwModule | KwGlobal);
        if (*z.s()).ts && (declares || k == KwType && !matches!(kind!(z, i + 1), LBrace | Star)) {
            go!(z, export_typed)
        }
        let i = call!(z, export_statement(z.p, ctx));
        delivered!(z, i)
    }
    let e = new!(z, 32);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    push!(z, entry(e, PLAIN, tag!(Statement::ExportDeclaration)));
    hint!(z, i);
    event_at!(z, i);
    match k {
        KwFunction => go!(z, function::<true>),
        KwClass => go!(z, class_decl),
        KwAsync => go!(z, async_statement),
        _ => go!(z, var),
    }
});
step!(export_default, z => {
    let s = z.s();
    // Such a comment may stand in front of each of the words.
    hint!(z, z.p + 1);
    let i = z.p + 2;
    let k = kind!(z, i);
    hint!(z, i - 1);
    if k == At || (*s).ts && (k == KwAbstract && kind!(z, i + 1) == KwClass && (*s).goes_on(i + 1) || k == KwInterface) {
        let ctx = statement_ctx!(z);
        let i = call!(z, export_default(z.p, ctx));
        delivered!(z, i)
    }
    let e = new!(z, 32);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    let is_async = k == KwAsync && kind!(z, i + 1) == KwFunction && (*s).goes_on(i + 1);
    if k == KwFunction || k == KwClass || is_async {
        // A declaration that needs no name
        (*s).nameless = i;
        push!(z, entry(e, PART, W_DEFAULT));
        hint!(z, i);
        event_at!(z, i);
        match k {
            KwClass => go!(z, class_decl),
            KwAsync => go!(z, function_rare::<true, true>),
            _ => go!(z, function_rare::<true, false>),
        }
    }
    push!(z, entry(e, OWN, tag!(Statement::ExportDefaultDeclaration)));
    z.tab = T_DEFAULT.as_ptr();
    from_token!(z, i);
    operand!(z)
});

// ------------------------------------------------------------------------------------------ what functions read

step!(statement_rare, z => {
    let ctx = statement_ctx!(z);
    let i = call!(z, statement_rare(z.p, ctx));
    if i == NO {
        if kind!(z, z.p + 1) == Colon && is!(kind!(z, z.p), IDENT) {
            go!(z, label_word)
        }
        // An expression
        let x = info!(z, z.p) as usize & 0x7F;
        go!(z, (*z.tab.add(B + x)).0)
    }
    ts_delivered!(z, i)
});
/// Behind the simple operand that a statement starts with comes something that cannot follow it: the operand is a word that starts a declaration, or `p`
/// is in the next line.
step!(word, z => {
    let s = z.s();
    let i = (*s).before(z.p);
    if i != z.p && ((*s).ts || (*s).is_word(i, b"using")) {
        if (*s).is_declare(i) {
            z.p = i;
            go!(z, declare)
        }
        let ctx = statement_ctx!(z);
        let e = call!(z, statement_rare(i, ctx));
        if e != NO {
            ts_delivered!(z, e)
        }
        if matches!(kind!(z, z.p), KwAs | KwSatisfies) {
            go!(z, as_type)
        }
    }
    go!(z, new_line::<PLAINLY>)
});
step!(rare_word, z => {
    match kind!(z, z.p) {
        KwDebugger => go!(z, debugger),
        KwEnum => go!(z, statement_rare),
        _ => bad!(z, z.p),
    }
});
step!(odd_statement, z => {
    match kind!(z, z.p) {
        At => go!(z, statement_rare),
        KwYield if (*z.s()).ctx & YIELD_CTX == 0 && kind!(z, z.p + 1) == Colon => go!(z, label_word),
        _ => go!(z, odd),
    }
});
