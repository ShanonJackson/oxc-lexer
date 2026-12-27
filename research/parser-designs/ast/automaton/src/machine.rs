//! What the steps of the builder share: their state, how one step leads to the next, open brackets, memory.
use crate::events::Rest;
use crate::nodes::Blank;
use ast_common::raw::{NO_SCOPE, Val};
use core::arch::x86_64::*;

pub use ast_common::kinds;
pub use ast_common::leaves::id;
pub use ast_common::raw::{NONE_EXPRESSION, NONE_STATEMENT, set_end, vector};

/// A bracket or function that is open, or a list of statements. What a bracket interrupts is kept here until it closes.
#[repr(C)]
pub struct Frame {
    /// `St::hole`, `St::tab` and `St::pending` around the bracket.
    pub hole: *mut u8,
    pub tab: *const F,
    pub pending: u64,
    /// The node that the bracket belongs to.
    pub node: *mut u8,
    /// Where its list starts on the stack.
    pub base: *mut u8,
    /// What to do about events where a statement can start.
    pub list: *const F,
    /// What to do about events where an element of a pattern, a parameter or a member of a class can start.
    pub home: *const F,
    /// The function around a body, the class around its members, the clause at hand in a `switch`.
    pub owner: *mut u8,
    /// What a function is for the event behind it.
    pub result: Val,
    /// `Cx::ends` where the function began.
    pub ends: *mut u64,
    /// The node of the statement at hand, which an expression statement has got before anyone knows that it is one, and where the statement goes.
    pub stmt: *mut u8,
    pub slot: *mut u8,
    /// The last `if` that can get an `else`, the last `do` that waits for its `while`, the last `?` that waits for its `:`. Each points to the one before
    /// it, from the last pointer in its node.
    pub ifs: *mut u8,
    pub dos: *mut u8,
    pub conds: *mut u8,
    /// The `try` or `catch` at hand.
    pub attempt: *mut u8,
    /// The declaration at hand, its last declarator, and where the declarators start on the stack if there are several.
    pub var: *mut u8,
    pub decl: *mut u8,
    pub decls: *mut u8,
    /// Where the sequence at hand is.
    pub root: *mut u8,
    /// The first token of the body, or of a member with a computed key.
    pub token: usize,
    /// The last `new` that has arguments.
    pub new: usize,
    /// By level, where the expression is that an operator of this level or a looser one behind it has as its left side.
    pub slots: [*mut u8; 16],
}

/// The state, in registers.
#[derive(Clone, Copy)]
pub struct St {
    /// The next event.
    pub ev: *const u32,
    /// The token of the event at hand.
    pub i: usize,
    /// By token, the expression that ends there. Only those around the event exist, see `Ring`.
    pub val: *mut Val,
    pub spans: *const u64,
    /// Free memory.
    pub bump: *mut u8,
    /// Where the next operand goes.
    pub hole: *mut u8,
    pub fp: *mut Frame,
    /// The end of the lists under construction.
    pub top: *mut u8,
    /// What to do about an event, by its role: this is the place in the grammar.
    pub tab: *const F,
    pub cx: *mut Cx,
    /// The levels of the operators whose right side is still open: 4 to 14, `PREFIXED` and `SEQUENCE`.
    pub pending: u64,
}
/// `++a` or `new a` without arguments
pub const PREFIXED: usize = 15;
/// There is a comma in the expression at hand.
pub const SEQUENCE: u64 = 1 << 1;

/// One step. Steps do not return, they jump to the next one; the last one says where the program was refused, or `DONE_WELL`.
pub type Step =
    unsafe extern "rust-preserve-none" fn(*const u32, usize, *mut Val, *const u64, *mut u8, *mut u8, *mut Frame, *mut u8, *const F, *mut Cx, u64) -> usize;
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct F(pub Step);
pub const DONE_WELL: usize = usize::MAX;

/// What does not change or is not needed all the time. It stays where it is from one program to the next.
#[repr(C)]
pub struct Cx {
    /// Nodes that end where their last child does: the address, and in the upper 16 bits which word of the node points to that child.
    pub ends: *mut u64,
    /// Lists have to end in front of this.
    pub limit: *mut u8,
    pub kinds: *const u8,
    pub role: *const u8,
    /// The third word of a vector.
    pub arena: u64,
    pub rest: *mut Rest,
    pub blank: Blank,
    /// An empty vector with a word behind it.
    pub empty: [u64; 4],
    /// An operand or node that belongs nowhere can be written to this.
    pub scratch: [u64; 4],
    /// What a token has in `val` that ends no expression
    pub nothing: Val,
    /// The ends of what is reserved for nodes, for lists under construction and for `ends`.
    #[cfg(debug_assertions)]
    pub reserved: (*const u8, *const u8, *const u64),
}
#[cfg(debug_assertions)]
impl Cx {
    /// Whether that has been enough so far.
    pub fn fits(&self, bump: *const u8, top: *const u8) {
        let (nodes, lists, ends) = self.reserved;
        assert!(bump <= nodes && top <= lists && self.ends.cast_const() <= ends, "{bump:?} {top:?} {:?} are behind the ends {:?}", self.ends, self.reserved);
    }
}

macro_rules! step {
    ($(#[$m:meta])* $name:ident $(<$(const $g:ident: $t:ty),+>)? ($z:ident) $body:block) => {
        $(#[$m])*
        pub unsafe extern "rust-preserve-none" fn $name $(<$(const $g: $t),+>)? (
            ev: *const u32, i: usize, val: *mut Val, spans: *const u64, bump: *mut u8, hole: *mut u8, fp: *mut Frame, top: *mut u8, tab: *const F,
            cx: *mut Cx, pending: u64,
        ) -> usize {
            #[allow(unused_mut)]
            let mut $z = St { ev, i, val, spans, bump, hole, fp, top, tab, cx, pending };
            $body
        }
    };
}
macro_rules! go { ($z:ident, $($f:tt)+) => {
    become $($f)+($z.ev, $z.i, $z.val, $z.spans, $z.bump, $z.hole, $z.fp, $z.top, $z.tab, $z.cx, $z.pending)
}; }
/// The step for the next event, if table `$tab` is the place in the grammar then. A step asks for it first: the processor guesses where the jump at the end
/// goes, and the sooner it finds out that it was wrong, the less it has done in vain.
macro_rules! ahead {
    ($z:ident, $tab:expr) => { ahead!($z, $tab, $z.ev) };
    ($z:ident, $tab:expr, $ev:expr) => { *$tab.add(*$ev as u8 as usize) };
}
/// On to the next event, whose step is `$then` if that is known already.
macro_rules! next {
    ($z:ident) => {{
        let then = ahead!($z, $z.tab);
        next!($z, then)
    }};
    ($z:ident, $then:expr) => {{
        let then: F = $then;
        #[cfg(debug_assertions)]
        cx!($z).fits($z.bump, $z.top);
        $z.i = (*$z.ev >> 8) as usize;
        $z.ev = $z.ev.add(1);
        go!($z, (then.0))
    }};
}
/// The same event once more, as if it had role `$role`.
macro_rules! as_if { ($z:ident, $role:expr) => {{
    let f = *$z.tab.add($role as usize);
    go!($z, (f.0))
}}; }
/// The next event is a bracket that needs nothing done. This is where the one behind it is, or the same place again if the bracket is not known yet because
/// the window ends here.
macro_rules! behind_bracket { ($z:ident) => { $z.ev.add((*$z.ev as u8 != WINDOW) as usize) }; }
/// Goes to `$ev`, which `behind_bracket` has found. The place in the grammar is table `$tab` then, or `$wait`, where the bracket is still to come.
macro_rules! skip { ($z:ident, $ev:expr, $tab:expr, $wait:expr) => {{
    let ev: *const u32 = $ev;
    $z.tab = if ev == $z.ev { $wait.as_ptr() } else { $tab };
    $z.ev = ev;
}}; }
macro_rules! cx { ($z:ident) => { (*$z.cx) }; }
macro_rules! rest { ($z:ident) => { (*cx!($z).rest) }; }
macro_rules! frame { ($z:ident) => { (*$z.fp) }; }
macro_rules! kind { ($z:ident, $i:expr) => { *cx!($z).kinds.add($i) }; }
macro_rules! role { ($z:ident, $i:expr) => { *cx!($z).role.add($i) }; }
macro_rules! start_of { ($z:ident, $i:expr) => { *$z.spans.add($i).cast::<u32>() }; }
macro_rules! end_of { ($z:ident, $i:expr) => { *$z.spans.add($i).cast::<u32>().add(1) }; }
/// The expression that ends with token `$i`.
macro_rules! val { ($z:ident, $i:expr) => { *$z.val.wrapping_add($i) }; }
/// The one that ends in front of the event.
macro_rules! x { ($z:ident) => { *$z.val.wrapping_add($z.i).wrapping_sub(1) }; }
/// Whether there is none.
macro_rules! nothing { ($z:ident, $x:expr) => { $x == cx!($z).nothing }; }
/// The expression in front of the event goes where it belongs.
macro_rules! operand { ($z:ident) => {{
    let x = x!($z);
    put($z.hole, x);
    x
}}; }
/// The same where there may be none.
macro_rules! operand_or_none { ($z:ident) => {{
    let x = x!($z);
    put($z.hole, Val(x.0 | if nothing!($z, x) { NONE_EXPRESSION as u64 } else { 0 }));
}}; }
macro_rules! alloc { ($z:ident, $size:expr) => {{
    let n = $z.bump;
    $z.bump = n.add($size);
    n
}}; }
macro_rules! scratch { ($z:ident) => { (&raw mut cx!($z).scratch).cast::<u8>() }; }
/// A vector without elements goes to `$to`.
macro_rules! empty { ($z:ident, $to:expr) => { vector($to, 8 as *const u8, 0, cx!($z).arena) }; }
/// Node `$n` ends with the child that the pointer at `$at` leads to. That end is filled in when the function is complete.
macro_rules! ends_with { ($z:ident, $n:expr, $at:expr) => {{
    let p = cx!($z).ends;
    *p = $n as u64 | ($at as u64 / 8) << 48;
    cx!($z).ends = p.add(1);
}}; }
/// Fills in the ends of all nodes since `$from`. A child comes later than what it is a part of, so it goes backwards.
macro_rules! settle { ($z:ident, $from:expr) => {{
    let from = $from;
    let mut p = cx!($z).ends;
    cx!($z).ends = from;
    while p > from {
        p = p.sub(1);
        let e = *p;
        let n = (e << 16 >> 16) as *mut u8;
        let child = *n.cast::<*const u32>().add((e >> 48) as usize);
        let end = n.cast::<u32>().add(1);
        *end = (*end).max(*child.add(1));
    }
}}; }
/// Opens a bracket that belongs to node `$node`.
macro_rules! push { ($z:ident, $node:expr, $tab:expr) => {{
    let f = $z.fp.add(1);
    (*f).hole = $z.hole;
    (*f).tab = $z.tab;
    (*f).pending = $z.pending;
    (*f).node = $node;
    $z.fp = f;
    $z.pending = 0;
    $z.tab = $tab.as_ptr();
}}; }
macro_rules! pop { ($z:ident) => {{
    let f = $z.fp;
    $z.hole = (*f).hole;
    $z.tab = (*f).tab;
    $z.pending = (*f).pending;
    $z.fp = f.sub(1);
}}; }
/// The next element of a list goes to the end of the stack.
macro_rules! element { ($z:ident) => {{
    $z.hole = $z.top;
    $z.top = $z.top.add(16);
    $z.pending = 0;
}}; }
/// How many bytes of list are on the stack.
macro_rules! listed { ($z:ident) => { $z.top.offset_from_unsigned(frame!($z).base) }; }
/// Room for a list of so many bytes. If there is none, step `$again` starts once more with a new block, so nothing may have happened yet that must not
/// happen twice.
macro_rules! room { ($z:ident, $bytes:expr, $again:expr) => {
    if unlikely($z.bump.wrapping_add($bytes) > cx!($z).limit) {
        rest!($z).again = Some(F($again));
        rest!($z).want = $bytes;
        go!($z, more_room)
    }
}; }
/// `$bytes` of values from `$from` on, 16 each, become the list whose vector is at `$to`.
macro_rules! list { ($z:ident, $to:expr, $from:expr, $bytes:expr, $again:expr) => {{
    let (from, bytes): (*const u8, usize) = ($from, $bytes);
    if bytes > 32 {
        room!($z, bytes, $again);
    }
    let to = $z.bump;
    copy16(to, from);
    copy16(to.add(16), from.add(16));
    let mut k = 32;
    while k < bytes {
        copy16(to.add(k), from.add(k));
        k += 16;
    }
    vector($to, to, bytes / 16, cx!($z).arena);
    $z.bump = to.add(bytes);
}}; }
/// The same for a list of nodes of `$size` bytes each that lie in the list themselves.
macro_rules! records { ($z:ident, $to:expr, $from:expr, $bytes:expr, $size:literal, $again:expr) => {{
    let (from, bytes): (*const u8, usize) = ($from, $bytes);
    if bytes > 2 * $size {
        room!($z, bytes, $again);
    }
    let to = $z.bump;
    let mut k = 0;
    loop {
        copy32(to.add(k), from.add(k));
        k += 32;
        if k >= bytes {
            break;
        }
    }
    vector($to, to, bytes / $size, cx!($z).arena);
    $z.bump = to.add(bytes);
}}; }
/// A statement may start with token `$j`, and `$slot` is where it goes.
macro_rules! begin { ($z:ident, $slot:expr, $j:expr) => {{
    frame!($z).slot = $slot;
    let n = alloc!($z, 32);
    *n.cast::<u64>() = *$z.spans.add($j);
    frame!($z).stmt = n;
    $z.hole = n.add(16);
    $z.pending = 0;
    $z.tab = frame!($z).list;
}}; }
/// The statement before token `$j` is complete. `$then` is the step for the event behind it, by the table of the list.
macro_rules! next_statement { ($z:ident, $j:expr, $then:expr) => {{
    let slot = $z.top;
    $z.top = slot.add(16);
    begin!($z, slot, $j);
    next!($z, $then)
}}; }
/// What has begun as a new statement of the list belongs to the one before.
macro_rules! unbegin { ($z:ident) => {{
    $z.top = $z.top.sub(16);
    $z.bump = frame!($z).stmt;
}}; }

#[inline(always)]
pub fn unlikely(c: bool) -> bool {
    if c {
        std::hint::cold_path();
    }
    c
}

#[repr(align(16))]
struct Spread([u8; 16]);
/// The byte of the tag stays where it is, the address goes to the second half.
static SPREAD: Spread = {
    let mut t = [0x80; 16];
    t[0] = 0;
    let mut i = 0;
    while i + ast_common::raw::SHIFT as usize / 8 < 8 {
        t[8 + i] = i as u8 + ast_common::raw::SHIFT as u8 / 8;
        i += 1;
    }
    Spread(t)
};
/// Writes the 16 bytes of an enum at once.
#[inline(always)]
pub unsafe fn put(to: *mut u8, v: Val) {
    let x = _mm_shuffle_epi8(_mm_cvtsi64_si128(v.0 as i64), _mm_load_si128(SPREAD.0.as_ptr().cast()));
    _mm_storeu_si128(to.cast(), x);
}
/// The same for a new node.
#[inline(always)]
pub unsafe fn put_new(to: *mut u8, tag: u8, node: *const u8) {
    *to.cast::<u64>() = tag as u64;
    *to.cast::<u64>().add(1) = node as u64;
}
/// Copies the 16 bytes of an enum. Two loads, because they may just have been written by two stores, and then one load would have to wait.
#[inline(always)]
pub unsafe fn copy16(to: *mut u8, from: *const u8) {
    let x = _mm_loadh_pd(_mm_load_sd(from.cast()), from.add(8).cast());
    _mm_storeu_pd(to.cast(), x);
}
#[inline(always)]
pub unsafe fn copy32(to: *mut u8, from: *const u8) {
    _mm256_storeu_si256(to.cast(), _mm256_loadu_si256(from.cast()));
}
#[inline(always)]
pub unsafe fn zero16(to: *mut u8) {
    _mm_storeu_si128(to.cast(), _mm_setzero_si128());
}
/// The node in the 16 bytes at `p`.
#[inline(always)]
pub unsafe fn node_at(p: *const u8) -> *mut u8 {
    *p.add(8).cast::<*mut u8>()
}
#[inline(always)]
pub unsafe fn start(node: *const u8) -> u32 {
    *node.cast::<u32>()
}
/// The start, with an end that is filled in later.
#[inline(always)]
pub unsafe fn set_start(n: *mut u8, start: u32) {
    *n.cast::<u64>() = start as u64;
}
/// Id and small fields.
#[inline(always)]
pub unsafe fn set_id(n: *mut u8, id: u32, small: u32) {
    set8(n.add(8), id as u64 | (small as u64) << 32);
}
/// For a node with a scope.
#[inline(always)]
pub unsafe fn set_id_scope(n: *mut u8, id: u32) {
    set_id(n, id, NO_SCOPE);
}
/// End and id of a node without small fields.
#[inline(always)]
pub unsafe fn set_end_and_id(n: *mut u8, end: u32, id: u32) {
    n.add(4).cast::<u64>().write_unaligned(end as u64 | (id as u64) << 32);
}
#[inline(always)]
pub unsafe fn set8(n: *mut u8, x: u64) {
    *n.cast::<u64>() = x;
}

step!(#[cold]
/// A role out of place: the program is refused.
odd(z) { z.i });
step!(
/// Nothing to do.
pass(z) { next!(z) });
step!(#[cold]
/// A new block for a list that does not fit into this one.
more_room(z) {
    let mut t = z;
    let r = &mut rest!(z);
    crate::events::new_block(&mut t, r.want);
    z = t;
    let f = r.again.unwrap();
    go!(z, (f.0))
});
step!(#[cold]
/// The events of the next window.
window(z) {
    let mut t = z;
    crate::events::refill(&mut t);
    z = t;
    next!(z)
});
