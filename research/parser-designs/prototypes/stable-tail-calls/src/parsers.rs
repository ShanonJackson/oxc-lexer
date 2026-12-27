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

pub struct Rdo;
impl Parser for Rdo {
    fn name(&self) -> &'static str {
        "rdo"
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        crate::rdo::parse(t, out).is_ok()
    }
}

/// `tj` with a first pass of at most `WIDEST` bytes at a time: `tp` with none, `tw` with 16.
pub struct Narrow<const WIDEST: usize>(crate::tail_jump::Tail);
impl<const WIDEST: usize> Default for Narrow<WIDEST> {
    fn default() -> Self {
        let mut p = crate::tail_jump::Tail::default();
        p.widest = WIDEST;
        Narrow(p)
    }
}
impl<const WIDEST: usize> Parser for Narrow<WIDEST> {
    fn name(&self) -> &'static str {
        if WIDEST == 0 { "tp" } else { "tw" }
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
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

/// `name => path`: a parser with `reserve`, `parse` and `Default`.
macro_rules! parsers { ($($name:ident => $path:path),+ $(,)?) => {
    #[allow(non_camel_case_types)]
    mod wrap {
        use super::{Out, Parser, Tape};
        $(
            #[derive(Default)]
            pub struct $name(pub $path);
            impl Parser for $name {
                fn name(&self) -> &'static str {
                    stringify!($name)
                }
                fn reserve(&mut self, n: usize) {
                    self.0.reserve(n);
                }
                fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
                    self.0.parse(t, out).is_ok()
                }
            }
        )+
    }
    fn others() -> Vec<Box<dyn Parser>> {
        vec![$(Box::<wrap::$name>::default()),+]
    }
}; }
parsers! {
    ry => crate::ry::Ry,
    rz => crate::rz::Rz,
    ra => crate::ra::Ra,
    rao => crate::rao::Ra,
    re => crate::st::re::Cx,
    rv => crate::st::rv::Cx,
    tail => crate::tail::Tail,
    tj => crate::tail_jump::Tail,
    ta => crate::tail_asm::Tail,
    tr => crate::tail_return::Tail,
    tn => crate::tail_neon::Tail,
    s2 => crate::st::s2::Cx,
    s1 => crate::st::s1::Cx,
    s3 => crate::st::s3::Cx,
    s4 => crate::st::s4::Cx,
    s5 => crate::st::s5::Cx,
    s7 => crate::st::s7::Cx,
    s0 => crate::st::s0::Cx,
    b2 => crate::st::b2::Cx,
    b0 => crate::st::b0::Cx,
    d2 => crate::st::d2::Cx,
    d0 => crate::st::d0::Cx,
    n2 => crate::st::n2::Cx,
    n0 => crate::st::n0::Cx,
    l2 => crate::st::l2::Cx,
    l0 => crate::st::l0::Cx,
    e2 => crate::st::e2::Cx,
    e0 => crate::st::e0::Cx,
    t1 => crate::st::t1::Cx,
    j2 => crate::st::j2::Cx,
    j5 => crate::st::j5::Cx,
    r3 => crate::st::r3::Cx,
    a2 => crate::st::a2::Cx,
    ab => crate::st::ab::Cx,
    fa => crate::st::FirstAbsolute,
    fr => crate::st::FirstRelative,
}

pub fn all() -> Vec<Box<dyn Parser>> {
    let mut v: Vec<Box<dyn Parser>> = vec![Box::new(Rd), Box::new(Rdo), Box::<V3>::default(), Box::<Narrow<0>>::default(), Box::<Narrow<16>>::default()];
    v.extend(others());
    if let Ok(only) = std::env::var("ONLY") {
        let names: Vec<&str> = only.split(',').collect();
        for n in &names {
            assert!(v.iter().any(|p| p.name() == *n), "unknown parser {n}");
        }
        v.retain(|p| names.contains(&p.name()));
    }
    v
}
