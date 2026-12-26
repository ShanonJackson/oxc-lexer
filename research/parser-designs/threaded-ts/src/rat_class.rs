// Bodies of classes, type parameters, heads of interfaces, words that start a declaration, `export` and `import`: steps of rat.rs.

// ------------------------------------------------------------------------------------------ classes

/// `class` where a declaration can stand.
step!(class_decl, z => {
    let ctx = statement_ctx!(z);
    let open = call!(z, class_head(z.p, CLASS_DECL, ctx));
    if kind!(z, open) != LBrace {
        bad!(z, open)
    }
    class_body!(z, L_CLASS_D, open)
});
step!(class_expr, z => {
    let ctx = ctx!(z);
    let open = call!(z, class_head(z.p, CLASS_EXPR, ctx));
    if kind!(z, open) != LBrace {
        bad!(z, open)
    }
    class_body!(z, L_CLASS_E, open)
});
step!(class_end, z => { class_end!(z) });
step!(class_empty, z => {
    role!(z, z.p) = EMPTY;
    class_member!(z)
});
/// Whether the token in front of `p` is the key of a member.
macro_rules! class_key { ($z:ident) => {
    unlikely(!is!(kind!($z, $z.p - 1), KEYED | DOTTED) || role!($z, $z.p - 1) == NAME)
}; }
/// `a(`
step!(class_method, z => {
    if class_key!(z) {
        go!(z, class_rare::<true>)
    }
    method!(z, 0)
});
/// `a<T>(`
step!(class_generic, z => {
    if class_key!(z) || !(*z.s()).ts {
        go!(z, class_rare::<true>)
    }
    role!(z, z.p - 1) = KEY;
    frame!(z, L_METHOD, 0, z.p - 1, z.p - 1);
    function_tparams!(z)
});
/// `a: T`
step!(class_typed, z => {
    if class_key!(z) || !(*z.s()).ts {
        go!(z, class_rare::<true>)
    }
    role!(z, z.p - 1) = KEY;
    field_type!(z)
});
/// `a =`
step!(class_value, z => {
    if class_key!(z) {
        go!(z, class_rare::<true>)
    }
    role!(z, z.p - 1) = KEY;
    field_value!(z)
});
/// `a?`, `a!`
step!(class_mark, z => {
    let next = kind!(z, z.p + 1);
    if class_key!(z) || !(*z.s()).ts || next != Colon {
        go!(z, class_rare::<true>)
    }
    role!(z, z.p - 1) = KEY;
    role!(z, z.p) = if kind!(z, z.p) == Bang { DEFINITE } else { OPT };
    z.p += 1;
    from_token!(z, z.p + 1);
    field_type!(z)
});
/// `a;`
step!(class_name, z => {
    if class_key!(z) {
        go!(z, class_rare::<true>)
    }
    role!(z, z.p - 1) = KEY;
    role!(z, z.p) = SEMI;
    class_member!(z)
});
/// `private a`, `static a`, `get a()`
step!(class_word, z => {
    let s = z.s();
    let i = z.p - 1;
    let k = kind!(z, i);
    let next = kind!(z, z.p);
    if likely(matches!(k, KwPublic | KwPrivate | KwProtected | KwAbstract | KwOverride | KwDeclare | KwStatic) && (k == KwStatic || (*s).ts))
        && !Rat::ends_name(next)
        && role!(z, i) == REF
        && !(k == KwStatic && (next == LBrace || role!(z, i - 1) == STATIC || role!(z, i - 1) == MOD && (*s).is_static(i)))
        && (*s).goes_on(i + 1)
    {
        role!(z, i) = if k == KwStatic { STATIC } else { MOD };
        z.p = i;
        from_token!(z, i + 1);
        next!(z, *z.tab.add(z.c + S))
    }
    if k == Ident && role!(z, i) == REF && is!(next, KEYED | DOTTED) && kind!(z, z.p + 1) == LParen && kind!(z, z.p + 2) == RParen && (*s).is_text(i, b"get") {
        role!(z, i) = GET;
        z.p += 1;
        from_token!(z, z.p + 1);
        method!(z, 0)
    }
    go!(z, class_rare::<true>)
});
step!(class_readonly, z => {
    let i = z.p + 1;
    let s = z.s();
    if likely(kind!(z, z.p) == KwReadonly) && !Rat::ends_name(kind!(z, i)) && (*s).goes_on(z.p + 1) {
        role!(z, z.p) = MOD;
        next!(z, *z.tab.add(z.c + S))
    }
    go!(z, class_rare::<false>)
});
step!(class_async, z => {
    let i = z.p + 1;
    if is!(kind!(z, i), KEYED | DOTTED) && kind!(z, i + 1) == LParen && (*z.s()).goes_on(z.p + 1) {
        role!(z, z.p) = ASYNC;
        z.p = i + 1;
        from_token!(z, i + 2);
        method!(z, AWAIT_CTX)
    }
    go!(z, class_rare::<false>)
});
/// `#a`, and decorators.
step!(class_private, z => {
    if unlikely(kind!(z, z.p) != PrivateIdent) || z.c as u8 & SELF == 0 {
        go!(z, class_rare::<false>)
    }
    let x = z.c - SELF as usize;
    z.p = z.q;
    from_token!(z, z.p + 1);
    go!(z, (*z.tab.add(S + x)).0)
});
/// Any other member, from the modifiers in front of it on.
step!(class_rare<const LEAF: bool>, z => {
    let s = z.s();
    let mut i = z.p;
    if LEAF {
        i = (*s).before(i);
        // A private name is no simple operand.
        i -= (i == z.p) as usize;
    }
    if kind!(z, i) == Eof {
        bad!(z, i)
    }
    while matches!(role!(z, i - 1), MOD | STATIC) {
        i -= 1;
    }
    let ctx = ctx!(z);
    let i = call!(z, member(i, ctx));
    z.p = i - 1;
    from_token!(z, i);
    class_member!(z)
});
/// Behind the type of a field.
step!(field_semicolon, z => {
    settle!(z);
    role!(z, z.p) = SEMI;
    class_member!(z)
});
step!(field_close, z => {
    settle!(z);
    class_end!(z)
});
step!(field_line, z => { field_line!(z, z.p) });
step!(field_line_behind, z => {
    let i = (*z.s()).before(z.p);
    field_line!(z, i)
});
step!(field_init, z => {
    settle!(z);
    field_value!(z)
});
/// Behind its value, which has a context of its own.
step!(value_semicolon, z => {
    settle!(z);
    (*z.s()).ctx = lv!(z.fp.sub(1));
    role!(z, z.p) = SEMI;
    class_member!(z)
});
step!(value_close, z => {
    settle!(z);
    (*z.s()).ctx = lv!(z.fp.sub(1));
    class_end!(z)
});
step!(value_line, z => {
    let ctx = lv!(z.fp.sub(1));
    (*z.s()).ctx = ctx;
    field_line!(z, z.p)
});
step!(value_line_or_tagged, z => {
    let i = behind!(z);
    (*z.s()).ctx = lv!(z.fp.sub(1));
    field_line!(z, i)
});
step!(enter_class, z => { next!(z, *z.tab.add(z.c + S)) });

// ------------------------------------------------------------------------------------------ type parameters

/// `T,`, `T>`, `T extends`, `T =`
step!(tparam_comma, z => {
    tparam_name!(z);
    put!(z, pos!(z.fp.add(1)), z.p);
    at!(z.fp.add(1), LOW, z.p);
    same!(z)
});
step!(tparam_close, z => {
    tparam_name!(z);
    go!(z, close_angle)
});
step!(tparam_default, z => {
    tparam_name!(z);
    role!(z, z.p) = TDEFAULT;
    wait!(z, LOW, z.p);
    z.tab = T_TPDEF.as_ptr();
    to_type!(z)
});
step!(tparam_extends, z => {
    if kind!(z, z.p) != KwExtends {
        go!(z, tparam_rare)
    }
    tparam_name!(z);
    role!(z, z.p) = TCONSTRAINT;
    wait!(z, LOW, z.p);
    z.tab = T_TPTYPE.as_ptr();
    to_type!(z)
});
/// `const T`, `in T`, `out T`, and everything wrong.
step!(tparam_rare, z => {
    let i = (*z.s()).before(z.p);
    // The place around the brackets tells whose parameters they are.
    let allowed = if z.up == T_ALIAS_HEAD.as_ptr() || z.up == T_IFACE_HEAD.as_ptr() { T_IN | T_OUT } else { T_CONST };
    let i = call!(z, tparam_name(i, allowed));
    let k = kind!(z, i);
    z.p = i;
    from_token!(z, i + 1);
    match k {
        KwExtends | Eq => {
            role!(z, i) = if k == Eq { TDEFAULT } else { TCONSTRAINT };
            wait!(z, LOW, i);
            z.tab = if k == Eq { T_TPDEF.as_ptr() } else { T_TPTYPE.as_ptr() };
            to_type!(z)
        }
        Comma => {
            put!(z, pos!(z.fp.add(1)), i);
            at!(z.fp.add(1), LOW, i);
            operand!(z)
        }
        Gt => go!(z, close_angle),
        _ => bad!(z, i),
    }
});
/// Behind the constraint or the default type.
step!(tparam_next, z => {
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    z.tab = T_TPARAM.as_ptr();
    operand!(z)
});
step!(tparam_then, z => {
    put!(z, pos!(z.top), z.p);
    while lv!(z.top) > LOW || role!(z, pos!(z.top)) != TCONSTRAINT {
        z.top = z.top.sub(1);
        put!(z, pos!(z.top), z.p);
    }
    role!(z, z.p) = TDEFAULT;
    at!(z.top, LOW, z.p);
    z.tab = T_TPDEF.as_ptr();
    to_type!(z)
});
/// `<` where an operand is due: `<T>(a: T) => b`, if the tokens behind it leave no doubt, or a type assertion.
step!(generic, z => {
    let i = z.p + 1;
    let w = *z.info.add(i);
    if unlikely(w >> 8 != 2 || role!(z, i) != REF || lv!(z.top) >= INFIX || (*z.s()).err != NO) {
        go!(z, primary)
    }
    if w as u8 == c::GT && kind!(z, i + 2) == LParen {
        let e = (*z.s()).params_ahead(i + 2);
        if e == 0 {
            go!(z, primary)
        }
        role_pair!(z, z.p, TPARAMS, BIND);
        role!(z, i + 1) = CLOSE;
        put!(z, z.p, i + 1);
        put!(z, i + 1, z.p);
        z.p = i + 2;
        if e != LONG {
            role!(z, z.p) = ARROW_PARAMS;
            event_at!(z, e + 1);
            go!(z, arrow)
        }
        from_token!(z, i + 3);
        arrow_params!(z)
    }
    // `<T, U>`, `<T = A>` and `<T extends A>` are no types.
    if !matches!(w as u8, c::COMMA | c::EQ) && !(w as u8 == c::ERR && kind!(z, i + 1) == KwExtends && (*z.s()).no_condition(i + 2)) {
        go!(z, primary)
    }
    z.top = z.top.add(1);
    *z.top = z.tab as u64;
    z.tab = T_GENERIC.as_ptr();
    tparams!(z)
});
/// `(` behind them.
step!(generic_params, z => {
    role!(z, z.p) = ARROW_PARAMS;
    z.tab = T_ATAIL.as_ptr();
    let e = (*z.s()).plain_params(z.p);
    if likely(e != 0) {
        from_token!(z, e + 1);
        after!(z)
    }
    open!(z, T_PARAMS, z.p);
    param!(z)
});
/// `(` behind the type parameters of a function or method, whose frame is there.
step!(function_params, z => {
    (*z.s()).ctx = ANY | RETURN_CTX | lv!(z.top) >> 8;
    params!(z, z.p)
});
/// The same in an interface or object type.
step!(member_params, z => {
    role!(z, z.p) = PARAMS;
    signature_params!(z)
});

// ------------------------------------------------------------------------------------------ words that start a declaration

/// Behind the first simple operand of a statement something that does not continue it.
step!(word, z => { go!(z, (*WORDS.as_ptr().add(kind!(z, z.p - 1) as usize)).0) });
/// It is no declaration: the statement ends with the line, or goes on with `as`.
step!(word_none, z => {
    let i = z.p - 1;
    if unlikely(*(*z.s()).k.add(i).sub(1) == KwExport && role!(z, i - 1) == EXPORT && role!(z, i) == REF) {
        // Only a declaration can follow. (`export` can be a name as well, in `a.export`.)
        bad!(z, i)
    }
    if (*z.s()).ts && matches!(kind!(z, z.p), KwAs | KwSatisfies) {
        go!(z, as_type)
    }
    go!(z, new_line::<false>)
});
step!(word_rare, z => {
    let i = z.p - 1;
    if role!(z, i) == REF {
        let ctx = statement_ctx!(z);
        let e = call!(z, word_stmt(i, ctx));
        if e != 0 {
            from_token!(z, e);
            next_statement!(z, e)
        }
    }
    go!(z, word_none)
});
/// `using a = b` in JavaScript, which has no kind for the word.
step!(word_ident, z => {
    if unlikely(!(*z.s()).ts && (*z.s()).is_using(z.p - 1)) {
        go!(z, word_rare)
    }
    go!(z, word_none)
});
step!(word_type, z => {
    let i = z.p - 1;
    if !is!(kind!(z, z.p), IDENT) || role!(z, i) != REF || !(*z.s()).goes_on(i + 1) {
        go!(z, word_none)
    }
    if z.tab != T_STMT.as_ptr() {
        // `if (a) type b = c`
        bad!(z, i)
    }
    role!(z, i) = TYPE_DECL;
    role!(z, z.p) = BIND;
    wait!(z, PLAIN, i);
    z.fp = z.top;
    z.p += 1;
    if likely(z.c as u8 == c::EQ | SELF) {
        from_token!(z, z.p + 1);
        go!(z, alias)
    }
    if kind!(z, z.p) != Lt {
        bad!(z, z.p)
    }
    z.tab = T_ALIAS_HEAD.as_ptr();
    from_token!(z, z.p + 1);
    tparams!(z)
});
/// `=` of a type alias.
step!(alias, z => {
    role!(z, z.p) = TASSIGN;
    wait!(z, LOW, z.p);
    z.tab = T_ALIAS.as_ptr();
    to_type!(z)
});
step!(word_interface, z => {
    let i = z.p - 1;
    if !is!(kind!(z, z.p), IDENT) || role!(z, i) != REF || !(*z.s()).goes_on(i + 1) {
        go!(z, word_none)
    }
    if z.tab != T_STMT.as_ptr() {
        bad!(z, i)
    }
    role!(z, i) = INTERFACE;
    role!(z, z.p) = BIND;
    wait!(z, LOW, i);
    z.fp = z.top;
    let k = kind!(z, z.p + 1);
    z.p += 1;
    from_token!(z, z.p + 1);
    if k == LBrace {
        go!(z, interface_body)
    }
    if k == KwExtends {
        go!(z, interface_extends)
    }
    if k != Lt {
        bad!(z, z.p)
    }
    z.tab = T_IFACE_HEAD.as_ptr();
    tparams!(z)
});
step!(interface_body, z => {
    role!(z, z.p) = IFACE_BODY;
    open!(z, T_TMEM, z.p);
    at!(z.fp, L_IFACE, z.p);
    type_member!(z)
});
step!(interface_extends, z => {
    if kind!(z, z.p) != KwExtends {
        bad!(z, z.p)
    }
    if role!(z, z.p + 1) != REF {
        go!(z, interface_rare)
    }
    role!(z, z.p) = EXTENDS;
    role!(z, z.p + 1) = TREF;
    no_private!(z);
    wait!(z, LOW, z.p);
    z.tab = T_HERITAGE.as_ptr();
    operand!(z)
});
/// `p` is `extends`.
step!(interface_rare, z => {
    let ctx = (*z.s()).ctx | IN;
    let e = call!(z, heritage(z.p, EXTENDS, ctx));
    if kind!(z, e) != LBrace {
        bad!(z, e)
    }
    z.p = e;
    from_token!(z, e + 1);
    go!(z, interface_body)
});
step!(heritage_comma, z => {
    let t = z.fp.add(2);
    if unlikely(role!(z, z.p + 1) != REF) {
        // A keyword as a name: all of it once more
        let i = pos!(z.fp.add(1));
        (*z.s()).again(i + 1, z.p + 1);
        z.top = z.fp;
        z.p = i;
        go!(z, interface_rare)
    }
    role!(z, z.p) = HSEP;
    role!(z, z.p + 1) = TREF;
    no_private!(z);
    if z.top == t {
        put!(z, pos!(t), z.p);
    }
    z.top = t;
    at!(t, LOW, z.p);
    same!(z)
});
step!(heritage_args, z => {
    if unlikely(kind!(z, z.p - 1) == Gt) {
        bad!(z, z.p)
    }
    role!(z, z.p) = TARGS;
    open!(z, T_TARGS, z.p);
    to_type!(z)
});
step!(heritage_end, z => {
    put!(z, pos!(z.fp.add(1)), z.p);
    put!(z, pos!(z.top), z.p);
    z.top = z.fp;
    go!(z, interface_body)
});
step!(word_declare, z => {
    let i = z.p - 1;
    let (k, next) = (kind!(z, z.p), kind!(z, z.p + 1));
    if !is!(k, DECLARED) || role!(z, i) != REF || !(*z.s()).goes_on(i + 1) {
        go!(z, word_none)
    }
    let certain = matches!(k, KwConst | KwVar | KwFunction | KwClass) || matches!(k, KwType | KwInterface) && is!(next, IDENT) && (*z.s()).goes_on(z.p + 1);
    if !certain || z.tab != T_STMT.as_ptr() {
        // Whatever follows must be a declaration and not one of the names `let`, `type` and so on.
        go!(z, word_rare)
    }
    role!(z, i) = MOD;
    z.p = i;
    from_token!(z, i + 1);
    next!(z, *z.tab.add(z.c + S))
});
step!(word_abstract, z => {
    let i = z.p - 1;
    let s = z.s();
    if kind!(z, z.p) != KwClass || role!(z, i) != REF || !(*s).goes_on(i + 1) || z.tab != T_STMT.as_ptr() {
        go!(z, word_rare)
    }
    role!(z, i) = MOD;
    if (*s).nameless == i {
        (*s).nameless = z.p;
    }
    go!(z, class_decl)
});
static WORDS: [F; 256] = {
    let mut t = [F(word_none); 256];
    macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[$x as usize] = F($f);)+ } }
    m! { KwType => word_type, KwInterface => word_interface, KwDeclare => word_declare, KwAbstract => word_abstract, KwNamespace => word_rare,
        KwModule => word_rare, KwGlobal => word_rare, KwUsing => word_rare, Ident => word_ident }
    t
};

// ------------------------------------------------------------------------------------------ export and import

/// `export` where it may stand; what follows decides.
step!(export, z => {
    let level = lv!(z.top);
    if likely(level == L_PROGRAM && (*z.s()).module || level == L_NS) {
        go!(z, (*EXPORTS.as_ptr().add(kind!(z, z.p + 1) as usize)).0)
    }
    go!(z, statement_rare)
});
macro_rules! exported { ($z:ident, $f:expr) => {{
    wait!($z, PLAIN, $z.p);
    $z.fp = $z.top;
    $z.tab = T_STMT.as_ptr();
    next!($z, F($f))
}}; }
step!(export_var, z => { exported!(z, var) });
step!(export_function, z => { exported!(z, function::<true>) });
step!(export_class, z => { exported!(z, class_decl) });
step!(export_type, z => {
    if !(*z.s()).ts || z.q != z.p + 2 {
        go!(z, statement_rare)
    }
    if matches!(kind!(z, z.p + 2), LBrace | Star) {
        go!(z, export_list)
    }
    exported!(z, word_type)
});
step!(export_interface, z => {
    if !(*z.s()).ts || z.q != z.p + 2 {
        go!(z, statement_rare)
    }
    exported!(z, word_interface)
});
step!(export_declare, z => {
    if !(*z.s()).ts || z.q != z.p + 2 {
        go!(z, statement_rare)
    }
    exported!(z, word_declare)
});
step!(export_abstract, z => {
    if !(*z.s()).ts || z.q != z.p + 2 {
        go!(z, statement_rare)
    }
    exported!(z, word_abstract)
});
/// `export { a, b }`, `export type { a } from "b"`
step!(export_list, z => {
    let mut i = z.p + 1;
    if kind!(z, i) == KwType {
        role!(z, i) = TYPE_ONLY;
        i += 1;
    }
    if kind!(z, i) == LBrace {
        let e = (*z.s()).names(i, SHORT, RBrace);
        if e != 0 {
            role!(z, i) = EXPORT_SPECS;
            if kind!(z, e + 1) == KwFrom {
                from_source!(z, e + 1)
            }
            let i = (*z.s()).semicolon(e + 1);
            put!(z, z.p, i);
            from_token!(z, i);
            next_statement!(z, i)
        }
    } else if kind!(z, i + 1) == KwFrom {
        role!(z, i) = STAR;
        from_source!(z, i + 1)
    }
    go!(z, statement_rare)
});
static EXPORTS: [F; 256] = {
    let mut t = [F(statement_rare); 256];
    macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[$x as usize] = F($f);)+ } }
    m! { KwConst => export_var, KwVar => export_var, KwFunction => export_function, KwClass => export_class, KwType => export_type,
        KwInterface => export_interface, KwDeclare => export_declare, KwAbstract => export_abstract, LBrace => export_list, Star => export_list,
        KwAsync => export_async, KwDefault => export_default }
    t
};
step!(import, z => {
    let s = z.s();
    if unlikely(lv!(z.top) != L_PROGRAM || !(*s).module) {
        go!(z, statement_rare)
    }
    let mut i = z.p + 1;
    if kind!(z, i) == KwType && kind!(z, i + 1) == LBrace && (*s).ts {
        role!(z, i) = TYPE_ONLY;
        i += 1;
    }
    let e = if likely(kind!(z, i) == LBrace) {
        role!(z, i) = IMPORT_SPECS;
        (*s).names(i, SHORT_BIND, RBrace)
    } else if kind!(z, i) == Ident && kind!(z, i + 1) == KwFrom && kind!(z, i + 2) != KwFrom {
        // Not `import source from from "a"`
        role!(z, i) = BIND;
        i
    } else if kind!(z, i) == Star && kind!(z, i + 1) == KwAs && kind!(z, i + 2) == Ident {
        role!(z, i) = STAR;
        role_pair!(z, i + 1, AS, BIND);
        i + 2
    } else {
        0
    };
    if e == 0 || kind!(z, e + 1) != KwFrom {
        go!(z, import_rare)
    }
    from_source!(z, e + 1)
});
step!(import_rare, z => {
    if matches!(kind!(z, z.p + 1), LParen | Dot) {
        go!(z, statement_rare)
    }
    let ctx = statement_ctx!(z);
    let e = call!(z, import(z.p, ctx));
    from_token!(z, e);
    next_statement!(z, e)
});

// ------------------------------------------------------------------------------------------ tables

/// The start of a member of a class.
static T_CLASS: T = {
    let mut t = [F(class_rare::<true>); SIZE];
    let mut i = 0;
    while i < 128 {
        t[R + i] = F(class_rare::<false>);
        i += 1;
    }
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = F($f);)+ } }
    m! { S; LP => class_method, LT => class_generic, COLON => class_typed, EQ => class_value, QUES => class_mark, BANG => class_mark, SEMI => class_name,
        ID => class_word, TW => class_word, ASYNC => class_word, LIT => class_word, ODD => class_word, LB => class_word }
    m! { R; RC => class_end, SEMI => class_empty, TW => class_readonly, ASYNC => class_async, ODD => class_private }
    t
};
/// The type of a field.
static T_FIELD: T = {
    let t = types(F(field_line), F(field_line_behind));
    with(with(with(t, c::SEMI, F(field_semicolon)), c::RC, F(field_close)), c::EQ, F(field_init))
};
static T_FVALUE: T = {
    let t = expression(F(value_line), F(value_line_or_tagged));
    with(with(t, c::SEMI, F(value_semicolon)), c::RC, F(value_close))
};
/// The name of a type parameter.
static T_TPARAM: T = {
    let mut t = [F(tparam_rare); SIZE];
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = F($f);)+ } }
    m! { A; COMMA => tparam_comma, GT => tparam_close, EQ => tparam_default, ERR => tparam_extends }
    m! { B; GT => close_angle }
    t
};
/// Its constraint, and its default type.
static T_TPTYPE: T = with(with(with(TYPES, c::COMMA, F(tparam_next)), c::GT, F(close_angle)), c::EQ, F(tparam_then));
static T_TPDEF: T = starting(with(with(TYPES, c::COMMA, F(tparam_next)), c::GT, F(close_angle)), 126, F(wrong));
/// What can follow the type parameters of a function, a member of an interface, an alias, and an interface.
const fn only_params(first: F) -> T {
    let mut t = [F(wrong); SIZE];
    t[D + c::LP as usize] = first;
    t
}
static T_FN_HEAD: T = only_params(F(function_params));
static T_GENERIC: T = only_params(F(generic_params));
static T_SIG_HEAD: T = only_params(F(member_params));
static T_ALIAS_HEAD: T = {
    let mut t = [F(wrong); SIZE];
    t[D + c::EQ as usize] = F(alias);
    t
};
static T_IFACE_HEAD: T = {
    let mut t = [F(wrong); SIZE];
    t[D + c::LC as usize] = F(interface_body);
    t[D + c::ERR as usize] = F(interface_extends);
    t
};
static T_HERITAGE: T = {
    let mut t = [F(wrong); SIZE];
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = F($f);)+ } }
    m! { A; COMMA => heritage_comma, LC => heritage_end, LT => heritage_args, DOT => t_dot }
    m! { D; COMMA => heritage_comma, LC => heritage_end, LT => heritage_args }
    t
};

impl Rat {
    /// Whether there is a `static` among the modifiers in front of token `i`.
    #[cold]
    #[inline(never)]
    fn is_static(&self, mut i: usize) -> bool {
        while get!(self, i - 1) == MOD {
            i -= 1;
        }
        get!(self, i - 1) == STATIC
    }
    /// A type parameter up to its name with what is in front of that; returns the position behind it.
    #[inline(never)]
    fn tparam_name(&mut self, mut p: usize, mut allowed: u8) -> usize {
        let mut k = k!(self, p);
        loop {
            let bit = match k {
                _ if self.nl(p + 1) => break,
                KwConst => T_CONST,
                KwIn => T_IN,
                KwOut if IDENTISH[k!(self, p + 1) as usize] || k!(self, p + 1) == KwIn => T_OUT,
                _ => break,
            };
            if allowed & bit == 0 {
                return self.fail(p);
            }
            allowed ^= bit;
            set!(self, p, MOD);
            p += 1;
            k = k!(self, p);
        }
        if !IDENTISH[k as usize] {
            return self.fail(p);
        }
        set!(self, p, BIND);
        p + 1
    }
    /// `class A extends b implements C`, returns the position of the brace.
    #[inline(never)]
    fn class_head(&mut self, p: usize, role: u8, ctx: u32) -> usize {
        set!(self, p, role);
        let mut q = p + 1;
        let k = k!(self, q);
        if k != LBrace && k != KwExtends && k != Lt && !(k == KwImplements && self.ts && IDENTISH[k!(self, q + 1) as usize]) {
            if !is_name(k, ctx) {
                return self.fail(q);
            }
            set!(self, q, BIND);
            q += 1;
        } else if role == CLASS_DECL && !self.is_default_export(p) && !(p > 0 && get!(self, p - 1) == MOD) {
            return self.fail(q);
        }
        if self.ts && k!(self, q) == Lt {
            q = self.tparams(q, ctx, T_CONST | T_IN | T_OUT);
        }
        if k!(self, q) == KwExtends {
            set!(self, q, EXTENDS);
            let e = q + 2;
            if k!(self, e) == LBrace && get!(self, q + 1) == REF {
                link!(self, q, e);
                return e;
            }
            let mut e = self.operand(q + 1, ctx);
            // Neither `-a`, `await a` nor `a++`: the grammar has a LeftHandSideExpression here.
            if matches!(get!(self, q + 1), UNARY | PREFIX | AWAIT | TASSERT) || get!(self, e - 1) == POSTFIX {
                return self.fail(q + 1);
            }
            if self.ts && k!(self, e) == Lt {
                e = self.targs_of::<true>(e, ctx);
            }
            link!(self, q, e);
            q = e;
        }
        if self.ts && k!(self, q) == KwImplements {
            q = self.heritage(q, IMPLEMENTS, ctx);
        }
        q
    }
    /// A whole class, for functions.
    fn class(&mut self, p: usize, role: u8, ctx: u32) -> usize {
        let open = self.class_head(p, role, ctx);
        if k!(self, open) != LBrace {
            return self.fail(open);
        }
        set!(self, open, CLASS_BODY);
        // SAFETY: as for `statements`.
        unsafe {
            let t = self.top;
            *t.add(1) = T_DONE.as_ptr() as u64;
            *t.add(2) = t as u64;
            *t.add(3) = T_DONE.as_ptr() as u64;
            at!(t.add(4), ctx & OWN_CTX, p);
            at!(t.add(5), L_CLASS_E, open);
            at!(t.add(6), LOW, open);
            self.engine(enter_class, open + 1, t.add(6), t.add(5), &T_CLASS, ctx)
        }
    }
}
