//! How much does a token's role, and the distance its link spans, still leave open once a window around the token is
//! known? `entropy <test path>... -- <training path>...`
//! For every kind of context: cross-entropy in bits per token of the test files under counts from the training files
//! (a context never seen falls back to the next smaller one), and how often the most frequent answer is wrong.
use lab::auto::{Auto, entries};
use lab::input::{collect, load};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes::{self as c, COLS};
use oxc_lexer::Tokens;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default)]
struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }
    fn write(&mut self, b: &[u8]) {
        for x in b {
            self.write_u64(*x as u64);
        }
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(23) ^ x).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}
type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;

struct File {
    kind: Vec<u8>,
    role: Vec<u8>,
    /// Role of the innermost open bracket.
    frame: Vec<u8>,
    /// Role of the bracket a closer in front of the token closed, else 0.
    closed: Vec<u8>,
    state: Vec<u16>,
    span: Vec<u8>,
    nl: Vec<u8>,
}

fn read(paths: &[String]) -> Vec<File> {
    let mut auto = Auto::default();
    let mut files = Vec::new();
    for p in collect(paths.iter().cloned()) {
        let input = load(&p);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        if t.n < 8 || t.n > 8_000_000 {
            continue;
        }
        let mut out = Out::with_len(t.n);
        if auto.parse(&t, &mut out).is_err() {
            continue;
        }
        let v = entries(&auto, t.n);
        let snap = auto.snapshot(&out, t.n);
        let n = t.n;
        let role: Vec<u8> = (0..n).map(|i| NORM[out.role[i] as usize]).collect();
        let mut frame = vec![0u8; n];
        let mut closed = vec![0u8; n];
        let mut stack: Vec<u8> = vec![1];
        let mut last = 0u8;
        for i in 0..n {
            frame[i] = *stack.last().unwrap();
            closed[i] = last;
            last = 0;
            let x = (v[i] % COLS as u32) as u8;
            if (c::LP..=c::QUES).contains(&x) {
                stack.push(role[i]);
            } else if (c::RP..=c::COLC).contains(&x) {
                last = stack.pop().unwrap();
                if stack.is_empty() {
                    stack.push(1);
                }
            }
        }
        let nl = (0..n).map(|i| (i == 0 || lab::lean::breaks(&t, i)) as u8).collect();
        files.push(File {
            kind: (0..n).map(|i| kind(t.kinds[i])).collect(),
            role,
            frame,
            closed,
            state: v[..n].iter().map(|e| (e / COLS as u32) as u16).collect(),
            span: snap[3].clone(),
            nl,
        });
    }
    files
}

/// Kinds that no parser needs to tell apart, folded.
fn kind(k: u8) -> u8 {
    use lab::kinds as k;
    match k {
        k::IdentEscaped | k::KwAs | k::KwAccessor | k::KwUsing => k::Ident,
        k::StringCooked | k::Number | k::BigInt | k::Decimal | k::Float | k::Binary | k::Octal | k::Hex => k::String,
        k::KwNull | k::KwTrue | k::KwFalse => k::KwTrue,
        k::KwTypeof | k::KwVoid | k::KwDelete => k::KwVoid,
        k::PlusEq | k::MinusEq | k::StarEq | k::StarStarEq | k::SlashEq | k::PercentEq | k::AmpEq | k::AmpAmpEq | k::PipeEq
        | k::PipePipeEq | k::CaretEq | k::LShiftEq | k::RShiftEq | k::URShiftEq | k::NullishEq => k::PlusEq,
        k::Lt | k::Le | k::Gt | k::Ge => k::Lt,
        k::EqEq | k::EqEqEq | k::BangEq | k::BangEqEq => k::EqEq,
        k::LShift | k::RShift | k::URShift => k::LShift,
        x => x,
    }
}

type Ctx = fn(&File, usize) -> u64;
fn w(f: &File, i: usize, from: isize, to: isize) -> u64 {
    let mut h = 0u64;
    for d in from..=to {
        let j = i as isize + d;
        let x = if j < 0 || j as usize >= f.kind.len() { 250 } else { f.kind[j as usize] };
        h = h << 8 | x as u64;
    }
    h
}
fn mix(a: u64, b: u64) -> u64 {
    (a ^ (b.wrapping_add(1)).wrapping_mul(0x9E37_79B9_7F4A_7C15)).wrapping_mul(0xD6E8_FEB8_6659_FD93)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let at = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let test = read(&args[..at]);
    let train = read(&args[(at + 1).min(args.len())..]);
    let sum = |v: &[File]| v.iter().map(|f| f.kind.len()).sum::<usize>();
    println!("test {} tokens, training {} tokens", sum(&test), sum(&train));
    let contexts: Vec<(&str, Ctx)> = vec![
        ("nothing", |_, _| 0),
        ("the kind", |f, i| w(f, i, 0, 0)),
        ("0..+1", |f, i| w(f, i, 0, 1)),
        ("-1..0", |f, i| w(f, i, -1, 0)),
        ("-1..+1", |f, i| w(f, i, -1, 1)),
        ("-2..+1", |f, i| w(f, i, -2, 1)),
        ("-2..+2", |f, i| w(f, i, -2, 2)),
        ("-3..+3", |f, i| w(f, i, -3, 3)),
        ("-7..0", |f, i| w(f, i, -7, 0)),
        ("-5..+2", |f, i| w(f, i, -5, 2)),
        ("0..0 and frame", |f, i| mix(w(f, i, 0, 0), f.frame[i] as u64)),
        ("-1..+1 and frame", |f, i| mix(w(f, i, -1, 1), f.frame[i] as u64)),
        ("-1..+1, frame, closed", |f, i| mix(mix(w(f, i, -1, 1), f.frame[i] as u64), f.closed[i] as u64)),
        ("-2..+1, frame, closed", |f, i| mix(mix(w(f, i, -2, 1), f.frame[i] as u64), f.closed[i] as u64)),
        ("-2..+1, frame, closed, line", |f, i| mix(mix(w(f, i, -2, 1), f.frame[i] as u64), (f.closed[i] as u64) << 1 | f.nl[i] as u64)),
        ("-3..+2, frame, closed", |f, i| mix(mix(w(f, i, -3, 2), f.frame[i] as u64), f.closed[i] as u64)),
        ("the kind and the state", |f, i| mix(w(f, i, 0, 0), f.state[i] as u64)),
        ("0..+1 and the state", |f, i| mix(w(f, i, 0, 1), f.state[i] as u64)),
    ];
    let targets: Vec<(&str, fn(&File, usize) -> u8)> = vec![
        ("role", |f, i| f.role[i]),
        ("role of openers", |f, i| if matches!(f.role[i], 128..=153) { f.role[i] } else { 0 }),
        ("distance to the end, up to 12", |f, i| f.span[i]),
        ("next kind", |f, i| f.kind.get(i + 1).copied().unwrap_or(0)),
    ];
    for (tn, target) in &targets {
        println!("{tn}: bits per token, share of tokens where the likeliest answer is wrong (in %), contexts seen in training");
        // The fallback for unseen contexts is the plain distribution given the kind.
        let count = |ctx: Ctx| {
            let mut m: Map<(u64, u8), u32> = Map::default();
            let mut t: Map<u64, (u32, u32)> = Map::default();
            for f in &train {
                for i in 0..f.kind.len() {
                    let h = ctx(f, i);
                    let e = m.entry((h, target(f, i))).or_default();
                    *e += 1;
                    let x = t.entry(h).or_default();
                    x.0 += 1;
                    x.1 += (*e == 1) as u32;
                }
            }
            let mut best: Map<u64, (u32, u8)> = Map::default();
            for (&(h, r), &n) in &m {
                let b = best.entry(h).or_default();
                if (n, r) > *b {
                    *b = (n, r);
                }
            }
            (m, t, best)
        };
        let base = count(|f, i| w(f, i, 0, 0));
        for (name, ctx) in &contexts {
            let (m, t, best) = count(*ctx);
            let (mut bits, mut wrong, mut n, mut unseen) = (0f64, 0usize, 0usize, 0usize);
            // Witten-Bell: what was never seen in a context gets the share (different answers) / (answers + different ones).
            let p0 = |k: u64, r: u8| -> f64 {
                let (n, d) = base.1.get(&k).copied().unwrap_or((0, 0));
                let c = base.0.get(&(k, r)).copied().unwrap_or(0);
                if n == 0 { 1.0 / 120.0 } else { (c as f64 + d as f64 / 120.0) / (n + d) as f64 }
            };
            for f in &test {
                for i in 0..f.kind.len() {
                    let h = ctx(f, i);
                    let r = target(f, i);
                    let k = w(f, i, 0, 0);
                    let p = match t.get(&h) {
                        Some(&(n, d)) => (m.get(&(h, r)).copied().unwrap_or(0) as f64 + d as f64 * p0(k, r)) / (n + d) as f64,
                        None => p0(k, r),
                    };
                    bits -= p.log2();
                    let b = best.get(&h).or_else(|| base.2.get(&k)).map_or(0, |b| b.1);
                    wrong += (b != r) as usize;
                    unseen += !t.contains_key(&h) as usize;
                    n += 1;
                }
            }
            println!("  {name:<30} {:>7.4} {:>7.3} {:>9}   unseen {:.3}%", bits / n as f64, 100.0 * wrong as f64 / n as f64, t.len(), 100.0 * unseen as f64 / n as f64);
        }
    }
}
