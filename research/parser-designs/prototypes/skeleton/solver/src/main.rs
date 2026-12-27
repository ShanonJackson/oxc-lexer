//! Finds a numbering of token classes and states in which every set the parser asks for is a rectangle
//! over (high nibble, low nibble), so that eight sets cost two shuffles and an `and`.
use std::collections::HashMap;

// Entities with a number of their own. Levels come first, in order.
const LEVELS: &[&str] = &["RP", "RB", "RC", "TT", "COLON", "EOF", "SEMI", "TM", "COMMA", "QUES", "EQ", "ARROW", "OROR", "NULLISH", "ANDAND", "BOR", "XOR", "BAND", "EQL", "REL", "IN", "SHIFT", "ADD", "STAR", "MUL", "POW",
    // no levels, but operators: one range from `EQ` to `YIELD`
    ];
/// Operators outside the levels: one range with them, but anywhere in it.
const OPS2: &[&str] = &["ASOP", "UNOP", "AWAIT", "YIELD", "SIGN"];
const OPENERS: &[&str] = &["LP", "LB", "LC", "TH", "CASE"];
const FREE: &[&str] = &[
    "ASOP", "UNOP", "AWAIT", "YIELD", "TPL", "ID", "SN", "PRIV", "THIS", "SUPER", "CLASS", "FN", "ASYNC", "STATIC", "NEW", "ELSE", "EXPORT", "DO", "VAR", "RETURN", "THROW", "BREAK", "CONTINUE",
    "DEBUGGER", "IF", "FOR", "WHILE", "IMPORT", "WITH", "TRY", "CATCH", "FINALLY", "SWITCH", "SPREAD", "EXTENDS", "DOT", "QDOT", "DEFAULT", "PRE", "ERR",
    // states
    "VALUE", "KEYEND", "BINDEND", "ARROWEND", "BODYD", "BODYE", "BODYM", "SWBODY", "TGTHEAD",
];
const NC: usize = 40;
const NAME: &[&str] = &["ID", "SN", "PRIV"];
const INFIX: &[&str] = &["OROR", "NULLISH", "ANDAND", "BOR", "XOR", "BAND", "EQL", "REL", "IN", "SHIFT", "STAR", "MUL", "POW"];
const KWNV: &[&str] = &["ELSE", "EXPORT", "DO", "VAR", "RETURN", "THROW", "BREAK", "CONTINUE", "DEBUGGER", "IF", "FOR", "WHILE", "YIELD", "IMPORT", "WITH", "TRY", "CATCH", "FINALLY", "SWITCH", "EXTENDS", "CLASS", "FN", "NEW", "IN", "REL", "UNOP", "AWAIT", "CASE"];

fn cat(xs: &[&[&'static str]]) -> Vec<&'static str> { xs.iter().flat_map(|x| x.iter().copied()).collect() }
fn minus(a: &[&'static str], b: &[&'static str]) -> Vec<&'static str> { a.iter().copied().filter(|x| !b.contains(x)).collect() }

struct Plane { name: &'static str, table: usize, one: Vec<usize>, zero: Vec<usize>, weight: i32 }

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }
    fn unit(&mut self) -> f64 { (self.next() >> 11) as f64 / (1u64 << 53) as f64 }
}

/// Bits: a key/label names and colons, b names behind a star, c infix sign and postfix, d function names, e declarations, i `default:`.
#[derive(Clone, Copy, Debug)]
struct Bits { a: u8, b: u8, c: u8, d: u8, e: u8, i: u8 }

fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let seconds: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(20);
    let mut ids: HashMap<&'static str, usize> = HashMap::new();
    let mut names: Vec<String> = Vec::new();
    for n in LEVELS.iter().chain(OPENERS).chain(FREE) { ids.insert(n, names.len()); names.push(n.to_string()); }
    let own = names.len();
    // Derived numbers.
    let derived: Vec<&'static str> = vec!["SIGN", "POST", "MSTAR", "FND", "KCOLON", "DCOLON", "ID_A", "SN_A", "PRIV_A", "ID_B", "SN_B", "PRIV_B", "ID_D", "ID_DE", "ID_E"];
    for n in &derived { ids.insert(n, names.len()); names.push(n.to_string()); }
    let total = names.len();
    let set = |v: &[&'static str]| -> Vec<usize> { v.iter().map(|n| *ids.get(n).unwrap_or_else(|| panic!("{n}"))).collect() };

    let closers: &[&str] = &["RP", "RB", "RC", "TT"];
    let base: Vec<&'static str> = minus(&cat(&[LEVELS, OPENERS, &FREE[..NC], &["SIGN"]]), &["ADD"]);
    let mut planes: Vec<Plane> = Vec::new();
    let mut add = |name: &'static str, table: usize, one: Vec<&'static str>, zero: Vec<&'static str>| {
        let o = set(&one);
        let z: Vec<usize> = set(&zero).into_iter().filter(|x| !o.contains(x)).collect();
        planes.push(Plane { name, table, one: o, zero: z, weight: if name == "P.R2" { 2 } else { 10 } });
    };
    // 0: left neighbour, on base classes
    let ends = cat(&[closers, NAME, &["TPL", "THIS", "SUPER"]]);
    add("P.A", 0, cat(&[&ends, &["LC", "COMMA", "SEMI", "ELSE", "DO", "ASYNC", "STATIC"]]),
        cat(&[INFIX, &["SIGN", "QUES", "COLON", "CASE", "EQ", "ASOP", "ARROW", "UNOP", "AWAIT", "NEW", "YIELD", "SPREAD", "DOT", "QDOT", "PRE", "FN", "KCOLON"]]));
    let before_name = minus(&base, &["IF", "FOR", "WHILE", "WITH", "SWITCH", "TRY", "FINALLY", "CATCH", "ERR", "EOF", "DEBUGGER"]);
    add("P.B", 0, vec!["FN", "LC", "COMMA", "SEMI", "RC", "ASYNC", "STATIC", "YIELD"], vec!["RP", "RB", "TT", "ID", "SN", "PRIV", "TPL", "THIS", "SUPER", "PRE"]);
    add("P.C", 0, cat(&[&ends, &["ASYNC", "STATIC"]]), cat(&[INFIX, OPENERS, &["SIGN", "TM", "COMMA", "SEMI", "COLON", "QUES", "EQ", "ASOP", "ARROW", "UNOP", "AWAIT", "YIELD", "RETURN", "THROW", "ELSE", "DO", "NEW", "SPREAD", "DEFAULT", "EXTENDS", "KCOLON", "BREAK", "CONTINUE", "DEBUGGER"]]));
    add("P.D", 0, vec!["FN"], before_name.clone());
    add("P.E", 0, cat(&[&ends, &["PRE", "SEMI", "LC", "ELSE", "DO", "EXPORT", "DEFAULT"]]),
        cat(&[INFIX, &["SIGN", "LP", "LB", "COMMA", "COLON", "QUES", "CASE", "EQ", "ASOP", "ARROW", "UNOP", "AWAIT", "NEW", "YIELD", "RETURN", "THROW", "SPREAD", "TH", "TM", "KCOLON", "EXTENDS"]]));
    add("P.I", 0, vec!["DEFAULT"], cat(&[&ends, &["PRE", "ASYNC", "STATIC"]]));
    add("P.R", 0, cat(&[KWNV, &["RB", "THIS", "SUPER", "ASYNC", "STATIC"]]), vec!["RP", "ID", "SN", "PRIV", "DEFAULT"]);
    add("P.R2", 0, cat(&[KWNV, &["RB", "THIS", "SUPER", "ASYNC", "STATIC"]]), vec!["RC", "TT", "TPL", "PRE"]);
    add("P.F", 0, vec!["DOT", "QDOT"], minus(&base, &["ERR", "EOF"]));
    // 1: right neighbour, on base classes
    let all = minus(&base, &["ERR"]);
    add("R.A", 1, NAME.to_vec(), all.clone());
    add("R.C", 1, vec!["SIGN", "PRE"], all.clone());
    add("R.E", 1, vec!["FN"], all.clone());
    add("R.I", 1, vec!["COLON"], all.clone());
    add("R.B", 1, vec!["STAR"], all.clone());
    add("R.F", 1, cat(&[KWNV, &["THIS", "SUPER", "ASYNC", "STATIC", "DEFAULT", "SN"]]), vec!["ID", "PRIV", "LP", "LB"]);
    // 2: own class, on base classes
    add("W.EV", 2, vec!["DO", "ASYNC", "STATIC", "IMPORT", "EXPORT", "DEFAULT", "AWAIT", "YIELD"], minus(&all, OPENERS));
    add("W.VAR", 2, vec!["VAR"], all.clone());
    add("W.MARK", 2, vec!["NEW", "THROW", "RETURN", "PRE"], all.clone());
    // 3: state on the left, for the roles
    let names_v: &[&str] = &["ID", "SN", "PRIV", "ID_A", "SN_A", "PRIV_A", "ID_B", "SN_B", "PRIV_B"];
    let ended: &[&str] = &["VALUE", "KEYEND", "BINDEND", "ARROWEND", "TPL", "THIS", "SUPER"];
    let ops: Vec<&'static str> = cat(&[INFIX, &["SIGN", "ADD", "QUES", "EQ", "ASOP", "ARROW", "UNOP", "AWAIT", "NEW", "YIELD", "RETURN", "THROW", "CASE", "TM", "TH", "PRE", "EXTENDS"]]);
    let lists: &[&str] = &["LP", "LB", "LC", "COMMA", "SEMI"];
    let before: Vec<&'static str> = cat(&[names_v, ended, &ops, lists, &["SPREAD", "KCOLON", "DOT", "QDOT", "VAR", "FN", "FND", "CLASS", "ELSE", "DO", "ASYNC", "STATIC", "EXPORT", "IMPORT", "DEFAULT", "BREAK", "CONTINUE", "POST"]]);
    add("L.V", 3, vec!["VAR", "FN", "FND", "CLASS"], before.clone());
    add("L.B", 3, vec!["SPREAD", "KCOLON"], before.clone());
    add("L.DOT", 3, vec!["DOT", "QDOT"], before.clone());
    add("L.S", 3, vec!["LC", "COMMA"], minus(&before, &["LP", "LB", "SEMI", "ID_A", "SN_A", "PRIV_A", "ELSE", "DO"]));
    add("L.FRESH", 3, vec!["LC", "SEMI", "ELSE", "DO", "KCOLON", "DCOLON"], cat(&[names_v, ended, &["POST", "RETURN", "YIELD", "BREAK", "CONTINUE", "DEBUGGER"]]));
    add("L.DONE", 3, cat(&[names_v, ended, &["POST", "BREAK", "CONTINUE", "DEBUGGER"]]),
        cat(&[&ops, lists, &["SPREAD", "KCOLON", "DCOLON", "DOT", "QDOT", "VAR", "FN", "FND", "CLASS", "ELSE", "DO", "ASYNC", "STATIC", "EXPORT", "IMPORT", "DEFAULT"]]));
    add("L.DECL", 3, vec!["KEYEND", "BINDEND"], minus(&cat(&[names_v, ended]), &["KEYEND", "BINDEND", "ARROWEND"]));
    add("L.CTX", 3, cat(&[names_v, ended, lists, &["SPREAD", "KCOLON", "ASYNC", "STATIC", "POST"]]),
        cat(&[&ops, &["DOT", "QDOT", "VAR", "FN", "FND", "CLASS"]]));
    // 4: own class (as stored for the roles) on the right
    let stored: Vec<&'static str> = cat(&[&minus(&all, &OPENERS.to_vec()), &["ADD", "POST", "FND", "DCOLON", "ID_E"]]);
    add("Q.NAME", 4, vec!["ID", "SN", "PRIV"], minus(&stored, &["ID_E"]));
    add("Q.V", 4, vec!["ID", "SN", "PRIV", "ID_E"], stored.clone());
    add("Q.FRESH", 4, vec!["SEMI", "ADD"], stored.clone());
    let start = cat(&[NAME, KWNV, &["THIS", "SUPER", "TPL", "SIGN", "FND", "ASYNC", "STATIC", "ID_E"]]);
    let start = minus(&start, &["IN", "REL", "EXTENDS", "CASE", "CATCH", "FINALLY"]);
    let levels: Vec<&str> = LEVELS.to_vec();
    add("Q.START", 4, start, cat(&[&minus(&levels, &["EOF"]), &["ASOP", "DOT", "QDOT", "EXTENDS", "POST", "DCOLON"]]));
    add("Q.EQ", 4, vec!["EQ"], stored.clone());
    add("Q.CTX", 4, vec!["COMMA", "COLON", "SPREAD", "ID", "SN", "PRIV"], stored.clone());
    drop(add);

    let mut rng = Rng(0x9E3779B97F4A7C15 ^ (seed.wrapping_mul(0xD1342543DE82EF95)));
    for _ in 0..20 { rng.next(); }
    let nl = LEVELS.len();
    let no = OPENERS.len();
    let ix = |n: &str| *ids.get(n).unwrap();
    let (sign, post, fnd, kcolon, dcolon) = (ix("SIGN"), ix("POST"), ix("FND"), ix("KCOLON"), ix("DCOLON"));
    let var_names: Vec<(usize, usize)> = vec![(ix("ID"), 0), (ix("SN"), 1), (ix("PRIV"), 2)];
    let (i_star, i_mstar) = (ix("STAR"), ix("MSTAR"));
    let (ia, ib, id, ide, ie) = (ix("ID_A"), ix("ID_B"), ix("ID_D"), ix("ID_DE"), ix("ID_E"));
    let (i_add, i_pre, i_fn, i_colon) = (ix("ADD"), ix("PRE"), ix("FN"), ix("COLON"));
    let ops2: Vec<usize> = OPS2.iter().map(|n| ix(n)).collect();
    let i_pow = ix("POW");
    const LMAX: u8 = 31;
    let top_op: u8 = std::env::args().nth(3).and_then(|s| s.parse().ok()).unwrap_or(63);
    let first_row1 = LEVELS.iter().position(|&x| x == "ARROW").unwrap();

    let mut wrong: Vec<usize> = Vec::new();
    let mut eval = |code: &mut Vec<u8>, bits: &Bits, detail: bool, wrong: &mut Vec<usize>| -> i32 {
        wrong.clear();
        code[sign] = code[i_add] ^ (1 << bits.c);
        code[post] = code[i_pre] ^ (1 << bits.c);
        code[fnd] = code[i_fn] ^ (1 << bits.e);
        code[i_mstar] = code[i_star] ^ (1 << bits.b);
        code[kcolon] = code[i_colon] ^ (1 << bits.a);
        code[dcolon] = code[i_colon] ^ (1 << bits.i);
        for &(n, j) in &var_names {
            code[ia + j] = code[n] ^ (1 << bits.a);
            code[ib + j] = code[n] ^ (1 << bits.b);
        }
        let idc = code[var_names[0].0];
        code[id] = idc ^ (1 << bits.d);
        code[ide] = idc ^ (1 << bits.d) ^ (1 << bits.e);
        code[ie] = idc ^ (1 << bits.e);
        let mut cost = 0;
        // Uniqueness; ID_E lives in the role lane only, together with the classes.
        let mut seen = [usize::MAX; 256];
        for j in 0..total {
            if j == ie { continue; }
            let c = code[j] as usize;
            if c >= 128 { cost += 50; continue; }
            if seen[c] != usize::MAX {
                cost += 12;
                wrong.push(j);
                wrong.push(seen[c]);
                if detail { println!("  clash {} {} at {c}", names[seen[c]], names[j]); }
            }
            seen[c] = j;
        }
        // Not levels: above every level.
        let pow = code[i_pow];
        let last_op = top_op;
        for &j in &ops2 {
            if code[j] > top_op { cost += 12; wrong.push(j); if detail { println!("  operator {} is among the classes: {}", names[j], code[j]); } }
        }
        for j in nl..total {
            if j == ie || j == dcolon || j == i_mstar || ops2.contains(&j) { continue; }
            // Classes the lexer's kinds map to must lie above all operators, the rest above the levels.
            if code[j] <= if j < nl + no + NC { last_op } else { pow } { cost += 12; wrong.push(j); if detail { println!("  {} is among the operators: {}", names[j], code[j]); } }
        }
        // In the class lane only openers may be as large as the smallest opener.
        let open_min = *code[nl..nl + no].iter().min().unwrap();
        for j in nl + no..total {
            let state = j >= nl + no + NC && j < own;
            if !state && j != ie && code[j] >= open_min { cost += 12; if detail { println!("  {} above the openers: {}", names[j], code[j]); } }
        }
        // `ID_E` must not be a class or state stored in the role lane.
        if seen[code[ie] as usize] != usize::MAX { cost += 6; if detail { println!("  ID_E {} is {}", code[ie], names[seen[code[ie] as usize]]); } }
        for p in &planes {
            let (mut cols, mut rows) = (0u16, 0u8);
            for &o in &p.one { cols |= 1 << (code[o] & 15); rows |= 1 << ((code[o] >> 4) & 7); }
            let mut bad = 0;
            for &z in &p.zero {
                let c = code[z];
                if cols >> (c & 15) & 1 != 0 && rows >> ((c >> 4) & 7) & 1 != 0 {
                    bad += 1;
                    wrong.push(z);
                    if detail { println!("  {}: {} ({}) inside", p.name, names[z], c); }
                }
            }
            cost += bad * p.weight;
        }
        cost
    };

    // `solver 0 0 63 <file>`: check a stored numbering and print the sets as rectangles.
    if let Some(file) = std::env::args().nth(4) {
        let text = std::fs::read_to_string(file).unwrap();
        let mut code = vec![0u8; total];
        for x in text.lines().find(|l| l.contains("RP=")).unwrap().split_whitespace() {
            let (n, v) = x.split_once('=').unwrap();
            code[ix(n)] = v.parse().unwrap();
        }
        let one = |x: u8| x.trailing_zeros() as u8;
        let bits = Bits { a: one(code[ix("COLON")] ^ code[kcolon]), b: one(code[i_star] ^ code[i_mstar]), c: one(code[i_add] ^ code[sign]), d: one(code[ix("ID")] ^ code[id]), e: one(code[i_fn] ^ code[fnd]), i: one(code[i_colon] ^ code[dcolon]) };
        println!("cost {} {bits:?}", eval(&mut code, &bits, true, &mut wrong));
        println!("BITS a={} b={} c={} d={} e={} i={}", bits.a, bits.b, bits.c, bits.d, bits.e, bits.i);
        for p in &planes {
            let (mut cols, mut rows) = (0u16, 0u8);
            for &o in &p.one { cols |= 1 << (code[o] & 15); rows |= 1 << (code[o] >> 4); }
            println!("PLANE {} {cols} {rows}", p.name);
        }
        println!("{}", (0..total).map(|j| format!("{}={}", names[j], code[j])).collect::<Vec<_>>().join(" "));
        return;
    }
    let begin = std::time::Instant::now();
    let mut best_cost = i32::MAX;
    let mut best: Option<(Vec<u8>, Bits)> = None;
    let mut restarts = 0;
    while begin.elapsed().as_secs() < seconds && best_cost > 0 {
        restarts += 1;
        // Bits: a and c from {5, 6}, i 4 or above, the rest below.
        let mut low = [0u8, 1, 2, 3, 4];
        for i in (1..5).rev() { low.swap(i, rng.below(i + 1)); }
        let (a, c) = (6, 5);
        let mut bits = Bits { a, b: low[0], c, d: low[1], e: low[2], i: low[3] };
        let mut idle = low[4];
        // Levels: increasing in 1..32, `QUES` and all before it below 16.
        let mut code = vec![0u8; total];
        let mut slots: Vec<u8> = (1..=LMAX).collect();
        slots.truncate(9);
        let semi = LEVELS.iter().position(|&x| x == "SEMI").unwrap();
        while slots.len() > semi { let j = rng.below(slots.len()); slots.remove(j); }
        for j in 0..semi { code[j] = slots[j]; }
        // `;` and `+` in one column.
        for j in semi..nl { code[j] = 10 + (j - semi) as u8; }
        // Everything else: a random permutation of the numbers above.
        let mut pool: Vec<u8> = (LMAX + 1..128).collect();
        for i in (1..pool.len()).rev() { let j = rng.below(i + 1); pool.swap(i, j); }
        for (j, &p) in (nl..own).zip(&pool) { code[j] = p; }
        let mut spare: Vec<u8> = pool[own - nl..].to_vec();
        let mut cost = eval(&mut code, &bits, false, &mut wrong);
        let steps = 1_500_000;
        for step in 0..steps {
            let temp = 9.0 * (1.0 - step as f64 / steps as f64).powi(2) + 0.6;
            let kind = rng.below(100);
            let (saved_bits, saved_idle) = (bits, idle);
            let mut undo: Vec<(usize, u8)> = Vec::new();
            let mut spare_undo: Option<(usize, u8)> = None;
            let pick = |rng: &mut Rng, wrong: &[usize]| -> usize {
                if !wrong.is_empty() && rng.below(2) == 0 {
                    let mut w = wrong[rng.below(wrong.len())];
                    if w == post { w = i_pre; }
                    if w == fnd { w = i_fn; }
                    if w >= ia && w < ia + 3 { w = var_names[w - ia].0; }
                    if w >= ib && w < ib + 3 { w = var_names[w - ib].0; }
                    if w == id || w == ide || w == ie { w = var_names[0].0; }
                    if w >= nl && w < own { return w; }
                }
                nl + rng.below(own - nl)
            };
            if kind < 55 {
                let (x, y) = (pick(&mut rng, &wrong), nl + rng.below(own - nl));
                undo.push((x, code[x]));
                undo.push((y, code[y]));
                code.swap(x, y);
            } else if kind < 88 {
                let x = pick(&mut rng, &wrong);
                let s = rng.below(spare.len());
                undo.push((x, code[x]));
                spare_undo = Some((s, spare[s]));
                std::mem::swap(&mut code[x], &mut spare[s]);
            } else if kind < 98 {
                // Move a level into a gap next to it.
                let x = rng.below(6);
                let lo = if x == 0 { 1 } else { code[x - 1] + 1 };
                let hi = if x + 1 == nl { LMAX } else { code[x + 1] - 1 };
                let hi = if x <= first_row1 { hi.min(15) } else { hi };
                if hi < lo { continue; }
                undo.push((x, code[x]));
                code[x] = lo + rng.below((hi - lo + 1) as usize) as u8;
            } else {
                let mut v = [bits.b, bits.d, bits.e, bits.i, idle];
                let (x, y) = (rng.below(5), rng.below(5));
                v.swap(x, y);
                (bits.b, bits.d, bits.e, bits.i, idle) = (v[0], v[1], v[2], v[3], v[4]);
            }
            let now = eval(&mut code, &bits, false, &mut wrong);
            let level_bad = code[first_row1] > 15;
            if !level_bad && (now <= cost || rng.unit() < ((cost - now) as f64 / temp).exp()) {
                cost = now;
                if cost < best_cost {
                    best_cost = cost;
                    best = Some((code.clone(), bits));
                    if cost == 0 { break; }
                }
            } else {
                for (x, c) in undo.into_iter().rev() { code[x] = c; }
                if let Some((s, v)) = spare_undo { spare[s] = v; }
                bits = saved_bits;
                idle = saved_idle;
            }
        }
    }
    let (mut code, bits) = best.unwrap();
    println!("seed {seed}: cost {best_cost} after {restarts} restarts, {bits:?}");
    eval(&mut code, &bits, true, &mut wrong);
    let mut order: Vec<usize> = (0..total).collect();
    order.sort_by_key(|&j| code[j]);
    println!("{}", order.iter().map(|&j| format!("{}={}", names[j], code[j])).collect::<Vec<_>>().join(" "));
}
