//! Class and depth of every token, 32 at a time. `prep` says the same one token at a time.
//!
//! `classify` finds what neighbours decide and the depth of the real brackets, and collects where more is needed. In
//! JavaScript that is little: tokens that depend on line breaks and the parameters of arrow functions. TypeScript adds
//! frames whose ends only their insides tell: type lists, `? :`, return types, the types behind `as`. Each is found on
//! its own, from the depths as they are by then, and raises the depth of what it holds. Few tokens in a hundred are
//! concerned, and each kind of them is dealt with in a loop of its own, so that branches mostly go one way.
use crate::angles;
use crate::auto::{MAX_DEPTH, Stop, breaks};
use crate::kinds as k;
use crate::prep::{IDENT, OPERAND, TYPE_START, modifier};
use crate::read::{behind, opener};
use crate::simd::*;
use crate::tape::Tape;
use crate::vpa::classes as c;

/// Tokens handled at a time where a pass reads what it wrote: small enough for the first cache, large enough that
/// stores have left the store buffer when they are read again.
const CHUNK: usize = 1024;
const WORDS: usize = CHUNK / 32 + 1;

macro_rules! at { ($p:expr, $i:expr) => { *$p.add($i) }; }

/// A word of TypeScript that may be more than a name; no class outside of this file.
const WORD: u8 = 25;
/// Marks words that are no keys in front of any `:`, such as `this` in `a ? this : b`.
const SELF: u8 = 0x80;

/// Classes of the kinds in JavaScript, where a `:` closes a `?` or a `case` unless its neighbours say otherwise.
static KCJ: [u8; 256] = {
    let mut t = c::KC;
    t[k::Colon as usize] = c::COLC;
    t
};
static KCT: [u8; 256] = {
    let mut t = c::KC;
    let on = [
        k::KwAs, k::KwAbstract, k::KwAccessor, k::KwAsserts, k::KwDeclare, k::KwGlobal, k::KwImplements, k::KwInfer, k::KwInterface, k::KwIs,
        k::KwKeyof, k::KwModule, k::KwNamespace, k::KwOut, k::KwOverride, k::KwPrivate, k::KwProtected, k::KwPublic, k::KwReadonly,
        k::KwSatisfies, k::KwType, k::KwUnique, k::KwUsing,
    ];
    let mut i = 0;
    while i < on.len() {
        t[on[i] as usize] = WORD;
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
    c::EOF, c::RP, c::RB, c::RC, c::TT, c::SEMI, c::COMMA, c::LC, c::ID, c::IDC, c::IDA, c::IDP, c::OF, c::SN, c::THIS, c::LIT, c::TPL, c::PRIV, c::ELSE,
    c::DO, c::FROM, c::REGEX, c::JX, c::JE, c::JSL,
]);
/// Classes that need no second thought between `<` and `>`.
static PLAIN: ([u8; 16], [u8; 16]) = set([
    c::ID, c::IDC, c::IDA, c::IDP, c::SN, c::LIT, c::THIS, c::DOT, c::COMMA, c::BAND, c::BOR, c::ARROW, c::VOID, c::TYPEOF, c::STATIC, c::ASYNC, c::OF, c::FROM, c::TPL,
]);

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
    t
};
static FRONT: [bool; 128] = {
    let mut t = [false; 128];
    let on = [c::ARROW, c::INCDEC, c::UNOP, c::LB, c::LBI, c::LBM];
    let mut i = 0;
    while i < on.len() {
        t[on[i] as usize] = true;
        i += 1;
    }
    t
};

/// What may stand behind a type list whose `<` could compare: 0 for nothing, 1 for anything here, 2 behind a line break.
static FOLLOW: [u8; 256] = {
    let mut t = [1; 256];
    let mut i = k::KwBreak as usize;
    while i < 255 {
        t[i] = 2;
        i += 1;
    }
    let on = [
        k::Lt, k::Number, k::BigInt, k::Decimal, k::Float, k::Binary, k::Octal, k::Hex, k::String, k::StringCooked, k::RegExp, k::Bang, k::Tilde, k::PlusPlus,
        k::MinusMinus, k::PrivateIdent, k::At, k::JsxLt, k::Ident, k::IdentEscaped,
    ];
    i = 0;
    while i < on.len() {
        t[on[i] as usize] = 2;
        i += 1;
    }
    let on = [k::KwExtends, k::KwImplements, k::KwAs, k::KwSatisfies, k::KwIn, k::KwInstanceof, k::KwOf, k::KwIs];
    i = 0;
    while i < on.len() {
        t[on[i] as usize] = 1;
        i += 1;
    }
    t[k::Gt as usize] = 0;
    t[k::Plus as usize] = 0;
    t[k::Minus as usize] = 0;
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
        NAME: ID IDC IDA IDP OF THIS LIT SN TPL VOID CONST ASYNC FROM STATIC;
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
    angles: [u32; WORDS],
    asks: [u32; WORDS],
    rets: [u32; WORDS],
    words: [u32; WORDS],
}
/// What goes on from chunk to chunk.
struct Run {
    depth: V,
    deepest: V,
    before: V,
}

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
    fn clear(&mut self, room: usize) {
        if self.0.len() < room {
            self.0.resize(room, 0);
        }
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
    angles: List,
    asks: List,
    rets: List,
    words: List,
    /// `=>` behind `)`.
    arrows: List,
    casts: List,
    /// `async`, `of`, `from`, and `break` and `continue` in front of a name.
    later: List,
    /// A bit per token: not `PLAIN`.
    stop: Vec<u32>,
    found: Vec<(u32, u32)>,
}

/// The lanes of one file.
#[derive(Clone, Copy)]
struct On<'a> {
    t: &'a Tape<'a>,
    kinds: *const u8,
    cl: *mut u8,
    dl: *mut u8,
}

impl Scan {
    /// Classes to `cl` and depths behind the tokens to `dl`, both with an entry for the end of file. There must be room
    /// for 64 bytes in front of both and for 256 behind.
    pub unsafe fn run(&mut self, t: &Tape, cl: *mut u8, dl: *mut u8) -> Result<(), Stop> {
        unsafe {
            let n = t.n;
            let on = On { t, kinds: t.padded_kinds(), cl, dl };
            *cl.sub(1) = c::SEMI;
            *cl.sub(2) = c::SEMI;
            *dl.sub(1) = 0;
            let room = n + 128;
            for list in [&mut self.arrows, &mut self.later] {
                list.clear(room);
            }
            self.lines.clear(CHUNK + 128);
            let mut s = Run { depth: zero(), deepest: zero(), before: b(c::SEMI) };
            if t.ts {
                for list in [&mut self.angles, &mut self.asks, &mut self.rets, &mut self.words, &mut self.casts] {
                    list.clear(room);
                }
                if self.stop.len() < n / 32 + 8 {
                    self.stop.resize(n / 32 + 8, 0);
                }
                self.typescript(on, &mut s)?;
            } else {
                self.javascript(on, &mut s);
            }
            let open = |&e: &u32| at!(dl, e as usize) != 0;
            if mask(eq(min(s.deepest, b(MAX_DEPTH)), s.deepest)) != !0 || at!(dl, n) != 0 || t.eofs.iter().any(open) {
                return Err(Stop(0, "brackets"));
            }
            for e in 0..self.later.len() {
                on.word(self.later.get(e));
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
                self.settle::<false>(on, i, &lines[..blocks + 1]);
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
            let mut m = Masks { lines: [0; WORDS], angles: [0; WORDS], asks: [0; WORDS], rets: [0; WORDS], words: [0; WORDS] };
            let mut i = 0;
            while i <= n {
                let blocks = (n + 1 - i).min(CHUNK).div_ceil(32);
                let stop = self.stop.as_mut_ptr();
                if on.tags(i, blocks) { on.classify_ts::<true>(i, blocks, s, &mut m, stop) } else { on.classify_ts::<false>(i, blocks, s, &mut m, stop) }
                self.settle::<true>(on, i, &m.lines[..blocks + 1]);
                self.angles.all::<false>(&m.angles[..blocks + 1], i);
                self.asks.all::<true>(&m.asks[..blocks + 1], i);
                self.rets.all::<true>(&m.rets[..blocks + 1], i);
                self.words.all::<true>(&m.words[..blocks + 1], i);
                i += CHUNK;
            }
            for w in 0..4 {
                *self.stop.as_mut_ptr().add(n / 32 + 1 + w) = !0;
            }
            // From here on lanes are searched: they must come to an end.
            on.close();
            if mask(eq(min(s.deepest, b(MAX_DEPTH)), s.deepest)) != !0 || at!(on.dl, n) != 0 {
                return Err(Stop(0, "brackets"));
            }
            self.lists(on);
            for e in 0..self.words.len() {
                let i = self.words.get(e);
                let x = on.ts_word(i);
                if x != 0 {
                    *on.cl.add(i) = x;
                    self.casts.put(i, x == c::ASOF);
                }
            }
            // From the last to the first: what a `?` finds first is its own.
            for e in (0..self.asks.len()).rev() {
                on.ask(self.asks.get(e))?;
            }
            for e in 0..self.rets.len() {
                let i = self.rets.get(e);
                if at!(on.cl, i) != c::COLON {
                    continue;
                }
                let j = on.type_end(i + 1);
                if j == 0 {
                    return Err(Stop(i, "a type"));
                }
                *on.cl.add(i) = c::RTO;
                on.raise(i, j - 1);
                if at!(on.cl, j) == c::ARROW {
                    on.head(i - 1);
                }
            }
            for e in 0..self.casts.len() {
                let i = self.casts.get(e);
                let j = on.type_end(i + 1);
                if j == 0 {
                    return Err(Stop(i, "a type"));
                }
                on.raise(i, j - 1);
            }
            for e in 0..self.arrows.len() {
                let close = self.arrows.get(e) - 1;
                // Behind a return type in parentheses the arrow belongs to what stands before that.
                if at!(on.dl, close).wrapping_add(1) == at!(on.dl.add(close).sub(1), 0) {
                    on.head(close);
                }
            }
            // All that was added is seen here; no step is so large that it could jump over the forbidden depths.
            let mut deepest = zero();
            for w in 0..(n + 1).div_ceil(32) {
                deepest = max(deepest, ld(on.dl.add(w * 32)));
            }
            s.deepest = max(s.deepest, deepest);
            Ok(())
        }
    }

    /// Looks at the tokens of a chunk that depend on line breaks and sorts out those that need more.
    #[inline(always)]
    unsafe fn settle<const TS: bool>(&mut self, on: On, from: usize, lines: &[u32]) {
        unsafe {
            let On { t, kinds, cl, .. } = on;
            self.lines.1 = 0;
            self.lines.all::<false>(lines, from);
            for e in 0..self.lines.len() {
                let i = self.lines.get(e);
                let x = at!(cl, i);
                let front = if TS { FRONT[x as usize & 127] } else { (x == c::ARROW) | (x == c::INCDEC) };
                let nl = breaks(t, i.saturating_sub(front as usize));
                let x = BROKEN[x as usize & 127][nl as usize];
                *cl.add(i) = x;
                self.later.put(i, (x >= c::ASYNC) & (x <= c::FROM) | ((x == c::BREAK) | (x == c::CONTINUE)) & label(at!(kinds, i + 1)));
                self.arrows.put(i, (x == c::ARROW) & (at!(cl.add(i).sub(1), 0) == c::RP));
            }
        }
    }

    /// Finds the type lists.
    #[inline(never)]
    unsafe fn lists(&mut self, on: On) {
        unsafe {
            let On { t, kinds, cl, .. } = on;
            // Nothing is compared with what follows a list: `<A><B>x`.
            let mut after = 0;
            for e in 0..self.angles.len() {
                let i = self.angles.get(e);
                if i < after {
                    // Found with the list around it.
                    continue;
                }
                // Mostly there are but names, dots and commas up to the `>`.
                let next = i + 1;
                let far = self.stop.as_ptr().add(next / 32).cast::<u64>().read_unaligned() >> (next % 32);
                let j = next + far.trailing_zeros() as usize;
                if likely(at!(kinds, j) == k::Gt && j > next && far as u32 != 0) {
                    let sure = !angles::operand(at!(kinds.add(i).sub(1), 0)) | (i == after);
                    let ok = sure
                        || match FOLLOW[at!(kinds, j + 1) as usize] {
                            0 => false,
                            1 => true,
                            _ => breaks(t, j),
                        }
                        || angles::in_tag(t, i);
                    if ok {
                        *cl.add(i) = if i > 0 && breaks(t, i - 1) { c::LTN } else { c::LT };
                        *cl.add(j) = c::GTC;
                        on.raise(i, j);
                        after = j + 1;
                    }
                    continue;
                }
                if far as u32 != 0 && angles::NEVER[at!(kinds, j) as usize] {
                    continue;
                }
                self.found.clear();
                let j = angles::at(t, i, after, &mut self.found);
                if j != 0 {
                    after = j + 1;
                    for &(o, e) in &self.found {
                        if e != 0 {
                            let (o, e) = (o as usize, e as usize);
                            *cl.add(o) = if o > 0 && breaks(t, o - 1) { c::LTN } else { c::LT };
                            *cl.add(e) = c::GTC;
                            on.raise(o, e);
                        }
                    }
                }
            }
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
                let key = or(eq(p, b(c::IDC)), eq(p, b(c::SN)));
                let free = andnot(eq(rect(&LEAD.0, &LEAD.1, pp), zero()), key);
                let mut free = and(colon, or(free, eq(p, b(c::DEFAULT))));
                let odd = mask(and(colon, or(eq(p, b(c::RB)), and(key, eq(pp, b(c::COLC))))));
                if unlikely(odd != 0) {
                    free = Self::colons(kinds, i, free, odd);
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
    unsafe fn classify_ts<const JSX: bool>(self, from: usize, blocks: usize, s: &mut Run, m: &mut Masks, stop: *mut u32) {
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
                let word = andnot(name, eq(v, b(WORD)));
                m.words[w] = mask(word);
                v = sel(v, b(c::ID), or(name, word));
                let next = lut_low(&NEXT, sub(xa, b(k::LParen)));
                let next = andnot(andnot(colon2, ques1), next);
                v = add(v, and(eq(v, b(c::ID)), next));
                if JSX {
                    v = Self::jsx(x, xb, xa, v);
                }

                let ques = eq(v, b(c::QUES));
                let mark = and(ques, or(lut_low(&MARK, sub(xa, b(k::LBrace))), eq(xa, b(k::Eq))));
                v = sel(v, b(c::OPT), mark);
                m.asks[w] = mask(or(andnot(mark, ques), eq(v, b(c::CASE))));
                m.rets[w] = mask(and(eq(x, b(k::Colon)), eq(xb, b(k::RParen))));
                m.angles[w] = mask(eq(x, b(k::Lt)));

                let d = sum(lut_low(&DELTA_TS, v), &mut run);
                deepest = max(deepest, d);
                sv(dl.add(i), d);

                // `[name:` and `[name in`
                let square = eq(v, b(c::LB));
                let ident = or(eq(and(xa, b(!16)), b(k::Ident)), eq(max(xa, b(k::KwYield)), xa));
                let named = and(square, ident);
                let more = or(and(colon2, b(c::LBI - c::LB)), and(eq(xaa, b(k::KwIn)), b(c::LBM - c::LB)));
                v = add(v, and(named, more));
                v = sel(v, b(c::DECL), and(eq(v, b(c::CONST)), eq(xa, b(k::KwEnum))));
                sv(cl.add(i), v);

                *stop.add(i / 32) = mask(eq(rect(&PLAIN.0, &PLAIN.1, v), zero()));
                let line = sub(v, b(c::RETURN));
                let line = eq(min(line, b(c::FROM - c::RETURN)), line);
                let open = lut_low(&OPEN, sub(xb, b(k::LBrace)));
                m.lines[w] = mask(or(or(line, eq(x, b(k::Bang))), andnot(open, eq(v, b(c::LB)))));
            }
            for m in [&mut m.lines, &mut m.angles, &mut m.asks, &mut m.rets, &mut m.words] {
                m[blocks] = 0;
            }
            (s.depth, s.deepest) = (run, deepest);
        }
    }

    /// `[key]: value` against `a ? [b] : c`, and `case a: label:` against `a ? b ? c : d : e`. Adds the colons that close
    /// nothing to `free`.
    #[cold]
    #[inline(never)]
    unsafe fn colons(kinds: *const u8, i: usize, free: V, mut m: u32) -> V {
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
                if at!(kinds, colon - 1) == k::RBracket {
                    let mut j = colon - 1;
                    loop {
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

    /// Everything from token `from` up to `to` stands in one frame more.
    #[inline(always)]
    unsafe fn raise(self, from: usize, to: usize) {
        unsafe {
            let p = self.dl.add(from);
            let n = to - from;
            if likely(n <= 8) {
                let ones = 0x0101_0101_0101_0101u64;
                let x = p.cast::<u64>().read_unaligned();
                p.cast::<u64>().write_unaligned(x.wrapping_add(ones & (!0 >> (64 - 8 * n))));
                return;
            }
            let mut i = 0;
            while i + 32 <= n {
                sv(p.add(i), add(ld(p.add(i)), b(1)));
                i += 32;
            }
            static ONES: [u8; 64] = {
                let mut t = [0; 64];
                let mut i = 0;
                while i < 32 {
                    t[i] = 1;
                    i += 1;
                }
                t
            };
            sv(p.add(i), add(ld(p.add(i)), ld(ONES.as_ptr().add(32 - (n - i)))));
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
    /// The opener of the bracket around token `i`.
    #[inline(always)]
    unsafe fn around(self, i: usize) -> Option<usize> {
        unsafe {
            let d = at!(self.dl.add(i).sub(1), 0);
            if d == 0 { None } else { opener(self.dl, i, d - 1) }
        }
    }

    /// Finds the `:` of the `?` or `case` at token `i`.
    #[inline(always)]
    unsafe fn ask(self, i: usize) -> Result<(), Stop> {
        unsafe {
            let On { kinds, cl, dl, .. } = self;
            if unlikely(matches!(at!(kinds, i + 1), k::LParen | k::Lt)) && self.no_question(i) {
                return Ok(());
            }
            let d = at!(dl, i);
            let mut j = i + 1;
            loop {
                let front = ld(dl.add(j));
                let m = mask(or(and(eq(ld(cl.add(j)), b(c::COLON)), eq(front, b(d))), gt(b(d), front)));
                if m == 0 && j < self.t.n {
                    j += 32;
                    continue;
                }
                j += m.trailing_zeros() as usize;
                if j >= self.t.n || at!(dl, j) != d {
                    return Err(Stop(i, "a ? or case without :"));
                }
                if unlikely(at!(cl.add(j).sub(1), 0) == c::RP) && self.params(j - 1) {
                    // A return type inside of a conditional: `a ? (b: c): d => e : f`
                    j += 1;
                    continue;
                }
                break;
            }
            *cl.add(j) = c::COLC;
            self.raise(i, j);
            Ok(())
        }
    }
    /// `a?(b): c` in a type, a class or an object, and a method called `case`.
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
            let (p, pp) = (at!(kinds.add(i).sub(1), 0), at!(kinds.add(i).sub(2), 0));
            let method = i > 1
                && t.spans[i - 1].end == t.spans[i].start
                && (matches!(pp, k::LBrace | k::Semi | k::Comma | k::RBrace) || modifier(pp) || p == k::RBracket || breaks(t, i - 2));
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
                o = self.open(p);
            }
        }
    }

    /// Token `close` ends the parameters of an arrow function or function type.
    #[inline(always)]
    unsafe fn head(self, close: usize) {
        unsafe {
            let o = self.open(close);
            *self.cl.add(o) = c::LPA;
            if at!(self.cl.add(o).sub(1), 0) == c::GTC {
                *self.cl.add(self.open(o - 1)) = c::LTP;
            }
        }
    }

    /// One past the type that starts at token `i`, 0 if there is none.
    #[inline(always)]
    unsafe fn type_end(self, i: usize) -> usize {
        unsafe {
            let cl = self.cl;
            // One name and nothing behind it
            if likely((OPERANDS[at!(cl, i) as usize & 127] == o::NAME) & (FOLLOWS[at!(cl, i + 1) as usize & 127] == f::END)) {
                return i + 1;
            }
            self.long_type(i)
        }
    }
    #[inline(never)]
    unsafe fn long_type(self, i: usize) -> usize {
        unsafe {
            let On { t, kinds, cl, .. } = self;
            let mut j = i;
            // `extends` that wait for their `?`.
            let mut asks = 0;
            while j <= t.n {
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
                        // Its constraint
                        if at!(cl, j) == c::EXTENDS {
                            j += 1;
                            continue;
                        }
                    }
                    o::PARAMS => {
                        j = self.past(j);
                        continue;
                    }
                    o::PAREN => {
                        let e = self.past(j);
                        if at!(cl, e) == c::ARROW && self.is_fn_type(j) {
                            j = e + 1;
                            continue;
                        }
                        j = e;
                    }
                    o::IMPORT => j = self.past(j + 1),
                    _ => return 0,
                }
                loop {
                    match FOLLOWS[at!(cl, j) as usize & 127] {
                        f::DOT => j += 2,
                        f::BRACKET => j = self.past(j),
                        f::MEMBER if !breaks(t, j - 1) => j = self.past(j),
                        f::OPERATOR => {
                            j += 1;
                            break;
                        }
                        f::EXTENDS if !breaks(t, j - 1) => {
                            asks += 1;
                            j += 1;
                            break;
                        }
                        f::QUES if asks > 0 => {
                            asks -= 1;
                            j = self.past(j);
                            break;
                        }
                        _ => return if asks == 0 { j } else { 0 },
                    }
                }
            }
            let _ = kinds;
            0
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
                            c::FN | c::LPA | c::LTP | c::SN | c::PRIV => true,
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
            // What a modifier can stand in front of.
            let member = || named || crate::prep::STRINGS.contains(&n) || matches!(n, k::LBracket | k::PrivateIdent | k::PrivateIdentEscaped | k::Star | k::LBrace);
            match x {
                k::KwType => {
                    if matches!(n, k::LBrace | k::Star) {
                        return if matches!(p, k::KwImport | k::KwExport) { c::TYPEB } else { 0 };
                    }
                    let from = n == k::KwFrom && matches!(n2, k::String | k::StringCooked);
                    if (ident && more || n == k::KwDefault) && !from && same() { c::TYPE } else { 0 }
                }
                k::KwReadonly => {
                    let ok = n != k::Lt && (member() || TYPE_START[n as usize]) && same() && !(matches!(n, k::LBracket | k::LParen | k::LBrace) && glued());
                    if ok { c::READONLY } else { 0 }
                }
                k::KwInterface => if ident && more && same() { c::IFACE } else { 0 },
                k::KwDeclare | k::KwAbstract => {
                    let ok = member() && (more || !named) && n != k::LBrace && same() && !(n == k::LBracket && glued());
                    if ok { c::DECL } else { 0 }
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
                k::KwNamespace | k::KwModule => {
                    if (ident && more || matches!(n, k::String | k::StringCooked)) && same() { c::NS } else { 0 }
                }
                k::KwGlobal => if n == k::LBrace && matches!(p, k::KwDeclare | k::Semi | k::RBrace | k::LBrace) { c::NS } else { 0 },
                k::KwOut => if ident && more && matches!(p, k::Lt | k::Comma | k::KwIn | k::KwConst) { c::MOD } else { 0 },
                k::KwUnique => if n == k::KwSymbol { c::KEYOF } else { 0 },
                k::KwInfer => if ident && n != k::KwAs && same() { c::INFER } else { 0 },
                k::KwImplements => if ident { c::IMPLS } else { 0 },
                k::KwIs => {
                    let ok = (IDENT[p as usize] || p == k::KwThis) && matches!(pp, k::Colon | k::Arrow | k::KwAsserts) && TYPE_START[n as usize];
                    if ok && !(i > 0 && breaks(t, i - 1)) { c::IS } else { 0 }
                }
                k::KwAsserts => {
                    let ok = matches!(p, k::Colon | k::Arrow) && (ident && n != k::KwIs || n == k::KwThis) && same();
                    if ok { c::ASSERTS } else { 0 }
                }
                k::KwUsing => {
                    if p == k::KwAwait && ident && n != k::KwOf && i > 0 && !breaks(t, i - 1) && !breaks(t, i) {
                        *cl.add(i - 1) = c::DECL;
                    }
                    if ident && more && same() { c::CONST } else { 0 }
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
