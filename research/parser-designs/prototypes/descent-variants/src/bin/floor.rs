//! `floor <files>`: how many decisions does a descent have to take, and how many of them does a branch predictor miss?
//! The true roles (from `rd`) give the sequence of grammar steps. Every design reduces it to the steps where control has
//! to choose; a step is modelled as one indirect jump per decision with history, the best a dispatch can do.
use lab::input::{collect, load};
use lab::parsers::all;
use lab::predict::Model;
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn leaf(r: u8) -> bool {
    matches!(r, REF | LIT | THIS)
}

fn main() {
    let every = std::env::var("EVERY").ok().and_then(|c| c.parse().ok()).unwrap_or(8);
    let files = collect(std::env::args().skip(1));
    let mut tokens = Tokens::new();
    let mut p = all().into_iter().find(|p| p.name() == "rd").unwrap();
    let mut out = Out::with_len(1 << 21);
    const D: usize = 14;
    let names = [
        "every token", "operands `a`", "+ chains `a.b.c`", "+ flat calls, indexes", "+ unary", "+ `op a`, nothing waits", "+ `= a` `: a` `, a` in lists",
        "+ ends as data", "+ whole simple statements",
        "flat, all near operators", "+ brackets of such", "+ near `=` to a name", "+ near `: value`", "+ return, var as above",
    ];
    let mut m: Vec<[Model; 2]> = (0..D).map(|_| [Model::new(false), Model::new(true)]).collect();
    let mut steps = [0u64; D];
    let mut miss = [[0u64; 2]; D];
    let mut by = vec![[[0u64; 2]; 256]; D];
    let mut total = 0u64;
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
        let raw = &out.role[..n];
        let mut r: Vec<u8> = raw.iter().map(|&r| NORM[r as usize]).collect();
        r.extend([NONE; 16]);
        let link = &out.link;
        let level = |i: usize| if (18..32).contains(&raw[i]) || raw[i] == BIN { BINLV[t.kinds[i] as usize] } else { 0 };
        // A step per token: its role, closers by their opener
        let step: Vec<u8> = (0..n).map(|i| if r[i] == CLOSE { r[link[i] as usize] ^ 0x40 } else { r[i] }).collect();
        for d in 0..D {
            let mut keep = vec![true; n + 16];
            if d >= 1 {
                for i in 0..n {
                    if leaf(r[i]) { keep[i] = false }
                }
            }
            if d >= 2 {
                for i in 0..n {
                    if r[i] == DOT || r[i] == NAME { keep[i] = false }
                }
            }
            if d >= 3 {
                // `()`, `(a)`, `(a.b)`, `(a.b.c)` behind an operand
                for i in 0..n {
                    if matches!(r[i], CALL | INDEX) {
                        let e = link[i] as usize;
                        if e - i <= 6 && (i + 1..e).all(|j| !keep[j]) {
                            keep[i] = false;
                            keep[e] = false;
                        }
                    }
                }
            }
            if d >= 4 {
                for i in 0..n {
                    if matches!(r[i], UNARY) && !keep[i + 1] && (i + 1..(link[i] as usize).min(n)).all(|j| !keep[j]) { keep[i] = false }
                }
            }
            if d >= 5 {
                // An operator whose right side is a complete operand and that ends nothing on its left
                let mut before = NONE; // the last step kept or absorbed that is not an operand
                let mut lv = 0;
                let k = keep.clone();
                for i in 0..n {
                    if !k[i] { continue }
                    let l = level(i);
                    if l > 0 {
                        let e = link[i] as usize;
                        let free = matches!(before, CALL | NEWARGS | INDEX | GROUP | ARRAY | HEAD | SEP | DSEP | SEQ | ASSIGN | INIT | RETURN | PROP_COLON | COND_Q | COND_C | SEMI | BLOCK | FNBODY) || lv > 0 && lv < l;
                        if free && (i + 1..e.min(n)).all(|j| !k[j]) { keep[i] = false }
                    }
                    before = r[i];
                    lv = l;
                }
            }
            if d >= 6 {
                let k = keep.clone();
                for i in 0..n {
                    let e = link[i] as usize;
                    match r[i] {
                        ASSIGN | INIT | PROP_COLON | SEP if e > i && (i + 1..e.min(n)).all(|j| !k[j]) => keep[i] = false,
                        KEY | BIND => keep[i] = false,
                        _ => {}
                    }
                }
            }
            if d >= 8 {
                // `return`, `var` with everything up to the semicolon absorbed; the semicolon tells the length
                let k = keep.clone();
                for i in 0..n {
                    if matches!(r[i], RETURN | VAR | THROW) {
                        let e = link[i] as usize;
                        if e > i + 1 && e <= n && r[e - 1] == SEMI && (i + 1..e - 1).all(|j| !k[j]) { keep[i] = false }
                    }
                }
            }
            if d >= 9 {
                keep.fill(true);
                let near = |i: usize| (link[i] as usize).wrapping_sub(i) <= 12;
                for i in 0..n {
                    keep[i] = !(leaf(r[i]) || r[i] == DOT || r[i] == NAME || matches!(r[i], KEY | BIND) || matches!(raw[i], 18..32 | BIN | UNARY) && near(i));
                }
                for i in 0..n {
                    if matches!(r[i], CALL | INDEX) {
                        let e = link[i] as usize;
                        if e - i <= 6 && (i + 1..e).all(|j| !keep[j]) { keep[i] = false; keep[e] = false }
                    }
                }
                if d >= 11 {
                    for i in 1..n {
                        if matches!(r[i], ASSIGN | INIT) && near(i) && matches!(r[i - 1], REF | NAME | BIND) { keep[i] = false }
                        if d >= 12 && r[i] == PROP_COLON && near(i) { keep[i] = false }
                    }
                }
                if d >= 10 {
                    // a bracket within reach whose content needs no decision: one step for all of it
                    for i in 0..n {
                        if matches!(r[i], CALL | INDEX | ARRAY | GROUP | NEWARGS | HEAD) && keep[i] && near(i) {
                            let e = link[i] as usize;
                            if (i + 1..e).all(|j| !keep[j] || matches!(r[j], SEP | SEQ)) {
                                for j in i + 1..=e { keep[j] = false }
                            }
                        }
                    }
                }
                if d >= 13 {
                    for i in 0..n {
                        if matches!(r[i], RETURN | VAR | THROW) {
                            let e = link[i] as usize;
                            if e > i + 1 && e <= n && r[e - 1] == SEMI && (i + 1..e - 1).all(|j| !keep[j]) { keep[i] = false }
                        }
                    }
                }
            }
            let mut at = 0x1000u64;
            for i in 0..n {
                if !keep[i] { continue }
                let mut s = step[i];
                if d >= 10 && matches!(r[i], CALL | INDEX | ARRAY | GROUP | NEWARGS | HEAD) && !keep[link[i] as usize] { s ^= 0x55 }
                if d >= 7 && matches!(r[i], CLOSE) && matches!(r[link[i] as usize], CALL | INDEX | GROUP | ARRAY | NEWARGS) || d >= 7 && matches!(r[i], SEP | BIN) { s = SEP }
                let to = 0x10_0000 + 0x140 * s as u64;
                steps[d] += 1;
                for w in 0..2 {
                    let x = m[d][w].jump(at, to) as u64;
                    miss[d][w] += x;
                    if w == 0 { by[d][s as usize][1] += x; by[d][s as usize][0] += 1 }
                }
                at = to + 0x33;
            }
        }
    }
    println!("{total} tokens; per 100 tokens: steps with a choice, mispredicted by the calibrated and by the idealised predictor");
    for d in 0..D {
        println!("{:30} {:6.2}  {:6.2} {:6.2}   {:4.1}% per step", names[d], 100.0 * steps[d] as f64 / total as f64, 100.0 * miss[d][0] as f64 / total as f64,
            100.0 * miss[d][1] as f64 / total as f64, 100.0 * miss[d][0] as f64 / steps[d] as f64);
    }
    if std::env::var("BY").is_ok() {
        for d in 0..D {
            let mut v: Vec<usize> = (0..256).collect();
            v.sort_by_key(|&s| std::cmp::Reverse(by[d][s][1]));
            println!("{}", names[d]);
            for s in &v[..14] {
                println!("     {:14} {:6.2} {:6.2}", format!("{}{}", NAMES[*s ^ if NAMES[*s] == "?" { 0x40 } else { 0 }], if NAMES[*s] == "?" { " end" } else { "" }), 100.0 * by[d][*s][0] as f64 / total as f64, 100.0 * by[d][*s][1] as f64 / total as f64);
            }
        }
    }
}

static BINLV: [u8; 256] = {
    use lab::kinds::*;
    let mut t = [1u8; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = match i as u8 {
            Nullish | PipePipe => 1,
            AmpAmp => 2,
            Pipe => 3,
            Caret => 4,
            Amp => 5,
            EqEq | EqEqEq | BangEq | BangEqEq => 6,
            Lt | Le | Gt | Ge | KwInstanceof | KwIn => 7,
            LShift | RShift | URShift => 8,
            Plus | Minus => 9,
            Star | Slash | Percent => 10,
            StarStar => 11,
            _ => 1,
        };
        i += 1;
    }
    t
};
