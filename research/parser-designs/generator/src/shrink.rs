//! Makes a program small while `bad` still holds. A program is a list of pieces, each with what stands in front of it.
use crate::grammar::Piece;

pub fn render(p: &[Piece]) -> String {
    let mut s = String::new();
    for x in p {
        s.push_str(&x.gap);
        s.push_str(&x.text);
    }
    s
}

/// `patience` limits how often `bad` is asked.
pub fn shrink(p: &[Piece], mut patience: usize, bad: &mut dyn FnMut(&str) -> bool) -> Vec<Piece> {
    let mut p = p.to_vec();
    let mut ask = |q: &[Piece], left: &mut usize| {
        if *left == 0 {
            return false;
        }
        *left -= 1;
        bad(&render(q))
    };
    let pairs = |p: &[Piece]| {
        let (mut open, mut v) = (Vec::new(), Vec::new());
        for (i, x) in p.iter().enumerate() {
            if matches!(x.text.as_str(), "(" | "[" | "{") || x.text.ends_with("${") && x.text.starts_with('`') {
                open.push(i);
            } else if matches!(x.text.as_str(), ")" | "]" | "}") || x.text.starts_with('}') && x.text.ends_with('`') && x.text.len() > 1 {
                if let Some(o) = open.pop() {
                    v.push((o, i));
                }
            }
        }
        // The largest first
        v.sort_by_key(|x| std::cmp::Reverse(x.1 - x.0));
        v
    };
    loop {
        let before = render(&p);
        // What stands in brackets alone, the brackets without it, a name instead of them
        let mut again = true;
        while again && patience > 0 {
            again = false;
            for (o, c) in pairs(&p) {
                let mut tries = vec![p[o + 1..c].to_vec(), p[o..=c].to_vec()];
                for with in [None, Some("a")] {
                    let mut q = p[..=o].to_vec();
                    q.extend(with.map(|w| Piece::new("", w)));
                    q.extend_from_slice(&p[c..]);
                    tries.push(q);
                    let mut q = p[..o].to_vec();
                    q.extend(with.map(|w| Piece::new(" ", w)));
                    q.extend_from_slice(&p[c + 1..]);
                    tries.push(q);
                }
                let mut q = p[..o].to_vec();
                q.extend_from_slice(&p[o + 1..c]);
                q.extend_from_slice(&p[c + 1..]);
                tries.push(q);
                if let Some(q) = tries.into_iter().find(|q| q.len() < p.len() && ask(q, &mut patience)) {
                    p = q;
                    again = true;
                    break;
                }
            }
        }
        let mut size = (p.len() / 2).max(1);
        loop {
            let mut i = 0;
            while i < p.len() {
                let mut q = p.clone();
                q.drain(i..(i + size).min(p.len()));
                if ask(&q, &mut patience) {
                    p = q;
                } else {
                    i += (size / 2).max(1);
                }
            }
            if size == 1 {
                break;
            }
            size /= 2;
        }
        // Pairs that only disappear together, such as brackets; and what is in them
        if p.len() < 400 {
            let mut i = 0;
            while i < p.len() {
                let mut hit = false;
                for j in i + 1..p.len() {
                    let mut q = p.clone();
                    q.remove(j);
                    q.remove(i);
                    if ask(&q, &mut patience) {
                        p = q;
                        hit = true;
                        break;
                    }
                }
                if !hit {
                    i += 1;
                }
            }
            for i in 0..p.len() {
                for j in (i + 2..p.len().min(i + 60)).rev() {
                    if j >= p.len() || i >= p.len() {
                        continue;
                    }
                    let mut q = p.clone();
                    q.drain(i..j);
                    q.insert(i, Piece::new(" ", "a"));
                    if ask(&q, &mut patience) {
                        p = q;
                        break;
                    }
                }
            }
        }
        for i in 0..p.len() {
            for g in ["", " ", "\n"] {
                if p[i].gap == g {
                    break;
                }
                let mut q = p.clone();
                q[i].gap = g.into();
                if ask(&q, &mut patience) {
                    p = q;
                    break;
                }
            }
            for t in ["a", "1", ";"] {
                if p[i].text == t {
                    break;
                }
                let mut q = p.clone();
                q[i].text = t.into();
                if ask(&q, &mut patience) {
                    p = q;
                    break;
                }
            }
        }
        if render(&p) == before || patience == 0 {
            return p;
        }
    }
}

/// Cuts a text into pieces for the minimiser: words, numbers, strings, templates as single characters, gaps.
pub fn pieces(text: &str) -> Vec<Piece> {
    let mut v = Vec::new();
    let b: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut gap = String::new();
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$' || c == '\\' || c == '#';
    while i < b.len() {
        let s = i;
        if b[i].is_whitespace() || b[i] == '\u{feff}' {
            gap.push(b[i]);
            i += 1;
            continue;
        }
        if b[i] == '/' && i + 1 < b.len() && b[i + 1] == '*' {
            while i < b.len() && !(b[i] == '*' && b.get(i + 1) == Some(&'/') && i > s + 1) {
                i += 1;
            }
            i = (i + 2).min(b.len());
            gap.extend(&b[s..i]);
            continue;
        }
        if b[i] == '/' && i + 1 < b.len() && b[i + 1] == '/' {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            gap.extend(&b[s..i]);
            continue;
        }
        if word(b[i]) {
            while i < b.len() && word(b[i]) {
                i += 1;
            }
        } else if b[i] == '"' || b[i] == '\'' {
            i += 1;
            while i < b.len() && b[i] != b[s] && b[i] != '\n' {
                i += 1 + (b[i] == '\\') as usize;
            }
            i = (i + 1).min(b.len());
        } else {
            // The longest punctuator
            let rest: String = b[i..(i + 4).min(b.len())].iter().collect();
            let n = [">>>=", "...", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "=>", "==", "!=", "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<", ">>", "**"]
                .iter()
                .find(|x| rest.starts_with(**x))
                .map_or(1, |x| x.len());
            i += n;
        }
        v.push(Piece { gap: std::mem::take(&mut gap), text: b[s..i].iter().collect() });
    }
    if !gap.is_empty() {
        v.push(Piece { gap, text: String::new() });
    }
    v
}
