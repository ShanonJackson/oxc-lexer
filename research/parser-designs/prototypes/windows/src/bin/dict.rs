//! Makes the dictionary of src/wordy.rs from training packages: `DICT=/nowhere dict <rule file> <out> -- <training roots>...`
//! Must run with states in the generated order, so without a dictionary in place (DICT must not exist).
use lab::auto::wordy::{Dict, order};
use lab::auto::{Auto, entries};
use lab::cutrule::{Rule, closer, opener};
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes::COLS;
use oxc_lexer::Tokens;
use std::collections::HashMap;
fn main() {
    assert!(order(1).is_none(), "a dictionary is in place already");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rule = Rule::read(&args[0]);
    let set = |bit: u8| {
        let mut t = [0u8; 16];
        for x in 0..96 { if rule.set[x] & bit != 0 { t[x % 16] |= 1 << (x / 16); } }
        t
    };
    let (behind, front) = (set(1), set(2));
    let limit: usize = std::env::var("LIMIT").ok().and_then(|s| s.parse().ok()).unwrap_or(20000);
    let mut auto = Auto::default();
    let mut map: HashMap<(u64, u16), u32> = HashMap::new();
    let (mut tokens_seen, mut words_seen, mut unfit) = (0usize, 0usize, 0usize);
    let mut tokens = Tokens::new();
    for root in &args[3..] {
        let mut packs: Vec<String> = std::fs::read_dir(root).unwrap().map(|e| e.unwrap().path().to_str().unwrap().to_string()).collect();
        packs.sort();
        for dir in packs {
            let mut files = collect(std::iter::once(dir.clone()));
            files.sort_by_key(|f| f.bytes().fold(7u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)));
            let mut total = 0;
            for p in files {
                if total >= limit { break; }
                if std::fs::metadata(&p).unwrap().len() > 12_000_000 { continue; }
                let input = load(&p);
                lex(&input, &mut tokens);
                let pad = pad_kinds(&tokens);
                let t = tape(&input, &tokens, &pad);
                if t.n < 8 { continue; }
                let mut out = Out::with_len(t.n);
                if auto.parse(&t, &mut out).is_err() { continue; }
                // SAFETY: the lanes of the file just parsed are in place.
                unsafe { auto.letters(t.n + 1, &behind, &front); }
                let v = entries(&auto, t.n);
                for (i, l) in auto.word_list(t.n + 1) {
                    if total >= limit { break; }
                    let w: Vec<u8> = (i..i + l).map(|i| (v[i as usize] % COLS as u32) as u8).collect();
                    total += l as usize;
                    words_seen += 1;
                    let mut d = 0i32;
                    let mut fits = true;
                    for (k, &x) in w.iter().enumerate() {
                        d += opener(x) as i32 - closer(x) as i32;
                        fits &= d >= 0 || k + 1 == w.len();
                    }
                    if !fits || d > 1 { unfit += 1; continue; }
                    let mut key = 0u64;
                    for (k, &x) in w.iter().enumerate() { key |= (x as u64) << (8 * k); }
                    key |= 0x80 << (8 * (l - 1));
                    *map.entry((key, (v[i as usize] / COLS as u32) as u16)).or_default() += 1;
                }
            }
            tokens_seen += total;
        }
    }
    let mut pairs: Vec<(u64, u16, u32)> = map.into_iter().map(|((k, s), n)| (k, s, n)).collect();
    pairs.sort_unstable_by_key(|x| (std::cmp::Reverse(x.2), x.0, x.1));
    println!("{tokens_seen} tokens, {words_seen} words, {:.3} tokens a word, {:.3}% unfit, {} pairs of word and state", tokens_seen as f64 / words_seen as f64, 100.0 * unfit as f64 / words_seen as f64, pairs.len());
    Dict { behind, front, pairs }.save(&args[1]);
}
