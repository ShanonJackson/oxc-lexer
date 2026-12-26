// Macros of the steps of rat.rs, in one place because a macro must stand in front of its uses.

/// Directly behind an operand that ended with a closer: a template, or something that does not belong here.
macro_rules! behind { ($z:ident) => {{
    let i = (*$z.s()).before($z.p);
    if matches!(kind!($z, i), TemplateNoSub | TemplateNoSubCooked) {
        if lv!($z.top) == LV_CHAIN {
            bad!($z, i)
        }
        role!($z, i) = TAGGED;
        from_token!($z, i + 1);
        after!($z)
    }
    i
}}; }

macro_rules! leave_apart { ($z:ident, $i:expr) => {{
    let i = $i;
    $z.p = i;
    settle!($z);
    (*$z.s()).ctx = lv!($z.fp);
    shut!($z);
    whole!($z, i)
}}; }

/// Opens the braces of a function at `$open`: what comes after them needs `fp`, `tab`, `up`, the context, and the two tokens that link to the end.
macro_rules! body { ($z:ident, $level:expr, $fun:expr, $anchor:expr, $open:expr, $ctx:expr) => {{
    let (fun, anchor, open, t) = ($fun, $anchor, $open, $z.top);
    role!($z, open) = FNBODY;
    *t.add(1) = $z.up as u64;
    *t.add(2) = $z.fp as u64;
    *t.add(3) = $z.tab as u64;
    at!(t.add(4), $ctx, anchor);
    at!(t.add(5), OPEN, fun);
    at!(t.add(6), $level, open);
    $z.top = t.add(6);
    $z.fp = $z.top;
    from_token!($z, open + 1);
}}; }

macro_rules! end { ($z:ident, $i:expr) => {{
    let i = $i;
    settle_all!($z, i);
    if OWN {
        put!($z, pos!($z.fp), i);
    }
    $z.top = $z.fp.sub(OWN as usize);
    from_token!($z, i);
    next_statement!($z, i)
}}; }

/// The roles of tokens `$i` and `$i + 1`.
macro_rules! role_pair { ($z:ident, $i:expr, $a:expr, $b:expr) => {
    $z.role.add($i).cast::<u16>().write_unaligned($a as u16 | ($b as u16) << 8)
}; }

/// The parenthesis behind the word at `p`, which has a level. What closes it is in `$tab`.
macro_rules! head { ($z:ident, $level:expr, $tab:expr) => {{
    let i = $z.p + 1;
    role!($z, i) = HEAD;
    let t = $z.top;
    at!(t.add(1), $level, $z.p);
    *t.add(2) = i as u64;
    *t.add(3) = i as u64;
    $z.fp = t.add(2);
    $z.top = t.add(3);
    $z.tab = $tab.as_ptr();
    from_token!($z, i + 1);
    operand!($z)
}}; }

/// `a.b` or `a.b.c` behind `p` is an operand with a private name just as well, but not in a type.
macro_rules! no_private { ($z:ident) => {
    if $z.q > $z.p + 2 {
        let (first, last) = ($z.p + 3, $z.q - 1);
        if unlikely(is_private(kind!($z, first)) || is_private(kind!($z, last))) {
            bad!($z, if is_private(kind!($z, first)) { first } else { last })
        }
    }
}; }

/// A type is due behind `p`, and `$f` takes care of the next event. A name that starts the type is a type name.
macro_rules! a_type { ($z:ident, $f:expr) => {{
    let first = $z.role.add($z.p + 1);
    let r = if *first == REF { TREF } else { *first };
    *first = r;
    if unlikely($z.q > $z.p + 2 && r != TREF) {
        // `this.a` and `"a".b` are operands but no types.
        bad!($z, $z.p + 2)
    }
    no_private!($z);
    next!($z, $f)
}}; }

/// The same, the place is still the one it was.
macro_rules! same_type { ($z:ident) => { a_type!($z, $z.h) }; }

macro_rules! to_type { ($z:ident) => { a_type!($z, *$z.tab.add($z.c)) }; }

/// `p` does not continue the type.
macro_rules! other_type { ($z:ident) => { go!($z, (*$z.tab.add(OTHER)).0) }; }

/// `: T` at token `$i`; `$tab` knows what can follow.
macro_rules! annotation { ($z:ident, $tab:expr, $i:expr) => {{
    let i = $i;
    role!($z, i) = ANNOT;
    wait!($z, LOW, i);
    $z.tab = $tab.as_ptr();
    $z.p = i;
    from_token!($z, i + 1);
    to_type!($z)
}}; }

/// Behind something of a type that ends in front of token `$i`.
macro_rules! behind_type { ($z:ident, $i:expr) => {{
    from_token!($z, $i);
    after!($z)
}}; }

/// Whether what stands in front of a type shows that it is a part of a union or something tighter.
macro_rules! inner_type { ($r:expr) => { matches!($r, TUNION | TINTER | TOP | TLEAD) }; }

/// A parameter starts behind `p`, `fp[1]` is written.
macro_rules! param { ($z:ident) => {{
    let i = $z.p + 1;
    if *$z.info.add(i) == c::COLON as u16 | 2 << 8 && role!($z, i) == REF && (*$z.s()).ts {
        $z.role.add(i).cast::<u16>().write_unaligned(BIND as u16 | (ANNOT as u16) << 8);
        wait!($z, LOW, i + 1);
        $z.tab = T_PTYPE.as_ptr();
        $z.p = i + 1;
        from_token!($z, i + 2);
        to_type!($z)
    }
    $z.tab = T_PARAMS.as_ptr();
    operand!($z)
}}; }

/// Behind the name or the pattern of a parameter that ends in front of token `$i`.
macro_rules! behind_param { ($z:ident, $i:expr) => {{
    let mut i = $i;
    let mut k = kind!($z, i);
    if (*$z.s()).ts {
        let maybe = k == Question;
        if maybe {
            role!($z, i) = OPT;
            i += 1;
            k = kind!($z, i);
        }
        if k == Colon {
            annotation!($z, T_PTYPE, i)
        }
        if maybe && k == Eq {
            bad!($z, i)
        }
    }
    if k == Eq {
        role!($z, i) = DEFAULT;
        wait!($z, LOW, i);
        $z.tab = T_PDEFAULT.as_ptr();
        $z.p = i;
        from_token!($z, i + 1);
        operand!($z)
    }
    if k != Comma && k != RParen {
        bad!($z, i)
    }
    $z.tab = T_PTYPE.as_ptr();
    from_token!($z, i);
    after!($z)
}}; }

/// An element of a tuple type starts behind `p`, `fp[1]` is written.
macro_rules! element { ($z:ident) => {{
    let i = $z.p + 1;
    let (k, next) = (kind!($z, i), kind!($z, i + 1));
    if next == Colon && is!(k, NAMED) {
        role_pair!($z, i, KEY, ANNOT);
        wait!($z, LOW, i + 1);
        $z.p = i + 1;
        from_token!($z, i + 2);
        to_type!($z)
    }
    if unlikely(k == Ellipsis || next == Question && kind!($z, i + 2) == Colon) {
        go!($z, tuple_rare)
    }
    to_type!($z)
}}; }

/// Whether the type at `p` may be a conditional one. Directly behind `extends` it may not, but the type that a function there returns may.
macro_rules! conditional { ($z:ident) => {{
    let mut t = $z.top;
    while lv!(t) >= INFIX {
        t = t.sub(1);
    }
    $z.tab != T_EXTENDS.as_ptr() || t > $z.fp.add(1)
}}; }

/// A member of a class starts behind `p`.
macro_rules! class_member { ($z:ident) => {{
    $z.top = $z.fp.add(1);
    // Nothing waits for its end.
    at!($z.top, LOW, pos!($z.fp));
    $z.tab = T_CLASS.as_ptr();
    next!($z, *$z.tab.add($z.c + S))
}}; }

/// What a function needs behind its parameters: five entries, and `ctx` is the context inside of it. `$bits`: `yield`, `await`.
macro_rules! frame { ($z:ident, $level:expr, $bits:expr, $anchor:expr, $fun:expr) => {{
    let t = $z.top;
    let bits: u32 = $bits;
    *t.add(1) = $z.up as u64;
    *t.add(2) = $z.fp as u64;
    *t.add(3) = $z.tab as u64;
    at!(t.add(4), (*$z.s()).ctx, $anchor);
    at!(t.add(5), $level | bits << 8, $fun);
    $z.top = t.add(5);
    $z.fp = $z.top;
    (*$z.s()).ctx = ANY | RETURN_CTX | bits;
}}; }

/// The parameters of a function whose frame is written open at token `$i`.
macro_rules! params { ($z:ident, $i:expr) => {{
    let i = $i;
    role!($z, i) = PARAMS;
    $z.tab = T_TAIL.as_ptr();
    let s = $z.s();
    let e = if (*s).ts { (*s).plain_params(i) } else { (*s).names(i, BIND, RParen) };
    if likely(e != 0) {
        from_token!($z, e + 1);
        after!($z)
    }
    open!($z, T_PARAMS, i);
    $z.p = i;
    from_token!($z, i + 1);
    param!($z)
}}; }

/// `{` of a function at `p`, on its frame.
macro_rules! function_body { ($z:ident) => {{
    let w = lv!($z.top);
    (*$z.s()).ctx = ANY | RETURN_CTX | w >> 8;
    role!($z, $z.p) = FNBODY;
    wait!($z, w & 0xFF, $z.p);
    $z.fp = $z.top;
    statement!($z)
}}; }

/// A function without a body ends in front of token `$i`.
macro_rules! no_body { ($z:ident, $i:expr) => {{
    let i = $i;
    let s = $z.s();
    let t = $z.top;
    if !(*s).ts || !matches!(lv!(t) & 0xFF, L_DECL | L_METHOD) {
        bad!($z, i)
    }
    let i = (*s).semicolon(i);
    if (*s).err != NO {
        return i;
    }
    bodyless!($z, lv!(t) & 0xFF, i)
}}; }

/// A function of a level without a body, whose frame `top` stands on, ended in front of token `$i`.
macro_rules! bodyless { ($z:ident, $level:expr, $i:expr) => {{
    let (i, t) = ($i, $z.top);
    (*$z.s()).ctx = lv!(t.sub(1));
    $z.tab = *t.sub(2) as *const F;
    $z.fp = *t.sub(3) as *mut u64;
    $z.up = *t.sub(4) as *const F;
    $z.top = t.sub(5);
    from_token!($z, i);
    if $level == L_METHOD {
        $z.p = i - 1;
        class_member!($z)
    }
    put!($z, pos!(t), i);
    put!($z, pos!(t.sub(1)), i);
    next_statement!($z, i)
}}; }

/// The parenthesis at `p` opens the parameters of an arrow function. The table around waits below them.
macro_rules! arrow_params { ($z:ident) => {{
    role!($z, $z.p) = ARROW_PARAMS;
    $z.top = $z.top.add(1);
    *$z.top = $z.tab as u64;
    $z.tab = T_ATAIL.as_ptr();
    open!($z, T_PARAMS, $z.p);
    param!($z)
}}; }

/// A member starts behind `p`.
macro_rules! type_member { ($z:ident) => {{
    let i = $z.p + 1;
    $z.top = $z.fp.add(1);
    if likely(*$z.info.add(i) == c::COLON as u16 | 2 << 8 && is!(kind!($z, i), KEYED)) {
        $z.role.add(i).cast::<u16>().write_unaligned(KEY as u16 | (ANNOT as u16) << 8);
        at!($z.top, LOW, i + 1);
        $z.tab = T_TMEM.as_ptr();
        $z.p = i + 1;
        from_token!($z, i + 2);
        to_type!($z)
    }
    // Nothing waits for its end.
    at!($z.top, LOW, pos!($z.fp));
    $z.tab = T_TMEM.as_ptr();
    next!($z, *$z.tab.add($z.c + S))
}}; }

/// The member ends with the line, or `}` ends the last one.
macro_rules! member_line { ($z:ident, $i:expr) => {{
    let i = $i;
    if !(*$z.s()).last_in_line(i) {
        bad!($z, i)
    }
    $z.p = i;
    settle!($z);
    $z.p = i - 1;
    from_token!($z, i);
    type_member!($z)
}}; }

/// `var a: T`
macro_rules! declarator_typed { ($z:ident) => {{
    let i = $z.p + 1;
    if *$z.info.add(i) == COLON_BEHIND && role!($z, i) == REF && (*$z.s()).ts {
        role!($z, i) = BIND;
        annotation!($z, T_TDECL, i + 1)
    }
}}; }

/// The body of a class whose brace is token `$open`, on a frame of its own: `fp` is its last entry, and one more is always there.
macro_rules! class_body { ($z:ident, $level:expr, $open:expr) => {{
    let (open, t) = ($open, $z.top);
    role!($z, open) = CLASS_BODY;
    *t.add(1) = $z.up as u64;
    *t.add(2) = $z.fp as u64;
    *t.add(3) = $z.tab as u64;
    at!(t.add(4), (*$z.s()).ctx, $z.p);
    at!(t.add(5), $level, open);
    $z.fp = t.add(5);
    $z.p = open;
    from_token!($z, open + 1);
    class_member!($z)
}}; }

/// `}` of a class at `p`.
macro_rules! class_end { ($z:ident) => {{
    let t = $z.fp;
    let open = pos!(t);
    let i = $z.p + 1;
    put!($z, open, $z.p);
    put!($z, $z.p, open);
    put!($z, pos!(t.sub(1)), i);
    $z.top = t.sub(5);
    if lv!(t) == L_CLASS_D {
        next_statement!($z, i)
    }
    $z.tab = *t.sub(2) as *const F;
    $z.fp = *t.sub(3) as *mut u64;
    $z.up = *t.sub(4) as *const F;
    after!($z)
}}; }

/// A method of a class: its key is in front of the parenthesis at `p`.
macro_rules! method { ($z:ident, $bits:expr) => {{
    let i = $z.p - 1;
    role!($z, i) = KEY;
    frame!($z, L_METHOD, $bits, i, i);
    params!($z, i + 1)
}}; }

/// `: T` of a field, with `p` at the colon.
macro_rules! field_type { ($z:ident) => {{
    role!($z, $z.p) = ANNOT;
    at!($z.top, LOW, $z.p);
    $z.tab = T_FIELD.as_ptr();
    to_type!($z)
}}; }

/// `= a` of a field, with `p` at the `=`.
macro_rules! field_value { ($z:ident) => {{
    role!($z, $z.p) = FIELD;
    $z.top = $z.fp.add(1);
    at!($z.top, LOW, $z.p);
    (*$z.s()).ctx = ANY;
    $z.tab = T_FVALUE.as_ptr();
    operand!($z)
}}; }

/// The field ends with the line in front of token `$i`.
macro_rules! field_line { ($z:ident, $i:expr) => {{
    let i = $i;
    if kind!($z, i) == Eof || !(*$z.s()).last_in_line(i) {
        bad!($z, i)
    }
    $z.p = i;
    settle!($z);
    $z.p = i - 1;
    from_token!($z, i);
    class_member!($z)
}}; }

/// `<` at `p` opens type parameters; the table at hand knows what follows them.
macro_rules! tparams { ($z:ident) => {{
    role!($z, $z.p) = TPARAMS;
    let e = (*$z.s()).names($z.p, BIND, Gt);
    if likely(e != 0) {
        role!($z, e) = CLOSE;
        from_token!($z, e + 1);
        after!($z)
    }
    open!($z, T_TPARAM, $z.p);
    operand!($z)
}}; }

/// The same for a function whose frame is there. Types belong to the code around it.
macro_rules! function_tparams { ($z:ident) => {{
    (*$z.s()).ctx = lv!($z.top.sub(1));
    $z.tab = T_FN_HEAD.as_ptr();
    tparams!($z)
}}; }

macro_rules! tparam_name { ($z:ident) => {{
    if unlikely(role!($z, $z.p - 1) != REF) {
        go!($z, tparam_rare)
    }
    role!($z, $z.p - 1) = BIND;
}}; }

/// `(` of a signature at `p`.
macro_rules! signature_params { ($z:ident) => {{
    $z.tab = T_MTAIL.as_ptr();
    let e = (*$z.s()).plain_params($z.p);
    if likely(e != 0) {
        from_token!($z, e + 1);
        after!($z)
    }
    open!($z, T_PARAMS, $z.p);
    param!($z)
}}; }

/// `from "a";` at token `$i`, the end of the import or export at `p`.
macro_rules! from_source { ($z:ident, $i:expr) => {{
    let i = $i;
    let mut e = i + 3;
    if likely(kind!($z, i + 1) == String && kind!($z, i + 2) == Semi) {
        $z.role.add(i).cast::<u16>().write_unaligned(FROM as u16 | (SOURCE as u16) << 8);
    } else {
        role!($z, i) = FROM;
        e = call!($z, source(i + 1));
    }
    put!($z, $z.p, e);
    from_token!($z, e);
    next_statement!($z, e)
}}; }

/// `{` at token `$i` with an expression in it, which is over at once if that is a simple operand: then `$i` is what follows.
macro_rules! container { ($z:ident, $i:ident, $tab:expr) => {{
    let open = $i;
    role!($z, open) = JSX_EXPR;
    let w = *$z.info.add(open + 1);
    if likely(w as u8 == c::RC) {
        let e = open + (w >> 8) as usize;
        put!($z, open, e);
        put!($z, e, open);
        $i = e + 1;
    } else {
        $z.p = open;
        from_token!($z, open + 1);
        open!($z, $tab, open);
        operand!($z)
    }
}}; }

/// What stands behind the `=` of an attribute, from token `$i` on.
macro_rules! attribute_value { ($z:ident, $i:ident) => {
    match kind!($z, $i) {
        String | StringCooked => $i += 1,
        LBrace if !matches!(kind!($z, $i + 1), RBrace | Ellipsis) => container!($z, $i, T_ATTR_VALUE),
        JsxLt => {
            $z.p = $i;
            go!($z, jsx)
        }
        _ => bad!($z, $i),
    }
}; }

/// Attributes from token `$i` on.
macro_rules! attributes { ($z:ident, $i:expr) => {{
    let mut i = $i;
    $z.tab = T_ATTR.as_ptr();
    loop {
        let k = kind!($z, i);
        if is!(k, NAMED) {
            role!($z, i) = JSX_ATTR;
            i += 1;
            if unlikely(kind!($z, i) == Colon) {
                i = call!($z, jsx_name(i - 1, JSX_ATTR));
            }
            if likely(kind!($z, i) == Eq) {
                role!($z, i) = JSX_EQ;
                i += 1;
                attribute_value!($z, i)
            }
        } else if k == Gt {
            role!($z, i) = JSX_GT;
            children!($z, i + 1)
        } else if k == Slash {
            role!($z, i) = JSX_SLASH;
            if kind!($z, i + 1) != JsxTagEnd {
                bad!($z, i + 1)
            }
            $z.p = i + 1;
            go!($z, jsx_end)
        } else if k == LBrace && kind!($z, i + 1) == Ellipsis {
            role!($z, i) = JSX_EXPR;
            $z.p = i;
            from_token!($z, i + 1);
            open!($z, T_ATTR_VALUE, i);
            operand!($z)
        } else {
            bad!($z, i)
        }
    }
}}; }

/// Children from token `$i` on.
macro_rules! children { ($z:ident, $i:expr) => {{
    let mut i = $i;
    $z.tab = T_CHILD.as_ptr();
    loop {
        let mut k = kind!($z, i);
        if k == JsxText {
            role!($z, i) = JSX_TEXT;
            i += 1;
            k = kind!($z, i);
        }
        if k == JsxLt {
            if kind!($z, i + 1) != Slash {
                $z.p = i;
                go!($z, jsx)
            }
            role!($z, i) = JSX_CLOSE_LT;
            role!($z, i + 1) = JSX_SLASH;
            i += 2;
            if kind!($z, i) != JsxTagEnd {
                if likely(kind!($z, i + 1) == JsxTagEnd && is!(kind!($z, i), NAMED)) {
                    role!($z, i) = JSX_NAME;
                    i += 1;
                } else {
                    i = call!($z, jsx_name(i, JSX_NAME));
                    if kind!($z, i) != JsxTagEnd {
                        bad!($z, i)
                    }
                }
            }
            $z.p = i;
            go!($z, jsx_end)
        }
        if k == LBrace {
            if kind!($z, i + 1) == RBrace {
                role!($z, i) = JSX_EXPR;
                put!($z, i, i + 1);
                put!($z, i + 1, i);
                i += 2;
            } else {
                container!($z, i, T_CHILD_VALUE)
            }
        } else if k != JsxText {
            bad!($z, i)
        }
    }
}}; }
