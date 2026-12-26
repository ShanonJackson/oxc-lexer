//! Class and depth of every token, 32 at a time.
//!
//! `classify` finds what neighbours decide and the depth of the real brackets, and collects where more is needed. In
//! JavaScript that is little: tokens that depend on line breaks and the parameters of arrow functions. TypeScript adds
//! frames whose ends only their insides tell: type lists, `? :`, return types, the types behind `as`. Each is found on
//! its own, from the depths as they are by then, and raises the depth of what it holds. Few tokens in a hundred are
//! concerned, and each kind of them is dealt with in a loop of its own, so that branches mostly go one way.
use crate::angles;
use crate::auto::{MAX_DEPTH, Stop, breaks};
use crate::kinds as k;
use crate::kinds::{IDENT, OPERAND, STRINGS, TYPE_START, modifier};
use crate::read::{behind, opener};
use crate::simd::*;
use crate::tape::{Tape, room};
use crate::vpa::classes as c;
use std::cell::Cell;

/// Tokens handled at a time where a pass reads what it wrote: small enough for the first cache, large enough that
/// stores have left the store buffer when they are read again.
const CHUNK: usize = 1024;
const WORDS: usize = CHUNK / 32 + 1;

macro_rules! at { ($p:expr, $i:expr) => { *$p.add($i) }; }

/// A word of TypeScript that `ts_word` has to judge; no class outside of this file. It lies between those of the others.
const WORD: u8 = 109;
const _: () = assert!(c::TYPE < WORD && WORD < c::IMPLS);
/// Marks words that are no keys in front of any `:`, such as `this` in `a ? this : b`.
const SELF: u8 = 0x80;

/// Classes of the kinds in JavaScript, where a `:` closes a `?` or a `case` unless its neighbours say otherwise.
static KCJ: [u8; 256] = {
    let mut t = c::KC;
    t[k::Colon as usize] = c::COLC;
    t
};
/// Words of TypeScript have the class they get in front of a name in the same line.
static KCT: [u8; 256] = {
    let mut t = c::KC;
    let on = [
        (k::KwType, c::TYPE), (k::KwInterface, c::IFACE), (k::KwNamespace, c::NS), (k::KwModule, c::NS), (k::KwKeyof, c::KEYOF),
        (k::KwInfer, c::INFER), (k::KwImplements, c::IMPLS), (k::KwReadonly, c::READONLY), (k::KwDeclare, c::DECL), (k::KwAbstract, c::MOD),
        (k::KwPublic, c::MOD), (k::KwPrivate, c::MOD), (k::KwProtected, c::MOD), (k::KwOverride, c::MOD), (k::KwAccessor, c::MOD),
        (k::KwAs, WORD), (k::KwAsserts, WORD), (k::KwGlobal, WORD), (k::KwIs, WORD), (k::KwOut, WORD), (k::KwSatisfies, WORD),
        (k::KwUnique, WORD), (k::KwUsing, WORD),
    ];
    let mut i = 0;
    while i < on.len() {
        t[on[i].0 as usize] = on[i].1;
        i += 1;
    }
    let on = [k::KwThis, k::KwNull, k::KwTrue, k::KwFalse, k::KwSuper, k::KwYield, k::KwDefault];
    i = 0;
    while i < on.len() {
        t[on[i] as usize] |= SELF;
        i += 1;
    }
    t
};

const fn small<const N: usize>(from: u8, on: [(u8, u8); N]) -> [u8; 16] {
    let mut t = [0; 16];
    let mut i = 0;
    while i < N {
        t[(on[i].0 - from) as usize] = on[i].1;
        i += 1;
    }
    t
}
/// What a name becomes by the token behind it. By kind minus `LParen`.
static NEXT: [u8; 16] = small(k::LParen, [(k::Colon, c::IDC - c::ID), (k::Question, c::IDC - c::ID), (k::Arrow, c::IDA - c::ID), (k::LParen, c::IDP - c::ID), (k::Lt, c::IDP - c::ID)]);
/// The same for JavaScript, by kind minus `LBrace`.
static NEXT_JS: [u8; 16] = small(k::LBrace, [(k::Colon, c::IDC - c::ID), (k::Arrow, c::IDA - c::ID), (k::LParen, c::IDP - c::ID)]);
/// What stands behind a `?` that marks something optional, by kind minus `LBrace`; `=` as well.
static MARK: [u8; 16] = small(k::LBrace, [(k::RBrace, 255), (k::RParen, 255), (k::RBracket, 255), (k::Semi, 255), (k::Comma, 255), (k::Colon, 255)]);
/// Of the kinds from `LBrace` to `Arrow` those that end no type.
static OPEN: [u8; 16] = {
    let mut t = [255; 16];
    t[(k::RBrace - k::LBrace) as usize] = 0;
    t[(k::RParen - k::LBrace) as usize] = 0;
    t[(k::RBracket - k::LBrace) as usize] = 0;
    t
};
/// Effect on the depth of the classes below 16.
static DELTA_JS: [u8; 16] = {
    let mut t = [0; 16];
    let mut i = c::RP;
    while i <= c::QUES {
        t[i as usize] = if i <= c::COLC { 255 } else if i >= c::LP { 1 } else { 0 };
        i += 1;
    }
    t
};
/// Real brackets only.
static DELTA_TS: [u8; 16] = {
    let mut t = DELTA_JS;
    t[c::COLC as usize] = 0;
    t[c::CASE as usize] = 0;
    t[c::QUES as usize] = 0;
    t
};

/// A set of classes: columns and rows for `rect`.
const fn set<const N: usize>(on: [u8; N]) -> ([u8; 16], [u8; 16]) {
    let (mut cols, mut rows) = ([0; 16], [0; 16]);
    let mut i = 0;
    while i < N {
        cols[(on[i] & 15) as usize] |= 1 << (on[i] >> 4);
        rows[(on[i] >> 4) as usize] = 1 << (on[i] >> 4);
        i += 1;
    }
    (cols, rows)
}
/// Classes that end an operand, a statement, a member or a tag, or begin a list: a name behind them and in front of `:`
/// is a key, a label or part of a tag's or attribute's name.
static LEAD: ([u8; 16], [u8; 16]) = set([
    c::EOF, c::RP, c::RB, c::RC, c::TT, c::SEMI, c::COMMA, c::LC, c::ID, c::IDC, c::IDA, c::IDP, c::OF, c::SN, c::NUM, c::THIS, c::LIT, c::TPL, c::PRIV, c::ELSE,
    c::DO, c::FROM, c::REGEX, c::JX, c::JE, c::JSL,
]);
/// Classes that can stand between `<` and `>` outside of all brackets in there, `?` and `:` of conditional types excepted.
const INNER: [u8; 45] = [
    c::RP, c::RB, c::RC, c::TT, c::GTC, c::LT, c::LTN, c::LTP, c::ID, c::IDC, c::IDA, c::IDP, c::OF, c::FROM, c::ASYNC, c::STATIC, c::YIELD, c::YIELD0,
    c::AWAIT, c::SN, c::NUM, c::LIT, c::TPL, c::THIS, c::VOID, c::TYPEOF, c::DOT, c::COMMA, c::BOR, c::BAND, c::ARROW, c::EXTENDS, c::EQ, c::IN,
    c::CONST, c::NEW, c::IMPORT, c::ADD, c::PRIV, c::DECL, c::MOD, c::READONLY, c::INFER, c::KEYOF, c::TYPE,
];
static LIST: ([u8; 16], [u8; 16]) = set(INNER);
/// The same with conditional types.
static LIST_IF: ([u8; 16], [u8; 16]) = {
    let mut t = set(INNER);
    let on = [c::QUES, c::COLON, c::COLC];
    let mut i = 0;
    while i < on.len() {
        t.0[(on[i] & 15) as usize] |= 1 << (on[i] >> 4);
        t.1[(on[i] >> 4) as usize] = 1 << (on[i] >> 4);
        i += 1;
    }
    t
};
/// A name that can be a return type of its own, by kind, and what then may follow, by kind minus `LBrace`.
static TYPES: ([u8; 16], [u8; 16]) = {
    let on = [
        k::Ident, k::IdentEscaped, k::KwVoid, k::KwAny, k::KwBigInt, k::KwBoolean, k::KwNever, k::KwNumber, k::KwObject, k::KwString, k::KwSymbol,
        k::KwUndefined, k::KwUnknown,
    ];
    let (mut cols, mut rows, mut used) = ([0; 16], [0; 16], 0);
    let mut i = 0;
    while i < on.len() {
        let (low, high) = ((on[i] & 15) as usize, (on[i] >> 4) as usize);
        if rows[high] == 0 {
            rows[high] = 1u8 << used;
            used += 1;
        }
        cols[low] |= rows[high];
        i += 1;
    }
    (cols, rows)
};
static ENDS: [u8; 16] = small(k::LBrace, [(k::LBrace, 255), (k::RBrace, 255), (k::RParen, 255), (k::RBracket, 255), (k::Semi, 255), (k::Comma, 255), (k::Arrow, 255)]);

/// What classes become without and with a line break: behind the token, or in front of it for those in `FRONT`.
static BROKEN: [[u8; 2]; 128] = {
    let mut t = [[0; 2]; 128];
    let mut i = 0;
    while i < 128 {
        t[i] = [i as u8; 2];
        i += 1;
    }
    t[c::RETURN as usize][1] = c::RET0;
    t[c::THROW as usize][1] = c::BAD;
    t[c::ARROW as usize][1] = c::BAD;
    t[c::INCDEC as usize][1] = c::INC0;
    t[c::YIELD as usize][1] = c::YIELD0;
    t[c::UNOP as usize][0] = c::BANG;
    t[c::LB as usize][1] = c::LBN;
    // Words that make something of the name behind them in the same line only
    let on = [c::TYPE, c::IFACE, c::NS, c::DECL, c::MOD, c::READONLY, c::INFER];
    i = 0;
    while i < on.len() {
        t[on[i] as usize][1] = c::ID;
        i += 1;
    }
    t
};
static FRONT: [u8; 128] = {
    let mut t = [0; 128];
    let on = [c::ARROW, c::INCDEC, c::UNOP, c::LB, c::LBI, c::LBM];
    let mut i = 0;
    while i < on.len() {
        t[on[i] as usize] = 1;
        i += 1;
    }
    t
};
/// Classes that need more than that: 1 for any token behind them, 2 for a label. `LABEL` has the bits by kind.
static LATER: [u8; 128] = {
    let mut t = [0; 128];
    t[c::ASYNC as usize] = 1;
    t[c::OF as usize] = 1;
    t[c::FROM as usize] = 1;
    t[c::BREAK as usize] = 2;
    t[c::CONTINUE as usize] = 2;
    t[c::INFER as usize] = 1;
    t
};
static LABEL: [u8; 256] = {
    let mut t = [1; 256];
    t[k::Ident as usize] = 3;
    t[k::IdentEscaped as usize] = 3;
    let mut i = k::KwAs as usize;
    while i < k::Invalid as usize {
        t[i] = 3;
        i += 1;
    }
    t
};

/// What may stand behind a type list whose `<` could compare: 0 for nothing, 1 for anything here, 2 behind a line break,
/// `SHUT` for a `>`, which then ends a list as well.
static FOLLOW: [u8; 256] = {
    let mut t = [1; 256];
    let mut i = k::KwBreak as usize;
    while i < 255 {
        t[i] = 2;
        i += 1;
    }
    let on = [
        k::Lt, k::JsxLt, k::Number, k::BigInt, k::Decimal, k::Float, k::Binary, k::Octal, k::Hex, k::String, k::StringCooked, k::RegExp, k::Bang, k::Tilde, k::PlusPlus,
        k::MinusMinus, k::PrivateIdent, k::At, k::Ident, k::IdentEscaped,
    ];
    i = 0;
    while i < on.len() {
        t[on[i] as usize] = 2;
        i += 1;
    }
    let on = [k::KwExtends, k::KwImplements, k::KwAs, k::KwSatisfies, k::KwIn, k::KwInstanceof];
    i = 0;
    while i < on.len() {
        t[on[i] as usize] = 1;
        i += 1;
    }
    t[k::Gt as usize] = SHUT;
    // `a<b> >= c` is no better than `a<b> > = c`.
    let on = [k::Plus, k::Minus, k::Ge, k::RShift, k::RShiftEq, k::URShift, k::URShiftEq];
    i = 0;
    while i < on.len() {
        t[on[i] as usize] = 0;
        i += 1;
    }
    t
};

const SHUT: u8 = 5;

/// Whether a `<` behind a token of this kind can compare nothing.
static SURE: [bool; 256] = {
    let mut t = [false; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = !angles::operand(i as u8);
        i += 1;
    }
    t
};

/// What a class does where an operand of a type is due.
mod o {
    pub const NO: u8 = 0;
    pub const NAME: u8 = 1;
    pub const PREFIX: u8 = 2;
    pub const BRACKET: u8 = 3;
    pub const SIGN: u8 = 4;
    pub const INFER: u8 = 5;
    pub const PARAMS: u8 = 6;
    pub const PAREN: u8 = 7;
    pub const IMPORT: u8 = 8;
}
static OPERANDS: [u8; 128] = {
    let mut t = [o::NO; 128];
    macro_rules! m { ($($a:ident: $($n:ident)+;)+) => { $($(t[c::$n as usize] = o::$a;)+)+ } }
    m! {
        NAME: ID IDC IDA IDP OF THIS LIT SN NUM TPL VOID CONST ASYNC FROM STATIC;
        PREFIX: BOR BAND KEYOF READONLY NEW DECL TYPEOF ASSERTS;
        BRACKET: LC LB LBI LBM LBN TH;
        SIGN: ADD;
        INFER: INFER;
        PARAMS: LT LTP LTN;
        PAREN: LP LPA;
        IMPORT: IMPORT;
    }
    t
};
/// What a class does behind an operand of a type.
mod f {
    pub const END: u8 = 0;
    pub const DOT: u8 = 1;
    pub const BRACKET: u8 = 2;
    pub const MEMBER: u8 = 3;
    pub const OPERATOR: u8 = 4;
    pub const EXTENDS: u8 = 5;
    pub const QUES: u8 = 6;
}
static FOLLOWS: [u8; 128] = {
    let mut t = [f::END; 128];
    macro_rules! m { ($($a:ident: $($n:ident)+;)+) => { $($(t[c::$n as usize] = f::$a;)+)+ } }
    m! {
        DOT: DOT;
        // At the start of a line these have classes of their own.
        BRACKET: LT LB;
        MEMBER: LBI LBM;
        OPERATOR: IS BOR BAND;
        EXTENDS: EXTENDS;
        QUES: QUES;
    }
    t
};

/// Where in a chunk something is to be done, a bit per token.
struct Masks {
    lines: [u32; WORDS],
    /// `<`, `?`, `case`, `:` behind `)` and words of TypeScript, told apart by `SORT`.
    more: [u32; WORDS],
}
/// What goes on from chunk to chunk.
struct Run {
    depth: V,
    deepest: V,
    before: V,
    /// How many tokens `colons` has gone back over.
    steps: usize,
}
/// It may do that for every token of the file this often.
const MOST: usize = 8;

/// The list a token goes to.
static SORT: [u8; 256] = {
    let mut t = [WORDS_ as u8; 256];
    t[k::Lt as usize] = ANGLES as u8;
    t[k::Question as usize] = ASKS as u8;
    t[k::KwCase as usize] = ASKS as u8;
    t[k::Colon as usize] = RETS as u8;
    t
};
const ANGLES: usize = 0;
const ASKS: usize = 1;
const RETS: usize = 2;
const WORDS_: usize = 3;

/// The class of a word of TypeScript in front of a name on the same line, and which names will do: 1 for those that may
/// name anything, 2 for all that read as names of members or begin a declaration, 4 and 8 for most of those.
static QUICK: [(u8, u8); 256] = {
    let mut t = [(0, 0); 256];
    t[k::KwType as usize] = (c::TYPE, 1);
    t[k::KwInterface as usize] = (c::IFACE, 1);
    t[k::KwNamespace as usize] = (c::NS, 1);
    t[k::KwModule as usize] = (c::NS, 1);
    t[k::KwKeyof as usize] = (c::KEYOF, 1);
    t[k::KwImplements as usize] = (c::IMPLS, 1);
    t[k::KwReadonly as usize] = (c::READONLY, 2);
    t[k::KwDeclare as usize] = (c::DECL, 4);
    t[k::KwAbstract as usize] = (c::MOD, 8);
    let on = [k::KwPublic, k::KwPrivate, k::KwProtected, k::KwOverride, k::KwAccessor];
    let mut i = 0;
    while i < on.len() {
        t[on[i] as usize] = (c::MOD, 2);
        i += 1;
    }
    t
};
static NAMES: [u8; 256] = {
    let mut t = [0; 256];
    t[k::Ident as usize] = 15;
    t[k::IdentEscaped as usize] = 15;
    let mut i = k::KwBreak as usize;
    while i < k::Invalid as usize {
        t[i] = 14 | IDENT[i] as u8;
        i += 1;
    }
    t[k::KwDeclare as usize] -= 4;
    t[k::KwClass as usize] -= 8;
    t[k::KwNew as usize] -= 12;
    // These may go on with an expression, and `type from "x"` imports.
    let on = [k::KwIn, k::KwInstanceof, k::KwOf, k::KwAs, k::KwIs, k::KwSatisfies, k::KwFrom];
    i = 0;
    while i < on.len() {
        t[on[i] as usize] = 0;
        i += 1;
    }
    t
};

/// Positions, one list per reason, and how many there are.
#[derive(Default)]
struct List(Vec<u32>, usize);
impl List {
    #[inline(always)]
    unsafe fn put(&mut self, i: usize, really: bool) {
        unsafe { *self.0.as_mut_ptr().add(self.1) = i as u32 };
        self.1 += really as usize;
    }
    /// Appends the positions of the set bits.
    #[inline(always)]
    unsafe fn all<const FEW: bool>(&mut self, masks: &[u32], from: usize) {
        unsafe {
            let first = self.0.as_mut_ptr().add(self.1);
            let mut p = first;
            for w in 0..masks.len() / 2 {
                let base = (from + w * 64) as u32;
                let mut m = masks.as_ptr().add(2 * w).cast::<u64>().read_unaligned();
                let end = p.add(m.count_ones() as usize);
                loop {
                    for j in 0..if FEW { 2 } else { 4 } {
                        // Volatile keeps the stores scalar.
                        p.add(j).write_volatile(base + m.trailing_zeros());
                        m &= m.wrapping_sub(1);
                    }
                    p = p.add(if FEW { 2 } else { 4 });
                    if likely(p >= end) {
                        break;
                    }
                }
                p = end;
            }
            self.1 += p.offset_from(first) as usize;
        }
    }
    #[inline(always)]
    fn clear(&mut self) {
        self.1 = 0;
    }
    #[inline(always)]
    fn len(&self) -> usize {
        self.1
    }
    #[inline(always)]
    unsafe fn get(&self, e: usize) -> usize {
        unsafe { *self.0.as_ptr().add(e) as usize }
    }
}

#[derive(Default)]
pub struct Scan {
    lines: List,
    /// All of a chunk that TypeScript asks for, before it is sorted.
    more: List,
    /// By `SORT`.
    sorted: [List; 4],
    /// Type lists, the last one first.
    found: Vec<(u32, u32)>,
    /// Where these and conditionals begin and end: what they add to the depth. All zero between files.
    delta: Vec<u8>,
    /// `=>` behind `)`.
    arrows: List,
    casts: List,
    /// `async`, `of`, `from`, and `break` and `continue` in front of a name.
    later: List,
    /// Tokens for `looks::alone`: type lists behind a word that is a type without arguments, unless it is the name of something,
    /// and `satisfies`.
    pub words: Vec<u32>,
    /// `<` behind a `>`.
    late: Vec<u32>,
    /// `>` that have to end a list which is not known yet.
    shut: Vec<u32>,
    /// For experiments: what the parser `v6x` does differently.
    pub tries: u32,
}

/// The lanes of one file.
#[derive(Clone, Copy)]
struct On<'a> {
    t: &'a Tape<'a>,
    kinds: *const u8,
    cl: *mut u8,
    dl: *mut u8,
    near: &'a Cell<Near>,
}

/// The last answer of `On::around`, and how much all of them have cost. Long lists ask for their opener once per entry.
#[derive(Clone, Copy, Default)]
struct Near {
    /// `opener` is the last token before `last` that stands less deep than `depth`.
    depth: u8,
    opener: u32,
    last: u32,
    steps: usize,
}

impl Scan {
    /// Room for the lists of a file of `n` tokens.
    pub fn reserve(&mut self, n: usize) {
        for list in self.sorted.iter_mut().chain([&mut self.arrows, &mut self.casts, &mut self.later]) {
            room(&mut list.0, n + 128);
        }
        room(&mut self.lines.0, CHUNK + 128);
        room(&mut self.more.0, CHUNK + 128);
        room(&mut self.found, n + 128);
        room(&mut self.delta, n + 128);
        if self.words.capacity() < n {
            self.words = Vec::with_capacity(n);
        }
    }
    /// Classes to `cl` and depths behind the tokens to `dl`, both with an entry for the end of file. There must be room
    /// for 64 bytes in front of both and for 256 behind.
    pub unsafe fn run(&mut self, t: &Tape, cl: *mut u8, dl: *mut u8) -> Result<(), Stop> {
        unsafe {
            let n = t.n;
            let near = Cell::new(Near::default());
            let on = On { t, kinds: t.padded_kinds(), cl, dl, near: &near };
            *cl.sub(1) = c::SEMI;
            *cl.sub(2) = c::SEMI;
            *dl.sub(1) = 0;
            self.reserve(n);
            self.words.clear();
            for list in [&mut self.arrows, &mut self.later, &mut self.lines, &mut self.more] {
                list.clear();
            }
            let mut s = Run { depth: zero(), deepest: zero(), before: b(c::SEMI), steps: 0 };
            if t.ts {
                for list in &mut self.sorted {
                    list.clear();
                }
                self.casts.clear();
                if let Err(e) = self.typescript(on, &mut s) {
                    self.delta[..n + 128].fill(0);
                    return Err(e);
                }
            } else {
                self.javascript(on, &mut s);
                for e in 0..self.later.len() {
                    on.word(self.later.get(e));
                }
                if s.steps > MOST * n + 4096 {
                    return Err(Stop(0, "too many labels"));
                }
            }
            let open = |&e: &u32| at!(dl, e as usize) != 0;
            if mask(eq(min(s.deepest, b(MAX_DEPTH)), s.deepest)) != !0 || at!(dl, n) != 0 || t.eofs.iter().any(open) {
                return Err(Stop(0, "brackets"));
            }
            on.close();
            Ok(())
        }
    }

    unsafe fn javascript(&mut self, on: On, s: &mut Run) {
        unsafe {
            let n = on.t.n;
            let mut lines = [0; WORDS];
            let mut i = 0;
            // One token more than there are, so that the lanes end in one of class EOF.
            while i <= n {
                let blocks = (n + 1 - i).min(CHUNK).div_ceil(32);
                if on.tags(i, blocks) { on.classify_js::<true>(i, blocks, s, &mut lines) } else { on.classify_js::<false>(i, blocks, s, &mut lines) }
                self.settle(on, i, &lines[..blocks + 1]);
                // The parameters of arrow functions, while the depths are at hand.
                for e in 0..self.arrows.len() {
                    let close = self.arrows.get(e) - 1;
                    if let Some(o) = opener(on.dl, close, at!(on.dl, close)) {
                        *on.cl.add(o) = if at!(on.cl, o) == c::LP { c::LPA } else { at!(on.cl, o) };
                    }
                }
                self.arrows.1 = 0;
                i += CHUNK;
            }
        }
    }

    unsafe fn typescript(&mut self, on: On, s: &mut Run) -> Result<(), Stop> {
        unsafe {
            let n = on.t.n;
            let mut m = Masks { lines: [0; WORDS], more: [0; WORDS] };
            let mut i = 0;
            while i <= n {
                let blocks = (n + 1 - i).min(CHUNK).div_ceil(32);
                if on.t.jsx && on.tags(i, blocks) { on.classify_ts::<true>(i, blocks, s, &mut m) } else { on.classify_ts::<false>(i, blocks, s, &mut m) }
                self.settle(on, i, &m.lines[..blocks + 1]);
                self.more.1 = 0;
                self.more.all::<false>(&m.more[..blocks + 1], i);
                for e in 0..self.more.1 {
                    let i = self.more.get(e);
                    self.sorted.get_unchecked_mut(SORT[at!(on.kinds, i) as usize] as usize & 3).put(i, true);
                }
                i += CHUNK;
            }
            // From here on lanes are searched: they must come to an end.
            on.close();
            if mask(eq(min(s.deepest, b(MAX_DEPTH)), s.deepest)) != !0 || at!(on.dl, n) != 0 {
                return Err(Stop(0, "brackets"));
            }
            self.lists(on)?;
            // Some stand in front of a keyword. The others are few enough to look at one by one.
            let words = &mut self.sorted[WORDS_];
            let count = std::mem::take(&mut words.1);
            for e in 0..count {
                let i = words.get(e);
                let (x, names) = QUICK[at!(on.kinds, i) as usize];
                let quick = (NAMES[at!(on.kinds, i + 1) as usize] & names != 0) & !breaks(on.t, i);
                let old = at!(on.cl, i);
                *on.cl.add(i) = std::hint::select_unpredictable(quick, x, old);
                words.put(i, !quick);
            }
            for e in 0..words.len() {
                let i = words.get(e);
                let x = on.ts_word(i);
                if x != 0 {
                    *on.cl.add(i) = x;
                    self.casts.put(i, x == c::ASOF);
                    if unlikely(at!(on.kinds, i) == k::KwSatisfies) {
                        self.words.push(i as u32);
                    }
                    self.later.put(i, x == c::INFER);
                } else if unlikely(at!(on.kinds, i + 1) == k::KwAs || at!(on.kinds, i + 1) == k::KwSatisfies) {
                    self.words.push(i as u32);
                }
            }
            // From the last to the first: what a `?` finds first is its own.
            for e in (0..self.sorted[ASKS].len()).rev() {
                on.ask(self.sorted[ASKS].get(e), self.delta.as_mut_ptr())?;
            }
            self.lift(on, s);
            on.near.update(|x| Near { depth: 0, ..x });
            for e in 0..self.sorted[RETS].len() {
                let i = self.sorted[RETS].get(e);
                if at!(on.cl, i) != c::COLON {
                    continue;
                }
                let j = on.type_end::<true>(i + 1);
                if j == 0 {
                    return Err(Stop(i, "a type"));
                }
                *on.cl.add(i) = c::RTO;
                on.raise(i, j - 1, s);
                if at!(on.cl, j) == c::ARROW {
                    on.head(i - 1);
                }
            }
            for e in 0..self.casts.len() {
                let i = self.casts.get(e);
                let j = on.type_end::<true>(i + 1);
                if j == 0 {
                    return Err(Stop(i, "a type"));
                }
                // On the same line this would have to be a type list, which may end in front of anything. On the next line it is
                // an operator, whatever may follow.
                if unlikely(at!(on.kinds, j) == k::Lt) && (at!(on.cl, j) == c::REL) != breaks(on.t, j - 1) {
                    return Err(Stop(j, "a type list"));
                }
                // Operators that bind more tightly than `as`, and a `?` that may belong to the type, are for `looks`.
                let tight = matches!(at!(on.kinds, j), k::Question | k::Plus | k::Minus | k::Star | k::StarStar | k::Slash | k::Percent | k::LShift | k::RShift | k::URShift);
                if unlikely(tight) {
                    self.words.push(i as u32);
                }
                on.raise(i, j - 1, s);
            }
            for e in 0..self.arrows.len() {
                let i = self.arrows.get(e);
                // `(a): b =>`, unless the `:` went to a `?`
                let far = 2 * (at!(on.cl.add(i).sub(2), 0) == c::RTO) as usize;
                let close = i - 1 - far;
                if at!(on.cl, close) != c::RP {
                    continue;
                }
                // Behind a return type in parentheses the arrow belongs to what stands before that.
                if at!(on.dl, close).wrapping_add(1) == at!(on.dl.add(close).sub(1), 0) {
                    on.head(close);
                }
            }
            for e in 0..self.later.len() {
                let i = self.later.get(e);
                if unlikely(at!(on.cl, i) == c::INFER) { on.constraint(i, s)? } else { on.word(i) }
            }
            if on.near.get().steps > MOST * n + 4096 { Err(Stop(0, "too many searches")) } else { Ok(()) }
        }
    }

    /// Adds what `delta` says to the depths.
    #[inline(always)]
    unsafe fn lift(&mut self, on: On, s: &mut Run) {
        unsafe {
            let delta = self.delta.as_mut_ptr();
            let (mut run, mut deepest) = (zero(), s.deepest);
            for w in 0..(on.t.n + 1).div_ceil(32) {
                let (p, q) = (on.dl.add(w * 32), delta.add(w * 32));
                let d = add(ld(p), sum(ld(q), &mut run));
                sv(q, zero());
                sv(p, d);
                deepest = max(deepest, d);
            }
            s.deepest = deepest;
        }
    }

    /// Looks at the tokens of a chunk that depend on line breaks and sorts out those that need more.
    ///
    /// Spans and text are read here and there only, and in a long file they have left the near caches, so two short loops
    /// ask for them ahead of time.
    #[inline(always)]
    unsafe fn settle(&mut self, on: On, from: usize, lines: &[u32]) {
        unsafe {
            let On { t, kinds, cl, .. } = on;
            self.lines.1 = 0;
            self.lines.all::<false>(lines, from);
            let list = self.lines.0.as_ptr();
            // The token behind which the line may break: this one or the one in front of it.
            let gap = |e: usize| {
                let i = at!(list, e) as usize;
                t.spans.as_ptr().add(i).wrapping_sub(FRONT[at!(cl, i) as usize & 127] as usize).cast::<u8>().wrapping_add(4)
            };
            if self.tries & 1 == 0 {
                for e in 0..self.lines.1 {
                    _mm_prefetch::<_MM_HINT_T0>(gap(e).cast());
                }
                for e in (from == 0) as usize..self.lines.1 {
                    let end = gap(e).cast::<u32>().read_unaligned();
                    _mm_prefetch::<_MM_HINT_T0>(t.src.as_ptr().wrapping_add(end as usize).cast());
                }
            }
            let (later, arrows) = (self.later.0.as_mut_ptr(), self.arrows.0.as_mut_ptr());
            let (mut more, mut heads) = (self.later.1, self.arrows.1);
            for e in 0..self.lines.1 {
                let i = at!(list, e) as usize;
                let x = at!(cl, i) as usize & 127;
                // Nothing stands in front of the first token; its line break is none.
                let front = FRONT[x] as usize;
                let nl = if unlikely(i == 0) { front == 0 && breaks(t, 0) } else { breaks(t, i - front) };
                let x = BROKEN[x][nl as usize];
                *cl.add(i) = x;
                *later.add(more) = i as u32;
                more += (LATER[x as usize & 127] & LABEL[at!(kinds, i + 1) as usize] != 0) as usize;
                *arrows.add(heads) = i as u32;
                heads += ((x == c::ARROW) & ((at!(cl.add(i).sub(1), 0) == c::RP) | (at!(cl.add(i).sub(2), 0) == c::RTO))) as usize;
            }
            (self.later.1, self.arrows.1) = (more, heads);
        }
    }

    /// Finds the type lists, from the last `<` to the first: lists inside of others are known when their turn comes. Their
    /// brackets are remembered in a register as long as they are near, so that nothing has to be read again that was
    /// just written.
    #[inline(never)]
    unsafe fn lists(&mut self, on: On) -> Result<(), Stop> {
        unsafe {
            let On { t, kinds, cl, dl, .. } = on;
            let all = &mut self.sorted[ANGLES];
            let count = all.1;
            let (found, delta) = (self.found.as_mut_ptr(), self.delta.as_mut_ptr());
            // Pairs so far, and how many of them the lanes know about.
            let (mut pairs, mut known) = (0, 0);
            self.late.clear();
            self.shut.clear();
            let mut shut = 0;
            let mut shuts = [0u32; 64];
            let (mut taken, mut last) = (0u64, t.n);
            for e in (0..count).rev() {
                let i = all.get(e);
                let by = last - i;
                taken = std::hint::select_unpredictable(by < 64, taken << (by & 63), 0);
                last = i;
                let d = at!(dl, i);
                let m = on.odd(i, d, &LIST) as u64 & !taken & !1;
                let mut j = i + m.trailing_zeros() as usize;
                if unlikely(m == 0) {
                    on.write(found, known, pairs, delta);
                    known = pairs;
                    j = on.far(i + 32, d, &LIST);
                }
                let p = at!(kinds.add(i).sub(1), 0);
                // `a.delete < b`
                let pp = at!(kinds.add(i).sub(2), 0);
                let sure = SURE[p as usize] & (pp != k::Dot) & (pp != k::OptionalChain);
                let judge = |j: usize| {
                    let hit = (at!(kinds, j) == k::Gt) & (at!(dl, j) == d) & (j > i + 1);
                    // The `<` could compare what stands in front of it.
                    let follow = FOLLOW[at!(kinds, j + 1) as usize];
                    // Without a `>` token `j` may be the end of file, which has nothing behind it.
                    let at = std::hint::select_unpredictable(hit, j, i);
                    (hit, follow, hit & (sure | (follow & 1 != 0) | (follow == 2) & breaks(t, at)))
                };
                let (hit, mut follow, mut yes) = judge(j);
                let ques = at!(kinds, j) == k::Question;
                if unlikely(whole(!yes & (hit | ques | (p == k::Gt)))) {
                    if ques && on.extends(i, j, d) {
                        on.write(found, known, pairs, delta);
                        known = pairs;
                        j = on.far(i + 1, d, &LIST_IF);
                        let hit;
                        (hit, follow, yes) = judge(j);
                        yes |= hit && t.jsx && angles::in_tag(t, i);
                    } else if hit && t.jsx {
                        yes = angles::in_tag(t, i);
                    }
                    if !yes && p == k::Gt {
                        self.late.push(i as u32);
                    }
                }
                if unlikely(whole(yes & k::WORD_TYPE[p as usize] & (pp != k::Dot))) {
                    self.words.push(i as u32);
                }
                *found.add(pairs) = (i as u32, j as u32);
                pairs += yes as usize;
                taken |= (1 | 1u64.wrapping_shl((j - i) as u32) & ((j - i < 64) as u64).wrapping_neg()) & (yes as u64).wrapping_neg();
                shuts[shut & 63] = j as u32 + 1;
                shut += (yes & (follow == SHUT)) as usize;
                if unlikely(shut == 64) {
                    on.write(found, known, pairs, delta);
                    known = pairs;
                    self.shut.extend(shuts.iter().filter(|&&j| at!(cl, j as usize) != c::GTC));
                    shut = 0;
                }
            }
            on.write(found, known, pairs, delta);
            // Nothing is compared with a type list, nor does a comparison begin with `<`: `<A><B>x`, `a > <B>x`
            for &i in self.late.iter().rev() {
                let i = i as usize;
                let d = at!(dl, i);
                let j = on.far(i + 1, d, &LIST);
                if at!(kinds, j) != k::Gt || at!(dl, j) != d || j == i + 1 {
                    *cl.add(i) = c::BAD;
                    continue;
                }
                *found = (i as u32, j as u32);
                on.write(found, 0, 1, delta);
            }
            if unlikely(shuts[..shut].iter().chain(&self.shut).any(|&j| at!(cl, j as usize) != c::GTC)) {
                return Err(Stop(0, "`>` behind a type list"));
            }
            Ok(())
        }
    }
}
/// Whether a token of kind `x` behind `break` could be a label.
#[inline(always)]
fn label(x: u8) -> bool {
    (x == k::Ident) | (x == k::IdentEscaped) | (x >= k::KwAs) & (x != k::Invalid)
}

impl On<'_> {
    /// Nothing but ends of file behind the last token.
    unsafe fn close(self) {
        unsafe {
            for j in 0..5 {
                sv(self.cl.add(self.t.n + 1 + j * 32), zero());
                sv(self.dl.add(self.t.n + 1 + j * 32), zero());
            }
        }
    }

    /// Whether there are tags among the tokens or next to them.
    #[inline(always)]
    unsafe fn tags(self, from: usize, blocks: usize) -> bool {
        unsafe {
            const { assert!(k::JsxText == 28 && k::JsxTagEnd == 29 && k::JsxLt == 30) };
            let hit = |i: usize| eq(or(ld(self.kinds.add(i)), b(3)), b(31));
            let mut any = hit(from + 32 * blocks - 31);
            for w in 0..blocks {
                any = or(any, eq(or(ld(self.kinds.add(from + 32 * w).sub(1)), b(3)), b(31)));
            }
            mask(any) != 0
        }
    }

    /// `</` and the `/` of tags.
    #[inline(always)]
    unsafe fn jsx(x: V, xb: V, xa: V, v: V) -> V {
        let slash = b(k::Slash);
        let end = and(eq(x, b(k::JsxLt)), eq(xa, slash));
        let v = sel(v, b(c::JCL), end);
        sel(v, b(c::JSL), and(eq(x, slash), or(eq(xb, b(k::JsxLt)), eq(xa, b(k::JsxTagEnd)))))
    }

    /// Classes and depths of a chunk of `blocks` times 32 tokens from token `from` on.
    #[inline(never)]
    unsafe fn classify_js<const JSX: bool>(self, from: usize, blocks: usize, s: &mut Run, lines: &mut [u32; WORDS]) {
        unsafe {
            let On { kinds, cl, dl, .. } = self;
            let (mut run, mut deepest, mut before) = (s.depth, s.deepest, s.before);
            for w in 0..blocks {
                let i = from + 32 * w;
                let x = ld(kinds.add(i));
                let xb = ld(kinds.add(i).sub(1));
                let xa = ld(kinds.add(i + 1));
                let mut v = lut_js(&KCJ, x);
                // Keywords (top bit set) are names behind a dot and as keys. `{default: 1}` may be a switch clause.
                let dot = or(eq(xb, b(k::Dot)), eq(xb, b(k::OptionalChain)));
                let lead = or(eq(xb, b(k::Comma)), andnot(eq(x, b(k::KwDefault)), eq(xb, b(k::LBrace))));
                let name = and(x, or(dot, and(lead, eq(xa, b(k::Colon)))));
                v = sel(v, b(c::ID), name);
                let next = lut_low(&NEXT_JS, sub(xa, b(k::LBrace)));
                v = add(v, and(eq(v, b(c::ID)), next));
                if JSX {
                    v = Self::jsx(x, xb, xa, v);
                }

                // The colon of a key, a label or `default` closes nothing.
                let colon = eq(v, b(c::COLC));
                let (p, pp) = prev12(v, before);
                before = v;
                let key = or(eq(p, b(c::IDC)), or(eq(p, b(c::SN)), eq(p, b(c::NUM))));
                let free = andnot(eq(rect(&LEAD.0, &LEAD.1, pp), zero()), key);
                let mut free = and(colon, or(free, eq(p, b(c::DEFAULT))));
                let odd = mask(and(colon, or(eq(p, b(c::RB)), and(key, eq(pp, b(c::COLC))))));
                if unlikely(odd != 0) {
                    free = Self::colons(kinds, i, free, odd, &mut s.steps);
                }
                v = sel(v, b(c::COLON), free);

                let d = sum(lut_low(&DELTA_JS, v), &mut run);
                deepest = max(deepest, d);
                sv(cl.add(i), v);
                sv(dl.add(i), d);
                let line = sub(v, b(c::RETURN));
                lines[w] = mask(eq(min(line, b(c::FROM - c::RETURN)), line));
            }
            lines[blocks] = 0;
            (s.depth, s.deepest, s.before) = (run, deepest, before);
        }
    }

    /// The same for TypeScript, with real brackets only.
    #[inline(never)]
    unsafe fn classify_ts<const JSX: bool>(self, from: usize, blocks: usize, s: &mut Run, m: &mut Masks) {
        unsafe {
            let On { kinds, cl, dl, .. } = self;
            let (mut run, mut deepest) = (s.depth, s.deepest);
            for w in 0..blocks {
                let i = from + 32 * w;
                let x = ld(kinds.add(i));
                let xb = ld(kinds.add(i).sub(1));
                let xa = ld(kinds.add(i + 1));
                let xaa = ld(kinds.add(i + 2));
                let raw = lut_kind(&KCT, x);
                let mut v = and(raw, b(127));
                // Keywords (top bit set) are names behind a dot and as keys, optional ones included.
                let dot = or(eq(xb, b(k::Dot)), eq(xb, b(k::OptionalChain)));
                let (colon2, ques1) = (eq(xaa, b(k::Colon)), eq(xa, b(k::Question)));
                let key = or(eq(xa, b(k::Colon)), and(ques1, colon2));
                let lead = or(eq(xb, b(k::LBrace)), eq(xb, b(k::Semi)));
                let lead = or(eq(xb, b(k::Comma)), andnot(eq(x, b(k::KwDefault)), lead));
                // Only the top bits count.
                let name = and(x, or(dot, or(and(key, lead), andnot(raw, key))));
                // A word in front of a name is one of TypeScript if the line does not end between them. Others have to wait.
                let word = sub(v, b(c::TYPE));
                let word = eq(min(word, b(c::IMPLS - c::TYPE)), word);
                let quick = andnot(eq(v, b(WORD)), and(word, eq(and(xa, b(!1)), b(k::Ident))));
                v = sel(v, b(c::ID), or(name, andnot(quick, word)));
                let next = lut_low(&NEXT, sub(xa, b(k::LParen)));
                let next = andnot(andnot(colon2, ques1), next);
                v = add(v, and(eq(v, b(c::ID)), next));
                if JSX {
                    v = Self::jsx(x, xb, xa, v);
                }

                let ques = eq(v, b(c::QUES));
                let mark = and(ques, lut_low(&MARK, sub(xa, b(k::LBrace))));
                v = sel(v, b(c::OPT), mark);
                let asks = or(andnot(mark, ques), eq(v, b(c::CASE)));
                // A return type of one name holds its `:` only. If that belongs to a `?`, `ask` takes it back.
                let rets = and(eq(x, b(k::Colon)), eq(xb, b(k::RParen)));
                let ty = and(lut16(&TYPES.0, and(xa, b(15))), lut16(&TYPES.1, and(_mm256_srli_epi16::<4>(xa), b(15))));
                let simple = and(rets, andnot(eq(ty, zero()), lut_low(&ENDS, sub(xaa, b(k::LBrace)))));
                v = sel(v, b(c::RTO), simple);
                let word = andnot(or(name, quick), word);
                m.more[w] = mask(or(or(word, asks), or(andnot(simple, rets), eq(x, b(k::Lt)))));

                let d = sum(lut_low(&DELTA_TS, v), &mut run);
                deepest = max(deepest, d);
                sv(dl.add(i), sub(d, simple));

                // `[name:` and `[name in`
                let square = eq(v, b(c::LB));
                let ident = or(eq(and(xa, b(!16)), b(k::Ident)), eq(max(xa, b(k::KwYield)), xa));
                let named = and(square, ident);
                let more = or(and(colon2, b(c::LBI - c::LB)), and(eq(xaa, b(k::KwIn)), b(c::LBM - c::LB)));
                v = add(v, and(named, more));
                let konst = and(eq(v, b(c::CONST)), eq(xa, b(k::KwEnum)));
                m.more[w] |= mask(konst);
                v = sel(v, b(c::DECL), konst);
                sv(cl.add(i), v);

                let line = sub(v, b(c::RETURN));
                let line = eq(min(line, b(c::FROM - c::RETURN)), line);
                let open = lut_low(&OPEN, sub(xb, b(k::LBrace)));
                m.lines[w] = mask(or(or(or(line, andnot(name, quick)), eq(x, b(k::Bang))), andnot(open, eq(v, b(c::LB)))));
            }
            for m in [&mut m.lines, &mut m.more] {
                m[blocks] = 0;
            }
            (s.depth, s.deepest) = (run, deepest);
        }
    }

    /// `[key]: value` against `a ? [b] : c`, and `case a: label:` against `a ? b ? c : d : e`. Adds the colons that close
    /// nothing to `free`.
    #[cold]
    #[inline(never)]
    unsafe fn colons(kinds: *const u8, i: usize, free: V, mut m: u32, steps: &mut usize) -> V {
        unsafe {
            let mut lane = [0u8; 32];
            sv(lane.as_mut_ptr(), free);
            let nest = |j: usize| {
                let x = at!(kinds, j);
                matches!(x, k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked | k::JsxTagEnd) as i32
                    - (matches!(x, k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked) || x == k::JsxLt && at!(kinds, j + 1) != k::Slash) as i32
            };
            while m != 0 {
                let at = m.trailing_zeros() as usize;
                m &= m - 1;
                let colon = i + at;
                let mut open = 0;
                if *steps > MOST * colon + 4096 {
                    // Enough, the file will be refused.
                    *steps = usize::MAX / 2;
                    break;
                }
                if at!(kinds, colon - 1) == k::RBracket {
                    let mut j = colon - 1;
                    loop {
                        *steps += 1;
                        open += nest(j);
                        if open == 0 || j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if j > 0 && matches!(at!(kinds, j - 1), k::LBrace | k::Comma) {
                        lane[at] = 0xFF;
                    }
                    continue;
                }
                // Does the colon before the name belong to a conditional? Then so does this one.
                let mut pending = 0;
                let mut conditional = false;
                let mut j = colon - 2;
                while j > 0 {
                    j -= 1;
                    *steps += 1;
                    open += nest(j);
                    if open < 0 {
                        break;
                    }
                    if open > 0 {
                        continue;
                    }
                    match at!(kinds, j) {
                        k::Colon => pending += 1,
                        k::Question if pending == 0 => {
                            conditional = true;
                            break;
                        }
                        k::Question => pending -= 1,
                        k::Semi | k::KwCase | k::KwDefault | k::Comma => break,
                        _ => {}
                    }
                }
                if !conditional {
                    lane[at] = 0xFF;
                }
            }
            ld(lane.as_ptr())
        }
    }

    /// Writes the brackets of the lists `from..to` of `found` to the lanes.
    #[inline(always)]
    unsafe fn write(self, found: *const (u32, u32), from: usize, to: usize, delta: *mut u8) {
        unsafe {
            for e in from..to {
                let (i, j) = at!(found, e);
                let (i, j) = (i as usize, j as usize);
                let nl = (i != 0) & breaks(self.t, i - (i != 0) as usize);
                *self.cl.add(i) = c::LT + (c::LTN - c::LT) * nl as u8;
                *self.cl.add(j) = c::GTC;
                *delta.add(i) = 1;
                *delta.add(j) = 255;
            }
        }
    }
    /// A bit for each of the 32 tokens from `i` on that cannot stand in a type list whose `<` stands at depth `d`.
    #[inline(always)]
    unsafe fn odd(self, i: usize, d: u8, fine: &([u8; 16], [u8; 16])) -> u32 {
        unsafe {
            let (x, y) = (ld(self.cl.add(i)), ld(self.dl.add(i)));
            let odd = and(eq(y, b(d)), eq(rect(&fine.0, &fine.1, x), zero()));
            mask(odd) | !mask(eq(max(y, b(d)), y))
        }
    }
    /// The first such token from `i` on; there is one at the end of file at the latest.
    #[inline(never)]
    unsafe fn far(self, i: usize, d: u8, fine: &([u8; 16], [u8; 16])) -> usize {
        unsafe {
            let mut j = i;
            loop {
                let m = self.odd(j, d, fine);
                if m != 0 {
                    return j + m.trailing_zeros() as usize;
                }
                j += 32;
            }
        }
    }
    /// Whether an `extends` stands between tokens `i` and `j` at depth `d`.
    #[inline(never)]
    unsafe fn extends(self, i: usize, j: usize, d: u8) -> bool {
        unsafe { (i..j).any(|j| at!(self.cl, j) == c::EXTENDS && at!(self.dl, j) == d) }
    }
    /// One past the end of the type list that begins at token `i`, by its brackets alone.
    #[inline(never)]
    unsafe fn list_end(self, i: usize) -> usize {
        unsafe {
            let (mut open, mut j) = (0, i);
            loop {
                match at!(self.cl, j) {
                    c::LT | c::LTN | c::LTP => open += 1,
                    c::GTC => open -= 1,
                    _ => {}
                }
                j += 1;
                if open == 0 || j >= self.t.n {
                    return j;
                }
            }
        }
    }
    /// The beginning of the type list that ends with token `i`.
    #[inline(never)]
    unsafe fn list_start(self, i: usize) -> usize {
        unsafe {
            let (mut open, mut j) = (0, i);
            loop {
                match at!(self.cl, j) {
                    c::LT | c::LTN | c::LTP => open -= 1,
                    c::GTC => open += 1,
                    _ => {}
                }
                if open == 0 || j == 0 {
                    return j;
                }
                j -= 1;
            }
        }
    }

    /// Everything from token `from` up to `to` stands in one frame more.
    #[inline(always)]
    unsafe fn raise(self, from: usize, to: usize, s: &mut Run) {
        unsafe {
            static ONES: [u8; 64] = {
                let mut t = [0; 64];
                let mut i = 0;
                while i < 32 {
                    t[i] = 1;
                    i += 1;
                }
                t
            };
            let p = self.dl.add(from);
            let mut i = 0;
            let n = to - from;
            while unlikely(i + 32 < n) {
                let d = add(ld(p.add(i)), b(1));
                s.deepest = max(s.deepest, d);
                sv(p.add(i), d);
                i += 32;
            }
            let d = add(ld(p.add(i)), ld(ONES.as_ptr().add(32 - (n - i))));
            s.deepest = max(s.deepest, d);
            sv(p.add(i), d);
        }
    }

    /// The opener of the bracket that ends at token `i`.
    #[inline(always)]
    unsafe fn open(self, i: usize) -> usize {
        unsafe { opener(self.dl, i, at!(self.dl.add(i).sub(1), 0).wrapping_sub(1)).unwrap_or(0) }
    }
    /// One past the closer of the bracket token `i` opens, `?` included.
    #[inline(always)]
    unsafe fn past(self, i: usize) -> usize {
        unsafe { behind(self.dl, i + 1, at!(self.dl, i).wrapping_sub(1)).min(self.t.n) }
    }
    /// The opener of the bracket around token `i`. The depths must not have changed since the last call. Some programs would take the
    /// square of their length; once the work is too much the answers are wrong, and the scan ends in an error.
    #[inline(never)]
    unsafe fn around(self, i: usize) -> Option<usize> {
        unsafe {
            let d = at!(self.dl.add(i).sub(1), 0);
            let near = self.near.get();
            if d == 0 || near.steps > MOST * self.t.n + 4096 {
                return None;
            }
            let (known, o, last) = (near.depth == d, near.opener as usize, near.last as usize);
            if known && o < i && i <= last {
                return Some(o);
            }
            let mut end = i;
            let o = loop {
                let v = ld(self.dl.add(end).sub(33));
                let m = mask(eq(min(v, b(d - 1)), v));
                if m != 0 {
                    break end.checked_sub(m.leading_zeros() as usize + 1)?;
                }
                end = end.checked_sub(32)?;
                if known && end <= last && last < i {
                    break o;
                }
            };
            self.near.set(Near { depth: d, opener: o as u32, last: i as u32, steps: near.steps + (i - end) / 32 + 1 });
            Some(o)
        }
    }

    /// Finds the `:` of the `?` or `case` at token `i`. Type lists do not show in the depths yet; none of their `:` is left.
    #[inline(always)]
    unsafe fn ask(self, i: usize, delta: *mut u8) -> Result<(), Stop> {
        unsafe {
            let On { kinds, cl, dl, .. } = self;
            if unlikely(matches!(at!(kinds, i + 1), k::LParen | k::Lt | k::Eq)) && self.no_question(i) {
                return Ok(());
            }
            let d = at!(dl, i);
            let mut j = i + 1;
            // How many conditionals inside of this one are open at token `j`.
            let mut open = 0u32;
            loop {
                let (x, y) = (ld(cl.add(j)), ld(dl.add(j)));
                // The `:` of a return type of one name counts as inside of it.
                let hit = or(and(eq(x, b(c::COLON)), eq(y, b(d))), and(eq(x, b(c::RTO)), eq(y, b(d + 1))));
                let hit = or(hit, and(or(eq(x, b(c::QUES)), eq(x, b(c::COLC))), eq(y, b(d))));
                let m = mask(or(hit, above(b(d), y)));
                if m == 0 && j < self.t.n {
                    j += 32;
                    continue;
                }
                j += m.trailing_zeros() as usize;
                if j >= self.t.n || at!(dl, j) < d {
                    return Err(Stop(i, "a ? or case without :"));
                }
                let x = at!(cl, j);
                if x == c::QUES || x == c::COLC || open != 0 {
                    // Those have their `:` already, and all others in there are theirs, too.
                    open = open.wrapping_add((x == c::QUES) as u32).wrapping_sub((x == c::COLC) as u32);
                    if unlikely(open > MAX_DEPTH as u32) {
                        return Err(Stop(i, "a : without a ?, or too many of both"));
                    }
                    j += 1;
                    continue;
                }
                if unlikely(at!(cl.add(j).sub(1), 0) == c::RP) && (self.params(j - 1) || self.returns(i, j)?) {
                    // A return type inside of a conditional: `a ? (b: c): d => e : f`
                    j += 1;
                    continue;
                }
                break;
            }
            *cl.add(j) = c::COLC;
            *dl.add(j) = d;
            *delta.add(i) = 1;
            *delta.add(j) = 255;
            Ok(())
        }
    }
    /// Whether the `:` at `j`, which the `?` at `i` would take, starts the return type of an arrow function although the
    /// parentheses in front of it could be anything: `a ? (b): c => d : e`. The `:` behind the function tells.
    #[inline(always)]
    unsafe fn returns(self, i: usize, j: usize) -> Result<bool, Stop> {
        unsafe {
            let e = self.type_end::<false>(j + 1);
            if likely(e == 0 || at!(self.cl, e) != c::ARROW) || self.called(self.open(j - 1)) { Ok(false) } else { self.behind_function(i, e) }
        }
    }
    #[cold]
    #[inline(never)]
    unsafe fn behind_function(self, i: usize, arrow: usize) -> Result<bool, Stop> {
        unsafe {
            let On { t, cl, dl, .. } = self;
            let d = at!(dl, i);
            let mut j = arrow + 1;
            let spend = |j: usize| self.near.update(|x| Near { steps: x.steps + (j - arrow), ..x });
            // What no expression goes on with. Not every statement ends with a `;`.
            let ends = |j: usize| match at!(cl, j) {
                c::COMMA | c::SEMI | c::VAR | c::IF | c::FOR | c::WHILE | c::DO | c::SWITCH | c::TRY | c::RETURN | c::RET0 | c::THROW => true,
                c::BREAK | c::CONTINUE | c::ELSE | c::CASE | c::DEFAULT | c::EXPORT => true,
                c::CONST => at!(cl.add(j).sub(1), 0) != c::ASOF,
                _ => false,
            };
            // Conditionals in the body of the function, whose `:` are no longer free.
            let mut open = 0;
            loop {
                let deep = at!(dl, j);
                if j >= t.n || deep < d || deep == d && ends(j) {
                    spend(j);
                    // The parentheses of a `case` would be parameters even so, and the `:` be missing.
                    return if at!(cl, i) == c::CASE { Err(Stop(i, "a case or a function")) } else { Ok(false) };
                }
                if matches!(at!(cl, j), c::LT | c::LTN | c::LTP) {
                    j = self.list_end(j);
                    continue;
                }
                if deep == d && matches!(at!(cl, j), c::QUES | c::COLC) {
                    open += if at!(cl, j) == c::QUES { 1 } else { -1 };
                    if open < 0 {
                        spend(j);
                        return Ok(false);
                    }
                } else if open == 0 && (at!(cl, j) == c::COLON && deep == d || at!(cl, j) == c::RTO && deep == d + 1) {
                    // The `:` of a label in the next line is another matter.
                    let label = matches!(at!(cl.add(j).sub(1), 0), c::IDC) && breaks(t, j - 2);
                    spend(j);
                    return if label || at!(cl, i) == c::CASE { Err(Stop(i, "a ? or a function")) } else { Ok(true) };
                }
                j += 1;
            }
        }
    }
    /// `a?(b): c` in a type, a class or an object, `a? = b` in a class, and a method called `case`.
    #[cold]
    #[inline(never)]
    unsafe fn no_question(self, i: usize) -> bool {
        unsafe {
            let On { t, kinds, cl, .. } = self;
            if at!(cl, i) == c::CASE {
                let name = self.around(i).is_some_and(|o| at!(cl, o) == c::LC && at!(cl.add(o).sub(1), 0) != c::RP);
                if name {
                    *cl.add(i) = c::IDP;
                }
                return name;
            }
            if at!(kinds, i + 1) == k::Eq {
                *cl.add(i) = if self.around(i).is_some_and(|o| at!(cl, o) == c::LC) { c::OPT } else { c::BAD };
                return true;
            }
            // Only `[a]?(b)` at the place of a member can be a method, `a = b[c]?(d) : e` is none.
            let name = if at!(kinds.add(i).sub(1), 0) == k::RBracket { self.open(i - 1) } else { i.saturating_sub(1) };
            let p = at!(kinds.add(name).sub(1), 0);
            // `<a>{b?(c):d}</a>`: braces directly inside of an element have no members.
            let element = t.jsx && p == k::LBrace && name > 1 && self.around(name - 1).is_some_and(|o| at!(cl, o) == c::JX);
            let method = name > 0
                && !element
                && t.spans[i - 1].end == t.spans[i].start
                && (matches!(p, k::LBrace | k::Semi | k::Comma | k::RBrace) || modifier(p) || breaks(t, name - 1));
            if method {
                *cl.add(i) = c::OPT;
            }
            method
        }
    }
    /// Whether the parentheses that end at token `close` surely hold parameters: with a type in them, or empty and not
    /// called.
    #[inline(never)]
    unsafe fn params(self, close: usize) -> bool {
        unsafe {
            let On { cl, dl, .. } = self;
            let o = self.open(close);
            let d = at!(dl, o);
            let mut j = o + 1;
            while j < close {
                let hit = and(eq(ld(cl.add(j)), b(c::COLON)), eq(ld(dl.add(j)), b(d)));
                let m = mask(andnot(eq(ld(cl.add(j).sub(1)), b(c::RP)), hit));
                if m != 0 {
                    return j + (m.trailing_zeros() as usize) < close || self.bare(o, close);
                }
                j += 32;
            }
            self.bare(o, close)
        }
    }
    unsafe fn bare(self, o: usize, close: usize) -> bool {
        unsafe { (close == o + 1 || at!(self.cl, o + 1) == c::SPREAD) && !self.called(o) }
    }
    /// Whether what stands in front of the parentheses at `o` is called.
    unsafe fn called(self, o: usize) -> bool {
        unsafe {
            let mut o = o;
            loop {
                let Some(p) = o.checked_sub(1) else { return false };
                if at!(self.cl, p) != c::GTC {
                    let x = at!(self.kinds, p);
                    return (OPERAND[x as usize] || x == k::OptionalChain) && x != k::KwAsync;
                }
                o = self.list_start(p);
            }
        }
    }

    /// Token `close` ends the parameters of an arrow function or function type.
    #[inline(always)]
    unsafe fn head(self, close: usize) {
        unsafe {
            let o = self.open(close);
            if unlikely(at!(self.cl, o) != c::LP) {
                return;
            }
            *self.cl.add(o) = c::LPA;
            if at!(self.cl.add(o).sub(1), 0) == c::GTC {
                *self.cl.add(self.open(o - 1)) = c::LTP;
            }
        }
    }

    /// One past the type that starts at token `i`, 0 if there is none. `LISTS` tells whether lists show in the depths.
    #[inline(always)]
    unsafe fn type_end<const LISTS: bool>(self, i: usize) -> usize {
        unsafe {
            let cl = self.cl;
            // One name and nothing behind it
            if likely((OPERANDS[at!(cl, i) as usize & 127] == o::NAME) & (FOLLOWS[at!(cl, i + 1) as usize & 127] == f::END)) {
                return i + 1;
            }
            self.long_type::<LISTS>(i, false)
        }
    }
    /// The same for any type, up to an `extends` if `short`.
    #[inline(never)]
    unsafe fn long_type<const LISTS: bool>(self, i: usize, short: bool) -> usize {
        // What is open, the innermost in the lowest two bits: the result of a function type, the constraint of an `infer`, which
        // a `?` turns into the condition of a type, or a condition, which needs its `?`.
        const RESULT: u64 = 1;
        const MAYBE: u64 = 2;
        const ASKS: u64 = 3;
        unsafe {
            let On { t, cl, .. } = self;
            let mut j = i;
            let base = if short { MAYBE } else { 0 };
            let mut open = base;
            while j <= t.n && open >> 60 == 0 {
                match OPERANDS[at!(cl, j) as usize & 127] {
                    o::NAME => j += 1,
                    o::PREFIX => {
                        j += 1;
                        continue;
                    }
                    o::BRACKET => j = self.past(j),
                    o::SIGN => j += 2,
                    o::INFER => {
                        j += 2;
                        if at!(cl, j) == c::EXTENDS {
                            j += 1;
                            if open & 3 < MAYBE {
                                open = open << 2 | MAYBE;
                            }
                            continue;
                        }
                    }
                    o::PARAMS => {
                        j = if LISTS { self.past(j) } else { self.list_end(j) };
                        continue;
                    }
                    o::PAREN => {
                        let e = self.past(j);
                        if at!(cl, e) == c::ARROW && self.is_fn_type(j) {
                            j = e + 1;
                            if open & 3 >= MAYBE {
                                open = open << 2 | RESULT;
                            }
                            continue;
                        }
                        j = e;
                    }
                    o::IMPORT => {
                        if at!(cl, j + 1) != c::LP {
                            return 0;
                        }
                        j = self.past(j + 1);
                    }
                    _ => return 0,
                }
                loop {
                    match FOLLOWS[at!(cl, j) as usize & 127] {
                        f::DOT => j += 2,
                        f::BRACKET => j = if LISTS || at!(cl, j) == c::LB { self.past(j) } else { self.list_end(j) },
                        f::MEMBER if !breaks(t, j - 1) => j = self.past(j),
                        f::OPERATOR => {
                            j += 1;
                            break;
                        }
                        f::EXTENDS if !breaks(t, j - 1) => {
                            match open & 3 {
                                ASKS => return 0,
                                MAYBE if open == base => return j,
                                // It was a constraint, and this is the condition behind it.
                                MAYBE => open |= ASKS,
                                _ => open = open << 2 | ASKS,
                            }
                            j += 1;
                            break;
                        }
                        f::QUES if !LISTS => return 0,
                        f::QUES => {
                            let asking = if open & 3 == RESULT { open >> 2 } else { open };
                            if asking == base {
                                return j;
                            }
                            open = asking >> 2;
                            j = self.past(j);
                            break;
                        }
                        _ => {
                            let asking = open & open >> 1 & 0x5555_5555_5555_5555 != 0;
                            return if asking { 0 } else { j };
                        }
                    }
                }
            }
            0
        }
    }
    /// `infer X extends T` at token `i`: opens a frame around `T`, unless the `extends` is that of a conditional type.
    #[cold]
    #[inline(never)]
    unsafe fn constraint(self, i: usize, s: &mut Run) -> Result<(), Stop> {
        unsafe {
            let from = i + 2;
            if at!(self.cl, from) != c::EXTENDS {
                return Ok(());
            }
            let to = self.long_type::<true>(from + 1, true);
            if to == 0 {
                return Err(Stop(from, "a type"));
            }
            if at!(self.kinds, to) == k::Question && !self.unconditional(i)? {
                return Ok(());
            }
            *self.cl.add(from) = c::BOUND;
            // The keys that say what ends where are right as long as no more than seven frames end in front of one token:
            // `a as infer b extends infer c extends infer d ..`
            if at!(self.dl, to - 2) > at!(self.dl, to - 1) + 4 {
                return Err(Stop(i, "too many constraints"));
            }
            self.raise(from, to - 1, s);
            self.near.update(|x| Near { depth: 0, ..x });
            Ok(())
        }
    }
    /// Whether the `infer` at token `i` stands right behind the `extends` of a conditional type or of another `infer`, where
    /// no conditional type can stand: a `?` behind its constraint belongs to the type around it.
    unsafe fn unconditional(self, i: usize) -> Result<bool, Stop> {
        unsafe {
            let On { cl, dl, .. } = self;
            let front = |j: usize| at!(dl.add(j).sub(1), 0);
            let d = front(i);
            let mut j = i;
            while j > 0 {
                j -= 1;
                let x = at!(cl, j);
                if front(j) < d {
                    return Ok(x == c::BOUND);
                }
                if front(j) > d {
                    if x == c::COLC && at!(dl, j) == d {
                        return Ok(false);
                    }
                    continue;
                }
                match x {
                    c::ARROW | c::EQ | c::COLON | c::COMMA | c::SEMI | c::IS => return Ok(false),
                    c::EXTENDS if j > 1 => {
                        // `<T extends infer X extends U ? ..`: is that the constraint of a parameter or a type of its own?
                        let first = matches!(at!(cl.add(j).sub(2), 0), c::LT | c::LTN | c::LTP | c::COMMA | c::MOD | c::IN | c::CONST);
                        let list = self.around(j).is_some_and(|o| matches!(at!(cl, o), c::LT | c::LTN | c::LTP));
                        return if first && list { Err(Stop(i, "a constraint or a condition")) } else { Ok(true) };
                    }
                    _ => {}
                }
            }
            Ok(false)
        }
    }

    /// Whether the parentheses at `p` in a type hold parameters rather than another type.
    unsafe fn is_fn_type(self, p: usize) -> bool {
        unsafe {
            let kinds = self.kinds;
            let x = at!(kinds, p + 1);
            let q = match x {
                k::RParen | k::Ellipsis => return true,
                k::LBrace | k::LBracket => self.past(p + 1),
                _ if IDENT[x as usize] || x == k::KwThis => p + 2,
                _ => return false,
            };
            matches!(at!(kinds, q), k::Colon | k::Comma | k::Question | k::Eq) || at!(kinds, q) == k::RParen && at!(kinds, q + 1) == k::Arrow
        }
    }

    /// The class of a name by what follows it.
    #[inline(always)]
    unsafe fn named(self, i: usize) -> u8 {
        unsafe {
            let n = at!(self.kinds, i + 1);
            let x = n.wrapping_sub(k::LParen) as usize;
            let no = n == k::Question && !(self.t.ts && at!(self.kinds, i + 2) == k::Colon) || n == k::Lt && !self.t.ts;
            if no || x >= 16 { c::ID } else { c::ID + NEXT[x] }
        }
    }

    /// The name behind `break` and `continue` is a label; `async`, `of` and `from` may be names themselves.
    #[inline(always)]
    unsafe fn word(self, i: usize) {
        unsafe {
            let On { t, kinds, cl, .. } = self;
            let (n, n2) = (at!(kinds, i + 1), at!(kinds, i + 2));
            let own = match at!(cl, i) {
                c::OF => {
                    let p = at!(kinds.add(i).sub(1), 0);
                    at!(cl.add(i).sub(1), 0) == c::GTC || matches!(p, k::RBracket | k::RBrace | k::RParen) || IDENT[p as usize] && p != k::KwOf
                }
                c::FROM => matches!(n, k::String | k::StringCooked),
                c::ASYNC => {
                    let p = at!(kinds.add(i).sub(1), 0);
                    let behind = at!(cl, i + 1);
                    let first = || matches!(p, k::LBrace | k::Comma | k::Semi | k::RBrace | k::KwStatic) || modifier(p);
                    !breaks(t, i)
                        && match behind {
                            c::FN | c::LPA | c::SN | c::NUM | c::PRIV => true,
                            // In TSX `async <a>(b) => c` has to be `async <a,>(b) => c`, else TypeScript reads a call.
                            c::LTP => !t.jsx || matches!(at!(kinds, i + 3 + (n2 == k::KwConst) as usize), k::Comma | k::Eq | k::KwExtends),
                            c::LB | c::LBI | c::LBM | c::LBN | c::STAR => first(),
                            c::IDA | c::IDP => true,
                            _ => (n == k::Ident || n == k::IdentEscaped || n >= k::KwBreak) && matches!(n2, k::Arrow | k::LParen | k::Lt),
                        }
                }
                _ => {
                    if label(n) && n2 != k::Arrow && !breaks(t, i) {
                        *cl.add(i + 1) = c::LBL;
                    }
                    return;
                }
            };
            if !own {
                *cl.add(i) = self.named(i);
            }
        }
    }

    /// The class of a word that is more than a name here, or 0.
    #[inline(always)]
    unsafe fn ts_word(self, i: usize) -> u8 {
        unsafe {
            let On { t, kinds, cl, dl, .. } = self;
            let (x, p, pp, n, n2) = (at!(kinds, i), at!(kinds.add(i).sub(1), 0), at!(kinds.add(i).sub(2), 0), at!(kinds, i + 1), at!(kinds, i + 2));
            let same = || !breaks(t, i);
            let glued = || t.spans[i].end == t.spans[i + 1].start;
            let named = n == k::Ident || n == k::IdentEscaped || n >= k::KwBreak && n != k::Invalid;
            let more = named && !matches!(n, k::KwIn | k::KwInstanceof | k::KwOf | k::KwAs | k::KwIs | k::KwSatisfies);
            let ident = IDENT[n as usize];
            // `interface as {}` is a declaration where one may start.
            let default = p == k::KwDefault && !matches!(pp, k::Dot | k::OptionalChain);
            let start = || i == 0 || matches!(p, k::Semi | k::LBrace | k::RBrace | k::KwExport | k::KwDeclare | k::Eof) || default || breaks(t, i - 1);
            // What a modifier can stand in front of.
            let member = || named || STRINGS.contains(&n) || matches!(n, k::LBracket | k::PrivateIdent | k::PrivateIdentEscaped | k::Star | k::LBrace);
            match x {
                // `() => keyof is: a` has a predicate without a type, `a: keyof is` has not.
                k::KwKeyof | k::KwReadonly | k::KwInfer if n == k::KwIs && matches!(p, k::Colon | k::Arrow) => c::BAD,
                // `a: interface as b` is a declaration behind a label, but not in an object. `if (a) type as b` is one, too.
                k::KwInterface | k::KwType | k::KwNamespace | k::KwModule
                    if matches!(p, k::Colon | k::RParen | k::KwElse | k::KwDo) && matches!(n, k::KwAs | k::KwSatisfies) && same() =>
                {
                    // `{ a: type as B }` cannot go on as a declaration. Whether it stands behind a label is for `looks`.
                    let declares = match x {
                        k::KwType => matches!(n2, k::Eq | k::Lt),
                        k::KwInterface => matches!(n2, k::LBrace | k::Lt | k::KwExtends),
                        _ => matches!(n2, k::LBrace | k::Dot),
                    };
                    if p == k::Colon && !declares { 0 } else { c::BAD }
                }
                // `a = const \n enum: b` has two members, `const \n enum b {}` is one declaration, `const enum: b` nothing.
                k::KwConst => if n == k::KwEnum && (!same() || !IDENT[n2 as usize]) { c::BAD } else { 0 },
                k::KwType => {
                    if matches!(n, k::LBrace | k::Star) {
                        return if matches!(p, k::KwImport | k::KwExport) { c::TYPEB } else { 0 };
                    }
                    let from = n == k::KwFrom && matches!(n2, k::String | k::StringCooked);
                    if (ident && (more || start()) || n == k::KwDefault) && !from && same() { c::TYPE } else { 0 }
                }
                k::KwReadonly => {
                    let ok = n != k::Lt && (member() || TYPE_START[n as usize]) && same() && !(matches!(n, k::LBracket | k::LParen | k::LBrace) && glued());
                    if ok { c::READONLY } else { 0 }
                }
                // Behind `export default` it is a declaration in any case, even if its name stands in the next line.
                k::KwInterface => if ident && (more || start()) && same() { c::IFACE } else if default { c::BAD } else { 0 },
                k::KwDeclare | k::KwAbstract => {
                    let ok = member() && (more || !named) && n != k::LBrace && same() && !(n == k::LBracket && glued());
                    // As the first words of a declaration they differ from other modifiers.
                    let first = if x == k::KwAbstract { matches!(n, k::KwClass | k::KwNew) } else { !matches!(n, k::KwDeclare | k::KwNew) };
                    // A type `abstract` with a statement behind it, or one of a constructor?
                    let odd = x == k::KwAbstract && n == k::KwNew && !same();
                    if odd { c::BAD } else if !ok { 0 } else if first { c::DECL } else { c::MOD }
                }
                k::KwPublic | k::KwPrivate | k::KwProtected | k::KwOverride | k::KwAccessor => {
                    if member() && same() && !(n == k::LBracket && glued()) { c::MOD } else { 0 }
                }
                k::KwAs | k::KwSatisfies => {
                    let left = OPERAND[p as usize] || p == k::KwConst && !matches!(n, k::KwOf | k::KwIn) || at!(cl.add(i).sub(1), 0) == c::GTC;
                    if !left || !TYPE_START[n as usize] {
                        return 0;
                    }
                    // Lists of imports and exports have an `as` of their own.
                    if matches!(pp, k::LBrace | k::Comma | k::KwType) && self.around(i).is_some_and(|o| self.is_list(o)) {
                        return 0;
                    }
                    // In front of it a line may end only in a mapped type.
                    if i > 0 && breaks(t, i - 1) && !self.around(i).is_some_and(|o| at!(cl, o) == c::LBM) {
                        return 0;
                    }
                    c::ASOF
                }
                k::KwKeyof => {
                    let ok = TYPE_START[n as usize] && n != k::Lt && p != k::KwFunction && !(n == k::LParen && matches!(p, k::Semi | k::LBrace | k::RBrace));
                    if ok { c::KEYOF } else { 0 }
                }
                k::KwModule if p == k::KwAs && pp == k::KwExport => c::BAD,
                k::KwNamespace | k::KwModule => {
                    if (ident && (more || start()) || x == k::KwModule && matches!(n, k::String | k::StringCooked)) && same() { c::NS } else { 0 }
                }
                k::KwGlobal => {
                    // `case a: global \n {}`, `if (a) global \n {}`: a name with a block behind it looks the same.
                    let unclear = matches!(p, k::RParen | k::KwElse | k::KwDo) || p == k::Colon && breaks(t, i);
                    if n != k::LBrace || default { 0 } else if start() { c::NS } else if unclear { c::BAD } else { 0 }
                }
                k::KwOut => {
                    // `<in out a>`, but `class a { in \n out \n b }`
                    let mut j = i;
                    while j > 0 && matches!(at!(kinds, j - 1), k::KwIn | k::KwConst) {
                        j -= 1;
                    }
                    if ident && more && same() && matches!(at!(kinds.add(j).sub(1), 0), k::Lt | k::Comma) { c::MOD } else { 0 }
                }
                k::KwUnique => if n == k::KwSymbol { c::KEYOF } else { 0 },
                k::KwInfer => if ident && n != k::KwAs && same() { c::INFER } else { 0 },
                k::KwImplements => if ident { c::IMPLS } else { 0 },
                k::KwIs => {
                    let place = (IDENT[p as usize] || p == k::KwThis) && (matches!(pp, k::Colon | k::Arrow) && !(i > 0 && breaks(t, i - 1)) || pp == k::KwAsserts);
                    // `(): keyof is`: a predicate all the same, whose type is missing.
                    let odd = matches!(p, k::KwKeyof | k::KwReadonly | k::KwInfer) && (pp == k::Arrow || i > 2 && at!(kinds, i - 3) == k::RParen);
                    if place && TYPE_START[n as usize] { c::IS } else if place && (odd || pp == k::KwAsserts) { c::BAD } else { 0 }
                }
                k::KwAsserts => {
                    let two = (ident && n != k::KwIs || n == k::KwThis) && same();
                    // `is` belongs to it even where it looks like a label or a key; `a as asserts as` is a predicate, too.
                    let odd = n2 == k::KwIs && !TYPE_START[at!(kinds, i + 3) as usize] || !matches!(p, k::Colon | k::Arrow);
                    if !two { 0 } else if odd { c::BAD } else { c::ASSERTS }
                }
                // `if (a) using as b`, `declare using as {}`
                k::KwUsing if matches!(n, k::KwAs | k::KwSatisfies) && matches!(p, k::Colon | k::RParen | k::KwElse | k::KwDo | k::KwDeclare | k::KwExport) && same() => {
                    c::BAD
                }
                k::KwUsing => {
                    if p == k::KwAwait && pp != k::KwExport && ident && n != k::KwOf && i > 0 && !breaks(t, i - 1) && !breaks(t, i) {
                        *cl.add(i - 1) = c::DECL;
                    }
                    let place = start() && !matches!(p, k::KwExport | k::KwDeclare) || matches!(p, k::LParen | k::Colon | k::KwAwait);
                    if ident && place && same() && (n != k::KwOf || n2 == k::Eq) { c::CONST } else { 0 }
                }
                _ => {
                    let _ = dl;
                    0
                }
            }
        }
    }
    /// Whether the bracket at `o` holds the names of an import or export.
    unsafe fn is_list(self, o: usize) -> bool {
        unsafe {
            let On { kinds, cl, dl, .. } = self;
            let p = at!(kinds.add(o).sub(1), 0);
            at!(cl, o) == c::LC
                && o > 0
                && (matches!(p, k::KwImport | k::KwExport)
                    || at!(cl.add(o).sub(1), 0) == c::TYPEB
                    || p == k::Comma && at!(dl, o) == 1 && o > 2 && matches!(at!(kinds.add(o).sub(3), 0), k::KwImport | k::KwType))
        }
    }
}
