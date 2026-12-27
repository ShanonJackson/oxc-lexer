    // ------------------------------------------------------------------------------------------ the engine
}

/// What the parser is in the middle of, in registers.
#[derive(Clone, Copy)]
struct St {
    role: *mut u8,
    link: *mut u32,
    info: *const u16,
    /// The event at hand: a token that something is decided about.
    p: usize,
    /// The next one, in front of which there may be a simple operand, and its class (`SELF` if there is none).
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
}
impl St {
    /// Everything else, for the rare steps: the pointer lies in front of `info`. The ABI has twelve registers for arguments, and the jump
    /// needs one of them.
    #[inline(always)]
    unsafe fn s(&self) -> *mut Ra {
        unsafe { *self.info.cast::<*mut Ra>().sub(1) }
    }
}
/// One step of the parser. Steps do not return, they jump to the next one.
type Step = unsafe extern "rust-preserve-none" fn(*mut u8, *mut u32, *const u16, usize, usize, usize, F, *mut u64, *mut u64, *const F, *const F) -> usize;
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct F(Step);

/// Parts of a table, chosen by the way an event is reached.
/// The class behind a simple operand
const A: usize = 0;
/// A token where an operand should start
const B: usize = 128;
/// Directly behind a closer or another operand that took several steps: a simple operand (the event is behind it), or the event itself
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
            role: *mut u8, link: *mut u32, info: *const u16, p: usize, q: usize, c: usize, h: F, top: *mut u64, fp: *mut u64,
            tab: *const F, up: *const F,
        ) -> usize {
            #[allow(unused_mut)]
            let mut $z = St { role, link, info, p, q, c, h, top, fp, tab, up };
            #[cfg(feature = "trace")]
            unsafe {
                (*$z.s()).trace.push($name $(::<$($g),+>)? as Step as usize)
            }
            unsafe { $body }
        }
    };
}
/// For experiments: copies of this source (`ra2` and so on) differ where this is asked. Variant 3 holds back every jump, and nothing
/// else, by 12 cycles; variant 4 does the same work without holding anything back.
const VARIANT: u8 = module_path!().as_bytes()[module_path!().len() - 1] - b'0';
macro_rules! hold_back { ($f:ident) => { {
    macro_rules! four { ($r:expr) => { core::arch::asm!("imul {0}, {0}, 1", "imul {0}, {0}, 1", "imul {0}, {0}, 1", "imul {0}, {0}, 1", inout(reg) $r => $r, options(nomem, nostack)); } }
    #[allow(unused_mut, unused_variables, unused_assignments)]
    let mut f: usize = core::mem::transmute($f);
    if VARIANT == 3 {
        four!(f);
    }
    if VARIANT == 4 {
        let mut t = f;
        four!(t);
        let _ = t;
    }
    core::mem::transmute::<usize, F>(f)
} }; }
macro_rules! go { ($z:ident, $f:expr) => { become $f($z.role, $z.link, $z.info, $z.p, $z.q, $z.c, $z.h, $z.top, $z.fp, $z.tab, $z.up) }; }
/// On to the next event, which `$f` takes care of. Finds the one behind it and prepares what will probably be done about that.
macro_rules! next { ($z:ident, $f:expr) => {{
    let f = $f;
    let w = *$z.info.add($z.q + 1) as usize;
    $z.p = $z.q;
    $z.q = $z.q + 1 + (w >> 8);
    $z.c = w & 0xFF;
    $z.h = *$z.tab.add($z.c);
    let f = hold_back!(f);
    go!($z, f.0)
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
/// The next event is not the one behind `p` but at or behind token `$i`.
macro_rules! from_token { ($z:ident, $i:expr) => {{
    let i = $i;
    let w = *$z.info.add(i) as usize;
    $z.q = i + (w >> 8);
    $z.c = w & 0xFF;
}}; }
/// Token `$i` is the event at hand.
macro_rules! event_at { ($z:ident, $i:expr) => {{
    $z.p = $i;
    from_token!($z, $z.p + 1);
    $z.h = *$z.tab.add($z.c);
}}; }
/// `p` does not continue the expression.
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
    *t.add(2) = $z.up as u64;
    *t.add(3) = $i as u64;
    *t.add(4) = $i as u64;
    $z.fp = t.add(3);
    $z.top = t.add(4);
    $z.up = $z.tab;
    $z.tab = $tab;
}}; }
macro_rules! shut { ($z:ident) => {{
    let t = $z.fp;
    $z.top = t.sub(3);
    $z.tab = $z.up;
    $z.up = *t.sub(1) as *const F;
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
macro_rules! bad { ($z:ident, $i:expr) => { return (*$z.s()).fail($i) }; }
/// A statement ended in front of token `$i`, where the next event is looked for; `top` is what it stood on.
macro_rules! next_statement { ($z:ident, $i:expr) => {{
    $z.fp = $z.top;
    if unlikely(lv!($z.top) >= PLAIN) {
        $z.p = $i;
        go!($z, unwind)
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
    go!($z, declarator_rare)
}}; }
/// An object member starts behind `p`, `fp[1]` is written.
macro_rules! member { ($z:ident) => {{
    let to = $z.role.add($z.p + 1);
    if likely($z.c == c::COLON as usize && $z.q == $z.p + 2 && (*to).wrapping_sub(c::ID) <= c::NUM - c::ID) {
        *to = KEY;
        $z.top = $z.fp.add(2);
        at!($z.top, LOW, $z.p + 2);
        from_token!($z, $z.p + 3);
        operand!($z)
    }
    go!($z, member_rare)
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

step!(infix<const LEVEL: u32>, z => {
    if unlikely(lv!(z.top) >= LEVEL) {
        go!(z, infix_after::<LEVEL>)
    }
    wait!(z, LEVEL, z.p);
    same!(z)
});
/// The operator in front holds at least as tightly.
step!(infix_after<const LEVEL: u32>, z => {
    pop!(z, LEVEL);
    wait!(z, LEVEL, z.p);
    same!(z)
});
/// `<`, `instanceof` or `in` where `in` ends the expression.
step!(relation_no_in, z => {
    if k!((*z.s()), z.p) == KwIn {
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
    same!(z)
});
step!(question, z => {
    pop!(z, INFIX);
    open!(z, T_COND.as_ptr(), z.p);
    operand!(z)
});
step!(cond_colon, z => {
    settle!(z);
    put!(z, pos!(z.fp), z.p);
    *z.role.add(z.p) = COND_C;
    shut!(z);
    wait!(z, LOW, z.p);
    operand!(z)
});
/// `=` or `op=` behind `a` or `a.b`.
step!(assign, z => {
    if unlikely(class_at!(z, z.p - 1) | (c::ID ^ c::NAME) != c::NAME || lv!(z.top) >= INFIX) {
        go!(z, assign_rare)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
/// `=` or `op=` behind a closer or something else.
step!(assign_rare, z => {
    if lv!(z.top) >= INFIX {
        bad!(z, z.p)
    }
    let last = class_at!(z, z.p - 1);
    if unlikely(!(last == c::RB && class_at!(z, *z.link.add(z.p - 1) as usize) == c::LB) && last != c::ID) {
        call!(z, target_of(z.p, *z.role.add(z.p)));
    }
    wait!(z, LOW, z.p);
    same!(z)
});
/// `(` of a call.
step!(call_open, z => {
    if z.c & 0x7F == c::RP as usize {
        // `f()`, `f(a)`, `f(a.b)`
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        from_token!(z, z.q + 1);
        after!(z)
    }
    open!(z, T_ARGS.as_ptr(), z.p);
    operand!(z)
});
step!(index_open, z => {
    if likely(z.c == c::RB as usize) {
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        from_token!(z, z.q + 1);
        after!(z)
    }
    open!(z, T_INDEX.as_ptr(), z.p);
    operand!(z)
});
/// `)` or `]`.
step!(close, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    after!(z)
});
step!(comma_list, z => {
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same!(z)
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
    same!(z)
});
step!(comma_seq, z => {
    *z.role.add(z.p) = SEQ;
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same!(z)
});
step!(comma_group, z => {
    if unlikely(matches!(z.c as u8 ^ SELF, c::RP | c::SPREAD)) {
        // Only legal in front of `=>`: the group is read again as parameters.
        let open = pos!(z.fp);
        shut!(z);
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        (*z.s()).regroup(open, z.p);
        let i = call!(z, arrow_head(open));
        event_at!(z, i);
        go!(z, arrow)
    }
    go!(z, comma_seq)
});
step!(comma_all, z => {
    *z.role.add(z.p) = SEQ;
    settle_all!(z, z.p);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    same!(z)
});
step!(group, z => {
    let next = z.c as u8;
    if next & 0x7F == c::RP || next == c::CM || next == c::SPREAD | SELF {
        // `() =>`, `(...a) =>`, `(a, b) =>`
        let mut i = z.p + 1;
        while *z.info.add(i) == c::CM as u16 | 1 << 8 && *z.role.add(i) == c::ID {
            i += 2;
        }
        let y = *z.info.add(i);
        if (y == c::RP as u16 | 1 << 8 && *z.role.add(i) == c::ID && *z.info.add(i + 2) as u8 == c::ARROW | SELF)
            || (i == z.p + 1 && (y as u8 == c::RP | SELF || y as u8 == c::SPREAD | SELF))
        {
            if lv!(z.top) >= INFIX {
                bad!(z, z.p)
            }
            let i = call!(z, arrow_head(z.p));
            event_at!(z, i);
            go!(z, arrow)
        }
    }
    *z.role.add(z.p) = GROUP;
    open!(z, T_GROUP.as_ptr(), z.p);
    operand!(z)
});
step!(array, z => {
    *z.role.add(z.p) = ARRAY;
    open!(z, T_ARRAY.as_ptr(), z.p);
    operand!(z)
});
step!(object, z => {
    *z.role.add(z.p) = OBJECT;
    open!(z, T_OBJ.as_ptr(), z.p);
    member!(z)
});
step!(comma_object, z => {
    settle!(z);
    at!(z.fp.add(1), LOW, z.p);
    member!(z)
});
step!(member_rare, z => {
    z.top = z.fp.add(1);
    let i = call!(z, property(z.p + 1));
    if !matches!(class_at!(z, i), c::CM | c::RC) {
        bad!(z, i)
    }
    from_token!(z, i);
    after!(z)
});
step!(unary, z => {
    *z.role.add(z.p) = UNARY;
    wait!(z, UNARY_LV, z.p);
    same!(z)
});
step!(primary, z => {
    let free = lv!(z.top) < INFIX;
    let i = call!(z, primary(z.p, *z.info.add(z.p) as u8 & 0x7F, free));
    if unlikely(i & WHOLE != 0) {
        whole!(z, i & !WHOLE)
    }
    from_token!(z, i);
    after!(z)
});
/// `.a`, the operand in front took several steps.
step!(dot, z => {
    if unlikely(class_at!(z, z.p + 1) != c::NAME) {
        bad!(z, z.p + 1)
    }
    same!(z)
});
step!(optional, z => {
    if unlikely(!matches!(class_at!(z, z.p + 1), c::QNAME | c::LP | c::LB)) {
        bad!(z, z.p + 1)
    }
    // Whatever follows, it is not assignable
    next!(z, *z.tab.add(D + (z.c & 0x7F)))
});
step!(tagged, z => {
    *z.role.add(z.p) = TAGGED;
    after!(z)
});
step!(tagged_long, z => {
    let i = call!(z, template(z.p, TAG_HEAD));
    from_token!(z, i);
    after!(z)
});
step!(postfix, z => {
    if (*z.s()).nl(z.p) {
        other!(z)
    }
    if !matches!(class_at!(z, z.p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
        bad!(z, z.p)
    }
    if matches!(class_at!(z, z.p + 1), c::LP | c::LB | c::TH | c::DOT | c::QDOT | c::INCDEC | c::TPL) {
        event_at!(z, z.p + 1);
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
    if lv!(z.top) >= INFIX || class_at!(z, z.p - 1) != c::RP || class_at!(z, open) != GROUP || !(*z.s()).alone(open) {
        bad!(z, z.p)
    }
    (*z.s()).regroup(open, z.p);
    let i = call!(z, arrow_head(open));
    event_at!(z, i);
    go!(z, arrow)
});
/// Opens the braces of a function at `$open`: what comes after them needs `fp`, `tab`, `up`, the context, and the two tokens that link to the end.
macro_rules! body { ($z:ident, $level:expr, $fun:expr, $anchor:expr, $open:expr, $ctx:expr) => {{
    let (fun, anchor, open, t) = ($fun, $anchor, $open, $z.top);
    *$z.role.add(open) = FNBODY;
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
/// `p` is `=>`.
step!(arrow, z => {
    if (*z.s()).nl(z.p) {
        bad!(z, z.p)
    }
    if z.c as u8 == c::LC | SELF {
        let old = (*z.s()).ctx;
        (*z.s()).ctx = old & AWAIT_CTX;
        body!(z, L_ARROW, z.p, z.p, z.p + 1, old);
        statement!(z)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
step!(function<const DECL: bool>, z => {
    let old = (*z.s()).ctx;
    let i = call!(z, function_head(z.p, if DECL { FN_DECL } else { FN_EXPR }));
    if unlikely(class_at!(z, i) != c::LC) {
        bad!(z, i)
    }
    body!(z, if DECL { L_DECL } else { L_EXPR }, z.p, z.p, i, old);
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
    let i = z.p + 1;
    if level == L_BLOCK {
        return i;
    }
    let t = z.top;
    put!(z, pos!(t.sub(1)), i);
    put!(z, pos!(t.sub(2)), i);
    (*z.s()).ctx = lv!(t.sub(2));
    z.top = t.sub(6);
    if level == L_DECL {
        next_statement!(z, i)
    }
    z.tab = *t.sub(3) as *const F;
    z.fp = *t.sub(4) as *mut u64;
    z.up = *t.sub(5) as *const F;
    if level == L_ARROW {
        whole!(z, i)
    }
    after!(z)
});

step!(leave, z => {
    settle_all!(z, z.p);
    return z.p
});
step!(done, z => { return z.p });
step!(done_behind, z => { return (*z.s()).before(z.p) });
step!(wrong, z => { bad!(z, z.p) });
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
step!(wrong_or_tagged, z => {
    let i = behind!(z);
    bad!(z, i)
});
step!(leave_or_tagged, z => {
    let i = behind!(z);
    settle_all!(z, i);
    return i
});

/// `;`. `OWN`: `fp` is an entry of this statement, `return` or `var`.
step!(semicolon<const OWN: bool>, z => {
    settle_all!(z, z.p);
    let i = z.p + 1;
    if OWN {
        put!(z, pos!(z.fp), i);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z, i)
});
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
/// The statement ends in front of `p` without a semicolon.
step!(end_here<const OWN: bool>, z => { end!(z, z.p) });
step!(new_line<const OWN: bool>, z => {
    if !(*z.s()).nl(z.p) {
        bad!(z, z.p)
    }
    go!(z, end_here::<OWN>)
});
step!(new_line_or_tagged<const OWN: bool>, z => {
    let i = behind!(z);
    if !(*z.s()).nl(i) {
        bad!(z, i)
    }
    end!(z, i)
});
/// What waits for the end of a statement in front of token `p`: `return`, `if`, `else`, loops.
step!(unwind, z => {
    loop {
        let level = lv!(z.top);
        if level < PLAIN {
            break;
        }
        if level == STOP {
            return z.p;
        }
        if level == IF_THEN && z.c as u8 == c::ELSE | SELF {
            *z.top.cast::<u32>().add(1) = PLAIN;
            wait!(z, PLAIN, z.p);
            from_token!(z, z.p + 1);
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
    next_statement!(z, z.p + 1)
});
step!(head<const LEVEL: u32>, z => {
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
});
step!(head_end, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    z.top = z.fp.sub(1);
    z.fp = z.top;
    statement!(z)
});
step!(var, z => {
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = T_DECL.as_ptr();
    declarator!(z)
});
step!(let_, z => {
    if class_at!(z, z.p + 1) == c::ID || {
        let next = k!((*z.s()), z.p + 1);
        is!(next, IDENTISH) || next == LBrace || next == LBracket
    } {
        *z.role.add(z.p) = VAR;
        go!(z, var)
    }
    go!(z, statement_rare)
});
step!(comma_declaration, z => {
    *z.role.add(z.p) = DSEP;
    settle_all!(z, z.p);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    declarator!(z)
});
step!(declarator_rare, z => {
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
});
step!(return_, z => {
    if unlikely(matches!(z.c as u8 ^ SELF, c::SEMI | c::RC | c::EOF) || (*z.s()).new_line_behind(z.p)) {
        let i = (*z.s()).semicolon(z.p + 1);
        put!(z, z.p, i);
        from_token!(z, i);
        next_statement!(z, i)
    }
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = T_RETURN.as_ptr();
    operand!(z)
});
step!(throw, z => {
    if unlikely((*z.s()).new_line_behind(z.p)) {
        bad!(z, z.p + 1)
    }
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    z.tab = T_RETURN.as_ptr();
    operand!(z)
});
step!(for_, z => {
    let i = call!(z, for_head(z.p));
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    from_token!(z, i);
    statement!(z)
});
step!(jump_, z => {
    if unlikely(z.c as u8 != c::SEMI | SELF) {
        go!(z, statement_rare)
    }
    let i = z.p + 2;
    put!(z, z.p, i);
    from_token!(z, i);
    next_statement!(z, i)
});
step!(label, z => {
    if class_at!(z, z.p - 1) != c::ID {
        bad!(z, z.p)
    }
    *z.role.add(z.p - 1) = LABEL;
    *z.role.add(z.p) = LABEL_COLON;
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    statement!(z)
});
step!(statement_rare, z => {
    let x = *z.info.add(z.p) as u8 & 0x7F;
    let i = call!(z, stmt_rare(z.p, x));
    if i == EXPRESSION {
        go!(z, T_STMT[B + x as usize].0)
    }
    from_token!(z, i);
    next_statement!(z, i)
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
static T_DONE: T = {
    let mut t = [F(done); 768];
    let mut i = 0;
    while i < 128 {
        t[C + i] = F(done_behind);
        i += 1;
    }
    t
};

impl Ra {
    /// Where the simple operand in front of event `p` starts.
    #[cold]
    unsafe fn before(&self, p: usize) -> usize {
        unsafe {
            for hop in [1, 3, 5] {
                if p >= hop && *self.info.add(p - hop) == get!(self, p) as u16 | (hop as u16) << 8 {
                    return p - hop;
                }
            }
            p
        }
    }
    /// Runs the engine from `first` at token `i` on the entries up to `top`, returns where it stopped.
    unsafe fn engine(&mut self, first: Step, i: usize, top: *mut u64, fp: *mut u64, tab: *const F, up: *const F) -> usize {
        unsafe {
            let outer = self.top;
            let w = *self.info.add(i) as usize;
            let q = first(self.role, self.link, self.info, i.wrapping_sub(1), i + (w >> 8), w & 0xFF, F(wrong), top, fp, tab, up);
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
            self.engine(enter_statement, p, t.add(3), t.add(3), T_STMT.as_ptr(), T_DONE.as_ptr())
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
            self.engine(enter_operand, p, t.add(3), t.add(3), tab.as_ptr(), T_DONE.as_ptr())
        }
    }
    /// A bracket at `open` on its own.
    unsafe fn bracket(&mut self, first: Step, open: usize, tab: &'static T) -> usize {
        unsafe {
            let t = self.top;
            *t.add(1) = 0;
            *t.add(2) = 0;
            *t.add(3) = open as u64;
            *t.add(4) = open as u64;
            self.engine(first, open + 1, t.add(4), t.add(3), tab.as_ptr(), T_DONE.as_ptr())
        }
    }

    // ------------------------------------------------------------------------------------------ expressions, the rest
