//! Shared pieces of the fuzzers: programs as lists of token texts, a harness that lexes and runs every
//! parser on a text, seeds cut from the corpus, and a minimiser.
#[cfg(feature = "others")]
pub mod others;

/// Every parser there is.
pub fn parsers() -> Vec<Box<dyn Parser>> {
    #[allow(unused_mut)]
    let mut v = automaton::parsers::all();
    #[cfg(feature = "others")]
    v.extend(others::others());
    v
}

use std::collections::HashMap;

use automaton::auto::Auto;
use automaton::lean::Nodes;
use automaton::parsers::Parser;
use automaton::roles::{ATTRS, HAS_LINK, WITH, norm};
use automaton::tape::{Out, Tape};
use oxc_allocator::Allocator;
use oxc_lexer::{LexOptions, Lexer, PAD, TokenKind, Tokens};
use oxc_parser::{ParseOptions, Parser as OxcParser};
use oxc_span::SourceType;

/// xorshift64*
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) * n as u64 >> 32) as usize
    }
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

/// What stands in front of a token.
pub const SEPS: [&str; 7] = [" ", "\n", "/*\n*/", "\u{2028}", "\r", "/**/", " //x\n"];

/// One token of a program: its text (interned) and the separator in front of it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Tok {
    pub text: u32,
    pub sep: u8,
}

#[derive(Default)]
pub struct Texts {
    pub list: Vec<Box<str>>,
    map: HashMap<Box<str>, u32>,
}
impl Texts {
    pub fn add(&mut self, s: &str) -> u32 {
        if let Some(&i) = self.map.get(s) {
            return i;
        }
        let i = self.list.len() as u32;
        self.list.push(s.into());
        self.map.insert(s.into(), i);
        i
    }
    pub fn get(&self, i: u32) -> &str {
        &self.list[i as usize]
    }
}

pub type Prog = Vec<Tok>;

pub fn render(p: &[Tok], texts: &Texts, out: &mut Vec<u8>) {
    out.clear();
    for (i, t) in p.iter().enumerate() {
        if i > 0 || t.sep != 0 {
            out.extend_from_slice(SEPS[t.sep as usize].as_bytes());
        }
        out.extend_from_slice(texts.get(t.text).as_bytes());
    }
}

pub fn show(p: &[Tok], texts: &Texts) -> String {
    let mut v = Vec::new();
    render(p, texts, &mut v);
    String::from_utf8_lossy(&v).replace('\n', "\\n").replace('\u{2028}', "\\u2028").replace('\r', "\\r")
}

/// Splits a text into tokens with the lexer. `None` if the lexer complains.
pub fn split(h: &mut Harness, text: &str, module: bool, texts: &mut Texts) -> Option<Prog> {
    if !h.lex(text.as_bytes(), module) {
        return None;
    }
    let n = h.n;
    let mut v = Vec::with_capacity(n);
    let mut last = 0;
    for i in 0..n {
        let s = h.tokens.spans()[i];
        let gap = &text[last..s.start as usize];
        let nl = gap.contains(['\n', '\r', '\u{2028}', '\u{2029}']);
        v.push(Tok { text: texts.add(&text[s.start as usize..s.end as usize]), sep: nl as u8 });
        last = s.end as usize;
    }
    Some(v)
}

/// Language of the programs, from the environment: MODE=js, jsx, ts, tsx or dts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mode {
    pub ts: bool,
    pub jsx: bool,
    pub dts: bool,
}
pub fn mode() -> Mode {
    let m = std::env::var("MODE").unwrap_or("ts".into());
    Mode { ts: matches!(m.as_str(), "ts" | "tsx" | "dts"), jsx: matches!(m.as_str(), "jsx" | "tsx"), dts: m == "dts" }
}

pub struct Harness {
    pub mode: Mode,
    pub lexer: Lexer,
    pub tokens: Tokens,
    pub bytes: Vec<u8>,
    pub len: usize,
    pub n: usize,
    pub module: bool,
    pub pad: Vec<u8>,
    pub a: Out,
    pub b: Out,
    alloc: Allocator,
}

pub const SIZE: usize = 1 << 13;

/// The program being parsed, for the watchdog.
struct Now {
    text: [std::sync::atomic::AtomicU8; 4096],
    len: std::sync::atomic::AtomicUsize,
    count: std::sync::atomic::AtomicUsize,
    who: std::sync::atomic::AtomicUsize,
}
static NOW: Now = Now {
    text: [const { std::sync::atomic::AtomicU8::new(0) }; 4096],
    len: std::sync::atomic::AtomicUsize::new(0),
    count: std::sync::atomic::AtomicUsize::new(0),
    who: std::sync::atomic::AtomicUsize::new(0),
};
use std::sync::atomic::Ordering::Relaxed;

/// Reports the program on which some parser does not come back and ends the process.
pub fn watchdog() {
    std::thread::spawn(|| {
        let mut last = usize::MAX;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let c = NOW.count.load(Relaxed);
            if c == last {
                let n = NOW.len.load(Relaxed);
                let v: Vec<u8> = NOW.text[..n.min(4096)].iter().map(|b| b.load(Relaxed)).collect();
                println!("HANG of {} on {:?}", ["recursive descent", "the parser", "oxc_parser"][NOW.who.load(Relaxed)], String::from_utf8_lossy(&v));
                std::process::exit(9);
            }
            last = if c == 0 { usize::MAX } else { c };
        }
    });
}
/// The input at work when something panics.
fn tell() {
    std::panic::set_hook(Box::new(|e| {
        let n = NOW.len.load(Relaxed);
        let v: Vec<u8> = NOW.text[..n.min(4096)].iter().map(|b| b.load(Relaxed)).collect();
        println!("PANIC of {} on {:?}: {e}", ["recursive descent", "the parser", "oxc_parser"][NOW.who.load(Relaxed)], String::from_utf8_lossy(&v));
    }));
}
fn note(bytes: &[u8], who: usize) {
    NOW.who.store(who, Relaxed);
    for (a, b) in NOW.text.iter().zip(bytes) {
        a.store(*b, Relaxed);
    }
    NOW.len.store(bytes.len(), Relaxed);
    NOW.count.store(NOW.count.load(Relaxed) + 1, Relaxed);
}

impl Default for Harness {
    fn default() -> Self {
        tell();
        Self {
            mode: mode(),
            lexer: Lexer::new(),
            tokens: Tokens::new(),
            bytes: Vec::new(),
            len: 0,
            n: 0,
            module: false,
            pad: Vec::new(),
            a: Out::with_len(SIZE),
            b: Out::with_len(SIZE),
            alloc: Allocator::default(),
        }
    }
}

impl Harness {
    /// Lexes `text`. False if the lexer reports an error or the text is too long.
    pub fn lex(&mut self, text: &[u8], module: bool) -> bool {
        self.bytes.clear();
        self.bytes.extend_from_slice(text);
        self.len = text.len();
        self.bytes.resize(self.len + PAD, 0);
        if cfg!(debug_assertions) {
            // For AddressSanitizer: nothing behind the end.
            self.bytes.shrink_to_fit();
        }
        self.module = module;
        let opts = LexOptions { source_type_module: module, ts: self.mode.ts, jsx: self.mode.jsx, ..Default::default() };
        self.lexer.lex(&self.bytes, self.len, opts, &mut self.tokens);
        self.n = self.tokens.token_count();
        if self.n > SIZE - 64 || !self.tokens.diagnostics().is_empty() {
            return false;
        }
        let n = self.n;
        let kinds = self.tokens.kinds();
        if kinds[..n].iter().any(|&k| k == TokenKind::Invalid) {
            return false;
        }
        self.pad.clear();
        self.pad.resize(64, TokenKind::Semi as u8);
        self.pad.extend(kinds[..n].iter().map(|&k| k as u8));
        self.pad.resize(n + 64 + 128, TokenKind::Eof as u8);
        if cfg!(debug_assertions) {
            self.pad.shrink_to_fit();
        }
        true
    }

    pub fn tape(&self) -> Tape<'_> {
        let kinds: &[TokenKind] = self.tokens.kinds();
        // SAFETY: TokenKind is repr(u8).
        let kinds = unsafe { std::slice::from_raw_parts(kinds.as_ptr().cast::<u8>(), kinds.len()) };
        Tape { kinds, spans: self.tokens.spans(), src: &self.bytes, n: self.n, module: self.module, ts: self.mode.ts, jsx: self.mode.jsx, pad: &self.pad, eofs: &[] }
    }

    pub fn kind_key(&self) -> Vec<u8> {
        self.tape().kinds[..self.n].to_vec()
    }

    fn clear(o: &mut Out, n: usize) {
        o.role[..n + 64].fill(0);
        o.link[..n + 64].fill(0);
    }

    /// Runs recursive descent (into `a`).
    pub fn rd(&mut self) -> Result<(), usize> {
        let mut a = std::mem::replace(&mut self.a, Out { role: Vec::new(), link: Vec::new() });
        Self::clear(&mut a, self.n);
        note(&self.bytes[..self.len], 0);
        let r = automaton::rdt::parse(&self.tape(), &mut a);
        self.a = a;
        r
    }

    /// Runs `p` (into `b`).
    pub fn run(&mut self, p: &mut dyn Parser) -> bool {
        let mut b = std::mem::replace(&mut self.b, Out { role: Vec::new(), link: Vec::new() });
        Self::clear(&mut b, self.n);
        note(&self.bytes[..self.len], 1);
        let r = p.parse(&self.tape(), &mut b);
        self.b = b;
        r
    }

    /// Fills the output with rubbish, so that whoever reads what the parser has not written is found out, and runs `p`.
    pub fn run_on_garbage(&mut self, p: &mut dyn Parser, x: u64) -> bool {
        let mut b = std::mem::replace(&mut self.b, Out { role: Vec::new(), link: Vec::new() });
        for i in 0..self.n + 64 {
            b.role[i] = (x >> (i & 31)) as u8 & 0x7F;
            b.link[i] = ((x >> (i % 23)) as u32).wrapping_mul(i as u32 | 1) % (self.n as u32 + 64);
        }
        note(&self.bytes[..self.len], 1);
        let r = p.parse(&self.tape(), &mut b);
        self.b = b;
        r
    }

    /// First token where the trees in `a` (recursive descent) and `b` (parser `p`) differ.
    pub fn difference(&self, p: &dyn Parser) -> Option<usize> {
        let t = self.tape();
        (0..self.n).find(|&i| {
            let (x, y) = (norm(self.a.role[i]), norm(self.b.role[i]));
            if x != y {
                return true;
            }
            // Recursive descent leaves the `with` behind a source without a link.
            if !HAS_LINK[x as usize] || x == WITH && self.b.role[i + 1] == ATTRS {
                return false;
            }
            p.full_link(&t, &self.b, i) != Some(self.a.link[i] as usize)
        })
    }

    /// `None` if oxc_parser accepts the last text, else its first message.
    pub fn oxc(&mut self) -> Option<String> {
        let Ok(text) = std::str::from_utf8(&self.bytes[..self.len]) else { return Some("utf-8".into()) };
        let m = self.mode;
        let st = match (m.ts, m.dts, self.module) {
            (_, true, _) => SourceType::d_ts(),
            (true, _, _) => SourceType::ts(),
            (_, _, true) => SourceType::mjs(),
            _ => SourceType::script(),
        };
        let st = st.with_jsx(m.jsx).with_module(self.module);
        self.alloc.reset();
        note(&self.bytes[..self.len], 2);
        let r = OxcParser::new(&self.alloc, text, st)
            .with_options(ParseOptions { allow_return_outside_function: true, ..Default::default() })
            .parse();
        if r.diagnostics.is_empty() && !r.fatal_error {
            return None;
        }
        Some(r.diagnostics.iter().next().map_or_else(|| "fatal".to_string(), |d| d.message.to_string()))
    }
}

/// Statements of at most `max` tokens cut from the files under `paths`, at most `per_file` from each.
pub fn seeds(h: &mut Harness, paths: Vec<String>, max: usize, per_file: usize, rng: &mut Rng, texts: &mut Texts) -> Vec<(Prog, bool)> {
    use automaton::roles::{BLOCK, FNBODY, NS_BODY};
    let mut seen: HashMap<Vec<u8>, ()> = HashMap::new();
    let mut out = Vec::new();
    for path in paths {
        let input = automaton::input::load(&path);
        if input.len > 3_000_000 {
            continue;
        }
        let mut tokens = Tokens::new();
        automaton::tape::lex(&input, &mut tokens);
        let pad = automaton::tape::pad_kinds(&tokens);
        let t = automaton::tape::tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        let mut p = Auto::default();
        p.reserve(t.n);
        if t.n < 4 || p.parse(&t, &mut o).is_err() {
            continue;
        }
        let tree = p.ast(&t, o.role.as_ptr());
        let mut found = Vec::new();
        let list = |mut i: usize, end: usize, found: &mut Vec<(usize, usize)>| {
            while i < end {
                let e = tree.stmt_end(i);
                if e <= i || e > end {
                    return;
                }
                if e - i <= max {
                    found.push((i, e));
                }
                i = e;
            }
        };
        list(0, t.n, &mut found);
        for i in 0..t.n {
            let r = tree.role(i);
            if r == BLOCK || r == FNBODY || r == NS_BODY {
                list(i + 1, tree.link(i), &mut found);
            }
        }
        // Shuffle, then keep statements with unseen shapes.
        for i in (1..found.len()).rev() {
            let j = rng.below(i + 1);
            found.swap(i, j);
        }
        let mut taken = 0;
        for (s, e) in found {
            if taken >= per_file {
                break;
            }
            let key = t.kinds[s..e].to_vec();
            if key.len() < 3 || seen.contains_key(&key) {
                continue;
            }
            let text = std::str::from_utf8(&input.bytes[t.spans[s].start as usize..t.spans[e - 1].end as usize]).unwrap_or("");
            if text.len() > 20_000 {
                continue;
            }
            let module = input.module;
            let mut prog = None;
            for wrap in [("", ""), ("async function f() {", "}"), ("function* f() {", "}"), ("async function* f() {", "}")] {
                let text = format!("{}{text}{}", wrap.0, wrap.1);
                let Some(x) = split(h, &text, module, texts) else { continue };
                if h.rd().is_ok() && h.oxc().is_none() {
                    prog = Some(x);
                    break;
                }
            }
            let Some(prog) = prog else { continue };
            seen.insert(key, ());
            out.push((prog, module));
            taken += 1;
        }
    }
    out
}

/// Token texts to insert, roughly one per kind that matters.
pub const TOKENS: &[&str] = &[
    "a", "b", "x", "f", "get", "set", "of", "async", "await", "yield", "let", "static", "from", "as", "using", "accessor", "constructor", "eval",
    "1", "1n", "'s'", "\"use strict\"", "/r/g", "`t`", "`h${", "}m${", "}t`", "#p", "\\u0061", "{", "}", "(", ")", "[", "]", ".", "...", ";", ",", ":", "?", "?.", "??", "??=", "=>", "<", ">", "=", "==", "===",
    "!", "+", "++", "+=", "-", "--", "*", "**", "*=", "**=", "/", "%", "&", "&&", "&&=", "|", "||", "||=", "^", "~", "<<", ">>", ">>>", "break", "case", "catch",
    "class", "const", "continue", "debugger", "default", "delete", "do", "else", "export", "extends", "finally", "for", "function", "if",
    "import", "in", "instanceof", "new", "null", "return", "super", "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while",
    "with", "0x1", ".5", "enum", "target", "meta", "@", "undefined", "name", "'\\u0061'",
];
/// More for TypeScript.
pub const TYPES: &[&str] = &[
    "type", "interface", "namespace", "module", "declare", "abstract", "readonly", "keyof", "infer", "is", "asserts", "satisfies", "unique", "override",
    "public", "private", "protected", "implements", "global", "any", "string", "number", "never", "unknown", "object", "symbol", "out", "<", "<", ">", ">", ":",
    ":", "?", "=>", "extends", "|", "&", "as", "T", "U", "-", "require",
];
/// More for JSX.
pub const TAGS: &[&str] = &["<a>", "</a>", "<a/>", "<>", "</>", "<a", "/>", "</a", "a-b", "{x}", "text", "<A.B>", "</A.B>", "<a:b/>", "{...x}", "{}"];

/// Applies one to three random edits. `donor` is another program to take tokens from.
pub fn mutate(p: &Prog, donor: &Prog, pool: &[u32], rng: &mut Rng) -> Prog {
    let mut q = p.clone();
    if p.is_empty() {
        return q;
    }
    let edits = 1 + rng.below(4) / 2;
    for _ in 0..edits.max(1) {
        let n = q.len();
        if n == 0 {
            q.push(Tok { text: *rng.pick(pool), sep: 0 });
            continue;
        }
        let i = rng.below(n);
        match rng.below(13) {
            0 | 1 => {
                q.remove(i);
            }
            2 => {
                q.insert(i, Tok { text: *rng.pick(pool), sep: 0 });
            }
            3 => {
                let t = *rng.pick(p);
                q.insert(i, t);
            }
            4 => {
                let t = q[i];
                q.insert(i, t);
            }
            5 => {
                let j = rng.below(n);
                q.swap(i, j);
            }
            6 => {
                if i + 1 < n {
                    q.swap(i, i + 1);
                }
            }
            7 | 8 => q[i].text = *rng.pick(pool),
            9 => q[i].text = rng.pick(p).text,
            10 => q[i].sep = if q[i].sep == 0 { 1 + rng.below(SEPS.len() - 1) as u8 } else { 0 },
            11 => {
                // Copy a run of the donor or of the program itself.
                let from = if rng.chance(50) { donor } else { p };
                if !from.is_empty() {
                    let s = rng.below(from.len());
                    let e = (s + 1 + rng.below(6)).min(from.len());
                    let run: Vec<Tok> = from[s..e].to_vec();
                    q.splice(i..i, run);
                }
            }
            _ => {
                // Delete or move a run.
                let e = (i + 1 + rng.below(6)).min(n);
                let run: Vec<Tok> = q.drain(i..e).collect();
                if rng.chance(50) && !q.is_empty() {
                    let at = rng.below(q.len() + 1);
                    q.splice(at..at, run);
                }
            }
        }
    }
    q
}

/// What the texts are for `recombine`: 1 opens a bracket, 2 closes one, 3 both (`}m${`), 4 separates, 0 the others.
pub fn classes(texts: &Texts) -> Vec<u8> {
    texts
        .list
        .iter()
        .map(|t| match &**t {
            "(" | "[" | "{" | "${" => 1,
            ")" | "]" | "}" => 2,
            t if t.starts_with('`') && t.ends_with("${") => 1,
            t if t.len() > 1 && t.starts_with('}') && t.ends_with("${") => 3,
            t if t.len() > 1 && t.starts_with('}') && t.ends_with('`') => 2,
            "," | ";" | "=" | "=>" | "?" | ":" | "&&" | "||" | "??" | "<" | ">" | "|" | "&" | "in" | "of" | "as" | "extends" | "return" | "+" | "!" | "..." | "await" | "yield" | "new" | "async"
            | "case" | "default" | "export" | "else" | "do" | "satisfies" | "is" | "typeof" | "implements" | "static" | "public" => 4,
            _ => 0,
        })
        .collect()
}
/// A piece of `p` between two separators or brackets, balanced: an expression, a type, a parameter, a statement and so on.
fn piece(p: &Prog, class: &[u8], rng: &mut Rng) -> (usize, usize) {
    let of = |i: usize| class[p[i].text as usize];
    let mut i = 0;
    for _ in 0..12 {
        i = rng.below(p.len() + 1);
        if i == 0 || matches!(of(i - 1), 1 | 3 | 4) {
            break;
        }
    }
    let mut depth = 0;
    let mut j = i;
    let further = rng.below(100);
    while j < p.len() {
        match of(j) {
            1 => depth += 1,
            2 | 3 if depth == 0 => break,
            2 => depth -= 1,
            4 if depth == 0 && j > i && !rng.chance(further) => break,
            _ => {}
        }
        j += 1;
    }
    (i, j)
}
/// Puts a piece of `donor` in the place of a piece of `p`, or around it.
pub fn recombine(p: &Prog, donor: &Prog, class: &[u8], rng: &mut Rng) -> Prog {
    let mut q = p.clone();
    if p.is_empty() || donor.is_empty() {
        return q;
    }
    let (i, j) = piece(p, class, rng);
    let (k, l) = piece(donor, class, rng);
    q.splice(i..j, donor[k..l].iter().copied());
    q
}

/// Smallest program for which `bad` still holds, by deleting and simplifying tokens.
pub fn minimise(p: &Prog, simple: &[u32], bad: &mut dyn FnMut(&Prog) -> bool) -> Prog {
    let mut p = p.clone();
    loop {
        let before = p.clone();
        let mut size = (p.len() / 2).max(1);
        loop {
            let mut i = 0;
            while i < p.len() {
                let mut q = p.clone();
                q.drain(i..(i + size).min(p.len()));
                if bad(&q) {
                    p = q;
                } else {
                    i += 1;
                }
            }
            if size == 1 {
                break;
            }
            size /= 2;
        }
        // Pairs that only disappear together, such as brackets.
        let mut i = 0;
        while i < p.len() {
            let mut j = i + 1;
            let mut hit = false;
            while j < p.len() {
                let mut q = p.clone();
                q.remove(j);
                q.remove(i);
                if bad(&q) {
                    p = q;
                    hit = true;
                    break;
                }
                j += 1;
            }
            if !hit {
                i += 1;
            }
        }
        for i in 0..p.len() {
            if p[i].sep != 0 {
                for s in [0, 1] {
                    if p[i].sep != s {
                        let mut q = p.clone();
                        q[i].sep = s;
                        if bad(&q) {
                            p = q;
                            break;
                        }
                    }
                }
            }
            for &t in simple {
                if p[i].text == t {
                    break;
                }
                let mut q = p.clone();
                q[i].text = t;
                if bad(&q) {
                    p = q;
                    break;
                }
            }
        }
        if p == before {
            return p;
        }
    }
}
