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
    /// Token at which the last file was refused.
    fn stopped(&self) -> usize {
        0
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

#[derive(Default)]
pub struct V4(pub crate::v4::auto::Auto);
impl V4 {
    fn with(kernel: u8) -> Self {
        let mut p = Self::default();
        p.0.kernel = kernel;
        p
    }
}
impl Parser for V4 {
    fn name(&self) -> &'static str {
        ["v4", "v4b", "v4c", "v4d"][self.0.kernel as usize]
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.why = self.0.parse(t, out).err();
        self.0.why.is_none()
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
    fn passes(&self) -> &'static [&'static str] {
        &crate::v4::auto::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}

/// The second field is its name: variants are measured next to each other.
pub struct Pda(pub crate::pda::auto::Pda, &'static str);
impl Default for Pda {
    fn default() -> Self {
        Pda(Default::default(), "pda")
    }
}
fn variants() -> Vec<Box<dyn Parser>> {
    let env = |name: &str| std::env::var(name).ok();
    let mut v = Vec::<Box<dyn Parser>>::new();
    for name in ["pdb", "pdc", "pdd"] {
        if env("ONLY").is_none_or(|o| !o.split(',').any(|x| x == name)) {
            continue;
        }
        let mut p = Pda(Default::default(), name);
        // PDB="piece=2048 fetch=lines.txt"
        for word in env(&name.to_uppercase()).unwrap_or_default().split(' ') {
            match word.split_once('=') {
                Some(("piece", x)) => p.0.piece = x.parse().unwrap(),
                Some(("streams", x)) => p.0.streams = x.parse().unwrap(),
                Some(("eight", _)) => p.0.eight = true,
                Some(("fetch", x)) => p.0.fetch = std::fs::read_to_string(x).unwrap().split_whitespace().map(|w| w.parse().unwrap()).collect(),
                _ => {}
            }
        }
        v.push(Box::new(p));
    }
    v
}
pub struct Pdl(pub crate::pdl::auto::Pda);
impl Default for Pdl {
    fn default() -> Self {
        Pdl(Default::default())
    }
}
impl Parser for Pdl {
    fn name(&self) -> &'static str {
        "pdl"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.why = self.0.parse(t, out).err();
        self.0.why.is_none()
    }
    fn lean(&self) -> bool {
        true
    }
    fn full_link(&self, t: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(self.0.ast(t, out.role.as_ptr()).full_link(i))
    }
    fn why(&self) -> String {
        self.0.why.map_or(String::new(), |w| w.1.to_string())
    }
    fn stopped(&self) -> usize {
        self.0.why.map_or(0, |w| w.0)
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::pdl::auto::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}
pub struct Pdp(pub crate::pdp::auto::Pda);
impl Default for Pdp {
    fn default() -> Self {
        Pdp(Default::default())
    }
}
impl Parser for Pdp {
    fn name(&self) -> &'static str {
        "pdp"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.why = self.0.parse(t, out).err();
        self.0.why.is_none()
    }
    fn lean(&self) -> bool {
        true
    }
    fn full_link(&self, t: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(self.0.ast(t, out.role.as_ptr()).full_link(i))
    }
    fn why(&self) -> String {
        self.0.why.map_or(String::new(), |w| w.1.to_string())
    }
    fn stopped(&self) -> usize {
        self.0.why.map_or(0, |w| w.0)
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::pdp::auto::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}
#[cfg(wide512)]
pub struct Pdz(pub crate::pdz::auto::Pda);
#[cfg(wide512)]
impl Default for Pdz {
    fn default() -> Self {
        Pdz(Default::default())
    }
}
#[cfg(wide512)]
impl Parser for Pdz {
    fn name(&self) -> &'static str {
        "pdz"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.why = self.0.parse(t, out).err();
        self.0.why.is_none()
    }
    fn lean(&self) -> bool {
        true
    }
    fn full_link(&self, t: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(self.0.ast(t, out.role.as_ptr()).full_link(i))
    }
    fn why(&self) -> String {
        self.0.why.map_or(String::new(), |w| w.1.to_string())
    }
    fn stopped(&self) -> usize {
        self.0.why.map_or(0, |w| w.0)
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::pdz::auto::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}
impl Parser for Pda {
    fn name(&self) -> &'static str {
        self.1
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.why = self.0.parse(t, out).err();
        self.0.why.is_none()
    }
    fn lean(&self) -> bool {
        true
    }
    fn full_link(&self, t: &Tape, out: &Out, i: usize) -> Option<usize> {
        Some(self.0.ast(t, out.role.as_ptr()).full_link(i))
    }
    fn why(&self) -> String {
        self.0.why.map_or(String::new(), |w| w.1.to_string())
    }
    fn stopped(&self) -> usize {
        self.0.why.map_or(0, |w| w.0)
    }
    fn passes(&self) -> &'static [&'static str] {
        &crate::pda::auto::PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        let _ = self.0.parse_timed(t, out, mark);
    }
}

pub fn all() -> Vec<Box<dyn Parser>> {
    let mut v: Vec<Box<dyn Parser>> = vec![
        Box::new(Rd),
        Box::new(Rdl),
        Box::<V1>::default(),
        Box::<V2>::default(),
        Box::<V3>::default(),
        Box::<V4>::default(),
        Box::<Pda>::default(),
        Box::<Pdl>::default(),
        Box::<Pdp>::default(),
        #[cfg(wide512)]
        Box::<Pdz>::default(),
        // The first version of the automaton: classes, whole-file passes, 4-byte links.
        Box::<crate::vpa::Slow>::default(),
        Box::new(crate::vpa::Fast::new("vpa1", 1, 1)),
        Box::new(crate::vpa::Fast::new("vpa4", 4, 1)),
        Box::new(crate::vpa::Fast { old: true, ..crate::vpa::Fast::new("vpa8", 8, 2) }),
    ];
    v.extend(variants());
    if let Ok(only) = std::env::var("ONLY") {
        let names: Vec<&str> = only.split(',').collect();
        v.retain(|p| names.contains(&p.name()));
    }
    v
}
