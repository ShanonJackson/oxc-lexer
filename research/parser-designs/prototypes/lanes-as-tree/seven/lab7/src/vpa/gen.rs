//! From grammar.txt to the automaton's table.
//!
//! Every bracket body is a finite automaton of its own. A rule is compiled in front of what follows it ("continuation
//! k"), so a rule that refers to itself at its end becomes a loop, and one that does not would never finish, which is
//! reported: such a grammar needs a bracket there. The rest is the textbook: sets of states, then minimisation.
//! Two readings of one token that differ in role or bracket are a conflict; the one written first wins and the
//! conflict is listed, so that nothing is decided silently.
use super::classes::*;
use crate::roles;
use std::collections::{BTreeMap, HashMap};

/// The flag that holds inside brackets as well.
const HANDED_ON: &str = "fn";

pub static GRAMMAR: &str = include_str!("grammar.txt");

/// A token written in the raw role lane as `SPECIAL` or more needs a look: its role, and why.
pub const SPECIAL: u8 = roles::RAW;
/// A line break has to stand in front of it.
pub const ASI: u8 = 1;
/// See looks.rs.
pub const CHECK: u8 = 2;
/// No line break may stand in front of it.
pub const JOIN: u8 = 4;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Re {
    Seq(Vec<Re>),
    Alt(Vec<Re>),
    Star(Box<Re>),
    Opt(Box<Re>),
    Tok { set: Vec<u8>, role: Option<u8>, why: u8 },
    Frame { open: Vec<u8>, role: Option<u8>, why: u8, body: Box<Re>, close: Option<u8>, close_role: Option<u8> },
    Ref { name: String, flags: Vec<String> },
    Not(String),
    Need(String),
    Weak,
}

struct Reader {
    toks: Vec<String>,
    at: usize,
    sets: HashMap<String, Vec<u8>>,
}

fn role_named(name: &str) -> u8 {
    if name == "ERROR" {
        return roles::ERROR;
    }
    roles::NAMES.iter().position(|n| *n == name).unwrap_or_else(|| panic!("no role {name}")) as u8
}

impl Reader {
    fn new(src: &str) -> Self {
        let mut toks = Vec::new();
        for line in src.lines() {
            let mut s = line;
            loop {
                s = s.trim_start();
                let Some(c) = s.chars().next() else { break };
                if c == '#' {
                    break;
                }
                let len = if c == '\'' {
                    s[1..].find('\'').expect("closing quote") + 2
                } else if c.is_alphanumeric() {
                    s.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(s.len())
                } else {
                    1
                };
                toks.push(s[..len].to_string());
                s = &s[len..];
            }
        }
        Self { toks, at: 0, sets: HashMap::new() }
    }
    fn peek(&self) -> &str {
        self.toks.get(self.at).map_or("", |s| s)
    }
    fn next(&mut self) -> String {
        self.at += 1;
        self.toks[self.at - 1].clone()
    }
    fn eat(&mut self, t: &str) -> bool {
        let yes = self.peek() == t;
        self.at += yes as usize;
        yes
    }
    fn expect(&mut self, t: &str) {
        assert!(self.eat(t), "expected {t} before {:?}", &self.toks[self.at.saturating_sub(4)..(self.at + 5).min(self.toks.len())]);
    }
    fn class(&self, t: &str) -> Option<Vec<u8>> {
        if let Some(q) = t.strip_prefix('\'') {
            let q = &q[..q.len() - 1];
            return Some(vec![SPELLED.iter().find(|s| s.0 == q).unwrap_or_else(|| panic!("no token {t}")).1]);
        }
        self.sets.get(t).cloned().or_else(|| CLASSES.iter().find(|c| c.0 == t).map(|c| vec![c.1]))
    }
    fn rules(&mut self) -> HashMap<String, Re> {
        let mut rules = HashMap::new();
        while !self.peek().is_empty() {
            if self.eat("set") {
                let name = self.next();
                self.expect("=");
                let mut v = Vec::new();
                while !self.eat(";") {
                    let t = self.next();
                    v.extend(self.class(&t).unwrap_or_else(|| panic!("no class {t}")));
                }
                self.sets.insert(name, v);
            } else {
                let name = self.next();
                self.expect("=");
                let re = self.alt();
                self.expect(";");
                assert!(rules.insert(name.clone(), re).is_none(), "two rules called {name}");
            }
        }
        rules
    }
    fn alt(&mut self) -> Re {
        let mut v = vec![self.seq()];
        while self.eat("|") {
            v.push(self.seq());
        }
        if v.len() == 1 { v.pop().unwrap() } else { Re::Alt(v) }
    }
    fn seq(&mut self) -> Re {
        let mut v = Vec::new();
        while !matches!(self.peek(), "|" | ")" | ";" | ">" | "") {
            let mut a = self.atom();
            loop {
                if self.eat("*") {
                    a = Re::Star(Box::new(a));
                } else if self.eat("?") {
                    a = Re::Opt(Box::new(a));
                } else {
                    break;
                }
            }
            v.push(a);
        }
        if v.len() == 1 { v.pop().unwrap() } else { Re::Seq(v) }
    }
    /// `:ROLE`, `!` and `^`.
    fn role(&mut self) -> (Option<u8>, u8) {
        let role = if self.eat(":") {
            let n = self.next();
            Some(role_named(&n))
        } else {
            None
        };
        (role, if self.eat("!") { CHECK } else { 0 } | if self.eat("^") { JOIN } else { 0 })
    }
    fn atom(&mut self) -> Re {
        if self.eat("(") {
            if self.eat(")") {
                return Re::Seq(Vec::new());
            }
            let r = self.alt();
            self.expect(")");
            return r;
        }
        if self.eat("~") {
            return Re::Weak;
        }
        if self.eat("%") {
            if self.eat("+") {
                return Re::Need(self.next());
            }
            self.expect("!");
            return Re::Not(self.next());
        }
        let t = self.next();
        let Some(set) = self.class(&t) else {
            let mut flags = Vec::new();
            while self.eat("%") {
                flags.push(if self.eat("-") { format!("-{}", self.next()) } else { self.next() });
            }
            return Re::Ref { name: t, flags };
        };
        let (role, why) = self.role();
        if self.eat("<") {
            let body = Box::new(self.alt());
            self.expect(">");
            let (close, close_role) = if self.eat("(") {
                self.expect(")");
                (None, None)
            } else {
                let c = self.next();
                (Some(self.class(&c).unwrap_or_else(|| panic!("no closer {c}"))[0]), self.role().0)
            };
            return Re::Frame { open: set, role, why, body, close, close_role };
        }
        Re::Tok { set, role, why }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
enum Act {
    Shift(usize),
    Push { body: usize, back: usize },
    Pop,
}
#[derive(Clone, Copy, Debug)]
struct Edge {
    class: u8,
    role: u8,
    why: u8,
    act: Act,
}
#[derive(Default, Clone)]
struct Node {
    eps: Vec<usize>,
    weak: Vec<usize>,
    edges: Vec<Edge>,
}

struct Builder {
    rules: HashMap<String, Re>,
    nodes: Vec<Node>,
    memo: HashMap<(String, Vec<String>, usize), Option<usize>>,
    /// Bracket bodies: start node by body, closer and the closer's role.
    bodies: Vec<usize>,
    body_ids: HashMap<(Re, Vec<String>, Option<u8>, u8), usize>,
    /// Rules being compiled, to name the culprit when they never end.
    open: Vec<String>,
}

fn default_role(c: u8) -> u8 {
    CLASSES.iter().find(|x| x.1 == c).unwrap().2
}

impl Builder {
    fn node(&mut self, n: Node) -> usize {
        self.nodes.push(n);
        self.nodes.len() - 1
    }

    /// The node that reads `re` and goes on at `k`; none if a flag rules it out.
    fn compile(&mut self, re: &Re, flags: &[String], k: usize) -> Option<usize> {
        Some(match re {
            Re::Seq(v) => {
                // Flags first: what they rule out may never end.
                if v.iter().any(|r| matches!(r, Re::Not(f) if flags.contains(f)) || matches!(r, Re::Need(f) if !flags.contains(f))) {
                    return None;
                }
                let mut k = k;
                for r in v.iter().rev() {
                    k = self.compile(r, flags, k)?;
                }
                k
            }
            Re::Alt(v) => {
                let eps: Vec<usize> = v.iter().filter_map(|r| self.compile(r, flags, k)).collect();
                if eps.is_empty() {
                    return None;
                }
                self.node(Node { eps, ..Default::default() })
            }
            Re::Star(r) => {
                let s = self.node(Node::default());
                let inner = self.compile(r, flags, s);
                self.nodes[s].eps = inner.into_iter().chain([k]).collect();
                s
            }
            Re::Opt(r) => {
                let inner = self.compile(r, flags, k);
                self.node(Node { eps: inner.into_iter().chain([k]).collect(), ..Default::default() })
            }
            Re::Tok { set, role, why } => {
                let edges = set.iter().map(|&c| Edge { class: c, role: role.unwrap_or(default_role(c)), why: *why, act: Act::Shift(k) }).collect();
                self.node(Node { edges, ..Default::default() })
            }
            Re::Frame { open, role, why, body, close, close_role } => {
                let inner: Vec<String> = flags.iter().filter(|f| *f == HANDED_ON).cloned().collect();
                let id = self.body(body, &inner, *close, close_role.unwrap_or(close.map_or(0, default_role)));
                let edges = open.iter().map(|&c| Edge { class: c, role: role.unwrap_or(default_role(c)), why: *why, act: Act::Push { body: id, back: k } }).collect();
                self.node(Node { edges, ..Default::default() })
            }
            Re::Ref { name, flags: change } => {
                let mut f = flags.to_vec();
                for x in change {
                    match x.strip_prefix('-') {
                        Some(x) => f.retain(|y| y != x),
                        None => f.push(x.clone()),
                    }
                }
                f.sort();
                f.dedup();
                let key = (name.clone(), f.clone(), k);
                if let Some(&s) = self.memo.get(&key) {
                    return s;
                }
                let s = self.node(Node::default());
                self.memo.insert(key.clone(), Some(s));
                let rule = self.rules.get(name).unwrap_or_else(|| panic!("no rule {name}")).clone();
                self.open.push(name.clone());
                let again = self.open.iter().filter(|n| *n == name).count();
                assert!(again < 12, "not regular between brackets, a rule refers to itself before its end: {:?}", &self.open[self.open.len() - 12..]);
                let inner = self.compile(&rule, &f, k);
                self.open.pop();
                if inner.is_none() {
                    self.memo.insert(key, None);
                }
                self.nodes[s].eps = vec![inner?];
                s
            }
            Re::Not(flag) | Re::Need(flag) => {
                if flags.contains(flag) == matches!(re, Re::Not(_)) {
                    return None;
                }
                k
            }
            Re::Weak => self.node(Node { weak: vec![k], ..Default::default() }),
        })
    }

    fn body(&mut self, re: &Re, flags: &[String], close: Option<u8>, role: u8) -> usize {
        let key = (re.clone(), flags.to_vec(), close, role);
        if let Some(&id) = self.body_ids.get(&key) {
            return id;
        }
        let id = self.bodies.len();
        self.bodies.push(usize::MAX);
        self.body_ids.insert(key, id);
        let end = self.node(Node { edges: close.map(|class| Edge { class, role, why: 0, act: Act::Pop }).into_iter().collect(), ..Default::default() });
        // Inside a bracket a rule may well refer to itself.
        let outer = std::mem::take(&mut self.open);
        self.bodies[id] = self.compile(re, flags, end).expect("empty body");
        self.open = outer;
        id
    }
}

/// One step of the finished automaton.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Step {
    /// Role or, from `SPECIAL` on, an index into `Automaton::special`; `ERROR` if the token cannot stand here.
    pub role: u16,
    pub next: u16,
    /// For openers: the state behind the closer.
    pub cont: u16,
}
const ERR: Step = Step { role: ERROR, next: 0, cont: 0 };
pub const ERROR: u16 = roles::ERROR as u16;

pub struct Automaton {
    /// `steps[state][class]`; state 0 is the error state.
    pub steps: Vec<[Step; COLS]>,
    /// For modules and for scripts.
    pub starts: [u16; 2],
    /// (role, `ASI` | `CHECK` | `JOIN`) of the raw roles from `SPECIAL` on.
    pub special: Vec<(u8, u8)>,
    /// States in which the input may end.
    pub ends: Vec<bool>,
    /// A shortest way into each state, for people.
    pub path: Vec<String>,
    pub conflicts: Vec<String>,
    pub nodes: usize,
    /// States before minimisation.
    pub raw: usize,
}

fn class_name(c: u8) -> &'static str {
    CLASSES.iter().find(|x| x.1 == c).map_or("?", |x| x.0)
}

pub fn automaton(grammar: &str) -> Automaton {
    let rules = Reader::new(grammar).rules();
    let mut b = Builder { rules, nodes: Vec::new(), memo: HashMap::new(), bodies: Vec::new(), body_ids: HashMap::new(), open: Vec::new() };
    // A program is what stands in a block, so that both share their states.
    let programs = ["Module", "Script"].map(|name| {
        let re = b.rules[name].clone();
        let id = b.body(&re, &[], Some(RC), default_role(RC));
        b.bodies[id]
    });

    let mut special: Vec<(u8, u8)> = Vec::new();
    let mut conflicts: BTreeMap<String, usize> = BTreeMap::new();
    let mut ids: HashMap<Vec<usize>, usize> = HashMap::new();
    let mut sets: Vec<Vec<usize>> = vec![Vec::new()]; // state 0: error
    let mut path: Vec<String> = vec!["error".into()];
    let mut steps: Vec<[Step; COLS]> = vec![[ERR; COLS]];
    fn intern(set: Vec<usize>, how: &dyn Fn() -> String, ids: &mut HashMap<Vec<usize>, usize>, sets: &mut Vec<Vec<usize>>, path: &mut Vec<String>) -> usize {
        *ids.entry(set.clone()).or_insert_with(|| {
            sets.push(set);
            path.push(how());
            sets.len() - 1
        })
    }
    let starts = programs.map(|p| intern(vec![p], &|| "".into(), &mut ids, &mut sets, &mut path));
    let mut at = 1;
    while at < sets.len() {
        // Everything reachable without a token, in the order written; behind a missing semicolon separately.
        let mut seen = vec![false; b.nodes.len()];
        let mut strong = Vec::new();
        let mut weak = Vec::new();
        fn walk(n: usize, nodes: &[Node], seen: &mut [bool], out: &mut Vec<usize>, cross: bool) {
            if std::mem::replace(&mut seen[n], true) {
                return;
            }
            out.push(n);
            for &e in &nodes[n].eps {
                walk(e, nodes, seen, out, cross);
            }
            if cross {
                for &e in &nodes[n].weak {
                    walk(e, nodes, seen, out, cross);
                }
            }
        }
        for &n in &sets[at] {
            walk(n, &b.nodes, &mut seen, &mut strong, false);
        }
        for &n in &strong {
            for &e in &b.nodes[n].weak {
                walk(e, &b.nodes, &mut seen, &mut weak, true);
            }
        }
        let mut row = [ERR; COLS];
        for class in 0..COLS as u8 {
            let of = |v: &[usize]| -> Vec<Edge> { v.iter().flat_map(|&n| b.nodes[n].edges.iter().copied()).filter(|e| e.class == class).collect() };
            let mut edges = of(&strong);
            let marked = edges.is_empty();
            if marked {
                // `a \n (b) => c`: the parenthesis could be a call's, so no semicolon goes in front of it.
                if class == LPA && strong.iter().any(|&n| b.nodes[n].edges.iter().any(|e| e.class == LP)) {
                    continue;
                }
                edges = of(&weak);
            }
            let Some(&first) = edges.first() else { continue };
            let same = |e: &Edge| {
                e.role == first.role
                    && e.why == first.why
                    && match (e.act, first.act) {
                        (Act::Shift(_), Act::Shift(_)) | (Act::Pop, Act::Pop) => true,
                        (Act::Push { body: x, .. }, Act::Push { body: y, .. }) => x == y,
                        _ => false,
                    }
            };
            for e in edges.iter().filter(|e| !same(e)) {
                let name = |r: u8| roles::NAMES.get(r as usize).unwrap_or(&"an error");
                let text = format!("{} as {} rather than {}", class_name(class), name(first.role), name(e.role));
                *conflicts.entry(text).or_default() += 1;
            }
            if first.role == roles::ERROR {
                continue;
            }
            let mut to: Vec<usize> = edges
                .iter()
                .filter(|e| same(e))
                .filter_map(|e| match e.act {
                    Act::Shift(k) => Some(k),
                    Act::Push { back, .. } => Some(back),
                    Act::Pop => None,
                })
                .collect();
            // The order written is kept: it settles later conflicts.
            let mut seen_to = std::collections::HashSet::new();
            to.retain(|x| seen_to.insert(*x));
            let why = if marked && !CLOSERS.contains(&class) && class != EOF { ASI } else { 0 } | first.why;
            let role = if why == 0 {
                assert!(first.role < SPECIAL, "{} without a mark", roles::NAMES[first.role as usize]);
                first.role as u16
            } else {
                let key = (first.role, why);
                let i = special.iter().position(|s| *s == key).unwrap_or_else(|| {
                    special.push(key);
                    special.len() - 1
                });
                assert!(SPECIAL as usize + i < roles::ERROR as usize, "too many marks");
                SPECIAL as u16 + i as u16
            };
            let here = path[at].clone();
            let how = |suffix: &str| format!("{here}{}{}{suffix}", if here.is_empty() { "" } else { " " }, class_name(class));
            row[class as usize] = match first.act {
                Act::Shift(_) => Step { role, next: intern(to, &|| how(""), &mut ids, &mut sets, &mut path) as u16, cont: 0 },
                Act::Push { body, .. } => {
                    let cont = intern(to, &|| how(" .."), &mut ids, &mut sets, &mut path) as u16;
                    Step { role, next: intern(vec![b.bodies[body]], &|| how(""), &mut ids, &mut sets, &mut path) as u16, cont }
                }
                Act::Pop => Step { role, next: 0, cont: 0 },
            };
        }
        steps.push(row);
        at += 1;
    }
    let end = |r: &[Step; COLS]| r[EOF as usize].role != ERROR;
    let ends: Vec<bool> = steps.iter().map(end).collect();
    let raw = steps.len();

    // Merge states that cannot be told apart.
    let mut block: Vec<usize> = vec![0; raw];
    let mut count = 0;
    loop {
        let mut keys: HashMap<Vec<(u16, usize, usize)>, usize> = HashMap::new();
        let mut fresh = vec![0; raw];
        for (s, row) in steps.iter().enumerate() {
            let mut key: Vec<(u16, usize, usize)> = row.iter().map(|e| (e.role, block[e.next as usize], block[e.cont as usize])).collect();
            key.push((ends[s] as u16 + if s == 0 { 2 } else { 0 }, block[s], 0));
            let n = keys.len();
            fresh[s] = *keys.entry(key).or_insert(n);
        }
        let n = keys.len();
        block = fresh;
        if n == count {
            break;
        }
        count = n;
    }
    let mut out: Vec<[Step; COLS]> = Vec::new();
    let mut names = Vec::new();
    let mut out_ends = Vec::new();
    for s in 0..raw {
        if block[s] == out.len() {
            out.push(steps[s].map(|e| Step { role: e.role, next: block[e.next as usize] as u16, cont: block[e.cont as usize] as u16 }));
            names.push(path[s].clone());
            out_ends.push(ends[s]);
        }
    }
    Automaton {
        steps: out,
        starts: starts.map(|s| block[s] as u16),
        special,
        ends: out_ends,
        path: names,
        conflicts: conflicts.into_iter().map(|(t, n)| format!("{n:>5} x {t}")).collect(),
        nodes: b.nodes.len(),
        raw,
    }
}

impl Automaton {
    /// Lets another file follow behind the end of one.
    pub fn repeat(&mut self) {
        let mut owner = vec![None; self.steps.len()];
        for start in self.starts {
            let mut todo = vec![start];
            let mut seen = vec![false; self.steps.len()];
            seen[start as usize] = true;
            while let Some(s) = todo.pop() {
                for (x, e) in self.steps[s as usize].iter_mut().enumerate() {
                    if e.role == ERROR || CLOSERS.contains(&(x as u8)) {
                        continue;
                    }
                    if x == EOF as usize {
                        assert!(owner[s as usize].is_none_or(|o| o == start), "modules and scripts share a state");
                        owner[s as usize] = Some(start);
                        e.next = start;
                    }
                    let n = if OPENERS.contains(&(x as u8)) { e.cont } else { e.next };
                    if !std::mem::replace(&mut seen[n as usize], true) {
                        todo.push(n);
                    }
                }
            }
        }
    }
    /// Renumbers the states; `order[new] = old`, 0 stays 0.
    pub fn reorder(self, order: &[usize]) -> Automaton {
        assert!(order.len() == self.steps.len() && order[0] == 0);
        let mut to = vec![0u16; order.len()];
        for (new, &old) in order.iter().enumerate() {
            to[old] = new as u16;
        }
        Automaton {
            steps: order.iter().map(|&o| self.steps[o].map(|e| Step { role: e.role, next: to[e.next as usize], cont: to[e.cont as usize] })).collect(),
            starts: self.starts.map(|s| to[s as usize]),
            ends: order.iter().map(|&o| self.ends[o]).collect(),
            path: order.iter().map(|&o| self.path[o].clone()).collect(),
            ..self
        }
    }
}
