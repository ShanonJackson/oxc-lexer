//! Classes and depths one token at a time: the plain version of `scan`, which the fast one has to equal.
//!
//! What the grammar cannot see is decided here, from the tokens around alone: which `<` opens a list of types, which `?`
//! marks and which asks, which `:` closes a `?`, which `(` belongs to an arrow, where a return type and the type behind
//! `as` end, and which words are more than names.
use crate::angles;
use crate::auto::Stop;
use crate::kinds as k;
use crate::lean::breaks;
use crate::tape::Tape;
use crate::vpa::classes as c;

const fn table<const N: usize>(on: [u8; N]) -> [bool; 256] {
    let mut t = [false; 256];
    let mut i = 0;
    while i < N {
        t[on[i] as usize] = true;
        i += 1;
    }
    t
}
/// Kinds that can stand as an identifier.
pub static IDENT: [bool; 256] = {
    let mut t = table([k::Ident, k::IdentEscaped, k::KwLet, k::KwStatic, k::KwAsync, k::KwAwait, k::KwOf, k::KwFrom, k::KwAs, k::KwYield, k::KwUsing]);
    let mut i = k::KwAbstract as usize;
    while i <= k::KwUnknown as usize {
        t[i] = true;
        i += 1;
    }
    t[k::KwAccessor as usize] = true;
    t
};
/// Kinds a type can begin with.
pub static TYPE_START: [bool; 256] = {
    let mut t = table([
        k::KwVoid, k::KwConst, k::KwNull, k::KwTrue, k::KwFalse, k::KwThis, k::KwTypeof, k::KwNew, k::KwImport, k::LBrace, k::LBracket, k::LParen,
        k::Lt, k::Pipe, k::Amp, k::Minus, k::String, k::StringCooked, k::Number, k::BigInt, k::Decimal, k::Float, k::Binary, k::Octal, k::Hex,
        k::TemplateNoSub, k::TemplateNoSubCooked, k::TemplateHead, k::TemplateHeadCooked,
    ]);
    let mut i = 0;
    while i < 256 {
        t[i] |= IDENT[i];
        i += 1;
    }
    t
};
pub const STRINGS: [u8; 9] = [k::String, k::StringCooked, k::Number, k::BigInt, k::Decimal, k::Float, k::Binary, k::Octal, k::Hex];
/// Kinds that end an operand.
pub static OPERAND: [bool; 256] = {
    let mut t = table([
        k::PrivateIdent, k::PrivateIdentEscaped, k::RegExp, k::TemplateNoSub, k::TemplateNoSubCooked, k::TemplateTail, k::TemplateTailCooked,
        k::RParen, k::RBracket, k::RBrace, k::KwThis, k::KwSuper, k::KwNull, k::KwTrue, k::KwFalse, k::PlusPlus, k::MinusMinus, k::Bang, k::JsxTagEnd,
    ]);
    let mut i = 0;
    while i < 256 {
        t[i] |= IDENT[i];
        i += 1;
    }
    t[k::KwAwait as usize] = false;
    t[k::KwYield as usize] = false;
    i = 0;
    while i < STRINGS.len() {
        t[STRINGS[i] as usize] = true;
        i += 1;
    }
    t
};

/// What a name becomes by the token behind it.
fn next(ts: bool, k1: u8, k2: u8) -> u8 {
    match k1 {
        k::Colon => c::IDC,
        k::Question if ts && k2 == k::Colon => c::IDC,
        k::Arrow => c::IDA,
        k::LParen => c::IDP,
        k::Lt if ts => c::IDP,
        _ => c::ID,
    }
}

pub struct Frame {
    open: usize,
    /// `?` waiting for their `:`.
    ask: Vec<usize>,
    /// Holds a `:` that closes nothing: in parentheses only parameters have one.
    free: bool,
}

pub struct Prep {
    /// Class per token, one behind the last one is `EOF`.
    pub class: Vec<u8>,
    /// Depth behind each token.
    pub depth: Vec<u8>,
    /// Frames that end behind a token without a closer.
    shut: Vec<u8>,
    /// The other end of a bracket; for a `?` its `:`.
    pair: Vec<u32>,
    found: Vec<(u32, u32)>,
}
impl Default for Prep {
    fn default() -> Self {
        Self { class: Vec::new(), depth: Vec::new(), shut: Vec::new(), pair: Vec::new(), found: Vec::new() }
    }
}

impl Prep {
    pub fn run(&mut self, t: &Tape) -> Result<(), Stop> {
        let n = t.n;
        // Two tokens in front, so that neighbours need no care.
        let kind = |i: isize| if i < 0 { k::Semi } else { t.kinds.get(i as usize).copied().unwrap_or(k::Eof) };
        self.class.clear();
        self.class.resize(n + 1, c::EOF);
        self.shut.clear();
        self.shut.resize(n + 1, 0);
        self.pair.clear();
        self.pair.resize(n + 1, 0);
        for i in 0..n {
            self.class[i] = c::KC[t.kinds[i] as usize];
        }
        if t.ts {
            angles::angles(t, &mut self.found);
            for &(o, e) in &self.found {
                self.class[o as usize] = c::LT;
                self.class[e as usize] = c::GTC;
            }
            // Nothing is compared with a type list.
            for i in 1..n {
                if t.kinds[i] == k::Lt && self.class[i] == c::REL && self.class[i - 1] == c::GTC {
                    self.class[i] = c::BAD;
                }
            }
        }
        for i in 0..n {
            self.words(t, i, &kind);
        }
        self.frames(t)?;
        self.arrows(t)?;
        self.depth.clear();
        self.depth.resize(n + 1, 0);
        let mut d = 0i32;
        for i in 0..=n {
            d += c::OPENERS.contains(&self.class[i]) as i32 - c::CLOSERS.contains(&self.class[i]) as i32 - self.shut[i] as i32;
            if !(0..200).contains(&d) {
                return Err(Stop(i, "brackets"));
            }
            self.depth[i] = d as u8;
        }
        if d == 0 { Ok(()) } else { Err(Stop(n, "brackets")) }
    }

    /// Classes that depend on neighbours and line breaks.
    fn words(&mut self, t: &Tape, i: usize, kind: &dyn Fn(isize) -> u8) {
        let j = i as isize;
        let (x, p, pp, n, n2) = (kind(j), kind(j - 1), kind(j - 2), kind(j + 1), kind(j + 2));
        // A line break in front of and behind the token.
        let front = || i > 0 && breaks(t, i);
        let back = || i + 1 < t.n && breaks(t, i + 1);
        let gap = |a: usize, b: usize| t.spans[a].end != t.spans[b].start;
        let named = || next(t.ts, n, n2);
        let dotted = p == k::Dot || p == k::OptionalChain;
        let one = |x: u8, set: &[u8]| set.contains(&x);
        // Keywords are names behind a dot and as keys.
        if x >= k::KwBreak && x != k::Invalid {
            let key = (n == k::Colon || t.ts && n == k::Question && n2 == k::Colon)
                && if one(p, &[k::Comma, k::LBrace, k::Semi]) {
                    x != k::KwDefault || p == k::Comma
                } else {
                    t.ts && !one(x, &[k::KwThis, k::KwNull, k::KwTrue, k::KwFalse, k::KwSuper, k::KwYield, k::KwDefault])
                };
            if dotted || key {
                self.class[i] = named();
                return;
            }
        }
        let class = self.class[i];
        let name_or_key = |x: u8| x == k::Ident || x == k::IdentEscaped || x >= k::KwBreak && x != k::Invalid;
        // What a modifier can stand in front of.
        let member = |x: u8| name_or_key(x) || one(x, &STRINGS) || one(x, &[k::LBracket, k::PrivateIdent, k::PrivateIdentEscaped, k::Star, k::LBrace]);
        self.class[i] = match class {
            c::RETURN if back() => c::RET0,
            c::YIELD if back() => c::YIELD0,
            c::THROW if back() => c::BAD,
            c::ARROW if front() => c::BAD,
            c::INCDEC if front() => c::INC0,
            c::BREAK | c::CONTINUE => class,
            c::ID if one(p, &[k::KwBreak, k::KwContinue]) && !front() && n != k::Arrow => c::LBL,
            c::OF => {
                if self.class[i.saturating_sub(1)] == c::GTC || one(p, &[k::RBracket, k::RBrace, k::RParen]) || IDENT[p as usize] && p != k::KwOf {
                    c::OF
                } else {
                    named()
                }
            }
            c::FROM => if one(n, &[k::String, k::StringCooked]) { c::FROM } else { named() },
            c::ASYNC => {
                let first = one(p, &[k::LBrace, k::Comma, k::Semi, k::RBrace, k::KwStatic]) || modifier(p);
                let own = !back()
                    && match n {
                        k::KwFunction | k::LParen => n == k::KwFunction || true,
                        k::LBracket | k::Star => first,
                        k::Lt => true,
                        _ if name_or_key(n) => n2 == k::Arrow || one(n2, &[k::LParen, k::Lt]),
                        _ => one(n, &STRINGS) || one(n, &[k::PrivateIdent, k::PrivateIdentEscaped]),
                    };
                if own { c::ASYNC } else { named() }
            }
            c::REL | c::GT => class,
            c::QUES => {
                let mark = one(n, &[k::Colon, k::Comma, k::RParen, k::RBracket, k::RBrace, k::Semi, k::Eq]);
                // An optional method: `{ a?(b): c }`
                let method = one(n, &[k::LParen, k::Lt])
                    && i > 0
                    && !gap(i - 1, i)
                    && (one(pp, &[k::LBrace, k::Semi, k::Comma, k::RBrace]) || modifier(pp) || p == k::RBracket || i > 1 && breaks(t, i - 1));
                if t.ts && (mark || method) { c::OPT } else { c::QUES }
            }
            c::JX if n == k::Slash => c::JCL,
            c::MUL if x == k::Slash && (p == k::JsxLt || n == k::JsxTagEnd) => c::JSL,
            c::LB if t.ts && IDENT[n as usize] && n2 == k::Colon => c::LBI,
            c::LB if t.ts && IDENT[n as usize] && n2 == k::KwIn => c::LBM,
            // Behind most of what ends no type nobody needs to know.
            c::LB if t.ts && !(p >= k::LBrace && p <= k::Arrow && !one(p, &[k::RBrace, k::RParen, k::RBracket])) && front() => c::LBN,
            c::LT if front() => c::LTN,
            c::UNOP if x == k::Bang && t.ts && !front() => c::BANG,
            c::AWAIT if p != k::KwExport && n == k::KwUsing && IDENT[n2 as usize] && n2 != k::KwOf && !back() && !breaks(t, i + 2) => c::DECL,
            c::CONST if n == k::KwEnum => c::DECL,
            c::ID if t.ts => {
                let same = !back();
                let start = || i == 0 || one(p, &[k::Semi, k::LBrace, k::RBrace, k::KwExport, k::KwDeclare, k::KwDefault]) || front();
                let more = name_or_key(n) && !one(n, &[k::KwIn, k::KwInstanceof, k::KwOf, k::KwAs, k::KwIs, k::KwSatisfies]);
                match x {
                    k::KwType if one(p, &[k::KwImport, k::KwExport]) && one(n, &[k::LBrace, k::Star]) => c::TYPEB,
                    k::KwType
                        if same && (IDENT[n as usize] && (more || start()) || n == k::KwDefault)
                            && !(n == k::KwFrom && one(n2, &[k::String, k::StringCooked])) => c::TYPE,
                    k::KwUsing
                        if same && IDENT[n as usize] && (start() && !one(p, &[k::KwExport, k::KwDeclare]) || one(p, &[k::LParen, k::Colon, k::KwAwait]))
                            && (n != k::KwOf || n2 == k::Eq) => c::CONST,
                    k::KwInterface if same && IDENT[n as usize] && (more || start()) => c::IFACE,
                    k::KwNamespace | k::KwModule if same && (IDENT[n as usize] && (more || start()) || one(n, &[k::String, k::StringCooked])) => c::NS,
                    k::KwGlobal if n == k::LBrace && p != k::KwDefault && start() => c::NS,
                    k::KwDeclare | k::KwAbstract if same && member(n) && (more || !name_or_key(n)) && !(n == k::LBracket && !gap(i, i + 1)) && n != k::LBrace =>
                    {
                        if x == k::KwAbstract && !one(n, &[k::KwClass, k::KwNew]) || n == k::KwDeclare { c::MOD } else { c::DECL }
                    }
                    k::KwPublic | k::KwPrivate | k::KwProtected | k::KwOverride | k::KwAccessor
                        if same && member(n) && !(n == k::LBracket && !gap(i, i + 1)) => c::MOD,
                    k::KwOut if IDENT[n as usize] && more && one(p, &[k::Lt, k::Comma, k::KwIn, k::KwConst]) => c::MOD,
                    k::KwReadonly if same && n != k::Lt && (member(n) || TYPE_START[n as usize]) && !(one(n, &[k::LBracket, k::LParen, k::LBrace]) && !gap(i, i + 1)) => c::READONLY,
                    k::KwKeyof if TYPE_START[n as usize] && n != k::Lt && p != k::KwFunction && !(n == k::LParen && one(p, &[k::Semi, k::LBrace, k::RBrace])) => c::KEYOF,
                    k::KwUnique if n == k::KwSymbol => c::KEYOF,
                    k::KwInfer if IDENT[n as usize] && same && n != k::KwAs => c::INFER,
                    k::KwImplements if IDENT[n as usize] => c::IMPLS,
                    k::KwIs if (IDENT[p as usize] || p == k::KwThis) && one(pp, &[k::Colon, k::Arrow, k::KwAsserts]) && TYPE_START[n as usize] && !front() => c::IS,
                    k::KwAsserts if one(p, &[k::Colon, k::Arrow]) && (IDENT[n as usize] && n != k::KwIs || n == k::KwThis) && same => c::ASSERTS,
                    k::KwAs | k::KwSatisfies
                        if (OPERAND[p as usize] || p == k::KwConst && !one(n, &[k::KwOf, k::KwIn]) || self.class[i.saturating_sub(1)] == c::GTC)
                            && TYPE_START[n as usize] => c::ASOF,
                    _ => named(),
                }
            }
            c::ID => named(),
            _ => class,
        };
    }

    /// Pairs the brackets, settles `?` and `:`.
    fn frames(&mut self, t: &Tape) -> Result<(), Stop> {
        let mut stack = vec![Frame { open: usize::MAX, ask: Vec::new(), free: false }];
        // Whether the parentheses that closed last hold parameters for sure.
        let mut params = false;
        for i in 0..t.n {
            let x = self.class[i];
            let top = stack.last_mut().unwrap();
            match x {
                c::ASOF => {
                    // Lists of imports and exports have their own `as`; in front of it a line may end only in a mapped type.
                    let o = top.open;
                    let list = o != usize::MAX && self.class[o] == c::LC && o > 0 && {
                        let p = t.kinds[o - 1];
                        matches!(p, k::KwImport | k::KwExport) || self.class[o - 1] == c::TYPEB
                            || p == k::Comma && stack.len() == 2 && o > 2 && matches!(t.kinds[o - 3], k::KwImport | k::KwType)
                    };
                    let mapped = o != usize::MAX && self.class[o] == c::LBM;
                    if list || !mapped && breaks(t, i) {
                        self.class[i] = next(t.ts, t.kinds[i + 1], t.kinds[(i + 2).min(t.n)]);
                    }
                }
                // A method called `case`
                c::CASE if matches!(t.kinds[i + 1], k::LParen | k::Lt) && top.open != usize::MAX && self.class[top.open] == c::LC && self.class[top.open.saturating_sub(1)] != c::RP => {
                    self.class[i] = c::IDP;
                }
                c::QUES => top.ask.push(i),
                // Only a field can be optional and have a value.
                c::OPT if t.kinds[i + 1] == k::Eq && (top.open == usize::MAX || self.class[top.open] != c::LC) => self.class[i] = c::BAD,
                c::COLON => {
                    if i > 0 && self.class[i - 1] == c::RP && params {
                        // A return type inside of a conditional: `a ? (b: c): d => e : f`
                    } else if let Some(q) = top.ask.pop() {
                        self.class[i] = c::COLC;
                        self.pair[q] = i as u32;
                        self.pair[i] = q as u32;
                    } else if top.open != usize::MAX && self.class[top.open] == c::CASE {
                        self.class[i] = c::COLC;
                        self.pair[top.open] = i as u32;
                        self.pair[i] = top.open as u32;
                        stack.pop();
                    } else {
                        // That behind `)` belongs to a function in there.
                        top.free |= self.class[i.saturating_sub(1)] != c::RP;
                    }
                }
                _ if c::OPENERS.contains(&x) => stack.push(Frame { open: i, ask: Vec::new(), free: false }),
                _ if c::CLOSERS.contains(&x) => {
                    let f = stack.pop().unwrap();
                    let fits = f.open != usize::MAX
                        && f.ask.is_empty()
                        && match self.class[f.open] {
                            c::LP => x == c::RP,
                            c::LB | c::LBI | c::LBM | c::LBN => x == c::RB,
                            c::LC => x == c::RC,
                            c::TH => x == c::TT,
                            c::LT | c::LTN => x == c::GTC,
                            c::JX => x == c::JE,
                            _ => false,
                        };
                    if !fits {
                        return Err(Stop(i, "brackets"));
                    }
                    self.pair[f.open] = i as u32;
                    self.pair[i] = f.open as u32;
                    params = f.free || (i == f.open + 1 || self.class[f.open + 1] == c::SPREAD) && !self.called(t, f.open);
                }
                _ => {}
            }
        }
        if stack.len() > 1 || !stack[0].ask.is_empty() { Err(Stop(t.n, "brackets")) } else { Ok(()) }
    }

    /// Whether what stands in front of the parentheses at `o` is called.
    fn called(&self, t: &Tape, o: usize) -> bool {
        let Some(p) = o.checked_sub(1) else { return false };
        if self.class[p] == c::GTC {
            return self.called(t, self.pair[p] as usize);
        }
        (OPERAND[t.kinds[p] as usize] || t.kinds[p] == k::OptionalChain) && t.kinds[p] != k::KwAsync
    }

    /// The parameters of arrow functions and function types, return types and types behind `as`.
    fn arrows(&mut self, t: &Tape) -> Result<(), Stop> {
        for i in 0..t.n {
            let ret = i > 0 && self.class[i] == c::COLON && self.class[i - 1] == c::RP;
            if ret || self.class[i] == c::ASOF {
                let e = self.type_end(t, i + 1).ok_or(Stop(i, "a type"))?;
                self.shut[e - 1] += 1;
                if ret {
                    self.class[i] = c::RTO;
                    if self.class[e] == c::ARROW {
                        self.head(self.pair[i - 1] as usize);
                    }
                }
            }
        }
        for i in 1..t.n {
            if self.class[i - 1] == c::RP && self.class[i] == c::ARROW && self.shut[i - 1] == 0 {
                self.head(self.pair[i - 1] as usize);
            }
        }
        // `async (a)` is a call unless an arrow follows.
        for i in 0..t.n {
            if self.class[i] == c::ASYNC && matches!(self.class[i + 1], c::LP | c::LT) {
                self.class[i] = c::IDP;
            }
        }
        Ok(())
    }
    /// Token `o` opens the parameters of an arrow function or function type.
    fn head(&mut self, o: usize) {
        if self.class[o] != c::LP {
            return;
        }
        self.class[o] = c::LPA;
        if o > 0 && self.class[o - 1] == c::GTC {
            self.class[self.pair[o - 1] as usize] = c::LTP;
        }
    }

    /// Whether the parentheses at `p` in a type hold parameters rather than another type.
    fn is_fn_type(&self, t: &Tape, p: usize) -> bool {
        let x = t.kinds[p + 1];
        let q = match x {
            k::RParen | k::Ellipsis => return true,
            k::LBrace | k::LBracket => self.pair[p + 1] as usize + 1,
            _ if IDENT[x as usize] || x == k::KwThis => p + 2,
            _ => return false,
        };
        matches!(t.kinds[q], k::Colon | k::Comma | k::Question | k::Eq) || t.kinds[q] == k::RParen && t.kinds[q + 1] == k::Arrow
    }

    /// One past the type that starts at token `i`.
    fn type_end(&self, t: &Tape, i: usize) -> Option<usize> {
        let close = |i: usize| self.pair[i] as usize + 1;
        let mut j = i;
        // `extends` that wait for their `?`.
        let mut asks = 0;
        loop {
            // An operand
            match self.class[j] {
                c::BOR | c::BAND | c::KEYOF | c::READONLY | c::NEW | c::DECL | c::TYPEOF | c::ASSERTS => {
                    j += 1;
                    continue;
                }
                c::ADD => j += 2,
                c::INFER => {
                    j += 2;
                    // Its constraint
                    if self.class[j] == c::EXTENDS {
                        j += 1;
                        continue;
                    }
                }
                c::LT | c::LTP | c::LTN => {
                    j = close(j);
                    continue;
                }
                c::LP | c::LPA => {
                    let e = close(j);
                    if self.class[e] == c::ARROW && self.is_fn_type(t, j) {
                        j = e + 1;
                        continue;
                    }
                    j = e;
                }
                c::IMPORT => j = close(j + 1),
                c::LC | c::LB | c::LBI | c::LBM | c::LBN | c::TH => j = close(j),
                c::ID | c::IDC | c::IDA | c::IDP | c::OF | c::THIS | c::LIT | c::SN | c::NUM | c::TPL | c::VOID | c::CONST | c::ASYNC | c::FROM | c::STATIC => j += 1,
                _ => return None,
            }
            // and what may follow it
            loop {
                match self.class[j] {
                    c::DOT => j += 2,
                    c::LT | c::LB | c::LBI | c::LBM if !breaks(t, j) => j = close(j),
                    c::IS | c::BOR | c::BAND => {
                        j += 1;
                        break;
                    }
                    c::EXTENDS if !breaks(t, j) => {
                        asks += 1;
                        j += 1;
                        break;
                    }
                    c::QUES if asks > 0 => {
                        asks -= 1;
                        j = close(j);
                        break;
                    }
                    _ => return if asks == 0 { Some(j) } else { None },
                }
            }
        }
    }
}

/// Words that stand in front of members and parameters.
pub fn modifier(x: u8) -> bool {
    matches!(x, k::KwPublic | k::KwPrivate | k::KwProtected | k::KwReadonly | k::KwOverride | k::KwAbstract | k::KwDeclare | k::KwAccessor | k::KwStatic)
}
