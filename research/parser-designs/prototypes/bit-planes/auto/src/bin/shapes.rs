//! How repetitive are token classes, cut at `;`, `{` and `}`? Share of tokens inside segments whose
//! class string was seen before: in a static dictionary of the most useful N shapes trained on the
//! other packages, or earlier in the same file.
use lab::input::{collect, load};
use lab::skel2_tables::{KC, cls};
use lab::tape::{lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::HashMap;

fn norm(c: u8) -> u8 {
    match c {
        cls::STR | cls::NUM | cls::LIT => cls::LIT,
        cls::ASOP => cls::ASOP,
        c => c,
    }
}

fn main() {
    let max: usize = std::env::var("LEN").ok().and_then(|s| s.parse().ok()).unwrap_or(32);
    // package -> list of files -> list of segments
    let mut packs: Vec<(String, Vec<Vec<Vec<u8>>>)> = Vec::new();
    let mut tokens = Tokens::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let pack = path.split("/x/").nth(1).and_then(|p| p.split('/').next()).unwrap_or(&path).to_string();
        let mut segs = Vec::new();
        let mut cur = Vec::new();
        for i in 0..t.n {
            let c = norm(KC[t.kinds[i] as usize]);
            cur.push(c);
            if matches!(c, cls::SEMI | cls::LC | cls::RC) {
                segs.push(std::mem::take(&mut cur));
            }
        }
        if !cur.is_empty() {
            segs.push(cur);
        }
        match packs.last_mut() {
            Some(p) if p.0 == pack => p.1.push(segs),
            _ => packs.push((pack, vec![segs])),
        }
    }
    println!("{:<20} {:>9} {:>6} {:>6} | static, N = 256 / 1K / 4K / 16K / 64K / all      | same file | both(4K)", "package", "tokens", "len", "short");
    for (name, files) in &packs {
        let mut count: HashMap<&[u8], u64> = HashMap::new();
        for (other, f) in &packs {
            if other != name {
                for s in f.iter().flatten().filter(|s| s.len() <= max) {
                    *count.entry(s).or_default() += s.len() as u64;
                }
            }
        }
        let mut order: Vec<_> = count.into_iter().collect();
        order.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let rank: HashMap<&[u8], usize> = order.iter().enumerate().map(|(i, x)| (x.0, i)).collect();
        let total: usize = files.iter().flatten().map(|s| s.len()).sum();
        let segs: usize = files.iter().map(|f| f.len()).sum();
        let short: usize = files.iter().flatten().filter(|s| s.len() <= max).map(|s| s.len()).sum();
        let mut hit = [0usize; 6];
        let sizes = [256, 1024, 4096, 16384, 65536, usize::MAX];
        let (mut own, mut both) = (0, 0);
        for f in files {
            let mut seen: HashMap<&[u8], ()> = HashMap::new();
            for s in f.iter().filter(|s| s.len() <= max) {
                let r = rank.get(s.as_slice()).copied();
                for (h, &n) in hit.iter_mut().zip(&sizes) {
                    if r.is_some_and(|r| r < n) {
                        *h += s.len();
                    }
                }
                let again = seen.insert(s, ()).is_some();
                own += if again { s.len() } else { 0 };
                both += if again || r.is_some_and(|r| r < 4096) { s.len() } else { 0 };
            }
        }
        let pc = |x: usize| 100.0 * x as f64 / total as f64;
        println!(
            "{name:<20} {total:>9} {:>6.1} {:>5.0}% | {} | {:>8.0}% | {:>6.0}%",
            total as f64 / segs as f64,
            pc(short),
            hit.map(|h| format!("{:>6.0}%", pc(h))).join(" "),
            pc(own),
            pc(both)
        );
    }
}
