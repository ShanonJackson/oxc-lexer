//! Every tape parser the benchmarks know. Add yours to `all()`.
use crate::lean::Nodes;
use crate::tape::{Out, Tape};

pub trait Parser {
    fn name(&self) -> &'static str;
    /// Called once with the largest token count before anything is timed.
    fn reserve(&mut self, _n: usize) {}
    /// False if the input is refused.
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool;
    /// Whether only the links in `LEAN_LINK` are written.
    fn lean(&self) -> bool {
        false
    }
    /// Depth and level lanes, if the parser makes them. With them every link of the full tape can be
    /// derived, which `cmp` checks.
    fn lanes(&self) -> Option<(*const u8, *const u8)> {
        None
    }
    /// What recursive descent stores for token `i`, if the parser's own tape has to be asked. `out` is as `parse` left it.
    fn full_link(&self, _t: &Tape, _out: &Out, _i: usize) -> Option<usize> {
        None
    }
    /// Why the last file was refused.
    fn why(&self) -> String {
        String::new()
    }
    /// Whether recursive descent had to stand in for the last file.
    fn fell_back(&self) -> bool {
        false
    }
    /// Whether `parse` takes tapes that hold several files.
    fn batch(&self) -> bool {
        false
    }
    /// Names of the passes, if `parse_timed` reports them.
    fn passes(&self) -> &'static [&'static str] {
        &[]
    }
    /// Calls `mark(0)` before and `mark(i + 1)` after pass `i`.
    fn parse_timed(&mut self, _t: &Tape, _out: &mut Out, _mark: &mut dyn FnMut(usize)) {}
}

pub struct Rd;
impl Parser for Rd {
    fn name(&self) -> &'static str {
        "rd"
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        crate::rd::parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct V1(crate::skel::Skel);
impl Parser for V1 {
    fn name(&self) -> &'static str {
        "v1"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct V2(crate::skel2::Skel2);
impl Parser for V2 {
    fn name(&self) -> &'static str {
        "v2"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::skel2::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}

/// Recursive descent writing the lean tape.
pub struct Rdl;
impl Parser for Rdl {
    fn name(&self) -> &'static str {
        "rdl"
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        crate::rdl::parse(t, out).is_ok()
    }
    fn lean(&self) -> bool {
        true
    }
}

#[derive(Default)]
pub struct V3(crate::skel3::Skel3);
impl V3 {
    pub fn classes(&self) -> *const u8 {
        self.0.classes()
    }
}
impl Parser for V3 {
    fn name(&self) -> &'static str {
        "v3"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn lean(&self) -> bool {
        true
    }
    fn lanes(&self) -> Option<(*const u8, *const u8)> {
        Some((self.0.depth(), self.0.levels()))
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::skel3::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}

/// The automaton, with recursive descent behind it unless NOFALL is set.
pub struct V4(pub crate::auto::Auto, bool);
impl Default for V4 {
    fn default() -> Self {
        Self(Default::default(), std::env::var("NOFALL").is_ok())
    }
}
impl V4 {
    fn with(kernel: u8) -> Self {
        let mut p = Self::default();
        p.0.kernel = kernel;
        p
    }
    /// Without the list of closers of long brackets; readers search for them.
    fn lazy() -> Self {
        let mut p = Self::default();
        p.0.far_too = false;
        p
    }
}
impl Parser for V4 {
    fn name(&self) -> &'static str {
        if !self.0.far_too { "v4m" } else { ["v4", "v4b", "v4c", "v4d"][self.0.kernel as usize] }
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        if self.1 {
            self.0.why = self.0.parse(t, out).err();
            self.0.why.is_none()
        } else {
            self.0.parse_all(t, out).is_ok()
        }
    }
    fn fell_back(&self) -> bool {
        self.0.fell_back
    }
    fn lean(&self) -> bool {
        true
    }
    fn full_link(&self, t: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(self.0.ast(t, out.role.as_ptr()).full_link(i))
    }
    fn why(&self) -> String {
        self.0.why.map_or(String::new(), |w| format!("token {}: {}", w.0, w.1))
    }
    fn batch(&self) -> bool {
        true
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::auto::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}

/// The automaton with one step per word, see wordy.rs.
#[derive(Default)]
pub struct W4(pub V4);
impl Parser for W4 {
    fn name(&self) -> &'static str {
        "w4"
    }
    fn reserve(&mut self, n: usize) {
        self.0.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        if self.0.1 {
            self.0.0.why = self.0.0.parse_words(t, out).err();
            self.0.0.why.is_none()
        } else {
            self.0.0.parse_words_all(t, out).is_ok()
        }
    }
    fn fell_back(&self) -> bool {
        self.0.fell_back()
    }
    fn lean(&self) -> bool {
        true
    }
    fn full_link(&self, t: &Tape, out: &Out, i: usize) -> Option<usize> {
        self.0.full_link(t, out, i)
    }
    fn why(&self) -> String {
        self.0.why()
    }
    fn batch(&self) -> bool {
        true
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::auto::wordy::WORD_PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.0.parse_words_timed(t, out, mark);
    }
}

pub fn all() -> Vec<Box<dyn Parser>> {
    let mut v: Vec<Box<dyn Parser>> = vec![Box::new(Rd), Box::new(Rdl), Box::<V1>::default(), Box::<V2>::default(), Box::<V3>::default(), Box::<V4>::default(), Box::new(V4::lazy()), Box::new(V4::with(1)), Box::new(V4::with(2)), Box::new(V4::with(3)), Box::<W4>::default()];
    if let Ok(only) = std::env::var("ONLY") {
        let names: Vec<&str> = only.split(',').collect();
        v.retain(|p| names.contains(&p.name()));
    }
    v
}
