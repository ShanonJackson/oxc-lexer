//! Contextual keywords: which of them mean something where they stand, by what stands around them. The rules of `../vt.rs`.
use super::auto::{close, Lanes, at, breaks, put};
use super::classes::*;
use crate::angles::operand;
use crate::kinds as k;
use crate::simd::unlikely;
use crate::tape::Tape;

pub(super) const fn nameish(x: u8) -> bool {
    x == k::Ident || x == k::IdentEscaped || x >= k::KwLet && x <= k::KwUsing || x >= k::KwAbstract && x <= k::KwUnknown
}
const fn number(x: u8) -> bool {
    matches!(x, k::Number | k::BigInt | k::Decimal | k::Float | k::Binary | k::Octal | k::Hex)
}
const fn string(x: u8) -> bool {
    matches!(x, k::String | k::StringCooked)
}
/// Whether a token can start a type.
const fn type_start(x: u8) -> bool {
    nameish(x)
        || number(x)
        || string(x)
        || matches!(
            x,
            k::KwVoid | k::KwConst | k::KwNull | k::KwTrue | k::KwFalse | k::KwThis | k::KwTypeof | k::KwNew | k::KwImport | k::LBrace | k::LBracket
                | k::LParen | k::Lt | k::Pipe | k::Amp | k::Minus | k::TemplateNoSub | k::TemplateNoSubCooked | k::TemplateHead | k::TemplateHeadCooked
        )
}
/// Whether a token can be the name of a member, or start one behind a modifier.
const fn member_name(x: u8) -> bool {
    matches!(x, k::Ident | k::IdentEscaped | k::PrivateIdent | k::PrivateIdentEscaped | k::LBracket | k::Star)
        || number(x)
        || string(x)
        || x >= 128 && !matches!(x, k::KwIn | k::KwInstanceof | k::KwExtends | k::KwOf)
}
/// The class of a name in front of a token of kind `n`.
pub(super) const fn name(n: u8) -> u8 {
    match n {
        k::Colon => IDC,
        k::Arrow => IDA,
        k::LParen | k::Lt => IDP,
        _ => ID,
    }
}

// Groups of words that are settled in the same way. Their number is the class until then, on top of `LOOK`.
const MODIFIER: u8 = 0;
const READONLY: u8 = 1;
const TYPE: u8 = 2;
const INTERFACE: u8 = 3;
const NAMESPACE: u8 = 4;
const KEYOF: u8 = 5;
const INFERS: u8 = 6;
const IMPLEMENTS: u8 = 7;
const LET: u8 = 8;
const OTHER: u8 = 9;
pub const GROUPS: [(u8, u8); 25] = [
    (k::KwPublic, MODIFIER),
    (k::KwPrivate, MODIFIER),
    (k::KwProtected, MODIFIER),
    (k::KwOverride, MODIFIER),
    (k::KwDeclare, MODIFIER),
    (k::KwAccessor, MODIFIER),
    (k::KwAbstract, MODIFIER),
    (k::KwReadonly, READONLY),
    (k::KwType, TYPE),
    (k::KwInterface, INTERFACE),
    (k::KwNamespace, NAMESPACE),
    (k::KwModule, NAMESPACE),
    (k::KwKeyof, KEYOF),
    (k::KwInfer, INFERS),
    (k::KwImplements, IMPLEMENTS),
    (k::KwLet, LET),
    (k::KwOut, OTHER),
    (k::KwUsing, OTHER),
    (k::KwEnum, OTHER),
    (k::KwAsserts, OTHER),
    (k::KwUnique, OTHER),
    (k::KwGlobal, OTHER),
    (k::KwAs, OTHER),
    (k::KwSatisfies, OTHER),
    (k::KwIs, OTHER),
];

/// Sorts of tokens behind a word.
mod next {
    pub const NONE: u8 = 0;
    /// A name that is no operator
    pub const NAME: u8 = 1;
    pub const RESERVED: u8 = 2;
    /// Words that are operators between operands, or `from`; `new`, `default` and templates
    pub const ODD: u8 = 3;
    pub const STRING: u8 = 4;
    pub const NUMBER: u8 = 5;
    pub const SQUARE: u8 = 6;
    pub const BRACE: u8 = 7;
    pub const PAREN: u8 = 8;
    pub const STAR: u8 = 9;
    pub const LESS: u8 = 10;
}
/// By kind: the sort, and 16 for `import` and `export`.
static SORT: [u8; 256] = {
    let mut t = [next::NONE; 256];
    let mut i = 0;
    while i < 256 {
        let x = i as u8;
        t[i] = match x {
            k::KwOf | k::KwFrom | k::KwAs | k::KwIs | k::KwSatisfies | k::KwIn | k::KwInstanceof | k::KwExtends | k::KwNew | k::KwDefault => next::ODD,
            // `readonly `a${b}`[]`
            k::TemplateHead | k::TemplateHeadCooked | k::TemplateNoSub | k::TemplateNoSubCooked => next::ODD,
            k::String | k::StringCooked => next::STRING,
            k::PrivateIdent | k::PrivateIdentEscaped => next::NUMBER,
            k::LBracket => next::SQUARE,
            k::LBrace => next::BRACE,
            k::LParen => next::PAREN,
            k::Star => next::STAR,
            k::Lt => next::LESS,
            _ if nameish(x) => next::NAME,
            _ if number(x) => next::NUMBER,
            _ if x >= k::KwBreak && x <= k::KwYield => next::RESERVED,
            _ => next::NONE,
        };
        i += 1;
    }
    t[k::KwImport as usize] |= 16;
    t[k::KwExport as usize] |= 16;
    t
};
/// Left to `resolve`.
const SLOW: u8 = LOOK;
/// The class of a word by its group and the sort of the token behind it; 256 if a line break in between makes it a name.
static TABLE: [u16; 256] = {
    use next::*;
    let mut t = [ID as u16; 256];
    let mut g = 0;
    while g < 16 {
        t[g * 16 + PAREN as usize] = IDP as u16;
        t[g * 16 + LESS as usize] = IDP as u16;
        t[g * 16 + ODD as usize] = SLOW as u16;
        g += 1;
    }
    macro_rules! m { ($g:ident $c:expr, $line:literal: $($n:ident)+) => { $(t[$g as usize * 16 + $n as usize] = $c as u16 + $line * 256;)+ } }
    m!(MODIFIER MOD, 1: NAME RESERVED STRING NUMBER STAR);
    // `private [a]: b`, `private[]`
    m!(MODIFIER SLOW, 0: SQUARE);
    m!(READONLY MOD, 1: NAME RESERVED STRING NUMBER SQUARE STAR);
    m!(READONLY SLOW, 0: PAREN);
    m!(READONLY MOD, 0: BRACE);
    m!(TYPE DTYPE, 1: NAME STRING);
    m!(TYPE TONLY, 0: BRACE);
    m!(TYPE SLOW, 0: STAR);
    m!(INTERFACE DIFACE, 1: NAME);
    m!(NAMESPACE DNS, 1: NAME STRING);
    m!(KEYOF TOPW, 0: NAME RESERVED SQUARE BRACE PAREN);
    m!(KEYOF SLOW, 0: NONE STRING NUMBER LESS);
    m!(INFERS INFER, 0: NAME);
    m!(INFERS SLOW, 0: NONE);
    m!(IMPLEMENTS IMPL, 0: NAME);
    m!(LET VAR, 1: NAME);
    m!(LET VAR, 0: SQUARE BRACE);
    m!(OTHER SLOW, 0: NONE NAME RESERVED STRING NUMBER SQUARE BRACE PAREN STAR LESS);
    t
};

/// Class of the contextual word `i` of the group `group`, or `LOOK` if that takes `resolve`.
#[inline(always)]
pub(super) unsafe fn quick(l: &Lanes, t: &Tape, i: usize, group: u8) -> u8 {
    unsafe {
        let e = TABLE[((group & 15) * 16 + (SORT[at!(l.k, i + 1) as usize] & 15)) as usize];
        // Behind `import` and `export` nothing else is meant, whatever follows on the next line. Except for modifiers: those
        // two may be names of members.
        let module = SORT[*l.k.add(i).sub(1) as usize] >= 16;
        let c = e as u8;
        if unlikely(!close(t, i) & (e >= 256)) && (!module || group & 15 <= READONLY) && breaks(t, i) {
            // Except for `readonly` in front of a type, `let` and `export default interface`.
            let slow = group & 15 == READONLY || group & 15 == LET || *l.k.add(i).sub(1) == k::KwDefault;
            return if slow { LOOK } else { ID };
        }
        std::hint::select_unpredictable((c == TONLY) & !module, ID, c)
    }
}

/// Class of the contextual word `i`. May settle the words next to it.
#[inline(always)]
pub(super) unsafe fn resolve(l: &Lanes, t: &Tape, i: usize) -> u8 {
    unsafe {
        let at = |j: usize| at!(l.k, j);
        let back = |j: usize| *l.k.add(i).sub(j);
        // Whether a line ends in front of token `j`.
        let newline = |j: usize| j == 0 || breaks(t, j - 1);
        let kind = at(i);
        let (p, n) = (back(1), at(i + 1));
        let plain = name(n);
        // Statements start behind these or on a new line.
        let stmt = || matches!(p, k::Semi | k::LBrace | k::RBrace | k::KwExport | k::KwDeclare | k::KwDefault) || newline(i);
        let modifier = |yes: bool| {
            // `readonly in: T`
            let odd = matches!(n, k::KwIn | k::KwInstanceof | k::KwExtends | k::KwOf)
                && matches!(at(i + 2), k::Colon | k::Question | k::LParen | k::Eq | k::Semi | k::Lt | k::Bang);
            if !yes && (!odd || newline(i + 1)) {
                return plain;
            }
            // `readonly delete: T`, but `declare class`, `abstract new () => T`
            if n >= k::KwBreak && n <= k::KwYield && !matches!(kind, k::KwDeclare | k::KwAbstract) {
                put!(l.c, i + 1, name(at(i + 2)));
            }
            MOD
        };
        match kind {
            k::KwEnum => {
                if !nameish(n) {
                    return plain;
                }
                if p == k::KwConst {
                    put!(l.c, i - 1, MOD);
                }
                DENUM
            }
            k::KwAs | k::KwSatisfies => {
                if kind == k::KwAs {
                    if p == k::Star && (nameish(n) || n >= k::KwBreak || string(n)) {
                        // `import * as a`, `export * as a`
                        let typed = back(2) == k::KwType;
                        if !matches!(back(2 + typed as usize), k::KwImport | k::KwExport | k::Comma) {
                            return plain;
                        }
                        return renamed(l, i, false);
                    }
                    if p == k::KwExport && n == k::KwNamespace {
                        return AS;
                    }
                    if matches!(at(i + 2), k::Comma | k::RBrace) && matches!(back(2), k::LBrace | k::Comma | k::KwType) && specifiers(l, i) {
                        return renamed(l, i, true);
                    }
                }
                let before = operand(p) || p == k::JsxTagEnd || p == k::KwConst && at(i - 2) == k::KwAs || p == k::KwVoid;
                if !(before && type_start(n)) {
                    return plain;
                }
                // `a as keyof as`: a type of this name. `a as string<b>`: a comparison.
                let basic = matches!(
                    n,
                    k::KwString | k::KwNumber | k::KwBoolean | k::KwBigInt | k::KwSymbol | k::KwObject | k::KwAny | k::KwUnknown | k::KwNever | k::KwUndefined | k::KwIntrinsic
                );
                if matches!(p, k::KwKeyof | k::KwReadonly | k::KwInfer) || at(i + 2) == k::Lt && basic {
                    return BAD;
                }
                // On a new line only `[K in T as U]` goes on.
                if newline(i) && !mapped_key(l, i) {
                    return plain;
                }
                if n == k::KwConst {
                    put!(l.c, i + 1, ID);
                }
                ASTYPE
            }
            // `if (a) let` and a name on the next line
            k::KwLet if newline(i + 1) && matches!(p, k::RParen | k::Colon | k::KwElse | k::KwDo) => BAD,
            k::KwLet => if nameish(n) { VAR } else { plain },
            k::KwUsing => {
                // `using a = b`, `await using a = b`, `for (using a of b)`
                let yes = nameish(n)
                    && n != k::KwOf
                    && (p == k::KwAwait || p == k::LParen && matches!(at(i - 2), k::KwFor | k::KwAwait) || stmt())
                    && !newline(i + 1);
                if yes && p == k::KwAwait {
                    put!(l.c, i - 1, MOD);
                }
                if yes { VAR } else { plain }
            }
            k::KwType => {
                let m = at(i + 2);
                let named = nameish(n) || string(n) || n == k::KwDefault;
                match p {
                    k::KwImport => {
                        let only = matches!(n, k::LBrace | k::Star) || nameish(n) && (n != k::KwFrom || matches!(m, k::KwFrom | k::Eq));
                        return if only { TONLY } else { plain };
                    }
                    k::KwExport if matches!(n, k::LBrace | k::Star) => return TONLY,
                    // `import { type a, type as as b }`
                    k::LBrace | k::Comma if named || n == k::KwAs => {
                        let only = match n {
                            k::KwAs if m == k::KwAs => !matches!(at(i + 3), k::Comma | k::RBrace),
                            k::KwAs => matches!(m, k::Comma | k::RBrace),
                            _ => matches!(m, k::Comma | k::RBrace | k::KwAs),
                        };
                        if only {
                            if n == k::KwAs || n >= k::KwBreak && n <= k::KwYield {
                                put!(l.c, i + 1, ID);
                            }
                            return TONLY;
                        }
                    }
                    _ => {}
                }
                if nameish(n) && matches!(m, k::Eq | k::Lt) && stmt() && (!newline(i + 1) || p == k::KwExport) { DTYPE } else { plain }
            }
            k::KwInterface => {
                let line = !newline(i + 1) || matches!(p, k::KwExport | k::KwDefault);
                // `case a: interface as {}`, `{ a: interface as {} }`
                if p == k::Colon && matches!(n, k::KwAs | k::KwSatisfies) {
                    return BAD;
                }
                if nameish(n) && matches!(at(i + 2), k::LBrace | k::Lt | k::KwExtends) && stmt() && line { DIFACE } else { plain }
            }
            k::KwNamespace | k::KwModule if p == k::Colon && matches!(n, k::KwAs | k::KwSatisfies) => BAD,
            k::KwNamespace | k::KwModule => {
                let global = p == k::KwAs && back(2) == k::KwExport;
                let yes = (nameish(n) && matches!(at(i + 2), k::LBrace | k::Dot) || string(n)) && stmt() && !newline(i + 1);
                if yes || global { DNS } else { plain }
            }
            k::KwGlobal if n == k::LBrace => if stmt() { DNS } else { BAD },
            k::KwReadonly => {
                let m = at(i + 2);
                match p {
                    k::Colon | k::Pipe | k::Amp | k::Arrow | k::Eq | k::KwExtends | k::KwAs | k::KwSatisfies | k::KwIs | k::Ellipsis | k::Question
                    | k::KwKeyof | k::KwIn => TOPW,
                    k::TemplateHead | k::TemplateHeadCooked | k::TemplateMiddle | k::TemplateMiddleCooked => {
                        if type_start(n) { TOPW } else { plain }
                    }
                    k::LParen | k::Comma | k::LBracket | k::Lt | k::KwReadonly if newline(i + 1) => BAD,
                    k::LParen | k::Comma | k::LBracket | k::Lt | k::KwReadonly => {
                        // A parameter property or the operator on array types
                        if nameish(n) && matches!(m, k::Colon | k::Question | k::Eq | k::Comma | k::RParen) {
                            MOD
                        } else if type_start(n) {
                            TOPW
                        } else {
                            plain
                        }
                    }
                    _ => modifier(member_name(n) && !newline(i + 1)),
                }
            }
            k::KwDeclare | k::KwAbstract | k::KwPublic | k::KwPrivate | k::KwProtected | k::KwOverride | k::KwAccessor => {
                if kind == k::KwAbstract && n == k::KwNew {
                    // `abstract new () => T`: a class that means something else only in front of a name, `{` or `*`
                    return TONLY;
                }
                // A type of this name
                let ty = matches!(
                    p,
                    k::TemplateHead | k::TemplateMiddle | k::TemplateHeadCooked | k::TemplateMiddleCooked | k::Ellipsis | k::Colon | k::Pipe | k::Amp | k::Arrow | k::Eq
                        | k::Question | k::Lt | k::LBracket | k::KwExtends | k::KwAs | k::KwSatisfies | k::KwIs | k::KwKeyof | k::KwReadonly
                );
                if ty {
                    return plain;
                }
                if n == k::LBracket {
                    if at(i + 2) == k::RBracket || p == k::LParen {
                        return plain;
                    }
                    // `[a, declare[b]]`, `{ a: b, declare [c]: d }`
                    if matches!(p, k::Comma | k::KwIn) {
                        return BAD;
                    }
                }
                modifier(member_name(n) && !(n == k::KwAs && type_start(at(i + 2))) && !newline(i + 1))
            }
            k::KwOut => modifier(nameish(n) && !matches!(n, k::KwAs | k::KwSatisfies) && matches!(p, k::Lt | k::Comma | k::KwIn) && !newline(i + 1)),
            k::KwKeyof | k::KwUnique => {
                let yes = if kind == k::KwKeyof { type_start(n) } else { nameish(n) || matches!(n, k::LParen | k::KwTypeof | k::KwThis | k::KwImport | k::LBrace | k::LBracket) };
                let before = matches!(
                    p,
                    k::Eq | k::Colon | k::Pipe | k::Amp | k::Lt | k::LParen | k::LBracket | k::Comma | k::Question | k::Arrow | k::KwExtends | k::KwIn | k::KwAs
                        | k::KwSatisfies | k::KwIs | k::KwReadonly | k::KwKeyof | k::KwUnique | k::Ellipsis | k::TemplateHead | k::TemplateHeadCooked
                        | k::TemplateMiddle | k::TemplateMiddleCooked
                );
                // `keyof` cannot be the name of a type; `unique` cannot stand in front of a literal.
                let never = if kind == k::KwKeyof { !matches!(n, k::Colon | k::Question | k::KwIn) } else { type_start(n) && !matches!(n, k::Lt | k::Pipe | k::Amp | k::Minus) || n == k::Gt };
                if !before { plain } else if yes { TOPW } else if never { BAD } else { plain }
            }
            // `a<infer>(b)`: no type list for oxc
            k::KwInfer if matches!(n, k::KwIs | k::Gt) => BAD,
            k::KwInfer => {
                // `import { infer as a }`
                if !nameish(n) || n == k::KwAs {
                    return plain;
                }
                put!(l.c, i + 1, ID);
                INFER
            }
            k::KwAsserts => {
                let yes = (nameish(n) && n != k::KwIs || n == k::KwThis) && matches!(p, k::Colon | k::Arrow) && !newline(i + 1);
                let other = matches!(p, k::KwAs | k::KwSatisfies) && nameish(n) && !newline(i + 1);
                if yes { ASSERTS } else if other { BAD } else { plain }
            }
            k::KwIs => {
                let yes = (nameish(p) || p == k::KwThis) && matches!(at(i - 2), k::Colon | k::Arrow | k::KwAsserts) && type_start(n) && (!newline(i) || at(i - 2) == k::KwAsserts);
                if yes && p != k::KwThis {
                    put!(l.c, i - 1, IDIS);
                }
                if yes { IS } else { plain }
            }
            k::KwImplements => if nameish(n) && (operand(p) || p == k::KwClass) { IMPL } else { plain },
            _ => plain,
        }
    }
}

/// `as` between two names of an import or export, the first of which may be missing.
unsafe fn renamed(l: &Lanes, i: usize, old: bool) -> u8 {
    unsafe {
        if old {
            put!(l.c, i - 1, IDAS);
        }
        if !string(at!(l.k, i + 1)) {
            put!(l.c, i + 1, ID);
        }
        AS
    }
}

/// Whether `as` at `i` stands in the braces of an import or export.
unsafe fn specifiers(l: &Lanes, i: usize) -> bool {
    unsafe {
        let mut j = i;
        loop {
            j -= 1;
            let c = at!(l.k, j);
            if c == k::LBrace {
                break;
            }
            if j == 0 || !(nameish(c) || string(c) || c >= k::KwBreak || c == k::Comma) {
                return false;
            }
        }
        let mut p = *l.k.add(j).sub(1);
        if p == k::KwType {
            p = *l.k.add(j).sub(2);
        }
        matches!(p, k::KwImport | k::KwExport) || p == k::Comma && matches!(*l.k.add(j).sub(3), k::KwImport | k::KwType)
    }
}

/// Whether token `i` stands in the brackets of `[K in T as U]`.
#[cold]
unsafe fn mapped_key(l: &Lanes, i: usize) -> bool {
    unsafe {
        let (mut j, mut inner) = (i, 0);
        while j > 0 {
            j -= 1;
            match at!(l.k, j) {
                k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked => inner += 1,
                c @ (k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked) => {
                    if inner == 0 {
                        return c == k::LBracket && at!(l.k, j + 2) == k::KwIn;
                    }
                    inner -= 1;
                }
                k::Semi if inner == 0 => return false,
                _ => {}
            }
        }
        false
    }
}
