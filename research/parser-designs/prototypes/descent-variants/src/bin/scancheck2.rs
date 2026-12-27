//! Checks what `ri`'s first pass settles against recursive descent: every token that is no event must have its final role and link,
//! apart from roles only the frame decides. Prints counts of events by class.
use lab::input::{collect, load};
use lab::parsers::{Parser, all};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::collections::BTreeMap;
fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(1);
    let show: usize = std::env::var("SHOW").ok().and_then(|c| c.parse().ok()).unwrap_or(10);
    let files = collect(std::env::args().skip(1));
    let mut tokens = Tokens::new();
    let mut rd = all().into_iter().find(|p| p.name() == "rd").unwrap();
    let mut rh = lab::ri::Ri::default();
    let (mut total, mut events, mut wrong) = (0u64, 0u64, 0u64);
    let mut by: BTreeMap<String, u64> = BTreeMap::new();
    for f in files.iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let (mut a, mut z) = (Out::with_len(t.n), Out::with_len(t.n));
        if !rd.parse(&t, &mut a) { continue }
        rh.first_pass(&t, &mut z);
        total += t.n as u64;
        for i in 0..t.n {
            let (x, y) = (NORM[a.role[i] as usize], NORM[z.role[i] as usize]);
            if rh.is_event(i) {
                events += 1;
                *by.entry(NAMES[x as usize].to_string()).or_default() += 1;
                continue;
            }
            let context = y == REF && matches!(x, BIND | KEY | SHORT | SHORT_BIND | LABEL | EXPORTED | IMPORTED | GET | SET | FOR_OF | AS | FROM)
                || y == LIT && matches!(x, KEY | SOURCE | TAGGED) || y == CALL && matches!(x, NEWARGS | PARAMS) || y == GROUP && matches!(x, HEAD | PARAMS | ARROW_PARAMS | CATCH_HEAD) || y == ARRAY && matches!(x, ARRAY_BIND | ARRAY_TGT | COMPUTED) || y == INDEX && x == COMPUTED || y == CLOSE
                || matches!(x, KEY | STAR);
            if x != y && !context || HAS_LINK[x as usize] && a.link[i] != z.link[i] {
                wrong += 1;
                if wrong as usize <= show {
                    let text: Vec<_> = (i.saturating_sub(6)..(i + 9).min(t.n)).map(|j| if j == i { format!("»{}«", t.text(j)) } else { t.text(j).chars().take(12).collect() }).collect();
                    println!("{f} {i}: rd {} {} / {} {}  {}", NAMES[x as usize], a.link[i], NAMES[y as usize], z.link[i], text.join(" "));
                }
            }
        }
    }
    println!("{total} tokens, {:.2} events per 100, {wrong} settled tokens differ", 100.0 * events as f64 / total as f64);
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("{}", v.iter().take(45).map(|(a, b)| format!("{a} {:.2}", 100.0 * *b as f64 / total as f64)).collect::<Vec<_>>().join(", "));
}
