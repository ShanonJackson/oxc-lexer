//! Can a file be cut anywhere and every part started in exactly the state sequential reading has there?
//! Classes come from the tree of recursive descent, so that only the automaton and the cutting are tested.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::parsers::{Parser, Rd, V3};
use lab::roles::*;
use lab::tape::{Out, Tape, lex, pad_kinds, tape};
use lab::vpa::classes as c;
use lab::vpa::r#gen::{Automaton, GRAMMAR, SPECIAL, automaton};
use oxc_lexer::Tokens;

fn classes(t: &Tape, role: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(t.n + 1);
    for i in 0..t.n {
        let kind = t.kinds[i];
        let next = t.kinds[i + 1];
        let r = role[i];
        let mut x = c::KC[kind as usize];
        let after_dot = i > 0 && matches!(t.kinds[i - 1], k::Dot | k::OptionalChain);
        let word = kind >= k::KwBreak && kind != k::Invalid;
        let contextual = match x {
            c::VAR if kind == k::KwLet => r != VAR,
            c::AWAIT => !matches!(r, AWAIT | FOR_AWAIT),
            c::YIELD => r != YIELD,
            c::ASYNC => r != ASYNC,
            c::STATIC => r != STATIC,
            c::OF => r != FOR_OF,
            _ => false,
        };
        if word && after_dot || contextual {
            x = c::ID;
        }
        if x == c::ID {
            x = match next {
                k::Colon => c::IDC,
                k::LParen => c::IDP,
                k::Arrow => c::IDA,
                _ => c::ID,
            };
        }
        if kind == k::Colon {
            x = if r == COND_C || r == CASE_COLON && t.kinds[i - 1] != k::KwDefault { c::COLC } else { c::COLON };
        }
        if r == ARROW_PARAMS {
            x = c::LPA;
        }
        if kind == k::KwImport {
            x = match next {
                k::LParen => c::IMPC,
                k::Dot => c::IMPM,
                _ => c::IMPORT,
            };
        }
        v.push(x);
    }
    v.push(c::EOF);
    v
}

/// For each state a bracket body starts in and each class: the state behind that class, if it is the same wherever in
/// the body the token stands.
struct Resets(Vec<Option<Vec<u16>>>);
impl Resets {
    fn new(a: &Automaton) -> Self {
        let opener = |x: usize| (c::LP as usize..=c::CASE as usize).contains(&x) || x == c::QUES as usize;
        let closer = |x: usize| (c::RP as usize..=c::COLC as usize).contains(&x);
        let mut starts = vec![a.start];
        for row in &a.steps {
            for (x, e) in row.iter().enumerate() {
                if opener(x) && e.role != ERROR && !starts.contains(&e.next) {
                    starts.push(e.next);
                }
            }
        }
        let mut out = vec![None; a.steps.len()];
        for &b in &starts {
            let mut seen = vec![false; a.steps.len()];
            let mut todo = vec![b];
            seen[b as usize] = true;
            let mut to = vec![u16::MAX; c::COLS]; // MAX: never, MAX - 1: several
            while let Some(s) = todo.pop() {
                for (x, e) in a.steps[s as usize].iter().enumerate() {
                    if e.role == ERROR || closer(x) {
                        continue;
                    }
                    let n = if opener(x) { e.cont } else { e.next };
                    if !opener(x) {
                        to[x] = if to[x] == u16::MAX || to[x] == n { n } else { u16::MAX - 1 };
                    }
                    if !std::mem::replace(&mut seen[n as usize], true) {
                        todo.push(n);
                    }
                }
            }
            out[b as usize] = Some(to);
        }
        println!("{} bracket bodies", starts.len());
        Self(out)
    }
    fn get(&self, body: u16, class: u8) -> Option<u16> {
        self.0[body as usize].as_ref().map(|v| v[class as usize]).filter(|&x| x < u16::MAX - 1)
    }
}

#[derive(Default)]
struct Cost {
    back: u64,
    steps: u64,
    skipped: u64,
    cuts: u64,
    depth: u64,
}

struct Text<'a> {
    a: &'a Automaton,
    resets: &'a Resets,
    class: &'a [u8],
    depth: *const u8,
}
impl Text<'_> {
    fn front(&self, i: usize) -> u8 {
        unsafe { *self.depth.add(i).sub(1) }
    }
    fn behind(&self, i: usize) -> u8 {
        unsafe { *self.depth.add(i) }
    }
    /// State in front of `to`, in the body entered at `from` in state `body`.
    fn walk(&self, body: u16, from: usize, to: usize, cost: &mut Cost) -> u16 {
        let d = self.front(to);
        let (mut i, mut s) = (from, body);
        let mut j = to;
        while j > from {
            j -= 1;
            cost.back += 1;
            if self.front(j) == d && self.behind(j) == d {
                if let Some(q) = self.resets.get(body, self.class[j]) {
                    (i, s) = (j + 1, q);
                    break;
                }
            }
        }
        while i < to {
            let e = self.a.steps[s as usize][self.class[i] as usize];
            cost.steps += 1;
            if self.behind(i) > self.front(i) {
                s = e.cont;
                i += 1;
                while self.behind(i) > d {
                    i += 1;
                    cost.skipped += 1;
                }
            } else {
                s = e.next;
            }
            i += 1;
        }
        s
    }
    /// State and stack in front of token `p`.
    fn resolve(&self, p: usize, cost: &mut Cost) -> (u16, Vec<u16>) {
        let mut openers = Vec::new();
        let mut want = self.front(p);
        let mut j = p;
        while want > 0 {
            j -= 1;
            cost.back += 1;
            if self.front(j) < want {
                openers.push(j);
                want -= 1;
            }
        }
        let (mut s, mut from) = (self.a.start, 0);
        let mut stack = Vec::new();
        for &o in openers.iter().rev() {
            let q = self.walk(s, from, o, cost);
            let e = self.a.steps[q as usize][self.class[o] as usize];
            stack.push(e.cont);
            (s, from) = (e.next, o + 1);
        }
        cost.cuts += 1;
        cost.depth += openers.len() as u64;
        (self.walk(s, from, p, cost), stack)
    }
}

fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let a = automaton(GRAMMAR);
    println!("{} states", a.steps.len());
    let resets = Resets::new(&a);
    let mut v3 = V3::default();
    let (mut files, mut n_all, mut errors, mut other) = (0, 0usize, 0, 0u64);
    let mut kinds = std::collections::BTreeMap::<(u8, u8), u64>::new();
    let (mut cost, mut wrong) = (Cost::default(), 0);
    let mut visits = std::collections::HashMap::<(u16, u8), u64>::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut r = Out::with_len(t.n);
        let mut o = Out::with_len(t.n);
        if t.n == 0 || t.kinds[0] == k::Hashbang || !Rd.parse(&t, &mut r) || !v3.parse(&t, &mut o) {
            continue;
        }
        let class = classes(&t, &r.role.iter().map(|&x| NORM[x as usize]).collect::<Vec<_>>());
        let depth = v3.lanes().unwrap().0;
        let x = Text { a: &a, resets: &resets, class: &class, depth };
        let mut before = vec![0u16; t.n + 1];
        let mut stack = [0u16; 256];
        // Stacks at the places to cut.
        let cuts: Vec<usize> = (1..8).map(|j| (j * t.n / 8).max(1)).collect();
        let mut at_cut = Vec::new();
        let mut s = a.start;
        let mut failed = false;
        for i in 0..t.n {
            if cuts.contains(&i) {
                at_cut.push((i, s, stack[..x.front(i) as usize].to_vec()));
            }
            before[i] = s;
            let e = a.steps[s as usize][class[i] as usize];
            *visits.entry((s, class[i])).or_default() += 1;
            let role = if (SPECIAL..ERROR).contains(&e.role) { a.special[(e.role - SPECIAL) as usize].0 } else { e.role };
            if role == ERROR {
                failed = true;
                errors += 1;
                if errors <= show {
                    let near: Vec<_> = (i.saturating_sub(8)..(i + 6).min(t.n)).map(|j| if j == i { format!("»{}«", t.text(j)) } else { t.text(j).chars().take(12).collect() }).collect();
                    println!("{path} token {i}: rd {}: {}", NAMES[NORM[r.role[i] as usize] as usize], near.join(" "));
                }
                break;
            }
            if NORM[role as usize] != NORM[r.role[i] as usize] {
                other += 1;
                *kinds.entry((NORM[r.role[i] as usize], NORM[role as usize])).or_default() += 1;
            }
            let (f, b) = (x.front(i), x.behind(i));
            s = if b > f {
                stack[f as usize] = e.cont;
                e.next
            } else if b < f {
                stack[b as usize]
            } else {
                e.next
            };
        }
        files += 1;
        n_all += t.n;
        if failed {
            continue;
        }
        for (p, state, stack) in at_cut {
            let got = x.resolve(p, &mut cost);
            if got != (state, stack) {
                wrong += 1;
            }
        }
    }
    println!("{files} files, {n_all} tokens; automaton stops in {errors} files; {other} roles differ");
    let mut v: Vec<_> = kinds.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    for ((r, g), n) in v.into_iter().take(12) {
        println!("   {n:>7} rd {} automaton {}", NAMES[r as usize], NAMES[g as usize]);
    }
    let q = cost.cuts.max(1) as f64;
    println!("{} cuts, {wrong} wrong; per cut: depth {:.1}, {:.0} tokens looked at backwards, {:.1} steps, {:.0} skipped", cost.cuts, cost.depth as f64 / q, cost.back as f64 / q, cost.steps as f64 / q, cost.skipped as f64 / q);
    let mut v: Vec<_> = visits.values().copied().collect();
    v.sort_by_key(|&x| std::cmp::Reverse(x));
    let total: u64 = v.iter().sum();
    let mut acc = 0;
    let mut marks = [0.9, 0.99, 0.999].iter().peekable();
    for (i, x) in v.iter().enumerate() {
        acc += x;
        while marks.peek().is_some_and(|&&m| acc as f64 >= m * total as f64) {
            print!("{} entries make {}% of the steps; ", i + 1, 100.0 * marks.next().unwrap());
        }
    }
    println!("{} used at all", v.len());
}
