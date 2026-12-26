//! Programs with something wrong in them.
use crate::grammar::Piece;
use crate::rng::Rng;

pub const POOL: &[&str] = &[
    "a", "b", "x", "get", "set", "of", "async", "await", "yield", "let", "static", "from", "as", "using", "accessor", "constructor", "1", "1n", "'s'", "/r/g", "`t`", "`h${", "}m${", "}t`", "#p", "{", "}",
    "(", ")", "[", "]", ".", "...", ";", ",", ":", "?", "?.", "??", "=>", "<", ">", "=", "==", "!", "+", "++", "-", "--", "*", "**", "/", "&", "&&", "|", "||", "~", "<<", ">>", "break", "case", "catch", "class",
    "const", "continue", "debugger", "default", "delete", "do", "else", "export", "extends", "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null", "return", "super", "switch", "this",
    "throw", "try", "typeof", "var", "void", "while", "with", "enum", "target", "meta", "@",
];
pub const TYPES: &[&str] = &[
    "type", "interface", "namespace", "module", "declare", "abstract", "readonly", "keyof", "infer", "is", "asserts", "satisfies", "unique", "override", "public", "private", "implements", "global", "any", "out",
    "<", "<", ">", ">", ":", ":", "?", "=>", "extends", "extends", "|", "&", "as", "T", "-", "require",
];

/// A few tokens dropped, doubled, moved or replaced.
pub fn damage(p: &[Piece], r: &mut Rng, ts: bool) -> Vec<Piece> {
    let mut q = p.to_vec();
    for _ in 0..1 + r.below(3) {
        if q.is_empty() {
            break;
        }
        let i = r.below(q.len());
        let word = |r: &mut Rng| if ts && r.chance(45) { *r.pick(TYPES) } else { *r.pick(POOL) };
        match r.below(9) {
            0 | 1 => {
                q.remove(i);
            }
            2 => {
                let w = word(r);
                q.insert(i, Piece::new(" ", w));
            }
            3 => {
                let j = r.below(q.len());
                let x = q[j].clone();
                q.insert(i, x);
            }
            4 => {
                let j = r.below(q.len());
                q.swap(i, j);
            }
            5 => {
                if i + 1 < q.len() {
                    q.swap(i, i + 1);
                }
            }
            6 => {
                let w = word(r);
                q[i].text = w.into();
            }
            7 => q[i].gap = if q[i].gap.contains('\n') { " ".into() } else { "\n".into() },
            _ => {
                let e = (i + 1 + r.below(6)).min(q.len());
                let run: Vec<_> = q.drain(i..e).collect();
                if r.chance(60) {
                    let at = r.below(q.len() + 1);
                    q.splice(at..at, run);
                }
            }
        }
    }
    // Words must not run together where they did not before.
    for i in 1..q.len() {
        let (a, b) = (q[i - 1].text.chars().last(), q[i].text.chars().next());
        let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || "_$\\#/+-*<>=!&|?.".contains(c));
        if q[i].gap.is_empty() && part(a) && part(b) {
            q[i].gap = " ".into();
        }
    }
    q
}


/// Damage below the level of tokens: quotes that do not close, comments that do not end, lines of all kinds.
pub fn scratch(s: &str, r: &mut Rng) -> String {
    const BITS: &[&str] = &[
        "'", "\"", "`", "${", "}", "/*", "*/", "//", "<!--", "-->", "\\", "\\u", "\\u{", "\\u{110000}", "#", "#!", "@", "0x", "1_", "1e", "1..", "08", "\u{2028}", "\u{2029}", "\u{85}", "\u{feff}", "\u{a0}", "\r", "\r\n", "\n",
        "\0", "\u{1}", "\u{1f600}", "\u{fffd}", "é", "/", "/[", "</", "/>", "<", ">", ">>", ">>>=", "&", "&#", "{", "(", "[", "]", ")", "\u{b}", "\u{c}", "\t",
    ];
    let mut c: Vec<char> = s.chars().collect();
    for _ in 0..1 + r.below(3) {
        let i = r.below(c.len() + 1);
        match r.below(5) {
            0 if i < c.len() => {
                c.remove(i);
            }
            1 => c.truncate(i),
            2 => {
                let e = (i + r.below(8)).min(c.len());
                c.drain(i.min(e)..e);
            }
            _ => {
                let x: Vec<char> = r.pick(BITS).chars().collect();
                c.splice(i..i, x);
            }
        }
    }
    c.into_iter().collect()
}
