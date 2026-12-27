//! From the lanes of the automaton to the events that the builder takes steps for.
//!
//! An event is a token that is more than a part of an operand: an operator, a bracket, a separator, a keyword. Every second token is one. They are picked
//! out of the roles by a mask for 64 tokens and written to a list, `token << 8 | role`, so that a step finds the next one with a load. A few things
//! that happen between two tokens are events of their own.
//!
//! The program goes through in windows. For each one the leaf pass makes names and literals, the comments that stand in it find their tokens, its events are
//! written down, and then their steps run. So all that belongs to a token is at hand when it is needed.
use crate::comments::Comments;
use crate::machine::*;
use crate::marks::Waiting;
use ast_common::Input;
use ast_common::comments::Marks;
use ast_common::leaves::Leaves;
use ast_common::raw::Val;
use core::arch::x86_64::*;
use lanes::lean::Nodes;
use lanes::read::Ast;
use lanes::roles::*;
use std::alloc::Layout;

/// Tokens in a window, a multiple of the 64 that fit into a mask. Between two windows every part of the work has to get its code back into the first cache, and
/// each of its loops ends with a branch that is guessed wrong. Therefore small programs have long windows, which makes them 4 to 7 % faster. In large ones,
/// whose nodes go to memory that is in no cache, long windows cost 1 or 2 %.
const LONG_WINDOW: usize = 448;
const SHORT_WINDOW: usize = 128;
/// The most tokens of a small program: their nodes fit into the second cache.
const SMALL: usize = 1 << 14;
/// How many tokens the leaves are ahead of the events, since a step may look at the operands of some tokens behind its own.
const AHEAD: usize = 64;
/// There is only room for the operands of so many tokens, because none is needed for long: with a place for every token of a large program, writing them
/// took a twentieth of the time. When the end is reached, the last ones move to the front.
const RING: usize = 640;
/// How many tokens in front of a window keep their operands.
const KEPT: usize = 64;
const _: () = assert!(RING.is_multiple_of(64) && RING >= KEPT + AHEAD + LONG_WINDOW && AHEAD + LONG_WINDOW <= 512);
/// Memory for the operands: two that stand for none lie in front, and the leaf pass writes behind the last one.
#[repr(C, align(64))]
pub struct Ring {
    front: [Val; 8],
    all: [Val; RING + 64],
}
impl Default for Ring {
    fn default() -> Self {
        Self { front: [Val(0); 8], all: [Val(0); RING + 64] }
    }
}
impl Ring {
    pub fn start(&mut self) -> *mut Val {
        // SAFETY: inside of it.
        unsafe { (&raw mut *self).cast::<Val>().add(8) }
    }
}

// What happens between tokens, numbered like the roles.
/// A line break ends a statement in front of the token.
pub const ASI: u8 = 160;
/// `(` and `[` behind `?.`
pub const OPTIONAL_CALL: u8 = 161;
pub const OPTIONAL_INDEX: u8 = 162;
/// A chain with a `?.` in it ends in front of the token.
pub const CHAIN_END: u8 = 163;
/// Not in the list: the closer of a bracket once more, when its last part is complete.
pub const DONE: u8 = 164;
/// The events of the window are used up.
pub const WINDOW: u8 = 165;

/// The size of a block of nodes, of which leaves and steps take what they need in turn. It is the same for every program, however small, because the arena
/// hands out memory from its end: so the first nodes of all programs lie at the same place, which is still in the cache.
const BLOCK: usize = 256 << 10;
/// What the leaves of so many tokens take at most.
const fn leaves_of(tokens: usize) -> usize {
    112 * tokens + 512
}
/// What the steps take at most, except for lists that ask for room.
const fn nodes_of(tokens: usize) -> usize {
    256 * tokens
}

/// What is needed at the end of a window or less often.
pub struct Rest {
    pub input: &'static Input<'static, 'static>,
    pub ast: Ast<'static>,
    pub leaves: Leaves,
    pub comments: Comments<'static>,
    pub lists: &'static mut Lists,
    /// Tokens in a window
    size: usize,
    /// Where the operands lie, and the first token for whose operand there is no room.
    ring: *mut Val,
    full: usize,
    /// The first token whose events are not known yet, and the first without a leaf.
    window: usize,
    made: usize,
    /// Whether the last token of the window before ended an operand that is no leaf.
    closer: u64,
    /// What `more_room` does afterwards, and how much room it makes.
    pub again: Option<F>,
    pub want: usize,
    /// The vectors of the program.
    pub body: [u64; 3],
    pub directives: [u64; 3],
}
/// Lists whose memory serves the next program again.
pub struct Lists {
    events: Vec<u32>,
    /// The optional chains that have begun: the token behind each and the depth it stands at. The last one ends first.
    chains: Vec<(usize, u8)>,
    pub marks: Marks,
    pub waiting: Waiting,
    /// `export default`, whose declarations have numbers of their own.
    pub defaults: Vec<*mut u8>,
}
impl Default for Lists {
    fn default() -> Self {
        // Three events for each token, and what the last store writes too much
        let events = vec![0; 4 * LONG_WINDOW];
        Self { events, chains: Vec::new(), marks: Marks::default(), waiting: Waiting::default(), defaults: Vec::new() }
    }
}

impl Rest {
    #[inline(always)]
    pub fn new(input: &'static Input<'static, 'static>, ast: Ast<'static>, leaves: Leaves, lists: &'static mut Lists) -> Self {
        // A program that was refused leaves something behind.
        lists.chains.clear();
        lists.marks.list.clear();
        lists.waiting.clear();
        lists.defaults.clear();
        let ring = leaves.val;
        Self {
            input,
            ast,
            leaves,
            comments: Comments::new(input),
            lists,
            size: if input.n <= SMALL { LONG_WINDOW } else { SHORT_WINDOW },
            ring,
            full: RING,
            window: 0,
            made: 0,
            closer: 0,
            again: None,
            want: 0,
            body: [0; 3],
            directives: [0; 3],
        }
    }
    /// The source text between two offsets.
    pub fn text(&self, from: u32, to: u32) -> &'static str {
        &self.input.text[from as usize..to as usize]
    }
    /// The first token without a leaf.
    pub fn made(&self) -> usize {
        self.made
    }
}

/// A set of roles below 128, with a bit for each: the lower half of a role picks the byte, the upper half the bit in it.
const fn set(roles: &[u8]) -> [u8; 16] {
    let mut t = [0; 16];
    let mut i = 0;
    while i < roles.len() {
        t[(roles[i] & 15) as usize] |= 1 << (roles[i] >> 4);
        i += 1;
    }
    t
}
/// All brackets, functions and classes are events as well.
static EVENTS: [u8; 16] = set(&[
    CASE, CLOSE, TPL_TAIL, SEMI, TPL_MID, ASSIGN, ARROW, COND_Q, BIN, UNARY, AWAIT, NEW, ELSE, EXPORT, DO, VAR, RETURN, THROW, BREAK, CONTINUE, DEBUGGER, IF,
    FOR, WHILE, YIELD, IMPORT, WITH, TRY, CATCH, FINALLY, SWITCH, SPREAD, POSTFIX, SHORT, SHORT_BIND, TAGGED, PREFIX, SEP, DSEP, SEQ, FOR_SEMI, EMPTY,
    PROP_COLON, LABEL_COLON, CASE_COLON, COND_C, REST, INIT, DEFAULT, FIELD, META, IMPORT_CALL, FOR_IN, FOR_OF, DO_WHILE, DEFAULT_CASE,
]);
/// What has level 1 without a statement that ends in front of it.
static NO_END: [u8; 16] = set(&[SEMI, TPL_MID, FOR_SEMI, EMPTY, FOR_IN, FOR_OF, HASHBANG]);

/// The bit of each role that is in the set, and the bit that it would have. Those above 127 have none.
#[inline(always)]
unsafe fn bits(set: &[u8; 16], x: __m256i) -> (__m256i, __m256i) {
    let row = |p: *const u8| _mm256_broadcastsi128_si256(_mm_loadu_si128(p.cast()));
    static BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];
    let bit = _mm256_shuffle_epi8(row(BITS.as_ptr()), _mm256_and_si256(_mm256_srli_epi16::<4>(x), _mm256_set1_epi8(15)));
    (_mm256_and_si256(_mm256_shuffle_epi8(row(set.as_ptr()), x), bit), bit)
}
/// Whether a role is an event.
#[inline(always)]
unsafe fn is_event(x: __m256i) -> __m256i {
    let (has, bit) = bits(&EVENTS, x);
    _mm256_cmpeq_epi8(has, bit)
}
/// Whether a token with this role and level 1 ends the statement in front of it.
#[inline(always)]
unsafe fn is_end(x: __m256i) -> __m256i {
    _mm256_cmpeq_epi8(bits(&NO_END, x).0, _mm256_setzero_si256())
}
#[inline(always)]
unsafe fn mask(a: __m256i, b: __m256i) -> u64 {
    _mm256_movemask_epi8(a) as u32 as u64 | (_mm256_movemask_epi8(b) as u32 as u64) << 32
}

/// A new block with room for a list of so many bytes besides what the rest of the window needs.
pub unsafe fn new_block(z: &mut St, bytes: usize) {
    let tokens = rest!(z).size;
    // Half of it gets used at least.
    let size = BLOCK.max(bytes + 2 * (leaves_of(tokens) + nodes_of(tokens)));
    let p = rest!(z).input.allocator.alloc_layout(Layout::from_size_align_unchecked(size, 64)).as_ptr();
    z.bump = p;
    cx!(z).limit = p.add(size - nodes_of(tokens));
    #[cfg(debug_assertions)]
    {
        cx!(z).reserved.0 = p.add(size);
    }
}

/// Asks for memory ahead of time. The processor does that by itself for what is read or written in order, but not across the end of a page, and only for so
/// many places at once. In large programs this is worth 3 or 4 %. More lines of the nodes, or fewer, were worse.
#[inline(always)]
unsafe fn fetch(z: &St, r: &Rest) {
    for lane in [cx!(z).kinds, cx!(z).role, r.ast.key] {
        (0..r.size).step_by(64).for_each(|k| _mm_prefetch::<_MM_HINT_T0>(lane.wrapping_add(r.made + k).cast()));
    }
    // The first lines of the next two pages of nodes
    let page = ((z.bump as usize + 6144) & !4095) as *mut u8;
    for k in 0..2 {
        for j in 0..6 {
            let line = page.wrapping_add(4096 * k + 64 * j);
            core::arch::asm!("prefetchw [{}]", in(reg) line, options(nostack, preserves_flags, readonly));
        }
    }
}
/// For versions of `ast_common` whose leaf pass has only `chunk`, for 64 tokens at a time. If it has a function `stretch` itself, that takes precedence.
#[allow(dead_code, reason = "see above")]
trait Stretch {
    unsafe fn stretch(&mut self, input: &Input, from: usize, to: usize);
}
impl Stretch for Leaves {
    unsafe fn stretch(&mut self, input: &Input, from: usize, to: usize) {
        (from..to).step_by(64).for_each(|i| self.chunk(input, i));
    }
}
/// The leaves of the next tokens, and the comments between them.
#[inline(always)]
unsafe fn leaves(z: &mut St, r: &mut Rest, tokens: usize) {
    if r.made + tokens > r.full {
        let first = r.window - KEPT;
        for k in (0..r.made - first).step_by(4) {
            copy32(r.ring.add(k).cast(), z.val.wrapping_add(first + k).cast());
        }
        z.val = r.ring.wrapping_sub(first);
        r.leaves.val = z.val;
        r.full = first + RING;
    }
    r.leaves.bump = z.bump;
    let (from, to) = (r.made, r.input.n.min(r.made + tokens));
    r.leaves.stretch(r.input, from, to);
    (from..to).step_by(64).for_each(|i| r.comments.window(r.input, &mut r.lists.marks, i));
    r.made += tokens;
    z.bump = r.leaves.bump;
    if unlikely(!r.lists.marks.is_empty()) {
        r.lists.waiting.add(&mut r.lists.marks, &r.ast);
    }
}
/// The next window: its events, and the leaves up to `AHEAD` tokens behind it. The steps run when this returns.
#[inline(never)]
pub unsafe fn refill(z: &mut St) {
    let r = &mut *cx!(z).rest;
    let n = r.input.n;
    // Keywords need the memory behind the node of a statement that has not begun yet.
    let stmt = frame!(z).stmt;
    let unused = z.tab == frame!(z).list && z.hole == stmt.wrapping_add(16) && z.bump == stmt.wrapping_add(32);
    let span = if unused { *stmt.cast::<u64>() } else { 0 };
    if unused {
        z.bump = stmt;
    }
    if unlikely(r.lists.waiting.next < r.window) {
        r.lists.waiting.apply(&mut r.comments.list, r.window, z.val);
    }
    if r.made < n {
        // In front of the first window none have been made ahead yet.
        let tokens = r.window + AHEAD + r.size - r.made;
        if z.bump.wrapping_add(leaves_of(tokens)) > cx!(z).limit {
            new_block(z, 0);
        }
        leaves(z, r, tokens);
    }
    if unused {
        let to = alloc!(z, 32);
        set8(to, span);
        frame!(z).stmt = to;
        z.hole = to.add(16);
    }

    fetch(z, r);

    z.ev = r.lists.events.as_ptr();
    let mut to = r.lists.events.as_mut_ptr();
    for _ in 0..r.size / 64 {
        let from = r.window;
        r.window += 64;
        to = pick(z, r, from, to);
        if n - from < 64 {
            *to = (n as u32) << 8 | CLOSE as u32;
            return;
        }
    }
    *to = WINDOW as u32;
}

/// Writes down the events among the 64 tokens from `from` on.
#[inline(always)]
unsafe fn pick(z: &St, r: &mut Rest, from: usize, mut to: *mut u32) -> *mut u32 {
    let n = r.input.n;
    let (role, key) = (cx!(z).role.add(from), r.ast.key.add(from));
    let (a, b) = (_mm256_loadu_si256(role.cast()), _mm256_loadu_si256(role.add(32).cast()));
    let is = |k: u8| mask(_mm256_cmpeq_epi8(a, _mm256_set1_epi8(k as i8)), _mm256_cmpeq_epi8(b, _mm256_set1_epi8(k as i8)));
    let inside = if n - from < 64 { (1 << (n - from)) - 1 } else { !0 };
    let closers = is(CLOSE) | is(TPL_TAIL) | is(TAGGED);
    let behind = closers << 1 | r.closer;
    r.closer = closers >> 63;
    // A member of what is no leaf, which the leaf pass could not fill in
    let members = is(DOT) & behind;
    let events = (mask(is_event(a), is_event(b)) | members) & inside;
    let first = |k: __m256i| _mm256_cmpeq_epi8(_mm256_and_si256(k, _mm256_set1_epi8(15)), _mm256_set1_epi8(1));
    let ends = mask(first(_mm256_loadu_si256(key.cast())), first(_mm256_loadu_si256(key.add(32).cast())));
    let ends = ends & mask(is_end(a), is_end(b)) & inside;
    let optional = is(QDOT) & inside;
    if ends | optional != 0 || !r.lists.chains.is_empty() {
        to = one_by_one(r, from, role, events, ends, optional, behind, to);
    } else {
        // Eight at a time: their indices in a word, a byte each, and those of the events picked out
        let mut tokens = _mm256_add_epi32(_mm256_set1_epi32((from as i32) << 8), _mm256_setr_epi32(0, 1 << 8, 2 << 8, 3 << 8, 4 << 8, 5 << 8, 6 << 8, 7 << 8));
        let mut left = events;
        for k in 0..8 {
            let these = left as u8 as u64;
            left >>= 8;
            let picked = _pext_u64(0x0706_0504_0302_0100, _pdep_u64(these, 0x0101_0101_0101_0101) * 0xFF);
            let all = _mm256_or_si256(tokens, _mm256_cvtepu8_epi32(_mm_loadl_epi64(role.add(8 * k).cast())));
            _mm256_storeu_si256(to.cast(), _mm256_permutevar8x32_epi32(all, _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(picked as i64))));
            to = to.add(these.count_ones() as usize);
            tokens = _mm256_add_epi32(tokens, _mm256_set1_epi32(8 << 8));
        }
    }
    to
}

/// The events of a window with statements that end without `;`, or with a `?.`
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn one_by_one(r: &mut Rest, from: usize, role: *const u8, events: u64, ends: u64, optional: u64, behind: u64, mut to: *mut u32) -> *mut u32 {
    let mut chain_ends = 0u64;
    for &(end, _) in &r.lists.chains {
        if end - from < 64 {
            chain_ends |= 1 << (end - from);
        }
    }
    let mut left = events | ends | optional | chain_ends;
    while left != 0 {
        let k = left.trailing_zeros() as usize;
        left &= left - 1;
        let mut event = |what: u8| {
            *to = ((from + k) as u32) << 8 | what as u32;
            to = to.add(1);
        };
        if chain_ends >> k & 1 != 0 {
            r.lists.chains.pop();
            event(CHAIN_END);
        }
        if ends >> k & 1 != 0 {
            event(ASI);
        }
        if optional >> k & 1 != 0 {
            // All `?.` of a chain end where the first one does.
            let depth = r.ast.frame(from + k);
            if r.lists.chains.last().is_none_or(|x| x.1 != depth) {
                let end = r.ast.end(from + k);
                r.lists.chains.push((end, depth));
                if end - from < 64 {
                    chain_ends |= 1 << (end - from);
                    left |= 1 << (end - from);
                }
            }
            if *role.add(k + 1) == NAME && behind >> k & 1 != 0 {
                event(DOT);
            }
        } else if events >> k & 1 != 0 {
            let what = *role.add(k);
            let chained = matches!(what, CALL | INDEX) && from + k > 0 && *role.add(k).sub(1) == QDOT;
            event(if !chained {
                what
            } else if what == CALL {
                OPTIONAL_CALL
            } else {
                OPTIONAL_INDEX
            });
        }
    }
    to
}

/// Leaves out the events of all tokens in front of `token`, and with them the end of a statement there.
pub unsafe fn skip_to(z: &mut St, token: usize) {
    loop {
        let e = *z.ev;
        if e as u8 == WINDOW {
            refill(z);
        } else if (e >> 8) as usize >= token && e != (token as u32) << 8 | ASI as u32 {
            return;
        } else {
            z.ev = z.ev.add(1);
        }
    }
}
