//! Events of the pass `far` per 1000 tokens if leaf pairs that are near are taken out once, twice, .. : word by word, with the
//! brackets of a word pressed together.
use lab::input::{collect, load};
use lab::pda::auto::Pda;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::arch::x86_64::{_pdep_u64, _pext_u64};

fn main() {
    let mut p = Pda::default();
    let mut tokens = Tokens::new();
    let mut total = 0u64;
    let (mut opens, mut far) = (0u64, 0u64);
    let mut left = [0u64; 6];
    let mut words = [[0u64; 5]; 6];
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        if p.parse(&t, &mut out).is_err() {
            continue;
        }
        let a = p.ast(&t, out.role.as_ptr());
        total += t.n as u64;
        for w in 0..t.n.div_ceil(64) {
            let (mut open, mut close, mut near) = (0u64, 0u64, 0u64);
            for j in 0..64.min(t.n - 64 * w) {
                let i = 64 * w + j;
                let (f, b) = unsafe { (*a.depth.add(i).sub(1), *a.depth.add(i)) };
                open |= ((b > f) as u64) << j;
                close |= ((b < f) as u64) << j;
                near |= ((b > f && unsafe { *a.span.add(i) } != 0) as u64) << j;
            }
            opens += open.count_ones() as u64;
            far += (open & !near).count_ones() as u64;
            let mut all = open | close;
            for (level, (l, h)) in left.iter_mut().zip(&mut words).enumerate() {
                if level > 0 {
                    let (o, n) = unsafe { (_pext_u64(open, all), _pext_u64(near, all)) };
                    let c = unsafe { _pext_u64(close, all) };
                    let done = o & n & (c >> 1);
                    all &= !unsafe { _pdep_u64(done | done << 1, all) };
                }
                // Near openers are no events.
                let e = (all & !near).count_ones() as u64;
                *l += e;
                h[(e as usize).div_ceil(4).min(4)] += 1;
            }
        }
    }
    let per = |x: u64| 1000.0 * x as f64 / total as f64;
    println!("{total} tokens; per 1000: openers {:.1}, far {:.1}", per(opens), per(far));
    for (i, (l, h)) in left.iter().zip(&words).enumerate() {
        println!("  taken out {i} times: {:.1} events; words by rounds of four {:?}", per(*l), h.map(|x| (1000.0 * 64.0 * x as f64 / total as f64).round() as u32));
    }
}
