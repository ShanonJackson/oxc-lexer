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

/// `ri` with `ALT`.
#[derive(Default)]
pub struct Rip2(pub crate::ri2::Ri);
impl Parser for Rip2 {
    fn name(&self) -> &'static str {
        "ri2"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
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
pub struct Rjp2(pub crate::rj2::Rj);
impl Parser for Rjp2 {
    fn name(&self) -> &'static str {
        "rj2"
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
pub struct Rzp2(pub crate::rz2::Rz);
impl Parser for Rzp2 {
    fn name(&self) -> &'static str {
        "rz2"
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
pub struct Rkp2(pub crate::rk2::Rk);
impl Parser for Rkp2 {
    fn name(&self) -> &'static str {
        "rk2"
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

#[derive(Default)]
pub struct Rzp3(pub crate::rz3::Rz);
impl Parser for Rzp3 {
    fn name(&self) -> &'static str {
        "rz3"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rzp4(pub crate::rz4::Rz);
impl Parser for Rzp4 {
    fn name(&self) -> &'static str {
        "rz4"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rzp5(pub crate::rz5::Rz);
impl Parser for Rzp5 {
    fn name(&self) -> &'static str {
        "rz5"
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
pub struct Rap3(pub crate::ra3::Ra);
impl Parser for Rap3 {
    fn name(&self) -> &'static str {
        "ra3"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rap4(pub crate::ra4::Ra);
impl Parser for Rap4 {
    fn name(&self) -> &'static str {
        "ra4"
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
pub struct Rpp2(pub crate::rp2::Rp);
impl Parser for Rpp2 {
    fn name(&self) -> &'static str {
        "rp2"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rp2::ROLE
    }
}

#[derive(Default)]
pub struct Rpp3(pub crate::rp3::Rp);
impl Parser for Rpp3 {
    fn name(&self) -> &'static str {
        "rp3"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rp3::ROLE
    }
}

#[derive(Default)]
pub struct Rpp4(pub crate::rp4::Rp);
impl Parser for Rpp4 {
    fn name(&self) -> &'static str {
        "rp4"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rp4::ROLE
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
pub struct Rap5(pub crate::ra5::Ra);
impl Parser for Rap5 {
    fn name(&self) -> &'static str {
        "ra5"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rap6(pub crate::ra6::Ra);
impl Parser for Rap6 {
    fn name(&self) -> &'static str {
        "ra6"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rap7(pub crate::ra7::Ra);
impl Parser for Rap7 {
    fn name(&self) -> &'static str {
        "ra7"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rpp5(pub crate::rp5::Rp);
impl Parser for Rpp5 {
    fn name(&self) -> &'static str {
        "rp5"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rp5::ROLE
    }
}

#[derive(Default)]
pub struct Rpp6(pub crate::rp6::Rp);
impl Parser for Rpp6 {
    fn name(&self) -> &'static str {
        "rp6"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rp6::ROLE
    }
}

#[derive(Default)]
pub struct Rpp7(pub crate::rp7::Rp);
impl Parser for Rpp7 {
    fn name(&self) -> &'static str {
        "rp7"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rp7::ROLE
    }
}

#[derive(Default)]
pub struct Rap8(pub crate::ra8::Ra);
impl Parser for Rap8 {
    fn name(&self) -> &'static str {
        "ra8"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rap9(pub crate::ra9::Ra);
impl Parser for Rap9 {
    fn name(&self) -> &'static str {
        "ra9"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rpp8(pub crate::rp8::Rp);
impl Parser for Rpp8 {
    fn name(&self) -> &'static str {
        "rp8"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rp8::ROLE
    }
}

#[derive(Default)]
pub struct Rpp9(pub crate::rp9::Rp);
impl Parser for Rpp9 {
    fn name(&self) -> &'static str {
        "rp9"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rp9::ROLE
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

#[derive(Default)]
pub struct Rbp2(pub crate::rb2::Rb);
impl Parser for Rbp2 {
    fn name(&self) -> &'static str {
        "rb2"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rb2::ROLE
    }
}

#[derive(Default)]
pub struct Rbp3(pub crate::rb3::Rb);
impl Parser for Rbp3 {
    fn name(&self) -> &'static str {
        "rb3"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rb3::ROLE
    }
}

#[derive(Default)]
pub struct Rbp4(pub crate::rb4::Rb);
impl Parser for Rbp4 {
    fn name(&self) -> &'static str {
        "rb4"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rb4::ROLE
    }
}

#[derive(Default)]
pub struct Rapf(pub crate::raf::Ra);
impl Parser for Rapf {
    fn name(&self) -> &'static str {
        "raf"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rapg(pub crate::rag::Ra);
impl Parser for Rapg {
    fn name(&self) -> &'static str {
        "rag"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Raph(pub crate::rah::Ra);
impl Parser for Raph {
    fn name(&self) -> &'static str {
        "rah"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rppf(pub crate::rpf::Rp);
impl Parser for Rppf {
    fn name(&self) -> &'static str {
        "rpf"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rpf::ROLE
    }
}

#[derive(Default)]
pub struct Rppg(pub crate::rpg::Rp);
impl Parser for Rppg {
    fn name(&self) -> &'static str {
        "rpg"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rpg::ROLE
    }
}

#[derive(Default)]
pub struct Rpph(pub crate::rph::Rp);
impl Parser for Rpph {
    fn name(&self) -> &'static str {
        "rph"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rph::ROLE
    }
}

#[derive(Default)]
pub struct Rbpf(pub crate::rbf::Rb);
impl Parser for Rbpf {
    fn name(&self) -> &'static str {
        "rbf"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rbf::ROLE
    }
}

#[derive(Default)]
pub struct Rbpg(pub crate::rbg::Rb);
impl Parser for Rbpg {
    fn name(&self) -> &'static str {
        "rbg"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rbg::ROLE
    }
}

#[derive(Default)]
pub struct Rbph(pub crate::rbh::Rb);
impl Parser for Rbph {
    fn name(&self) -> &'static str {
        "rbh"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rbh::ROLE
    }
}

#[derive(Default)]
pub struct Rapw(pub crate::raw::Ra);
impl Parser for Rapw {
    fn name(&self) -> &'static str {
        "raw"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rapu(pub crate::rau::Ra);
impl Parser for Rapu {
    fn name(&self) -> &'static str {
        "rau"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rcp(pub crate::rc::Rc);
impl Parser for Rcp {
    fn name(&self) -> &'static str {
        "rc"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rcp2(pub crate::rc2::Rc);
impl Parser for Rcp2 {
    fn name(&self) -> &'static str {
        "rc2"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}



#[derive(Default)]
pub struct Raps(pub crate::ras::Ra);
impl Parser for Raps {
    fn name(&self) -> &'static str {
        "ras"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rapt(pub crate::rat::Ra);
impl Parser for Rapt {
    fn name(&self) -> &'static str {
        "rat"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rapx(pub crate::rax::Ra);
impl Parser for Rapx {
    fn name(&self) -> &'static str {
        "rax"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rapy(pub crate::ray::Ra);
impl Parser for Rapy {
    fn name(&self) -> &'static str {
        "ray"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

#[derive(Default)]
pub struct Rppa(pub crate::rpa::Rp);
impl Parser for Rppa {
    fn name(&self) -> &'static str {
        "rpa"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rpa::ROLE
    }
}
#[derive(Default)]
pub struct Rppb(pub crate::rpb::Rp);
impl Parser for Rppb {
    fn name(&self) -> &'static str {
        "rpb"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::rpb::ROLE
    }
}
pub fn all() -> Vec<Box<dyn Parser>> {
    let mut v: Vec<Box<dyn Parser>> = vec![Box::new(Rd), Box::new(Rdl), Box::<V1>::default(), Box::<V2>::default(), Box::<V3>::default(), Box::<Rx>::default(), Box::<Ry>::default(), Box::<Rm>::default(), Box::<Rl>::default(), Box::<Rs>::default(), Box::<Rhp>::default(), Box::<Rip>::default(), Box::<Rip2>::default(), Box::<Rjp>::default(), Box::<Rzp>::default(), Box::<Rzp2>::default(), Box::<Rzp3>::default(), Box::<Rzp4>::default(), Box::<Rzp5>::default(), Box::<Rkp>::default(), Box::<Rkp2>::default(), Box::<Rap>::default(), Box::<Rap3>::default(), Box::<Rap4>::default(), Box::<Ral>::default(), Box::<Rpp>::default(), Box::<Rpp2>::default(), Box::<Rpp3>::default(), Box::<Rpp4>::default(), Box::<Rpl>::default(), Box::<Rppa>::default(), Box::<Rppb>::default(), Box::<Rapx>::default(), Box::<Rapy>::default(), Box::<Raps>::default(), Box::<Rapt>::default(), Box::<Rcp>::default(), Box::<Rcp2>::default(), Box::<Rapu>::default(), Box::<Rapw>::default(), Box::<Rapf>::default(), Box::<Rapg>::default(), Box::<Raph>::default(), Box::<Rppf>::default(), Box::<Rppg>::default(), Box::<Rpph>::default(), Box::<Rbpf>::default(), Box::<Rbpg>::default(), Box::<Rbph>::default(), Box::<Rbp>::default(), Box::<Rbp2>::default(), Box::<Rbp3>::default(), Box::<Rbp4>::default(), Box::<Rap8>::default(), Box::<Rap9>::default(), Box::<Rpp8>::default(), Box::<Rpp9>::default(), Box::<Rap5>::default(), Box::<Rap6>::default(), Box::<Rap7>::default(), Box::<Rpp5>::default(), Box::<Rpp6>::default(), Box::<Rpp7>::default(), Box::<Rzl>::default(), Box::<Rkl>::default(), Box::<Rjp2>::default(), Box::<Rt>::default()];
    if std::env::var("ONLY").is_err() {
        v.retain(|p| !matches!(p.name(), "rl" | "rs" | "rt" | "ri2" | "rj2" | "rz2" | "rz3" | "rz4" | "rz5" | "rk2" | "zl" | "kl" | "al" | "ra3" | "ra4" | "rp2" | "rp3" | "rp4" | "pl" | "rpa" | "rpb" | "rax" | "ray" | "ras" | "rat" | "rc2" | "rau" | "raw" | "raf" | "rag" | "rah" | "rpf" | "rpg" | "rph" | "rbf" | "rbg" | "rbh" | "rb2" | "rb3" | "rb4" | "ra8" | "ra9" | "rp8" | "rp9" | "ra5" | "ra6" | "ra7" | "rp5" | "rp6" | "rp7"));
    }
    if let Ok(only) = std::env::var("ONLY") {
        let names: Vec<&str> = only.split(',').collect();
        v.retain(|p| names.contains(&p.name()));
    }
    v
}
