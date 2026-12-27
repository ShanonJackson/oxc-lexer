//! Which `<` opens a type list? The lexer emits the same kind for brackets and comparisons, so this
//! has to be settled before brackets are matched. No context is used: a `<` is a bracket if the tokens
//! behind it read as a list of types up to a `>` that something fitting follows. TypeScript's own rule
//! for expressions is the same, except that it also asks where the `<` stands.
#![allow(non_upper_case_globals)]
use crate::kinds::*;
use crate::tape::Tape;

/// What a token may do inside a type list.
mod a {
    pub const PLAIN: u8 = 0;
    pub const OPEN: u8 = 1;
    pub const CLOSE: u8 = 2;
    pub const LT: u8 = 3;
    pub const GT: u8 = 4;
    pub const EXT: u8 = 5;
    pub const QUES: u8 = 6;
    pub const COLON: u8 = 7;
    /// `;`, only between braces.
    pub const SEMI: u8 = 8;
    /// `+` and `-` before a number, `?`, `readonly` or `]`.
    pub const SIGN: u8 = 9;
    pub const NO: u8 = 10;
}
static ACT: [u8; 256] = {
    let mut t = [a::NO; 256];
    let plain = [
        Ident, IdentEscaped, Number, BigInt, Decimal, Float, Binary, Octal, Hex, String, StringCooked, TemplateNoSub, TemplateNoSubCooked,
        TemplateMiddle, TemplateMiddleCooked, Dot, Ellipsis, Comma, Arrow, Amp, Pipe, Eq, PrivateIdent, At,
        KwConst, KwFalse, KwImport, KwIn, KwNew, KwNull, KwThis, KwTrue, KwTypeof, KwVoid, KwLet, KwStatic, KwAsync, KwAwait, KwOf, KwFrom,
        KwAs, KwYield, KwAccessor, KwUsing, KwWith, KwDelete, KwDefault, KwFunction, KwClass, KwEnum, KwExport, KwReturn, KwTry, KwCatch, KwFor,
        KwIf, KwElse, KwDo, KwWhile, KwVar, KwCase, KwSwitch, KwThrow, KwBreak, KwContinue, KwDebugger, KwFinally, KwInstanceof, KwSuper,
    ];
    let mut i = 0;
    while i < plain.len() {
        t[plain[i] as usize] = a::PLAIN;
        i += 1;
    }
    let mut k = KwAbstract as usize;
    while k <= KwUnknown as usize {
        t[k] = a::PLAIN;
        k += 1;
    }
    t[KwUsing as usize] = a::PLAIN;
    t[LParen as usize] = a::OPEN;
    t[LBracket as usize] = a::OPEN;
    t[LBrace as usize] = a::OPEN;
    t[TemplateHead as usize] = a::OPEN;
    t[TemplateHeadCooked as usize] = a::OPEN;
    t[RParen as usize] = a::CLOSE;
    t[RBracket as usize] = a::CLOSE;
    t[RBrace as usize] = a::CLOSE;
    t[TemplateTail as usize] = a::CLOSE;
    t[TemplateTailCooked as usize] = a::CLOSE;
    t[Lt as usize] = a::LT;
    t[Gt as usize] = a::GT;
    t[KwExtends as usize] = a::EXT;
    t[Question as usize] = a::QUES;
    t[Colon as usize] = a::COLON;
    t[Semi as usize] = a::SEMI;
    t[Plus as usize] = a::SIGN;
    t[Minus as usize] = a::SIGN;
    t
};
/// What cannot stand in a type list outside of all brackets in it, unless `extends` came before.
pub static NEVER: [bool; 256] = {
    let mut t = [true; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = !matches!(ACT[i], a::PLAIN | a::OPEN | a::LT | a::EXT | a::SIGN);
        i += 1;
    }
    t
};
/// Statement keywords are names only behind a dot or before `:`, `?`, `(`: in type members.
const fn reserved(k: u8) -> bool {
    matches!(
        k,
        KwWith | KwDelete | KwDefault | KwFunction | KwClass | KwEnum | KwExport | KwReturn | KwTry | KwCatch | KwFor | KwIf | KwElse | KwDo | KwWhile
            | KwVar | KwCase | KwSwitch | KwThrow | KwBreak | KwContinue | KwDebugger | KwFinally | KwInstanceof | KwSuper
    )
}

/// Whether a token of this kind may stand anywhere in a type list and means nothing for its end.
pub const fn harmless(k: u8) -> bool {
    ACT[k as usize] == a::PLAIN && !reserved(k) && k != Eq
}

/// Whether a token ends an operand, so that `<` behind it could compare.
pub const fn operand(k: u8) -> bool {
    matches!(
        k,
        Ident | IdentEscaped | PrivateIdent | PrivateIdentEscaped | Number | BigInt | Decimal | Float | Binary | Octal | Hex | String | StringCooked | RegExp
            | TemplateNoSub | TemplateNoSubCooked | TemplateTail | TemplateTailCooked | RParen | RBracket | RBrace | KwThis | KwSuper | KwNull | KwTrue
            | KwFalse | PlusPlus | MinusMinus | Bang | Gt
    ) || (k >= KwLet && k <= KwUsing && k != KwAwait)
}

const DEEP: usize = 250;

/// Whether a list that ends before token `f` may be one, given what follows.
fn follower(t: &Tape, f: usize) -> bool {
    match t.kinds[f] {
        LParen | TemplateNoSub | TemplateNoSubCooked | TemplateHead | TemplateHeadCooked => true,
        Gt | Plus | Minus => false,
        // The next member of an interface or the next overload.
        Lt => newline(t, f),
        // Only a type makes sense in front of these: `A<B>[]`, `extends A<B> {`.
        LBrace | LBracket => true,
        KwExtends | KwImplements | KwAs | KwSatisfies | KwIn | KwInstanceof | KwOf | KwIs => true,
        Number | BigInt | Decimal | Float | Binary | Octal | Hex | String | StringCooked | RegExp | Bang | Tilde | PlusPlus | MinusMinus | PrivateIdent | At
        | JsxLt => newline(t, f),
        k if k == Ident || k == IdentEscaped || k >= KwBreak => newline(t, f),
        _ => true,
    }
}
fn newline(t: &Tape, i: usize) -> bool {
    t.src[t.spans[i - 1].end as usize..t.spans[i].start as usize].iter().any(|&c| c == b'\n' || c == b'\r')
}

/// `<Select<Item> options={..}`
pub fn in_tag(t: &Tape, i: usize) -> bool {
    let Some(mut j) = i.checked_sub(1) else { return false };
    while j >= 2 && t.kinds[j - 1] == Dot {
        j -= 2;
    }
    j >= 1 && t.kinds[j - 1] == JsxLt
}

/// The closer of the type list that `<` at `i` opens, or 0. Calls `found` for every list inside
/// and for the list itself.
pub fn list(t: &Tape, i: usize, found: &mut Vec<(u32, u32)>) -> usize {
    let k = t.kinds;
    // Per level the opener and how many `?` may still come (from `extends`) or are waiting for `:`.
    let mut open = [0u32; DEEP];
    let mut ext = [0u8; DEEP];
    let mut ques = [0u8; DEEP];
    let mut d = 0;
    // Level of the `[` of a member's name, where any expression may stand.
    let mut key = DEEP;
    open[0] = i as u32;
    let mut j = i + 1;
    loop {
        let c = k[j];
        match ACT[c as usize] {
            a::PLAIN => {
                if c >= KwBreak && (d < key || key == DEEP) && reserved(c) && k[j - 1] != Dot && !matches!(k[j + 1], Colon | Question | LParen | Lt) {
                    return 0;
                }
                if c == Eq && k[open[d] as usize] != Lt {
                    return 0;
                }
                if c == KwConst || c == KwIn && k[open[d] as usize] == Lt {
                    found.push((j as u32, 0));
                }
            }
            a::OPEN | a::LT => {
                d += 1;
                if d == DEEP {
                    return 0;
                }
                if c == LBracket && k[open[d - 1] as usize] == LBrace && key == DEEP {
                    key = d;
                }
                open[d] = j as u32;
                ext[d] = 0;
                ques[d] = 0;
            }
            a::CLOSE => {
                let o = k[open[d] as usize];
                let fits = match c {
                    RParen => o == LParen,
                    RBracket => o == LBracket,
                    RBrace => o == LBrace,
                    _ => o == TemplateHead || o == TemplateHeadCooked,
                };
                if !fits || d == 0 {
                    return 0;
                }
                if d == key {
                    key = DEEP;
                }
                d -= 1;
            }
            // It compares in there.
            a::GT if key != DEEP && d >= key && k[open[d] as usize] != Lt => {}
            a::GT => {
                if k[open[d] as usize] != Lt || j == open[d] as usize + 1 {
                    return 0;
                }
                found.push((open[d], j as u32));
                if d == 0 {
                    return j;
                }
                d -= 1;
            }
            a::EXT => ext[d] += 1,
            a::QUES => {
                // Directly in a list only a conditional type has one; in tuples, members and
                // parameters it is mostly an optional mark.
                if k[open[d] as usize] == Lt {
                    if ext[d] == 0 {
                        return 0;
                    }
                    ext[d] -= 1;
                    ques[d] += 1;
                }
            }
            a::COLON => {
                if k[open[d] as usize] == Lt {
                    if ques[d] == 0 {
                        return 0;
                    }
                    ques[d] -= 1;
                }
            }
            a::SEMI => {
                if k[open[d] as usize] != LBrace {
                    return 0;
                }
            }
            a::SIGN => {
                if !matches!(k[j + 1], Number | BigInt | Decimal | Float | Binary | Octal | Hex | Question | KwReadonly | RBracket) {
                    return 0;
                }
            }
            _ if d >= key && c != Eof => {}
            _ => return 0,
        }
        j += 1;
    }
}

/// The closer of the type list that starts at `i`, or 0 for a comparison. `after` is the token behind the
/// last list. Pushes (opener, closer) of this list and of all inside; (modifier, 0) for `const` and `in`.
#[inline]
pub fn at(t: &Tape, i: usize, after: usize, found: &mut Vec<(u32, u32)>) -> usize {
    let mark = found.len();
    let c = list(t, i, found);
    if c != 0 && (i == 0 || i == after || !operand(t.kinds[i - 1]) && (i < 2 || !matches!(t.kinds[i - 2], Dot | OptionalChain)) || follower(t, c + 1) || in_tag(t, i)) {
        return c;
    }
    found.truncate(mark);
    0
}

/// All type lists as (opener, closer), unordered within a nest.
pub fn angles(t: &Tape, found: &mut Vec<(u32, u32)>) {
    found.clear();
    let mut i = 0;
    // Nothing is compared with what follows a list: `<A><B>x`.
    let mut after = 0;
    while i < t.n {
        let c = if t.kinds[i] == Lt { at(t, i, after, found) } else { 0 };
        if c != 0 {
            i = c;
            after = c + 1;
        }
        i += 1;
    }
    found.retain(|x| x.1 != 0);
}
