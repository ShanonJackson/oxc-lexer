//! `evmerge <files>`: on the events `ri` jumps on, mispredictions left when one data-driven arm handles a set of them and the others
//! leave through a jump.
use lab::input::{collect, load};
use lab::parsers::{Parser, all};
use lab::predict::Model;
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(8);
    let files = collect(std::env::args().skip(1));
    let mut tokens = Tokens::new();
    let mut rd = all().into_iter().find(|p| p.name() == "rd").unwrap();
    let mut ri = lab::ri::Ri::default();
    const O: u16 = 0;
    const C: u16 = 256;
    // closers are 256 + their opener
    let sets: Vec<(&str, Vec<u16>)> = vec![
        ("nothing", vec![]),
        ("; , = far operators", [SEMI, SEP, SEQ, ASSIGN, BIN, UNARY].iter().map(|&r| r as u16 + O).collect()),
        ("+ ) ]", [CALL, INDEX, GROUP, ARRAY, NEWARGS].iter().map(|&r| r as u16 + C).collect()),
        ("+ ( [", [CALL, INDEX, GROUP, ARRAY, NEWARGS].iter().map(|&r| r as u16 + O).collect()),
        ("+ ? :", vec![COND_Q as u16, COND_C as u16]),
        ("+ objects", vec![OBJECT as u16, PROP_COLON as u16, OBJECT as u16 + C, KEY as u16]),
        ("+ ) of if", vec![HEAD as u16 + C]),
        ("+ { }", vec![BLOCK as u16, BLOCK as u16 + C, FNBODY as u16 + C]),
        ("+ return", vec![RETURN as u16]),
        ("+ var , =", vec![VAR as u16, DSEP as u16, INIT as u16]),
        ("+ if", vec![IF as u16, HEAD as u16, ELSE as u16]),
        ("+ functions", vec![FN_DECL as u16, FN_EXPR as u16, PARAMS as u16, PARAMS as u16 + C, FNBODY as u16]),
    ];
    let mut set = [false; 512];
    let mut acc: Vec<[bool; 512]> = Vec::new();
    for (_, s) in &sets {
        for &x in s { set[x as usize] = true }
        acc.push(set);
    }
    let n_sets = sets.len();
    let mut m: Vec<[Model; 2]> = sets.iter().map(|_| [Model::new(false), Model::new(true)]).collect();
    let mut miss = vec![[[0u64; 2]; 2]; n_sets];
    let mut inside = vec![0u64; n_sets];
    let (mut total, mut steps) = (0u64, 0u64);
    let mut by = vec![0u64; 512];
    let mut rest = vec![0u64; 512];
    for f in files.iter().step_by(every) {
        let input = load(f);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let (mut a, mut z) = (Out::with_len(t.n), Out::with_len(t.n));
        if t.n < 8 || !rd.parse(&t, &mut a) { continue }
        ri.trace.clear();
        assert!(ri.parse(&t, &mut z).is_ok());
        total += t.n as u64;
        for x in &ri.trace {
            let i = (x.1 >> 8) as usize;
            let r = if i >= t.n { 255 } else {
                let r = NORM[a.role[i] as usize];
                if r == CLOSE { 256 + NORM[a.role[a.link[i] as usize] as usize] as usize } else { r as usize }
            };
            by[r] += 1;
            steps += 1;
            for d in 0..n_sets {
                let good = acc[d][r];
                inside[d] += good as u64;
                if d + 1 == n_sets && !good { rest[r] += 1 }
                for w in 0..2 {
                    let one = m[d][w].cond(0x5000, 0x4000, good);
                    miss[d][w][0] += one as u64;
                    // the jump is by class, not by role
                    if !good {
                        let two = m[d][w].jump(0x5010, 0x10_0000 + 0x140 * (x.1 as u8) as u64);
                        miss[d][w][1] += (two && !one) as u64;
                    }
                }
            }
        }
    }
    println!("{total} tokens, {:.2} jumps on events per 100 tokens", 100.0 * steps as f64 / total as f64);
    for (d, (name, _)) in sets.iter().enumerate() {
        let p = |x: u64| 100.0 * x as f64 / total as f64;
        println!("{name:24} data-driven steps {:5.2}, others {:5.2}   mispredicted glc {:5.2} (branch {:5.2} jump {:5.2})   big {:5.2} (branch {:5.2} jump {:5.2})", p(inside[d]), p(steps - inside[d]),
            p(miss[d][0][0] + miss[d][0][1]), p(miss[d][0][0]), p(miss[d][0][1]), p(miss[d][1][0] + miss[d][1][1]), p(miss[d][1][0]), p(miss[d][1][1]));
    }
    let name = |r: usize| if r >= 256 { format!("/{}", NAMES[r - 256]) } else { NAMES[r].to_string() };
    for (what, v) in [("all", &by), ("left", &rest)] {
        let mut o: Vec<usize> = (0..512).collect();
        o.sort_by_key(|&r| std::cmp::Reverse(v[r]));
        println!("{what}: {}", o.iter().take(48).map(|&r| format!("{} {:.2}", name(r), 100.0 * v[r] as f64 / total as f64)).collect::<Vec<_>>().join(", "));
    }
}
