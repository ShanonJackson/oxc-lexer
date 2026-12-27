//! Builds oxc's pointer AST in passes over groups of equal tokens instead of one walk with a decision per token.
//!
//! Needs the format with spans. The idea: every node's address follows from a prefix sum over the sizes of all
//! tokens' nodes, so nodes need not be built in any order, and the only question left per node is *where its
//! pointer goes*, its place. Places are found without knowing where any expression ends:
//!
//! 1. `lanes` classifies the tokens, gives every node its address and sorts the tokens into groups.
//! 2. `slots` goes over operators, brackets and separators from left to right. A table with an entry per frame and level
//!    says at which token the operand begins that an operator applies to; whatever opens a hole broadcasts itself into
//!    the entries of all levels that bind tighter.
//! 3. `lists` and `statements` lay out all lists. The elements of all lists at one depth lie one after the other in the
//!    order of their tokens, so a counter per depth finds the place of each.
//! 4. `apply` goes over the operators from right to left. The last one applied to an operand is the outermost: it takes
//!    the operand's place and leaves the place of its own left side there instead.
//! 5. `names`, `strings`, `numbers` and `plain` write the operands to the places that are left.
//! 6. `rare` builds everything else with the recursive builder: functions, classes, templates, patterns, loops, modules.
//!    Statement lists inside come back here. The other passes run over these tokens, too; what they make of them
//!    lies in memory that nothing points to.
use super::build::Builder;
use super::linear::*;
use super::types::Lut;
use super::view::is_private;
use crate::kinds as k;
use crate::roles::*;
use crate::simd::*;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use std::mem::transmute;

/// Measures the passes; see `PASSES` in `consume`.
pub const PROFILE: bool = cfg!(feature = "passes");
pub const PASS_NAMES: [&str; 13] = ["lanes", "count", "slots", "lists", "statements", "odd", "apply", "names", "strings", "numbers", "plain", "rare", "ends"];
pub static PASSES: [std::sync::atomic::AtomicU64; 13] = [const { std::sync::atomic::AtomicU64::new(0) }; 13];

pub const ATOMS: usize = 0;
pub const TEMPLATES: usize = 1;
pub const BIGINTS: usize = 2;
pub const REGEXES: usize = 3;

// Groups of tokens.
const NAMED: usize = 0;
const STRINGS: usize = 1;
const NUMBERS: usize = 2;
const PLAIN: usize = 3;
const LISTS: usize = 4;
const EVENTS: usize = 5;
const ANCHORS: usize = 6;
const STMTS: usize = 7;
const RARE: usize = 8;
const LONG: usize = 9;
const ODD: usize = 10;
const VALUES: usize = 11;
const GROUPS: usize = 12;

// The first bytes of the memory for nodes belong to no node.
const NOWHERE: u32 = 0;
const PROGRAM: u32 = 64;
const NO_PLACE: u32 = 128;
const NO_SLOT: u32 = 144;
const FIRST: u32 = 192;

// Flags in a place.
/// It takes an assignment target.
const TARGET: u32 = 1;
/// The member chain that ends up there has a `?.`.
const CHAIN: u32 = 2;

// Flags by role.
const LIST: u8 = 0x80;
const EVENT: u8 = 0x40;
const ANCHOR: u8 = 0x20;
const PLAIN_: u8 = 0x10;
/// A statement can follow.
const BEFORE: u8 = 0x08;
/// It can start a statement.
const START: u8 = 0x04;
const STMT: u8 = 0x02;
const RARE_: u8 = 0x01;
// Second set.
/// Its node ends where its span ends, or one token before that.
const NEAR: u8 = 0x80;
const RIGHT: u8 = 0x40;
const ODD_: u8 = 0x20;
/// Starts a statement that has a node of its own at this token.
const KEYWORD: u8 = 0x10;

const OPENERS: [u8; 26] = [
    CALL, NEWARGS, INDEX, GROUP, ARRAY, OBJECT, ARRAY_BIND, OBJECT_BIND, ARRAY_TGT, OBJECT_TGT, TPL_HEAD, TAG_HEAD, COMPUTED, PARAMS,
    ARROW_PARAMS, HEAD, FOR_HEAD, CATCH_HEAD, BLOCK, FNBODY, CLASS_BODY, SWITCH_BODY, STATIC_BLOCK, IMPORT_SPECS, EXPORT_SPECS, ATTRS,
];
const fn put(mut t: [u8; 160], roles: &[u8], bits: u8) -> [u8; 160] {
    let mut i = 0;
    while i < roles.len() {
        t[roles[i] as usize] |= bits;
        i += 1;
    }
    t
}
static FLAGS: [u8; 160] = {
    let mut t = [0; 160];
    t = put(t, &[SEP, CALL, NEWARGS, ARRAY, OBJECT, ARRAY_BIND, OBJECT_BIND, ARRAY_TGT, OBJECT_TGT, PARAMS, ARROW_PARAMS, IMPORT_SPECS, EXPORT_SPECS, ATTRS], LIST);
    t = put(t, &OPENERS, EVENT);
    t = put(t, &[CASE, COND_Q, COND_C, SEP, SEQ, SEMI, EMPTY, FOR_SEMI, TPL_MID, FOR_IN, FOR_OF, INIT, DEFAULT, FIELD, RETURN, THROW, EXPORT_DEFAULT], EVENT);
    t = put(t, &[PROP_COLON, CASE_COLON, LABEL_COLON, ELSE, DO, ASSIGN, ARROW, SPREAD, YIELD, UNARY, AWAIT, PREFIX, NEW, EXTENDS, BIN], EVENT);
    t = put(t, &[DOT, QDOT, POSTFIX, TAGGED], EVENT);
    t = put(t, &[DOT, CALL, INDEX, BIN, ASSIGN, POSTFIX, PROP_COLON, COND_Q, TAGGED, TAG_HEAD], ANCHOR);
    t = put(t, &[GROUP, ARRAY, OBJECT, UNARY, AWAIT, THIS, PREFIX, SPREAD, SUPER], PLAIN_);
    t = put(t, &[SEMI, EMPTY, BLOCK, FNBODY, STATIC_BLOCK, CASE_COLON, ELSE, DO, LABEL_COLON, CLOSE, HASHBANG], BEFORE);
    t = put(t, &[REF, LIT, THIS, SUPER, ASYNC, NEW, VAR, RETURN, THROW, BREAK, CONTINUE, DEBUGGER, IF, FOR, WHILE, YIELD, AWAIT, IMPORT, EXPORT], START);
    t = put(t, &[WITH, TRY, SWITCH, DO, UNARY, PREFIX, BIND, ARROW_PARAMS, GROUP, ARRAY, ARRAY_TGT, TPL_HEAD, FN_DECL, CLASS_DECL, LABEL, EMPTY], START);
    t = put(t, &[META, IMPORT_CALL, BLOCK, NAME], START);
    t = put(t, &[BLOCK, FNBODY, STATIC_BLOCK, SWITCH_BODY, CLASS_BODY, CASE, DEFAULT_CASE, CASE_COLON, HEAD, FOR_HEAD, CATCH_HEAD], STMT);
    t = put(t, &[ELSE, DO, LABEL_COLON, INIT, DSEP], STMT);
    t = put(t, &[FN_EXPR, CLASS_EXPR, META, IMPORT_CALL, YIELD, OBJECT_TGT, ARRAY_TGT, TPL_HEAD, TAGGED, TAG_HEAD, ARROW_PARAMS, ASYNC], RARE_);
    t = put(t, &[SPREAD, SHORT, GET, SET, METHOD_STAR, COMPUTED, FN_DECL, CLASS_DECL, FOR, WHILE, WITH, DO, SWITCH, TRY, LABEL], RARE_);
    t = put(t, &[BREAK, CONTINUE, DEBUGGER, IMPORT, EXPORT, EMPTY], RARE_);
    t
};
static MORE: [u8; 160] = {
    let mut t = [0; 160];
    t = put(t, &[CALL, INDEX, NEWARGS, TAG_HEAD, GROUP, ARRAY, OBJECT, BIN, ASSIGN, PROP_COLON, UNARY, PREFIX, AWAIT, SPREAD], NEAR);
    t = put(t, &[BIN, ASSIGN, PROP_COLON, UNARY, PREFIX, AWAIT, SPREAD], RIGHT);
    t = put(t, &[SEQ, COND_Q, NEW, QDOT, META, IMPORT_CALL, EXTENDS], ODD_);
    t = put(t, &[VAR, IF, RETURN, THROW, BLOCK, FN_DECL, CLASS_DECL, FOR, WHILE, WITH, DO, SWITCH, TRY, LABEL, BREAK, CONTINUE, DEBUGGER], KEYWORD);
    t = put(t, &[IMPORT, EXPORT, EMPTY], KEYWORD);
    t
};
/// Bytes of a token's node divided by 8. Names and literals are added by kind; `a.b` lies half at the dot and half at the
/// name. Openers of statement lists keep the list's header there even if they have no node.
static SIZE: [u8; 160] = {
    let mut t = [0; 160];
    t = put(t, &[REF, DOT, QDOT, GROUP, UNARY, AWAIT, PREFIX, POSTFIX, SPREAD, RETURN, THROW], 4);
    t = put(t, &[THIS, SUPER], 2);
    t = put(t, &[CALL, NEWARGS, COND_Q, IF], 8);
    t = put(t, &[INDEX, BIN, ASSIGN, PROP_COLON], 6);
    t = put(t, &[ARRAY, OBJECT, VAR, BLOCK, FNBODY, STATIC_BLOCK, CASE_COLON, SWITCH_BODY, CLASS_BODY], 5);
    t = put(t, &[TAGGED, TAG_HEAD], 13);
    t
};
/// Where in the node the expression behind the token goes, with flags.
static HOLE: [u8; 160] = {
    let mut t = [0; 160];
    t = put(t, &[BIN, ASSIGN, INDEX, PROP_COLON, COND_Q], 32);
    t = put(t, &[GROUP, UNARY, AWAIT, SPREAD, RETURN, THROW], 16);
    t = put(t, &[PREFIX], 16 | TARGET as u8);
    t
};
/// First level of the frame behind the token that sees the hole it opens; 16 if it opens none.
static LEVEL: [u8; 160] = {
    let mut t = [0; 160];
    t = put(t, &[ASSIGN, ARROW, COND_C, SPREAD, YIELD, SEQ], 3);
    t = put(t, &[UNARY, AWAIT, PREFIX, NEW, EXTENDS], 15);
    t = put(t, &[DOT, QDOT, POSTFIX, TAGGED], 16);
    t
};
/// By code: tag of the node in its place, `TARGET` for its left side in the second byte, operator in the upper half.
const fn info(tag: u32, target: u32, operator: u32) -> u64 {
    (tag | target << 8) as u64 | (operator as u64) << 32
}
/// Added to the kind of a member access: on a private name, or behind a `?.`.
const PRIVATE: u8 = 60;
static INFO: std::sync::LazyLock<[u64; 256]> = std::sync::LazyLock::new(|| {
    let mut t = [0; 256];
    for c in 0..=255u8 {
        let assign = matches!(
            c,
            k::Eq | k::PlusEq | k::MinusEq | k::StarEq | k::StarStarEq | k::SlashEq | k::PercentEq | k::AmpEq | k::AmpAmpEq | k::PipeEq | k::PipePipeEq | k::CaretEq | k::LShiftEq | k::RShiftEq | k::URShiftEq | k::NullishEq
        );
        t[c as usize] = if assign {
            info(11, TARGET, super::build::assignment_operator(c) as u32)
        } else if super::view::is_logical(c) {
            info(20, 0, logical(c))
        } else {
            info(13, 0, super::build::binary_operator(c) as u32)
        };
    }
    t[k::Dot as usize] = info(49, 0, 0);
    t[(k::Dot + PRIVATE) as usize] = info(50, 0, 0);
    t[k::OptionalChain as usize] = info(49, 0, 1);
    t[(k::OptionalChain + PRIVATE) as usize] = info(50, 0, 1);
    t[k::LParen as usize] = info(14, 0, 0);
    t[(k::LParen + PRIVATE) as usize] = info(14, 0, 1);
    t[k::LBracket as usize] = info(48, 0, 0);
    t[(k::LBracket + PRIVATE) as usize] = info(48, 0, 1);
    t[k::Colon as usize] = info(0, 0, 0);
    t[k::Question as usize] = info(17, 0, 0);
    t[k::PlusPlus as usize] = info(28, TARGET, 0);
    t[k::MinusMinus as usize] = info(28, TARGET, 1);
    for c in [k::TemplateNoSub, k::TemplateHead, k::TemplateNoSubCooked, k::TemplateHeadCooked] {
        t[c as usize] = info(25, 0, 0);
    }
    t
});
/// The same for nodes without a left side.
static FRONT: std::sync::LazyLock<[u64; 256]> = std::sync::LazyLock::new(|| {
    let mut t = [0; 256];
    for c in [k::Plus, k::Minus, k::Bang, k::Tilde, k::KwTypeof, k::KwVoid, k::KwDelete] {
        t[c as usize] = info(27, 0, super::build::unary_operator(c) as u32);
    }
    t[k::PlusPlus as usize] = info(28, 0, 1 << 8);
    t[k::MinusMinus as usize] = info(28, 0, 1 | 1 << 8);
    t[k::LParen as usize] = info(23, 0, 0);
    t[k::LBracket as usize] = info(9, 0, 0);
    t[k::LBrace as usize] = info(22, 0, 0);
    t[k::KwAwait as usize] = info(12, 0, 0);
    t[k::KwThis as usize] = info(26, 0, 0);
    t[k::KwSuper as usize] = info(8, 0, 0);
    t[k::Ellipsis as usize] = info(64, 0, 0);
    t[k::KwTrue as usize] = info(0, 0, 1);
    t[k::KwFalse as usize] = info(0, 0, 0);
    t[k::KwNull as usize] = info(1, 0, 0);
    t
});

/// What the passes over lists know about each depth.
#[derive(Clone, Copy, Default)]
struct Level {
    /// Next free element, and where the next statement goes.
    pos: u32,
    cur: u32,
    /// Statement and declarator whose end is not known yet.
    open: u32,
    decl: u32,
    /// Header and first element of the current list.
    head: u32,
    start: u32,
    /// Token that closes the frame.
    close: u32,
    /// Innermost `if` that can still get an `else`.
    last_if: u32,
    /// Colon of the current `case`.
    colon: u32,
    /// Next free declarator.
    vars: u32,
}

#[derive(Default)]
pub struct Side {
    /// Node of each token, in bytes from `base`; `NOWHERE` for tokens without one.
    node: Vec<u32>,
    /// Where the expression, property or statement that starts at a token goes, with flags in the low bits.
    place: Vec<u32>,
    /// By operator: the token its left operand starts at.
    from: Vec<u32>,
    /// Entries of the table that a token reads and writes.
    read: Vec<u16>,
    write: Vec<u16>,
    /// Kind, with `PRIVATE` added for some.
    code: Vec<u8>,
    /// Distance to the last token of the node.
    last: Vec<u8>,
    masks: [Vec<u64>; GROUPS],
    starts: Vec<u64>,
    list: [Vec<u32>; GROUPS],
    len: [usize; GROUPS],
    /// The table of `slots`.
    table: Vec<u32>,
    levels: Vec<Level>,
    /// Deepest frame.
    deep: usize,
    /// Bytes of all tokens' nodes, statements that are expressions.
    size: usize,
    expressions: usize,
    base: *mut u8,
    /// Bytes from `base` on that are free for odd nodes.
    free: u32,
    ifs: Vec<u32>,
    /// `new` and its node.
    news: Vec<(u32, u32)>,
    chains: Vec<u32>,
    /// Places of assignment targets with parentheses around them.
    wrapped: Vec<u32>,
    /// Next entry of the group `RARE`.
    at: usize,
    walking: bool,
    /// Tokens with entries in the lexer's value tables, by table.
    values: [Vec<u32>; 4],
    pub bytes: usize,
}
impl Side {
    fn reserve(&mut self, n: usize) {
        let m = n + 160;
        if self.node.len() < m {
            self.node.resize(m, 0);
            self.place.resize(m, 0);
            self.from.resize(m, 0);
            self.read.resize(m, 0);
            self.write.resize(m, 0);
            self.code.resize(m, 0);
            self.last.resize(m, 0);
            for i in 0..GROUPS {
                self.masks[i].resize(m / 64 + 1, 0);
                self.list[i].resize(m + 64, 0);
            }
            self.starts.resize(m / 64 + 1, 0);
        }
        self.table.resize(260 * 16, 0);
        self.levels.resize(260, Level::default());
    }
}

impl<'a, const HOW: u8> Builder<'a, '_, HOW> {
    /// Everything but the program itself.
    pub(super) unsafe fn prepare(&mut self) {
        unsafe {
            #[allow(unused)]
            let (mut clock, mut at) = (crate::clock::tick(), 0);
            macro_rules! pass {
                ($e:expr) => {{
                    $e;
                    #[allow(unused)]
                    if PROFILE {
                        let now = crate::clock::tick();
                        PASSES[at].fetch_add(now - clock, std::sync::atomic::Ordering::Relaxed);
                        clock = now;
                        at += 1;
                    }
                }};
            }
            pass!(self.lanes());
            pass!(self.count());
            pass!(self.slots());
            pass!(self.lists());
            pass!(self.statements());
            pass!(self.odd());
            pass!(self.apply());
            pass!(self.names());
            pass!(self.strings());
            pass!(self.numbers());
            pass!(self.plain());
            let s = &mut *self.side;
            s.at = 0;
            s.walking = true;
            let i = self.i;
            pass!(self.rare(self.view.n));
            self.i = i;
            (*self.side).walking = false;
            pass!(self.ends());
        }
    }

    // ---- 1. classes, addresses, groups ----

    #[inline(never)]
    unsafe fn lanes(&mut self) {
        unsafe {
            let n = self.view.n;
            let s = &mut *self.side;
            s.reserve(n);
            let (role, kind, front) = (self.view.raw.as_ptr(), self.view.kinds.as_ptr(), self.view.frames.as_ptr());
            let (key, near) = (self.view.levels.as_ptr(), self.view.near.as_ptr());
            let (node, place) = (s.node.as_mut_ptr(), s.place.as_mut_ptr());
            let words = n.div_ceil(64);
            // Something a statement can follow.
            let (mut pr, mut pf) = (b(SEMI), b(BEFORE));
            let mut run = _mm256_set1_epi32((FIRST / 8) as i32);
            let mut deep = zero();
            let mut expressions = 0;
            *place = NO_PLACE;
            for w in 0..words {
                let mut m = [0u64; GROUPS];
                let (mut starts, mut keywords) = (0u64, 0u64);
                for h in 0..2 {
                    let i = w * 64 + h * 32;
                    let r = ld(role.add(i));
                    let kd = ld(kind.add(i));
                    let (nr, nk) = (ld(role.add(i + 1)), ld(kind.add(i + 1)));
                    let lut = Lut::new(r);
                    let f = lut.get(&FLAGS);
                    let g = lut.get(&MORE);
                    let (p, q) = (prev1(r, pr), prev1(f, pf));
                    (pr, pf) = (r, f);
                    let is = |x: u8| eq(r, b(x));
                    let was = |x: u8| eq(p, b(x));
                    let kd_is = |x: u8| eq(kd, b(x));

                    let (str, num, big) = (kd_is(k::String), kd_is(k::Number), kd_is(k::BigInt));
                    let lit = is(LIT);
                    let simple = and(lit, or(or(kd_is(k::KwTrue), kd_is(k::KwFalse)), kd_is(k::KwNull)));
                    let colon = eq(nr, b(PROP_COLON));
                    let is_key = is(KEY);
                    let prop = and(is_key, colon);
                    let value = or(or(str, num), big);
                    let decl = or(was(VAR), was(DSEP));
                    let (is_name, dot, qdot) = (is(NAME), is(DOT), is(QDOT));
                    let behind_q = was(QDOT);
                    let member = and(is_name, or(was(DOT), behind_q));
                    let is_bind = is(BIND);
                    let named = or(or(is(REF), member), or(and(is_bind, decl), andnot(value, prop)));

                    // Sizes and addresses. A name behind `?.` keeps room for the chain's node.
                    let four = b(4);
                    let twice = and(and(is_name, behind_q), four);
                    let size = add(or(lut.get(&SIZE), or(and(named, four), or(or(and(str, b(6)), and(num, b(5))), and(simple, b(2))))), twice);
                    let hole = lut.get(&HOLE);
                    let (size_, hole_) = (transmute::<V, [__m128i; 2]>(size), transmute::<V, [__m128i; 2]>(hole));
                    for j in 0..4 {
                        let (z, o) = (size_[j / 2], hole_[j / 2]);
                        let (z, o) = if j % 2 == 0 { (z, o) } else { (_mm_unpackhi_epi64(z, z), _mm_unpackhi_epi64(o, o)) };
                        let z = _mm256_cvtepu8_epi32(z);
                        let o = _mm256_cvtepu8_epi32(o);
                        let t = _mm256_add_epi32(z, _mm256_slli_si256::<4>(z));
                        let t = _mm256_add_epi32(t, _mm256_slli_si256::<8>(t));
                        let c = _mm256_shuffle_epi32::<0xFF>(t);
                        let t = _mm256_add_epi32(t, _mm256_permute2x128_si256::<0x08>(c, c));
                        let after = _mm256_add_epi32(t, run);
                        let at = _mm256_slli_epi32::<3>(_mm256_sub_epi32(after, z));
                        let at = _mm256_and_si256(at, _mm256_cmpgt_epi32(z, zero()));
                        _mm256_storeu_si256(node.add(i + j * 8).cast(), at);
                        let to = _mm256_blendv_epi8(_mm256_set1_epi32(NO_PLACE as i32), _mm256_add_epi32(at, o), _mm256_cmpgt_epi32(o, zero()));
                        _mm256_storeu_si256(place.add(i + j * 8 + 1).cast(), to);
                        run = _mm256_permutevar8x32_epi32(after, _mm256_set1_epi32(7));
                    }

                    // Codes and ends.
                    let private = or(eq(nk, b(k::PrivateIdent)), eq(nk, b(k::PrivateIdentEscaped)));
                    let access = or(dot, qdot);
                    let plus = or(and(access, private), and(behind_q, or(is(CALL), is(INDEX))));
                    sv(s.code.as_mut_ptr().add(i), add(kd, and(plus, b(PRIVATE))));
                    let far = ld(near.add(i));
                    let reach = and(far, sel(zero(), b(255), g));
                    let right = up::<1>(g);
                    let one = and(sel(zero(), b(255), right), b(1));
                    let named_access = or(dot, and(qdot, eq(nr, b(NAME))));
                    let last = or(_mm256_subs_epu8(reach, one), and(named_access, b(1)));
                    sv(s.last.as_mut_ptr().add(i), last);

                    // Entries of the table.
                    let level = and(ld(key.add(i)), b(15));
                    let before = ld(front.add(i));
                    let behind = ld(front.add(i + 1));
                    deep = max(deep, before);
                    let own = min(add(level, b(1)), b(14));
                    let base = or(lut.get(&LEVEL), and(is(BIN), own));
                    let halves = |v: V| (_mm256_cvtepu8_epi16(_mm256_castsi256_si128(v)), _mm256_cvtepu8_epi16(_mm256_extracti128_si256::<1>(v)));
                    let ((d0, d1), (l0, l1)) = (halves(before), halves(level));
                    let ((e0, e1), (b0, b1)) = (halves(behind), halves(base));
                    let (read, write) = (s.read.as_mut_ptr().add(i), s.write.as_mut_ptr().add(i));
                    _mm256_storeu_si256(read.cast(), _mm256_or_si256(_mm256_slli_epi16::<4>(d0), l0));
                    _mm256_storeu_si256(read.add(16).cast(), _mm256_or_si256(_mm256_slli_epi16::<4>(d1), l1));
                    _mm256_storeu_si256(write.cast(), _mm256_add_epi16(_mm256_slli_epi16::<4>(e0), b0));
                    _mm256_storeu_si256(write.add(16).cast(), _mm256_add_epi16(_mm256_slli_epi16::<4>(e1), b1));

                    // Groups.
                    let bits = |v: V| (mask(v) as u64) << (h * 32);
                    m[NAMED] |= bits(named);
                    m[STRINGS] |= bits(str);
                    m[NUMBERS] |= bits(num);
                    m[PLAIN] |= bits(or(up::<3>(f), simple));
                    m[LISTS] |= bits(f);
                    m[EVENTS] |= bits(up::<1>(f));
                    let method = andnot(was(KEY), is(PROP_COLON));
                    let anchor = or(andnot(method, up::<2>(f)), and(qdot, eq(nr, b(NAME))));
                    m[ANCHORS] |= bits(anchor);
                    let first = and(up::<5>(f), or(up::<4>(q), eq(level, b(1))));
                    starts |= bits(first);
                    m[STMTS] |= bits(or(first, up::<6>(f)));
                    keywords |= bits(and(first, up::<3>(g)));
                    let odd_lit = andnot(or(or(str, num), simple), lit);
                    let lone_name = andnot(or(was(DOT), behind_q), is_name);
                    let arrow = and(is_bind, eq(nr, b(ARROW)));
                    let odd_key = and(is_key, or(xor(colon, b(255)), big));
                    let pattern = and(or(is(OBJECT_BIND), is(ARRAY_BIND)), decl);
                    m[RARE] |= bits(or(or(or(up::<7>(f), odd_lit), or(lone_name, arrow)), or(odd_key, pattern)));
                    let question = is(COND_Q);
                    m[LONG] |= bits(or(and(right, eq(far, zero())), question));
                    let nothing = and(eq(nr, b(SEP)), or(is(SEP), is(ARRAY)));
                    m[ODD] |= bits(or(or(up::<2>(g), lone_name), nothing));
                    // 4 is a bigint, 6 to 10 are regular expressions and templates, 17 to 22 what has escapes.
                    let low = eq(min(kd, b(22)), kd);
                    let plain = or(eq(min(kd, b(3)), kd), or(str, eq(kd, b(k::Hashbang))));
                    m[VALUES] |= bits(andnot(plain, low));
                }
                // The token in front of a statement opens the hole for its expression.
                m[EVENTS] |= starts >> 1;
                if w > 0 {
                    *s.masks[EVENTS].get_unchecked_mut(w - 1) |= starts << 63;
                }
                expressions += (starts & !keywords).count_ones() as usize;
                *s.starts.get_unchecked_mut(w) = starts;
                for (g, &m) in m.iter().enumerate() {
                    *s.masks[g].get_unchecked_mut(w) = m;
                }
            }
            // Behind the last token all roles are `NONE`, so the masks end there by themselves.
            for g in 0..GROUPS {
                let (m, to) = (&s.masks[g][..words], s.list[g].as_mut_ptr());
                s.len[g] = if matches!(g, NAMED | EVENTS | ANCHORS) { flatten(m, to) } else { flatten_sparse(m, to) };
            }
            s.size = _mm256_extract_epi32::<0>(run) as u32 as usize * 8;
            s.expressions = expressions;
            s.deep = transmute::<V, [u8; 32]>(deep).into_iter().max().unwrap() as usize;
            s.values.iter_mut().for_each(Vec::clear);
            for &i in &s.list[VALUES][..s.len[VALUES]] {
                let table = match *kind.add(i as usize) {
                    k::BigInt => BIGINTS,
                    k::RegExp => REGEXES,
                    k::IdentEscaped | k::PrivateIdentEscaped => ATOMS,
                    _ => TEMPLATES,
                };
                s.values[table].push(i);
            }
            self.b.next.set(1);
        }
    }

    /// Takes the memory: nodes, elements by depth, statements by depth, statements that are expressions, declarators.
    #[inline(never)]
    unsafe fn count(&mut self) {
        unsafe {
            let s = &mut *self.side;
            let (role, front) = (self.view.raw.as_ptr(), self.view.frames.as_ptr());
            let mut counts = [[0u32; 3]; 258];
            for &i in &s.list[LISTS][..s.len[LISTS]] {
                let i = i as usize;
                counts[*front.add(i + 1) as usize][0] += (*role.add(i + 1) != CLOSE) as u32;
            }
            for &i in &s.list[STMTS][..s.len[STMTS]] {
                let i = i as usize;
                let start = (*s.starts.get_unchecked(i / 64) >> (i % 64) & 1) as u32;
                let d = *front.add(i);
                let r = *role.add(i);
                counts[d as usize][1] += start;
                counts[d as usize][2] += (r == DSEP) as u32 | start & (r == VAR) as u32;
                if start != 0 && i > 0 {
                    *s.write.get_unchecked_mut(i - 1) = (d as u16) << 4;
                }
            }
            let odd = s.len[ODD] * 72;
            let total: [usize; 3] = std::array::from_fn(|c| counts[..=s.deep + 1].iter().map(|x| x[c] as usize).sum());
            let size = s.size + total[0] * 16 + total[1] * 16 + s.expressions * 32 + total[2] * 56 + odd;
            assert!(size < 1 << 31);
            s.bytes += size;
            s.base = self.raw(size).cast();
            let mut at = s.size;
            for d in 0..=s.deep + 1 {
                s.levels[d] = Level { head: at as u32, ..Level::default() };
                at += counts[d][0] as usize * 16;
            }
            for d in 0..=s.deep + 1 {
                s.levels[d].pos = at as u32;
                at += counts[d][1] as usize * 16;
            }
            for d in 0..=s.deep + 1 {
                s.levels[d].vars = at as u32;
                at += counts[d][2] as usize * 56;
            }
            s.free = at as u32;
        }
    }

    // ---- 2. operands ----

    /// Finds the token at which the left operand of every operator starts.
    #[inline(never)]
    unsafe fn slots(&mut self) {
        unsafe {
            let s = &mut *self.side;
            let table = s.table.as_mut_ptr();
            let first = _mm256_set1_epi32(self.view.first() as i32);
            for d in 0..(s.deep + 2) * 2 {
                _mm256_storeu_si256(table.add(d * 8).cast(), first);
            }
            let (read, write, from) = (s.read.as_ptr(), s.write.as_ptr(), s.from.as_mut_ptr());
            let list = s.list[EVENTS].as_ptr();
            for x in 0..s.len[EVENTS] {
                let i = *list.add(x) as usize;
                *from.add(i) = *table.add(*read.add(i) as usize);
                let to = table.add(*write.add(i) as usize);
                let v = _mm256_set1_epi32(i as i32 + 1);
                _mm256_storeu_si256(to.cast(), v);
                _mm256_storeu_si256(to.add(8).cast(), v);
            }
        }
    }

    // ---- 3. lists ----

    /// Arguments, elements and properties.
    #[inline(never)]
    unsafe fn lists(&mut self) {
        unsafe {
            let s = &mut *self.side;
            let (role, front) = (self.view.raw.as_ptr(), self.view.frames.as_ptr());
            let (node, place, levels) = (s.node.as_ptr(), s.place.as_mut_ptr(), s.levels.as_mut_ptr());
            let base = s.base;
            // `head` holds the first free element until here.
            #[derive(Clone, Copy)]
            struct Open {
                pos: u32,
                head: u32,
                start: u32,
            }
            let mut open = [Open { pos: 0, head: 16, start: 0 }; 258];
            for d in 0..=s.deep + 1 {
                open[d].pos = (*levels.add(d)).head;
            }
            let open = open.as_mut_ptr();
            let list = s.list[LISTS].as_ptr();
            for x in 0..s.len[LISTS] {
                let i = *list.add(x) as usize;
                let o = &mut *open.add(*front.add(i + 1) as usize);
                let r = *role.add(i);
                let p = o.pos;
                let q = p + (((*role.add(i + 1) != CLOSE) as u32) << 4);
                *place.add(i + 1) = p;
                o.pos = q;
                // The header is behind the callee and type arguments, or the first field.
                let head = *node.add(i) + if r <= NEWARGS { 40 } else { 16 };
                let head = std::hint::select_unpredictable(r >= 128, head, o.head);
                let start = std::hint::select_unpredictable(r >= 128, p, o.start);
                o.head = head;
                o.start = start;
                let v = base.add(head as usize).cast::<u64>();
                let n = ((q - start) >> 4) as u64;
                *v.sub(1) = 0;
                *v = base.add(start as usize) as u64;
                *v.add(1) = n | n << 32;
                *v.add(2) = self.arena;
            }
        }
    }

    /// Statement lists, declarations, `if`, and what the other simple statements need.
    #[inline(never)]
    unsafe fn statements(&mut self) {
        unsafe {
            let s = &mut *self.side;
            let (role, kind, front) = (self.view.raw.as_ptr(), self.view.kinds.as_ptr(), self.view.frames.as_ptr());
            let spans = self.view.spans.as_ptr();
            let (node, place, levels) = (s.node.as_ptr(), s.place.as_mut_ptr(), s.levels.as_mut_ptr());
            let base = s.base;
            let n = self.view.n;
            s.ifs.clear();
            for d in 0..=s.deep + 1 {
                let v = &mut *levels.add(d);
                (v.cur, v.start, v.head, v.close, v.colon) = (v.pos, v.pos, NOWHERE + 16, 1, n as u32 + 1);
            }
            (*levels).head = PROGRAM + 16;
            (*levels).close = n as u32;
            let none = none_expr();
            let no_stmt = none_stmt();
            let no_scope = none_scope();
            /// Ends the statement in front of token `$i`.
            macro_rules! finish {
                ($v:expr, $i:expr) => {{
                    let last = ($i as usize).max(1) - 1;
                    *base.add($v.open as usize + 4).cast::<u32>() = (*spans.add(last)).end;
                    $v.open = NOWHERE;
                    if $v.decl != NOWHERE {
                        let last = last - (*role.add(last) == SEMI) as usize;
                        *base.add($v.decl as usize + 4).cast::<u32>() = (*spans.add(last)).end;
                        $v.decl = NOWHERE;
                    }
                }};
            }
            /// Ends the list of a frame.
            macro_rules! flush {
                ($v:expr) => {{
                    let v = base.add($v.head as usize).cast::<u64>();
                    let count = (($v.pos - $v.start) >> 4) as u64;
                    *v = base.add($v.start as usize) as u64;
                    *v.add(1) = count | count << 32;
                    *v.add(2) = self.arena;
                }};
            }
            macro_rules! header {
                ($n:expr, $i:expr, $extra:expr) => {{
                    let p = base.add($n as usize).cast::<u64>();
                    *p = (*spans.add($i)).start as u64;
                    *p.add(1) = word(self.id(), $extra);
                }};
            }
            let mut exprs = s.free;
            s.free += s.expressions as u32 * 32;
            let list = s.list[STMTS].as_ptr();
            let len = s.len[STMTS];
            let mut x = 0;
            let skip = self.prologue(self.view.first());
            while x < len && (*list.add(x) as usize) < skip {
                x += 1;
            }
            while x < len {
                let i = *list.add(x) as usize;
                x += 1;
                let r = *role.add(i);
                let v = &mut *levels.add(*front.add(i) as usize);
                let mut start = *s.starts.get_unchecked(i / 64) >> (i % 64) & 1 != 0;
                if unlikely(r == ASYNC) {
                    start = matches!(*role.add(i + 1), FN_DECL | FN_EXPR | BIND | ARROW_PARAMS);
                }
                if start {
                    finish!(v, i);
                    let slot = v.cur;
                    v.pos += ((slot == v.pos) as u32) << 4;
                    v.cur = v.pos;
                    let to = base.add(slot as usize).cast::<Pair>();
                    let m = *node.add(i);
                    let p = base.add(m as usize).cast::<u64>();
                    match r {
                        VAR => {
                            let kind = match *kind.add(i) {
                                k::KwVar => 0,
                                k::KwLet => 1,
                                _ => 2,
                            };
                            header!(m, i, kind);
                            set(to, 32, p);
                            v.open = m;
                            let d = v.vars;
                            v.vars += 56;
                            v.decl = d;
                            *p.add(2) = base.add(d as usize) as u64;
                            *p.add(3) = 1 | 1 << 32;
                            *p.add(4) = self.arena;
                            header!(d, i + 1, 0);
                            let q = base.add(d as usize).cast::<u64>();
                            *q.add(4) = 0;
                            *q.add(5) = none;
                            *place.add(i + 1) = d + 16;
                        }
                        IF => {
                            header!(m, i, 0);
                            set(to, 10, p);
                            *p.add(5) = base as u64;
                            *p.add(6) = no_stmt;
                            *p.add(7) = v.last_if as u64;
                            v.last_if = m;
                            s.ifs.push(m);
                        }
                        RETURN | THROW => {
                            header!(m, i, 0);
                            *p.add(2) = none;
                            set(to, if r == RETURN { 12 } else { 14 }, p);
                            v.open = m;
                        }
                        BLOCK => {
                            header!(m, i, no_scope);
                            *base.add(m as usize + 4).cast::<u32>() = (*spans.add(self.link(i))).end;
                            set(to, 0, p);
                        }
                        FN_DECL | CLASS_DECL | FOR | WHILE | WITH | DO | SWITCH | TRY | LABEL | BREAK | CONTINUE | DEBUGGER | IMPORT | EXPORT | EMPTY => {
                            *place.add(i) = slot;
                        }
                        ASYNC if *role.add(i + 1) == FN_DECL => *place.add(i) = slot,
                        _ => {
                            header!(exprs, i, 0);
                            set(to, 6, base.add(exprs as usize).cast());
                            *place.add(i) = exprs + 16;
                            v.open = exprs;
                            exprs += 32;
                        }
                    }
                }
                match r {
                    BLOCK | FNBODY | STATIC_BLOCK | SWITCH_BODY | CLASS_BODY => {
                        let v = &mut *levels.add(*front.add(i + 1) as usize);
                        finish!(v, v.close);
                        flush!(v);
                        *s.from.get_unchecked_mut(v.colon as usize) = v.close;
                        v.colon = n as u32 + 1;
                        v.head = *node.add(i) + 16;
                        v.start = v.pos;
                        v.cur = v.pos;
                        v.close = self.link(i) as u32;
                        v.last_if = 0;
                        if r == FNBODY && unlikely(*kind.add(i + 1) == k::String) {
                            let skip = self.prologue(i + 1);
                            while x < len && (*list.add(x) as usize) < skip {
                                x += 1;
                            }
                        }
                    }
                    INIT => *place.add(i + 1) = v.decl + 40,
                    HEAD => match *role.add(i - 1) {
                        IF => {
                            let m = *node.add(i - 1);
                            *place.add(i + 1) = m + 16;
                            v.cur = m + 32;
                        }
                        WHILE | WITH => v.cur = NO_SLOT,
                        _ => {}
                    },
                    FOR_HEAD => {
                        v.cur = NO_SLOT;
                        // Declarations in there have nothing to do with the last statement at this depth.
                        let v = &mut *levels.add(*front.add(i + 1) as usize);
                        finish!(v, v.close);
                    }
                    CATCH_HEAD | DO | LABEL_COLON => v.cur = NO_SLOT,
                    ELSE => {
                        finish!(v, i);
                        let m = v.last_if;
                        v.last_if = *base.add(m as usize + 56).cast::<u32>();
                        v.cur = m + 48;
                    }
                    DSEP => {
                        let m = v.open;
                        *base.add(v.decl as usize + 4).cast::<u32>() = (*spans.add(i - 1)).end;
                        let d = v.vars;
                        v.vars += 56;
                        // In the head of a loop there is no declaration open.
                        v.decl = if m == NOWHERE { NOWHERE } else { d };
                        let c = base.add(m as usize + 24).cast::<u64>();
                        *c = c.read().wrapping_add(1 | 1 << 32);
                        header!(d, i + 1, 0);
                        let q = base.add(d as usize).cast::<u64>();
                        *q.add(4) = 0;
                        *q.add(5) = none;
                        *place.add(i + 1) = d + 16;
                    }
                    CASE | DEFAULT_CASE => {
                        finish!(v, i);
                        *s.from.get_unchecked_mut(v.colon as usize) = i as u32;
                    }
                    CASE_COLON => {
                        let v = &mut *levels.add(*front.add(i + 1) as usize);
                        flush!(v);
                        v.colon = i as u32;
                        v.head = *node.add(i) + 16;
                        v.start = v.pos;
                        v.cur = v.pos;
                        v.last_if = 0;
                    }
                    _ => {}
                }
            }
            for d in 0..=s.deep + 1 {
                let v = &mut *levels.add(d);
                finish!(v, v.close);
                flush!(v);
                *s.from.get_unchecked_mut(v.colon as usize) = v.close;
            }
        }
    }
    /// First token behind the directives that start at token `i`.
    unsafe fn prologue(&self, mut i: usize) -> usize {
        while self.role(i) == LIT && self.kind(i) == k::String {
            if matches!(self.role(i + 1), DOT | QDOT | CALL | INDEX | BIN | COND_Q | SEQ | TAGGED | TAG_HEAD | ASSIGN | POSTFIX) {
                break;
            }
            i += 1;
            i += (self.role(i) == SEMI) as usize;
        }
        i
    }

    /// Places that need more than a table: sequences, the second branch of `? :`, `new`, `?.`, holes in arrays.
    #[inline(never)]
    unsafe fn odd(&mut self) {
        unsafe {
            let n = self.view.n;
            let s = &mut *self.side;
            let base = s.base;
            // A token whose place takes anything.
            let nobody = n + 2;
            s.place[nobody] = NO_PLACE;
            s.news.clear();
            s.chains.clear();
            s.wrapped.clear();
            // The sequence that is open in each frame: its first token, node and last element.
            let mut seqs = [(u32::MAX, 0u32, 0u32); 258];
            for x in 0..s.len[ODD] {
                let i = s.list[ODD][x] as usize;
                match self.role(i) {
                    SEQ => {
                        let j = s.from[i];
                        let d = self.view.frames[i] as usize;
                        if seqs[d].0 != j {
                            // Count the commas; each leads to the next one.
                            let (mut count, mut at) = (1u32, i);
                            loop {
                                count += 1;
                                at = self.link(at);
                                if self.role(at) != SEQ {
                                    break;
                                }
                            }
                            let m = s.free;
                            s.free += 40 + count * 16;
                            let p = base.add(m as usize).cast::<u64>();
                            let end = self.span(at - 1).end;
                            *p = word(self.span(j as usize).start, end);
                            *p.add(1) = self.id() as u64;
                            *p.add(2) = base.add(m as usize + 40) as u64;
                            *p.add(3) = word(count, count);
                            *p.add(4) = self.arena;
                            set(base.add((s.place[j as usize] & !7) as usize).cast(), 24, p);
                            s.place[j as usize] = (m + 40) | s.place[j as usize] & CHAIN;
                            seqs[d] = (j, m, m + 40);
                        }
                        seqs[d].2 += 16;
                        s.place[i + 1] = seqs[d].2;
                    }
                    COND_Q => {
                        let c = self.link(i);
                        s.place[c + 1] = s.node[i] + 48;
                    }
                    NEW => {
                        if i > 0 && self.role(i - 1) == NEW {
                            continue;
                        }
                        // `new new a.b(c)(d).e`: the first arguments belong to the last `new`, and what follows them
                        // applies to the expression that starts there. Without arguments a `new` has the rest of the
                        // chain as its callee.
                        let mut now = i + 1;
                        while self.role(now) == NEW {
                            now += 1;
                        }
                        let mut e = self.view.operand_end(now);
                        loop {
                            let r = self.role(e);
                            if r == NEWARGS && now > i {
                                now -= 1;
                                let m = s.node[e];
                                let p = base.add(m as usize).cast::<u64>();
                                *p = word(self.span(now).start, self.span(self.link(e)).end);
                                *p.add(1) = self.id() as u64;
                                s.place[now + 1] = m + 16;
                                s.news.push((now as u32, m));
                                e = self.link(e) + 1;
                                continue;
                            }
                            if !matches!(r, DOT | QDOT | CALL | INDEX | TAGGED | TAG_HEAD | POSTFIX | ASSIGN) {
                                break;
                            }
                            s.from[e] = now as u32;
                            e = match r {
                                DOT => e + 2,
                                QDOT => e + 1 + (self.role(e + 1) == NAME) as usize,
                                CALL | INDEX | TAG_HEAD => self.link(e) + 1,
                                TAGGED => e + 1,
                                _ => break,
                            };
                        }
                        while now > i {
                            now -= 1;
                            let m = s.free;
                            s.free += 64;
                            let p = base.add(m as usize).cast::<u64>();
                            *p = word(self.span(now).start, self.span(e - 1).end);
                            *p.add(1) = self.id() as u64;
                            *p.add(4) = 0;
                            self.vector(p.add(5), base.cast(), 0);
                            s.place[now + 1] = m + 16;
                            s.news.push((now as u32, m));
                        }
                    }
                    // What stands behind the class applies to the class and not to what it extends.
                    EXTENDS => {
                        let c = i - 1 - (self.role(i - 1) == BIND) as usize;
                        if self.role(c) != CLASS_EXPR {
                            continue;
                        }
                        let mut e = self.view.class_end(c);
                        loop {
                            let r = self.role(e);
                            if !matches!(r, DOT | QDOT | CALL | INDEX | TAGGED | TAG_HEAD | POSTFIX | ASSIGN) {
                                break;
                            }
                            s.from[e] = c as u32;
                            e = match r {
                                DOT => e + 2,
                                QDOT => e + 1 + (self.role(e + 1) == NAME) as usize,
                                CALL | INDEX | TAG_HEAD => self.link(e) + 1,
                                TAGGED => e + 1,
                                _ => break,
                            };
                        }
                    }
                    QDOT => {
                        let j = s.from[i] as usize;
                        if s.place[j] & CHAIN == 0 {
                            s.place[j] |= CHAIN;
                            // Room for the node around the chain.
                            s.from[j] = s.node[i] + if self.role(i + 1) == NAME { 64 } else { 0 };
                        }
                    }
                    // Their own tokens look like a member access, a call and an `in`.
                    META | IMPORT_CALL | NAME => s.from[i + 1] = nobody as u32,
                    _ => {
                        let e = pair(ArrayExpressionElement::Elision(self.elision_at(i + 1)));
                        set(base.add(s.place[i + 1] as usize).cast(), e.tag, e.ptr);
                    }
                }
            }
            // The other passes may leave these open, where they run over what `rare` builds.
            for &i in &s.list[LONG][..s.len[LONG]] {
                let i = i as usize;
                *base.add((s.node[i] + child(self.role(i))) as usize + 8).cast::<u64>() = base as u64;
            }
        }
    }

    // ---- 4. operators ----

    #[inline(never)]
    unsafe fn apply(&mut self) {
        unsafe {
            let s = &mut *self.side;
            let base = s.base;
            let info = INFO.as_ptr();
            let (node, place, from) = (s.node.as_ptr(), s.place.as_mut_ptr(), s.from.as_ptr());
            let (code, last, spans) = (s.code.as_ptr(), s.last.as_ptr(), self.view.spans.as_ptr());
            let list = s.list[ANCHORS].as_ptr();
            let len = s.len[ANCHORS];
            let id = self.b.next.get();
            self.b.next.set(id + len as u32);
            let mut x = len;
            while x > 0 {
                x -= 1;
                let i = *list.add(x) as usize;
                let j = *from.add(i) as usize;
                let h = *place.add(j);
                let m = *node.add(i);
                let f = *info.add(*code.add(i) as usize);
                let bounds = word((*spans.add(j)).start, (*spans.add(i + *last.add(i) as usize)).end);
                let p = base.add(m as usize).cast::<u64>();
                *p = bounds;
                *p.add(1) = (id + x as u32) as u64 | f & !0xFFFF_FFFF;
                let mut to = h & !7;
                let mut tag = f & 255;
                let mut keep = h & CHAIN;
                if unlikely(keep != 0) && matches!(tag, 14 | 48..=50) {
                    let c = *from.add(j);
                    s.chains.push(c);
                    let q = base.add(c as usize).cast::<u64>();
                    *q = bounds;
                    *q.add(1) = self.id() as u64;
                    set(base.add(to as usize).cast(), 15, q);
                    to = c + 16;
                    tag = if tag == 14 { 0 } else { tag };
                    keep = 0;
                }
                set(base.add(to as usize).cast(), tag, p);
                *place.add(j) = (m + 16) | keep | (f >> 8) as u32 & TARGET;
            }
            for &(i, m) in &s.news {
                let to = s.place[i as usize] & !7;
                set(base.add(to as usize).cast(), 21, base.add(m as usize).cast());
            }
        }
    }

    // ---- 5. operands ----

    /// Every node that is a name: variables, properties, keys, declared names.
    #[inline(never)]
    unsafe fn names(&mut self) {
        unsafe {
            let s = &mut *self.side;
            let base = s.base;
            let (node, place, role, kind) = (s.node.as_ptr(), s.place.as_ptr(), self.view.raw.as_ptr(), self.view.kinds.as_ptr());
            let (spans, src) = (self.view.spans.as_ptr(), self.src.as_ptr());
            let list = s.list[NAMED].as_ptr();
            let len = s.len[NAMED];
            let id = self.b.next.get();
            self.b.next.set(id + len as u32);
            let none = none_ref();
            for x in 0..len {
                let i = *list.add(x) as usize;
                let span = *spans.add(i);
                let hash = is_private(*kind.add(i)) as usize;
                let name = std::slice::from_raw_parts(src.add(span.start as usize + hash), (span.end - span.start) as usize - hash);
                let name = ident(super::build::hashed(std::str::from_utf8_unchecked(name)));
                let p = base.add(*node.add(i) as usize).cast::<u64>();
                *p = bits(span);
                *p.add(1) = word(id + x as u32, none);
                *p.add(2) = name[0];
                *p.add(3) = name[1];
                let h = *place.add(i);
                let tag = *TAG.get_unchecked(*role.add(i) as usize) as u32 & (h & TARGET).wrapping_sub(1);
                set(base.add((h & !7) as usize).cast(), tag as u64, p);
            }
            for x in 0..s.values[ATOMS].len() {
                let i = s.values[ATOMS][x] as usize;
                let m = s.node[i];
                if m != NOWHERE {
                    let name = ident(Ident::from(self.atom(i)));
                    let p = base.add(m as usize).cast::<u64>();
                    *p.add(2) = name[0];
                    *p.add(3) = name[1];
                }
            }
        }
    }

    #[inline(never)]
    unsafe fn strings(&mut self) {
        unsafe {
            let s = &mut *self.side;
            let base = s.base;
            let src = self.src.as_ptr();
            for x in 0..s.len[STRINGS] {
                let i = *s.list[STRINGS].get_unchecked(x) as usize;
                let p = base.add(*s.node.get_unchecked(i) as usize);
                let v = *self.values.tokens.strings().get_unchecked(x);
                let span = self.span(i);
                let len = span.end - span.start;
                if likely(v.end() - v.start() == len - 2 && !v.lone_surrogates()) {
                    let q = p.cast::<u64>();
                    let text = src.add(span.start as usize) as u64;
                    *q = bits(span);
                    *q.add(1) = self.id() as u64;
                    *q.add(2) = text + 1;
                    *q.add(3) = (len - 2) as u64;
                    *q.add(4) = text;
                    *q.add(5) = len as u64;
                } else {
                    self.values.strings = x;
                    let v = self.next_string(i);
                    p.cast::<StringLiteral>().write(v);
                }
                let h = *s.place.get_unchecked(i);
                set(base.add((h & !7) as usize).cast(), if self.role(i) == KEY { 65 } else { 5 }, p.cast());
            }
        }
    }

    #[inline(never)]
    unsafe fn numbers(&mut self) {
        unsafe {
            let s = &mut *self.side;
            let base = s.base;
            for x in 0..s.len[NUMBERS] {
                let i = *s.list[NUMBERS].get_unchecked(x) as usize;
                let p = base.add(*s.node.get_unchecked(i) as usize);
                self.values.numbers = x;
                let v = self.next_number(i);
                p.cast::<NumericLiteral>().write(v);
                let h = *s.place.get_unchecked(i);
                set(base.add((h & !7) as usize).cast(), if self.role(i) == KEY { 66 } else { 2 }, p.cast());
            }
        }
    }

    /// Nodes without a left side: brackets, prefix operators, `this`, `true` and the like.
    #[inline(never)]
    unsafe fn plain(&mut self) {
        unsafe {
            let s = &mut *self.side;
            let base = s.base;
            let info = FRONT.as_ptr();
            let id = self.b.next.get();
            let len = s.len[PLAIN];
            self.b.next.set(id + len as u32);
            for x in 0..len {
                let i = *s.list[PLAIN].get_unchecked(x) as usize;
                let f = *info.add(self.kind(i) as usize);
                let p = base.add(*s.node.get_unchecked(i) as usize).cast::<u64>();
                *p = word(self.span(i).start, self.span(i + *s.last.get_unchecked(i) as usize).end);
                *p.add(1) = (id + x as u32) as u64 | f & !0xFFFF_FFFF;
                let h = *s.place.get_unchecked(i);
                if unlikely(h & TARGET != 0) {
                    s.wrapped.push(h & !7);
                }
                set(base.add((h & !7) as usize).cast(), f & 255, p);
            }
        }
    }

    // ---- 6. everything else ----

    /// Builds the odd tokens in front of token `to` with the recursive builder.
    unsafe fn rare(&mut self, to: usize) {
        unsafe {
            loop {
                let s = &mut *self.side;
                if s.at == s.len[RARE] {
                    return;
                }
                let i = s.list[RARE][s.at] as usize;
                if i >= to {
                    return;
                }
                s.at += 1;
                self.i = i;
                let r = self.role(i);
                let place = (s.place[i] & !7) as usize;
                let p = match r {
                    FN_DECL | CLASS_DECL | FOR | WHILE | WITH | DO | SWITCH | TRY | LABEL | BREAK | CONTINUE | DEBUGGER | IMPORT | EXPORT | EMPTY => pair(self.stmt()),
                    ASYNC => match self.role(i + 1) {
                        FN_DECL => pair(self.stmt()),
                        FN_EXPR | BIND | ARROW_PARAMS => pair(self.operand()),
                        _ => pair(self.property()),
                    },
                    KEY if self.role(i + 1) == PROP_COLON => pair(self.key()),
                    SHORT | GET | SET | METHOD_STAR | COMPUTED | KEY => pair(self.property()),
                    OBJECT_TGT | ARRAY_TGT => pair(self.target_pattern()),
                    OBJECT_BIND | ARRAY_BIND => pair(self.pattern()),
                    LIT => {
                        self.i += 1;
                        pair(self.literal(i))
                    }
                    TAGGED | TAG_HEAD => {
                        let p = s.base.add(s.node[i] as usize);
                        let t = self.template();
                        *p.add(32).cast::<u64>() = 0;
                        p.add(40).cast::<TemplateLiteral>().write(t);
                        self.skip();
                        continue;
                    }
                    SPREAD => {
                        if self.view.opener(i).is_some_and(|o| self.role(o) == OBJECT) {
                            *s.base.add(place) = 2;
                        }
                        continue;
                    }
                    _ => pair(self.operand()),
                };
                if i > 0 && self.role(i - 1) == GROUP && self.role(self.i) == CLOSE {
                    match p.tag {
                        18 => *p.ptr.cast::<u8>().add(93) = 1,
                        10 => *p.ptr.cast::<u8>().add(58) = 1,
                        _ => {}
                    }
                }
                set((*self.side).base.add(place).cast(), p.tag, p.ptr);
                self.skip();
            }
        }
    }
    /// The recursive builder has seen everything in front of the current token.
    unsafe fn skip(&mut self) {
        let s = unsafe { &mut *self.side };
        while s.at < s.len[RARE] && (s.list[RARE][s.at] as usize) < self.i {
            s.at += 1;
        }
    }

    /// The statements behind token `open`. The current token is the one behind them afterwards.
    pub(super) fn listed(&mut self, open: usize) -> AVec<'a, Statement<'a>> {
        // SAFETY: `statements` has written a header for every token that opens such a list.
        unsafe {
            let s = &mut *self.side;
            let head = if open == self.view.first().wrapping_sub(1) {
                self.i = self.view.n;
                PROGRAM
            } else {
                let stop = if self.role(open) == CASE_COLON { s.from[open] as usize } else { self.link(open) };
                if s.walking {
                    self.i = open;
                    self.skip();
                    self.rare(stop);
                }
                self.i = stop;
                (&(*self.side).node)[open]
            };
            (*self.side).base.add(head as usize + 16).cast::<AVec<Statement>>().read()
        }
    }
    pub(super) unsafe fn built<T>(&self, i: usize) -> *mut T {
        unsafe { (*self.side).base.add((&(*self.side).node)[i] as usize).cast() }
    }
    /// Entry of token `i` in one of the lexer's tables.
    pub(super) fn rank(&self, table: usize, i: usize) -> usize {
        // SAFETY: the pointer is good as long as the builder.
        unsafe { (&(*self.side).values)[table].partition_point(|&x| (x as usize) < i) }
    }

    // ---- 7. ends ----

    /// Ends that are too far away for one byte, or those of the last child.
    #[inline(never)]
    unsafe fn ends(&mut self) {
        unsafe {
            let s = &mut *self.side;
            let base = s.base;
            let end = |p: *mut u8| p.add(4).cast::<u32>();
            let far = self.view.far;
            let mut to = far.to.iter();
            for (w, &m) in far.mask.iter().enumerate() {
                let mut m = m;
                while m != 0 {
                    let i = w * 64 + m.trailing_zeros() as usize;
                    m &= m - 1;
                    *end(base.add(s.node[i] as usize)) = self.span(*to.next().unwrap() as usize).end;
                }
            }
            for &m in &s.chains {
                let p = base.add(m as usize);
                *end(p) = *end(*p.add(24).cast::<*mut u8>());
            }
            // Children come behind their parents: from the back, every child is finished first.
            for x in (0..s.len[LONG]).rev() {
                let i = s.list[LONG][x] as usize;
                let p = base.add(s.node[i] as usize);
                let c = *p.add(child(self.role(i)) as usize + 8).cast::<*mut u8>();
                *end(p) = *end(c);
            }
            let none = none_stmt() as u8;
            for &m in s.ifs.iter().rev() {
                let p = base.add(m as usize);
                let c = if *p.add(48) == none { p.add(40) } else { p.add(56) };
                *end(p) = *end(*c.cast::<*mut u8>());
            }
            for &h in &s.wrapped {
                let h = base.add(h as usize).cast::<Pair>();
                let x = target(get(h));
                set(h, x.tag, x.ptr);
            }
        }
    }
}

/// Tag of a name in its place, by role.
static TAG: [u8; 160] = {
    let mut t = [0; 160];
    t[REF as usize] = 7;
    t[KEY as usize] = 64;
    t
};
/// Offset of the last child of a node.
fn child(role: u8) -> u32 {
    match role {
        COND_Q => 48,
        BIN | ASSIGN | PROP_COLON => 32,
        _ => 16,
    }
}
