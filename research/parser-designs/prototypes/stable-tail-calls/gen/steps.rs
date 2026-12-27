
// ------------------------------------------------------------------------------------------------------------------------- ways out of a step

/// On to the next event, which `$f` takes care of, after finding the one behind it.
macro_rules! next { ($z:ident, $f:expr) => {{
    let f: F = $f;
    $z.go_to($z.q);
    go!($z, f)
}}; }
/// An operand is due behind `p`, and the place is still the same.
macro_rules! same { ($z:ident) => { next!($z, $z.h) }; }
/// An operand is due behind `p`; the place is new.
macro_rules! operand { ($z:ident) => { next!($z, *$z.table.add(DUE + $z.c)) }; }
/// An operand ended with `p`, and with a closer.
macro_rules! after { ($z:ident) => { next!($z, *$z.table.add(CLOSED + $z.c)) }; }
/// A statement starts behind `p`; `fp` is `top`.
macro_rules! statement { ($z:ident) => {{
    $z.table = STATEMENT.as_ptr();
    next!($z, *$z.table.add(START + $z.c))
}}; }
/// `p` does not continue the expression. All places have their step for that at class 0, which no token has.
macro_rules! other { ($z:ident) => { go!($z, *$z.table) }; }
macro_rules! bad { ($z:ident, $i:expr) => {{
    let i = (*$z.cx()).fail($i);
    leave!($z, i)
}}; }
/// Everything that waits in this bracket ends at `p`. Usually that is one or two entries, and both are written without asking which. Has to come first
/// in a step, because `settle_many` starts the step again.
macro_rules! settle { ($z:ident) => {{
    if unlikely($z.fp.add(2) < $z.top) {
        go!($z, F::settle_many)
    }
    $z.settle_two();
}}; }
/// A statement ended with token `$i`, and `top` is what it stood on. `q` and `c` already belong to the token behind it.
macro_rules! next_statement { ($z:ident, $i:expr) => {{
    $z.fp = $z.top;
    if unlikely(level($z.top) >= PLAIN) {
        $z.p = $i;
        go!($z, F::unwind)
    }
    statement!($z)
}}; }
/// The statement ends in front of token `$i` without a semicolon. `$own`: `fp` is an entry of this statement, `return` or `var`.
macro_rules! end { ($z:ident, $own:expr, $i:expr) => {{
    let i = $i;
    $z.settle_statement(i);
    if $own {
        $z.link(position($z.fp), i);
    }
    $z.top = $z.fp.sub($own as usize);
    $z.look(i);
    next_statement!($z, i - 1)
}}; }
/// A variable of a declaration behind `p`. Usually `a =`.
macro_rules! declarator { ($z:ident) => {{
    let two = $z.roles().add($z.p + 1).cast::<[u8; 2]>();
    if likely(*two == [c::ID, c::EQ]) {
        *two = [BIND, INIT];
        $z.wait(LOW, $z.p + 2);
        $z.look($z.p + 3);
        operand!($z)
    }
    go!($z, F::declarator_rare)
}}; }
/// A member of an object behind `p`; the first entry of the object is written. Usually `name: value`.
macro_rules! member { ($z:ident) => {{
    let key = $z.at($z.p + 1);
    if likely($z.c == c::COLON as usize && $z.q == $z.p + 2 && key.wrapping_sub(c::ID) <= c::NUM - c::ID) {
        $z.set($z.p + 1, KEY);
        $z.top = $z.fp.add(2);
        put($z.top, LOW, $z.p + 2);
        $z.look($z.p + 3);
        operand!($z)
    }
    go!($z, F::member_rare)
}}; }
/// Behind something that ends in front of token `$i` and that no operator can follow, an arrow function for example.
macro_rules! whole { ($z:ident, $i:expr) => {{
    let i = $i;
    $z.look(i);
    if matches!($z.c as u8 ^ ITSELF, c::COMMA | c::CASE | c::EOF | c::RP | c::RB | c::RC | c::TT | c::COLON | c::SEMI | c::TM) {
        after!($z)
    }
    $z.go_to(i);
    other!($z)
}}; }
/// An operand directly behind an operand that ended with a closer: a template, or something that does not belong here. Finds its first token.
macro_rules! behind { ($z:ident) => {{
    let i = (*$z.cx()).before($z.p);
    if $z.at(i) == c::TPL {
        $z.set(i, TAGGED);
        $z.look(i + 1);
        after!($z)
    }
    i
}}; }

// ------------------------------------------------------------------------------------------------------------------------- expressions

steps! { z;
    // `<`, `instanceof` or `in` where `in` ends the expression.
    relation_no_in => {
        if (*z.cx()).kind(z.p) == KwIn {
            go!(z, F::leave)
        }
        go!(z, F::infix_rel)
    }
    // `**`: right associative, and nothing prefixed on its left.
    power => {
        if level(z.top) >= PREFIXED {
            bad!(z, z.p)
        }
        z.wait(c::POW as u32, z.p);
        same!(z)
    }
    unary => {
        z.set(z.p, UNARY);
        z.wait(PREFIXED, z.p);
        same!(z)
    }
    question => {
        z.pop(INFIX);
        z.open(&COND, z.p);
        operand!(z)
    }
    cond_colon => {
        settle!(z);
        z.link(position(z.fp), z.p);
        z.set(z.p, COND_C);
        z.shut();
        z.wait(LOW, z.p);
        operand!(z)
    }
    // `=` or `op=` behind a simple operand: `a`, `a.b`.
    assign => {
        if unlikely(z.at(z.p - 1) | (c::ID ^ c::NAME) != c::NAME || level(z.top) >= INFIX) {
            go!(z, F::assign_rare)
        }
        z.wait(LOW, z.p);
        same!(z)
    }
    // `=` or `op=` behind anything.
    assign_rare => {
        if level(z.top) >= INFIX {
            bad!(z, z.p)
        }
        let last = z.at(z.p - 1);
        let indexed = last == c::RB && z.at(*z.links().add(z.p - 1) as usize) == c::LB;
        if unlikely(!indexed && last != c::ID) {
            (*z.call()).target_of(z.p, z.at(z.p));
        }
        z.wait(LOW, z.p);
        same!(z)
    }
    // `(` of a call.
    call_open => {
        if z.c as u8 & !ITSELF == c::RP {
            // `f()`, `f(a)`, `f(a.b)`
            z.pair(z.p, z.q);
            z.look(z.q + 1);
            after!(z)
        }
        z.open(&ARGS, z.p);
        operand!(z)
    }
    index_open => {
        if likely(z.c == c::RB as usize) {
            z.pair(z.p, z.q);
            z.look(z.q + 1);
            after!(z)
        }
        z.open(&INDEXED, z.p);
        operand!(z)
    }
    array => {
        z.set(z.p, ARRAY);
        z.open(&ELEMENTS, z.p);
        operand!(z)
    }
    object => {
        z.set(z.p, OBJECT);
        z.open(&MEMBERS, z.p);
        member!(z)
    }
    // More than two entries wait in this bracket: all but the first are done here, then the step for `p` starts again.
    settle_many => {
        while z.top > z.fp.add(1) {
            z.link(position(z.top), z.p);
            z.top = z.top.sub(1);
        }
        go!(z, *z.table.add(DUE + z.at(z.p) as usize))
    }
    // The end of a bracket.
    close => {
        settle!(z);
        z.pair(position(z.fp), z.p);
        z.shut();
        after!(z)
    }
    // `f()`, `f(a, )`, `[a, ]`
    close_empty => {
        if unlikely(z.p - 1 != position(z.fp) && z.at(z.p - 1) != SEP) {
            bad!(z, z.p)
        }
        go!(z, F::close)
    }
    comma_list => {
        settle!(z);
        z.top = z.fp.add(1);
        put(z.top, LOW, z.p);
        same!(z)
    }
    // `[, a]`
    hole => {
        if unlikely(z.p - 1 != position(z.fp) && z.at(z.p - 1) != SEP) {
            bad!(z, z.p)
        }
        go!(z, F::comma_list)
    }
    spread => {
        if unlikely(z.p - 1 != position(z.fp) && z.at(z.p - 1) != SEP) {
            bad!(z, z.p)
        }
        z.wait(LOW, z.p);
        same!(z)
    }
    comma_object => {
        settle!(z);
        put(z.fp.add(1), LOW, z.p);
        member!(z)
    }
    member_rare => {
        z.top = z.fp.add(1);
        let i = (*z.call()).property(z.p + 1);
        if !matches!(z.at(i), c::COMMA | c::RC) {
            bad!(z, i)
        }
        z.look(i);
        after!(z)
    }
    // `a, b` in a bracket that holds one expression.
    comma_seq => {
        settle!(z);
        z.set(z.p, SEQ);
        z.top = z.fp.add(1);
        put(z.top, LOW, z.p);
        same!(z)
    }
    // The same where no bracket is open.
    comma_all => {
        z.set(z.p, SEQ);
        z.settle_statement(z.p);
        z.top = z.fp;
        z.wait(LOW, z.p);
        same!(z)
    }
    group => {
        let next = z.c as u8;
        if next & !ITSELF == c::RP || next == c::COMMA || next == c::SPREAD | ITSELF {
            go!(z, F::group_or_params)
        }
        z.set(z.p, GROUP);
        z.open(&PARENS, z.p);
        operand!(z)
    }
    // `() =>`, `(...a) =>`, `(a, b) =>`, or a group after all.
    group_or_params => {
        let mut i = z.p + 1;
        while z.at(i) == c::ID && z.at(i + 1) == c::COMMA {
            i += 2;
        }
        if z.at(i) == c::ID && z.at(i + 1) == c::RP && z.at(i + 2) == c::ARROW || i == z.p + 1 && matches!(z.at(i), c::RP | c::SPREAD) {
            if level(z.top) >= INFIX {
                bad!(z, z.p)
            }
            let i = (*z.call()).arrow_head(z.p);
            z.go_to(i);
            go!(z, F::arrow)
        }
        z.set(z.p, GROUP);
        z.open(&PARENS, z.p);
        operand!(z)
    }
    comma_group => {
        if unlikely(matches!(z.c as u8 ^ ITSELF, c::RP | c::SPREAD)) {
            go!(z, F::group_is_params)
        }
        go!(z, F::comma_seq)
    }
    // `(a, )` and `(a, ...b)` are only legal in front of `=>`: the group is read again as parameters.
    group_is_params => {
        let open = position(z.fp);
        z.shut();
        if level(z.top) >= INFIX {
            bad!(z, z.p)
        }
        (*z.cx()).regroup(open, z.p);
        let i = (*z.call()).arrow_head(open);
        z.go_to(i);
        go!(z, F::arrow)
    }
    // `=>` behind `a`.
    arrow_name => {
        if level(z.top) >= INFIX || z.at(z.p - 1) != c::ID {
            bad!(z, z.p)
        }
        z.set(z.p - 1, BIND);
        go!(z, F::arrow)
    }
    // `=>` behind `(a = 1, {b})`: the group is read again as parameters.
    arrow_group => {
        let open = *z.links().add(z.p - 1) as usize;
        if level(z.top) >= INFIX || z.at(z.p - 1) != c::RP || z.at(open) != GROUP || !(*z.cx()).alone(open) {
            bad!(z, z.p)
        }
        (*z.cx()).regroup(open, z.p);
        let i = (*z.call()).arrow_head(open);
        z.go_to(i);
        go!(z, F::arrow)
    }
    // `p` is `=>`, the parameters are done.
    arrow => {
        if unlikely(!z.same_line(z.p - 1)) && (*z.cx()).new_line(z.p) {
            bad!(z, z.p)
        }
        if z.c as u8 == c::LC | ITSELF {
            let outer = (*z.cx()).ctx;
            (*z.cx()).ctx = outer & AWAIT_CTX;
            z.open_body(L_ARROW, z.p, z.p, z.p + 1, outer);
            statement!(z)
        }
        z.wait(LOW, z.p);
        same!(z)
    }
    // Every operand that is not a single token or a bracket: `new`, `await`, templates, classes, ...
    primary => {
        let free = level(z.top) < INFIX;
        // The class that the first pass saw: `statement_rare` has given some of these tokens a role already.
        let class = *z.info.add(z.p) as u8 & !ITSELF;
        let i = (*z.call()).primary(z.p, class, free);
        if unlikely(i & WHOLE != 0) {
            whole!(z, i & !WHOLE)
        }
        z.look(i);
        after!(z)
    }
    // `.a` behind a closer. `NAME` counts as an operand for the first pass, so an operand is what is due now.
    dot => {
        if unlikely(z.at(z.p + 1) != c::NAME) {
            bad!(z, z.p + 1)
        }
        same!(z)
    }
    // `?.a`, `?.(`, `?.[`
    optional => {
        if unlikely(!matches!(z.at(z.p + 1), c::QNAME | c::LP | c::LB)) {
            bad!(z, z.p + 1)
        }
        // Whatever follows, it cannot be assigned to
        next!(z, *z.table.add(CLOSED + ITSELF as usize + (z.c as u8 & !ITSELF) as usize))
    }
    tagged => {
        z.set(z.p, TAGGED);
        after!(z)
    }
    tagged_long => {
        let i = (*z.call()).template(z.p, TAG_HEAD);
        z.look(i);
        after!(z)
    }
    // `++` and `--` behind an operand, unless they are on a line of their own.
    postfix => {
        if unlikely(!z.same_line(z.p - 1)) && (*z.cx()).new_line(z.p) {
            other!(z)
        }
        if unlikely(!matches!(z.at(z.p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC)) {
            bad!(z, z.p)
        }
        if unlikely(matches!(z.at(z.p + 1), c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC | c::TPL)) {
            z.go_to(z.p + 1);
            other!(z)
        }
        after!(z)
    }
    function_expression => {
        let outer = (*z.cx()).ctx;
        let i = (*z.call()).function_head(z.p, FN_EXPR);
        if unlikely(z.at(i) != c::LC) {
            bad!(z, i)
        }
        z.open_body(L_EXPR, z.p, z.p, i, outer);
        statement!(z)
    }
    wrong => {
        bad!(z, z.p)
    }
    wrong_or_tagged => {
        let i = behind!(z);
        bad!(z, i)
    }
}
// Infix operators, by their class.
family! { z; LEVEL: u32 [
    infix_oror = 19, infix_andand = 20, infix_bor = 21, infix_xor = 22, infix_band = 23, infix_eql = 24, infix_rel = 25, infix_shift = 26,
    infix_add = 27, infix_mul = 28,
] => {
    if unlikely(level(z.top) >= LEVEL) {
        go!(z, const { F::infix_after(LEVEL) })
    }
    z.wait(LEVEL, z.p);
    same!(z)
}}
// The same behind an operator that holds at least as tightly.
family! { z; LEVEL: u32 [
    after_oror = 19, after_andand = 20, after_bor = 21, after_xor = 22, after_band = 23, after_eql = 24, after_rel = 25, after_shift = 26,
    after_add = 27, after_mul = 28,
] => {
    z.pop(LEVEL);
    z.wait(LEVEL, z.p);
    same!(z)
}}
impl F {
    const fn infix_after(level: u32) -> F {
        match level as u8 {
            c::OROR => F::after_oror,
            c::ANDAND => F::after_andand,
            c::BOR => F::after_bor,
            c::XOR => F::after_xor,
            c::BAND => F::after_band,
            c::EQL => F::after_eql,
            c::REL => F::after_rel,
            c::SHIFT => F::after_shift,
            c::ADD => F::after_add,
            _ => F::after_mul,
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------------- statements

// `;` and `OWN`: `fp` is an entry of this statement, `return` or `var`.
family! { z; OWN: bool [semicolon = false, semicolon_own = true] => {
    z.settle_statement(z.p);
    if OWN {
        z.link(position(z.fp), z.p + 1);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z, z.p)
}}
// `}` and the end of the file.
family! { z; OWN: bool [end_here = false, end_here_own = true] => {
    end!(z, OWN, z.p)
}}
// Something that does not continue the expression: legal on a new line. Usually the operand in front ends its line.
family! { z; OWN: bool [new_line = false, new_line_own = true] => {
    let cx = z.cx();
    let end = (*(*cx).spans.add(z.p - 1)).end;
    if unlikely(*(*cx).src.add(end as usize) != b'\n') && !(*cx).new_line(z.p) {
        bad!(z, z.p)
    }
    end!(z, OWN, z.p)
}}
family! { z; OWN: bool [new_line_or_tagged = false, new_line_or_tagged_own = true] => {
    let i = behind!(z);
    if !(*z.cx()).new_line(i) {
        bad!(z, i)
    }
    end!(z, OWN, i)
}}
// The parenthesis behind `if`, `while` and `with`.
family! { z; LEVEL: u32 [head_if = IF_THEN, head_loop = PLAIN] => {
    let open = z.p + 1;
    if unlikely(z.at(open) != c::LP) {
        bad!(z, open)
    }
    z.set(open, HEAD);
    let t = z.top;
    put(t.add(1), LEVEL, z.p);
    *t.add(2) = open as u64;
    *t.add(3) = open as u64;
    z.fp = t.add(2);
    z.top = t.add(3);
    z.table = CONDITION.as_ptr();
    z.look(open + 1);
    operand!(z)
}}
steps! { z;
    head_end => {
        settle!(z);
        z.pair(position(z.fp), z.p);
        z.top = z.fp.sub(1);
        z.fp = z.top;
        statement!(z)
    }
    // What ends with the statement that ended with token `p`: `return`, `if`, `else`, loops.
    unwind => {
        let i = z.p + 1;
        loop {
            let level = level(z.top);
            if level < PLAIN {
                break;
            }
            if level == STOP {
                leave!(z, i)
            }
            if level == IF_THEN && z.c as u8 == c::ELSE | ITSELF {
                // The `if` goes on to the end of its `else`
                put(z.top, PLAIN, position(z.top));
                z.wait(PLAIN, i);
                z.look(i + 1);
                break;
            }
            z.link(position(z.top), i);
            z.top = z.top.sub(1);
        }
        z.fp = z.top;
        statement!(z)
    }
    block_open => {
        z.wait(OPEN, z.p);
        z.fp = z.top;
        statement!(z)
    }
    block_end => {
        if unlikely(level(z.top) != OPEN) {
            go!(z, F::body_end)
        }
        z.pair(position(z.top), z.p);
        z.top = z.top.sub(1);
        next_statement!(z, z.p)
    }
    function_declaration => {
        let outer = (*z.cx()).ctx;
        let i = (*z.call()).function_head(z.p, FN_DECL);
        if unlikely(z.at(i) != c::LC) {
            bad!(z, i)
        }
        z.open_body(L_DECL, z.p, z.p, i, outer);
        statement!(z)
    }
    // `}` of a function, or of a block that was read on its own. See `open_body` for what is on the stack.
    body_end => {
        let t = z.top;
        let level = level(t);
        if level == L_CLAUSE {
            leave!(z, z.p)
        }
        if level > L_BLOCK {
            bad!(z, z.p)
        }
        z.pair(position(t), z.p);
        let i = z.p + 1;
        if level == L_BLOCK {
            leave!(z, i)
        }
        z.link(position(t.sub(1)), i);
        z.link(position(t.sub(2)), i);
        (*z.cx()).ctx = self::level(t.sub(2));
        z.top = t.sub(5);
        if level == L_DECL {
            next_statement!(z, z.p)
        }
        z.table = *t.sub(3) as *const F;
        z.fp = *t.sub(4) as *mut u64;
        if level == L_ARROW {
            whole!(z, i)
        }
        after!(z)
    }
    var => {
        z.wait(PLAIN, z.p);
        z.fp = z.top;
        z.table = DECLARATION.as_ptr();
        declarator!(z)
    }
    let_ => {
        let next = (*z.cx()).kind(z.p + 1);
        if is(next, IDENTISH) || next == LBrace || next == LBracket {
            z.set(z.p, VAR);
            go!(z, F::var)
        }
        go!(z, F::statement_rare)
    }
    comma_declaration => {
        z.set(z.p, DSEP);
        z.settle_statement(z.p);
        z.top = z.fp;
        z.wait(LOW, z.p);
        declarator!(z)
    }
    // `var a;`, `var {a} = b`
    declarator_rare => {
        let i = (*z.call()).binding(z.p + 1);
        if z.at(i) == c::EQ {
            z.set(i, INIT);
            z.wait(LOW, i);
            z.look(i + 1);
            operand!(z)
        }
        whole!(z, i)
    }
    return_ => {
        if unlikely(matches!(z.c as u8 ^ ITSELF, c::SEMI | c::RC | c::EOF) || !z.same_line(z.p)) {
            go!(z, F::return_rare)
        }
        z.wait(PLAIN, z.p);
        z.fp = z.top;
        z.table = RETURNED.as_ptr();
        operand!(z)
    }
    return_rare => {
        if matches!(z.c as u8 ^ ITSELF, c::SEMI | c::RC | c::EOF) || (*z.cx()).new_line(z.p + 1) {
            let i = (*z.cx()).semicolon(z.p + 1);
            z.link(z.p, i);
            z.look(i);
            next_statement!(z, i - 1)
        }
        z.wait(PLAIN, z.p);
        z.fp = z.top;
        z.table = RETURNED.as_ptr();
        operand!(z)
    }
    throw => {
        if unlikely(!z.same_line(z.p)) && (*z.cx()).new_line(z.p + 1) {
            bad!(z, z.p + 1)
        }
        z.wait(PLAIN, z.p);
        z.fp = z.top;
        z.table = RETURNED.as_ptr();
        operand!(z)
    }
    for_ => {
        let i = (*z.call()).for_head(z.p);
        z.wait(PLAIN, z.p);
        z.fp = z.top;
        z.look(i);
        statement!(z)
    }
    // `break;` and `continue;`
    break_ => {
        if unlikely(z.c as u8 != c::SEMI | ITSELF) {
            go!(z, F::statement_rare)
        }
        let i = z.p + 2;
        z.link(z.p, i);
        z.look(i);
        next_statement!(z, i - 1)
    }
    label => {
        if z.at(z.p - 1) != c::ID {
            bad!(z, z.p)
        }
        z.set(z.p - 1, LABEL);
        z.set(z.p, LABEL_COLON);
        z.wait(PLAIN, z.p);
        z.fp = z.top;
        statement!(z)
    }
    statement_rare => {
        let class = z.at(z.p);
        let i = (*z.call()).statement_rare(z.p, class);
        if i == EXPRESSION {
            go!(z, STATEMENT[DUE + (class | ITSELF) as usize])
        }
        z.look(i);
        next_statement!(z, i - 1)
    }
    end_of_file => {
        if level(z.top) != L_PROGRAM {
            bad!(z, z.p)
        }
        leave!(z, z.p)
    }
    clause_end => {
        if level(z.top) != L_CLAUSE {
            bad!(z, z.p)
        }
        leave!(z, z.p)
    }
}

// ------------------------------------------------------------------------------------------------------------------------- into the engine and out of it

steps! { z;
    enter_operand => {
        operand!(z)
    }
    enter_member => {
        member!(z)
    }
    enter_statement => {
        statement!(z)
    }
    // An expression that was read on its own ends.
    leave => {
        z.settle_statement(z.p);
        leave!(z, z.p)
    }
    leave_or_tagged => {
        let i = behind!(z);
        z.settle_statement(i);
        leave!(z, i)
    }
    // A bracket that was read on its own has ended.
    done => {
        leave!(z, z.p)
    }
    done_behind => {
        let i = (*z.cx()).before(z.p);
        leave!(z, i)
    }
}

// ------------------------------------------------------------------------------------------------------------------------- places

/// What all places in an expression have in common. `other` is for events that do not continue it, `behind` for an operand directly behind a
/// closer.
const fn expression(other: F, behind: F) -> Table {
    let mut t = [other; 512];
    let mut i = 0;
    while i < 128 {
        t[DUE + ITSELF as usize + i] = F::primary;
        t[CLOSED + i] = behind;
        i += 1;
    }
    macro_rules! m { ($from:expr; $($x:ident => $f:ident),+ $(,)?) => { $(t[$from + c::$x as usize] = F::$f;)+ } }
    m! { DUE + ITSELF as usize; LP => group, LB => array, LC => object, UNOP => unary, ADD => unary, FN => function_expression }
    // Behind an operand it makes little difference whether that was simple
    macro_rules! operators { ($from:expr) => { m! { $from;
        OROR => infix_oror, ANDAND => infix_andand, BOR => infix_bor, XOR => infix_xor, BAND => infix_band, EQL => infix_eql, REL => infix_rel,
        SHIFT => infix_shift, ADD => infix_add, MUL => infix_mul, POW => power, QUES => question, LP => call_open, LB => index_open, DOT => dot,
        QDOT => optional, TPL => tagged, TH => tagged_long, INCDEC => postfix,
    } }; }
    operators!(DUE);
    operators!(CLOSED + ITSELF as usize);
    m! { DUE; EQ => assign, ASOP => assign, ARROW => arrow_name }
    m! { CLOSED + ITSELF as usize; EQ => assign_rare, ASOP => assign_rare, ARROW => arrow_group }
    t
}
/// `t` with step `f` for one class behind an operand, simple or not.
const fn with(mut t: Table, class: u8, f: F) -> Table {
    t[DUE + class as usize] = f;
    t[CLOSED + (class | ITSELF) as usize] = f;
    t
}
/// `t` with step `f` for one class where an operand is due.
const fn starting(mut t: Table, class: u8, f: F) -> Table {
    t[DUE + (class | ITSELF) as usize] = f;
    t
}
/// A place in brackets: whatever does not continue the expression is an error.
const fn bracket(close: u8, end: F, comma: F) -> Table {
    with(with(expression(F::wrong, F::wrong_or_tagged), c::COMMA, comma), close, end)
}
static ARGS: Table = starting(starting(bracket(c::RP, F::close, F::comma_list), c::RP, F::close_empty), c::SPREAD, F::spread);
static ELEMENTS: Table =
    starting(starting(starting(bracket(c::RB, F::close, F::comma_list), c::RB, F::close_empty), c::SPREAD, F::spread), c::COMMA, F::hole);
static MEMBERS: Table = bracket(c::RC, F::close, F::comma_object);
static INDEXED: Table = bracket(c::RB, F::close, F::comma_seq);
static PARENS: Table = bracket(c::RP, F::close, F::comma_group);
/// `(a)` where no arrow function can be.
static GROUPED: Table = bracket(c::RP, F::close, F::comma_seq);
static CONDITION: Table = bracket(c::RP, F::head_end, F::comma_seq);
static COND: Table = with(expression(F::wrong, F::wrong_or_tagged), c::COLON, F::cond_colon);

/// An expression that ends its statement.
const fn last(own: bool, comma: F) -> Table {
    let (t, semicolon, end) = if own {
        (expression(F::new_line_own, F::new_line_or_tagged_own), F::semicolon_own, F::end_here_own)
    } else {
        (expression(F::new_line, F::new_line_or_tagged), F::semicolon, F::end_here)
    };
    with(with(with(with(t, c::SEMI, semicolon), c::RC, end), c::EOF, end), c::COMMA, comma)
}
static DECLARATION: Table = last(true, F::comma_declaration);
static RETURNED: Table = last(true, F::comma_all);
/// The only place that uses the third part.
static STATEMENT: [F; 768] = {
    let usual = last(false, F::comma_all);
    let mut t = [F::statement_rare; 768];
    let mut i = 0;
    while i < 512 {
        t[i] = usual[i];
        i += 1;
    }
    let mut i = 0;
    while i < 128 {
        t[START + i] = usual[DUE + i];
        i += 1;
    }
    t[START + c::COLON as usize] = F::label;
    macro_rules! m { ($($x:ident => $f:ident),+ $(,)?) => { $(t[START + (c::$x | ITSELF) as usize] = F::$f;)+ } }
    m! {
        LP => group, LB => array, UNOP => unary, ADD => unary, TH => primary, INCDEC => primary, NEW => primary, SUPER => primary,
        LC => block_open, RC => block_end, VAR => var, LET => let_, IF => head_if, WHILE => head_loop, WITH => head_loop, RETURN => return_,
        THROW => throw, FN => function_declaration, FOR => for_, BREAK => break_, CONTINUE => break_, EOF => end_of_file, CASE => clause_end,
        DEFAULT => clause_end,
    }
    t
};

/// Expressions that were read on their own, up to whatever ends them.
const ONE: Table = expression(F::leave, F::leave_or_tagged);
static ONE_ALONE: Table = ONE;
static SEQ_ALONE: Table = with(ONE, c::COMMA, F::comma_all);
static ONE_NO_IN: Table = with(ONE, c::REL, F::relation_no_in);
static SEQ_NO_IN: Table = with(with(ONE, c::COMMA, F::comma_all), c::REL, F::relation_no_in);
/// Around a bracket that was read on its own.
static DONE: Table = {
    let mut t = [F::done; 512];
    let mut i = 0;
    while i < 128 {
        t[CLOSED + i] = F::done_behind;
        i += 1;
    }
    t
};

// ------------------------------------------------------------------------------------------------------------------------- the engine for functions

impl Tail {
    /// Runs the engine from step `first` in front of token `i` on; returns where it stopped.
    unsafe fn engine(&mut self, first: F, i: usize, top: *mut u64, fp: *mut u64, table: *const F) -> usize {
        unsafe {
            let outer = self.top;
            // Every start of the engine writes the pointer that `State::cx` reads: the compiler may otherwise assume that nobody but `self` touches
            // what `self` refers to.
            let me: *mut Tail = self;
            let info = (*me).info;
            info.cast_mut().cast::<u8>().sub(8).cast::<*mut Tail>().write(me);
            let mut z = State { info, p: 0, q: 0, c: 0, h: F::wrong, top, fp, table };
            z.go_to(i.wrapping_sub(1));
            let end = run(z, first);
            (*me).top = outer;
            end
        }
    }
    /// Three entries whose links are for nobody. Returns the last.
    unsafe fn nobody(&self) -> *mut u64 {
        unsafe {
            for i in 1..=3 {
                *self.top.add(i) = self.n as u64 + 60;
            }
            self.top.add(3)
        }
    }
    /// Statements from token `p` on, up to what ends them. `i` is the opening brace, if there is one.
    unsafe fn statements(&mut self, p: usize, level: u32, i: usize) -> usize {
        unsafe {
            let t = self.nobody();
            put(t, level, i);
            self.engine(F::enter_statement, p, t, t, STATEMENT.as_ptr())
        }
    }
    /// An expression from token `p` on, up to whatever ends it.
    unsafe fn expression(&mut self, p: usize, table: &'static Table) -> usize {
        unsafe {
            let t = self.nobody();
            self.engine(F::enter_operand, p, t, t, table.as_ptr())
        }
    }
    /// The bracket at `open`; returns the position behind it.
    unsafe fn bracket(&mut self, first: F, open: usize, table: &'static Table) -> usize {
        unsafe {
            let t = self.top;
            *t.add(1) = 0;
            *t.add(2) = DONE.as_ptr() as u64;
            *t.add(3) = open as u64;
            *t.add(4) = open as u64;
            self.engine(first, open + 1, t.add(4), t.add(3), table.as_ptr())
        }
    }
    /// An assignment expression.
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &ONE_ALONE) }
    }
    /// Expressions with commas between them.
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &SEQ_ALONE) }
    }
    /// The same two where `in` ends the expression.
    unsafe fn one_no_in(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &ONE_NO_IN) }
    }
    unsafe fn seq_no_in(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &SEQ_NO_IN) }
    }
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &ARGS) }
    }
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &ELEMENTS) }
    }
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &INDEXED) }
    }
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_member, open, &MEMBERS) }
    }
    /// `(a)` where no arrow function can be.
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &GROUPED) }
    }
    /// Where the simple operand in front of event `p` starts.
    #[cold]
    unsafe fn before(&self, p: usize) -> usize {
        unsafe {
            for way in [6, 4, 2] {
                // The operand starts at `p - way + 1`, and its entry leads from the token in front of it to `p`
                if p + 1 >= way && *self.info.add(p + 1 - way) == self.at(p) as u16 | (way as u16) << 8 {
                    return p + 1 - way;
                }
            }
            p
        }
    }
}
