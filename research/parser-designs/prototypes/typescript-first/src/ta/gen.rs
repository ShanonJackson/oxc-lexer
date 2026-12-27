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

pub static GRAMMAR: &str = include_str!("grammar.txt");

/// Why a token needs a look.
pub const ASI: u8 = 1;
pub const CHECK: u8 = 2;
/// Can only stand here if the `while (..)` before it is the end of a `do`.
pub const LOOSE: u8 = 4;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Re {
    Seq(Vec<Re>),
    Alt(Vec<Re>),
    Star(Box<Re>),
    Opt(Box<Re>),
    Tok { set: Vec<u8>, role: Option<Role>, check: bool },
    Frame { open: Vec<u8>, role: Option<Role>, check: bool, body: Box<Re>, close: u8, close_role: Option<Role> },
    /// `flags`: those it sets, or with a `-` in front, takes away.
    Ref { name: String, flags: Vec<String> },
    Not(String),
    Only(String),
    /// Something may be missing here: a semicolon, or if `loose` the statement behind a `while (..)`.
    Weak { loose: bool },
}

struct Reader {
    toks: Vec<String>,
    at: usize,
    sets: HashMap<String, Vec<u8>>,
}

/// A role and its variant.
type Role = (u8, u8);
fn role_named(name: &str) -> Role {
    let (name, variant) = match name.rsplit_once('_') {
        _ if name == "COND_Q" => (name, PLAIN),
        Some((n, "T")) => (n, T),
        _ => (name, PLAIN),
    };
    (roles::NAMES.iter().position(|n| *n == name).unwrap_or_else(|| panic!("no role {name}")) as u8, variant)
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
                assert!(rules.insert(name.clone(), re).is_none(), "two rules {name}");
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
    /// `:ROLE` and `!`.
    fn role(&mut self) -> (Option<Role>, bool) {
        let role = if self.eat(":") {
            let n = self.next();
            Some(role_named(&n))
        } else {
            None
        };
        (role, self.eat("!"))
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
            return Re::Weak { loose: self.eat("!") };
        }
        if self.eat("%") {
            return if self.eat("!") { Re::Not(self.next()) } else { Re::Only(self.next()) };
        }
        let t = self.next();
        let Some(set) = self.class(&t) else {
            let mut flags = Vec::new();
            while self.eat("%") {
                flags.push(if self.eat("-") { format!("-{}", self.next()) } else { self.next() });
            }
            return Re::Ref { name: t, flags };
        };
        let (role, check) = self.role();
        if self.eat("<") {
            let body = Box::new(self.alt());
            self.expect(">");
            let c = self.next();
            if c == "NIL" {
                return Re::Frame { open: set, role, check, body, close: NIL, close_role: None };
            }
            let close = self.class(&c).unwrap_or_else(|| panic!("no closer {c}"))[0];
            let (close_role, _) = self.role();
            return Re::Frame { open: set, role, check, body, close, close_role };
        }
        Re::Tok { set, role, check }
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
    role: Role,
    check: bool,
    act: Act,
}
#[derive(Default, Clone)]
struct Node {
    eps: Vec<usize>,
    weak: Vec<usize>,
    loose: Vec<usize>,
    edges: Vec<Edge>,
    /// The rule it belongs to, for people.
    rule: String,
}

struct Builder {
    rules: HashMap<String, Re>,
    nodes: Vec<Node>,
    memo: HashMap<(String, Vec<String>, usize), usize>,
    /// Bracket bodies: start node by body, closer and the closer's role.
    bodies: Vec<usize>,
    body_ids: HashMap<(Re, u8, Role), usize>,
    /// Rules being compiled, to name the culprit when they never end.
    open: Vec<String>,
}

fn default_role(c: u8) -> Role {
    if c == NIL { (roles::NONE, PLAIN) } else { (CLASSES.iter().find(|x| x.1 == c).unwrap().2, PLAIN) }
}

impl Builder {
    fn node(&mut self, mut n: Node) -> usize {
        n.rule = self.open.last().cloned().unwrap_or_default();
        self.nodes.push(n);
        self.nodes.len() - 1
    }

    /// The node that reads `re` and goes on at `k`; none if a flag rules it out.
    fn compile(&mut self, re: &Re, flags: &[String], k: usize) -> Option<usize> {
        Some(match re {
            Re::Seq(v) => {
                // Flags first: what they rule out may never end.
                if v.iter().any(|r| matches!(r, Re::Not(f) if flags.contains(f)) || matches!(r, Re::Only(f) if !flags.contains(f))) {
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
            Re::Tok { set, role, check } => {
                let edges = set.iter().map(|&c| Edge { class: c, role: role.unwrap_or(default_role(c)), check: *check, act: Act::Shift(k) }).collect();
                self.node(Node { edges, ..Default::default() })
            }
            Re::Frame { open, role, check, body, close, close_role } => {
                let id = self.body(body, *close, close_role.unwrap_or(default_role(*close)));
                let edges = open.iter().map(|&c| Edge { class: c, role: role.unwrap_or(default_role(c)), check: *check, act: Act::Push { body: id, back: k } });
                let edges = edges.collect();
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
                    return Some(s);
                }
                let s = self.node(Node::default());
                self.memo.insert(key, s);
                let rule = self.rules.get(name).unwrap_or_else(|| panic!("no rule {name}")).clone();
                self.open.push(name.clone());
                let again = self.open.iter().filter(|n| *n == name).count();
                assert!(again < 12, "not regular between brackets, a rule refers to itself before its end: {:?}", &self.open[self.open.len() - 12..]);
                let inner = self.compile(&rule, &f, k);
                self.open.pop();
                let inner = inner?;
                self.nodes[s].eps = vec![inner];
                s
            }
            Re::Not(flag) => {
                if flags.contains(flag) {
                    return None;
                }
                k
            }
            Re::Only(flag) => {
                if !flags.contains(flag) {
                    return None;
                }
                k
            }
            Re::Weak { loose: false } => self.node(Node { weak: vec![k], ..Default::default() }),
            Re::Weak { loose: true } => self.node(Node { loose: vec![k], ..Default::default() }),
        })
    }

    fn body(&mut self, re: &Re, close: u8, role: Role) -> usize {
        let key = (re.clone(), close, role);
        if let Some(&id) = self.body_ids.get(&key) {
            return id;
        }
        let id = self.bodies.len();
        self.bodies.push(usize::MAX);
        self.body_ids.insert(key, id);
        let edges = if close == NIL { Vec::new() } else { vec![Edge { class: close, role, check: false, act: Act::Pop }] };
        let end = self.node(Node { edges, ..Default::default() });
        // Inside a bracket a rule may well refer to itself.
        let outer = std::mem::take(&mut self.open);
        self.open.extend(outer.last().map(|n| format!("{n}<>")));
        self.bodies[id] = self.compile(re, &[], end).expect("empty body");
        self.open = outer;
        id
    }
}

/// One step of the finished automaton.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Step {
    /// `ERROR` if the token cannot stand here.
    pub role: u8,
    pub variant: u8,
    /// `ASI` | `CHECK` | `LOOSE`
    pub why: u8,
    pub next: u16,
    /// For openers: the state behind the closer.
    pub cont: u16,
    pub opens: bool,
}
const ERR: Step = Step { role: roles::ERROR, variant: PLAIN, why: 0, next: 0, cont: 0, opens: false };

pub struct Automaton {
    /// `steps[state][class]`; state 0 is the error state.
    pub steps: Vec<[Step; COLS]>,
    pub start: u16,
    /// States in which the input may end.
    pub ends: Vec<bool>,
    /// A shortest way into each state, and the rules it stands in, for people.
    pub path: Vec<String>,
    pub rules: Vec<String>,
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
    // The program is what stands in a block, so that both share their states.
    let program = b.rules["Program"].clone();
    let program = b.body(&program, RC, default_role(RC));
    let program = b.bodies[program];

    let mut conflicts: BTreeMap<String, usize> = BTreeMap::new();
    let mut ids: HashMap<Vec<usize>, usize> = HashMap::new();
    let mut sets: Vec<Vec<usize>> = vec![Vec::new()]; // state 0: error
    let mut path: Vec<String> = vec!["error".into()];
    let mut steps: Vec<[Step; COLS]> = vec![[ERR; COLS]];
    let mut in_rules: Vec<String> = vec![String::new()];
    fn intern(set: Vec<usize>, how: &dyn Fn() -> String, ids: &mut HashMap<Vec<usize>, usize>, sets: &mut Vec<Vec<usize>>, path: &mut Vec<String>) -> usize {
        *ids.entry(set.clone()).or_insert_with(|| {
            sets.push(set);
            path.push(how());
            sets.len() - 1
        })
    }
    let start = intern(vec![program], &|| "".into(), &mut ids, &mut sets, &mut path);
    let mut at = 1;
    while at < sets.len() {
        // Everything reachable without a token, in the order written; behind a missing semicolon separately.
        let mut seen = vec![false; b.nodes.len()];
        let mut strong = Vec::new();
        let mut weak = Vec::new();
        let mut loose = Vec::new();
        fn walk(n: usize, nodes: &[Node], seen: &mut [bool], out: &mut Vec<usize>, cross: bool) {
            if std::mem::replace(&mut seen[n], true) {
                return;
            }
            out.push(n);
            for &e in &nodes[n].eps {
                walk(e, nodes, seen, out, cross);
            }
            if cross {
                for &e in nodes[n].weak.iter().chain(&nodes[n].loose) {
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
        for &n in &strong {
            for &e in &b.nodes[n].loose {
                walk(e, &b.nodes, &mut seen, &mut loose, true);
            }
        }
        let mut names: Vec<&str> = strong.iter().filter(|&&n| !b.nodes[n].edges.is_empty()).map(|&n| b.nodes[n].rule.as_str()).collect();
        names.sort();
        names.dedup();
        in_rules.push(names.join(" "));
        let mut row = [ERR; COLS];
        for class in 0..COLS as u8 {
            let of = |v: &[usize]| -> Vec<Edge> { v.iter().flat_map(|&n| b.nodes[n].edges.iter().copied()).filter(|e| e.class == class).collect() };
            let mut edges = of(&strong);
            let mut missing = 0;
            if edges.is_empty() {
                missing = ASI;
                // `a \n (b) => c`: the parenthesis could be a call's, so no semicolon goes in front of it.
                if (class == LPA || class == LAG) && strong.iter().any(|&n| b.nodes[n].edges.iter().any(|e| e.class == LP)) {
                    continue;
                }
                edges = of(&weak);
                if edges.is_empty() {
                    missing = LOOSE;
                    edges = of(&loose);
                }
            }
            let Some(&first) = edges.first() else { continue };
            let same = |e: &Edge| {
                e.role == first.role
                    && e.check == first.check
                    && match (e.act, first.act) {
                        (Act::Shift(_), Act::Shift(_)) | (Act::Pop, Act::Pop) => true,
                        (Act::Push { body: x, .. }, Act::Push { body: y, .. }) => x == y,
                        _ => false,
                    }
            };
            for e in edges.iter().filter(|e| !same(e)) {
                let name = |r: Role| format!("{}{}", roles::NAMES[r.0 as usize], ["", "_T"][r.1 as usize]);
                let text = format!("{} as {} rather than {}", class_name(class), name(first.role), name(e.role));
                *conflicts.entry(text).or_default() += 1;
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
            // A closer and the end of the file need no line break in front of them.
            let missing = if missing == ASI && (closes(class) || class == EOF) { 0 } else { missing };
            let why = missing | if first.check { CHECK } else { 0 };
            let (role, variant) = first.role;
            let here = path[at].clone();
            let how = |suffix: &str| format!("{here}{}{}{suffix}", if here.is_empty() { "" } else { " " }, class_name(class));
            row[class as usize] = match first.act {
                Act::Shift(_) => Step { role, variant, why, next: intern(to, &|| how(""), &mut ids, &mut sets, &mut path) as u16, cont: 0, opens: false },
                Act::Push { body, .. } => {
                    let cont = intern(to, &|| how(" .."), &mut ids, &mut sets, &mut path) as u16;
                    Step { role, variant, why, next: intern(vec![b.bodies[body]], &|| how(""), &mut ids, &mut sets, &mut path) as u16, cont, opens: true }
                }
                Act::Pop => Step { role, variant, why, next: 0, cont: 0, opens: false },
            };
        }
        steps.push(row);
        at += 1;
    }
    let end = |r: &[Step; COLS]| r[EOF as usize].role != roles::ERROR;
    let ends: Vec<bool> = steps.iter().map(end).collect();
    let raw = steps.len();

    // Merge states that cannot be told apart.
    let mut block: Vec<usize> = vec![0; raw];
    let mut count = 0;
    loop {
        let mut keys: HashMap<Vec<(u32, usize, usize)>, usize> = HashMap::new();
        let mut fresh = vec![0; raw];
        for (s, row) in steps.iter().enumerate() {
            let what = |e: &Step| e.role as u32 | (e.opens as u32) << 8 | (e.variant as u32) << 16 | (e.why as u32) << 24;
            let mut key: Vec<(u32, usize, usize)> = row.iter().map(|e| (what(e), block[e.next as usize], block[e.cont as usize])).collect();
            key.push((ends[s] as u32 + if s == 0 { 2 } else { 0 }, block[s], 0));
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
    let mut rules = Vec::new();
    let mut out_ends = Vec::new();
    for s in 0..raw {
        if block[s] == out.len() {
            out.push(steps[s].map(|e| Step { next: block[e.next as usize] as u16, cont: block[e.cont as usize] as u16, ..e }));
            names.push(path[s].clone());
            rules.push(in_rules[s].clone());
            out_ends.push(ends[s]);
        }
    }
    Automaton {
        steps: out,
        start: block[start] as u16,
        ends: out_ends,
        path: names,
        rules,
        conflicts: conflicts.into_iter().map(|(t, n)| format!("{n:>5} x {t}")).collect(),
        nodes: b.nodes.len(),
        raw,
    }
}

impl Automaton {
    /// Renumbers the states; `order[new] = old`, 0 stays 0.
    pub fn reorder(self, order: &[usize]) -> Automaton {
        assert!(order.len() == self.steps.len() && order[0] == 0);
        let mut to = vec![0u16; order.len()];
        for (new, &old) in order.iter().enumerate() {
            to[old] = new as u16;
        }
        Automaton {
            steps: order.iter().map(|&o| self.steps[o].map(|e| Step { next: to[e.next as usize], cont: to[e.cont as usize], ..e })).collect(),
            start: to[self.start as usize],
            ends: order.iter().map(|&o| self.ends[o]).collect(),
            path: order.iter().map(|&o| self.path[o].clone()).collect(),
            rules: order.iter().map(|&o| self.rules[o].clone()).collect(),
            ..self
        }
    }
}
