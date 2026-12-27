//! Every tape parser the benchmarks know. Add yours to `all()`.
use crate::tape::{Out, Tape};

pub trait Parser {
    fn name(&self) -> &'static str;
    /// Called once with the largest token count before anything is timed.
    fn reserve(&mut self, _n: usize) {}
    /// False if the input is refused.
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool;
    /// Turns what an accepted `parse` left into the roles and links of the lean tape, if that is something else. Not timed.
    fn finish(&mut self, _t: &Tape, _out: &mut Out) {}
    /// Whether only the links in `LEAN_LINK` are written.
    fn lean(&self) -> bool {
        false
    }
    /// Depth and level lanes, if the parser makes them. With them every link of the full tape can be
    /// derived, which `cmp` checks.
    fn lanes(&self) -> Option<(*const u8, *const u8)> {
        None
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

/// Recursive descent with TypeScript and JSX.
pub struct Rdt;
impl Parser for Rdt {
    fn name(&self) -> &'static str {
        "rdt"
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        crate::rdt::parse(t, out).is_ok()
    }
}
/// The same, writing the lean tape.
pub struct Rdtl;
impl Parser for Rdtl {
    fn name(&self) -> &'static str {
        "rdtl"
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        crate::rdtl::parse(t, out).is_ok()
    }
    fn lean(&self) -> bool {
        true
    }
}

/// The skeleton for TypeScript.
#[derive(Default)]
pub struct VT(crate::vt::Vt);
impl Parser for VT {
    fn name(&self) -> &'static str {
        "vt"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        match self.0.parse(t, out) {
            Ok(()) => true,
            Err(crate::vt::Stop::Fallback(at, why)) => {
                WHY.with_borrow_mut(|w| *w = Some((at, why)));
                false
            }
        }
    }
    fn lean(&self) -> bool {
        true
    }
    fn lanes(&self) -> Option<(*const u8, *const u8)> {
        Some((self.0.depth(), self.0.levels()))
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::vt::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}
/// The automaton for TypeScript.
#[derive(Default)]
pub struct TA(pub crate::ta::auto::Ta);
impl Parser for TA {
    fn name(&self) -> &'static str {
        "ta"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        match self.0.parse(t, out) {
            Ok(()) => true,
            Err(crate::ta::auto::Stop(at, why)) => {
                WHY.with_borrow_mut(|w| *w = Some((at as u32, why)));
                false
            }
        }
    }
    fn finish(&mut self, t: &Tape, out: &mut Out) {
        self.0.finish(t, out);
    }
    fn lean(&self) -> bool {
        true
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::ta::auto::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}
thread_local!(pub static WHY: std::cell::RefCell<Option<(u32, &'static str)>> = const { std::cell::RefCell::new(None) });

pub fn all() -> Vec<Box<dyn Parser>> {
    let mut v: Vec<Box<dyn Parser>> = vec![Box::new(Rd), Box::new(Rdl), Box::<V1>::default(), Box::<V2>::default(), Box::<V3>::default(), Box::new(Rdt), Box::new(Rdtl), Box::<VT>::default(), Box::<TA>::default()];
    if let Ok(only) = std::env::var("ONLY") {
        let names: Vec<&str> = only.split(',').collect();
        v.retain(|p| names.contains(&p.name()));
    }
    v
}
