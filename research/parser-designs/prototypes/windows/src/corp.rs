//! Token streams with the automaton's state in front of every token, sampled from many packages.
use crate::auto::{Auto, entries};
use crate::input::{collect, load};
use crate::tape::{Out, lex, pad_kinds, tape};
use crate::vpa::classes::COLS;
use oxc_lexer::Tokens;

#[derive(Default)]
pub struct Text {
    pub name: String,
    /// Number of the package the file comes from.
    pub pack: usize,
    pub kind: Vec<u8>,
    pub class: Vec<u8>,
    pub state: Vec<u16>,
    /// The role as the automaton writes it, before `marks`.
    pub raw: Vec<u8>,
}

/// Files of all packages under `roots` (folders of packages), at most `limit` tokens per package.
pub fn sample(roots: &[String], limit: usize, skip: impl Fn(&str) -> bool) -> Vec<Text> {
    let mut auto = Auto::default();
    let mut texts = Vec::new();
    let mut packs: Vec<String> = Vec::new();
    for r in roots {
        let mut v: Vec<String> = std::fs::read_dir(r).unwrap().map(|e| e.unwrap().path().to_str().unwrap().to_string()).collect();
        v.sort();
        packs.extend(v);
    }
    for (pack, dir) in packs.iter().enumerate() {
        if skip(dir) {
            continue;
        }
        let mut files = collect(std::iter::once(dir.clone()));
        // A fixed shuffle, so that a package is not represented by its first folder.
        files.sort_by_key(|f| f.bytes().fold(7u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)));
        let mut total = 0;
        for p in files {
            if total >= limit {
                break;
            }
            if let Some(t) = read(&mut auto, &p, pack, limit) {
                total += t.kind.len();
                texts.push(t);
            }
        }
    }
    texts
}

pub fn read(auto: &mut Auto, p: &str, pack: usize, limit: usize) -> Option<Text> {
    if std::fs::metadata(p).ok()?.len() > 12_000_000 {
        return None;
    }
    let input = load(p);
    let mut tokens = Tokens::new();
    lex(&input, &mut tokens);
    let pad = pad_kinds(&tokens);
    let t = tape(&input, &tokens, &pad);
    if t.n < 8 || t.n > 8_000_000 {
        return None;
    }
    let mut out = Out::with_len(t.n);
    auto.parse(&t, &mut out).ok()?;
    let v = entries(auto, t.n);
    let n = (t.n + 1).min(limit.max(1000));
    Some(Text {
        name: p.to_string(),
        pack,
        kind: t.kinds[..n].to_vec(),
        class: v[..n].iter().map(|e| (e % COLS as u32) as u8).collect(),
        state: v[..n].iter().map(|e| (e / COLS as u32) as u16).collect(),
        raw: v[..n].iter().map(|&e| auto.raw(e)).collect(),
    })
}
