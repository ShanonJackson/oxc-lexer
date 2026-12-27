//! Every tape parser the benchmarks know. Add yours to `all()`.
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
    /// From the parser's role codes to those of `roles.rs`, if they differ.
    fn norm(&self) -> Option<&'static [u8; 256]> {
        None
    }
    /// Prepares `lanes` for the checks; not part of the parse.
    fn finish(&mut self) {}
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

#[derive(Default)]
pub struct Bits(crate::bits::Bits, Option<*const u8>);
impl Parser for Bits {
    fn name(&self) -> &'static str {
        "bits"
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
    fn finish(&mut self) {
        self.1 = Some(self.0.levels());
    }
    fn norm(&self) -> Option<&'static [u8; 256]> {
        Some(&crate::rb::NORMB)
    }
    fn lanes(&self) -> Option<(*const u8, *const u8)> {
        self.1.map(|l| (self.0.depth(), l))
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::bits::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}

#[cfg(not(wide512))]
#[derive(Default)]
pub struct BitsA(crate::bitsa::Bits, Option<*const u8>);
#[cfg(not(wide512))]
impl Parser for BitsA {
    fn name(&self) -> &'static str {
        "bitsa"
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
    fn finish(&mut self) {
        self.1 = Some(self.0.levels());
    }
    fn norm(&self) -> Option<&'static [u8; 256]> {
        Some(&crate::rb::NORMB)
    }
    fn lanes(&self) -> Option<(*const u8, *const u8)> {
        self.1.map(|l| (self.0.depth(), l))
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::bitsa::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}

/// `bits` with the error plane.
pub struct BitsE(crate::bits::Bits, Option<*const u8>);
impl Default for BitsE {
    fn default() -> Self {
        let mut b = crate::bits::Bits::default();
        b.check = 1;
        Self(b, None)
    }
}
impl Parser for BitsE {
    fn name(&self) -> &'static str {
        "bitse"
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
    fn finish(&mut self) {
        self.1 = Some(self.0.levels());
    }
    fn norm(&self) -> Option<&'static [u8; 256]> {
        Some(&crate::rb::NORMB)
    }
    fn lanes(&self) -> Option<(*const u8, *const u8)> {
        self.1.map(|l| (self.0.depth(), l))
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::bits::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}

pub fn all() -> Vec<Box<dyn Parser>> {
    let mut v: Vec<Box<dyn Parser>> = vec![Box::new(Rd), Box::new(Rdl), Box::<V1>::default(), Box::<V2>::default(), Box::<V3>::default(), Box::<Bits>::default(), Box::<BitsE>::default()];
    #[cfg(not(wide512))]
    v.push(Box::<BitsA>::default());
    if let Ok(only) = std::env::var("ONLY") {
        let names: Vec<&str> = only.split(',').collect();
        v.retain(|p| names.contains(&p.name()));
    }
    v
}
