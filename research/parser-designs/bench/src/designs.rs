//! One adapter per design.
use crate::input::{Lang, View};

/// Name of a token's role, and its link if it has one.
pub type Node = (&'static str, Option<usize>);

pub trait Design {
    fn name(&self) -> &'static str;
    fn about(&self) -> &'static str;
    fn takes(&self, lang: Lang) -> bool;
    /// Whether it can read several files from one tape.
    fn joins_files(&self) -> bool {
        false
    }
    fn reserve(&mut self, n: usize);
    /// Whether the input is accepted. This is what the clock measures: whatever a design needs besides the lexer's lanes is made in here, and
    /// files that an automaton gives up on are read again by recursive descent.
    fn run(&mut self, v: View) -> bool;
    /// Whether that happened to the last file.
    fn fell_back(&self) -> bool {
        false
    }
    /// The tree of the last file, one node per token.
    fn tree(&mut self, v: View) -> Vec<Node>;
}

/// How each of them is made. The first one that knows a language is what the others are compared with.
pub fn all() -> Vec<fn() -> Box<dyn Design>> {
    vec![
        || Box::<DescentSimd>::default(),
        || Box::<DescentSimdTs>::default(),
        || Box::<Descent>::default(),
        || Box::<DescentTs>::default(),
        || Box::<Threaded>::default(),
        #[cfg(feature = "unstable")]
        || Box::<ThreadedNightly>::default(),
        #[cfg(feature = "unstable")]
        || Box::<ThreadedTs>::default(),
        || Box::<Pda>::default(),
        || Box::new(Joined::new("joined", false)),
        || Box::new(Joined::new("joined-lazy", true)),
        || Box::new(Automaton::new("automaton", true)),
        || Box::new(Automaton::new("automaton-lazy", false)),
    ]
}

fn descent_tape<'a>(v: &View<'a>) -> descent::tape::Tape<'a> {
    descent::tape::Tape { kinds: v.kinds(), spans: v.spans, src: v.src, n: v.n, module: v.module, pad: v.pad }
}
fn descent_tree(n: usize, role: &[u8], link: &[u32]) -> Vec<Node> {
    use descent::roles::{HAS_LINK, NAMES, NORM};
    (0..n)
        .map(|i| {
            let r = NORM[role[i] as usize] as usize;
            (NAMES[r], HAS_LINK[r].then(|| link[i] as usize))
        })
        .collect()
}

pub struct DescentSimd(descent::rs::Rs, descent::tape::Out);
impl Default for DescentSimd {
    fn default() -> Self {
        Self(Default::default(), descent::tape::Out::with_len(0))
    }
}
impl Design for DescentSimd {
    fn name(&self) -> &'static str {
        "descent-simd"
    }
    fn about(&self) -> &'static str {
        "recursive descent on classes from a pass with SIMD, with a loop per bracket: functions that call each other, stable Rust"
    }
    fn takes(&self, lang: Lang) -> bool {
        lang == Lang::Js
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
        self.1 = descent::tape::Out::with_len(n);
    }
    fn run(&mut self, v: View) -> bool {
        let t = descent_tape(&v);
        self.0.parse(&t, &mut self.1).is_ok()
    }
    fn tree(&mut self, v: View) -> Vec<Node> {
        descent_tree(v.n, &self.1.role, &self.1.link)
    }
}

pub struct Descent(descent::tape::Out);
impl Default for Descent {
    fn default() -> Self {
        Self(descent::tape::Out::with_len(0))
    }
}
impl Design for Descent {
    fn name(&self) -> &'static str {
        "descent"
    }
    fn about(&self) -> &'static str {
        "recursive descent on the lexer's tokens as they are, with a function per rule and a table of binding powers"
    }
    fn takes(&self, lang: Lang) -> bool {
        lang == Lang::Js
    }
    fn reserve(&mut self, n: usize) {
        self.0 = descent::tape::Out::with_len(n);
    }
    fn run(&mut self, v: View) -> bool {
        let t = descent_tape(&v);
        descent::rd::parse(&t, &mut self.0).is_ok()
    }
    fn tree(&mut self, v: View) -> Vec<Node> {
        descent_tree(v.n, &self.0.role, &self.0.link)
    }
}

fn automaton_tape<'a>(v: &View<'a>) -> automaton::tape::Tape<'a> {
    automaton::tape::Tape {
        kinds: v.kinds(),
        spans: v.spans,
        src: v.src,
        n: v.n,
        module: v.module,
        ts: matches!(v.lang, Lang::Ts | Lang::Tsx | Lang::Dts),
        jsx: matches!(v.lang, Lang::Jsx | Lang::Tsx),
        pad: v.pad,
        eofs: v.eofs,
    }
}
fn automaton_tree(n: usize, role: &[u8], link: impl Fn(usize) -> usize) -> Vec<Node> {
    use automaton::roles::{ATTRS, HAS_LINK, NAMES, WITH, norm};
    (0..n)
        .map(|i| {
            let r = norm(role[i]);
            // The `with` behind a module's name has no link.
            (NAMES[r as usize], (HAS_LINK[r as usize] && !(r == WITH && role[i + 1] == ATTRS)).then(|| link(i)))
        })
        .collect()
}

pub struct DescentSimdTs(automaton::rst::Rst, automaton::tape::Out);
impl Default for DescentSimdTs {
    fn default() -> Self {
        Self(Default::default(), automaton::tape::Out::with_len(0))
    }
}
impl Design for DescentSimdTs {
    fn name(&self) -> &'static str {
        "descent-simd-ts"
    }
    fn about(&self) -> &'static str {
        "the same for JavaScript, JSX and TypeScript"
    }
    fn takes(&self, _: Lang) -> bool {
        true
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
        self.1 = automaton::tape::Out::with_len(n);
    }
    fn run(&mut self, v: View) -> bool {
        let t = automaton_tape(&v);
        self.0.parse(&t, &mut self.1).is_ok()
    }
    fn tree(&mut self, v: View) -> Vec<Node> {
        automaton_tree(v.n, &self.1.role, |i| self.1.link[i] as usize)
    }
}

pub struct DescentTs(automaton::tape::Out);
impl Default for DescentTs {
    fn default() -> Self {
        Self(automaton::tape::Out::with_len(0))
    }
}
impl Design for DescentTs {
    fn name(&self) -> &'static str {
        "descent-ts"
    }
    fn about(&self) -> &'static str {
        "`descent` for JavaScript, JSX and TypeScript"
    }
    fn takes(&self, _: Lang) -> bool {
        true
    }
    fn reserve(&mut self, n: usize) {
        self.0 = automaton::tape::Out::with_len(n);
    }
    fn run(&mut self, v: View) -> bool {
        let t = automaton_tape(&v);
        automaton::rdt::parse(&t, &mut self.0).is_ok()
    }
    fn tree(&mut self, v: View) -> Vec<Node> {
        automaton_tree(v.n, &self.0.role, |i| self.0.link[i] as usize)
    }
}

#[derive(Default)]
pub struct Threaded(threaded::tail::Tail, threaded::tape::Out);
impl Design for Threaded {
    fn name(&self) -> &'static str {
        "threaded"
    }
    fn about(&self) -> &'static str {
        "recursive descent as steps that jump to each other, stable Rust"
    }
    fn takes(&self, lang: Lang) -> bool {
        lang == Lang::Js
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn run(&mut self, v: View) -> bool {
        // Its lanes have a fixed size.
        if v.n > self.1.room() {
            return false;
        }
        let t = threaded::tape::Tape::new(v.src, v.tokens.unwrap(), v.module);
        self.0.parse(&t, &mut self.1).is_ok()
    }
    fn tree(&mut self, v: View) -> Vec<Node> {
        use threaded::roles::{HAS_LINK, NAMES, NORM};
        let (roles, links) = (self.1.roles(), self.1.links());
        (0..v.n)
            .map(|i| {
                let r = NORM[roles[i] as usize] as usize;
                (NAMES[r], HAS_LINK[r].then(|| links[i] as usize))
            })
            .collect()
    }
}

#[cfg(feature = "unstable")]
pub struct ThreadedNightly(descent::ra::Ra, descent::tape::Out);
#[cfg(feature = "unstable")]
impl Default for ThreadedNightly {
    fn default() -> Self {
        Self(Default::default(), descent::tape::Out::with_len(0))
    }
}
#[cfg(feature = "unstable")]
impl Design for ThreadedNightly {
    fn name(&self) -> &'static str {
        "threaded-nightly"
    }
    fn about(&self) -> &'static str {
        "the same with guaranteed tail calls and more registers, nightly Rust"
    }
    fn takes(&self, lang: Lang) -> bool {
        lang == Lang::Js
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
        self.1 = descent::tape::Out::with_len(n);
    }
    fn run(&mut self, v: View) -> bool {
        let t = descent_tape(&v);
        self.0.parse(&t, &mut self.1).is_ok()
    }
    fn tree(&mut self, v: View) -> Vec<Node> {
        descent_tree(v.n, &self.1.role, &self.1.link)
    }
}

#[cfg(feature = "unstable")]
#[derive(Default)]
pub struct ThreadedTs(threaded_ts::rat::Rat, threaded_ts::tape::Out);
#[cfg(feature = "unstable")]
impl Design for ThreadedTs {
    fn name(&self) -> &'static str {
        "threaded-ts"
    }
    fn about(&self) -> &'static str {
        "the same for JavaScript, JSX and TypeScript, nightly Rust"
    }
    fn takes(&self, _: Lang) -> bool {
        true
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
        self.1 = threaded_ts::tape::Out::with_len(n);
    }
    fn run(&mut self, v: View) -> bool {
        let a = automaton_tape(&v);
        let t = threaded_ts::tape::Tape { kinds: a.kinds, spans: a.spans, src: a.src, n: a.n, module: a.module, ts: a.ts, jsx: a.jsx, pad: a.pad };
        self.0.parse(&t, &mut self.1).is_ok()
    }
    fn tree(&mut self, v: View) -> Vec<Node> {
        use threaded_ts::roles::{ATTRS, HAS_LINK, NAMES, WITH, norm};
        let (role, link) = (&self.1.role, &self.1.link);
        (0..v.n)
            .map(|i| {
                let r = norm(role[i]);
                (NAMES[r as usize], (HAS_LINK[r as usize] && !(r == WITH && role[i + 1] == ATTRS)).then(|| link[i] as usize))
            })
            .collect()
    }
}

/// What the two automatons for JavaScript share.
struct Lanes {
    out: joined::tape::Out,
    /// For recursive descent, where the automaton gives up.
    back: descent::tape::Out,
    fell_back: bool,
}
impl Default for Lanes {
    fn default() -> Self {
        Self { out: joined::tape::Out::with_len(0), back: descent::tape::Out::with_len(0), fell_back: false }
    }
}
impl Lanes {
    fn reserve(&mut self, n: usize) {
        self.out = joined::tape::Out::with_len(n);
        self.back = descent::tape::Out::with_len(n);
    }
    fn tree(&mut self, n: usize, link: impl Fn(usize) -> usize) -> Vec<Node> {
        use joined::roles::{HAS_LINK, NAMES, NORM};
        if self.fell_back {
            return descent_tree(n, &self.back.role, &self.back.link);
        }
        (0..n)
            .map(|i| {
                let r = NORM[self.out.role[i] as usize] as usize;
                (NAMES[r], HAS_LINK[r].then(|| link(i)))
            })
            .collect()
    }
}
fn joined_tape<'a>(v: &View<'a>, own: &'a [u8]) -> joined::tape::Tape<'a> {
    joined::tape::Tape { kinds: v.kinds(), spans: v.spans, src: v.src, n: v.n, module: v.module, pad: v.pad, own }
}

#[derive(Default)]
pub struct Pda(joined::pda::auto::Pda, Lanes);
impl Design for Pda {
    fn name(&self) -> &'static str {
        "single"
    }
    fn about(&self) -> &'static str {
        "token automaton for JavaScript, one token per step"
    }
    fn takes(&self, lang: Lang) -> bool {
        lang == Lang::Js
    }
    fn joins_files(&self) -> bool {
        true
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
        self.1.reserve(n);
    }
    fn run(&mut self, v: View) -> bool {
        let (t, d) = (joined_tape(&v, &[]), descent_tape(&v));
        self.1.fell_back = self.0.parse(&t, &mut self.1.out).is_err();
        !self.1.fell_back || v.eofs.is_empty() && descent::rd::parse(&d, &mut self.1.back).is_ok()
    }
    fn fell_back(&self) -> bool {
        self.1.fell_back
    }
    fn tree(&mut self, v: View) -> Vec<Node> {
        let t = joined_tape(&v, &[]);
        let role = self.1.out.role.as_ptr();
        self.1.tree(v.n, |i| {
            use joined::lean::Nodes;
            self.0.ast(&t, role).full_link(i)
        })
    }
}

pub struct Joined {
    name: &'static str,
    p: joined::jl::auto::Jl,
    lanes: Lanes,
    own: Vec<u8>,
}
impl Joined {
    fn new(name: &'static str, lazy: bool) -> Self {
        let mut p = joined::jl::auto::Jl::default();
        p.lazy = lazy;
        Self { name, p, lanes: Lanes::default(), own: Vec::new() }
    }
}
impl Design for Joined {
    fn name(&self) -> &'static str {
        self.name
    }
    fn about(&self) -> &'static str {
        if self.p.lazy { "the same without the list of the closers of long brackets" } else { "token automaton for JavaScript, an operand and what follows it per step" }
    }
    fn takes(&self, lang: Lang) -> bool {
        lang == Lang::Js
    }
    fn joins_files(&self) -> bool {
        true
    }
    fn reserve(&mut self, n: usize) {
        self.p.reserve(n);
        self.lanes.reserve(n);
    }
    fn run(&mut self, v: View) -> bool {
        joined::tape::renumber(v.pad, &mut self.own);
        let (t, d) = (joined_tape(&v, &self.own), descent_tape(&v));
        self.lanes.fell_back = self.p.parse(&t, &mut self.lanes.out).is_err();
        !self.lanes.fell_back || v.eofs.is_empty() && descent::rd::parse(&d, &mut self.lanes.back).is_ok()
    }
    fn fell_back(&self) -> bool {
        self.lanes.fell_back
    }
    fn tree(&mut self, v: View) -> Vec<Node> {
        let t = joined_tape(&v, &self.own);
        let view = self.p.view(&t);
        if !self.lanes.fell_back {
            view.expand(&mut self.lanes.out, 0, v.n);
        }
        self.lanes.tree(v.n, |i| {
            use joined::lean::Nodes;
            view.full_link(i)
        })
    }
}

pub struct Automaton {
    name: &'static str,
    engine: automaton::engine::Engine,
    out: automaton::tape::Out,
}
impl Automaton {
    fn new(name: &'static str, far: bool) -> Self {
        let mut engine = automaton::engine::Engine::default();
        engine.far_too = far;
        Self { name, engine, out: automaton::tape::Out::with_len(0) }
    }
}
impl Design for Automaton {
    fn name(&self) -> &'static str {
        self.name
    }
    fn about(&self) -> &'static str {
        if self.engine.far_too { "token automaton for JavaScript, JSX and TypeScript" } else { "the same without the list of the closers of long brackets" }
    }
    fn takes(&self, _: Lang) -> bool {
        true
    }
    fn joins_files(&self) -> bool {
        true
    }
    fn reserve(&mut self, n: usize) {
        self.engine.reserve(n);
        self.out = automaton::tape::Out::with_len(n);
    }
    fn run(&mut self, v: View) -> bool {
        let t = automaton_tape(&v);
        self.engine.parse_all(&t, &mut self.out).is_ok()
    }
    fn fell_back(&self) -> bool {
        self.engine.fell_back
    }
    fn tree(&mut self, v: View) -> Vec<Node> {
        use automaton::lean::Nodes;
        let t = automaton_tape(&v);
        let ast = self.engine.ast(&t, self.out.role.as_ptr());
        automaton_tree(v.n, &self.out.role, |i| ast.full_link(i))
    }
}
