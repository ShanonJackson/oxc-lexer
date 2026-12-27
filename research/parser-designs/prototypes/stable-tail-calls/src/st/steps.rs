// The steps of the engine and everything around them, written once and compiled once per variant: `mod.rs` includes this file and
// defines before that how a step becomes code: `steps!`, `go!` (on to a step known here), `jump!` (on to a step looked up), `leave!`
// (out of the engine), `enter!`, `ahead!` (what is prepared for the next event before the jump: any of `q`, `c`, `h`), and the constant
// `EVERY`. Next to it `mod.rs` includes `common.rs`.
// Whatever a step hands on: `q` and `c` are what `info` says about token `p + 1`, `h` is `tab[c]`. So it does not matter which of the three
// cross the boundary and which are found again by the next step. `UP` tells whether the place around the bracket is part of the state or read
// from the entry of the bracket when that ends.
/// What the parser is in the middle of.
#[derive(Clone, Copy)]
struct St {
    role: *mut u8,
    link: *mut u32,
    /// For each token what follows if an operand is due there: position and class of the next event.
    info: *const Info,
    /// The event at hand: a token that something is decided about.
    p: usize,
    /// The next one, in front of which there may be a simple operand, and its class (`SELF` if there is none). Always what `info` says
    /// about token `p + 1`.
    q: usize,
    c: usize,
    /// What to do about the next event if an operand is due in front of it and nothing opens or closes at `p`.
    h: F,
    /// The last waiting entry, and the entry that the current statement or bracket stands on.
    top: *mut u64,
    fp: *mut u64,
    /// What to do about an event, by its class: the place in the grammar. `up` is the place around the bracket.
    tab: *const F,
    up: *const F,
    /// The step to take, for variants that are one loop.
    #[allow(dead_code)]
    f: F,
}
impl St {
    /// Everything else, for the rare steps: the pointer lies in front of `info`.
    #[inline(always)]
    unsafe fn s(&self) -> *mut Cx {
        unsafe { *self.info.cast::<u8>().sub(8).cast::<*mut Cx>() }
    }
}
type T = [F; 768];

/// Position and level of a waiting entry.
macro_rules! pos { ($t:expr) => { *($t).cast::<u32>() as usize }; }
macro_rules! lv { ($t:expr) => { *($t).cast::<u32>().add(1) }; }

/// The next event is not the one behind `p` but at or behind token `$i`.
macro_rules! from_token { ($z:ident, $i:expr) => {{
    ($z.q, $z.c) = Lane::next($z.info, $i);
}}; }
/// What `p` and `tab` say about the next event.
macro_rules! refresh { ($z:ident) => {{
    from_token!($z, $z.p.wrapping_add(1));
    $z.h = *$z.tab.add($z.c);
}}; }
/// On to the next event, which `$f` takes care of. Finds the one behind it and prepares what will probably be done about that.
macro_rules! next { ($z:ident, $f:expr) => {{
    let f: F = $f;
    $z.p = $z.q;
    ahead!($z);
    jump!($z, f)
}}; }
/// An operand is due behind `p`, and the place is still the same.
macro_rules! same { ($z:ident) => { next!($z, $z.h) }; }
/// An operand is due behind `p`; the place is new.
macro_rules! operand { ($z:ident) => { next!($z, *$z.tab.add($z.c)) }; }
/// An operand ended with `p`.
macro_rules! after { ($z:ident) => { next!($z, *$z.tab.add($z.c + C)) }; }
/// A statement starts behind `p`; `fp` is `top`.
macro_rules! statement { ($z:ident) => {{
    $z.tab = T_STMT.as_ptr();
    next!($z, *$z.tab.add($z.c + S))
}}; }
/// Token `$i` is the event at hand.
macro_rules! event_at { ($z:ident, $i:expr) => {{
    $z.p = $i;
    refresh!($z);
}}; }
/// `p` does not continue the expression.
macro_rules! other { ($z:ident) => { jump!($z, *$z.tab) }; }
macro_rules! class_at { ($z:ident, $i:expr) => { *$z.role.add($i) }; }
macro_rules! put { ($z:ident, $i:expr, $e:expr) => { *$z.link.add($i) = $e as u32 }; }
macro_rules! at { ($t:expr, $level:expr, $i:expr) => {{
    let t = $t;
    *t.cast::<u32>() = $i as u32;
    *t.cast::<u32>().add(1) = $level;
}}; }
macro_rules! wait { ($z:ident, $level:expr, $i:expr) => {{
    $z.top = $z.top.add(1);
    at!($z.top, $level, $i);
}}; }
/// Operators that hold at least as tightly as `level` end at `p`.
macro_rules! pop { ($z:ident, $level:expr) => {
    while lv!($z.top) >= $level {
        put!($z, pos!($z.top), $z.p);
        $z.top = $z.top.sub(1);
    }
}; }
/// A bracket or `?` at `i`. Its entry has a double, so there are always two entries to write to.
macro_rules! open { ($z:ident, $tab:expr, $i:expr) => {{
    let t = $z.top;
    *t.add(1) = $z.fp as u64;
    *t.add(2) = if UP { $z.up } else { $z.tab } as u64;
    *t.add(3) = $i as u64;
    *t.add(4) = $i as u64;
    $z.fp = t.add(3);
    $z.top = t.add(4);
    if UP {
        $z.up = $z.tab;
    }
    $z.tab = $tab;
}}; }
macro_rules! shut { ($z:ident) => {{
    let t = $z.fp;
    $z.top = t.sub(3);
    let outer = *t.sub(1) as *const F;
    $z.tab = if UP { $z.up } else { outer };
    if UP {
        $z.up = outer;
    }
    $z.fp = *t.sub(2) as *mut u64;
}}; }
/// Everything that waits in this bracket ends at `p`: usually one or two entries. Comes first in a step, because `settle_many` starts the
/// step again.
macro_rules! settle { ($z:ident) => {{
    if unlikely($z.fp.add(2) < $z.top) {
        go!($z, F::settle_many)
    }
    put!($z, pos!($z.fp.add(1)), $z.p);
    put!($z, pos!($z.top), $z.p);
}}; }
/// Everything that waits in this statement ends at `$p`. There are always two entries below `fp` that may be written to.
macro_rules! settle_all { ($z:ident, $p:expr) => {{
    let p = $p;
    put!($z, pos!($z.top), p);
    put!($z, pos!($z.top.sub(1)), p);
    put!($z, pos!($z.top.sub(2)), p);
    let mut t = $z.top.sub(3);
    while unlikely(t > $z.fp) {
        put!($z, pos!(t), p);
        t = t.sub(1);
    }
}}; }
/// Calls something that may use the stack.
macro_rules! call { ($z:ident, $($e:tt)+) => {{
    (*$z.s()).top = $z.top;
    (*$z.s()).$($e)+
}}; }
macro_rules! bad { ($z:ident, $i:expr) => {{
    let i = (*$z.s()).fail($i);
    leave!($z, i)
}}; }
/// A statement ended with token `$i`; `top` is what it stood on. `q` and `c` belong to the token behind it.
macro_rules! next_statement { ($z:ident, $i:expr) => {{
    $z.fp = $z.top;
    if unlikely(lv!($z.top) >= PLAIN) {
        $z.p = $i;
        go!($z, F::unwind)
    }
    statement!($z)
}}; }
/// `a =` of a declaration behind `p`.
macro_rules! declarator { ($z:ident) => {{
    let to = $z.role.add($z.p + 1).cast::<u16>();
    if likely(to.read_unaligned() == c::ID as u16 | (c::EQ as u16) << 8) {
        to.write_unaligned(BIND as u16 | (INIT as u16) << 8);
        wait!($z, LOW, $z.p + 2);
        from_token!($z, $z.p + 3);
        operand!($z)
    }
    go!($z, F::declarator_rare)
}}; }
/// An object member starts behind `p`, `fp[1]` is written.
macro_rules! member { ($z:ident) => {{
    let to = $z.role.add($z.p + 1);
    let colon = if EVERY { *to.add(1) == c::COLON } else { $z.c == c::COLON as usize && $z.q == $z.p + 2 };
    if likely(colon && (*to).wrapping_sub(c::ID) <= c::NUM - c::ID) {
        *to = KEY;
        $z.top = $z.fp.add(2);
        at!($z.top, LOW, $z.p + 2);
        from_token!($z, $z.p + 3);
        operand!($z)
    }
    go!($z, F::member_rare)
}}; }
/// Behind something that ends in front of token `$i` and that no operator can follow.
macro_rules! whole { ($z:ident, $i:expr) => {{
    let i = $i;
    from_token!($z, i);
    if matches!($z.c as u8 ^ SELF, c::CM | c::CASE | c::EOF | c::RP | c::RB | c::RC | c::TT | c::COLON | c::SEMI | c::TM) {
        after!($z)
    }
    event_at!($z, i);
    other!($z)
}}; }
/// Whether a line certainly does not end between tokens `$i` and `$i + 1`: they touch, or there is one space.
macro_rules! no_line_behind { ($z:ident, $i:expr) => {{
    let s = $z.s();
    let two = (*s).spans.add($i);
    let end = (*two).end;
    let gap = (*two.add(1)).start - end;
    gap == 0 || gap == 1 && *(*s).src.add(end as usize) > b'\r'
}}; }
/// Opens the braces of a function at `$open`: what comes after them needs `fp`, `tab`, `up`, the context, and the two tokens that link to the end.
macro_rules! body { ($z:ident, $level:expr, $fun:expr, $anchor:expr, $open:expr, $ctx:expr) => {{
    let (fun, anchor, open, t) = ($fun, $anchor, $open, $z.top);
    *$z.role.add(open) = FNBODY;
    if UP {
        *t.add(1) = $z.up as u64;
    }
    *t.add(2) = $z.fp as u64;
    *t.add(3) = $z.tab as u64;
    at!(t.add(4), $ctx, anchor);
    at!(t.add(5), OPEN, fun);
    at!(t.add(6), $level, open);
    $z.top = t.add(6);
    $z.fp = $z.top;
    from_token!($z, open + 1);
}}; }
/// Directly behind an operand that ended with a closer: a template, or something that does not belong here.
macro_rules! behind { ($z:ident) => {{
    let i = (*$z.s()).before($z.p);
    if class_at!($z, i) == c::TPL {
        *$z.role.add(i) = TAGGED;
        from_token!($z, i + 1);
        after!($z)
    }
    i
}}; }
/// The statement ends in front of token `$i` without a semicolon.
macro_rules! end { ($z:ident, $own:expr, $i:expr) => {{
    let i = $i;
    settle_all!($z, i);
    if $own {
        put!($z, pos!($z.fp), i);
    }
    $z.top = $z.fp.sub($own as usize);
    from_token!($z, i);
    next_statement!($z, i - 1)
}}; }

const fn infix_after(level: u32) -> F {
    match level as u8 {
        c::OROR => F::after_oror, c::ANDAND => F::after_andand, c::BOR => F::after_bor, c::XOR => F::after_xor, c::BAND => F::after_band,
        c::EQL => F::after_eql, c::REL => F::after_rel, c::SHIFT => F::after_shift, c::ADD => F::after_add, _ => F::after_mul,
    }
}

steps! { z;
plain {
    // `<`, `instanceof` or `in` where `in` ends the expression.
    relation_no_in => {
        if k!((*z.s()), z.p) == KwIn {
            go!(z, F::leave)
        }
        go!(z, F::infix_rel)
    }
    power => {
        // Right associative, and nothing prefixed on its left
        if lv!(z.top) >= UNARY_LV {
            bad!(z, z.p)
        }
        wait!(z, c::POW as u32, z.p);
        same!(z)
    }
    question => {
        pop!(z, INFIX);
        open!(z, T_COND.as_ptr(), z.p);
        operand!(z)
    }
    cond_colon => {
        settle!(z);
        put!(z, pos!(z.fp), z.p);
        *z.role.add(z.p) = COND_C;
        shut!(z);
        wait!(z, LOW, z.p);
        operand!(z)
    }
    // `=` or `op=` behind `a` or `a.b`.
    assign => {
        if unlikely(class_at!(z, z.p - 1) | (c::ID ^ c::NAME) != c::NAME || lv!(z.top) >= INFIX) {
            go!(z, F::assign_rare)
        }
        wait!(z, LOW, z.p);
        same!(z)
    }
    // `=` or `op=` behind a closer or something else.
    assign_rare => {
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        let last = class_at!(z, z.p - 1);
        if unlikely(!(last == c::RB && class_at!(z, *z.link.add(z.p - 1) as usize) == c::LB) && last != c::ID) {
            go!(z, F::assign_to)
        }
        wait!(z, LOW, z.p);
        same!(z)
    }
    assign_to => {
        call!(z, target_of(z.p, *z.role.add(z.p)));
        wait!(z, LOW, z.p);
        same!(z)
    }
    // `(` of a call.
    call_open => {
        if z.c & 0x7F == c::RP as usize {
            // `f()`, `f(a)`, `f(a.b)`
            put!(z, z.p, z.q);
            put!(z, z.q, z.p);
            from_token!(z, z.q + 1);
            after!(z)
        }
        open!(z, T_ARGS.as_ptr(), z.p);
        operand!(z)
    }
    index_open => {
        if likely(z.c == c::RB as usize) {
            put!(z, z.p, z.q);
            put!(z, z.q, z.p);
            from_token!(z, z.q + 1);
            after!(z)
        }
        open!(z, T_INDEX.as_ptr(), z.p);
        operand!(z)
    }
    // More than two entries wait in this bracket: all but the first are done here, then the step for `p` starts again.
    settle_many => {
        while z.top > z.fp.add(1) {
            put!(z, pos!(z.top), z.p);
            z.top = z.top.sub(1);
        }
        jump!(z, *z.tab.add(class_at!(z, z.p) as usize))
    }
    // `)` or `]`.
    close => {
        settle!(z);
        let open = pos!(z.fp);
        put!(z, open, z.p);
        put!(z, z.p, open);
        shut!(z);
        after!(z)
    }
    comma_list => {
        settle!(z);
        z.top = z.fp.add(1);
        at!(z.top, LOW, z.p);
        same!(z)
    }
    // `f()`, `f(a, )`, `[a, ]`
    close_empty => {
        if unlikely(z.p - 1 != pos!(z.fp) && class_at!(z, z.p - 1) != SEP) {
            bad!(z, z.p)
        }
        go!(z, F::close)
    }
    // `[, a]`
    hole => {
        if unlikely(z.p - 1 != pos!(z.fp) && class_at!(z, z.p - 1) != SEP) {
            bad!(z, z.p)
        }
        go!(z, F::comma_list)
    }
    spread => {
        if unlikely(z.p - 1 != pos!(z.fp) && class_at!(z, z.p - 1) != SEP) {
            bad!(z, z.p)
        }
        wait!(z, LOW, z.p);
        same!(z)
    }
    comma_seq => {
        settle!(z);
        *z.role.add(z.p) = SEQ;
        z.top = z.fp.add(1);
        at!(z.top, LOW, z.p);
        same!(z)
    }
    comma_group => {
        if unlikely(matches!(z.c as u8 ^ SELF, c::RP | c::SPREAD)) {
            go!(z, F::group_is_params)
        }
        go!(z, F::comma_seq)
    }
    // `(a, )` and `(a, ...b)` are only legal in front of `=>`: the group is read again as parameters.
    group_is_params => {
        let open = pos!(z.fp);
        shut!(z);
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        (*z.s()).regroup(open, z.p);
        let i = call!(z, arrow_head(open));
        event_at!(z, i);
        go!(z, F::arrow)
    }
    comma_all => {
        *z.role.add(z.p) = SEQ;
        settle_all!(z, z.p);
        z.top = z.fp;
        wait!(z, LOW, z.p);
        same!(z)
    }
    group => {
        let next = z.c as u8;
        if next & 0x7F == c::RP || next == c::CM || next == c::SPREAD | SELF || EVERY && next == c::ID | SELF {
            go!(z, F::group_or_params)
        }
        *z.role.add(z.p) = GROUP;
        open!(z, T_GROUP.as_ptr(), z.p);
        operand!(z)
    }
    // `() =>`, `(...a) =>`, `(a, b) =>`
    group_or_params => {
        let mut i = z.p + 1;
        while class_at!(z, i) == c::ID && class_at!(z, i + 1) == c::CM {
            i += 2;
        }
        if (class_at!(z, i) == c::ID && class_at!(z, i + 1) == c::RP && class_at!(z, i + 2) == c::ARROW)
            || (i == z.p + 1 && matches!(class_at!(z, i), c::RP | c::SPREAD))
        {
            if lv!(z.top) >= INFIX {
                bad!(z, z.p)
            }
            let i = call!(z, arrow_head(z.p));
            event_at!(z, i);
            go!(z, F::arrow)
        }
        *z.role.add(z.p) = GROUP;
        open!(z, T_GROUP.as_ptr(), z.p);
        operand!(z)
    }
    array => {
        *z.role.add(z.p) = ARRAY;
        open!(z, T_ARRAY.as_ptr(), z.p);
        operand!(z)
    }
    object => {
        *z.role.add(z.p) = OBJECT;
        open!(z, T_OBJ.as_ptr(), z.p);
        member!(z)
    }
    comma_object => {
        settle!(z);
        at!(z.fp.add(1), LOW, z.p);
        member!(z)
    }
    member_rare => {
        z.top = z.fp.add(1);
        let i = call!(z, property(z.p + 1));
        if !matches!(class_at!(z, i), c::CM | c::RC) {
            bad!(z, i)
        }
        from_token!(z, i);
        after!(z)
    }
    unary => {
        *z.role.add(z.p) = UNARY;
        wait!(z, UNARY_LV, z.p);
        same!(z)
    }
    primary => {
        let free = lv!(z.top) < INFIX;
        let i = call!(z, primary(z.p, Lane::next(z.info, z.p).1 as u8 & 0x7F, free));
        if unlikely(i & WHOLE != 0) {
            whole!(z, i & !WHOLE)
        }
        from_token!(z, i);
        after!(z)
    }
    // Only where every token is visited: a name, a literal.
    leaf => {
        after!(z)
    }
    leaf_statement => {
        if z.c == (c::COLON | SELF) as usize && class_at!(z, z.p) == c::ID {
            *z.role.add(z.p) = LABEL;
            *z.role.add(z.p + 1) = LABEL_COLON;
            z.p += 1;
            wait!(z, PLAIN, z.p);
            z.fp = z.top;
            from_token!(z, z.p + 1);
            statement!(z)
        }
        after!(z)
    }
    // `.a`, the operand in front took several steps.
    dot => {
        if unlikely(class_at!(z, z.p + 1) != c::NAME) {
            bad!(z, z.p + 1)
        }
        if EVERY {
            from_token!(z, z.p + 2);
            after!(z)
        }
        same!(z)
    }
    optional => {
        if unlikely(!matches!(class_at!(z, z.p + 1), c::QNAME | c::LP | c::LB)) {
            bad!(z, z.p + 1)
        }
        if EVERY && class_at!(z, z.p + 1) == c::QNAME {
            from_token!(z, z.p + 2);
        }
        // Whatever follows, it is not assignable
        next!(z, *z.tab.add(D + (z.c & 0x7F)))
    }
    tagged => {
        *z.role.add(z.p) = TAGGED;
        after!(z)
    }
    tagged_long => {
        let i = call!(z, template(z.p, TAG_HEAD));
        from_token!(z, i);
        after!(z)
    }
    postfix => {
        if unlikely(!no_line_behind!(z, z.p - 1)) {
            go!(z, F::postfix_apart)
        }
        go!(z, F::postfix_here)
    }
    postfix_apart => {
        if (*z.s()).nl(z.p) {
            other!(z)
        }
        go!(z, F::postfix_here)
    }
    postfix_here => {
        if unlikely(!matches!(class_at!(z, z.p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC)) {
            bad!(z, z.p)
        }
        if unlikely(matches!(class_at!(z, z.p + 1), c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC | c::TPL)) {
            event_at!(z, z.p + 1);
            other!(z)
        }
        after!(z)
    }
    arrow_name => {
        if EVERY && class_at!(z, z.p - 1) == c::RP {
            go!(z, F::arrow_group)
        }
        if lv!(z.top) >= INFIX || class_at!(z, z.p - 1) != c::ID {
            bad!(z, z.p)
        }
        *z.role.add(z.p - 1) = BIND;
        go!(z, F::arrow)
    }
    arrow_group => {
        let open = *z.link.add(z.p - 1) as usize;
        if lv!(z.top) >= INFIX || class_at!(z, z.p - 1) != c::RP || class_at!(z, open) != GROUP || !(*z.s()).alone(open) {
            bad!(z, z.p)
        }
        (*z.s()).regroup(open, z.p);
        let i = call!(z, arrow_head(open));
        event_at!(z, i);
        go!(z, F::arrow)
    }
    // `p` is `=>`.
    arrow => {
        if unlikely(!no_line_behind!(z, z.p - 1)) {
            go!(z, F::arrow_apart)
        }
        go!(z, F::arrow_here)
    }
    arrow_apart => {
        if (*z.s()).nl(z.p) {
            bad!(z, z.p)
        }
        go!(z, F::arrow_here)
    }
    arrow_here => {
        if z.c as u8 == c::LC | SELF {
            let old = (*z.s()).ctx;
            (*z.s()).ctx = old & AWAIT_CTX;
            body!(z, L_ARROW, z.p, z.p, z.p + 1, old);
            statement!(z)
        }
        wait!(z, LOW, z.p);
        same!(z)
    }
    // `}` of a function, or of a block that was read on its own.
    body_end => {
        let level = lv!(z.top);
        let open = pos!(z.top);
        if level == L_CLAUSE {
            leave!(z, z.p)
        }
        if level > L_BLOCK {
            bad!(z, z.p)
        }
        put!(z, open, z.p);
        put!(z, z.p, open);
        let i = z.p + 1;
        if level == L_BLOCK {
            leave!(z, i)
        }
        let t = z.top;
        put!(z, pos!(t.sub(1)), i);
        put!(z, pos!(t.sub(2)), i);
        (*z.s()).ctx = lv!(t.sub(2));
        z.top = t.sub(6);
        if level == L_DECL {
            next_statement!(z, z.p)
        }
        z.tab = *t.sub(3) as *const F;
        z.fp = *t.sub(4) as *mut u64;
        if UP {
            z.up = *t.sub(5) as *const F;
        }
        if level == L_ARROW {
            whole!(z, i)
        }
        after!(z)
    }
    leave => {
        settle_all!(z, z.p);
        leave!(z, z.p)
    }
    done => {
        leave!(z, z.p)
    }
    done_behind => {
        let i = (*z.s()).before(z.p);
        leave!(z, i)
    }
    wrong => {
        bad!(z, z.p)
    }
    wrong_or_tagged => {
        let i = behind!(z);
        bad!(z, i)
    }
    leave_or_tagged => {
        let i = behind!(z);
        settle_all!(z, i);
        leave!(z, i)
    }
    // What waits for the end of a statement that ended with token `p`: `return`, `if`, `else`, loops.
    unwind => {
        let i = z.p + 1;
        loop {
            let level = lv!(z.top);
            if level < PLAIN {
                break;
            }
            if level == STOP {
                leave!(z, i)
            }
            if level == IF_THEN && z.c as u8 == c::ELSE | SELF {
                *z.top.cast::<u32>().add(1) = PLAIN;
                wait!(z, PLAIN, i);
                from_token!(z, i + 1);
                break;
            }
            put!(z, pos!(z.top), i);
            z.top = z.top.sub(1);
        }
        z.fp = z.top;
        statement!(z)
    }
    block_open => {
        wait!(z, OPEN, z.p);
        z.fp = z.top;
        statement!(z)
    }
    block_end => {
        if unlikely(lv!(z.top) != OPEN) {
            go!(z, F::body_end)
        }
        let open = pos!(z.top);
        put!(z, open, z.p);
        put!(z, z.p, open);
        z.top = z.top.sub(1);
        next_statement!(z, z.p)
    }
    head_end => {
        settle!(z);
        let open = pos!(z.fp);
        put!(z, open, z.p);
        put!(z, z.p, open);
        z.top = z.fp.sub(1);
        z.fp = z.top;
        statement!(z)
    }
    var => {
        wait!(z, PLAIN, z.p);
        z.fp = z.top;
        z.tab = T_DECL.as_ptr();
        declarator!(z)
    }
    let_ => {
        if class_at!(z, z.p + 1) == c::ID || {
            let next = k!((*z.s()), z.p + 1);
            is!(next, IDENTISH) || next == LBrace || next == LBracket
        } {
            *z.role.add(z.p) = VAR;
            go!(z, F::var)
        }
        go!(z, F::statement_rare)
    }
    comma_declaration => {
        *z.role.add(z.p) = DSEP;
        settle_all!(z, z.p);
        z.top = z.fp;
        wait!(z, LOW, z.p);
        declarator!(z)
    }
    declarator_rare => {
        let mut i = z.p + 1;
        if class_at!(z, i) == c::ID {
            *z.role.add(i) = BIND;
            i += 1;
        } else {
            i = call!(z, binding_rare(i));
        }
        if class_at!(z, i) == c::EQ {
            *z.role.add(i) = INIT;
            wait!(z, LOW, i);
            from_token!(z, i + 1);
            operand!(z)
        }
        whole!(z, i)
    }
    return_ => {
        if unlikely(matches!(z.c as u8 ^ SELF, c::SEMI | c::RC | c::EOF) || !no_line_behind!(z, z.p)) {
            go!(z, F::return_rare)
        }
        wait!(z, PLAIN, z.p);
        z.fp = z.top;
        z.tab = T_RETURN.as_ptr();
        operand!(z)
    }
    return_rare => {
        if matches!(z.c as u8 ^ SELF, c::SEMI | c::RC | c::EOF) || (*z.s()).nl(z.p + 1) {
            let i = (*z.s()).semicolon(z.p + 1);
            put!(z, z.p, i);
            from_token!(z, i);
            next_statement!(z, i - 1)
        }
        wait!(z, PLAIN, z.p);
        z.fp = z.top;
        z.tab = T_RETURN.as_ptr();
        operand!(z)
    }
    throw => {
        if unlikely(!no_line_behind!(z, z.p)) && (*z.s()).nl(z.p + 1) {
            bad!(z, z.p + 1)
        }
        wait!(z, PLAIN, z.p);
        z.fp = z.top;
        z.tab = T_RETURN.as_ptr();
        operand!(z)
    }
    for_ => {
        let i = call!(z, for_head(z.p));
        wait!(z, PLAIN, z.p);
        z.fp = z.top;
        from_token!(z, i);
        statement!(z)
    }
    jump_ => {
        if unlikely(z.c as u8 != c::SEMI | SELF) {
            go!(z, F::statement_rare)
        }
        let i = z.p + 2;
        put!(z, z.p, i);
        from_token!(z, i);
        next_statement!(z, i - 1)
    }
    label => {
        if class_at!(z, z.p - 1) != c::ID {
            bad!(z, z.p)
        }
        *z.role.add(z.p - 1) = LABEL;
        *z.role.add(z.p) = LABEL_COLON;
        wait!(z, PLAIN, z.p);
        z.fp = z.top;
        statement!(z)
    }
    statement_rare => {
        let x = Lane::next(z.info, z.p).1 as u8 & 0x7F;
        let i = call!(z, stmt_rare(z.p, x));
        if i == EXPRESSION {
            jump!(z, T_STMT[B + x as usize])
        }
        from_token!(z, i);
        next_statement!(z, i - 1)
    }
    end_of_file => {
        if lv!(z.top) != L_PROGRAM {
            bad!(z, z.p)
        }
        leave!(z, z.p)
    }
    clause_end => {
        if lv!(z.top) != L_CLAUSE {
            bad!(z, z.p)
        }
        leave!(z, z.p)
    }
    enter_operand => {
        operand!(z)
    }
    enter_member => {
        member!(z)
    }
    enter_statement => {
        statement!(z)
    }
}
families {
    LEVEL: u32 [infix_oror = 19, infix_andand = 20, infix_bor = 21, infix_xor = 22, infix_band = 23, infix_eql = 24, infix_rel = 25,
        infix_shift = 26, infix_add = 27, infix_mul = 28] => {
        if unlikely(lv!(z.top) >= LEVEL) {
            go!(z, const { infix_after(LEVEL) })
        }
        wait!(z, LEVEL, z.p);
        same!(z)
    }
    // The operator in front holds at least as tightly.
    LEVEL: u32 [after_oror = 19, after_andand = 20, after_bor = 21, after_xor = 22, after_band = 23, after_eql = 24, after_rel = 25,
        after_shift = 26, after_add = 27, after_mul = 28] => {
        pop!(z, LEVEL);
        wait!(z, LEVEL, z.p);
        same!(z)
    }
    DECL: bool [function_expression = false, function_declaration = true] => {
        let old = (*z.s()).ctx;
        let i = call!(z, function_head(z.p, if DECL { FN_DECL } else { FN_EXPR }));
        if unlikely(class_at!(z, i) != c::LC) {
            bad!(z, i)
        }
        body!(z, if DECL { L_DECL } else { L_EXPR }, z.p, z.p, i, old);
        statement!(z)
    }
    // `;`. `OWN`: `fp` is an entry of this statement, `return` or `var`.
    OWN: bool [semicolon = false, semicolon_own = true] => {
        settle_all!(z, z.p);
        if OWN {
            put!(z, pos!(z.fp), z.p + 1);
        }
        z.top = z.fp.sub(OWN as usize);
        next_statement!(z, z.p)
    }
    OWN: bool [end_here = false, end_here_own = true] => {
        end!(z, OWN, z.p)
    }
    // Something that does not continue the expression: legal on a new line.
    OWN: bool [new_line = false, new_line_own = true] => {
        let s = z.s();
        // The usual case first
        let end = (*(*s).spans.add(z.p).sub(1)).end;
        if unlikely(*(*s).src.add(end as usize) != b'\n') {
            go!(z, if OWN { F::new_line_apart_own } else { F::new_line_apart })
        }
        end!(z, OWN, z.p)
    }
    OWN: bool [new_line_apart = false, new_line_apart_own = true] => {
        if !(*z.s()).nl(z.p) {
            bad!(z, z.p)
        }
        end!(z, OWN, z.p)
    }
    OWN: bool [new_line_or_tagged = false, new_line_or_tagged_own = true] => {
        let i = behind!(z);
        if !(*z.s()).nl(i) {
            bad!(z, i)
        }
        end!(z, OWN, i)
    }
    LEVEL: u32 [head_if = 9, head_loop = 8] => {
        let i = z.p + 1;
        if unlikely(class_at!(z, i) != c::LP) {
            bad!(z, i)
        }
        *z.role.add(i) = HEAD;
        let t = z.top;
        at!(t.add(1), LEVEL, z.p);
        *t.add(2) = i as u64;
        *t.add(3) = i as u64;
        z.fp = t.add(2);
        z.top = t.add(3);
        z.tab = T_HEAD.as_ptr();
        from_token!(z, i + 1);
        operand!(z)
    }
}
}
const _: () = assert!(IF_THEN == 9 && PLAIN == 8 && INFIX == 19 && c::MUL == 28);

/// What all places in an expression have in common; `other` is for events that do not continue it.
const fn expression(other: F, other_behind: F) -> T {
    let mut t = [other; 768];
    let mut i = 0;
    while i < 128 {
        t[B + i] = F::primary;
        t[C + i] = other_behind;
        i += 1;
    }
    t[B + c::LP as usize] = F::group;
    t[B + c::LB as usize] = F::array;
    t[B + c::LC as usize] = F::object;
    t[B + c::UNOP as usize] = F::unary;
    t[B + c::ADD as usize] = F::unary;
    t[B + c::FN as usize] = F::function_expression;
    if EVERY {
        let mut i = c::TPL as usize;
        while i <= c::THIS as usize {
            t[B + i] = F::leaf;
            i += 1;
        }
    }
    let mut from = A;
    loop {
        macro_rules! m { ($($x:ident => $f:ident),+ $(,)?) => { $(t[from + c::$x as usize] = F::$f;)+ } }
        m! {
            OROR => infix_oror, ANDAND => infix_andand, BOR => infix_bor, XOR => infix_xor, BAND => infix_band, EQL => infix_eql,
            REL => infix_rel, SHIFT => infix_shift, ADD => infix_add, MUL => infix_mul, POW => power, QUES => question, LP => call_open,
            LB => index_open, DOT => dot, QDOT => optional, TPL => tagged, TH => tagged_long, INCDEC => postfix,
        }
        t[from + c::EQ as usize] = if from == A || EVERY { F::assign } else { F::assign_rare };
        t[from + c::ASOP as usize] = t[from + c::EQ as usize];
        t[from + c::ARROW as usize] = if from == A || EVERY { F::arrow_name } else { F::arrow_group };
        if from == D {
            break;
        }
        from = D;
    }
    t
}
/// The same with an entry for one class behind an operand of either sort.
const fn with(mut t: T, x: u8, f: F) -> T {
    t[A + x as usize] = f;
    t[D + x as usize] = f;
    t
}
const fn starting(mut t: T, x: u8, f: F) -> T {
    t[B + x as usize] = f;
    t
}
const fn statements(own: bool, comma: F) -> T {
    let t = if own { expression(F::new_line_own, F::new_line_or_tagged_own) } else { expression(F::new_line, F::new_line_or_tagged) };
    let t = with(t, c::SEMI, if own { F::semicolon_own } else { F::semicolon });
    let end = if own { F::end_here_own } else { F::end_here };
    let t = with(t, c::RC, end);
    let t = with(t, c::EOF, end);
    with(t, c::CM, comma)
}
static T_STMT: T = {
    let mut t = statements(false, F::comma_all);
    let mut i = 0;
    while i < 128 {
        t[S + i] = t[A + i];
        t[R + i] = F::statement_rare;
        i += 1;
    }
    t[S + c::COLON as usize] = F::label;
    if EVERY {
        let mut i = c::TPL as usize;
        while i <= c::THIS as usize {
            t[R + i] = F::leaf_statement;
            i += 1;
        }
    }
    macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[R + c::$x as usize] = $f;)+ } }
    m! {
        LP => t[B + c::LP as usize], LB => t[B + c::LB as usize], UNOP => t[B + c::UNOP as usize], ADD => t[B + c::ADD as usize],
        TH => F::primary, INCDEC => F::primary, NEW => F::primary, SUPER => F::primary,
        LC => F::block_open, RC => F::block_end, VAR => F::var, LET => F::let_, IF => F::head_if, WHILE => F::head_loop,
        WITH => F::head_loop, RETURN => F::return_, THROW => F::throw, FN => F::function_declaration, FOR => F::for_, BREAK => F::jump_,
        CONTINUE => F::jump_, EOF => F::end_of_file, CASE => F::clause_end, DEFAULT => F::clause_end,
    }
    t
};
static T_DECL: T = statements(true, F::comma_declaration);
static T_RETURN: T = statements(true, F::comma_all);
const WRONG: T = expression(F::wrong, F::wrong_or_tagged);
static T_ARGS: T = starting(starting(with(with(WRONG, c::CM, F::comma_list), c::RP, F::close), c::RP, F::close_empty), c::SPREAD, F::spread);
static T_ARRAY: T =
    starting(starting(starting(with(with(WRONG, c::CM, F::comma_list), c::RB, F::close), c::RB, F::close_empty), c::SPREAD, F::spread), c::CM, F::hole);
static T_INDEX: T = with(with(WRONG, c::CM, F::comma_seq), c::RB, F::close);
static T_GROUP: T = with(with(WRONG, c::CM, F::comma_group), c::RP, F::close);
/// `(a)` where no arrow function can be.
static T_PAREN: T = with(with(WRONG, c::CM, F::comma_seq), c::RP, F::close);
static T_HEAD: T = with(with(WRONG, c::CM, F::comma_seq), c::RP, F::head_end);
static T_OBJ: T = with(with(WRONG, c::CM, F::comma_object), c::RC, F::close);
static T_COND: T = with(WRONG, c::COLON, F::cond_colon);
const LEAVE: T = expression(F::leave, F::leave_or_tagged);
const LEAVE_SEQ: T = with(LEAVE, c::CM, F::comma_all);
static T_SEQ: T = LEAVE_SEQ;
static T_ONE: T = LEAVE;
static T_SEQ_NO_IN: T = with(LEAVE_SEQ, c::REL, F::relation_no_in);
static T_ONE_NO_IN: T = with(LEAVE, c::REL, F::relation_no_in);
/// Outside of a bracket that was read on its own.
static T_DONE: T = {
    let mut t = [F::done; 768];
    let mut i = 0;
    while i < 128 {
        t[C + i] = F::done_behind;
        i += 1;
    }
    t
};

impl Cx {
    /// Runs the engine from `first` at token `i` on the entries up to `top`, returns where it stopped.
    unsafe fn engine(&mut self, first: F, i: usize, top: *mut u64, fp: *mut u64, tab: *const F, up: *const F) -> usize {
        unsafe {
            let outer = self.top;
            // The eight bytes in front of the lane hold a pointer to this parser. Every start of the engine writes its own: the compiler
            // may otherwise assume that the steps leave alone what `&mut self` refers to.
            let me: *mut Cx = self;
            (*me).info.cast_mut().cast::<u8>().sub(8).cast::<*mut Cx>().write(me);
            let mut z = St { role: self.role, link: self.link, info: self.info, p: i.wrapping_sub(1), q: 0, c: 0, h: F::wrong, top, fp, tab, up, f: first };
            refresh!(z);
            let q = enter!(z, first);
            self.top = outer;
            q
        }
    }

    /// Where the simple operand in front of event `p` starts.
    #[cold]
    unsafe fn before(&self, p: usize) -> usize {
        unsafe {
            for hop in [5, 3, 1] {
                if p >= hop && Lane::next(self.info, p - hop) == (p, get!(self, p) as usize) {
                    return p - hop;
                }
            }
            p
        }
    }
    /// Statements on an entry of their own.
    unsafe fn statements(&mut self, p: usize, level: u32, i: usize) -> usize {
        unsafe {
            let t = self.top;
            let nobody = self.n as u64 + 60;
            *t.add(1) = nobody;
            *t.add(2) = nobody;
            at!(t.add(3), level, i);
            self.engine(F::enter_statement, p, t.add(3), t.add(3), T_STMT.as_ptr(), T_DONE.as_ptr())
        }
    }
    /// An expression, up to whatever ends it.
    unsafe fn expression(&mut self, p: usize, tab: &'static T) -> usize {
        unsafe {
            let t = self.top;
            let nobody = self.n as u64 + 60;
            *t.add(1) = nobody;
            *t.add(2) = nobody;
            *t.add(3) = nobody;
            self.engine(F::enter_operand, p, t.add(3), t.add(3), tab.as_ptr(), T_DONE.as_ptr())
        }
    }
    /// A bracket at `open` on its own.
    unsafe fn bracket(&mut self, first: F, open: usize, tab: &'static T) -> usize {
        unsafe {
            let t = self.top;
            *t.add(1) = 0;
            *t.add(2) = T_DONE.as_ptr() as u64;
            *t.add(3) = open as u64;
            *t.add(4) = open as u64;
            self.engine(first, open + 1, t.add(4), t.add(3), tab.as_ptr(), T_DONE.as_ptr())
        }
    }

    /// An assignment expression, up to whatever ends it.
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &T_ONE) }
    }
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &T_SEQ) }
    }
    /// The same where `in` ends the expression.
    unsafe fn one_no_in(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &T_ONE_NO_IN) }
    }
    unsafe fn seq_no_in(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &T_SEQ_NO_IN) }
    }
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &T_ARGS) }
    }
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &T_ARRAY) }
    }
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &T_INDEX) }
    }
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_member, open, &T_OBJ) }
    }
    /// `(a)` where no arrow function can be.
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe { self.bracket(F::enter_operand, open, &T_PAREN) }
    }
}
