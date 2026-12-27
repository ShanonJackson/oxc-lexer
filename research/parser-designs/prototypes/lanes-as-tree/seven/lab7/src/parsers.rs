//! Every parser the tools know; the first one says what is right.
use crate::auto::Auto;
use crate::lean::Nodes;
use crate::tape::{Out, Tape};

pub trait Parser {
    fn name(&self) -> &'static str;
    /// Called once with the largest token count before anything is timed.
    fn reserve(&mut self, _n: usize) {}
    /// False if the input is refused.
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool;
    fn why(&self) -> String {
        String::new()
    }
    /// Whether recursive descent had to read the last file.
    fn fell_back(&self) -> bool {
        false
    }
    /// The link of token `i`, if it does not stand in `out`.
    fn full_link(&self, _t: &Tape, _out: &Out, _i: usize) -> Option<usize> {
        None
    }
    /// Depth and level lanes, if the parser makes them.
    fn lanes(&self) -> Option<(*const u8, *const u8)> {
        None
    }
    /// Whether `parse` takes tapes that hold several files.
    fn batch(&self) -> bool {
        false
    }
    fn passes(&self) -> &'static [&'static str] {
        &[]
    }
    /// Calls `mark(0)` before and `mark(i + 1)` after pass `i`.
    fn parse_timed(&mut self, _t: &Tape, _out: &mut Out, _mark: &mut dyn FnMut(usize)) {}
}

pub struct Rdt;
impl Parser for Rdt {
    fn name(&self) -> &'static str {
        "rdt"
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        crate::rdt::parse(t, out).is_ok()
    }
}

/// The automaton, with recursive descent behind it unless NOFALL is set.
pub struct A {
    pub auto: Auto,
    alone: bool,
    why: String,
}
impl Default for A {
    fn default() -> Self {
        Self { auto: Auto::default(), alone: std::env::var("NOFALL").is_ok(), why: String::new() }
    }
}
impl A {
    /// Without the list of closers of long brackets; readers search for them.
    fn lazy() -> Self {
        let mut p = Self::default();
        p.auto.far_too = false;
        p
    }
}
impl Parser for A {
    fn name(&self) -> &'static str {
        if self.auto.far_too { "v5" } else { "v5m" }
    }
    fn batch(&self) -> bool {
        true
    }
    fn reserve(&mut self, n: usize) {
        self.auto.reserve(n);
    }
    fn fell_back(&self) -> bool {
        !self.alone && self.auto.fell_back
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        if !self.alone {
            return self.auto.parse_all(t, out).is_ok();
        }
        match self.auto.parse(t, out) {
            Ok(()) => true,
            Err(e) => {
                let line = t.src[..t.spans[e.0].start as usize].iter().filter(|&&c| c == b'\n').count() + 1;
                self.why = format!("{} at token {} line {line}: {}", e.1, e.0, around(t, e.0));
                false
            }
        }
    }
    fn why(&self) -> String {
        self.why.clone()
    }
    fn full_link(&self, t: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(self.auto.ast(t, out.role.as_ptr()).full_link(i))
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::auto::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.auto.parse_timed(t, out, mark);
    }
}

/// The same grammar on the engine that works in chunks.
pub struct E {
    pub engine: crate::engine::Engine,
    alone: bool,
    trial: bool,
    why: String,
}
impl Default for E {
    fn default() -> Self {
        Self { engine: Default::default(), alone: std::env::var("NOFALL").is_ok(), trial: false, why: String::new() }
    }
}
impl E {
    fn lazy() -> Self {
        let mut p = Self::default();
        p.engine.far_too = false;
        p
    }
    /// With the experiments TRY asks for.
    fn trial() -> Self {
        let mut p = Self::default();
        p.engine.scan.tries = std::env::var("TRY").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        p.trial = true;
        p
    }
}
impl Parser for E {
    fn name(&self) -> &'static str {
        if self.trial { "v6x" } else if self.engine.far_too { "v6" } else { "v6m" }
    }
    fn batch(&self) -> bool {
        true
    }
    fn reserve(&mut self, n: usize) {
        self.engine.reserve(n);
    }
    fn fell_back(&self) -> bool {
        !self.alone && self.engine.fell_back
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        if !self.alone {
            return self.engine.parse_all(t, out).is_ok();
        }
        match self.engine.parse(t, out) {
            Ok(()) => true,
            Err(e) => {
                let line = t.src[..t.spans[e.0].start as usize].iter().filter(|&&c| c == b'\n').count() + 1;
                self.why = format!("{} at token {} line {line}: {}", e.1, e.0, around(t, e.0));
                false
            }
        }
    }
    fn why(&self) -> String {
        self.why.clone()
    }
    fn full_link(&self, t: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(self.engine.ast(t, out.role.as_ptr()).full_link(i))
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::engine::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.engine.parse_timed(t, out, mark);
    }
}

pub fn around(t: &Tape, i: usize) -> String {
    (i.saturating_sub(5)..(i + 6).min(t.n))
        .map(|j| {
            let s: String = t.text(j).chars().take(12).collect();
            if j == i { format!("»{s}«") } else { s }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn all() -> Vec<Box<dyn Parser>> {
    let only = std::env::var("ONLY").ok();
    let v: Vec<Box<dyn Parser>> = vec![Box::new(Rdt), Box::<A>::default(), Box::new(A::lazy()), Box::<E>::default(), Box::new(E::lazy()), Box::new(E::trial())];
    v.into_iter().filter(|p| only.as_ref().is_none_or(|o| o.split(',').any(|x| x == p.name()))).collect()
}
