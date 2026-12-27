//! From the lanes of the automaton to the events that the builder takes steps for.
//!
//! An event is a token that is more than a part of an operand: an operator, a bracket, a separator, a keyword. Every second token is one. They are picked
//! out of the roles by a mask for 64 tokens and written to a list, `token << 8 | role`, so that a step finds the next one with a load. A few things
//! that happen between two tokens are events of their own.
//!
//! The file goes through in windows of 64 tokens, so that everything stays in the first cache: the leaf pass makes the names and literals of one window, then
//! the steps for the events of the window before it run.
use crate::machine::*;
use ast_common::Input;
use ast_common::leaves::Leaves;
use core::arch::x86_64::*;
use joined::read::Ast;
use joined::roles::*;
use std::alloc::Layout;

/// Tokens in a window.
const SIZE: usize = 64;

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

/// The size of a block of nodes. One bump pointer serves the leaves and the steps. It starts at the same place for every file, whatever its size, so that small
/// files find a warm cache.
const BLOCK: usize = 256 << 10;
/// What the leaves of a window take at most.
const LEAVES: usize = 112 * SIZE;
/// What the steps of a window take at most, except for lists that ask for room.
const NODES: usize = 256 * SIZE;

/// What is needed at the end of a window or less often.
pub struct Rest {
    pub input: Input<'static, 'static>,
    pub ast: Ast<'static>,
    pub leaves: Leaves,
    /// The first token whose events are not known yet, and the first without a leaf.
    window: usize,
    made: usize,
    events: Vec<u32>,
    /// Whether the last token of the window before ended an operand that is no leaf.
    closer: u64,
    /// The tokens behind the optional chains that have begun. The last one comes first.
    chains: Vec<usize>,
    /// What `more_room` does afterwards, and how much room it makes.
    pub again: Option<F>,
    pub want: usize,
    /// `export default`, whose declarations have numbers of their own.
    pub defaults: Vec<*mut u8>,
    /// The vectors of the program.
    pub body: [u64; 3],
    pub directives: [u64; 3],
}

impl Rest {
    pub fn new(input: Input<'static, 'static>, ast: Ast<'static>, leaves: Leaves, mut events: Vec<u32>) -> Self {
        // Three for each token, and what the last store writes too much
        events.resize(4 * SIZE, 0);
        let (chains, defaults) = (Vec::new(), Vec::new());
        Self { input, ast, leaves, window: 0, made: 0, events, closer: 0, chains, again: None, want: 0, defaults, body: [0; 3], directives: [0; 3] }
    }
    /// Gives back the memory for the next file: the list of events and that of illegal templates.
    pub fn finish(self) -> (Vec<u32>, Vec<u32>) {
        (self.events, self.leaves.illegal)
    }
    /// The first token without a leaf.
    pub fn made(&self) -> usize {
        self.made
    }
}

/// A set of roles below 128: the lower half of a role picks a byte, the upper half a bit in it.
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
    CASE, CLOSE, TPL_TAIL, SEMI, TPL_MID, ASSIGN, ARROW, COND_Q, BIN, UNARY, AWAIT, NEW, ELSE, EXPORT, DO, VAR, RETURN, THROW, BREAK, CONTINUE, DEBUGGER, IF, FOR,
    WHILE, YIELD, IMPORT, WITH, TRY, CATCH, FINALLY, SWITCH, SPREAD, POSTFIX, SHORT, SHORT_BIND, TAGGED, PREFIX, SEP, DSEP, SEQ, FOR_SEMI, EMPTY, PROP_COLON,
    LABEL_COLON, CASE_COLON, COND_C, REST, INIT, DEFAULT, FIELD, META, IMPORT_CALL, FOR_IN, FOR_OF, DO_WHILE, DEFAULT_CASE,
]);
/// What has level 1 without a statement that ends in front of it.
static NO_END: [u8; 16] = set(&[SEMI, TPL_MID, FOR_SEMI, EMPTY, FOR_IN, FOR_OF, HASHBANG]);

#[inline(always)]
unsafe fn is_in(set: &[u8; 16], x: __m256i) -> __m256i {
    let row = |p: *const u8| _mm256_broadcastsi128_si256(_mm_loadu_si128(p.cast()));
    static BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];
    let bit = _mm256_shuffle_epi8(row(BITS.as_ptr()), _mm256_and_si256(_mm256_srli_epi16::<4>(x), _mm256_set1_epi8(15)));
    _mm256_cmpeq_epi8(_mm256_and_si256(_mm256_shuffle_epi8(row(set.as_ptr()), x), bit), bit)
}
#[inline(always)]
unsafe fn mask(a: __m256i, b: __m256i) -> u64 {
    _mm256_movemask_epi8(a) as u32 as u64 | (_mm256_movemask_epi8(b) as u32 as u64) << 32
}

/// A new block with room for a list of so many bytes besides what the rest of the window needs.
pub unsafe fn block(z: &mut St, bytes: usize) {
    let size = BLOCK.max(bytes + LEAVES + NODES + 64);
    let p = rest!(z).input.allocator.alloc_layout(Layout::from_size_align_unchecked(size, 64)).as_ptr();
    z.bump = p;
    cx!(z).limit = p.add(size - NODES);
}

/// Makes the leaves of one window and the events of the one before it.
#[inline(never)]
pub unsafe fn refill(z: &mut St) {
    let r = &mut *cx!(z).rest;
    let n = r.input.n;
    // Keywords need the memory behind the node of a statement that has not begun yet.
    let stmt = frame!(z).stmt;
    let unused = z.hole == stmt.wrapping_add(16) && z.bump == stmt.wrapping_add(32);
    if unused {
        z.bump = stmt;
    }
    if r.made < n {
        if z.bump.wrapping_add(LEAVES) > cx!(z).limit {
            block(z, 0);
        }
        r.leaves.bump = z.bump;
        r.leaves.chunk(&r.input, r.made);
        r.made += SIZE;
        z.bump = r.leaves.bump;
    }
    if unused {
        let to = alloc!(z, 32);
        set8(to, *stmt.cast::<u64>());
        frame!(z).stmt = to;
        z.hole = to.add(16);
    }

    let from = r.window;
    r.window += SIZE;
    z.ev = r.events.as_ptr();
    let mut to = r.events.as_mut_ptr();
    let (role, key) = (cx!(z).role.add(from), r.ast.key.add(from));
    let (a, b) = (_mm256_loadu_si256(role.cast()), _mm256_loadu_si256(role.add(32).cast()));
    let is = |k: u8| mask(_mm256_cmpeq_epi8(a, _mm256_set1_epi8(k as i8)), _mm256_cmpeq_epi8(b, _mm256_set1_epi8(k as i8)));
    let inside = if n - from < SIZE { (1 << (n - from)) - 1 } else { !0 };
    let closers = is(CLOSE) | is(TPL_TAIL) | is(TAGGED);
    let behind = closers << 1 | r.closer;
    r.closer = closers >> 63;
    // A member of what is no leaf, which the leaf pass could not fill in
    let members = is(DOT) & behind;
    let events = (mask(_mm256_or_si256(is_in(&EVENTS, a), a), _mm256_or_si256(is_in(&EVENTS, b), b)) | members) & inside;
    let first = |k: __m256i| _mm256_cmpeq_epi8(_mm256_and_si256(k, _mm256_set1_epi8(15)), _mm256_set1_epi8(1));
    let ends = mask(first(_mm256_loadu_si256(key.cast())), first(_mm256_loadu_si256(key.add(32).cast())));
    let ends = ends & !mask(is_in(&NO_END, a), is_in(&NO_END, b)) & inside;
    let optional = is(QDOT) & inside;
    if ends | optional != 0 || !r.chains.is_empty() {
        to = one_by_one(r, from, role, events, ends, optional, behind, to);
    } else {
        // Eight at a time: their indices in a word, a byte each, and those of the events picked out
        let mut tokens = _mm256_add_epi32(_mm256_set1_epi32((from as i32) << 8), _mm256_setr_epi32(0, 1 << 8, 2 << 8, 3 << 8, 4 << 8, 5 << 8, 6 << 8, 7 << 8));
        let mut left = events;
        for k in 0..SIZE / 8 {
            let these = left as u8 as u64;
            left >>= 8;
            let picked = _pext_u64(0x0706_0504_0302_0100, _pdep_u64(these, 0x0101_0101_0101_0101) * 0xFF);
            let all = _mm256_or_si256(tokens, _mm256_cvtepu8_epi32(_mm_loadl_epi64(role.add(8 * k).cast())));
            _mm256_storeu_si256(to.cast(), _mm256_permutevar8x32_epi32(all, _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(picked as i64))));
            to = to.add(these.count_ones() as usize);
            tokens = _mm256_add_epi32(tokens, _mm256_set1_epi32(8 << 8));
        }
    }
    *to = if n - from < SIZE { (n as u32) << 8 | CLOSE as u32 } else { WINDOW as u32 };
}

/// The events of a window with statements that end without `;`, or with a `?.`
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn one_by_one(r: &mut Rest, from: usize, role: *const u8, events: u64, ends: u64, optional: u64, behind: u64, mut to: *mut u32) -> *mut u32 {
    let mut chain_ends = 0u64;
    for &e in &r.chains {
        if e - from < SIZE {
            chain_ends |= 1 << (e - from);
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
            r.chains.pop();
            event(CHAIN_END);
        }
        if ends >> k & 1 != 0 {
            event(ASI);
        }
        if optional >> k & 1 != 0 {
            // All `?.` of a chain end where the first one does.
            let end = r.ast.end(from + k);
            if r.chains.last() != Some(&end) {
                r.chains.push(end);
                if end - from < SIZE {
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
