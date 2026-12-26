//! One text through all parsers. `rdt` says what is right, oxc_parser says whether `rdt` is.
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering::Relaxed};

use crate::expect::X;
use automaton::auto::Auto;
use automaton::engine::Engine;
use automaton::lean::Nodes;
use automaton::roles::{ATTRS, HAS_LINK, NAMES, WITH, norm};
use automaton::tape::{Out, Tape};
use oxc_allocator::Allocator;
use oxc_lexer::{LexOptions, Lexer, PAD, TokenKind, Tokens};
use oxc_parser::{ParseOptions, Parser};
use oxc_span::SourceType;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Lang {
    pub ts: bool,
    pub jsx: bool,
    pub dts: bool,
    pub module: bool,
}
impl Lang {
    /// js, jsx, ts, tsx, dts; a trailing `m` or `s` for module or script, else as `automaton::input` does it for files.
    pub fn from(s: &str) -> Option<Self> {
        let (s, module) = match s.as_bytes().last()? {
            b'm' => (&s[..s.len() - 1], Some(true)),
            b's' if s.len() > 2 && !matches!(s, "js" | "ts" | "dts") => (&s[..s.len() - 1], Some(false)),
            _ => (s, None),
        };
        let ts = matches!(s, "ts" | "tsx" | "dts");
        if !ts && !matches!(s, "js" | "jsx") {
            return None;
        }
        Some(Self { ts, jsx: matches!(s, "tsx" | "jsx"), dts: s == "dts", module: module.unwrap_or(ts) })
    }
    pub fn name(self) -> String {
        let s = match (self.ts, self.jsx, self.dts) {
            (_, _, true) => "dts",
            (true, true, _) => "tsx",
            (true, ..) => "ts",
            (_, true, _) => "jsx",
            _ => "js",
        };
        format!("{s}{}", if self.module { "m" } else { "s" })
    }
    pub fn source_type(self) -> SourceType {
        let s = match (self.ts, self.dts, self.module) {
            (_, true, _) => SourceType::d_ts(),
            (true, ..) => SourceType::ts(),
            (_, _, true) => SourceType::mjs(),
            _ => SourceType::script(),
        };
        s.with_jsx(self.jsx).with_module(self.module)
    }
}

/// The text at work, for reports of panics and hangs.
struct Now {
    text: [AtomicU8; 1 << 16],
    len: AtomicUsize,
    count: AtomicUsize,
    who: AtomicUsize,
}
static NOW: Now = Now { text: [const { AtomicU8::new(0) }; 1 << 16], len: AtomicUsize::new(0), count: AtomicUsize::new(0), who: AtomicUsize::new(0) };
const WHO: [&str; 7] = ["rdt", "v5", "fall_back", "oxc_parser", "the lexer", "v6", "v6's fallback"];

/// NOW=<file>: the text at work goes there too, so that it outlives a crash: who works on it, then the text.
static FILE: std::sync::LazyLock<Option<std::fs::File>> = std::sync::LazyLock::new(|| std::env::var("NOW").ok().map(|f| std::fs::File::create(f).unwrap()));

pub fn note(bytes: &[u8], who: usize) {
    if let Some(mut f) = FILE.as_ref() {
        use std::io::{Seek, Write};
        f.rewind().unwrap();
        f.write_all(&[b'0' + who as u8, b'\n']).unwrap();
        if who == 4 {
            f.set_len(2).unwrap();
            f.write_all(bytes).unwrap();
        }
    }
    NOW.who.store(who, Relaxed);
    if who == 4 {
        for (a, b) in NOW.text.iter().zip(bytes) {
            a.store(*b, Relaxed);
        }
        NOW.len.store(bytes.len(), Relaxed);
    }
    NOW.count.fetch_add(1, Relaxed);
}
fn at_work() -> String {
    let n = NOW.len.load(Relaxed);
    let v: Vec<u8> = NOW.text[..n.min(1 << 16)].iter().map(|b| b.load(Relaxed)).collect();
    if let Ok(f) = std::env::var("CRASH") {
        let _ = std::fs::write(f, &v);
    }
    let s = String::from_utf8_lossy(&v).to_string();
    format!("{} on {} bytes: {:?}", WHO[NOW.who.load(Relaxed)], n, s.chars().take(3000).collect::<String>())
}
/// What to do before the process ends because something does not come back.
pub static LAST_WORDS: std::sync::Mutex<Option<Box<dyn Fn() + Send>>> = std::sync::Mutex::new(None);

/// Names the text when something panics or does not come back.
pub fn watch(seconds: u64) {
    std::panic::set_hook(Box::new(|e| println!("PANIC of {}: {e}", at_work())));
    std::thread::spawn(move || {
        let mut last = usize::MAX;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(seconds));
            let c = NOW.count.load(Relaxed);
            if c == last {
                println!("HANG of {}", at_work());
                if let Some(f) = &*LAST_WORDS.lock().unwrap() {
                    f();
                }
                std::process::exit(9);
            }
            last = if c == 0 { usize::MAX } else { c };
        }
    });
}

/// Something that is not as it should be: `key` says what kind, for counting and shrinking.
#[derive(Clone, Debug)]
pub struct Found {
    pub key: String,
    pub detail: String,
}

/// A lexed text.
pub struct Text {
    pub lang: Lang,
    pub lexer: Lexer,
    pub tokens: Tokens,
    pub bytes: Vec<u8>,
    pub len: usize,
    pub n: usize,
    pub pad: Vec<u8>,
}
impl Text {
    pub fn new(lang: Lang) -> Self {
        Self { lang, lexer: Lexer::new(), tokens: Tokens::new(), bytes: Vec::new(), len: 0, n: 0, pad: Vec::new() }
    }
    /// Lexes `text`; false if the lexer complains.
    pub fn lex(&mut self, text: &[u8]) -> bool {
        note(text, 4);
        self.bytes.clear();
        self.bytes.extend_from_slice(text);
        self.len = text.len();
        self.bytes.resize(self.len + PAD, 0);
        let l = self.lang;
        let opts = LexOptions { source_type_module: l.module, ts: l.ts, jsx: l.jsx, ..Default::default() };
        self.lexer.lex(&self.bytes, self.len, opts, &mut self.tokens);
        self.n = self.tokens.token_count();
        let n = self.n;
        self.pad.clear();
        self.pad.resize(64, TokenKind::Semi as u8);
        self.pad.extend(self.tokens.kinds()[..n].iter().map(|&k| k as u8));
        self.pad.resize(n + 64 + 128, TokenKind::Eof as u8);
        self.tokens.diagnostics().is_empty() && !self.tokens.kinds()[..n].contains(&TokenKind::Invalid)
    }
    pub fn tape(&self) -> Tape<'_> {
        let kinds: &[TokenKind] = self.tokens.kinds();
        // SAFETY: TokenKind is repr(u8).
        let kinds = unsafe { std::slice::from_raw_parts(kinds.as_ptr().cast::<u8>(), kinds.len()) };
        Tape { kinds, spans: self.tokens.spans(), src: &self.bytes, n: self.n, module: self.lang.module, ts: self.lang.ts, jsx: self.lang.jsx, pad: &self.pad, eofs: &[] }
    }
    /// How deep the brackets are nested, more or less.
    pub fn depth(&self) -> usize {
        use TokenKind::*;
        let (mut d, mut most) = (0i32, 0);
        for k in &self.tokens.kinds()[..self.n] {
            match k {
                LParen | LBracket | LBrace | TemplateHead | TemplateHeadCooked => d += 1,
                RParen | RBracket | RBrace | TemplateTail | TemplateTailCooked => d -= 1,
                _ => {}
            }
            most = most.max(d);
        }
        most as usize
    }
    pub fn around(&self, i: usize) -> String {
        automaton::parsers::around(&self.tape(), i)
    }
    pub fn kind(&self, i: usize) -> String {
        if i >= self.n { "Eof".into() } else { format!("{:?}", self.tokens.kinds()[i]) }
    }
}

pub struct Check {
    pub text: Text,
    pub a: Out,
    pub b: Out,
    pub auto: Auto,
    pub lazy: Auto,
    pub engine: Engine,
    alloc: Allocator,
    /// Compare with oxc_parser too.
    pub oxc: bool,
    /// Compare several numbers of streams.
    pub streams: bool,
    /// oxc_parser is not asked about programs nested deeper than this: it can take exponential time.
    pub limit: usize,
    /// What a run writes over before it starts, so that nothing left from an earlier one can be right by accident.
    pub fill: u32,
    /// Counters: accepted by rdt, refused by rdt, accepted by v5 alone, accepted by oxc.
    pub count: [usize; 4],
    /// Programs v5 accepts: refused, accepted by v6.
    pub six: [usize; 2],
    /// Whether rdt accepted the last text, and v5 without help, and oxc.
    pub last: (bool, bool, bool),
}

impl Check {
    pub fn new(lang: Lang) -> Self {
        let mut lazy = Auto::default();
        lazy.far_too = false;
        let mut engine = Engine::default();
        engine.exact = true;
        Self {
            text: Text::new(lang),
            a: Out::with_len(0),
            b: Out::with_len(0),
            auto: Auto::default(),
            lazy,
            engine,
            alloc: Allocator::default(),
            oxc: true,
            streams: true,
            limit: 12,
            fill: 0x7777_7777,
            count: [0; 4],
            six: [0; 2],
            last: (false, false, false),
        }
    }

    pub fn clear(o: &mut Out, n: usize, fill: u32) {
        o.role.clear();
        o.role.resize(n + 64, fill as u8);
        o.link.clear();
        o.link.resize(n + 64, fill);
    }

    /// Recursive descent into `a`.
    pub fn rdt(&mut self) -> Result<(), usize> {
        Self::clear(&mut self.a, self.text.n, self.fill);
        note(&[], 0);
        automaton::rdt::parse(&self.text.tape(), &mut self.a)
    }
    /// The automaton alone into `b`; `lazy` for the one without the far list.
    pub fn v5(&mut self, lazy: bool, streams: usize) -> Result<(), automaton::auto::Stop> {
        Self::clear(&mut self.b, self.text.n, self.fill);
        note(&[], 1);
        let p = if lazy { &mut self.lazy } else { &mut self.auto };
        p.set(streams, 0);
        p.parse(&self.text.tape(), &mut self.b)
    }
    /// The engine that works in chunks, into `b`.
    pub fn v6(&mut self, streams: usize) -> Result<(), automaton::auto::Stop> {
        Self::clear(&mut self.b, self.text.n, self.fill);
        note(&[], 5);
        self.engine.streams = streams;
        self.engine.parse(&self.text.tape(), &mut self.b)
    }
    pub fn fall_back6(&mut self) -> Result<(), usize> {
        Self::clear(&mut self.b, self.text.n, self.fill);
        note(&[], 6);
        self.engine.fall_back(&self.text.tape(), &mut self.b)
    }
    /// The fallback of the automaton into `b`.
    pub fn fall_back(&mut self) -> Result<(), usize> {
        Self::clear(&mut self.b, self.text.n, self.fill);
        note(&[], 2);
        self.auto.fall_back(&self.text.tape(), &mut self.b)
    }

    /// First token where the trees in `a` and `b` differ: role and link of both.
    pub fn difference(&self, lazy: bool) -> Option<(usize, (u8, usize), (u8, usize))> {
        let t = self.text.tape();
        let p = if lazy { &self.lazy } else { &self.auto };
        self.differ(&t, &p.ast(&t, self.b.role.as_ptr()))
    }
    fn differ(&self, t: &Tape, ast: &automaton::read::Ast) -> Option<(usize, (u8, usize), (u8, usize))> {
        let _ = t;
        (0..self.text.n).find_map(|i| {
            let (x, y) = (norm(self.a.role[i]), norm(self.b.role[i]));
            if x != y {
                return Some((i, (x, 0), (y, 0)));
            }
            // Recursive descent leaves the `with` behind a source without a link.
            if !HAS_LINK[x as usize] || x == WITH && self.b.role[i + 1] == ATTRS {
                return None;
            }
            let (l, m) = (self.a.link[i] as usize, ast.full_link(i));
            (l != m).then_some((i, (x, l), (y, m)))
        })
    }

    /// `Ok` with the roles and links the AST asks for if oxc accepts the text.
    pub fn ask_oxc(&mut self) -> Result<(Vec<u8>, Vec<u32>, Vec<String>), String> {
        let Ok(text) = std::str::from_utf8(&self.text.bytes[..self.text.len]) else { return Err("not UTF-8".into()) };
        note(&[], 3);
        let alloc = std::mem::take(&mut self.alloc);
        let r = Parser::new(&alloc, text, self.text.lang.source_type()).with_options(ParseOptions::default()).parse();
        let answer = if r.fatal_error || !r.diagnostics.is_empty() {
            Err(r.diagnostics.iter().next().map_or_else(|| "fatal".to_string(), |d| d.message.to_string()))
        } else {
            let t = self.text.tape();
            let mut x = X::new(&t, self.text.len);
            x.program(&r.program);
            let X { role, link, err, .. } = x;
            Ok((role, link, err))
        };
        drop(r);
        let mut alloc = alloc;
        alloc.reset();
        self.alloc = alloc;
        answer
    }

    /// Runs everything on `text` and lists what is wrong.
    pub fn all(&mut self, text: &[u8]) -> Vec<Found> {
        let mut found = Vec::new();
        self.last = (false, false, false);
        if !self.text.lex(text) {
            if self.oxc && self.text.depth() <= self.limit && self.ask_oxc().is_ok() {
                self.last.2 = true;
                let why = self.text.tokens.diagnostics().iter().next().map_or("Invalid token".to_string(), |d| format!("{d:?}"));
                let key: String = why.chars().take_while(|c| !c.is_ascii_digit() && *c != '{').collect();
                found.push(Found { key: format!("lexer refuses, oxc accepts: {key}"), detail: why });
            }
            return found;
        }
        let truth = self.rdt();
        let oxc = if self.oxc && self.text.depth() <= self.limit { Some(self.ask_oxc()) } else { None };
        let says = match &oxc { Some(Ok(_)) => ", oxc accepts", Some(Err(_)) => ", oxc refuses", None => "" };
        self.last.0 = truth.is_ok();
        self.count[truth.is_err() as usize] += 1;
        let mut verdict = false;
        let mut lanes = None;
        let list: &[usize] = if !self.streams || self.text.n < 15 { &[1] } else if self.text.n < 63 { &[1, 2, 3] } else { &[1, 2, 3, 5, 8] };
        for (nth, &streams) in list.iter().enumerate() {
            let r = self.v5(false, streams);
            if nth == 0 {
                verdict = r.is_ok();
                self.count[2] += verdict as usize;
                self.last.1 = verdict;
            } else if r.is_ok() != verdict {
                found.push(Found { key: "streams: verdict".into(), detail: format!("{streams} streams: {:?}, one: {verdict}", r.err().map(|e| (e.0, e.1))) });
                continue;
            }
            if r.is_err() {
                continue;
            }
            if nth == 0 {
                lanes = Some(self.auto.snapshot(&self.b, self.text.n));
            } else {
                let mine = self.auto.snapshot(&self.b, self.text.n);
                let first = lanes.as_ref().unwrap();
                if let Some(l) = (0..4).find(|&l| first[l] != mine[l]) {
                    let i = (0..self.text.n).find(|&i| first[l][i] != mine[l][i]).unwrap();
                    found.push(Found { key: format!("streams: lane {}", ["role", "depth", "key", "span"][l]), detail: format!("{streams} streams, token {i}: {} / {}  {}", first[l][i], mine[l][i], self.text.around(i)) });
                }
            }
            if nth > 0 {
                continue;
            }
            if truth.is_err() {
                let i = truth.unwrap_err().min(self.text.n);
                found.push(Found { key: format!("v5 accepts, rdt refuses{says} at {} behind {}", self.text.kind(i), if i > 0 { self.text.kind(i - 1) } else { "nothing".into() }), detail: self.text.around(i) });
                continue;
            }
            if let Some((i, x, y)) = self.difference(false) {
                found.push(Found { key: format!("v5 tree: {} / {}{}", NAMES[x.0 as usize], NAMES[y.0 as usize], if x.0 == y.0 { " link" } else { "" }), detail: format!("token {i}: rdt {} v5 {}  {}", x.1, y.1, self.text.around(i)) });
            }
        }
        // The same in chunks. It may refuse more, because it has not all states.
        let mut six = None;
        for &streams in list {
            let r = self.v6(streams);
            if nth_differs(&mut six, r.is_ok()) {
                found.push(Found { key: "v6 streams: verdict".into(), detail: format!("{streams} streams: {:?}", r.err().map(|e| (e.0, e.1))) });
                continue;
            }
            if r.is_err() {
                continue;
            }
            if !verdict {
                found.push(Found { key: "v6 accepts, v5 refuses".into(), detail: format!("{streams} streams") });
                continue;
            }
            let mine = self.engine.snapshot(&self.b, self.text.n);
            let first = lanes.as_ref().unwrap();
            if let Some(l) = (0..4).find(|&l| first[l] != mine[l]) {
                let i = (0..self.text.n).find(|&i| first[l][i] != mine[l][i]).unwrap();
                found.push(Found { key: format!("v6 lanes: {}", ["role", "depth", "key", "span"][l]), detail: format!("{streams} streams, token {i}: v5 {} v6 {}  {}", first[l][i], mine[l][i], self.text.around(i)) });
            }
            if truth.is_ok() && streams == list[0] {
                let t = self.text.tape();
                if let Some((i, x, y)) = self.differ(&t, &self.engine.ast(&t, self.b.role.as_ptr())) {
                    found.push(Found { key: format!("v6 tree: {} / {}{}", NAMES[x.0 as usize], NAMES[y.0 as usize], if x.0 == y.0 { " link" } else { "" }), detail: format!("token {i}: rdt {} v6 {}  {}", x.1, y.1, self.text.around(i)) });
                }
            }
        }
        self.six[(six == Some(true)) as usize] += verdict as usize;
        // Without the far list
        let r = self.v5(true, 0);
        if r.is_ok() != verdict {
            found.push(Found { key: "v5m: verdict".into(), detail: format!("{:?}", r.err().map(|e| (e.0, e.1))) });
        } else if verdict && truth.is_ok() {
            if let Some((i, x, y)) = self.difference(true) {
                found.push(Found { key: format!("v5m tree: {} / {}{}", NAMES[x.0 as usize], NAMES[y.0 as usize], if x.0 == y.0 { " link" } else { "" }), detail: format!("token {i}: rdt {} v5m {}  {}", x.1, y.1, self.text.around(i)) });
            }
        }
        // The fallbacks: same verdict as rdt, same tree, same lanes as the automaton
        let r = self.fall_back6();
        if r.is_ok() != truth.is_ok() {
            found.push(Found { key: format!("v6 fallback: verdict {}", r.is_ok()), detail: format!("{r:?} rdt {truth:?}") });
        } else if r.is_ok() {
            let t = self.text.tape();
            if let Some((i, x, y)) = self.differ(&t, &self.engine.ast(&t, self.b.role.as_ptr())) {
                found.push(Found { key: format!("v6 fallback tree: {} / {}{}", NAMES[x.0 as usize], NAMES[y.0 as usize], if x.0 == y.0 { " link" } else { "" }), detail: format!("token {i}: rdt {} fallback {}  {}", x.1, y.1, self.text.around(i)) });
            }
        }
        let r = self.fall_back();
        if r.is_ok() != truth.is_ok() {
            found.push(Found { key: format!("fallback: verdict {}", r.is_ok()), detail: format!("{r:?} rdt {truth:?}") });
        } else if r.is_ok() {
            if let Some((i, x, y)) = self.difference(false) {
                found.push(Found { key: format!("fallback tree: {} / {}{}", NAMES[x.0 as usize], NAMES[y.0 as usize], if x.0 == y.0 { " link" } else { "" }), detail: format!("token {i}: rdt {} fallback {}  {}", x.1, y.1, self.text.around(i)) });
            }
            if let Some(first) = &lanes {
                let mine = self.auto.snapshot(&self.b, self.text.n);
                // Without a span the end has to be looked for, and the comparison of the trees has done that.
                let same = |l: usize, i: usize| first[l][i] == mine[l][i] || l == 3 && (first[3][i] == 0 || mine[3][i] == 0);
                if let Some((l, i)) = (0..4).flat_map(|l| (0..self.text.n).map(move |i| (l, i))).find(|&(l, i)| !same(l, i)) {
                    let role = |r: &[Vec<u8>; 4]| NAMES[r[0][i] as usize];
                    found.push(Found { key: format!("fallback lanes: {} at {} / {}", ["role", "depth", "key", "span"][l], role(first), role(&mine)), detail: format!("token {i}: v5 {} fallback {}  {}", first[l][i], mine[l][i], self.text.around(i)) });
                }
            }
        }
        let Some(oxc) = oxc else { return found };
        match (oxc, truth) {
            (Ok(_), Err(i)) => {
                self.count[3] += 1;
                self.last.2 = true;
                let i = i.min(self.text.n);
                found.push(Found { key: format!("rdt refuses at {} behind {}, oxc accepts", self.text.kind(i), if i > 0 { self.text.kind(i - 1) } else { "nothing".into() }), detail: self.text.around(i) });
            }
            (Err(m), Ok(())) => found.push(Found { key: format!("oxc refuses: {}", message(&m)), detail: m }),
            (Err(_), Err(_)) => {}
            (Ok((role, link, err)), Ok(())) => {
                self.count[3] += 1;
                self.last.2 = true;
                for i in 0..self.text.n {
                    let (x, y) = (role[i], norm(self.a.role[i]));
                    let links = HAS_LINK[x as usize] && !(x == WITH && role[i + 1] == ATTRS);
                    if x != y || links && link[i] != self.a.link[i] {
                        let why = err.first().cloned().unwrap_or_default();
                        found.push(Found { key: format!("oxc tree: {} / {}{}", NAMES[x as usize], NAMES[y as usize], if x == y { " link" } else { "" }), detail: format!("token {i}: oxc {} rdt {}  {} {why}", link[i], self.a.link[i], self.text.around(i)) });
                        break;
                    }
                }
            }
        }
        found
    }
}

/// Whether `now` is another verdict than the first one.
fn nth_differs(first: &mut Option<bool>, now: bool) -> bool {
    *first.get_or_insert(now) != now
}

/// A message without the names in it.
fn message(m: &str) -> String {
    let mut s = String::new();
    let mut quoted = false;
    for c in m.chars() {
        if c == '`' || c == '\'' || c == '"' {
            quoted = !quoted;
            s.push(c);
        } else if !quoted {
            s.push(c);
        }
    }
    s
}
