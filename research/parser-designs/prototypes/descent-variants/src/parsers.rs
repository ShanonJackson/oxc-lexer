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
    /// What the role bytes of this parser mean.
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::roles::NORM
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

#[derive(Default)]
pub struct Rx(crate::rx::Rx);
impl Parser for Rx {
    fn name(&self) -> &'static str {
        "rx"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Ry(crate::ry::Ry);
impl Parser for Ry {
    fn name(&self) -> &'static str {
        "ry"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rm(crate::rm::Rm);
impl Parser for Rm {
    fn name(&self) -> &'static str {
        "rm"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

/// Only the first pass of `ry`, to know its share.
#[derive(Default)]
pub struct Rl(crate::ry::Ry);
impl Parser for Rl {
    fn name(&self) -> &'static str {
        "rl"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.first_pass(t, out);
        true
    }
}

/// Only the first pass of `rh`.
#[derive(Default)]
pub struct Rs(pub crate::rh::Rh);
impl Parser for Rs {
    fn name(&self) -> &'static str {
        "rs"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.first_pass(t, out);
        true
    }
}

#[derive(Default)]
pub struct Rhp(pub crate::rh::Rh);
impl Parser for Rhp {
    fn name(&self) -> &'static str {
        "rh"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rip(pub crate::ri::Ri);
impl Parser for Rip {
    fn name(&self) -> &'static str {
        "ri"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

/// Only the first pass of `ri`.
#[derive(Default)]
pub struct Rt(pub crate::ri::Ri);
impl Parser for Rt {
    fn name(&self) -> &'static str {
        "rt"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.first_pass(t, out);
        true
    }
}

#[derive(Default)]
pub struct Rjp(pub crate::rj::Rj);
impl Parser for Rjp {
    fn name(&self) -> &'static str {
        "rj"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rzp(pub crate::rz::Rz);
impl Parser for Rzp {
    fn name(&self) -> &'static str {
        "rz"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rkp(pub crate::rk::Rk);
impl Parser for Rkp {
    fn name(&self) -> &'static str {
        "rk"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rzl(crate::rz::Rz);
impl Parser for Rzl {
    fn name(&self) -> &'static str {
        "zl"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.first_pass(t, out);
        true
    }
}

#[derive(Default)]
pub struct Rkl(crate::rk::Rk);
impl Parser for Rkl {
    fn name(&self) -> &'static str {
        "kl"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.first_pass(t, out);
        true
    }
}

/// `rd` as it was before the checks of the corrected reference went in.
pub struct Rd0;
impl Parser for Rd0 {
    fn name(&self) -> &'static str {
        "rd0"
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        crate::rd_before::parse(t, out).is_ok()
    }
}
/// `ra` as it was before that.
#[derive(Default)]
pub struct Rap0(pub crate::ra_before::Ra);
impl Parser for Rap0 {
    fn name(&self) -> &'static str {
        "ra0"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rap(pub crate::ra::Ra);
impl Parser for Rap {
    fn name(&self) -> &'static str {
        "ra"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Ral(crate::ra::Ra);
impl Parser for Ral {
    fn name(&self) -> &'static str {
        "al"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.first_pass(t, out);
        true
    }
}

#[derive(Default)]
pub struct Rpp(pub crate::rp::Rp);
impl Parser for Rpp {
    fn name(&self) -> &'static str {
        "rp"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rp::ROLE
    }
}

#[derive(Default)]
pub struct Rpl(crate::rp::Rp);
impl Parser for Rpl {
    fn name(&self) -> &'static str {
        "pl"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.first_pass(t, out);
        true
    }
}

#[derive(Default)]
pub struct Rbp(pub crate::rb::Rb);
impl Parser for Rbp {
    fn name(&self) -> &'static str {
        "rb"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rb::ROLE
    }
}



pub fn all() -> Vec<Box<dyn Parser>> {
    let mut v: Vec<Box<dyn Parser>> = vec![Box::new(Rd), Box::new(Rdl), Box::<V1>::default(), Box::<V2>::default(), Box::<V3>::default(), Box::<Rx>::default(), Box::<Ry>::default(), Box::<Rm>::default(), Box::<Rl>::default(), Box::<Rs>::default(), Box::<Rhp>::default(), Box::<Rip>::default(), Box::<Rjp>::default(), Box::<Rzp>::default(), Box::<Rkp>::default(), Box::<Rap>::default(), Box::new(Rd0), Box::<Rap0>::default(), Box::<Ral>::default(), Box::<Rpp>::default(), Box::<Rpl>::default(), Box::<Rbp>::default(), Box::<Rzl>::default(), Box::<Rkl>::default(), Box::<Rt>::default()];
    #[cfg(feature = "experiments")]
    v.extend(crate::variants::all());
    if std::env::var("ONLY").is_err() {
        v.retain(|p| !matches!(p.name(), "rd0" | "ra0" | "rl" | "rs" | "rt" | "ri2" | "rj2" | "rz2" | "rz3" | "rz4" | "rz5" | "rk2" | "zl" | "kl" | "al" | "ra3" | "ra4" | "rp2" | "rp3" | "rp4" | "pl" | "rpa" | "rpb" | "rax" | "ray" | "ras" | "rat" | "rc2" | "rau" | "raw" | "raf" | "rag" | "rah" | "rpf" | "rpg" | "rph" | "rbf" | "rbg" | "rbh" | "rb2" | "rb3" | "rb4" | "ra8" | "ra9" | "rp8" | "rp9" | "ra5" | "ra6" | "ra7" | "rp5" | "rp6" | "rp7"));
    }
    if let Ok(only) = std::env::var("ONLY") {
        let names: Vec<&str> = only.split(',').collect();
        v.retain(|p| names.contains(&p.name()));
    }
    v
}
