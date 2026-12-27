// What several steps have in common, by the file that needs it: macros of engine.rs.

// ------------------------------------------------------------------------------------------ expressions
/// The names behind the dot at `p` are members of something that took several steps: the leaf pass has made their nodes, but knew neither the object nor
/// where it starts.
macro_rules! attach { ($z:ident) => {{
    let v = val!($z, $z.p - 1);
    let from = start(*v);
    let first = node(*val!($z, $z.p + 1));
    put(v, first.add(16));
    w32(first, 0, from);
    let mut i = $z.p + 3;
    while unlikely(i < $z.q) {
        w32(node(*val!($z, i)), 0, from);
        i += 2;
    }
}}; }
macro_rules! list_end { ($z:ident, $at:expr) => {{
    let e = *$z.fp;
    list!($z, $z.fp, node(e).add($at));
    w32(node(e), 4, end!($z, $z.p));
    *val!($z, $z.p) = e;
    shut!($z);
}}; }
/// The group `$e` is read once more as the parameters that it is. Those of its parentheses that turned out to be parameters, too, are known already, so that
/// functions in functions do not double the work each time.
macro_rules! read_again { ($z:ident, $e:expr) => {{
    let (s, e): (*mut Core, *mut u8) = ($z.s(), $e);
    let open = (*s).token(e);
    (*s).covers = *e.add(12).cast::<u32>();
    (*s).restore(open);
    (*s).known(open);
    $z.bump = e.add(GROUP_SIZE);
    $z.p = open;
    go!($z, arrow_params)
}}; }
/// No operator waits for the operand that starts here, so that it can be an arrow function. A comment in front of it does not count.
macro_rules! free { ($z:ident) => { lv!($z.top) < INFIX && ($z.tab != T_PURE.as_ptr() || lv!($z.fp.sub(3)) < INFIX) }; }
/// What a chain is, by the tag of the expression in it.
macro_rules! chain_tag { ($v:expr, $else:expr) => {
    match $v as u8 {
        t::CALL => t::CHAIN_CALL,
        t::NONNULL => t::CHAIN_NONNULL,
        x if x.wrapping_sub(t::COMPUTED) <= t::PRIVATE - t::COMPUTED => x,
        _ => $else,
    }
}; }
/// The operand of `++` or behind a comment ended in front of token `$i`. Between the start of that and the operand there can only be types: `++<any>a`.
macro_rules! asserted { ($z:ident, $i:expr) => {
    if unlikely($z.top != $z.fp) {
        let i = $i;
        let mut v: *const u64 = val!($z, i - 1);
        let end = end!($z, i - 1);
        while $z.top != $z.fp {
            if *$z.top as u8 != TS_ASSERTION {
                bad!($z, i)
            }
            give!($z, v, end);
        }
        replace!($z, i - 1, *v & !LEVEL);
    }
}; }
/// The comment `/* @__PURE__ */` has nothing to say about arrow functions: the place of what it could belong to ends here.
macro_rules! unmark { ($z:ident) => {
    if unlikely($z.tab == T_PURE.as_ptr()) {
        shut!($z);
    }
}; }
// ------------------------------------------------------------------------------------------ statements
/// If there are comments `/* @__NO_SIDE_EFFECTS__ */` in front of token `$i`, somebody has to look at the statement that starts there when it is complete.
macro_rules! hint { ($z:ident, $i:expr) => {{
    let (i, s) = ($i, $z.s());
    if unlikely((*s).marked) && (*(*s).marks).no_side_effects(i).is_some() {
        push!($z, entry(i as *const u8, PART, W_HINT));
    }
}}; }
/// The elements behind the entry `$t`, `$size` bytes each, as a vector at `$to`, which holds them itself and no pointers. A single one stays where it is.
macro_rules! gathered { ($z:ident, $t:expr, $size:literal, $to:expr) => {{
    let (t, to): (*mut u64, *mut u8) = ($t, $to);
    let n = $z.top.offset_from_unsigned(t);
    let mut items = node(*t.add(1));
    if n > 1 {
        items = new!($z, $size * n);
        gather::<$size>(t.add(1), n, items);
    }
    w64(to, 0, items as u64);
    w64(to, 8, n as u64 | (n as u64) << 32);
    w64(to, 16, (*$z.s()).arena);
}}; }
/// The end of a statement whose last value lies in front of token `$i`. Its text goes up to `$end`, the next statement starts at token `$next`, for which the
/// event at hand is set.
macro_rules! finish { ($z:ident, $i:expr, $end:expr, $id:expr, $next:expr) => {{
    let f = ahead!($z, S, T_STMT.as_ptr());
    let (i, end) = ($i, $end);
    let mut v: *const u64 = val!($z, i - 1);
    settle!($z, v, i - 1);
    let x = if KIND == PLAINLY {
        let e = new!($z, 32);
        w64(e, 0, start(*v) as u64 | (end as u64) << 32);
        w64(e, 8, $id as u64);
        put(v, e.add(16));
        entry(e, 0, t::S_EXPR)
    } else if KIND == GIVEN {
        let x = *$z.top;
        put(v, node(x).add(16));
        w32(node(x), 4, end);
        $z.top = $z.top.sub(1);
        x & !LEVEL
    } else {
        element!($z, v);
        declaration_end!($z, end)
    };
    deliver!($z, x, $next, f)
}}; }
/// The declarators behind `fp` belong to the declaration there.
macro_rules! declaration_end { ($z:ident, $end:expr) => {{
    let x = *$z.fp;
    w32(node(x), 4, $end);
    gathered!($z, $z.fp, 56, node(x).add(16));
    $z.top = $z.fp.sub(2);
    $z.fp = *$z.fp.sub(1) as *mut u64;
    x
}}; }
/// The id of an expression statement without a semicolon whose last token is `$i`. The parts of templates have taken the usual one.
macro_rules! id_at_last { ($z:ident, $i:expr) => {{
    let i = $i;
    id(i, 3) - 2 * (kind!($z, i).wrapping_sub(TemplateNoSub) <= TemplateTail - TemplateNoSub) as u32
}}; }
/// `if (`, `while (`, `with (`
macro_rules! head { ($z:ident, $size:literal, $level:expr, $tag:expr, $alone:expr, $tab:expr) => {{
    let i = $z.p + 1;
    if unlikely($z.c as u8 != c::LP | SELF) && kind!($z, i) != LParen {
        bad!($z, i)
    }
    let e = new!($z, $size);
    w64(e, 0, from!($z, $z.p) as u64);
    w64(e, 8, id($z.p, 2) as u64);
    if $level == IF_THEN {
        w64(e, 48, NONE_STATEMENT as u64);
    }
    from_token!($z, i + 1);
    if likely($z.c == c::RP as usize) {
        put(val!($z, $z.q - 1), e.add(16));
        push!($z, entry(e, $level, $tag));
        from_token!($z, $z.q + 1);
        statement!($z, $alone)
    }
    open!($z, $tab, entry(e, 0, $tag));
    operand!($z)
}}; }
/// The declaration that starts with the word at `p`, on a frame of its own.
macro_rules! declaration { ($z:ident) => {{
    let e = new!($z, 40);
    w64(e, 0, from!($z, $z.p) as u64);
    w64(e, 8, id($z.p, 2) as u64 | (*PREFIX.as_ptr().add(kind!($z, $z.p) as usize) as u64) << 32);
    let t = $z.top;
    *t.add(1) = $z.fp as u64;
    *t.add(2) = entry(e, 0, t::S_VAR);
    $z.fp = t.add(2);
    $z.top = $z.fp;
}}; }
/// The clause at hand ends in front of `p`: its statements get their place, and it is an element of the list below.
macro_rules! clause_close { ($z:ident) => {{
    let e = *$z.fp;
    let last = $z.p - 1;
    list!($z, $z.fp, node(e).add(32));
    w32(node(e), 4, end!($z, last));
    let t = $z.fp;
    $z.fp = *t.sub(1) as *mut u64;
    $z.top = t.sub(1);
    *$z.top = entry(node(e), 0, 0);
}}; }
/// The block at token `$i` is a part of the statement on top of the stack.
macro_rules! part_block { ($z:ident, $i:expr) => {{
    let i = $i;
    if unlikely(kind!($z, i) != LBrace) {
        bad!($z, i)
    }
    event_at!($z, i);
    go!($z, block_open)
}}; }
/// The same for one of TypeScript, whose statements may come next.
macro_rules! ts_delivered { ($z:ident, $i:expr) => {{
    let i = $i;
    if unlikely(i & NAMESPACE != 0) {
        event_at!($z, i & !NAMESPACE);
        go!($z, namespace_open)
    }
    delivered!($z, i)
}}; }
/// A statement that a function has read, up to token `$i`.
macro_rules! delivered { ($z:ident, $i:expr) => {{
    let i = $i;
    from_token!($z, i);
    deliver!($z, *val!($z, i - 1), i)
}}; }
// ------------------------------------------------------------------------------------------ functions
/// A getter or setter with the function at `$f` needs certain parameters. `$kind` is what sort of method this is.
macro_rules! fits { ($z:ident, $f:expr, $kind:expr, $e:ident) => {{
    let kind: u8 = $kind;
    if unlikely(kind == $e::Get as u8 || kind == $e::Set as u8) && !(*$z.s()).accessor_fits($f, kind == $e::Set as u8) {
        bad!($z, $z.p)
    }
}}; }
/// The head of an arrow function has been read up to `=>` at token `$i`, or all of the function, if only what follows it shows that it is one.
macro_rules! arrow_there { ($z:ident, $i:expr) => {{
    let i = $i;
    unmark!($z);
    if i & WHOLE != 0 {
        whole!($z, i & !WHOLE)
    }
    event_at!($z, i);
    go!($z, arrow_typed)
}}; }
/// Everything of a function that is not in front of its parameters. `$flags`: bit 0 for a generator, bit 8 for `async`.
macro_rules! function_node { ($z:ident, $f:expr, $start:expr, $id:expr, $kind:expr, $flags:expr, $types:expr) => {{
    let f: *mut u8 = $f;
    w64(f, 0, $start as u64);
    w64(f, 8, $id as u64);
    w64(f, 48, $types);
    // No `this`, no return type
    w64(f, 56, 0);
    w64(f, 64, f as u64 + FUNCTION as u64);
    w64(f, 72, 0);
    w64(f, 80, f as u64 + (FUNCTION + PARAMETERS) as u64);
    w64(f, 88, $kind as u8 as u64 | ($flags as u64) << 8);
}}; }
/// What a function needs from its parameters on: six entries. `$value` is what the code around gets, `$node` holds the function, whose end is that of the body.
macro_rules! frame { ($z:ident, $value:expr, $node:expr, $inside:expr, $body:expr, $end:expr) => {{
    let t = $z.top;
    let s = $z.s();
    *t.add(1) = $z.fp as u64;
    *t.add(2) = $z.tab as u64;
    *t.add(3) = (*s).ctx as u64;
    *t.add(4) = $value;
    *t.add(5) = $node as u64;
    *t.add(6) = entry($body, 0, $end);
    $z.top = t.add(6);
    $z.fp = $z.top;
    (*s).ctx = ANY | RETURN_CTX | $inside;
}}; }
/// `{` of a function at token `$i`, on its frame.
macro_rules! body { ($z:ident, $i:expr) => {{
    let i = $i;
    let b = node(*$z.fp);
    w64(b, 0, from!($z, i) as u64);
    w64(b, 8, id(i, 2) as u64);
    // Statements like `"use strict"` are something else at the start.
    *$z.fp.sub(3).cast::<u32>().add(1) = (kind!($z, i + 1) == String) as u32;
    from_token!($z, i + 1);
    statement!($z)
}}; }
/// The body of the function at `fp` ends with token `$i`: everything but `$z.top` and `$z.fp` is as it was in front of it. Gives what waits for it.
macro_rules! body_end { ($z:ident) => {{
    let b = node(*$z.fp);
    let t = $z.fp;
    let context = *t.sub(3);
    let mut first = t;
    let arena = (*$z.s()).arena;
    if unlikely(context >> 32 != 0) {
        let s = $z.s();
        (*s).bump = $z.bump;
        first = (*s).directives(t, $z.top, b.add(16));
        $z.bump = (*s).bump;
    } else {
        w64(b, 16, 8);
        w64(b, 24, 0);
        w64(b, 32, arena);
    }
    list!($z, first, b.add(40));
    let end = end!($z, $z.p);
    w32(b, 4, end);
    w32(*t.sub(1) as *mut u8, 4, end);
    (*$z.s()).ctx = context as u32;
    $z.tab = *t.sub(4) as *const F;
    $z.fp = *t.sub(5) as *mut u64;
    $z.top = t.sub(6);
    *t.sub(2)
}}; }
/// The node of a function is there; its parameters start at token `$open`.
macro_rules! function_open { ($z:ident, $f:expr, $open:expr, $inside:expr) => {{
    let (f, open): (*mut u8, usize) = ($f, $open);
    let (tag, body) = if DECL { (t::S_FUNCTION, t::B_DECL) } else { (t::FUNCTION, t::B_EXPR) };
    frame!($z, entry(f, 0, tag), f, $inside, f.add(FUNCTION + PARAMETERS), body);
    params!($z, f.add(FUNCTION), open, FormalParameterKind::FormalParameter)
}}; }
/// The parameters of a function whose frame is there, at token `$open`; their node is `$f`.
macro_rules! params { ($z:ident, $f:expr, $open:expr, $kind:expr) => {{
    let (f, open): (*mut u8, usize) = ($f, $open);
    let s = $z.s();
    let e = (*s).plain(open);
    if likely(e != 0) {
        $z.bump = (*s).plain_params(open, e, $kind as u32, f, $z.bump);
        if likely(kind!($z, e + 1) == LBrace) {
            body!($z, e + 1)
        }
        $z.p = e;
    } else {
        // Whether the function is only declared is known around it.
        let ctx = (*s).ctx | *$z.fp.sub(3) as u32 & AMBIENT;
        let i = call!($z, parameters(f, open, $kind as u32, ctx));
        w64(f.sub(40), 0, (*s).this);
        if likely(kind!($z, i) == LBrace) {
            body!($z, i)
        }
        $z.p = i - 1;
    }
    go!($z, function_tail)
}}; }
macro_rules! arrow_node { ($z:ident, $a:expr, $start:expr, $f:expr, $flags:expr) => {{
    let a: *mut u8 = $a;
    let start: u32 = $start;
    w64(a, 0, start as u64);
    w64(a, 8, id($z.p, 2) as u64);
    w64(a, 16, 0);
    w64(a, 24, $f as u64);
    w64(a, 32, 0);
    w64(a, 56, $flags);
    if unlikely((*$z.s()).marked) {
        (*$z.s()).pure_arrow(a, start);
    }
}}; }
/// `p` is `=>`, everything in front of it is written. `yield` and `await` of the code around it end here.
macro_rules! arrow { ($z:ident, $a:expr, $inside:expr) => {{
    let a: *mut u8 = $a;
    let s = $z.s();
    if unlikely(!(*s).goes_on($z.p)) {
        bad!($z, $z.p)
    }
    if $z.c as u8 == c::LC | SELF || unlikely($z.c as u8 == c::MARK | SELF) && kind!($z, $z.p + 1) == LBrace {
        let b = new!($z, BODY_);
        put_as(entry(b, 0, 0), a.add(40), tag!(ArrowFunctionBody::FunctionBody));
        frame!($z, entry(a, 0, t::ARROW), a, $inside, b, t::B_ARROW);
        body!($z, $z.p + 1)
    }
    if unlikely((*s).ctx & (YIELD_CTX | AWAIT_CTX | UNDECIDED) != $inside) {
        *val!($z, $z.p) = entry(a, 0, t::ARROW);
        (*s).inside = $inside;
        go!($z, arrow_apart)
    }
    push!($z, entry(a, LOW, t::ARROW));
    operand!($z)
}}; }
/// `a` with `p` behind it: the member, whose value is a node of its own.
macro_rules! shorthand { ($z:ident, $i:expr) => {{
    let i = $i;
    let v = *val!($z, i);
    if unlikely(v as u8 != t::IDENT) {
        go!($z, member_rare::<true>)
    }
    let m = new!($z, 48 + 32);
    let name = m.add(48);
    copy32(node(v), name);
    w64(name, 8, id(i, 1) as u64);
    w64(m, 0, *$z.spans.add(i));
    w64(m, 8, id(i, 2) as u64 | 1 << 32);
    put_as(entry(name, 0, 0), m.add(16), t::KEY);
    put_as(v, m.add(32), t::IDENT);
    entry(m, 0, t::PROPERTY)
}}; }
/// A method of an object: `$key` is a value, `$start` where it starts in the text, `$open` the parenthesis.
macro_rules! object_method { ($z:ident, $key:expr, $tag:expr, $start:expr, $kind:expr, $flags:expr, $inside:expr, $open:expr, $types:expr, $from:expr) => {{
    let (key, open) = ($key, $open);
    let m = new!($z, 40 + FUNCTION + PARAMETERS + BODY_);
    let f = m.add(40);
    w64(m, 0, $start as u64);
    w64(m, 8, id(open, 1) as u64 | ($kind as u8 as u64) << 32);
    put_as(key, m.add(16), $tag);
    w64(m, 32, f as u64);
    w64(f, 32, 0);
    function_node!($z, f, $from, id(open, 3), FunctionType::FunctionExpression, $flags, $types);
    frame!($z, entry(m, 0, t::METHOD), f, $inside, f.add(FUNCTION + PARAMETERS), t::B_METHOD);
    params!($z, f.add(FUNCTION), open, FormalParameterKind::UniqueFormalParameters)
}}; }
/// A member of a class starts behind `p`.
macro_rules! class_member { ($z:ident) => {{
    $z.tab = T_CLASS.as_ptr();
    next!($z, S)
}}; }
/// A method of a class: `$start` is where it starts in the text, `$small` what the node has at 12, `$open` the parenthesis.
macro_rules! class_method { ($z:ident, $key:expr, $tag:expr, $start:expr, $small:expr, $open:expr) => {{
    let (key, open) = ($key, $open);
    let m = new!($z, 72 + FUNCTION + PARAMETERS + BODY_);
    let f = m.add(72);
    w64(m, 0, $start as u64);
    w64(m, 8, id(open, 1) as u64 | ($small as u64) << 32);
    w64(m, 16, 8);
    w64(m, 24, 0);
    w64(m, 32, (*$z.s()).arena);
    put_as(key, m.add(40), $tag);
    w64(m, 56, f as u64);
    w64(m, 64, NO_ACCESS << 8);
    w64(f, 32, 0);
    function_node!($z, f, from!($z, open), id(open, 3), FunctionType::FunctionExpression, 0, 0);
    frame!($z, entry(m, 0, tag!(ClassElement::MethodDefinition)), f, 0, f.add(FUNCTION + PARAMETERS), t::B_MEMBER);
    params!($z, f.add(FUNCTION), open, FormalParameterKind::UniqueFormalParameters)
}}; }
/// The key of a member by its value, and its tag; 0 if it cannot be one.
macro_rules! class_key { ($z:ident, $i:expr) => {{
    let v = *val!($z, $i);
    // Behind a dot a private name is a member of what stands in front of that.
    (v, if is_private(kind!($z, $i)) && v as u8 != t::PRIVATE { tag!(PropertyKey::PrivateIdentifier) } else { *KEY.as_ptr().add(v as u8 as usize) })
}}; }
/// The field with the value in front of token `$i` ends at `$end` of the text. Below its entry lies the context of the class.
macro_rules! field_end { ($z:ident, $i:expr, $end:expr) => {{
    let mut v: *const u64 = val!($z, $i - 1);
    settle!($z, v, $i - 1);
    let x = *v;
    (*$z.s()).ctx = *$z.top as u32;
    w32(node(x), 4, $end);
    *$z.top = entry(node(x), 0, if x as u8 == t::ACCESSOR { tag!(ClassElement::AccessorProperty) } else { tag!(ClassElement::PropertyDefinition) });
}}; }
