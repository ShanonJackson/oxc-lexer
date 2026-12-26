//! The other designs behind the interface of the automaton's crate. All but `threaded-ts` know JavaScript only.
use automaton::parsers::Parser;
use automaton::tape::{Out, Tape};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// How long the last parse took by itself, in nanoseconds: without what these adapters do in front of it and behind it.
pub static PARSED: AtomicU64 = AtomicU64::new(0);
fn timed<T>(f: impl FnOnce() -> T) -> T {
    let start = std::time::Instant::now();
    let r = f();
    PARSED.store(start.elapsed().as_nanos() as u64, Relaxed);
    r
}

/// The number that the automaton's crate gives to the role with this name; 255, which no token of it has, if there is none.
fn numbers(names: &[&str; 256]) -> [u8; 256] {
    names.map(|name| if name == "?" { 0 } else { automaton::roles::NAMES.iter().position(|n| *n == name).map_or(255, |i| i as u8) })
}

fn tape<'a>(t: &Tape<'a>, own: &'a [u8]) -> joined::tape::Tape<'a> {
    joined::tape::Tape { kinds: t.kinds, spans: t.spans, src: t.src, n: t.n, module: t.module, pad: t.pad, own }
}
/// Writes what `out` holds in the numbers of the automaton's crate.
fn translate(n: usize, map: &[u8; 256], role: &[u8], link: impl Fn(usize) -> usize, out: &mut Out) {
    use joined::roles::{HAS_LINK, NORM};
    for i in 0..n {
        let r = NORM[role[i] as usize] as usize;
        out.role[i] = map[r];
        if HAS_LINK[r] {
            out.link[i] = link(i) as u32;
        }
    }
}

pub struct Single {
    p: joined::pda::auto::Pda,
    out: joined::tape::Out,
    map: [u8; 256],
}
impl Parser for Single {
    fn name(&self) -> &'static str {
        "single"
    }
    fn reserve(&mut self, n: usize) {
        self.p.reserve(n);
        self.out = joined::tape::Out::with_len(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        use joined::lean::Nodes;
        let t = tape(t, &[]);
        if timed(|| self.p.parse(&t, &mut self.out)).is_err() {
            return false;
        }
        let ast = self.p.ast(&t, self.out.role.as_ptr());
        translate(t.n, &self.map, &self.out.role, |i| ast.full_link(i), out);
        true
    }
    fn full_link(&self, _: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(out.link[i] as usize)
    }
}

pub struct Joined {
    p: joined::jl::auto::Jl,
    out: joined::tape::Out,
    own: Vec<u8>,
    map: [u8; 256],
}
impl Parser for Joined {
    fn name(&self) -> &'static str {
        if self.p.lazy { "joined-lazy" } else { "joined" }
    }
    fn reserve(&mut self, n: usize) {
        self.p.reserve(n);
        self.out = joined::tape::Out::with_len(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        use joined::lean::Nodes;
        self.own.clear();
        joined::tape::renumber(t.pad, &mut self.own);
        if cfg!(debug_assertions) {
            self.own.shrink_to_fit();
        }
        let t = tape(t, &self.own);
        if timed(|| self.p.parse(&t, &mut self.out)).is_err() {
            return false;
        }
        let view = self.p.view(&t);
        view.expand(&mut self.out, 0, t.n);
        translate(t.n, &self.map, &self.out.role, |i| view.full_link(i), out);
        true
    }
    fn full_link(&self, _: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(out.link[i] as usize)
    }
}

/// Recursive descent on stable Rust, as steps that end in a call.
pub struct Tail {
    p: threaded::tail::Tail,
    out: threaded::tape::Out,
    lexer: oxc_lexer::Lexer,
    tokens: oxc_lexer::Tokens,
    map: [u8; 256],
}
impl Parser for Tail {
    fn name(&self) -> &'static str {
        "threaded"
    }
    fn reserve(&mut self, n: usize) {
        self.p.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        // It wants the lexer's own tokens.
        let o = oxc_lexer::LexOptions { source_type_module: t.module, ts: t.ts, jsx: t.jsx, ..Default::default() };
        self.lexer.lex(t.src, t.src.len() - oxc_lexer::PAD, o, &mut self.tokens);
        let x = threaded::tape::Tape::new(t.src, &self.tokens, t.module);
        if timed(|| self.p.parse(&x, &mut self.out)).is_err() {
            return false;
        }
        use threaded::roles::{HAS_LINK, NORM};
        let (roles, links) = (self.out.roles(), self.out.links());
        for i in 0..t.n {
            let r = NORM[roles[i] as usize] as usize;
            out.role[i] = self.map[r];
            if HAS_LINK[r] {
                out.link[i] = links[i];
            }
        }
        true
    }
    fn full_link(&self, _: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(out.link[i] as usize)
    }
}

/// The same with guaranteed tail calls.
pub struct Nightly {
    p: descent::ra::Ra,
    out: descent::tape::Out,
    map: [u8; 256],
}
impl Parser for Nightly {
    fn name(&self) -> &'static str {
        "threaded-nightly"
    }
    fn reserve(&mut self, n: usize) {
        self.p.reserve(n);
        self.out = descent::tape::Out::with_len(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        let x = descent::tape::Tape { kinds: t.kinds, spans: t.spans, src: t.src, n: t.n, module: t.module, pad: t.pad };
        if timed(|| self.p.parse(&x, &mut self.out)).is_err() {
            return false;
        }
        use descent::roles::{HAS_LINK, NORM};
        for i in 0..t.n {
            let r = NORM[self.out.role[i] as usize] as usize;
            out.role[i] = self.map[r];
            if HAS_LINK[r] {
                out.link[i] = self.out.link[i];
            }
        }
        true
    }
    fn full_link(&self, _: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(out.link[i] as usize)
    }
}

/// Recursive descent on classes from a pass with SIMD.
pub struct DescentSimd {
    p: descent::rs::Rs,
    out: descent::tape::Out,
    map: [u8; 256],
}
impl Parser for DescentSimd {
    fn name(&self) -> &'static str {
        "descent-simd"
    }
    fn reserve(&mut self, n: usize) {
        self.p.reserve(n);
        self.out = descent::tape::Out::with_len(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        let x = descent::tape::Tape { kinds: t.kinds, spans: t.spans, src: t.src, n: t.n, module: t.module, pad: t.pad };
        if timed(|| self.p.parse(&x, &mut self.out)).is_err() {
            return false;
        }
        use descent::roles::{HAS_LINK, NORM};
        for i in 0..t.n {
            let r = NORM[self.out.role[i] as usize] as usize;
            out.role[i] = self.map[r];
            if HAS_LINK[r] {
                out.link[i] = self.out.link[i];
            }
        }
        true
    }
    fn full_link(&self, _: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(out.link[i] as usize)
    }
}

/// The same for all languages.
#[derive(Default)]
pub struct DescentSimdTs(automaton::rst::Rst);
impl Parser for DescentSimdTs {
    fn name(&self) -> &'static str {
        "descent-simd-ts"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        timed(|| self.0.parse(t, out)).is_ok()
    }
    fn full_link(&self, _: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(out.link[i] as usize)
    }
}

/// `threaded-nightly` for all languages.
pub struct ThreadedTs(threaded_ts::rat::Rat, threaded_ts::tape::Out, [u8; 256]);
impl Parser for ThreadedTs {
    fn name(&self) -> &'static str {
        "threaded-ts"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
        self.1 = threaded_ts::tape::Out::with_len(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        let x = threaded_ts::tape::Tape { kinds: t.kinds, spans: t.spans, src: t.src, n: t.n, module: t.module, ts: t.ts, jsx: t.jsx, pad: t.pad };
        if timed(|| self.0.parse(&x, &mut self.1)).is_err() {
            return false;
        }
        for i in 0..t.n {
            out.role[i] = self.2[threaded_ts::roles::norm(self.1.role[i]) as usize];
            out.link[i] = self.1.link[i];
        }
        true
    }
    fn full_link(&self, _: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(out.link[i] as usize)
    }
}

pub fn others() -> Vec<Box<dyn Parser>> {
    let map = numbers(&joined::roles::NAMES);
    let out = || joined::tape::Out::with_len(0);
    let jl = |lazy| {
        let mut p = joined::jl::auto::Jl::default();
        p.lazy = lazy;
        Joined { p, out: out(), own: Vec::new(), map }
    };
    vec![
        Box::new(Single { p: Default::default(), out: out(), map }),
        Box::new(jl(false)),
        Box::new(jl(true)),
        Box::new(Tail { p: Default::default(), out: Default::default(), lexer: oxc_lexer::Lexer::new(), tokens: oxc_lexer::Tokens::new(), map: numbers(&threaded::roles::NAMES) }),
        Box::new(Nightly { p: Default::default(), out: descent::tape::Out::with_len(0), map: numbers(&descent::roles::NAMES) }),
        Box::new(DescentSimd { p: Default::default(), out: descent::tape::Out::with_len(0), map: numbers(&descent::roles::NAMES) }),
        Box::<DescentSimdTs>::default(),
        Box::new(ThreadedTs(Default::default(), threaded_ts::tape::Out::with_len(0), numbers(&threaded_ts::roles::NAMES))),
    ]
}
