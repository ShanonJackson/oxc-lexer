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
    /// The canonical role behind a stored one.
    fn norm(&self) -> &'static [u8; 256] {
        &crate::roles::NORM
    }
    /// Highest level that ends an assignment expression, and a statement.
    fn levels(&self) -> (u8, u8) {
        crate::lean::LEVELS
    }
    /// Files that left the fast path.
    fn slow(&self) -> usize {
        0
    }
    /// Called before every parse, not timed: for experiments about cold caches.
    fn prepare(&mut self, _t: &Tape, _out: &mut Out) {}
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

pub struct V4(crate::skel4::Skel4, &'static str);
impl V4 {
    pub fn with(words: usize, name: &'static str) -> Box<dyn Parser> {
        let mut s = crate::skel4::Skel4::default();
        s.block = words;
        Box::new(V4(s, name))
    }
}
impl Parser for V4 {
    fn name(&self) -> &'static str {
        self.1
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
}

/// v3 with single changes switched on.
pub struct V5<const F: u32>(crate::skel5::Skel5<F>, &'static str);
impl<const F: u32> V5<F> {
    pub fn named(name: &'static str) -> Box<dyn Parser> {
        Box::new(V5::<F>(Default::default(), name))
    }
}
impl<const F: u32> Parser for V5<F> {
    fn name(&self) -> &'static str {
        self.1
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
        &crate::skel5::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}

#[derive(Default)]
pub struct V6(crate::skel6::Skel6);
impl Parser for V6 {
    fn name(&self) -> &'static str {
        "v6"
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
    fn norm(&self) -> &'static [u8; 256] {
        &crate::gen6::NORM6
    }
    fn levels(&self) -> (u8, u8) {
        (crate::gen6::c6::COMMA, crate::gen6::c6::TM)
    }
    fn slow(&self) -> usize {
        self.0.slow
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::skel6::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}

macro_rules! seven { ($t:ident, $m:ident, $n:expr, $extra:item) => {
pub struct $t(crate::$m::Skel7, &'static str);
impl Default for $t {
    fn default() -> Self {
        Self(Default::default(), $n)
    }
}
impl $t {
    /// With another block size behind the scan.
    pub fn blocks(name: &'static str, tokens: usize) -> Box<Self> {
        let mut p = Self(Default::default(), name);
        p.0.block = tokens;
        Box::new(p)
    }
}
impl Parser for $t {
    fn name(&self) -> &'static str {
        self.1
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
    fn norm(&self) -> &'static [u8; 256] {
        &crate::gen6::NORM6
    }
    fn levels(&self) -> (u8, u8) {
        (crate::gen6::c6::COMMA, crate::gen6::c6::TM)
    }
    fn slow(&self) -> usize {
        self.0.slow
    }
    $extra
    fn passes(&self) -> &'static [&'static str] {
        &crate::$m::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}
}; }
seven!(V7, skel7, "v7",
    fn prepare(&mut self, t: &Tape, out: &mut Out) {
        if self.1 == "touch" || self.1 == "touch_in" {
            self.0.touch(t.n, out, self.1 == "touch");
        }
        if self.0.given {
            self.0.classify(t, out);
        }
    }
);
seven!(V7p, skel7p, "prev",
    fn prepare(&mut self, _: &Tape, _: &mut Out) {}
);
impl V7 {
    /// What a lexer that delivers classes would save: the class lane is filled before the clock starts.
    /// A simulation; not a result.
    pub fn classes_given() -> Box<Self> {
        let mut p = Self(Default::default(), "v7_given");
        p.0.given = true;
        Box::new(p)
    }
}

#[cfg(feature = "ra")]
#[derive(Default)]
pub struct RefRa(crate::ref_ra::Ra);
#[cfg(feature = "ra")]
impl Parser for RefRa {
    fn name(&self) -> &'static str {
        "ra"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
    fn norm(&self) -> &'static [u8; 256] {
        // Two roles have swapped numbers there.
        static NORM: [u8; 256] = {
            let mut t = crate::ref_roles::NORM;
            let mut i = 0;
            while i < 256 {
                t[i] = match t[i] {
                    crate::ref_roles::INDEX => crate::roles::INDEX,
                    crate::ref_roles::NEWARGS => crate::roles::NEWARGS,
                    x => x,
                };
                i += 1;
            }
            t
        };
        &NORM
    }
}

pub fn all() -> Vec<Box<dyn Parser>> {
    let mut v: Vec<Box<dyn Parser>> = vec![Box::new(Rd), Box::new(Rdl), Box::<V1>::default(), Box::<V2>::default(), Box::<V3>::default(), V4::with(16, "v4"), V4::with(8, "v4_8"), V4::with(32, "v4_32"), V4::with(64, "v4_64"), V4::with(1 << 40, "v4_inf"),
        V5::<0>::named("v5_0"), V5::<1>::named("v5_marks"), V5::<2>::named("v5_batch"), V5::<4>::named("v5_far"), V5::<6>::named("v5_batchfar"), V5::<3>::named("v5"), V5::<7>::named("v5a"), Box::<V6>::default(), Box::<V7p>::default(), Box::<V7>::default(), V7::blocks("touch", 4096), V7::blocks("touch_in", 4096), V7::blocks("v7_2k", 2048), V7::classes_given()];
    #[cfg(feature = "ra")]
    v.push(Box::<RefRa>::default());
    if let Ok(only) = std::env::var("ONLY") {
        let names: Vec<&str> = only.split(',').collect();
        v.retain(|p| names.contains(&p.name()));
    }
    v
}
