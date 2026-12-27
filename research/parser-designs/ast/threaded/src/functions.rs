// Functions, members of objects and classes: steps of engine.rs.
//
// A function is one piece of memory: the node, then its parameters, then its body, then the parameters themselves if all of them are plain names.

const FUNCTION: usize = 96;
const PARAMETERS: usize = 48;
const PARAMETER: usize = 72;
const BODY_: usize = 64;

const _: () = assert!(
    std::mem::offset_of!(Function, r#type) == 88 && std::mem::offset_of!(Function, generator) == 89 && std::mem::offset_of!(Function, r#async) == 90
        && std::mem::offset_of!(Function, declare) == 91 && std::mem::offset_of!(Function, pure) == 92 && std::mem::offset_of!(Function, pife) == 93
        && size_of::<Function>() == FUNCTION && size_of::<FormalParameters>() == PARAMETERS && size_of::<FormalParameter>() == PARAMETER
        && size_of::<FunctionBody>() == BODY_
);

/// `function` with a name and plain parameters is written at once.
step!(function<const DECL: bool>, z => {
    let i = z.p + 1;
    if likely(info!(z, i) == c::LP as u16 | 2 << 8 && *val!(z, i) as u8 == t::IDENT) {
        let f = new!(z, FUNCTION + PARAMETERS + BODY_);
        copy32(node(*val!(z, i)), f.add(16));
        function_node!(z, f, from!(z, z.p), id(z.p, 2), if DECL { FunctionType::FunctionDeclaration } else { FunctionType::FunctionExpression }, 0, 0);
        function_open!(z, f, i + 1, 0)
    }
    if !DECL && z.c as u8 == c::LP | SELF {
        let f = new!(z, FUNCTION + PARAMETERS + BODY_);
        w64(f, 32, 0);
        function_node!(z, f, from!(z, z.p), id(z.p, 2), FunctionType::FunctionExpression, 0, 0);
        function_open!(z, f, i, 0)
    }
    go!(z, function_rare::<DECL, false>)
});
/// Generators, `async`, words as names, type parameters.
step!(function_rare<const DECL: bool, const ASYNC: bool>, z => {
    let s = z.s();
    let first = z.p;
    let mut i = z.p + 1 + ASYNC as usize;
    let star = kind!(z, i) == Star;
    i += star as usize;
    let inside = if star { YIELD_CTX } else { 0 } | if ASYNC { AWAIT_CTX } else { 0 };
    let f = new!(z, FUNCTION + PARAMETERS + BODY_);
    w64(f, 32, 0);
    let k = kind!(z, i);
    if is!(k, IDENT) {
        // The name of an expression belongs to the inside, that of a declaration to the code around.
        if !is_name(k, if DECL { (*s).ctx } else { inside | ANY }) {
            bad!(z, i)
        }
        copy32(node(*val!(z, i)), f.add(16));
        i += 1;
    } else if DECL && (*s).nameless != first {
        bad!(z, i)
    }
    function_node!(z, f, from!(z, first), id(first, 2), if DECL { FunctionType::FunctionDeclaration } else { FunctionType::FunctionExpression }, star as u32 | (ASYNC as u32) << 8, 0);
    if unlikely(kind!(z, i) == Lt) && (*s).ts {
        let ctx = (*s).ctx;
        i = call!(z, type_parameters(f.add(48), i, ctx, CONST_ALLOWED));
    }
    if kind!(z, i) != LParen {
        bad!(z, i)
    }
    function_open!(z, f, i, inside)
});
/// A function where a declaration cannot stand, but Annex B allows this one.
step!(function_alone, z => {
    if kind!(z, z.p + 1) == Star {
        bad!(z, z.p)
    }
    go!(z, function::<true>)
});
/// `)` of the parameters is `p`, and the body does not follow: a return type, or no body at all.
step!(function_tail, z => {
    let s = z.s();
    let mut i = z.p + 1;
    if !(*s).ts {
        bad!(z, i)
    }
    if kind!(z, i) == Colon {
        // Types belong to the code around the function.
        let ctx = *z.fp.sub(3) as u32;
        let f = (*s).function_of(z.fp);
        i = call!(z, return_type(f.add(72), i, ctx));
        if likely(kind!(z, i) == LBrace) {
            body!(z, i)
        }
        z.p = i - 1;
    }
    go!(z, no_body)
});
step!(function_end<const END: u8>, z => {
    let v = body_end!(z);
    if END == t::B_DECL {
        deliver!(z, v, z.p + 1)
    }
    *val!(z, z.p) = v;
    if END == t::B_EXPR {
        after!(z)
    }
    whole!(z, z.p + 1)
});

// ------------------------------------------------------------------------------------------ arrow functions

/// `a =>`
step!(arrow_name, z => {
    let v = *val!(z, z.p - 1);
    if lv!(z.top) >= INFIX || v as u8 != t::IDENT {
        bad!(z, z.p)
    }
    // The function, its parameters, the one that it has and perhaps a body
    let a = new!(z, 64 + PARAMETERS + PARAMETER);
    let f = a.add(64);
    let i = z.p - 1;
    let span = *z.spans.add(i);
    w64(f, 0, span);
    w64(f, 8, id(z.p, 3) as u64 | (FormalParameterKind::ArrowFormalParameters as u64) << 32);
    w64(f, 16, f as u64 + PARAMETERS as u64);
    w64(f, 24, 1 | 1 << 32);
    w64(f, 32, (*z.s()).arena);
    w64(f, 40, 0);
    parameter(f.add(PARAMETERS), span, id(i, 3), v >> 16, (*z.s()).arena);
    arrow_node!(z, a, span as u32, f, 0);
    arrow!(z, a, 0)
});
const _: () = assert!(std::mem::offset_of!(ArrowFunctionExpression, r#async) == 56 && std::mem::offset_of!(ArrowFunctionExpression, body) == 40);
/// `(a, b) =>`: the value in front of `p` are the parameters.
step!(arrow_group, z => {
    let v = *val!(z, z.p - 1);
    if lv!(z.top) >= INFIX || v as u8 != t::PARAMS {
        // A name like `let`
        if v as u8 == t::IDENT {
            go!(z, arrow_name)
        }
        if v as u8 == t::PAREN && lv!(z.top) < INFIX {
            // It did not look like parameters.
            read_again!(z, node(v))
        }
        bad!(z, z.p)
    }
    let a = new!(z, 64);
    arrow_node!(z, a, start(v), node(v), 0);
    arrow!(z, a, 0)
});
/// The same behind type parameters, `async` or a return type, which `Core` has.
step!(arrow_typed, z => {
    let s = z.s();
    let a = new!(z, 64);
    let is_async = (*s).arrow_async;
    arrow_node!(z, a, (*s).arrow_start, node(*val!(z, z.p - 1)), is_async as u64);
    w64(a, 16, (*s).arrow_types);
    w64(a, 32, (*s).arrow_returns);
    if is_async {
        arrow!(z, a, AWAIT_CTX)
    }
    arrow!(z, a, 0)
});
/// An arrow function whose body is an expression in another context than the code around it.
step!(arrow_apart, z => {
    let s = z.s();
    let no_in = place(z.tab, z.fp) & IN == 0;
    push!(z, (*s).ctx as u64);
    open!(z, T_APART, *val!(z, z.p));
    if no_in {
        z.tab = T_APART_NO_IN.as_ptr();
    }
    (*s).ctx = ANY | (*s).inside;
    operand!(z)
});
step!(apart_end<const BEHIND: bool>, z => {
    let mut i = z.p;
    if BEHIND {
        i = behind!(z);
    }
    let mut v: *const u64 = val!(z, i - 1);
    settle!(z, v, i - 1);
    let a = *z.fp;
    put(v, node(a).add(40));
    w32(node(a), 4, end!(z, i - 1));
    shut!(z);
    (*z.s()).ctx = *z.top as u32;
    z.top = z.top.sub(1);
    replace!(z, i - 1, a);
    whole!(z, i)
});
step!(apart_relation, z => {
    if kind!(z, z.p) == KwIn {
        go!(z, apart_end::<false>)
    }
    go!(z, infix::<REL, { t::BINARY }>)
});

// ------------------------------------------------------------------------------------------ async

step!(async_, z => {
    let s = z.s();
    let i = z.p + 1;
    let k = kind!(z, i);
    if likely((k == LParen || k == KwFunction || k == Lt && (*s).ts || *val!(z, i) as u8 == t::IDENT) && (*s).goes_on(i)) {
        if matches!(k, LParen | Lt) {
            if free!(z) {
                let ctx = ctx!(z);
                let i = if k == Lt { call!(z, generic_arrow(i, z.p, ctx)) } else { call!(z, async_params(i, ctx)) };
                if i != 0 {
                    arrow_there!(z, i)
                }
            }
        } else if k == KwFunction {
            go!(z, function_rare::<false, true>)
        } else if kind!(z, i + 1) == Arrow {
            unmark!(z);
            if lv!(z.top) >= INFIX || !is_name(k, AWAIT_CTX | ANY) {
                bad!(z, z.p)
            }
            let f = new!(z, PARAMETERS + PARAMETER);
            let span = *z.spans.add(i);
            w64(f, 0, span);
            w64(f, 8, id(i + 1, 3) as u64 | (FormalParameterKind::ArrowFormalParameters as u64) << 32);
            w64(f, 16, f as u64 + PARAMETERS as u64);
            w64(f, 24, 1 | 1 << 32);
            w64(f, 32, (*s).arena);
            w64(f, 40, 0);
            parameter(f.add(PARAMETERS), span, id(i, 3), *val!(z, i) >> 16, (*s).arena);
            let start = from!(z, z.p);
            event_at!(z, i + 1);
            let a = new!(z, 64);
            arrow_node!(z, a, start, f, 1);
            arrow!(z, a, AWAIT_CTX)
        }
    }
    // A name
    after!(z)
});
/// `async` at the start of a statement.
step!(async_statement, z => {
    let k = kind!(z, z.p + 1);
    if k == KwFunction && (*z.s()).goes_on(z.p + 1) {
        if z.tab != T_STMT.as_ptr() {
            bad!(z, z.p)
        }
        go!(z, function_rare::<true, true>)
    }
    if k == Colon {
        go!(z, label_word)
    }
    go!(z, async_)
});

// ------------------------------------------------------------------------------------------ members of an object

step!(object, z => {
    let e = new!(z, 40);
    w64(e, 0, from!(z, z.p) as u64);
    w64(e, 8, id(z.p, 2) as u64);
    open!(z, T_OBJ, entry(e, 0, t::OBJECT));
    member!(z)
});
step!(comma_object, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    element!(z, v);
    member!(z)
});
/// `a,`
step!(short_comma, z => {
    let m = shorthand!(z, z.p - 1);
    push!(z, m);
    member!(z)
});
/// `a }`
step!(short_close, z => {
    let m = shorthand!(z, z.p - 1);
    push!(z, m);
    go!(z, object_end)
});
step!(object_end, z => {
    let f = ahead!(z, C, (*z.fp.sub(1) as *const F));
    list_end!(z, 16);
    then!(z, f)
});
/// `}` behind `{`, a comma or a value
step!(object_close, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    element!(z, v);
    go!(z, object_end)
});
step!(object_empty, z => {
    if unlikely(!matches!(kind!(z, z.p - 1), Comma | LBrace) || lv!(z.top) != 0) {
        bad!(z, z.p)
    }
    go!(z, object_end)
});
/// `a(`
step!(object_call, z => {
    let i = z.p - 1;
    let v = *val!(z, i);
    let tag = *KEY.as_ptr().add(v as u8 as usize);
    if unlikely(tag == 0 || kind!(z, z.p) == Lt) {
        go!(z, member_rare::<true>)
    }
    object_method!(z, v, tag, start(v), ObjectMethodKind::Method, 0, 0, z.p, 0, from!(z, z.p))
});
/// The end of a method, which is that of the function in it as well.
step!(method_end, z => {
    let v = body_end!(z);
    fits!(z, *node(v).add(32).cast::<*mut u8>(), *node(v).add(12), ObjectMethodKind);
    w32(node(v), 4, end!(z, z.p));
    *val!(z, z.p) = v;
    whole!(z, z.p + 1)
});
step!(member_end, z => {
    let v = body_end!(z);
    fits!(z, *node(v).add(56).cast::<*mut u8>(), *node(v).add(13), MethodDefinitionKind);
    w32(node(v), 4, end!(z, z.p));
    push!(z, v);
    class_member!(z)
});
step!(object_computed, z => {
    if likely(z.c == c::RB as usize) {
        *val!(z, z.q) = *val!(z, z.q - 1);
        let first = z.p;
        z.p = z.q;
        (*z.s()).first = first;
        go!(z, computed_end)
    }
    (*z.s()).first = z.p;
    // Not an entry that waits for anything, whatever the number of the token is
    open!(z, T_KEY, (z.p as u64) << 16);
    operand!(z)
});
step!(computed_close, z => {
    let mut v: *const u64 = val!(z, z.p - 1);
    settle!(z, v);
    *val!(z, z.p) = *v;
    (*z.s()).first = (*z.fp >> 16) as usize;
    shut!(z);
    go!(z, computed_end)
});
/// Behind the bracket at `p`, whose value is the key.
step!(computed_end, z => {
    let i = z.p + 1;
    let v = *val!(z, z.p);
    let start = from!(z, (*z.s()).first);
    if likely(kind!(z, i) == Colon) {
        let m = new!(z, 48);
        w64(m, 0, start as u64);
        w64(m, 8, id(i, 2) as u64);
        put_as(v, m.add(16), v as u8);
        push!(z, entry(m, LOW, t::PROPERTY));
        from_token!(z, i + 1);
        operand!(z)
    }
    if kind!(z, i) == LParen {
        object_method!(z, v, v as u8, start, ObjectMethodKind::Method, 0, 0, i, 0, from!(z, i))
    }
    if kind!(z, i) == Lt && (*z.s()).ts {
        let s = z.s();
        let from = from!(z, i);
        let i = call!(z, type_parameters((&raw mut (*s).slot).cast(), i, (*s).ctx | IN, CONST_ALLOWED));
        if kind!(z, i) == LParen {
            object_method!(z, v, v as u8, start, ObjectMethodKind::Method, 0, 0, i, (*s).slot, from)
        }
        bad!(z, i)
    }
    bad!(z, i)
});
/// A keyword as a key, or something rare.
step!(object_word, z => {
    let i = z.p + 1;
    if is!(kind!(z, z.p), NAMED) && kind!(z, i) == Colon {
        let key = new!(z, 32);
        let key = (*z.s()).name(z.p, key);
        let m = new!(z, 48);
        w64(m, 0, start(key) as u64);
        w64(m, 8, id(i, 2) as u64);
        put_as(key, m.add(16), t::KEY);
        push!(z, entry(m, LOW, t::PROPERTY));
        from_token!(z, i + 1);
        operand!(z)
    }
    go!(z, member_rare::<false>)
});
/// `get a(`, `async a(`, `*a(`, words as names of methods, `a = 1`. Modifiers are read here, bodies in steps.
step!(member_rare<const LEAF: bool>, z => {
    let s = z.s();
    let first = if LEAF { (*s).before(z.p) } else { z.p };
    let mut i = first;
    let (mut flags, mut inside, mut kind) = (0u32, 0, ObjectMethodKind::Method as u8);
    // A word is a modifier if the name of a member follows.
    let goes_on = |i: usize| is!(kind!(z, i), KEYED) || kind!(z, i) == LBracket;
    if kind!(z, i) == KwAsync && (goes_on(i + 1) || kind!(z, i + 1) == Star) && (*s).goes_on(i + 1) {
        flags = 1 << 8;
        inside = AWAIT_CTX;
        i += 1;
    } else if kind!(z, i) == Ident && goes_on(i + 1) {
        if (*s).is_text(i, b"get") {
            kind = ObjectMethodKind::Get as u8;
        } else if (*s).is_text(i, b"set") {
            kind = ObjectMethodKind::Set as u8;
        } else {
            bad!(z, i + 1)
        }
        i += 1;
    }
    if kind!(z, i) == Star && kind == ObjectMethodKind::Method as u8 {
        flags |= 1;
        inside |= YIELD_CTX;
        i += 1;
    }
    let ctx = (*s).ctx | IN;
    let k = kind!(z, i);
    if i == first && *val!(z, i) as u8 == t::IDENT && matches!(kind!(z, i + 1), Eq | Comma | RBrace) {
        // A word that is a name here
        if !is_name(k, (*s).ctx) {
            bad!(z, i)
        }
        event_at!(z, i + 1);
        match kind!(z, i + 1) {
            Eq => go!(z, short_default),
            Comma => go!(z, short_comma),
            _ => go!(z, short_close),
        }
    }
    let mut tag;
    if k == LBracket {
        i = call!(z, computed_key(i, ctx));
        tag = *val!(z, i - 1) as u8;
    } else if is!(k, KEYED) {
        tag = *KEY.as_ptr().add(*val!(z, i) as u8 as usize);
        if tag == 0 {
            let name = new!(z, 32);
            replace!(z, i, (*s).name(i, name));
            tag = t::KEY;
        }
        i += 1;
    } else {
        bad!(z, i)
    }
    let key = *val!(z, i - 1);
    let start = from!(z, first);
    if kind!(z, i) == Colon && i == first + 1 {
        let m = new!(z, 48);
        w64(m, 0, start as u64);
        w64(m, 8, id(i, 2) as u64);
        put_as(key, m.add(16), tag);
        push!(z, entry(m, LOW, t::PROPERTY));
        from_token!(z, i + 1);
        operand!(z)
    }
    let mut types = 0;
    // The function starts with its type parameters.
    let from = from!(z, i);
    if unlikely(kind!(z, i) == Lt && (*s).ts) {
        i = call!(z, type_parameters((&raw mut (*s).slot).cast(), i, ctx, CONST_ALLOWED));
        types = (*s).slot;
    }
    if kind!(z, i) != LParen {
        bad!(z, i)
    }
    object_method!(z, key, tag, start, kind, flags, inside, i, types, from)
});
/// `a = 1`, which only a pattern may have. It is a property with an assignment as its value until then.
step!(short_default, z => {
    let i = z.p - 1;
    let v = *val!(z, i);
    let m = new!(z, 48 + 32 + 48);
    let (name, e) = (m.add(48), m.add(80));
    copy32(node(v), name);
    w64(name, 8, id(i, 1) as u64);
    w64(m, 0, from!(z, i) as u64);
    w64(m, 8, id(i, 2) as u64 | 1 << 32);
    put_as(entry(name, 0, 0), m.add(16), t::KEY);
    put_as(entry(e, 0, 0), m.add(32), t::ASSIGN);
    w64(e, 0, from!(z, i) as u64);
    w64(e, 8, id(z.p, 2) as u64 | (AssignmentOperator::Assign as u64) << 32);
    put_as(v, e.add(16), t::TO_IDENT);
    (*z.s()).covers += 1;
    (*z.s()).cover = z.p;
    push!(z, entry(m, LOW, t::PROPERTY));
    // What stands in the property already is the assignment.
    push!(z, entry(e, LOW, t::ASSIGN));
    from_token!(z, z.p + 1);
    operand!(z)
});

// ------------------------------------------------------------------------------------------ classes

/// `class` where a declaration can stand.
step!(class_decl, z => {
    let ctx = statement_ctx!(z);
    // What that takes first
    let e = z.bump.sub(CLASS_SIZE);
    let i = call!(z, class_head(z.p, ctx, true));
    *val!(z, i) = entry(e, 0, t::S_CLASS);
    z.p = i;
    go!(z, class_open)
});
step!(class_expr, z => {
    let ctx = ctx!(z);
    // What that takes first
    let e = z.bump.sub(CLASS_SIZE);
    let i = call!(z, class_head(z.p, ctx, false));
    *val!(z, i) = entry(e, 0, t::CLASS);
    z.p = i;
    go!(z, class_open)
});
/// The head of the class is read, its body starts at `p`, where the value is the class.
step!(class_open, z => {
    if kind!(z, z.p) != LBrace {
        bad!(z, z.p)
    }
    let v = *val!(z, z.p);
    let b = new!(z, 40);
    w64(b, 0, from!(z, z.p) as u64);
    w64(b, 8, id(z.p, 2) as u64);
    w64(node(v), 128, b as u64);
    let t = z.top;
    *t.add(1) = z.fp as u64;
    *t.add(2) = z.tab as u64;
    *t.add(3) = v;
    *t.add(4) = entry(b, 0, t::B_CLASS);
    z.top = t.add(4);
    z.fp = z.top;
    from_token!(z, z.p + 1);
    class_member!(z)
});
step!(class_end, z => {
    if lv!(z.top) != 0 {
        bad!(z, z.p)
    }
    let b = node(*z.fp);
    list!(z, z.fp, b.add(16));
    let end = end!(z, z.p);
    w32(b, 4, end);
    let t = z.fp;
    let v = *t.sub(1);
    w32(node(v), 4, end);
    z.tab = *t.sub(2) as *const F;
    z.fp = *t.sub(3) as *mut u64;
    z.top = t.sub(4);
    if v as u8 == t::S_CLASS {
        deliver!(z, v, z.p + 1)
    }
    *val!(z, z.p) = v;
    after!(z)
});
step!(class_empty, z => { class_member!(z) });
/// `a(`
step!(class_call, z => {
    let i = z.p - 1;
    let (key, tag) = class_key!(z, i);
    if unlikely(tag == 0 || kind!(z, z.p) == Lt) {
        go!(z, class_rare::<true>)
    }
    let kind = (*z.s()).method_kind(i);
    class_method!(z, key, tag, from!(z, i), (kind as u32) << 8, z.p)
});
/// `#a`, and decorators.
step!(class_private, z => {
    if unlikely(!is_private(kind!(z, z.p))) || z.c as u8 & SELF == 0 {
        go!(z, class_rare::<false>)
    }
    let x = z.c - SELF as usize;
    z.p = z.q;
    from_token!(z, z.p + 1);
    go!(z, (*z.tab.add(S + x)).0)
});
/// Any other member, from its first token on: all modifiers and the key are read here, a body or value in steps.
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
    let ctx = (*s).ctx | IN;
    let i = call!(z, class_member(i, ctx));
    let m = &(*s).member;
    match m.what {
        What::Done => {
            push!(z, m.value);
            z.p = i - 1;
            from_token!(z, i);
            class_member!(z)
        }
        What::Method => {
            // Everything but the parameters and the body is written.
            let f = m.function;
            frame!(z, m.value, f, m.inside, f.add(FUNCTION + PARAMETERS), t::B_MEMBER);
            params!(z, f.add(FUNCTION), i, FormalParameterKind::UniqueFormalParameters)
        }
        What::Static => {
            // `static {`
            let t = z.top;
            *t.add(1) = z.fp as u64;
            *t.add(2) = (*s).ctx as u64;
            *t.add(3) = entry(node(m.value), 0, t::B_STATIC);
            z.top = t.add(3);
            z.fp = z.top;
            (*s).ctx = ANY | AWAIT_CTX;
            z.p = i;
            from_token!(z, i + 1);
            statement!(z)
        }
        What::Value => {
            // `a =` with `i` at the sign
            push!(z, (*s).ctx as u64);
            push!(z, entry(node(m.value), LOW, m.value as u8));
            (*s).ctx = ANY;
            z.tab = T_FIELD.as_ptr();
            z.p = i;
            from_token!(z, i + 1);
            operand!(z)
        }
    }
});
step!(field_semicolon, z => {
    field_end!(z, z.p, end!(z, z.p));
    class_member!(z)
});
step!(field_close, z => {
    field_end!(z, z.p, end!(z, z.p - 1));
    go!(z, class_end)
});
step!(field_line<const BEHIND: bool>, z => {
    let mut i = z.p;
    if BEHIND {
        i = behind!(z);
    }
    if !(*z.s()).last_in_line(i) {
        bad!(z, i)
    }
    field_end!(z, i, end!(z, i - 1));
    z.p = i - 1;
    from_token!(z, i);
    class_member!(z)
});
step!(static_end, z => {
    let e = *z.fp;
    list!(z, z.fp, node(e).add(16));
    w32(node(e), 4, end!(z, z.p));
    let t = z.fp;
    (*z.s()).ctx = *t.sub(1) as u32;
    z.fp = *t.sub(2) as *mut u64;
    z.top = t.sub(3);
    push!(z, entry(node(e), 0, tag!(ClassElement::StaticBlock)));
    class_member!(z)
});
