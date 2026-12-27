//! Format with spans: how many tokens have an end that does not fit into the byte `near`, by role, and how far away it is.
//! Checks the table of all long ends against the search. `long <file or directory>...`
use lab::input::{collect, load};
use lab::oracle::fix_module;
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::v4::view::Reader;
use oxc_lexer::Tokens;
fn main() {
    let (mut n, mut all, mut wide, mut far) = (0usize, [0usize; 256], [0usize; 256], [0usize; 256]);
    let (mut p, mut ends, mut wrong) = (Reader::default(), lab::v4::ends::Ends::default(), 0);
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if !p.parse(&t, &mut out) {
            continue;
        }
        // SAFETY: the lanes of this parse.
        let a = unsafe { p.ast(&t, &out) };
        n += t.n;
        let c = ends.complete(&a);
        for i in 0..t.n {
            let r = a.role(i);
            let asks = a.is_opener(i)
                || matches!(r, BIN | ASSIGN | INIT | DEFAULT | ARROW | PROP_COLON | COND_C | UNARY | PREFIX | YIELD | AWAIT | SPREAD | REST | SEP | SEQ | DSEP);
            if asks {
                all[r as usize] += 1;
                wrong += (a.link(i) != c.link(i)) as usize;
                if a.near[i] == 0 && c.far.mask[i / 64] >> (i % 64) & 1 == 0 {
                    println!("not stored: token {i} of {path}");
                }
                if a.near[i] == 0 {
                    wide[r as usize] += 1;
                    far[r as usize] += a.link(i) - i;
                }
            }
        }
    }
    println!("{wrong} ends differ from those in the completed table");
    let mut v: Vec<_> = (0..256).filter(|&r| wide[r] > 0).collect();
    v.sort_by_key(|&r| std::cmp::Reverse(wide[r]));
    let sum = |x: &[usize; 256], open: bool| (0..256).filter(|&r| (r >= 128 || r == COND_Q as usize || r == CASE as usize) == open).map(|r| x[r]).sum::<usize>();
    for open in [true, false] {
        println!(
            "{}: {:.2}% of all tokens ask, {:.3}% are long, {:.1} tokens on average",
            if open { "brackets" } else { "operators" },
            sum(&all, open) as f64 * 100.0 / n as f64,
            sum(&wide, open) as f64 * 100.0 / n as f64,
            sum(&far, open) as f64 / sum(&wide, open) as f64
        );
    }
    for r in v {
        println!("   {:<14} {:>6.3}% of the tokens, {:>5.1}% of its kind, {:>8.1} tokens on average", NAMES[r], wide[r] as f64 * 100.0 / n as f64, wide[r] as f64 * 100.0 / all[r] as f64, far[r] as f64 / wide[r] as f64);
    }
}
