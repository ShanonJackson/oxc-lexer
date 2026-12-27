//! Per 1000 tokens: declarations, their separators, comma operators at statement level, marks by kind.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::roles as r;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut tokens = Tokens::new();
    let names = ["var", "dsep", "comma op", "for-head sep", "return", "ret{fca", "throw", "new", "++/--", "prefix", "function", "arrow", "if", "case", "class"];
    let mut n = [0usize; 15];
    let mut blocks = [0usize; 3];
    let mut total = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if lab::rd::parse(&t, &mut o).is_err() {
            continue;
        }
        total += t.n;
        let mut last = [usize::MAX; 3];
        for i in 0..t.n {
            let x = t.kinds[i];
            let role = o.role[i];
            let next = t.kinds[i + 1];
            n[0] += matches!(x, k::KwVar | k::KwConst | k::KwLet) as usize;
            n[1] += (role == r::DSEP) as usize;
            n[2] += (x == k::Comma && role == r::SEQ) as usize;
            n[4] += (x == k::KwReturn) as usize;
            n[5] += (x == k::KwReturn && matches!(next, k::LBrace | k::KwFunction | k::KwClass | k::KwAsync)) as usize;
            n[6] += (x == k::KwThrow) as usize;
            n[7] += (x == k::KwNew) as usize;
            n[8] += matches!(x, k::PlusPlus | k::MinusMinus) as usize;
            n[9] += (matches!(x, k::PlusPlus | k::MinusMinus) && role == r::PREFIX) as usize;
            n[10] += (x == k::KwFunction) as usize;
            n[11] += (x == k::Arrow) as usize;
            n[12] += (x == k::KwIf) as usize;
            n[13] += (x == k::KwCase) as usize;
            n[14] += (x == k::KwClass) as usize;
            for (w, hit) in [role == r::DSEP, x == k::Comma && role == r::SEQ, matches!(x, k::KwReturn)].into_iter().enumerate() {
                if hit && last[w] != i / 32 {
                    last[w] = i / 32;
                    blocks[w] += 1;
                }
            }
        }
    }
    println!("{total} tokens; blocks of 32 with a dsep {:.3}, a comma operator {:.3}, a return {:.3}", blocks[0] as f64 * 32.0 / total as f64, blocks[1] as f64 * 32.0 / total as f64, blocks[2] as f64 * 32.0 / total as f64);
    println!("{}", names.iter().zip(n).map(|(a, b)| format!("{a} {:.2}", b as f64 * 1000.0 / total as f64)).collect::<Vec<_>>().join(", "));
}
