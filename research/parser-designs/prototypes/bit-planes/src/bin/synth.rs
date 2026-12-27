//! Smallest formulas over bit planes for sets of kinds. `synth [bits] 'name: 0 2 4 5 | 1 3'...`: numbers of the low four
//! bits (hexadecimal) that belong to the set, behind the bar those that may go either way. Prints an expression over
//! k0..k3 with the least number of two-input operations (and, or, xor, and-not; complements of operands are free).
//! All 32,768 functions of four bits up to complement are found once by combining smaller ones.
#[derive(Clone, Copy)]
struct How {
    size: u8,
    op: u8,
    a: u16,
    b: u16,
}
fn norm(f: u16) -> (u16, bool) {
    if f & 1 != 0 { (!f, true) } else { (f, false) }
}
fn main() {
    let mut t: Vec<Option<How>> = vec![None; 1 << 16];
    let mut levels: Vec<Vec<u16>> = vec![vec![0xAAAA, 0xCCCC, 0xF0F0, 0xFF00]];
    for &v in &levels[0] {
        t[v as usize] = Some(How { size: 0, op: 0, a: 0, b: 0 });
    }
    t[0] = Some(How { size: 0, op: 0, a: 0, b: 0 });
    let mut found = 5;
    while found < 1 << 15 {
        let s = levels.len();
        let mut new = Vec::new();
        for i in 0..=(s - 1) / 2 {
            for &a in &levels[i] {
                for &b in &levels[s - 1 - i] {
                    for (op, x, y) in [(0, a, b), (0, !a, b), (0, a, !b), (0, !a, !b), (1, a, b)] {
                        let f = if op == 1 { x ^ y } else { x & y };
                        let (g, not) = norm(f);
                        if t[g as usize].is_none() {
                            // An and that is set at 0 is stored for its complement, with op 3.
                            t[g as usize] = Some(How { size: s as u8, op: if not { 3 } else { op }, a: x, b: y });
                            new.push(g);
                            found += 1;
                        }
                    }
                }
            }
        }
        levels.push(new);
    }
    eprintln!("functions by size: {:?}", levels.iter().map(Vec::len).collect::<Vec<_>>());
    for arg in std::env::args().skip(1) {
        let (name, rest) = arg.split_once(':').unwrap_or(("", &arg));
        let (yes, either) = rest.split_once('|').unwrap_or((rest, ""));
        let set = |s: &str| s.split_whitespace().fold(0u16, |m, x| m | 1 << u8::from_str_radix(x, 16).unwrap());
        let (yes, either) = (set(yes), set(either));
        // All ways to fill in what may go either way
        let mut best: Option<(u8, u16)> = None;
        let mut sub = either;
        loop {
            let f = yes | sub;
            let size = t[norm(f).0 as usize].unwrap().size;
            if best.is_none_or(|(s, _)| size < s) {
                best = Some((size, f));
            }
            if sub == 0 {
                break;
            }
            sub = (sub - 1) & either;
        }
        let (size, f) = best.unwrap();
        println!("{name}: {size} operations: {}", show(&t, f, 0));
        // Check
        for x in 0..16 {
            assert_eq!(eval(&t, f, x), f >> x & 1 != 0);
        }
    }
}
/// Expression for `f`; `outer` 0 at the top, 1 inside or, 2 inside and, 3 inside xor.
fn show(t: &[Option<How>], f: u16, outer: u8) -> String {
    let (g, not) = norm(f);
    let e = t[g as usize].unwrap();
    if e.size == 0 {
        let name = match g {
            0 => return if not { "all".into() } else { "none".into() },
            0xAAAA => "k0",
            0xCCCC => "k1",
            0xF0F0 => "k2",
            _ => "k3",
        };
        return format!("{}{name}", if not { "!" } else { "" });
    }
    // g is a xor b, a & b, or, for op 3, !(a & b).
    let (a, b, own, sign) = match (e.op, not) {
        (1, _) => (if not { !e.a } else { e.a }, e.b, 3, "^"),
        (3, true) | (0, false) => (e.a, e.b, 2, "&"),
        _ => (!e.a, !e.b, 1, "|"),
    };
    let s = format!("{} {sign} {}", show(t, a, own), show(t, b, own));
    if outer == 0 || outer == own { s } else { format!("({s})") }
}
fn eval(t: &[Option<How>], f: u16, x: u32) -> bool {
    let (g, not) = norm(f);
    let e = t[g as usize].unwrap();
    let v = if e.size == 0 {
        g >> x & 1 != 0
    } else {
        match e.op {
            1 => eval(t, e.a, x) ^ eval(t, e.b, x),
            3 => !(eval(t, e.a, x) && eval(t, e.b, x)),
            _ => eval(t, e.a, x) && eval(t, e.b, x),
        }
    };
    v ^ not
}
