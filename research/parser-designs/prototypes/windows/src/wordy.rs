//! The automaton, one step per word of tokens instead of one per token.
//!
//! 1. `letters` cuts the tokens into words of up to 8, by looking at neighbouring tokens only, and marks the last token of
//!    each word.
//! 2. `run_words`: a word's tokens are the key of a dictionary. It holds what the word does to the automaton's state, for
//!    the states in front of it that occur in other people's code, and the roles that follow. A step reads the state from
//!    memory by depth, looks up the word, looks up (what the word does, state), and writes roles, levels and states with
//!    three stores. Words or states that are missing are run token by token (`slow`), so the result is always the
//!    automaton's.
//! 3. The rest of the parser as in auto.rs.
//!
//! The dictionary is learned from packages that are not in the benchmark; see src/bin/dict.rs.
use super::*;
use crate::cutrule::{closer, opener as opens};
use std::collections::HashMap;

/// Class, top bit set on the last token of a word.
pub const L: usize = LANE0 + 8 * STRIDE;
/// Level | (14 - bound) << 4.
pub const X: usize = LANE0 + 9 * STRIDE;
const TAB: usize = LANE0 + 10 * STRIDE;
/// Single steps for words that are not in the dictionary, like `TABLE` but with states counted, not scaled.
const STEP: usize = TAB;
/// Words: key, start of the state row, start of the role rows.
const WORDS: usize = STEP + MAX_STATES * c::COLS * 8;
pub const WORD_BITS: u32 = if cfg!(feature = "wide") { 17 } else { 13 };
/// By state row plus state: state here, state of the bracket opened, role row, the state again as a check.
const NEXTS: usize = WORDS + (16 << WORD_BITS);
const NEXT_MAX: usize = 1 << 17;
/// 8 roles, then 8 levels.
const ROLES: usize = NEXTS + NEXT_MAX * 8;
const ROLE_MAX: usize = 1 << 17;
pub const TABLES: usize = MAX_STATES * c::COLS * 8 + (16 << WORD_BITS) + NEXT_MAX * 8 + ROLE_MAX * 16 + 64;
const HIGH: u64 = 0x8080_8080_8080_8080;
const SHIFT: u32 = 64 - WORD_BITS - 4;

fn path() -> String {
    std::env::var("DICT").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/dict.bin").into())
}
pub struct Dict {
    pub behind: [u8; 16],
    pub front: [u8; 16],
    /// Key, state in the order of the generated automaton, how often.
    pub pairs: Vec<(u64, u16, u32)>,
}
impl Dict {
    pub fn load() -> Option<&'static Dict> {
        static D: OnceLock<Option<Dict>> = OnceLock::new();
        D.get_or_init(|| {
            let v = std::fs::read(path()).ok()?;
            let pairs = v[32..].chunks_exact(14).map(|x| (u64::from_le_bytes(x[..8].try_into().unwrap()), u16::from_le_bytes([x[8], x[9]]), u32::from_le_bytes(x[10..].try_into().unwrap()))).collect();
            Some(Dict { behind: v[..16].try_into().unwrap(), front: v[16..32].try_into().unwrap(), pairs })
        })
        .as_ref()
    }
    pub fn save(&self, path: &str) {
        let mut v = [self.behind, self.front].concat();
        for (k, s, n) in &self.pairs {
            v.extend(k.to_le_bytes());
            v.extend(s.to_le_bytes());
            v.extend(n.to_le_bytes());
        }
        std::fs::write(path, v).unwrap();
    }
}
/// Frequent states first. `order[new] = old`.
pub fn order(n: usize) -> Option<Vec<usize>> {
    let d = Dict::load()?;
    let mut count = vec![0u64; n];
    for p in &d.pairs {
        count[p.1 as usize] += p.2 as u64;
    }
    let mut order: Vec<usize> = (1..n).collect();
    order.sort_by_key(|&s| std::cmp::Reverse(count[s]));
    order.insert(0, 0);
    Some(order)
}

/// The filled tables, copied into each arena.
struct Built {
    step: Vec<u64>,
    words: Vec<[u64; 2]>,
    nexts: Vec<u64>,
    roles: Vec<[u64; 2]>,
    mul: u64,
    about: String,
}
pub fn letters_of(mut k: u64) -> Vec<u8> {
    let mut w = Vec::new();
    loop {
        w.push(k as u8 & 0x7F);
        if k & 0x80 != 0 || w.len() == 8 {
            return w;
        }
        k >>= 8;
    }
}
fn built() -> Option<&'static Built> {
    static T: OnceLock<Option<Built>> = OnceLock::new();
    T.get_or_init(|| Some(build(Dict::load()?))).as_ref()
}
fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|c| c.parse().ok()).unwrap_or(default)
}
fn build(dict: &Dict) -> Built {
    let m = machine();
    let a = &m.a;
    let n = a.steps.len();
    let mut to = vec![0u16; n];
    for (new, &old) in order(n).unwrap().iter().enumerate() {
        to[old] = new as u16;
    }
    let x4 = |x: u8, raw: u8| {
        let role = if raw >= SPECIAL { m.special[(raw - SPECIAL) as usize].0 } else { raw };
        if role == ERROR { 0 } else { c::level(x, role) | (14 - c::bound(x, role)) << 4 }
    };
    let mut step = vec![0u64; n * c::COLS];
    for (s, row) in a.steps.iter().enumerate() {
        for (x, e) in row.iter().enumerate() {
            let (here, below) = if opens(x as u8) { (e.cont, e.next) } else { (e.next, 0) };
            step[s * c::COLS + x] = here as u64 | (below as u64) << 16 | (e.role as u64) << 32 | (x4(x as u8, e.role) as u64) << 40;
        }
    }
    // What a word does: states of the frames it leaves open, roles.
    let run = |s: usize, w: &[u8]| -> Option<([u16; 2], [u64; 2])> {
        let mut stack = vec![s as u16];
        let mut out = [0u64; 2];
        for (j, &x) in w.iter().enumerate() {
            let e = a.steps[*stack.last()? as usize][x as usize];
            if e.role == ERROR {
                return None;
            }
            out[0] |= (e.role as u64) << (8 * j);
            out[1] |= (x4(x, e.role) as u64) << (8 * j);
            if closer(x) {
                stack.pop();
            } else if opens(x) {
                *stack.last_mut().unwrap() = e.cont;
                stack.push(e.next);
            } else {
                *stack.last_mut().unwrap() = e.next;
            }
        }
        (stack.len() <= 2).then(|| ([stack.first().copied().unwrap_or(0), stack.get(1).copied().unwrap_or(0)], out))
    };
    let mut total: HashMap<u64, u64> = HashMap::new();
    let mut all = 0u64;
    for &(k, _, c) in &dict.pairs {
        *total.entry(k).or_default() += c as u64;
        all += c as u64;
    }
    let mut words: Vec<(u64, u64)> = total.into_iter().map(|(k, c)| (c, k)).collect();
    words.sort_unstable_by(|a, b| b.cmp(a));
    words.truncate(env("MOST_WORDS", 6000));
    // The multiplier that loses least to collisions.
    let mut mul = 0;
    let mut best = u64::MAX;
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    for _ in 0..env("SEEDS", 300) {
        seed = seed.wrapping_mul(0xD134_2543_DE82_EF95).wrapping_add(0x2545_F491_4F6C_DD1D);
        let t = (seed ^ seed >> 29) | 1;
        let mut used = vec![false; 1 << WORD_BITS];
        let mut lost = 0;
        for &(c, k) in &words {
            if std::mem::replace(&mut used[(k.wrapping_mul(t) >> (64 - WORD_BITS)) as usize], true) {
                lost += c;
                if lost >= best {
                    break;
                }
            }
        }
        if lost < best {
            (best, mul) = (lost, t);
        }
    }
    let mut table = vec![[u64::MAX, 0u64]; 1 << WORD_BITS];
    let mut kept: HashMap<u64, usize> = HashMap::new();
    let mut classes: HashMap<Vec<(u16, [u16; 2], u8)>, usize> = HashMap::new();
    // Per class of words the states that occur, with their numbers.
    let mut rows: Vec<(HashMap<u16, u64>, Vec<(u16, [u16; 2], u8)>)> = Vec::new();
    let mut roles: Vec<[u64; 2]> = Vec::new();
    let mut place: Vec<(usize, usize)> = Vec::new(); // slot, class
    for &(_, k) in &words {
        let slot = (k.wrapping_mul(mul) >> (64 - WORD_BITS)) as usize;
        if table[slot][0] != u64::MAX {
            continue;
        }
        let w = letters_of(k);
        let mut variants: Vec<[u64; 2]> = Vec::new();
        let mut f = Vec::new();
        for s in 1..n {
            if let Some((st, r)) = run(s, &w) {
                let v = variants.iter().position(|x| *x == r).unwrap_or_else(|| {
                    variants.push(r);
                    variants.len() - 1
                });
                f.push((s as u16, st, v as u8));
            }
        }
        if f.is_empty() || roles.len() + variants.len() > ROLE_MAX {
            continue;
        }
        let i = rows.len();
        let class = *classes.entry(f.clone()).or_insert(i);
        if class == i {
            rows.push((HashMap::new(), f));
        }
        table[slot] = [k, (roles.len() as u64 * 2) << 32];
        kept.insert(k, class);
        place.push((slot, class));
        roles.extend(variants);
    }
    let mut hit = 0u64;
    for &(k, s, c) in &dict.pairs {
        if let Some(&class) = kept.get(&k) {
            *rows[class].0.entry(to[s as usize]).or_default() += c as u64;
            hit += c as u64;
        }
    }
    // Pack the rows into one array: a row goes where all its states find a free place.
    let mut by: Vec<usize> = (0..rows.len()).collect();
    by.sort_by_key(|&r| std::cmp::Reverse(rows[r].0.values().sum::<u64>()));
    let mut nexts = vec![0xFFFF_0000_0000_0000u64; NEXT_MAX];
    let mut base = vec![0usize; rows.len()];
    let mut used_base = vec![false; NEXT_MAX];
    let mut end = 0;
    let mut pairs = 0;
    let most_pairs = env("MOST_PAIRS", 40000);
    for r in by {
        let mut states: Vec<u16> = rows[r].0.keys().copied().collect();
        states.sort_unstable();
        if pairs + states.len() > most_pairs {
            states.clear();
        }
        pairs += states.len();
        let at = (0..NEXT_MAX - n).find(|&b| !used_base[b] && states.iter().all(|&s| nexts[b + s as usize] >> 48 == 0xFFFF)).expect("room");
        used_base[at] = true;
        base[r] = at;
        for &s in &states {
            let &(_, st, v) = rows[r].1.iter().find(|x| x.0 == s).expect("a state the word cannot stand behind");
            nexts[at + s as usize] = st[0] as u64 | (st[1] as u64) << 16 | (v as u64 * 2) << 32 | (s as u64) << 48;
            end = end.max(at + s as usize);
        }
    }
    for (slot, class) in place {
        table[slot][1] |= base[class] as u64;
    }
    let about = format!(
        "{} words of {} kept ({:.2}% of steps lost to collisions), {} classes of words, {pairs} pairs in {} places, {} rows of roles; {:.2}% of the training steps in the dictionary",
        kept.len(), words.len(), 100.0 * best as f64 / all as f64, rows.len(), end + 1, roles.len(), 100.0 * hit as f64 / all as f64
    );
    Built { step, words: table, nexts, roles, mul, about }
}

#[derive(Default)]
pub struct Words {
    ready: bool,
    mul: u64,
    starts: Vec<u64>,
    ends: Vec<u64>,
    sums: Vec<u32>,
    /// Streams, 0 for the usual choice.
    pub streams: usize,
    pub total: usize,
    pub slow: usize,
}
const MAX_STREAMS: usize = 6;

impl Auto {
    pub fn about_words() -> String {
        built().map_or("no dictionary".into(), |b| b.about.clone())
    }
    fn ready_words(&mut self) {
        if self.words.ready {
            return;
        }
        let t = built().expect("no dictionary");
        // SAFETY: the tables have room for what `build` makes.
        unsafe {
            let b = self.arena.0;
            b.add(STEP).cast::<u64>().copy_from_nonoverlapping(t.step.as_ptr(), t.step.len());
            b.add(WORDS).cast::<[u64; 2]>().copy_from_nonoverlapping(t.words.as_ptr(), t.words.len());
            b.add(NEXTS).cast::<u64>().copy_from_nonoverlapping(t.nexts.as_ptr(), t.nexts.len());
            b.add(ROLES).cast::<[u64; 2]>().copy_from_nonoverlapping(t.roles.as_ptr(), t.roles.len());
        }
        self.words.mul = t.mul;
        self.words.streams = env("WSTREAMS", 0);
        self.words.ready = true;
    }

    /// Marks where words end, in the lane `L` and as bits. Returns the number of words in tokens `0..all`.
    #[inline(never)]
    pub unsafe fn letters(&mut self, all: usize, behind: &[u8; 16], front: &[u8; 16]) -> usize {
        unsafe {
            let blocks = all.div_ceil(64);
            if self.words.starts.len() < blocks + 2 {
                self.words.starts.resize(blocks + 2, 0);
                self.words.ends.resize(blocks + 2, 0);
                self.words.sums.resize(blocks + 2, 0);
            }
            let (cl, ll) = (self.arena.0.add(C), self.arena.0.add(L));
            let (starts, ends, sums) = (self.words.starts.as_mut_ptr(), self.words.ends.as_mut_ptr(), self.words.sums.as_mut_ptr());
            // Classes below 16: 0x80 for openers, 0x40 for closers.
            static NEST: [u8; 16] = {
                let mut t = [0u8; 16];
                let mut i = c::RP;
                while i <= c::QUES {
                    t[i as usize] = if i <= c::COLC { 0x40 } else { 0x80 };
                    i += 1;
                }
                t
            };
            let (tb, tf, tr) = (row(behind.as_ptr()), row(front.as_ptr()), row(ROWS.as_ptr()));
            // Of the block before: openers, brackets, ends that need no counting.
            let (mut po, mut pb, mut pe) = (0u64, 0u64, !0u64);
            for w in 0..blocks {
                let (mut f, mut e, mut o, mut x) = (0u64, 0u64, 0u64, 0u64);
                for h in 0..2 {
                    let v = ld(cl.add(w * 64 + h * 32));
                    let r = shuf(tr, and(_mm256_srli_epi16::<4>(v), b(15)));
                    let on = |t: V| !mask(eq(and(shuf(t, v), r), zero())) as u64;
                    f |= on(tf) << (32 * h);
                    e |= on(tb) << (32 * h);
                    let k = lut_low(&NEST, v);
                    o |= (mask(k) as u64) << (32 * h);
                    x |= (mask(add(k, k)) as u64) << (32 * h);
                }
                // Tokens behind which a word ends in any case, by themselves. In front of the next token it may as well,
                // which matters for the nearness of a closer too; `f` of the token behind is not known at a block's end.
                let br = o | x;
                let up = |v: u64, p: u64, k: u32| v << k | p >> (64 - k);
                // An end in front of token j is an end behind token j - 1.
                let cut1 = up(e, pe, 1) | f;
                let near1 = up(o, po, 1) & !cut1;
                // Bits of `cut1` one token earlier, for the wider gaps. The block border counts as a cut there.
                let cut2 = cut1 | cut1 << 1 | 1;
                let near2 = up(o, po, 2) & !up(br, pb, 1) & !cut2;
                let cut3 = cut2 | cut1 << 2 | 3;
                let near3 = up(o, po, 3) & !up(br, pb, 1) & !up(br, pb, 2) & !cut3;
                let cut4 = cut3 | cut1 << 3 | 7;
                let near4 = up(o, po, 4) & !up(br, pb, 1) & !up(br, pb, 2) & !up(br, pb, 3) & !cut4;
                let e = e | x & !(near1 | near2 | near3 | near4);
                *starts.add(w) = f | up(e, pe, 1);
                (po, pb, pe) = (o, br, e);
            }
            // The token behind the last begins a word.
            *starts.add(blocks) = pe >> 63;
            if all % 64 == 0 { *starts.add(blocks) = 1 } else { *starts.add(blocks - 1) |= 1 << (all % 64) };
            let bits = _mm256_set1_epi64x(0x8040_2010_0804_0201u64 as i64);
            let spread = _mm256_setr_epi64x(0, 0x0101_0101_0101_0101, 0x0202_0202_0202_0202, 0x0303_0303_0303_0303);
            let (mut p0, mut p1, mut p2) = (0u64, 0u64, 0u64);
            let mut total = 0u32;
            for w in 0..blocks {
                let mut e = *starts.add(w) >> 1 | *starts.add(w + 1) << 63;
                let runs = |e: u64, p0: u64, p1: u64, p2: u64| {
                    let z = !e;
                    let a = z & (z << 1 | p0 >> 63);
                    let b = a & (a << 2 | p1 >> 62);
                    (z, a, b, b & (b << 4 | p2 >> 60))
                };
                let (mut z, mut s1, mut s2, mut long) = runs(e, p0, p1, p2);
                if unlikely(long != 0) {
                    while long != 0 {
                        let j = long.trailing_zeros();
                        e |= 1 << j;
                        long &= !(0xFFu64 << j);
                    }
                    (z, s1, s2, _) = runs(e, p0, p1, p2);
                }
                (p0, p1, p2) = (z, s1, s2);
                *ends.add(w) = e;
                *sums.add(w) = total;
                total += e.count_ones();
                for h in 0..2 {
                    let i = w * 64 + h * 32;
                    let m = _mm256_set1_epi32((e >> (32 * h)) as i32);
                    let m = and(shuf(m, spread), bits);
                    let m = and(eq(m, bits), b(0x80));
                    sv(ll.add(i), or(ld(cl.add(i)), m));
                }
            }
            *sums.add(blocks) = total;
            // Bits behind the end of the file are not words.
            if all % 64 != 0 {
                let extra = (*ends.add(blocks - 1) >> (all % 64)).count_ones();
                *ends.add(blocks - 1) &= !(!0 << (all % 64));
                total -= extra;
                *sums.add(blocks) = total;
            }
            total as usize
        }
    }
    /// Words of the last file `letters` has seen, as (first token, tokens).
    pub fn word_list(&self, all: usize) -> Vec<(u32, u32)> {
        let mut v = Vec::new();
        let mut from = 0;
        for w in 0..all.div_ceil(64) {
            let mut e = self.words.ends[w];
            while e != 0 {
                let end = w as u32 * 64 + e.trailing_zeros() + 1;
                v.push((from, end - from));
                from = end;
                e &= e - 1;
            }
        }
        assert!(from as usize == all);
        v
    }

    /// First token of word `q > 0`.
    unsafe fn word_start(&self, q: usize, blocks: usize, all_words: usize) -> usize {
        unsafe {
            let sums = self.words.sums.as_ptr();
            let q32 = q as u32;
            // Words are spread evenly enough to begin the search where this one would be.
            let mut w = q * blocks / all_words;
            while at!(sums, w) >= q32 {
                w -= 1;
            }
            while at!(sums, w + 1) < q32 {
                w += 1;
            }
            let rank = q32 - at!(sums, w) - 1;
            let bit = _pdep_u64(1 << rank, *self.words.ends.as_ptr().add(w));
            w * 64 + bit.trailing_zeros() as usize + 1
        }
    }

    /// Runs the automaton over all tokens and the end of file, word by word. Roles go to `role`, levels to lane `X`.
    #[inline(never)]
    pub unsafe fn run_words(&mut self, n: usize, words: usize, role: *mut u8) {
        unsafe {
            let base = self.arena.0;
            let all = n + 1;
            let streams = if self.words.streams != 0 { self.words.streams.min(words / 80).max(1) } else { (words / 150).clamp(1, 4) };
            let count = words / streams;
            let mut from = [0usize; MAX_STREAMS];
            let mut bodies = [0u16; 256];
            let blocks = all.div_ceil(64);
            for j in 0..streams {
                from[j] = if j == 0 { 0 } else { self.word_start(j * count, blocks, words) };
                self.resolve(from[j.saturating_sub(1)], from[j], j, &mut bodies);
            }
            for j in 0..streams {
                let deep = *base.add(D + from[j]).sub(1) as usize;
                let s = base.add(SLOTS + j * SLOT).cast::<u16>();
                for d in 0..=deep {
                    *s.add(d) /= ROW as u16;
                }
            }
            if self.kernel == 9 {
                return;
            }
            let first = count.min(8);
            let mul = self.words.mul;
            let go = |from: &mut [usize; MAX_STREAMS], count: usize| match streams {
                1 => words1(base, role, mul, from, count),
                2 => words2(base, role, mul, from, count),
                3 => words3(base, role, mul, from, count),
                4 => words4(base, role, mul, from, count),
                5 => words5(base, role, mul, from, count),
                _ => words6(base, role, mul, from, count),
            };
            // The last word of a stream writes over the first tokens of the next.
            let begin = from;
            let mut keep = [[0u64; 2]; MAX_STREAMS];
            go(&mut from, first);
            for j in 1..streams {
                keep[j] = [role.add(begin[j]).cast::<u64>().read_unaligned(), base.add(X + begin[j]).cast::<u64>().read_unaligned()];
            }
            go(&mut from, count - first);
            let mut i = from[streams - 1];
            while i < all {
                word(base, role, mul, &mut i, streams - 1);
            }
            for j in 1..streams {
                role.add(begin[j]).cast::<u64>().write_unaligned(keep[j][0]);
                base.add(X + begin[j]).cast::<u64>().write_unaligned(keep[j][1]);
            }
            for j in 0..32 {
                *base.add(X + all + j) = 0;
            }
        }
    }

    /// `marks` for roles that are in place already.
    #[inline(never)]
    unsafe fn marks_words(&mut self, t: &Tape, out: &mut Out) -> Result<usize, Stop> {
        unsafe {
            let n = t.n;
            let role = out.role.as_mut_ptr();
            let words = n / 64 + 1;
            for w in 0..words {
                let i = w * 64;
                let on = |v: V| mask(eq(max(v, b(SPECIAL)), v)) as u64;
                *self.bits.get_unchecked_mut(w) = on(ld(role.add(i))) | on(ld(role.add(i + 32))) << 32;
            }
            // The lane still has an older file behind this one.
            *self.bits.get_unchecked_mut(words - 1) &= !0 >> (63 - n % 64);
            let list = self.list.as_mut_ptr();
            let later = self.later.as_mut_ptr();
            let count = flatten_sparse(&self.bits[..words], list);
            let mut rest = 0;
            for e in 0..count {
                let i = at!(list, e) as usize;
                let raw = at!(role, i);
                let (x, why) = *self.m.special.get_unchecked((raw - SPECIAL) as usize);
                if unlikely(x == ERROR) {
                    return Err(Stop(i, "no such step"));
                }
                *role.add(i) = x;
                *later.add(rest) = i as u32;
                rest += (why & CHECK != 0) as usize;
                if why & ASI != 0 {
                    if unlikely(at!(role, i - 1) == KEY) {
                        match accessor(t, self.arena.0.add(D), role, i) {
                            Some(true) => continue,
                            Some(false) => return Err(Stop(i, "get or set and a name")),
                            None => {}
                        }
                    }
                    if unlikely(t.kinds[i] == k::KwFrom && at!(role, i - 1) == CLOSE) {
                        return Err(Stop(i, "from behind a list"));
                    }
                    if unlikely(!breaks(t, i - 1)) {
                        return Err(Stop(i, "no line break"));
                    }
                    let q = self.arena.0.add(X + i);
                    *q = *q & 0xF0 | 1;
                }
            }
            for i in std::iter::once(0).chain(t.eofs.iter().map(|&e| e as usize + 1)) {
                if t.kinds[i] == k::Hashbang {
                    *role.add(i) = HASHBANG;
                }
            }
            Ok(rest)
        }
    }

    #[inline(never)]
    unsafe fn ends_words(&mut self, n: usize) {
        unsafe {
            let base = self.arena.0;
            let (xl, dl, keys, spans) = (base.add(X), base.add(D), base.add(KEYS), base.add(SPAN));
            const HIGH: [u8; 16] = [0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 240];
            const TOP: [u8; 16] = [15, 31, 47, 63, 79, 95, 111, 127, 143, 159, 175, 191, 207, 223, 239, 255];
            let (high, top) = (row(HIGH.as_ptr()), row(TOP.as_ptr()));
            let mut lims = [0u8; CHUNK + 32];
            let lim = lims.as_mut_ptr();
            let mut i = 0;
            let mut done = 0;
            // The lane still has an older file behind this one.
            sv(xl.add(n), zero());
            while i < n {
                let from = i;
                let to = (i + CHUNK).min(n);
                sv(lim, ld(lim.add(CHUNK)));
                while done < to + 32 {
                    let x = ld(xl.add(done));
                    sv(keys.add(done), or(shuf(high, ld(dl.add(done).sub(1))), and(x, b(15))));
                    sv(lim.add(done - from), sub(shuf(top, ld(dl.add(done))), and(_mm256_srli_epi16::<4>(x), b(15))));
                    done += 32;
                }
                while i < to {
                    let rise = mask(gt(sub(ld(dl.add(i + 10)), ld(dl.add(i))), b(5)));
                    sv(spans.add(i), crate::cascade::ends::<WINDOW>(keys.add(i), ld(lim.add(i - from))));
                    if unlikely(rise != 0) {
                        steep_words(xl, dl, spans, i);
                    }
                    i += 32;
                }
            }
        }
    }

    pub fn parse_words(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        self.parse_words_timed(t, out, &mut |_| {})
    }
    pub fn parse_words_all(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        self.why = self.parse_words(t, out).err();
        self.fell_back = self.why.is_some();
        if self.fell_back { self.fall_back(t, out) } else { Ok(()) }
    }
    #[inline(always)]
    pub fn parse_words_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        assert!(t.n < MAX_TOKENS && t.kinds.len() >= t.n + 8 && t.spans.len() >= t.n + 8 && out.role.len() >= t.n + 64);
        self.reserve(t.n);
        self.ready_words();
        self.module = t.module;
        let d = Dict::load().unwrap();
        // SAFETY: the lanes have room for `MAX_TOKENS` tokens and `BACK` more, the lists for a position per token.
        unsafe {
            mark(0);
            self.scan(t)?;
            mark(1);
            let words = self.letters(t.n + 1, &d.behind, &d.front);
            mark(2);
            self.run_words(t.n, words, out.role.as_mut_ptr());
            mark(3);
            let count = self.marks_words(t, out)?;
            mark(4);
            self.ends_words(t.n);
            mark(5);
            self.has_far = self.far_too;
            if self.far_too {
                self.long(t.n);
            }
            mark(6);
            self.looks(t, out, count)?;
            mark(7);
        }
        Ok(())
    }
}
pub const WORD_PASSES: [&str; 7] = ["scan", "letters", "words", "marks", "ends", "far", "looks"];

/// `steep` for a lane of levels.
#[cold]
#[inline(never)]
unsafe fn steep_words(xl: *const u8, dl: *const u8, spans: *mut u8, i: usize) {
    unsafe {
        for a in i..i + 32 {
            let d = at!(dl, a);
            let bound = 14 - (at!(xl, a) >> 4);
            let end = (1..=WINDOW).find(|&k| {
                let front = at!(dl, a + k - 1);
                front < d || front == d && at!(xl, a + k) & 15 <= bound
            });
            *spans.add(a) = end.unwrap_or(0) as u8;
        }
    }
}

pub static SLOW: [std::sync::atomic::AtomicUsize; 2] = [const { std::sync::atomic::AtomicUsize::new(0) }; 2];

/// A word token by token.
#[cold]
#[inline(never)]
unsafe fn slow(b: *mut u8, role: *mut u8, i: usize, last: usize, j: usize) {
    unsafe {
        if cfg!(feature = "count") {
            SLOW[0].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            SLOW[1].fetch_add(last + 1, std::sync::atomic::Ordering::Relaxed);
        }
        let slots = b.add(SLOTS + j * SLOT);
        for u in i..=i + last {
            let d = *b.add(D + u).sub(1) as usize;
            let slot = slots.add(2 * d);
            let s = slot.cast::<u16>().read() as usize;
            let e = *b.add(STEP).cast::<u64>().add(s * c::COLS + *b.add(C + u) as usize);
            slot.cast::<u32>().write_unaligned(e as u32);
            *role.add(u) = (e >> 32) as u8;
            *b.add(X + u) = (e >> 40) as u8;
        }
    }
}

/// A step: the word at `i` in stream `j`.
#[inline(always)]
unsafe fn word(b: *mut u8, role: *mut u8, mul: u64, at: &mut usize, j: usize) {
    unsafe {
        let i = *at;
        let w = b.add(L + i).cast::<u64>().read_unaligned();
        let m = w & HIGH;
        let key = w & _blsmsk_u64(m);
        let last = (_tzcnt_u64(m) >> 3) as usize;
        *at = i + last + 1;
        let e = b.add(WORDS + ((key.wrapping_mul(mul) >> SHIFT) as usize & !15));
        let slot = b.add(SLOTS + j * SLOT + 2 * *b.add(D + i).sub(1) as usize);
        let s = slot.cast::<u16>().read() as usize;
        let t = b.add(NEXTS + 8 * (e.add(8).cast::<u32>().read() as usize + s));
        if unlikely(e.cast::<u64>().read() != key) || unlikely(t.add(6).cast::<u16>().read() as usize != s) {
            slow(b, role, i, last, j);
            return;
        }
        slot.cast::<u32>().write_unaligned(t.cast::<u32>().read());
        let r = e.add(12).cast::<u32>().read() as usize + t.add(4).cast::<u16>().read() as usize;
        let x = _mm_loadu_si128(b.add(ROLES + 8 * r).cast());
        _mm_storel_epi64(role.add(i).cast(), x);
        _mm_storeh_pd(b.add(X + i).cast(), _mm_castsi128_pd(x));
    }
}
macro_rules! word_streams {
    ($name:ident $($q:ident $j:literal)+) => {
        #[inline(never)]
        unsafe fn $name(b: *mut u8, role: *mut u8, mul: u64, from: &mut [usize; MAX_STREAMS], count: usize) {
            unsafe {
                $(let mut $q = from[$j];)+
                for _ in 0..count {
                    $(word(b, role, mul, &mut $q, $j);)+
                }
                $(from[$j] = $q;)+
            }
        }
    };
}
word_streams!(words1 q0 0);
word_streams!(words2 q0 0 q1 1);
word_streams!(words3 q0 0 q1 1 q2 2);
word_streams!(words4 q0 0 q1 1 q2 2 q3 3);
word_streams!(words5 q0 0 q1 1 q2 2 q3 3 q4 4);
word_streams!(words6 q0 0 q1 1 q2 2 q3 3 q4 4 q5 5);
