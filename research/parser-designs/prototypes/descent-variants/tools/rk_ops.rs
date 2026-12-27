    // ------------------------------------------------------------------------------------------ the engine
}

/// What the parser is in the middle of, in registers.
#[derive(Clone, Copy)]
struct St {
    s: *mut Rk,
    role: *mut u8,
    link: *mut u32,
    /// The events and which one is at hand.
    cls: *mut u8,
    pos: *const u32,
    ev: usize,
    /// The last waiting entry, and the entry that the current statement or bracket stands on.
    top: *mut u64,
    fp: *mut u64,
    /// What to do about the next event, by its class: the place in the grammar.
    tab: *const F,
    /// Position of the next statement for `unwind`, nothing otherwise.
    x: usize,
}
/// One step of the parser. Steps do not return, they jump to the next one.
type Step = unsafe extern "rust-preserve-none" fn(*mut Rk, *mut u8, *mut u32, *mut u8, *const u32, usize, *mut u64, *mut u64, *const F, usize) -> usize;
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct F(Step);

/// Parts of a table. An operand should start here and does not end in front of the event: the event itself starts it.
const B: usize = 0;
/// A simple operand was read, the event is behind it.
const A: usize = 128;
/// The event directly follows a closer, or another operand that took several steps.
const D: usize = 256;
/// The same, but there is an operand in between.
const C: usize = 384;
/// The event starts a statement, or follows a simple operand that starts one.
const R: usize = 512;
const S: usize = 640;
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
            s: *mut Rk, role: *mut u8, link: *mut u32, cls: *mut u8, pos: *const u32, ev: usize, top: *mut u64, fp: *mut u64, tab: *const F, x: usize,
        ) -> usize {
            #[allow(unused_mut)]
            let mut $z = St { s, role, link, cls, pos, ev, top, fp, tab, x };
            unsafe { $body }
        }
    };
}
/// For experiments: the second copy of this source (`rk2`) differs where this is asked.
const ALT: bool = module_path!().as_bytes()[module_path!().len() - 1] == b'2';
macro_rules! go { ($z:ident, $f:expr) => { become $f($z.s, $z.role, $z.link, $z.cls, $z.pos, $z.ev, $z.top, $z.fp, $z.tab, $z.x) }; }
/// Jumps by the class of the event at hand through one part of the table.
macro_rules! by_class { ($z:ident, $part:expr) => {{
    let a = *$z.cls.add($z.ev) as usize;
    $z.x = a;
    go!($z, (*$z.tab.add(a + $part)).0)
}}; }
/// On to the next event. An operand is due:
macro_rules! operand { ($z:ident) => {{ $z.ev += 1; by_class!($z, 0) }}; }
/// An operand has just ended:
macro_rules! after { ($z:ident) => {{ $z.ev += 1; by_class!($z, D) }}; }
/// A statement is due; `tab` is `T_STMT` and `fp` is `top`:
macro_rules! statement { ($z:ident) => {{ $z.ev += 1; by_class!($z, R) }}; }
/// The event does not continue the expression.
macro_rules! other { ($z:ident) => { go!($z, (*$z.tab.add(A)).0) }; }
macro_rules! event { ($z:ident, $i:expr) => { *$z.cls.add($z.ev + $i) }; }
/// Position of the event at hand.
macro_rules! here { ($z:ident) => { *$z.pos.add($z.ev) as usize }; }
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
macro_rules! pop { ($z:ident, $level:expr, $p:expr) => {
    while lv!($z.top) >= $level {
        put!($z, pos!($z.top), $p);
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
macro_rules! settle { ($z:ident, $p:expr) => {{
    put!($z, pos!($z.fp.add(1)), $p);
    put!($z, pos!($z.top), $p);
    let mut t = $z.fp.add(2);
    while unlikely(t < $z.top) {
        put!($z, pos!(t), $p);
        t = t.add(1);
    }
}}; }
/// Everything that waits in this statement ends at `p`. There are always two entries below `fp` that may be written to.
macro_rules! settle_all { ($z:ident, $p:expr) => {{
    put!($z, pos!($z.top), $p);
    put!($z, pos!($z.top.sub(1)), $p);
    put!($z, pos!($z.top.sub(2)), $p);
    let mut t = $z.top.sub(3);
    while unlikely(t > $z.fp) {
        put!($z, pos!(t), $p);
        t = t.sub(1);
    }
}}; }
/// Calls something that may use the stack.
macro_rules! call { ($z:ident, $($e:tt)+) => {{
    (*$z.s).top = $z.top;
    (*$z.s).$($e)+
}}; }
macro_rules! bad { ($z:ident, $i:expr) => { return (*$z.s).fail($i) }; }
/// A statement ended in front of the token at `q`; `top` is what it stood on.
macro_rules! next_statement { ($z:ident, $q:expr) => {{
    $z.fp = $z.top;
    $z.tab = T_STMT.as_ptr();
    if lv!($z.top) >= PLAIN {
        $z.x = $q;
        go!($z, unwind)
    }
    statement!($z)
}}; }
/// `a =` of a declaration behind the token at `p`.
macro_rules! declarator { ($z:ident, $p:expr) => {{
    let p = $p;
    let to = $z.role.add(p + 1).cast::<u16>();
    if likely(to.read_unaligned() == c::ID as u16 | (c::EQ as u16) << 8) {
        to.write_unaligned(BIND as u16 | (INIT as u16) << 8);
        wait!($z, LOW, p + 2);
        $z.ev += 1;
        operand!($z)
    }
    go!($z, declarator_rare)
}}; }
/// An object member starts behind the token at `p`, `fp[1]` is written.
macro_rules! member { ($z:ident, $p:expr) => {{
    let p = $p;
    let to = $z.role.add(p + 1);
    if likely(*to.add(1) == c::COLON && (*to).wrapping_sub(c::ID) <= c::NUM - c::ID) {
        *to = KEY;
        $z.top = $z.fp.add(2);
        at!($z.top, LOW, p + 2);
        $z.ev += 1;
        operand!($z)
    }
    go!($z, member_rare)
}}; }
/// A function read an operand up to `q`.
macro_rules! resume { ($z:ident, $q:expr) => {{
    let q = $q;
    $z.ev = (*$z.s).seek(q);
    let a = (event!($z, 0) & 0x7F) as usize;
    $z.x = a;
    // Between events: a member that goes on with the chain, or an operand where none should be
    let part = if here!($z) == q { D } else if class_at!($z, q) == c::DOT { A } else { C };
    go!($z, (*$z.tab.add(a + part)).0)
}}; }
/// The same behind something no operator can follow.
macro_rules! whole { ($z:ident, $q:expr) => {{
    let q = $q;
    $z.ev = (*$z.s).seek(q);
    let a = event!($z, 0) & 0x7F;
    $z.x = a as usize;
    if here!($z) != q {
        if matches!(class_at!($z, q), c::DOT | c::TPL) {
            bad!($z, q)
        }
        go!($z, (*$z.tab.add(a as usize + C)).0)
    }
    if matches!(a, c::CM | c::CASE | c::EOF | c::RP | c::RB | c::RC | c::TT | c::COLON | c::SEMI | c::TM) {
        go!($z, (*$z.tab.add(a as usize + D)).0)
    }
    other!($z)
}}; }

step!(infix<const LEVEL: u32>, z => {
    let p = here!(z);
    pop!(z, LEVEL, p);
    wait!(z, LEVEL, p);
    operand!(z)
});
/// `<`, `instanceof` or `in` where `in` ends the expression.
step!(relation_no_in, z => {
    if k!((*z.s), here!(z)) == KwIn {
        go!(z, leave)
    }
    go!(z, infix::<{ c::REL as u32 }>)
});
step!(power, z => {
    let p = here!(z);
    // Right associative, and nothing prefixed on its left
    if lv!(z.top) >= UNARY_LV {
        bad!(z, p)
    }
    wait!(z, c::POW as u32, p);
    operand!(z)
});
step!(question, z => {
    let p = here!(z);
    pop!(z, INFIX, p);
    open!(z, T_COND.as_ptr(), p);
    operand!(z)
});
step!(cond_colon, z => {
    let p = here!(z);
    settle!(z, p);
    put!(z, pos!(z.fp), p);
    *z.role.add(p) = COND_C;
    shut!(z);
    wait!(z, LOW, p);
    operand!(z)
});
/// `=` or `op=` behind `a` or `a.b`.
step!(assign, z => {
    let p = here!(z);
    if unlikely(class_at!(z, p - 1) | (c::ID ^ c::NAME) != c::NAME || lv!(z.top) >= INFIX) {
        go!(z, assign_rare)
    }
    wait!(z, LOW, p);
    operand!(z)
});
/// `=` or `op=` behind a closer or something else.
step!(assign_rare, z => {
    let p = here!(z);
    if lv!(z.top) >= INFIX {
        bad!(z, p)
    }
    let last = class_at!(z, p - 1);
    if !(last == c::RB && class_at!(z, *z.link.add(p - 1) as usize) == c::LB) && last != c::ID {
        call!(z, target_of(p, class_at!(z, p)));
    }
    wait!(z, LOW, p);
    operand!(z)
});
/// `(` of a call.
step!(call_open, z => {
    let p = here!(z);
    if event!(z, 1) & 0x7F == c::RP {
        // `f()`, `f(a)`, `f(a.b)`
        z.ev += 1;
        let q = here!(z);
        put!(z, p, q);
        put!(z, q, p);
        after!(z)
    }
    open!(z, T_ARGS.as_ptr(), p);
    operand!(z)
});
step!(index_open, z => {
    let p = here!(z);
    if event!(z, 1) == c::RB | E {
        z.ev += 1;
        let q = here!(z);
        put!(z, p, q);
        put!(z, q, p);
        after!(z)
    }
    open!(z, T_INDEX.as_ptr(), p);
    operand!(z)
});
/// `)` or `]`.
step!(close, z => {
    let p = here!(z);
    settle!(z, p);
    let open = pos!(z.fp);
    put!(z, open, p);
    put!(z, p, open);
    shut!(z);
    after!(z)
});
step!(comma_list, z => {
    let p = here!(z);
    settle!(z, p);
    z.top = z.fp.add(1);
    at!(z.top, LOW, p);
    operand!(z)
});
/// `f()`, `f(a, )`, `[a, ]`
step!(close_empty, z => {
    let p = here!(z);
    if unlikely(p - 1 != pos!(z.fp) && class_at!(z, p - 1) != SEP) {
        bad!(z, p)
    }
    go!(z, close)
});
/// `[, a]`
step!(hole, z => {
    let p = here!(z);
    if unlikely(p - 1 != pos!(z.fp) && class_at!(z, p - 1) != SEP) {
        bad!(z, p)
    }
    go!(z, comma_list)
});
step!(spread, z => {
    let p = here!(z);
    if unlikely(p - 1 != pos!(z.fp) && class_at!(z, p - 1) != SEP) {
        bad!(z, p)
    }
    wait!(z, LOW, p);
    operand!(z)
});
step!(comma_seq, z => {
    let p = here!(z);
    *z.role.add(p) = SEQ;
    settle!(z, p);
    z.top = z.fp.add(1);
    at!(z.top, LOW, p);
    operand!(z)
});
step!(comma_group, z => {
    if unlikely(matches!(event!(z, 1), c::RP | c::SPREAD)) {
        // Only legal in front of `=>`: the group is read again as parameters.
        let p = here!(z);
        let open = pos!(z.fp);
        shut!(z);
        if lv!(z.top) >= INFIX {
            bad!(z, p)
        }
        (*z.s).regroup(open, p);
        let q = call!(z, arrow_head(open));
        z.ev = (*z.s).seek(q);
        go!(z, arrow)
    }
    go!(z, comma_seq)
});
step!(comma_all, z => {
    let p = here!(z);
    *z.role.add(p) = SEQ;
    settle_all!(z, p);
    z.top = z.fp;
    wait!(z, LOW, p);
    operand!(z)
});
step!(group, z => {
    let p = here!(z);
    let next = event!(z, 1);
    if next & 0x7F == c::RP || next == c::CM | E || next == c::SPREAD {
        // `() =>`, `(...a) =>`, `(a, b) =>`
        let mut i = 1;
        while event!(z, i) == c::CM | E && *z.pos.add(z.ev + i) == *z.pos.add(z.ev + i - 1) + 2 && class_at!(z, *z.pos.add(z.ev + i) as usize - 1) == c::ID {
            i += 1;
        }
        let y = event!(z, i);
        if (y == c::RP | E
            && *z.pos.add(z.ev + i) == *z.pos.add(z.ev + i - 1) + 2
            && class_at!(z, *z.pos.add(z.ev + i) as usize - 1) == c::ID
            && event!(z, i + 1) == c::ARROW)
            || (i == 1 && (y == c::RP || y == c::SPREAD))
        {
            if lv!(z.top) >= INFIX {
                bad!(z, p)
            }
            let q = call!(z, arrow_head(p));
            z.ev = (*z.s).seek(q);
            go!(z, arrow)
        }
    }
    *z.role.add(p) = GROUP;
    open!(z, T_GROUP.as_ptr(), p);
    operand!(z)
});
step!(array, z => {
    let p = here!(z);
    *z.role.add(p) = ARRAY;
    open!(z, T_ARRAY.as_ptr(), p);
    operand!(z)
});
step!(object, z => {
    let p = here!(z);
    *z.role.add(p) = OBJECT;
    open!(z, T_OBJ.as_ptr(), p);
    member!(z, p)
});
step!(comma_object, z => {
    let p = here!(z);
    settle!(z, p);
    at!(z.fp.add(1), LOW, p);
    member!(z, p)
});
step!(member_rare, z => {
    z.top = z.fp.add(1);
    let q = call!(z, property(here!(z) + 1));
    if !matches!(class_at!(z, q), c::CM | c::RC) {
        bad!(z, q)
    }
    resume!(z, q)
});
step!(unary, z => {
    let p = here!(z);
    *z.role.add(p) = UNARY;
    wait!(z, UNARY_LV, p);
    operand!(z)
});
step!(primary, z => {
    let free = lv!(z.top) < INFIX;
    let q = call!(z, primary(here!(z), event!(z, 0) & 0x7F, free));
    if q & WHOLE != 0 {
        whole!(z, q & !WHOLE)
    }
    resume!(z, q)
});
/// `.a` behind a closer; elsewhere names are not events.
step!(dot, z => { operand!(z) });
step!(optional, z => {
    let p = here!(z);
    match class_at!(z, p + 1) {
        c::QNAME => operand!(z),
        c::LP | c::LB => after!(z),
        _ => bad!(z, p + 1),
    }
});
step!(tagged, z => {
    *z.role.add(here!(z)) = TAGGED;
    operand!(z)
});
step!(tagged_long, z => {
    let q = call!(z, template(here!(z), TAG_HEAD));
    resume!(z, q)
});
step!(postfix, z => {
    let p = here!(z);
    if (*z.s).nl(p) {
        other!(z)
    }
    if !matches!(class_at!(z, p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
        bad!(z, p)
    }
    match class_at!(z, p + 1) {
        c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC => {
            z.ev += 1;
            other!(z)
        }
        c::TPL => bad!(z, p + 1),
        _ => after!(z),
    }
});
step!(arrow_name, z => {
    let p = here!(z);
    if lv!(z.top) >= INFIX || class_at!(z, p - 1) != c::ID {
        bad!(z, p)
    }
    *z.role.add(p - 1) = BIND;
    go!(z, arrow)
});
step!(arrow_group, z => {
    let p = here!(z);
    let open = *z.link.add(p - 1) as usize;
    if lv!(z.top) >= INFIX || class_at!(z, p - 1) != c::RP || class_at!(z, open) != GROUP || !(*z.s).alone(open) {
        bad!(z, p)
    }
    (*z.s).regroup(open, p);
    let q = call!(z, arrow_head(open));
    z.ev = (*z.s).seek(q);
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
}}; }
/// The event is `=>`.
step!(arrow, z => {
    let p = here!(z);
    if class_at!(z, p) != c::ARROW || (*z.s).nl(p) {
        bad!(z, p)
    }
    if class_at!(z, p + 1) == c::LC {
        let old = (*z.s).ctx;
        (*z.s).ctx = old & AWAIT_CTX;
        body!(z, L_ARROW, p, p, p + 1, old);
        z.ev += 1;
        statement!(z)
    }
    wait!(z, LOW, p);
    operand!(z)
});
step!(function<const DECL: bool>, z => {
    let p = here!(z);
    let old = (*z.s).ctx;
    let q = call!(z, function_head(p, if DECL { FN_DECL } else { FN_EXPR }));
    if unlikely(class_at!(z, q) != c::LC) {
        bad!(z, q)
    }
    body!(z, if DECL { L_DECL } else { L_EXPR }, p, p, q, old);
    z.ev = (*z.s).seek(q);
    statement!(z)
});
/// `}` of a function, or of a block that was read on its own.
step!(body_end, z => {
    let p = here!(z);
    let level = lv!(z.top);
    let open = pos!(z.top);
    if level == L_CLAUSE {
        return p;
    }
    if level > L_BLOCK {
        bad!(z, p)
    }
    put!(z, open, p);
    put!(z, p, open);
    if level == L_BLOCK {
        return p + 1;
    }
    let t = z.top;
    put!(z, pos!(t.sub(1)), p + 1);
    put!(z, pos!(t.sub(2)), p + 1);
    (*z.s).ctx = lv!(t.sub(2));
    z.top = t.sub(5);
    if level == L_DECL {
        next_statement!(z, p + 1)
    }
    z.tab = *t.sub(3) as *const F;
    z.fp = *t.sub(4) as *mut u64;
    if level == L_ARROW {
        whole!(z, p + 1)
    }
    after!(z)
});

step!(leave, z => {
    let p = here!(z);
    settle_all!(z, p);
    return p
});
step!(done, z => { return *z.pos.add(z.ev - 1) as usize + 1 });
step!(wrong, z => { bad!(z, here!(z)) });
/// An operand directly behind a closer: a template, or something that does not belong here.
macro_rules! behind { ($z:ident, $p:ident) => {
    let $p = *$z.pos.add($z.ev - 1) as usize + 1;
    if class_at!($z, $p) == c::TPL {
        *$z.role.add($p) = TAGGED;
        let a = (event!($z, 0) & 0x7F) as usize;
        $z.x = a;
        go!($z, (*$z.tab.add(a + A)).0)
    }
}; }
step!(wrong_behind, z => {
    behind!(z, p);
    bad!(z, p)
});
step!(leave_behind, z => {
    behind!(z, p);
    settle_all!(z, p);
    return p
});

/// `;`. `OWN`: `fp` is an entry of this statement, `return` or `var`.
step!(semicolon<const OWN: bool>, z => {
    let p = here!(z);
    settle_all!(z, p);
    if OWN {
        put!(z, pos!(z.fp), p + 1);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z, p + 1)
});
macro_rules! end { ($z:ident, $p:expr) => {{
    let p = $p;
    settle_all!($z, p);
    if OWN {
        put!($z, pos!($z.fp), p);
    }
    $z.top = $z.fp.sub(OWN as usize);
    next_statement!($z, p)
}}; }
/// The statement ends in front of the event without a semicolon. The operand in front of it, if any, is part of the statement.
step!(end_here<const OWN: bool>, z => {
    let p = here!(z);
    if leaf!(event!(z, 0)) {
        // The event is itself the operand that the next statement starts with.
        end!(z, p)
    }
    *z.cls.add(z.ev) &= !E;
    z.ev -= 1;
    end!(z, p)
});
step!(new_line<const OWN: bool>, z => {
    if !(*z.s).nl(here!(z)) {
        bad!(z, here!(z))
    }
    go!(z, end_here::<OWN>)
});
step!(new_line_behind<const OWN: bool>, z => {
    behind!(z, p);
    if !(*z.s).nl(p) {
        bad!(z, p)
    }
    z.ev -= 1;
    end!(z, p)
});
/// What waits for the end of a statement in front of `x`: `return`, `if`, `else`, loops.
step!(unwind, z => {
    loop {
        let level = lv!(z.top);
        if level < PLAIN {
            break;
        }
        if level == STOP {
            return z.x;
        }
        if level == IF_THEN && event!(z, 1) == c::ELSE {
            *z.top.cast::<u32>().add(1) = PLAIN;
            wait!(z, PLAIN, z.x);
            z.ev += 1;
            break;
        }
        put!(z, pos!(z.top), z.x);
        z.top = z.top.sub(1);
    }
    z.fp = z.top;
    statement!(z)
});
step!(block_open, z => {
    wait!(z, OPEN, here!(z));
    z.fp = z.top;
    statement!(z)
});
step!(block_end, z => {
    if unlikely(lv!(z.top) != OPEN) {
        go!(z, body_end)
    }
    let p = here!(z);
    let open = pos!(z.top);
    put!(z, open, p);
    put!(z, p, open);
    z.top = z.top.sub(1);
    next_statement!(z, p + 1)
});
step!(head<const LEVEL: u32>, z => {
    let p = here!(z);
    if unlikely(class_at!(z, p + 1) != c::LP) {
        bad!(z, p + 1)
    }
    *z.role.add(p + 1) = HEAD;
    let t = z.top;
    at!(t.add(1), LEVEL, p);
    *t.add(2) = p as u64 + 1;
    *t.add(3) = p as u64 + 1;
    z.fp = t.add(2);
    z.top = t.add(3);
    z.tab = T_HEAD.as_ptr();
    z.ev += 1;
    operand!(z)
});
step!(head_end, z => {
    let p = here!(z);
    settle!(z, p);
    let open = pos!(z.fp);
    put!(z, open, p);
    put!(z, p, open);
    z.top = z.fp.sub(1);
    z.fp = z.top;
    z.tab = T_STMT.as_ptr();
    statement!(z)
});
step!(var, z => {
    let p = here!(z);
    wait!(z, PLAIN, p);
    z.fp = z.top;
    z.tab = T_DECL.as_ptr();
    declarator!(z, p)
});
step!(let_, z => {
    let p = here!(z);
    if class_at!(z, p + 1) == c::ID || {
        let next = k!((*z.s), p + 1);
        is!(next, IDENTISH) || next == LBrace || next == LBracket
    } {
        *z.role.add(p) = VAR;
        go!(z, var)
    }
    go!(z, statement_rare)
});
step!(comma_declaration, z => {
    let p = here!(z);
    *z.role.add(p) = DSEP;
    settle_all!(z, p);
    z.top = z.fp;
    wait!(z, LOW, p);
    declarator!(z, p)
});
step!(declarator_rare, z => {
    let p = here!(z) + 1;
    let q = if class_at!(z, p) == c::ID {
        *z.role.add(p) = BIND;
        p + 1
    } else {
        call!(z, binding_rare(p))
    };
    if class_at!(z, q) == c::EQ {
        *z.role.add(q) = INIT;
        wait!(z, LOW, q);
        z.ev = (*z.s).seek(q);
        operand!(z)
    }
    whole!(z, q)
});
step!(return_, z => {
    let p = here!(z);
    let next = class_at!(z, p + 1);
    if unlikely(matches!(next, c::SEMI | c::RC | c::EOF) || (*z.s).new_line_behind(p)) {
        let q = p + 1 + (next == c::SEMI) as usize;
        put!(z, p, q);
        z.ev += (next == c::SEMI) as usize;
        next_statement!(z, q)
    }
    wait!(z, PLAIN, p);
    z.fp = z.top;
    z.tab = T_RETURN.as_ptr();
    operand!(z)
});
step!(throw, z => {
    let p = here!(z);
    if unlikely((*z.s).new_line_behind(p)) {
        bad!(z, p + 1)
    }
    wait!(z, PLAIN, p);
    z.fp = z.top;
    z.tab = T_RETURN.as_ptr();
    operand!(z)
});
step!(for_, z => {
    let p = here!(z);
    let q = call!(z, for_head(p));
    wait!(z, PLAIN, p);
    z.fp = z.top;
    z.ev = (*z.s).restart(q);
    statement!(z)
});
step!(jump_, z => {
    let p = here!(z);
    if unlikely(class_at!(z, p + 1) != c::SEMI) {
        go!(z, statement_rare)
    }
    put!(z, p, p + 2);
    z.ev += 1;
    next_statement!(z, p + 2)
});
step!(label, z => {
    let p = here!(z);
    if class_at!(z, p - 1) != c::ID {
        bad!(z, p)
    }
    *z.role.add(p - 1) = LABEL;
    *z.role.add(p) = LABEL_COLON;
    wait!(z, PLAIN, p);
    z.fp = z.top;
    statement!(z)
});
step!(statement_rare, z => {
    let x = event!(z, 0) & 0x7F;
    let q = call!(z, stmt_rare(here!(z), x));
    if q == EXPRESSION {
        go!(z, T_STMT[B + x as usize].0)
    }
    z.ev = (*z.s).restart(q);
    next_statement!(z, q)
});
step!(end_of_file, z => {
    if lv!(z.top) != L_PROGRAM {
        bad!(z, here!(z))
    }
    return here!(z)
});
step!(clause_end, z => {
    if lv!(z.top) != L_CLAUSE {
        bad!(z, here!(z))
    }
    return here!(z)
});
step!(enter_operand, z => { operand!(z) });
step!(enter_member, z => { member!(z, here!(z)) });
step!(enter_statement, z => { statement!(z) });

/// What all places in an expression have in common; `other` is for events that do not continue it.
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
    let t = expression(F(new_line::<OWN>), F(new_line_behind::<OWN>));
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
const WRONG: T = expression(F(wrong), F(wrong_behind));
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
const LEAVE: T = expression(F(leave), F(leave_behind));
const LEAVE_SEQ: T = with(LEAVE, c::CM, F(comma_all));
static T_SEQ: T = LEAVE_SEQ;
static T_ONE: T = LEAVE;
static T_SEQ_NO_IN: T = with(LEAVE_SEQ, c::REL, F(relation_no_in));
static T_ONE_NO_IN: T = with(LEAVE, c::REL, F(relation_no_in));
/// Outside of a bracket that was read on its own.
static T_DONE: T = [F(done); 768];

impl Rk {
    /// Index of the first event at or behind token `q`.
    #[inline(always)]
    unsafe fn seek(&self, q: usize) -> usize {
        unsafe {
            let w = *self.rank.add(q >> 5);
            w as u32 as usize + _bzhi_u32((w >> 32) as u32, q as u32 & 31).count_ones() as usize
        }
    }
    /// Something new starts at token `q`: the event in front of the one that decides about it.
    #[inline(never)]
    unsafe fn restart(&mut self, q: usize) -> usize {
        unsafe {
            let ev = self.seek(q);
            if *self.pos.add(ev) as usize == q {
                if leaf!(*self.cls.add(ev)) {
                    return ev;
                }
                // Whatever is in front of it belongs to something else.
                *self.cls.add(ev) &= !E;
            }
            ev.wrapping_sub(1)
        }
    }
    /// Runs the engine from `first` on the entries up to `top`, returns the position where it stopped.
    unsafe fn engine(&mut self, first: Step, ev: usize, top: *mut u64, fp: *mut u64, tab: *const F) -> usize {
        unsafe {
            let outer = self.top;
            let q = first(self, self.role, self.link, self.cls, self.pos, ev, top, fp, tab, 0);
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
            let ev = self.restart(p);
            self.engine(enter_statement, ev, t.add(3), t.add(3), T_STMT.as_ptr())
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
            let ev = self.restart(p);
            self.engine(enter_operand, ev, t.add(3), t.add(3), tab.as_ptr())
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
            let ev = self.seek(open);
            self.engine(first, ev, t.add(4), t.add(3), tab.as_ptr())
        }
    }

    // ------------------------------------------------------------------------------------------ expressions, the rest
