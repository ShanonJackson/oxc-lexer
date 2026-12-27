//! Where the scan and recursive descent disagree about what a `:` closes: `colons <file or directory>...`
use lab::input::{collect, load};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes as c;
fn main() {
    let mut p = lab::auto::Auto::default();
    let mut bad = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = oxc_lexer::Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if lab::rd::parse(&t, &mut o).is_err() {
            continue;
        }
        let mut b = Out::with_len(t.n);
        let _ = p.parse(&t, &mut b);
        let mut cases = Vec::new();
        for i in 0..t.n {
            let r = NORM[o.role[i] as usize];
            if r == CASE || r == DEFAULT_CASE { cases.push(r) }
            if t.kinds[i] != lab::kinds::Colon { continue }
            let closes = r == COND_C || r == CASE_COLON && cases.pop() == Some(CASE);
            let class = unsafe { *p.classes().add(i) };
            if closes != (class == c::COLC) {
                bad += 1;
                if bad < 12 {
                    println!("{path} token {i}: {} read as {class}: {}", NAMES[r as usize], (i.saturating_sub(14)..(i + 5).min(t.n)).map(|j| t.text(j).chars().take(20).collect::<String>()).collect::<Vec<_>>().join(" "));
                }
            }
        }
    }
    println!("{bad} colons");
}
