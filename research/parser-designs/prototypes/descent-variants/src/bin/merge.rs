//! `merge <files>`: mispredictions left when one uniform, branch-free step handles a set of roles and all other roles
//! leave it through a dispatch. Operands and `a.b.c` chains are skipped (known from the first pass).
use lab::input::{collect, load};
use lab::parsers::all;
use lab::predict::Model;
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(8);
    let files = collect(std::env::args().skip(1));
    let mut tokens = Tokens::new();
    let mut p = all().into_iter().find(|p| p.name() == "rd").unwrap();
    let mut out = Out::with_len(1 << 21);
    // closers count as their opener
    let sets: Vec<(&str, Vec<u8>)> = vec![
        ("nothing", vec![]),
        ("operators", vec![BIN, SEP, SEQ, UNARY, ASSIGN, INIT]),
        ("+ ( [", vec![CALL, INDEX, GROUP, ARRAY, NEWARGS]),
        ("+ ? :", vec![COND_Q, COND_C]),
        ("+ objects", vec![OBJECT, PROP_COLON]),
        ("+ ;", vec![SEMI]),
        ("+ var , return throw", vec![VAR, DSEP, RETURN, THROW]),
        ("+ if ( ) { }", vec![IF, HEAD, BLOCK]),
        ("+ functions", vec![FN_DECL, FN_EXPR, PARAMS, FNBODY, ARROW]),
        ("+ else", vec![ELSE]),
        ("+ new", vec![NEW]),
    ];
    let mut set = [false; 256];
    let mut acc: Vec<[bool; 256]> = Vec::new();
    for (_, s) in &sets {
        for &x in s {
            set[x as usize] = true;
        }
        acc.push(set);
    }
    let mut m: Vec<[Model; 2]> = sets.iter().map(|_| [Model::new(false), Model::new(true)]).collect();
    let mut miss = vec![[0u64; 2]; sets.len()];
    let mut inside = vec![0u64; sets.len()];
    let (mut total, mut steps) = (0u64, 0u64);
    let mut rest = std::collections::BTreeMap::<u8, u64>::new();
    for f in files.iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < 8 || !p.parse(&t, &mut out) {
            continue;
        }
        let n = t.n;
        total += n as u64;
        let r: Vec<u8> = out.role[..n].iter().map(|&r| NORM[r as usize]).collect();
        for i in 0..n {
            if matches!(r[i], REF | LIT | THIS | DOT | NAME | BIND | KEY) {
                continue;
            }
            steps += 1;
            let (own, code) = if r[i] == CLOSE { let o = r[out.link[i] as usize]; (o, o ^ 0x40) } else { (r[i], r[i]) };
            for d in 0..sets.len() {
                let good = acc[d][own as usize];
                inside[d] += good as u64;
                if d + 1 == sets.len() && !good { *rest.entry(own).or_default() += 1 }
                for w in 0..2 {
                    let a = m[d][w].cond(0x5000, 0x4000, good);
                    let b = !good && m[d][w].jump(0x5010, 0x10_0000 + 0x140 * code as u64);
                    miss[d][w] += (a | b) as u64;
                }
            }
        }
    }
    println!("{total} tokens, {:.1} steps per 100 tokens", 100.0 * steps as f64 / total as f64);
    for (d, (name, _)) in sets.iter().enumerate() {
        println!("{name:24} uniform steps {:5.1}  mispredicted {:5.2} {:5.2}", 100.0 * inside[d] as f64 / total as f64, 100.0 * miss[d][0] as f64 / total as f64, 100.0 * miss[d][1] as f64 / total as f64);
    }
    let mut v: Vec<_> = rest.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("left: {}", v.iter().take(30).map(|(r, c)| format!("{} {:.2}", NAMES[*r as usize], 100.0 * *c as f64 / total as f64)).collect::<Vec<_>>().join(", "));
}
