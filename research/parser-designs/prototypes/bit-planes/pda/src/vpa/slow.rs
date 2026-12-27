//! Reference versions of the two passes in front of `post`: as plain as possible, one token at a time.
use super::classes::*;
use super::generator::*;
use super::{L, MAX_DEPTH, Stop};
use crate::kinds as k;
use crate::roles;
use crate::tape::Tape;

pub fn identish(x: u8) -> bool {
    x == k::Ident
        || x == k::IdentEscaped
        || matches!(x, k::KwLet | k::KwStatic | k::KwAsync | k::KwAwait | k::KwOf | k::KwFrom | k::KwAs | k::KwYield | k::KwAccessor | k::KwUsing)
}
/// What follows a member named `static`, `async`, `get` or `set`.
pub fn ends_name(x: u8) -> bool {
    matches!(x, k::LParen | k::Eq | k::Semi | k::RBrace | k::Comma | k::Colon | k::Eof)
}

/// A line terminator between tokens `i - 1` and `i`.
pub fn newline(t: &Tape, i: usize) -> bool {
    if i == 0 || i >= t.n {
        return true;
    }
    let (a, e) = (t.spans[i - 1].end as usize, t.spans[i].start as usize);
    let s = &t.src[a..e];
    s.iter().enumerate().any(|(j, &c)| c == b'\n' || c == b'\r' || (c == 0xE2 && s[j + 1] == 0x80 && matches!(s[j + 2], 0xA8 | 0xA9)))
}

pub fn classify(t: &Tape, l: L) -> Result<(), Stop> {
    let n = t.n;
    let kind = |i: usize| if i < n { t.kinds[i] } else { k::Eof };
    let before = |i: usize| if i == 0 { k::Semi } else { t.kinds[i - 1] };
    let mut open: Vec<usize> = Vec::new();
    let mut class = vec![EOF; n];
    // Brackets, conditionals and clauses: which `(` hold arrow function parameters, which `:` close something.
    for i in 0..n {
        let c = KC[kind(i) as usize];
        class[i] = c;
        match c {
            LP | LB | LC | TH | QUES => open.push(i),
            // `case` as a name, see below
            CASE if !matches!(before(i), k::Dot | k::OptionalChain) && kind(i + 1) != k::Colon && kind(i + 1) != k::LParen => open.push(i),
            CASE if kind(i + 1) == k::LParen && matches!(before(i), k::Semi | k::RBrace | k::Colon | k::LBrace) => open.push(i),
            COLC => match open.last() {
                Some(&o) if matches!(class[o], QUES | CASE) => {
                    open.pop();
                }
                _ => class[i] = COLON,
            },
            RP | RB | RC | TT => {
                let Some(o) = open.pop() else { return Err(Stop(i, "closer without opener")) };
                if class[o] != [LP, LB, LC, TH][(c - RP) as usize] {
                    return Err(Stop(i, "closer of another bracket"));
                }
                if c == RP && kind(i + 1) == k::Arrow {
                    class[o] = LPA;
                }
            }
            _ => {}
        }
    }
    if let Some(&o) = open.last() {
        return Err(Stop(o, "opener without closer"));
    }
    let mut depth = 0u8;
    for i in 0..n {
        let (kb, k0, ka) = (before(i), kind(i), kind(i + 1));
        let mut c = class[i];
        if k0 >= 128 {
            let member = matches!(kb, k::LBrace | k::Comma | k::Semi | k::RBrace | k::KwStatic);
            if matches!(kb, k::Dot | k::OptionalChain) {
                c = ID;
            } else if ka == k::Colon && (kb == k::Comma || (kb == k::LBrace && k0 != k::KwDefault)) {
                c = KWC;
            } else if k0 == k::KwLet && !(identish(ka) || matches!(ka, k::LBrace | k::LBracket)) {
                c = ID;
            } else if k0 == k::KwStatic && ends_name(ka) {
                c = ID;
            } else if k0 == k::KwImport {
                c = [IMPORT, IMPC, IMPM][if ka == k::LParen { 1 } else if ka == k::Dot { 2 } else { 0 }];
            } else if k0 == k::KwAsync {
                let modifier = ka == k::KwFunction
                    || (identish(ka) && kind(i + 2) == k::Arrow)
                    || (ka == k::LParen && class[i + 1] == LPA)
                    || (member && matches!(ka, k::Star | k::LBracket))
                    || matches!(ka, k::Ident | k::IdentEscaped | k::String | k::StringCooked | k::Number | k::PrivateIdent | k::PrivateIdentEscaped)
                    || (member && ka >= 128);
                if !modifier || newline(t, i + 1) {
                    c = ID;
                }
            }
        }
        match c {
            RETURN if newline(t, i + 1) && ka != k::Semi => c = RET0,
            YIELD if newline(t, i + 1) => c = YIELD0,
            THROW if newline(t, i + 1) => c = BAD,
            INCDEC if newline(t, i) => c = INC0,
            ARROW if newline(t, i) => c = BAD,
            _ => {}
        }
        if identish(k0) && matches!(kb, k::KwBreak | k::KwContinue) && !(i >= 2 && matches!(before(i - 1), k::Dot | k::OptionalChain)) && !newline(t, i) {
            c = LBL;
        }
        if c == ID || c == OF || c == FROM {
            c = match ka {
                k::Arrow => IDA,
                k::Colon => IDC,
                k::LParen if c != OF => IDP,
                _ => c,
            };
        }
        match c {
            LP | LPA | LB | LC | TH | QUES | CASE => depth += 1,
            RP | RB | RC | TT | COLC => depth -= 1,
            _ => {}
        }
        if depth > MAX_DEPTH {
            return Err(Stop(i, "too deep"));
        }
        // SAFETY: `i < n`.
        unsafe {
            *l.c.add(i) = c;
            *l.d.add(i) = depth;
        }
    }
    // SAFETY: the lanes have this room behind the last token.
    unsafe {
        for j in n..n + 160 {
            *l.c.add(j) = EOF;
            *l.d.add(j) = 0;
        }
    }
    Ok(())
}

/// The automaton, token by token. Every undefined step leaves `ERROR` in the raw role lane.
pub fn run(a: &Automaton, l: L) {
    let mut stack = [(0u16, l.n as u32 + 32); 260];
    let mut s = a.start as usize;
    // SAFETY: lanes and links have room for `n + 32` tokens.
    unsafe {
        for i in 0..=l.n {
            let c = *l.c.add(i);
            let e = a.steps[s][c as usize];
            let d = *l.d.add(i).sub(1) as usize;
            let (back, opener) = stack[d];
            *l.role.add(i) = e.role;
            *l.link.add(i) = opener;
            *l.link.add(opener as usize) = i as u32;
            s = if (RP..=COLC).contains(&c) { back } else { e.next } as usize;
            stack[d + 1] = (e.cont, i as u32);
        }
    }
    let _ = roles::ERROR;
}
