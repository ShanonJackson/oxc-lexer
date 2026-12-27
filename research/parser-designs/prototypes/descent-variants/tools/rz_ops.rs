    // ------------------------------------------------------------------------------------------ the engine
}

/// What the parser is in the middle of, in registers.
#[derive(Clone, Copy)]
struct St {
    s: *mut Rz,
    role: *mut u8,
    link: *mut u32,
    act: *const u8,
    skip: *const u8,
    p: usize,
    /// The last waiting entry, and the entry that the current statement or bracket stands on.
    top: *mut u64,
    fp: *mut u64,
    /// What to do about the next token, by its class: the place in the grammar.
    tab: *const F,
    x: usize,
}
/// One step of the parser. Steps do not return, they jump to the next one.
type Step = unsafe extern "rust-preserve-none" fn(*mut Rz, *mut u8, *mut u32, *const u8, *const u8, usize, *mut u64, *mut u64, *const F, usize) -> usize;
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct F(Step);

/// Parts of a table, chosen by the way a token is reached.
/// The class behind a simple operand
const A: usize = 0;
/// A token where an operand should start
const B: usize = 128;
/// A simple operand, or the class of a token, behind a closer or another operand that took several steps
const C: usize = 256;
const D: usize = 384;
/// The class behind a simple operand that starts a statement, or a token that starts one
const S: usize = 512;
const R: usize = 640;
type T = [F; 768];

/// Levels of waiting entries, `level << 32 | position`. Below `PLAIN`: what holds statements or an expression.
const OPEN: u32 = 0;
const L_DECL: u32 = 1;
const L_EXPR: u32 = 2;
const L_ARROW: u32 = 3;
const L_BLOCK: u32 = 4;
const L_CLAUSE: u32 = 5;
const L_PROGRAM: u32 = 6;
/// What ends with the statement in it. An `if` may have an `else`.
const PLAIN: u32 = 8;
const IF_THEN: u32 = 9;
const STOP: u32 = 10;
/// Whatever ends where an assignment expression ends, then the infix operators at their class.
const LOW: u32 = 18;
const INFIX: u32 = c::OROR as u32;
const UNARY_LV: u32 = 33;

macro_rules! step {
    ($(#[$m:meta])* $name:ident $(<$(const $g:ident: $t:ty),+>)?, $z:ident => $body:block) => {
        $(#[$m])*
        unsafe extern "rust-preserve-none" fn $name $(<$(const $g: $t),+>)? (
            s: *mut Rz, role: *mut u8, link: *mut u32, act: *const u8, skip: *const u8, p: usize, top: *mut u64, fp: *mut u64, tab: *const F, x: usize,
        ) -> usize {
            #[allow(unused_mut)]
            let mut $z = St { s, role, link, act, skip, p, top, fp, tab, x };
            unsafe { $body }
        }
    };
}
macro_rules! go { ($z:ident, $f:expr) => { become $f($z.s, $z.role, $z.link, $z.act, $z.skip, $z.p, $z.top, $z.fp, $z.tab, $z.x) }; }
/// An operand starts at `p`.
macro_rules! operand { ($z:ident) => {{
    let a = *$z.act.add($z.p) as usize;
    $z.p += *$z.skip.add($z.p) as usize;
    $z.x = a;
    go!($z, (*$z.tab.add(a)).0)
}}; }
/// An operand ended in front of `p`.
macro_rules! after { ($z:ident) => {{
    let a = *$z.act.add($z.p) as usize;
    $z.x = a;
    go!($z, (*$z.tab.add(a + C)).0)
}}; }
/// A statement starts at `p`; `tab` is `T_STMT` and `fp` is `top`.
macro_rules! statement { ($z:ident) => {{
    let a = *$z.act.add($z.p) as usize;
    $z.p += *$z.skip.add($z.p) as usize;
    $z.x = a;
    go!($z, (*$z.tab.add(a + S)).0)
}}; }
/// `p` is a token that does not continue the expression.
macro_rules! other { ($z:ident) => { go!($z, (*$z.tab).0) }; }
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
    *t.add(2) = $z.tab as u64;
    *t.add(3) = $i as u64;
    *t.add(4) = $i as u64;
    $z.fp = t.add(3);
    $z.top = t.add(4);
    $z.tab = $tab;
}}; }
macro_rules! shut { ($z:ident) => {{
    let t = $z.fp;
    $z.top = t.sub(3);
    $z.tab = *t.sub(1) as *const F;
    $z.fp = *t.sub(2) as *mut u64;
}}; }
/// Everything that waits in this bracket ends at `p`.
macro_rules! settle { ($z:ident) => {{
    put!($z, pos!($z.fp.add(1)), $z.p);
    put!($z, pos!($z.top), $z.p);
    let mut t = $z.fp.add(2);
    while unlikely(t < $z.top) {
        put!($z, pos!(t), $z.p);
        t = t.add(1);
    }
}}; }
/// Everything that waits in this statement ends at `p`. There are always two entries below `fp` that may be written to.
macro_rules! settle_all { ($z:ident) => {{
    put!($z, pos!($z.top), $z.p);
    put!($z, pos!($z.top.sub(1)), $z.p);
    put!($z, pos!($z.top.sub(2)), $z.p);
    let mut t = $z.top.sub(3);
    while unlikely(t > $z.fp) {
        put!($z, pos!(t), $z.p);
        t = t.sub(1);
    }
}}; }
/// Calls something that may use the stack.
macro_rules! call { ($z:ident, $($e:tt)+) => {{
    (*$z.s).top = $z.top;
    (*$z.s).$($e)+
}}; }
macro_rules! bad { ($z:ident, $i:expr) => { return (*$z.s).fail($i) }; }
/// A statement ended in front of `p`; `top` is what it stood on.
macro_rules! next_statement { ($z:ident) => {{
    $z.fp = $z.top;
    $z.tab = T_STMT.as_ptr();
    if lv!($z.top) >= PLAIN {
        go!($z, unwind)
    }
    statement!($z)
}}; }
/// `a =` of a declaration at `p`.
macro_rules! declarator { ($z:ident) => {{
    let to = $z.role.add($z.p).cast::<u16>();
    if likely(to.read_unaligned() == c::ID as u16 | (c::EQ as u16) << 8) {
        to.write_unaligned(BIND as u16 | (INIT as u16) << 8);
        wait!($z, LOW, $z.p + 1);
        $z.p += 2;
        operand!($z)
    }
    go!($z, declarator_rare)
}}; }
/// An object member starts at `p`, `fp[1]` is written.
macro_rules! member { ($z:ident) => {{
    let to = $z.role.add($z.p);
    if likely(*to.add(1) == c::COLON && (*to).wrapping_sub(c::ID) <= c::NUM - c::ID) {
        *to = KEY;
        $z.top = $z.fp.add(2);
        at!($z.top, LOW, $z.p + 1);
        $z.p += 2;
        operand!($z)
    }
    go!($z, member_rare)
}}; }

step!(infix<const LEVEL: u32>, z => {
    pop!(z, LEVEL);
    wait!(z, LEVEL, z.p);
    z.p += 1;
    operand!(z)
});
/// `<`, `instanceof` or `in` where `in` ends the expression.
step!(relation_no_in, z => {
    if k!((*z.s), z.p) == KwIn {
        go!(z, leave)
    }
    go!(z, infix::<{ c::REL as u32 }>)
});
step!(power, z => {
    // Right associative, and nothing prefixed on its left
    if lv!(z.top) >= UNARY_LV {
        bad!(z, z.p)
    }
    wait!(z, c::POW as u32, z.p);
    z.p += 1;
    operand!(z)
});
step!(question, z => {
    pop!(z, INFIX);
    open!(z, T_COND.as_ptr(), z.p);
    z.p += 1;
    operand!(z)
});
step!(cond_colon, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    *z.role.add(z.p) = COND_C;
    shut!(z);
    wait!(z, LOW, z.p);
    z.p += 1;
    operand!(z)
});
/// `=` or `op=` behind `a` or `a.b`.
step!(assign, z => {
    if unlikely(class_at!(z, z.p - 1) | (c::ID ^ c::NAME) != c::NAME || lv!(z.top) >= INFIX) {
        go!(z, assign_rare)
    }
    wait!(z, LOW, z.p);
    z.p += 1;
    operand!(z)
});
/// `=` or `op=` behind a closer or something else.
step!(assign_rare, z => {
    if lv!(z.top) >= INFIX {
        bad!(z, z.p)
    }
    let last = class_at!(z, z.p - 1);
    if !(last == c::RB && class_at!(z, *z.link.add(z.p - 1) as usize) == c::LB) && last != c::ID {
        call!(z, target_of(z.p, *z.role.add(z.p)));
    }
    wait!(z, LOW, z.p);
    z.p += 1;
    operand!(z)
});
/// `(` of a call.
step!(call_open, z => {
    let q = z.p + 1;
    if *z.act.add(q) & 0x7F == c::RP {
        // `f()`, `f(a)`, `f(a.b)`
        let q = q + *z.skip.add(q) as usize;
        put!(z, z.p, q);
        put!(z, q, z.p);
        z.p = q + 1;
        after!(z)
    }
    open!(z, T_ARGS.as_ptr(), z.p);
    z.p = q;
    operand!(z)
});
step!(index_open, z => {
    let q = z.p + 1;
    if *z.act.add(q) == c::RB {
        let q = q + *z.skip.add(q) as usize;
        put!(z, z.p, q);
        put!(z, q, z.p);
        z.p = q + 1;
        after!(z)
    }
    open!(z, T_INDEX.as_ptr(), z.p);
    z.p = q;
    operand!(z)
});
/// `)` or `]`.
step!(close, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    z.p += 1;
    after!(z)
});
step!(comma_list, z => {
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    z.p += 1;
    operand!(z)
});
/// `f()`, `f(a, )`, `[a, ]`
step!(close_empty, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && class_at!(z, z.p - 1) != SEP) {
        bad!(z, z.p)
    }
    go!(z, close)
});
/// `[, a]`
step!(hole, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && class_at!(z, z.p - 1) != SEP) {
        bad!(z, z.p)
    }
    go!(z, comma_list)
});
step!(spread, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && class_at!(z, z.p - 1) != SEP) {
        bad!(z, z.p)
    }
    wait!(z, LOW, z.p);
    z.p += 1;
    operand!(z)
});
step!(comma_seq, z => {
    *z.role.add(z.p) = SEQ;
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    z.p += 1;
    operand!(z)
});
step!(comma_group, z => {
    if unlikely(matches!(*z.act.add(z.p + 1) ^ SELF, c::RP | c::SPREAD)) {
        // Only legal in front of `=>`: the group is read again as parameters.
        let open = pos!(z.fp);
        shut!(z);
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        (*z.s).regroup(open, z.p);
        z.p = call!(z, arrow_head(open));
        go!(z, arrow)
    }
    go!(z, comma_seq)
});
step!(comma_all, z => {
    *z.role.add(z.p) = SEQ;
    settle_all!(z);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    z.p += 1;
    operand!(z)
});
step!(group, z => {
    let next = *z.act.add(z.p + 1);
    if next & 0x7F == c::RP || next == c::CM || next == c::SPREAD | SELF {
        // `() =>`, `(...a) =>`, `(a, b) =>`
        let mut q = z.p + 1;
        while *z.act.add(q) == c::CM && *z.skip.add(q) == 1 && *z.role.add(q) == c::ID {
            q += 2;
        }
        let y = *z.act.add(q);
        if (y == c::RP && *z.skip.add(q) == 1 && *z.role.add(q) == c::ID && *z.act.add(q + 2) == c::ARROW | SELF)
            || (q == z.p + 1 && (y == c::RP | SELF || y == c::SPREAD | SELF))
        {
            if lv!(z.top) >= INFIX {
                bad!(z, z.p)
            }
            z.p = call!(z, arrow_head(z.p));
            go!(z, arrow)
        }
    }
    *z.role.add(z.p) = GROUP;
    open!(z, T_GROUP.as_ptr(), z.p);
    z.p += 1;
    operand!(z)
});
step!(array, z => {
    *z.role.add(z.p) = ARRAY;
    open!(z, T_ARRAY.as_ptr(), z.p);
    z.p += 1;
    operand!(z)
});
step!(object, z => {
    *z.role.add(z.p) = OBJECT;
    open!(z, T_OBJ.as_ptr(), z.p);
    z.p += 1;
    member!(z)
});
step!(comma_object, z => {
    settle!(z);
    at!(z.fp.add(1), LOW, z.p);
    z.p += 1;
    member!(z)
});
step!(member_rare, z => {
    z.top = z.fp.add(1);
    z.p = call!(z, property(z.p));
    if !matches!(class_at!(z, z.p), c::CM | c::RC) {
        bad!(z, z.p)
    }
    after!(z)
});
step!(unary, z => {
    *z.role.add(z.p) = UNARY;
    wait!(z, UNARY_LV, z.p);
    z.p += 1;
    operand!(z)
});
/// Behind something no operator can follow.
macro_rules! whole { ($z:ident) => {{
    if matches!(*$z.act.add($z.p) ^ SELF, c::CM | c::CASE | c::EOF | c::RP | c::RB | c::RC | c::TT | c::COLON | c::SEMI | c::TM) {
        after!($z)
    }
    other!($z)
}}; }
step!(primary, z => {
    let free = lv!(z.top) < INFIX;
    let q = call!(z, primary(z.p, *z.act.add(z.p) & 0x7F, free));
    if q & WHOLE != 0 {
        z.p = q & !WHOLE;
        whole!(z)
    }
    z.p = q;
    after!(z)
});
step!(dot, z => {
    if unlikely(class_at!(z, z.p + 1) != c::NAME) {
        bad!(z, z.p + 1)
    }
    z.p += 2;
    after!(z)
});
step!(optional, z => {
    match class_at!(z, z.p + 1) {
        c::QNAME => z.p += 2,
        c::LP | c::LB => z.p += 1,
        _ => bad!(z, z.p + 1),
    }
    after!(z)
});
step!(tagged, z => {
    *z.role.add(z.p) = TAGGED;
    z.p += 1;
    after!(z)
});
step!(tagged_long, z => {
    z.p = call!(z, template(z.p, TAG_HEAD));
    after!(z)
});
step!(postfix, z => {
    if (*z.s).nl(z.p) {
        other!(z)
    }
    if !matches!(class_at!(z, z.p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
        bad!(z, z.p)
    }
    z.p += 1;
    if matches!(class_at!(z, z.p), c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC | c::TPL) {
        other!(z)
    }
    after!(z)
});
step!(arrow_name, z => {
    if lv!(z.top) >= INFIX || class_at!(z, z.p - 1) != c::ID {
        bad!(z, z.p)
    }
    *z.role.add(z.p - 1) = BIND;
    go!(z, arrow)
});
step!(arrow_group, z => {
    let open = *z.link.add(z.p - 1) as usize;
    if lv!(z.top) >= INFIX || class_at!(z, z.p - 1) != c::RP || class_at!(z, open) != GROUP || !(*z.s).alone(open) {
        bad!(z, z.p)
    }
    (*z.s).regroup(open, z.p);
    z.p = call!(z, arrow_head(open));
    go!(z, arrow)
});
/// Opens the braces of a function at `$open`: what comes after them needs `fp`, `tab`, the context, and the two tokens that link to the end.
macro_rules! body { ($z:ident, $level:expr, $fun:expr, $anchor:expr, $open:expr, $ctx:expr) => {{
    let (fun, anchor, open, t) = ($fun, $anchor, $open, $z.top);
    *$z.role.add(open) = FNBODY;
    *t.add(1) = $z.fp as u64;
    *t.add(2) = $z.tab as u64;
    at!(t.add(3), $ctx, anchor);
    at!(t.add(4), OPEN, fun);
    at!(t.add(5), $level, open);
    $z.top = t.add(5);
    $z.fp = $z.top;
    $z.tab = T_STMT.as_ptr();
    $z.p = open + 1;
}}; }
/// `p` is `=>`.
step!(arrow, z => {
    if (*z.s).nl(z.p) {
        bad!(z, z.p)
    }
    if class_at!(z, z.p + 1) == c::LC {
        let old = (*z.s).ctx;
        (*z.s).ctx = old & AWAIT_CTX;
        body!(z, L_ARROW, z.p, z.p, z.p + 1, old);
        statement!(z)
    }
    wait!(z, LOW, z.p);
    z.p += 1;
    operand!(z)
});
step!(function<const DECL: bool>, z => {
    let old = (*z.s).ctx;
    let q = call!(z, function_head(z.p, if DECL { FN_DECL } else { FN_EXPR }));
    if unlikely(class_at!(z, q) != c::LC) {
        bad!(z, q)
    }
    body!(z, if DECL { L_DECL } else { L_EXPR }, z.p, z.p, q, old);
    statement!(z)
});
/// `}` of a function, or of a block that was read on its own.
step!(body_end, z => {
    let level = lv!(z.top);
    let open = pos!(z.top);
    if level == L_CLAUSE {
        return z.p;
    }
    if level > L_BLOCK {
        bad!(z, z.p)
    }
    put!(z, open, z.p);
    put!(z, z.p, open);
    z.p += 1;
    if level == L_BLOCK {
        return z.p;
    }
    let t = z.top;
    put!(z, pos!(t.sub(1)), z.p);
    put!(z, pos!(t.sub(2)), z.p);
    (*z.s).ctx = lv!(t.sub(2));
    z.top = t.sub(5);
    if level == L_DECL {
        next_statement!(z)
    }
    z.tab = *t.sub(3) as *const F;
    z.fp = *t.sub(4) as *mut u64;
    if level == L_ARROW {
        whole!(z)
    }
    after!(z)
});

step!(leave, z => {
    settle_all!(z);
    return z.p
});
step!(done, z => { return z.p });
step!(wrong, z => { bad!(z, z.p) });
/// Behind an operand that ended with a closer: a template, or something that does not belong here.
step!(wrong_or_tagged, z => {
    if class_at!(z, z.p) == c::TPL {
        go!(z, tagged)
    }
    bad!(z, z.p)
});
step!(leave_or_tagged, z => {
    if class_at!(z, z.p) == c::TPL {
        go!(z, tagged)
    }
    go!(z, leave)
});

/// `;`. `OWN`: `fp` is an entry of this statement, `return` or `var`.
step!(semicolon<const OWN: bool>, z => {
    settle_all!(z);
    z.p += 1;
    if OWN {
        put!(z, pos!(z.fp), z.p);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z)
});
/// The statement ends in front of `p` without a semicolon.
step!(end_here<const OWN: bool>, z => {
    settle_all!(z);
    if OWN {
        put!(z, pos!(z.fp), z.p);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z)
});
step!(new_line_or_tagged<const OWN: bool>, z => {
    if class_at!(z, z.p) == c::TPL {
        go!(z, tagged)
    }
    go!(z, new_line::<OWN>)
});
step!(new_line<const OWN: bool>, z => {
    if !(*z.s).nl(z.p) {
        bad!(z, z.p)
    }
    go!(z, end_here::<OWN>)
});
/// What waits for the end of a statement in front of `p`: `return`, `if`, `else`, loops.
step!(unwind, z => {
    loop {
        let level = lv!(z.top);
        if level < PLAIN {
            break;
        }
        if level == STOP {
            return z.p;
        }
        if level == IF_THEN && *z.act.add(z.p) == c::ELSE | SELF {
            *z.top.cast::<u32>().add(1) = PLAIN;
            wait!(z, PLAIN, z.p);
            z.p += 1;
            break;
        }
        put!(z, pos!(z.top), z.p);
        z.top = z.top.sub(1);
    }
    z.fp = z.top;
    statement!(z)
});
step!(block_open, z => {
    wait!(z, OPEN, z.p);
    z.fp = z.top;
    z.p += 1;
    statement!(z)
});
step!(block_end, z => {
    if unlikely(lv!(z.top) != OPEN) {
        go!(z, body_end)
    }
    let open = pos!(z.top);
    put!(z, open, z.p);
    put!(z, z.p, open);
    z.top = z.top.sub(1);
    z.p += 1;
    next_statement!(z)
});
step!(head<const LEVEL: u32>, z => {
    let q = z.p + 1;
    if unlikely(class_at!(z, q) != c::LP) {
        bad!(z, q)
    }
    *z.role.add(q) = HEAD;
    let t = z.top;
    at!(t.add(1), LEVEL, z.p);
    *t.add(2) = q as u64;
    *t.add(3) = q as u64;
    z.fp = t.add(2);
    z.top = t.add(3);
    z.tab = T_HEAD.as_ptr();
    z.p = q + 1;
    operand!(z)
});
step!(head_end, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    z.top = z.fp.sub(1);
    z.fp = z.top;
    z.tab = T_STMT.as_ptr();
    z.p += 1;
    statement!(z)
});
step!(var, z => {
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = T_DECL.as_ptr();
    z.p += 1;
    declarator!(z)
});
step!(let_, z => {
    if class_at!(z, z.p + 1) == c::ID || {
        let next = k!((*z.s), z.p + 1);
        is!(next, IDENTISH) || next == LBrace || next == LBracket
    } {
        *z.role.add(z.p) = VAR;
        go!(z, var)
    }
    go!(z, statement_rare)
});
step!(comma_declaration, z => {
    *z.role.add(z.p) = DSEP;
    settle_all!(z);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    z.p += 1;
    declarator!(z)
});
step!(declarator_rare, z => {
    if class_at!(z, z.p) == c::ID {
        *z.role.add(z.p) = BIND;
        z.p += 1;
    } else {
        z.p = call!(z, binding_rare(z.p));
    }
    if class_at!(z, z.p) == c::EQ {
        *z.role.add(z.p) = INIT;
        wait!(z, LOW, z.p);
        z.p += 1;
        operand!(z)
    }
    whole!(z)
});
step!(return_, z => {
    if unlikely(matches!(class_at!(z, z.p + 1), c::SEMI | c::RC | c::EOF) || (*z.s).new_line_behind(z.p)) {
        let q = (*z.s).semicolon(z.p + 1);
        put!(z, z.p, q);
        z.p = q;
        next_statement!(z)
    }
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = T_RETURN.as_ptr();
    z.p += 1;
    operand!(z)
});
step!(throw, z => {
    if unlikely((*z.s).new_line_behind(z.p)) {
        bad!(z, z.p + 1)
    }
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = T_RETURN.as_ptr();
    z.p += 1;
    operand!(z)
});
step!(for_, z => {
    let q = call!(z, for_head(z.p));
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.p = q;
    statement!(z)
});
step!(jump_, z => {
    if unlikely(class_at!(z, z.p + 1) != c::SEMI) {
        go!(z, statement_rare)
    }
    put!(z, z.p, z.p + 2);
    z.p += 2;
    next_statement!(z)
});
step!(label, z => {
    if class_at!(z, z.p - 1) != c::ID {
        bad!(z, z.p)
    }
    *z.role.add(z.p - 1) = LABEL;
    *z.role.add(z.p) = LABEL_COLON;
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.p += 1;
    statement!(z)
});
step!(statement_rare, z => {
    let x = *z.act.add(z.p) & 0x7F;
    let q = call!(z, stmt_rare(z.p, x));
    if q == EXPRESSION {
        go!(z, T_STMT[B + x as usize].0)
    }
    z.p = q;
    next_statement!(z)
});
step!(end_of_file, z => {
    if lv!(z.top) != L_PROGRAM {
        bad!(z, z.p)
    }
    return z.p
});
step!(clause_end, z => {
    if lv!(z.top) != L_CLAUSE {
        bad!(z, z.p)
    }
    return z.p
});
step!(enter_operand, z => { operand!(z) });
step!(enter_member, z => { member!(z) });
step!(enter_statement, z => { statement!(z) });

/// What all places in an expression have in common; `other` is for tokens that do not continue it.
const fn expression(other: F, other_behind: F) -> T {
    let mut t = [other; 768];
    let mut i = 0;
    while i < 128 {
        t[B + i] = F(primary);
        t[C + i] = other_behind;
        i += 1;
    }
    t[B + c::LP as usize] = F(group);
    t[B + c::LB as usize] = F(array);
    t[B + c::LC as usize] = F(object);
    t[B + c::UNOP as usize] = F(unary);
    t[B + c::ADD as usize] = F(unary);
    t[B + c::FN as usize] = F(function::<false>);
    let mut from = A;
    loop {
        macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[from + c::$x as usize] = F($f);)+ } }
        m! {
            OROR => infix::<{ c::OROR as u32 }>, ANDAND => infix::<{ c::ANDAND as u32 }>, BOR => infix::<{ c::BOR as u32 }>,
            XOR => infix::<{ c::XOR as u32 }>, BAND => infix::<{ c::BAND as u32 }>, EQL => infix::<{ c::EQL as u32 }>,
            REL => infix::<{ c::REL as u32 }>, SHIFT => infix::<{ c::SHIFT as u32 }>, ADD => infix::<{ c::ADD as u32 }>,
            MUL => infix::<{ c::MUL as u32 }>, POW => power, QUES => question, LP => call_open, LB => index_open, DOT => dot,
            QDOT => optional, TPL => tagged, TH => tagged_long, INCDEC => postfix,
        }
        t[from + c::EQ as usize] = if from == A { F(assign) } else { F(assign_rare) };
        t[from + c::ASOP as usize] = t[from + c::EQ as usize];
        t[from + c::ARROW as usize] = if from == A { F(arrow_name) } else { F(arrow_group) };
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
const fn statements<const OWN: bool>(comma: F) -> T {
    let t = expression(F(new_line::<OWN>), F(new_line_or_tagged::<OWN>));
    let t = with(t, c::SEMI, F(semicolon::<OWN>));
    let t = with(t, c::RC, F(end_here::<OWN>));
    let t = with(t, c::EOF, F(end_here::<OWN>));
    with(t, c::CM, comma)
}
static T_STMT: T = {
    let mut t = statements::<false>(F(comma_all));
    let mut i = 0;
    while i < 128 {
        t[S + i] = t[A + i];
        t[R + i] = F(statement_rare);
        i += 1;
    }
    t[S + c::COLON as usize] = F(label);
    macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[R + c::$x as usize] = $f;)+ } }
    m! {
        LP => t[B + c::LP as usize], LB => t[B + c::LB as usize], UNOP => t[B + c::UNOP as usize], ADD => t[B + c::ADD as usize],
        TH => F(primary), INCDEC => F(primary), NEW => F(primary), SUPER => F(primary),
        LC => F(block_open), RC => F(block_end), VAR => F(var), LET => F(let_), IF => F(head::<IF_THEN>), WHILE => F(head::<PLAIN>),
        WITH => F(head::<PLAIN>), RETURN => F(return_), THROW => F(throw), FN => F(function::<true>), FOR => F(for_), BREAK => F(jump_),
        CONTINUE => F(jump_), EOF => F(end_of_file), CASE => F(clause_end), DEFAULT => F(clause_end),
    }
    t
};
static T_DECL: T = statements::<true>(F(comma_declaration));
static T_RETURN: T = statements::<true>(F(comma_all));
const WRONG: T = expression(F(wrong), F(wrong_or_tagged));
static T_ARGS: T = starting(starting(with(with(WRONG, c::CM, F(comma_list)), c::RP, F(close)), c::RP, F(close_empty)), c::SPREAD, F(spread));
static T_ARRAY: T = starting(
    starting(starting(with(with(WRONG, c::CM, F(comma_list)), c::RB, F(close)), c::RB, F(close_empty)), c::SPREAD, F(spread)),
    c::CM,
    F(hole),
);
static T_INDEX: T = with(with(WRONG, c::CM, F(comma_seq)), c::RB, F(close));
static T_GROUP: T = with(with(WRONG, c::CM, F(comma_group)), c::RP, F(close));
/// `(a)` where no arrow function can be.
static T_PAREN: T = with(with(WRONG, c::CM, F(comma_seq)), c::RP, F(close));
static T_HEAD: T = with(with(WRONG, c::CM, F(comma_seq)), c::RP, F(head_end));
static T_OBJ: T = with(with(WRONG, c::CM, F(comma_object)), c::RC, F(close));
static T_COND: T = with(WRONG, c::COLON, F(cond_colon));
const LEAVE: T = expression(F(leave), F(leave_or_tagged));
const LEAVE_SEQ: T = with(LEAVE, c::CM, F(comma_all));
static T_SEQ: T = LEAVE_SEQ;
static T_ONE: T = LEAVE;
static T_SEQ_NO_IN: T = with(LEAVE_SEQ, c::REL, F(relation_no_in));
static T_ONE_NO_IN: T = with(LEAVE, c::REL, F(relation_no_in));
/// Outside of a bracket that was read on its own.
static T_DONE: T = [F(done); 768];

impl Rz {
    /// Runs the engine from `first` on the entries up to `top`, returns where it stopped.
    unsafe fn engine(&mut self, first: Step, p: usize, top: *mut u64, fp: *mut u64, tab: *const F) -> usize {
        unsafe {
            let outer = self.top;
            let q = first(self, self.role, self.link, self.act, self.skip, p, top, fp, tab, 0);
            self.top = outer;
            q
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
            self.engine(enter_statement, p, t.add(3), t.add(3), T_STMT.as_ptr())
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
            self.engine(enter_operand, p, t.add(3), t.add(3), tab.as_ptr())
        }
    }
    /// A bracket at `open` on its own.
    unsafe fn bracket(&mut self, first: Step, open: usize, tab: &'static T) -> usize {
        unsafe {
            let t = self.top;
            *t.add(1) = 0;
            *t.add(2) = T_DONE.as_ptr() as u64;
            *t.add(3) = open as u64;
            *t.add(4) = open as u64;
            self.engine(first, open + 1, t.add(4), t.add(3), tab.as_ptr())
        }
    }

    // ------------------------------------------------------------------------------------------ expressions, the rest

    /// An assignment expression, up to whatever ends it.
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &T_ONE) }
    }
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &T_SEQ) }
    }
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, &T_ARGS) }
    }
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, &T_ARRAY) }
    }
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, &T_INDEX) }
    }
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_member, open, &T_OBJ) }
    }
    /// `(a)` where no arrow function can be.
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe { self.bracket(enter_operand, open, &T_PAREN) }
    }

    /// `function name(params)`; returns the position of the brace.
    #[inline(never)]
    unsafe fn function_head(&mut self, p: usize, role: u8) -> usize {
        unsafe {
            set!(self, p, role);
            let mut q = p + 1;
            let mut inner = 0;
            if k!(self, q) == Star {
                set!(self, q, FN_STAR);
                inner |= YIELD_CTX;
                q += 1;
            }
            if is!(k!(self, q), IDENTISH) {
                set!(self, q, BIND);
                q += 1;
            }
            if unlikely(get!(self, q) != c::LP) {
                return self.fail(q);
            }
            set!(self, q, PARAMS);
            self.ctx = inner;
            self.params(q)
        }
    }

    /// Line terminator behind token `i`; a space or nothing is the usual case.
    #[inline(always)]
    unsafe fn new_line_behind(&self, i: usize) -> bool {
        unsafe {
            let end = (*self.spans.add(i)).end;
            let gap = (*self.spans.add(i + 1)).start - end;
            unlikely(gap > 1 || *self.src.add(end as usize) <= b'\r') && self.nl(i + 1)
        }
    }

