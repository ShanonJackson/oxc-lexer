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
    unsafe fn s(&self) -> *mut Rp {
        unsafe { *self.info.cast::<*mut Rp>().sub(1) }
    }
}
/// One step of the parser. Steps do not return, they jump to the next one.
type Step = unsafe extern "rust-preserve-none" fn(*mut u8, *mut u32, *const u16, usize, usize, usize, F, *mut u64, *mut u64, *const F, *const F) -> usize;
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct F(Step);

/// Parts of a table, chosen by the way an event is reached: an operand is due (`A`), directly behind a closer or another operand that took
/// several steps (`C`), at the start of a statement (`S`).
const A: usize = 0;
const C: usize = 512;
const S: usize = 1024;
/// Added to the code of an event: there is no simple operand in front of it.
const SELF: usize = 256;
type T = [F; 1536];

/// Codes. Most events have their kind; the frequent ones have sixteen codes that tell what comes next: another event right behind it
/// (`..._`), or one operand of one token and then the event (`X_...`), or something else (0).
const X_COMMA: u8 = 1;
const X_RPAREN: u8 = 2;
const X_SEMI: u8 = 3;
const X_EQ: u8 = 4;
const X_LPAREN: u8 = 5;
const X_LBRACKET: u8 = 6;
/// `a ]`, or `var` or `const`
const X_RBRACKET: u8 = 7;
const VAR_: u8 = 7;
/// `a :`, or `if`
const X_COLON: u8 = 8;
const IF_: u8 = 8;
const RBRACE_: u8 = 9;
/// Also `=`
const RETURN_: u8 = 10;
const LBRACE_: u8 = 11;
const SEMI_: u8 = 12;
const LPAREN_: u8 = 13;
const RPAREN_: u8 = 14;
const LBRACKET_: u8 = 15;
/// The first of the sixteen codes of a kind, or 0. No kind that is an event has a number like these codes.
const fn base(kind: u8) -> usize {
    match kind {
        LBrace => 0x60,
        LParen => 0x70,
        RParen => 0xB0,
        RBracket => 0xC0,
        Semi => 0xD0,
        Comma => 0xE0,
        Eq => 0xF0,
        _ => 0,
    }
}
/// The same for the first pass, by `kind - 32`.
const fn by_kind(list: &[(u8, u8)]) -> [u8; 16] {
    let mut t = [0; 16];
    let mut i = 0;
    while i < list.len() {
        t[(list[i].0 - LBrace) as usize] = list[i].1;
        i += 1;
    }
    t
}
static ROWS: [u8; 16] = by_kind(&[(LBrace, 0x6F), (LParen, 0x7F), (RParen, 0xBF), (RBracket, 0xCF), (Semi, 0xDF), (Comma, 0xEF)]);
static BEHIND: [u8; 16] = by_kind(&[
    (Comma, X_COMMA), (RParen, X_RPAREN), (Semi, X_SEMI), (LParen, X_LPAREN), (LBracket, X_LBRACKET), (RBracket, X_RBRACKET), (Colon, X_COLON),
]);
static HERE: [u8; 16] = by_kind(&[
    (RBrace, RBRACE_), (LBrace, LBRACE_), (Semi, SEMI_), (LParen, LPAREN_), (RParen, RPAREN_), (LBracket, LBRACKET_),
]);
/// By the low half of the kind; the low halves are all different.
static KEYWORDS: [u8; 16] = [KwVar, 0, KwIf, 0, KwConst, 0, 0, 0, KwReturn, 0, 0, 0, 0, 0, 0, 0];
static KEYWORD_CODES: [u8; 16] = [VAR_, 0, IF_, 0, VAR_, 0, 0, 0, RETURN_, 0, 0, 0, 0, 0, 0, 0];
const _: () = assert!(KwVar & 15 == 0 && KwIf & 15 == 2 && KwConst & 15 == 4 && KwReturn & 15 == 8);

/// Simple operands and names (of members), as sets of kinds: `SETS_LO[kind & 15] & SETS_HI[kind >> 4]` has a bit of one of these.
const IS_LEAF: u8 = 0x1F;
const IS_NAME: u8 = 0x60;
const fn is_leaf(k: u8) -> bool {
    is_kind(k) && matches!(RC[k as usize], c::TPL..=c::THIS)
}
const fn is_name(k: u8) -> bool {
    is_kind(k) && (k >= KwBreak || matches!(k, Ident | IdentEscaped | PrivateIdent | PrivateIdentEscaped))
}
static SETS_HI: [u8; 16] = [0x21, 0x22, 0, 0, 0, 0, 0, 0, 0x44, 0x48, 0x50, 0, 0x44, 0, 0, 0];
static SETS_LO: [u8; 16] = {
    let mut t = [0x40; 16];
    let mut k = 0;
    while k < 255 {
        if is_leaf(k) {
            t[(k & 15) as usize] |= SETS_HI[(k >> 4) as usize] & IS_LEAF;
        }
        if is_name(k) {
            t[(k & 15) as usize] |= SETS_HI[(k >> 4) as usize] & IS_NAME;
        }
        k += 1;
    }
    // Nothing else may look like one
    let mut k = 0;
    while k < 255 {
        let x = t[(k & 15) as usize] & SETS_HI[(k >> 4) as usize];
        assert!(!is_kind(k) || (x & IS_LEAF != 0) == is_leaf(k) && (x & IS_NAME != 0) == is_name(k));
        k += 1;
    }
    t
};
/// What the first pass knows about a block of tokens by their kinds.
#[derive(Clone, Copy)]
struct Raw {
    role: V,
    /// Mask of simple operands
    leaf: V,
    /// `base | 15` for the frequent events
    row: V,
    /// Code of an event with an operand in front, and without one
    behind: V,
    here: V,
}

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
    $z.q = $z.q + 1 + (w >> 9);
    $z.c = w & 0x1FF;
    $z.h = *$z.tab.add($z.c);
    let f = hold_back!(f);
    go!($z, f.0)
}}; }
/// On to the next event; `$then` tells what to do about it if that is known, `$f` if not.
macro_rules! then { ($z:ident, $then:expr, $f:expr) => {{
    if $then != 0 {
        next!($z, const { THEN[$then] })
    }
    next!($z, $f)
}}; }
/// An operand is due behind `p`, and the place is still the same.
macro_rules! same {
    ($z:ident) => { next!($z, $z.h) };
    ($z:ident, $then:expr) => { then!($z, $then, $z.h) };
}
/// An operand is due behind `p`; the place is new.
macro_rules! operand {
    ($z:ident) => { next!($z, *$z.tab.add($z.c)) };
    ($z:ident, $then:expr) => { then!($z, $then, *$z.tab.add($z.c)) };
}
/// An operand ended with `p`.
macro_rules! after {
    ($z:ident) => { next!($z, *$z.tab.add($z.c + C)) };
    ($z:ident, $then:expr) => { then!($z, $then, *$z.tab.add($z.c + C)) };
}
/// A statement starts behind `p`; `fp` is `top`.
macro_rules! statement {
    ($z:ident) => { statement!($z, 0) };
    ($z:ident, $then:expr) => {{
        $z.tab = T_STMT.as_ptr();
        then!($z, $then, *$z.tab.add($z.c + S))
    }};
}
/// The next event is not the one behind `p` but at or behind token `$i`.
macro_rules! from_token { ($z:ident, $i:expr) => {{
    let i = $i;
    let w = *$z.info.add(i) as usize;
    $z.q = i + (w >> 9);
    $z.c = w & 0x1FF;
}}; }
/// Token `$i` is the event at hand.
macro_rules! event_at { ($z:ident, $i:expr) => {{
    $z.p = $i;
    from_token!($z, $z.p + 1);
    $z.h = *$z.tab.add($z.c);
}}; }
/// `p` does not continue the expression.
macro_rules! other { ($z:ident) => { go!($z, (*$z.tab).0) }; }
/// The role byte of a token, and what it means for the rare steps.
macro_rules! byte { ($z:ident, $i:expr) => { *$z.role.add($i) }; }
macro_rules! class_at { ($z:ident, $i:expr) => { *OLD.as_ptr().add(*$z.role.add($i) as usize) }; }
macro_rules! role { ($z:ident, $i:expr, $r:expr) => { *$z.role.add($i) = const { e($r) } }; }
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
macro_rules! next_statement {
    ($z:ident, $i:expr) => { next_statement!($z, $i, 0) };
    ($z:ident, $i:expr, $then:expr) => {{
        $z.fp = $z.top;
        if unlikely(lv!($z.top) >= PLAIN) {
            $z.p = $i;
            go!($z, unwind)
        }
        statement!($z, $then)
    }};
}
/// `a =` of a declaration behind `p`.
macro_rules! declarator { ($z:ident) => {{
    let to = $z.role.add($z.p + 1).cast::<u16>();
    if likely(to.read_unaligned() == const { u16::from_le_bytes([Ident, Eq]) }) {
        to.write_unaligned(const { u16::from_le_bytes([e(BIND), e(INIT)]) });
        wait!($z, LOW, $z.p + 2);
        from_token!($z, $z.p + 3);
        operand!($z)
    }
    go!($z, declarator_rare)
}}; }
/// An object member starts behind `p`, `fp[1]` is written.
macro_rules! member { ($z:ident) => {{
    let to = $z.role.add($z.p + 1);
    if likely(*to.add(1) == Colon && is!(*to, KEYISH)) {
        *to = const { e(KEY) };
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
    if matches!(class_at!($z, i), c::CM | c::CASE | c::EOF | c::RP | c::RB | c::RC | c::TT | c::COLON | c::SEMI | c::TM) {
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
    role!(z, z.p, COND_C);
    shut!(z);
    wait!(z, LOW, z.p);
    operand!(z)
});
/// `=` or `op=` behind `a` or `a.b`.
step!(assign<const THEN_: usize>, z => {
    // The byte in front is `Ident` or `DOT_NAME`
    if unlikely(byte!(z, z.p - 1).wrapping_add(1) & !2 != 0 || lv!(z.top) >= INFIX) {
        go!(z, assign_rare)
    }
    wait!(z, LOW, z.p);
    same!(z, THEN_)
});
/// `=` or `op=` behind a closer or something else.
step!(assign_rare, z => {
    if lv!(z.top) >= INFIX {
        bad!(z, z.p)
    }
    let last = class_at!(z, z.p - 1);
    if unlikely(!(last == c::RB && class_at!(z, *z.link.add(z.p - 1) as usize) == c::LB) && last != c::ID) {
        call!(z, target_of(z.p, class_at!(z, z.p)));
    }
    wait!(z, LOW, z.p);
    same!(z)
});
/// `(` of a call.
step!(call_open<const THEN_: usize>, z => {
    open!(z, T_ARGS.as_ptr(), z.p);
    operand!(z, THEN_)
});
/// `f()`, `f(a)`
step!(call_flat, z => {
    put!(z, z.p, z.q);
    put!(z, z.q, z.p);
    from_token!(z, z.q + 1);
    after!(z)
});
/// Either of the two.
step!(call_any, z => {
    if byte!(z, z.q) == RParen {
        go!(z, call_flat)
    }
    go!(z, call_open::<0>)
});
step!(index_open, z => {
    if likely(byte!(z, z.q) == RBracket && z.c < SELF) {
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        from_token!(z, z.q + 1);
        after!(z)
    }
    open!(z, T_INDEX.as_ptr(), z.p);
    operand!(z)
});
/// `)` or `]`.
step!(close<const THEN_: usize>, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    after!(z, THEN_)
});
/// `) ;` or `] ;`, usually the end of a statement.
step!(close_semicolon, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    let place = (z.tab as usize).wrapping_sub(T_STMT.as_ptr() as usize);
    if unlikely(place >= size_of::<[T; 3]>()) {
        after!(z)
    }
    // As in `semicolon`
    let own = (place != 0) as usize;
    z.p = z.q;
    settle_all!(z, z.p);
    let i = z.p + 1;
    // Without an entry of its own the statement stands on one whose link is written again when that ends.
    put!(z, pos!(z.fp), i);
    z.top = z.fp.sub(own);
    from_token!(z, i);
    next_statement!(z, i)
});
/// `) =` or `] =`; the code may also stand for `] return`.
step!(close_assign, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    if unlikely(byte!(z, z.q) != Eq) {
        after!(z)
    }
    after!(z, ASSIGN_)
});
step!(comma_list<const THEN_: usize>, z => {
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same!(z, THEN_)
});
/// `f()`, `f(a, )`, `[a, ]`
step!(close_empty, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && byte!(z, z.p - 1) != Comma) {
        bad!(z, z.p)
    }
    go!(z, close::<0>)
});
/// `[, a]`
step!(hole, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && byte!(z, z.p - 1) != Comma) {
        bad!(z, z.p)
    }
    go!(z, comma_list::<0>)
});
step!(spread, z => {
    if unlikely(z.p - 1 != pos!(z.fp) && byte!(z, z.p - 1) != Comma) {
        bad!(z, z.p)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
step!(comma_seq, z => {
    role!(z, z.p, SEQ);
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same!(z)
});
step!(comma_group, z => {
    if unlikely(matches!(byte!(z, z.p + 1), RParen | Ellipsis)) {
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
    role!(z, z.p, SEQ);
    settle_all!(z, z.p);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    same!(z)
});
/// `(` where an operand is due, of an arrow function perhaps.
step!(group_any, z => {
    if matches!(byte!(z, z.q), RParen | Comma | Ellipsis) {
        // `() =>`, `(...a) =>`, `(a, b) =>`
        let mut i = z.p + 1;
        while z.role.add(i).cast::<u16>().read_unaligned() == const { u16::from_le_bytes([Ident, Comma]) } {
            i += 2;
        }
        if (byte!(z, i) == Ident && byte!(z, i + 1) == RParen && byte!(z, i + 2) == Arrow)
            || (i == z.p + 1 && matches!(byte!(z, i), RParen | Ellipsis))
        {
            if lv!(z.top) >= INFIX {
                bad!(z, z.p)
            }
            let i = call!(z, arrow_head(z.p));
            event_at!(z, i);
            go!(z, arrow)
        }
    }
    go!(z, group::<0>)
});
step!(group<const THEN_: usize>, z => {
    role!(z, z.p, GROUP);
    open!(z, T_GROUP.as_ptr(), z.p);
    operand!(z, THEN_)
});
step!(array, z => {
    role!(z, z.p, ARRAY);
    open!(z, T_ARRAY.as_ptr(), z.p);
    operand!(z)
});
/// `{}`
step!(object_empty, z => {
    role!(z, z.p, OBJECT);
    put!(z, z.p, z.q);
    put!(z, z.q, z.p);
    from_token!(z, z.q + 1);
    after!(z)
});
step!(object, z => {
    role!(z, z.p, OBJECT);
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
    if !matches!(byte!(z, i), Comma | RBrace) {
        bad!(z, i)
    }
    from_token!(z, i);
    after!(z)
});
step!(unary, z => {
    role!(z, z.p, UNARY);
    wait!(z, UNARY_LV, z.p);
    same!(z)
});
step!(primary, z => {
    let free = lv!(z.top) < INFIX;
    let x = RC[k!((*z.s()), z.p) as usize];
    let i = call!(z, primary(z.p, x, free));
    if unlikely(i & WHOLE != 0) {
        whole!(z, i & !WHOLE)
    }
    from_token!(z, i);
    after!(z)
});
/// `.a`, the operand in front took several steps.
step!(dot, z => {
    if unlikely(byte!(z, z.p + 1) != DOT_NAME) {
        bad!(z, z.p + 1)
    }
    same!(z)
});
step!(optional, z => {
    if unlikely(!matches!(byte!(z, z.p + 1), QDOT_NAME | LParen | LBracket)) {
        bad!(z, z.p + 1)
    }
    // Whatever follows, it is not assignable
    next!(z, *z.tab.add(C + (z.c | SELF)))
});
step!(tagged, z => {
    role!(z, z.p, TAGGED);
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
    role!(z, z.p - 1, BIND);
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
    role!($z, open, FNBODY);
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
    if byte!(z, z.p + 1) == LBrace {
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
    if unlikely(byte!(z, i) != LBrace) {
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
        role!($z, i, TAGGED);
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
step!(semicolon<const OWN: bool, const THEN_: usize>, z => {
    settle_all!(z, z.p);
    let i = z.p + 1;
    if OWN {
        put!(z, pos!(z.fp), i);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z, i, THEN_)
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
        if level == IF_THEN && z.c == KwElse as usize | SELF {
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
step!(block_open<const THEN_: usize>, z => {
    wait!(z, OPEN, z.p);
    z.fp = z.top;
    statement!(z, THEN_)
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
    if unlikely(byte!(z, i) != LParen) {
        bad!(z, i)
    }
    role!(z, i, HEAD);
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
step!(head_end<const THEN_: usize>, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    z.top = z.fp.sub(1);
    z.fp = z.top;
    statement!(z, THEN_)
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
        role!(z, z.p, VAR);
        go!(z, var)
    }
    go!(z, statement_rare)
});
step!(comma_declaration, z => {
    role!(z, z.p, DSEP);
    settle_all!(z, z.p);
    z.top = z.fp;
    wait!(z, LOW, z.p);
    declarator!(z)
});
step!(declarator_rare, z => {
    let mut i = z.p + 1;
    if class_at!(z, i) == c::ID {
        role!(z, i, BIND);
        i += 1;
    } else {
        i = call!(z, binding_rare(i));
    }
    if class_at!(z, i) == c::EQ {
        role!(z, i, INIT);
        wait!(z, LOW, i);
        from_token!(z, i + 1);
        operand!(z)
    }
    whole!(z, i)
});
step!(return_, z => {
    if unlikely(matches!(byte!(z, z.p + 1), Semi | RBrace | Eof) || (*z.s()).new_line_behind(z.p)) {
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
    if unlikely(byte!(z, z.p + 1) != Semi) {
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
    role!(z, z.p - 1, LABEL);
    role!(z, z.p, LABEL_COLON);
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    statement!(z)
});
step!(statement_rare, z => {
    let x = RC[k!((*z.s()), z.p) as usize];
    let i = call!(z, stmt_rare(z.p, x));
    if i == EXPRESSION {
        // As where an operand is due
        go!(z, T_STMT[*z.info.add(z.p) as usize & 0x1FF].0)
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
/// Second events whose codes have two meanings.
step!(var_known, z => {
    if unlikely(!matches!(byte!(z, z.p), KwVar | KwConst)) {
        bad!(z, z.p)
    }
    go!(z, var)
});
step!(return_known, z => {
    if unlikely(byte!(z, z.p) != KwReturn) {
        bad!(z, z.p)
    }
    go!(z, return_)
});
step!(if_or_label, z => {
    if unlikely(byte!(z, z.p) != KwIf) {
        go!(z, label)
    }
    go!(z, head::<IF_THEN>)
});
step!(close_bracket_known, z => {
    if unlikely(byte!(z, z.p) != RBracket) {
        bad!(z, z.p)
    }
    go!(z, close::<0>)
});
/// What a step may go on to without asking.
const COMMA_: usize = 1;
const CLOSE_: usize = 2;
const END_: usize = 3;
const BLOCK_: usize = 4;
const VAR__: usize = 5;
const BLOCK_END_: usize = 6;
const CALL_: usize = 7;
const IF__: usize = 8;
const OBJECT_: usize = 9;
const LET_BE_: usize = 10;
const RETURN__: usize = 11;
const INDEX_: usize = 12;
const ARRAY_: usize = 13;
const GROUP_: usize = 14;
const ASSIGN_: usize = 15;
const CLOSE_BRACKET_: usize = 16;
const THEN: [F; 17] = [
    F(wrong), F(comma_list::<0>), F(close::<0>), F(semicolon::<false, 0>), F(block_open::<0>), F(var_known), F(block_end), F(call_any),
    F(if_or_label), F(object), F(assign::<0>), F(return_known), F(index_open), F(array), F(group_any), F(assign_rare), F(close_bracket_known),
];
step!(enter_operand, z => { operand!(z) });
step!(enter_member, z => { member!(z) });
step!(enter_statement, z => { statement!(z) });

/// Tables by token class first: a simple operand in front (`A`), a token where an operand is due (`B`), an operand or the event directly behind
/// a closer (`C`, `D`), an operand or a token that starts a statement (`S`, `R`).
mod by {
    pub const A: usize = 0;
    pub const B: usize = 128;
    pub const C: usize = 256;
    pub const D: usize = 384;
    pub const S: usize = 512;
    pub const R: usize = 640;
}
type ByClass = [F; 768];
/// What all places in an expression have in common; `other` is for events that do not continue it.
const fn expression(other: F, other_behind: F) -> ByClass {
    let mut t = [other; 768];
    let mut i = 0;
    while i < 128 {
        t[by::B + i] = F(primary);
        t[by::C + i] = other_behind;
        i += 1;
    }
    t[by::B + c::LP as usize] = F(group_any);
    t[by::B + c::LB as usize] = F(array);
    t[by::B + c::LC as usize] = F(object);
    t[by::B + c::UNOP as usize] = F(unary);
    t[by::B + c::ADD as usize] = F(unary);
    t[by::B + c::FN as usize] = F(function::<false>);
    let mut from = by::A;
    loop {
        macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[from + c::$x as usize] = F($f);)+ } }
        m! {
            OROR => infix::<{ c::OROR as u32 }>, ANDAND => infix::<{ c::ANDAND as u32 }>, BOR => infix::<{ c::BOR as u32 }>,
            XOR => infix::<{ c::XOR as u32 }>, BAND => infix::<{ c::BAND as u32 }>, EQL => infix::<{ c::EQL as u32 }>,
            REL => infix::<{ c::REL as u32 }>, SHIFT => infix::<{ c::SHIFT as u32 }>, ADD => infix::<{ c::ADD as u32 }>,
            MUL => infix::<{ c::MUL as u32 }>, POW => power, QUES => question, LP => call_open::<0>, LB => index_open, DOT => dot,
            QDOT => optional, TPL => tagged, TH => tagged_long, INCDEC => postfix,
        }
        t[from + c::EQ as usize] = if from == by::A { F(assign::<0>) } else { F(assign_rare) };
        t[from + c::ASOP as usize] = t[from + c::EQ as usize];
        t[from + c::ARROW as usize] = if from == by::A { F(arrow_name) } else { F(arrow_group) };
        if from == by::D {
            break;
        }
        from = by::D;
    }
    t
}
/// The same with an entry for one class behind an operand of either sort.
const fn with(mut t: ByClass, x: u8, f: F) -> ByClass {
    t[by::A + x as usize] = f;
    t[by::D + x as usize] = f;
    t
}
const fn starting(mut t: ByClass, x: u8, f: F) -> ByClass {
    t[by::B + x as usize] = f;
    t
}
const fn statements<const OWN: bool>(comma: F) -> ByClass {
    let t = expression(F(new_line::<OWN>), F(new_line_or_tagged::<OWN>));
    let t = with(t, c::SEMI, F(semicolon::<OWN, 0>));
    let t = with(t, c::RC, F(end_here::<OWN>));
    let t = with(t, c::EOF, F(end_here::<OWN>));
    with(t, c::CM, comma)
}
const STATEMENT: ByClass = {
    let mut t = statements::<false>(F(comma_all));
    let mut i = 0;
    while i < 128 {
        t[by::S + i] = t[by::A + i];
        t[by::R + i] = F(statement_rare);
        i += 1;
    }
    t[by::S + c::COLON as usize] = F(label);
    macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[by::R + c::$x as usize] = $f;)+ } }
    m! {
        LP => t[by::B + c::LP as usize], LB => t[by::B + c::LB as usize], UNOP => t[by::B + c::UNOP as usize],
        ADD => t[by::B + c::ADD as usize],
        TH => F(primary), INCDEC => F(primary), NEW => F(primary), SUPER => F(primary),
        LC => F(block_open::<0>), RC => F(block_end), VAR => F(var), LET => F(let_), IF => F(head::<IF_THEN>), WHILE => F(head::<PLAIN>),
        WITH => F(head::<PLAIN>), RETURN => F(return_), THROW => F(throw), FN => F(function::<true>), FOR => F(for_), BREAK => F(jump_),
        CONTINUE => F(jump_), EOF => F(end_of_file), CASE => F(clause_end), DEFAULT => F(clause_end),
    }
    t
};
const WRONG: ByClass = expression(F(wrong), F(wrong_or_tagged));
const LEAVE: ByClass = expression(F(leave), F(leave_or_tagged));
const LEAVE_SEQ: ByClass = with(LEAVE, c::CM, F(comma_all));

/// By the codes of events, all sixteen of a frequent one the same.
const fn by_code(o: ByClass) -> T {
    let mut t = [o[0]; 1536];
    let mut part = 0;
    while part < 6 {
        let mut k = 0;
        while k < 256 {
            let at = part * 256;
            let f = o[part * 128 + CODES.1[k] as usize % 128];
            if is_kind(k as u8) && k != KwUsing as usize {
                t[at + k] = f;
                let first = base(k as u8);
                let mut i = 0;
                while first != 0 && i < 16 {
                    t[at + first + i] = f;
                    i += 1;
                }
            }
            k += 1;
        }
        part += 1;
    }
    t
}
/// Steps for two events at once, `$row` and what comes next, in the parts `$at`.
macro_rules! pairs { ($t:ident, [$($at:expr),+], $row:ident: $($next:ident => $f:expr),+ $(,)?) => {
    if PAIRS { for_each!($t, [$($at),+], $row, {$($next => $f),+}) }
}; }
macro_rules! for_each {
    ($t:ident, [$at:expr $(, $more:expr)*], $row:ident, {$($next:ident => $f:expr),+}) => {{
        $($t[$at + base($row) + $next as usize] = F($f);)+
        for_each!($t, [$($more),*], $row, {$($next => $f),+})
    }};
    ($t:ident, [], $row:ident, {$($next:ident => $f:expr),+}) => {{}};
}
/// For experiments: without pairs.
const PAIRS: bool = VARIANT != 2;
/// Any place where an operand can start.
const fn place(o: ByClass) -> T {
    let mut t = by_code(o);
    for_each!(t, [A, C | SELF, S], LParen, { X_RPAREN => call_flat, RPAREN_ => call_flat });
    for_each!(t, [A | SELF], LBrace, { RBRACE_ => object_empty });
    // Only `(` in front of `)`, `,` or something unusual can start an arrow function.
    for_each!(t, [A | SELF], LParen, { X_SEMI => group::<0>, X_EQ => group::<0>, X_LPAREN => group::<0>, X_LBRACKET => group::<0>, LPAREN_ => group::<0> });
    pairs!(t, [A, C | SELF, S], LParen: X_COMMA => call_open::<COMMA_>, X_LPAREN => call_open::<CALL_>, X_LBRACKET => call_open::<INDEX_>,
        LBRACE_ => call_open::<OBJECT_>, LPAREN_ => call_open::<GROUP_>, LBRACKET_ => call_open::<ARRAY_>);
    pairs!(t, [A | SELF], LParen: X_EQ => group::<LET_BE_>, X_LPAREN => group::<CALL_>, X_LBRACKET => group::<INDEX_>, LPAREN_ => group::<GROUP_>);
    t
}
/// Lists of expressions.
const fn list(o: ByClass) -> T {
    let mut t = place(o);
    pairs!(t, [A, C | SELF], Comma: X_COMMA => comma_list::<COMMA_>, X_LPAREN => comma_list::<CALL_>, X_LBRACKET => comma_list::<INDEX_>,
        LBRACE_ => comma_list::<OBJECT_>, LPAREN_ => comma_list::<GROUP_>, LBRACKET_ => comma_list::<ARRAY_>);
    t
}
/// A bracket that `$row` closes.
macro_rules! closed { ($t:ident, $row:ident) => {
    pairs!($t, [A, C | SELF], $row: SEMI_ => close_semicolon, LPAREN_ => close::<CALL_>, RETURN_ => close_assign)
}; }
const fn statement_place<const OWN: bool>(o: ByClass) -> T {
    let mut t = place(o);
    pairs!(t, [A, C | SELF], Semi: RBRACE_ => semicolon::<OWN, BLOCK_END_>, VAR_ => semicolon::<OWN, VAR__>, IF_ => semicolon::<OWN, IF__>,
        RETURN_ => semicolon::<OWN, RETURN__>, X_EQ => semicolon::<OWN, LET_BE_>, X_LPAREN => semicolon::<OWN, CALL_>,
        X_LBRACKET => semicolon::<OWN, INDEX_>);
    t
}
/// The places in which a statement can end are next to each other: `close_semicolon` counts on it.
static STATEMENTS: [T; 3] = [
    {
        let mut t = statement_place::<false>(STATEMENT);
        // `(` starts a statement as it starts an operand
        let mut i = 0;
        while i < 16 {
            t[S + SELF + base(LParen) + i] = t[A + SELF + base(LParen) + i];
            i += 1;
        }
        pairs!(t, [A, S], Eq: X_SEMI => assign::<END_>, X_LPAREN => assign::<CALL_>, X_LBRACKET => assign::<INDEX_>, LPAREN_ => assign::<GROUP_>,
            LBRACE_ => assign::<OBJECT_>, LBRACKET_ => assign::<ARRAY_>);
        pairs!(t, [S | SELF], LBrace: RBRACE_ => block_open::<BLOCK_END_>, VAR_ => block_open::<VAR__>, IF_ => block_open::<IF__>,
            RETURN_ => block_open::<RETURN__>, X_EQ => block_open::<LET_BE_>, X_LPAREN => block_open::<CALL_>, X_LBRACKET => block_open::<INDEX_>);
        t
    },
    statement_place::<true>(statements::<true>(F(comma_declaration))),
    statement_place::<true>(statements::<true>(F(comma_all))),
];
const T_STMT: &T = &STATEMENTS[0];
const T_DECL: &T = &STATEMENTS[1];
const T_RETURN: &T = &STATEMENTS[2];
static T_ARGS: T = {
    let mut t = list(starting(starting(with(with(WRONG, c::CM, F(comma_list::<0>)), c::RP, F(close::<0>)), c::RP, F(close_empty)), c::SPREAD, F(spread)));
    pairs!(t, [A, C | SELF], Comma: X_RPAREN => comma_list::<CLOSE_>);
    closed!(t, RParen);
    t
};
static T_ARRAY: T = {
    let mut t = list(starting(
        starting(starting(with(with(WRONG, c::CM, F(comma_list::<0>)), c::RB, F(close::<0>)), c::RB, F(close_empty)), c::SPREAD, F(spread)),
        c::CM,
        F(hole),
    ));
    pairs!(t, [A, C | SELF], Comma: X_RBRACKET => comma_list::<CLOSE_BRACKET_>);
    closed!(t, RBracket);
    t
};
static T_INDEX: T = {
    let mut t = place(with(with(WRONG, c::CM, F(comma_seq)), c::RB, F(close::<0>)));
    closed!(t, RBracket);
    t
};
static T_GROUP: T = {
    let mut t = place(with(with(WRONG, c::CM, F(comma_group)), c::RP, F(close::<0>)));
    closed!(t, RParen);
    pairs!(t, [A], Eq: X_RPAREN => assign::<CLOSE_>);
    t
};
/// `(a)` where no arrow function can be.
static T_PAREN: T = place(with(with(WRONG, c::CM, F(comma_seq)), c::RP, F(close::<0>)));
static T_HEAD: T = {
    let mut t = place(with(with(WRONG, c::CM, F(comma_seq)), c::RP, F(head_end::<0>)));
    pairs!(t, [A, C | SELF], RParen: LBRACE_ => head_end::<BLOCK_>, RETURN_ => head_end::<RETURN__>, X_EQ => head_end::<LET_BE_>,
        X_LPAREN => head_end::<CALL_>);
    t
};
static T_OBJ: T = place(with(with(WRONG, c::CM, F(comma_object)), c::RC, F(close::<0>)));
static T_COND: T = place(with(WRONG, c::COLON, F(cond_colon)));
static T_SEQ: T = place(LEAVE_SEQ);
static T_ONE: T = place(LEAVE);
static T_SEQ_NO_IN: T = place(with(LEAVE_SEQ, c::REL, F(relation_no_in)));
static T_ONE_NO_IN: T = place(with(LEAVE, c::REL, F(relation_no_in)));
/// Outside of a bracket that was read on its own.
static T_DONE: T = {
    let mut t = [F(done); 1536];
    let mut i = 0;
    while i < SELF {
        t[C + i] = F(done_behind);
        i += 1;
    }
    t
};

impl Rp {
    /// Where the simple operand in front of event `p` starts.
    #[cold]
    unsafe fn before(&self, p: usize) -> usize {
        unsafe {
            for hop in [5, 3, 1] {
                if p >= hop && *self.info.add(p - hop) as usize >> 8 == hop << 1 {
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
            // The first four elements hold a pointer to this parser. Every start of the engine writes its own: the compiler may otherwise
            // assume that the steps leave alone what `&mut self` refers to.
            let me: *mut Rp = self;
            (*me).lanes.as_mut_ptr().cast::<*mut Rp>().write_unaligned(me);
            let w = *self.info.add(i) as usize;
            let q = first(self.role, self.link, self.info, i.wrapping_sub(1), i + (w >> 9), w & 0x1FF, F(wrong), top, fp, tab, up);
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

