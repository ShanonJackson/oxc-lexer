//! A visibly pushdown automaton for JavaScript: one table step per token, no unpredictable branch.
//!
//! 1. `classify`: a class per token, chosen so that one token of context decides every step, and the depth.
//! 2. `run`: `T[state][class]` gives role and next state; openers leave the state behind their closer, and
//!    their position, at their depth.
//! 3. `post`: what the grammar marked, and right sides of operators.
pub mod classes;
#[path = "gen.rs"]
pub mod generator;
pub mod cut;
pub mod fast;
pub mod ends;
pub mod kern;
pub mod post;
pub mod slow;

use crate::parsers::Parser;
use crate::tape::{Out, Tape};
use classes::*;
use generator::*;
pub use kern::{C, D, FRONT, K, MAX_TOKENS, STK, T};
use std::sync::OnceLock;

/// Why an input was not parsed. The caller falls back to recursive descent, which also has the last word on errors.
#[derive(Clone, Copy, Debug)]
pub struct Stop(pub usize, pub &'static str);

pub const MAX_DEPTH: u8 = 120;
/// Readable and writable tokens behind the last one, in all lanes of the arena.
pub const BACK: usize = 192;

pub struct Arena(pub *mut u8);
impl Arena {
    fn layout() -> std::alloc::Layout {
        std::alloc::Layout::from_size_align(kern::SIZE, 4096).unwrap()
    }
    /// The state in front of a token by depth, for stream `k`.
    pub fn slots(&self, k: usize) -> *mut [u16; 2] {
        // SAFETY: inside the arena.
        unsafe { self.0.add(STK[k]).cast() }
    }
}
impl Default for Arena {
    fn default() -> Self {
        // SAFETY: the layout is not empty; every row of the table fits, see `packed`.
        unsafe {
            let p = std::alloc::alloc_zeroed(Self::layout());
            assert!(!p.is_null());
            let t = packed();
            p.add(T).cast::<u64>().copy_from_nonoverlapping(t.as_ptr(), t.len());
            Self(p)
        }
    }
}
impl Drop for Arena {
    fn drop(&mut self) {
        // SAFETY: allocated in `default` with the same layout.
        unsafe { std::alloc::dealloc(self.0, Self::layout()) }
    }
}

/// The automaton's table as the kernels read it, see gen/kern.py.
fn packed() -> &'static [u64] {
    static T: OnceLock<Vec<u64>> = OnceLock::new();
    T.get_or_init(|| {
        let a = machine();
        assert!(a.steps.len() * COLS <= 1 << 16);
        let mut t = Vec::new();
        for row in &a.steps {
            for (c, e) in row.iter().enumerate() {
                let opens = opens(c as u8);
                let (here, below) = if opens { (e.cont, e.next) } else { (e.next, 0) };
                t.push(e.role as u64 | row_of(here) << 16 | row_of(below) << 48);
            }
        }
        t
    })
}
/// The first entry of a state's row.
pub fn row_of(state: u16) -> u64 {
    state as u64 * COLS as u64
}
pub fn opens(c: u8) -> bool {
    c == QUES || (CASE..=TH).contains(&c)
}

/// The lanes of one parse.
#[derive(Clone, Copy)]
pub struct L {
    pub c: *mut u8,
    pub d: *mut u8,
    pub k: *mut u8,
    pub role: *mut u8,
    pub link: *mut u32,
    pub n: usize,
}

pub fn lanes(arena: &Arena, t: &Tape, out: &mut Out) -> L {
    assert!(t.n <= MAX_TOKENS && t.kinds.len() >= t.n + 8 && out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
    // SAFETY: all offsets are inside the arena.
    unsafe {
        let l = L { c: arena.0.add(C), d: arena.0.add(D), k: arena.0.add(K), role: out.role.as_mut_ptr(), link: out.link.as_mut_ptr(), n: t.n };
        for i in 1..=FRONT {
            *l.c.sub(i) = SEMI;
            *l.d.sub(i) = 0;
        }
        l
    }
}

pub fn machine() -> &'static Automaton {
    static A: OnceLock<Automaton> = OnceLock::new();
    A.get_or_init(|| automaton(GRAMMAR))
}

/// The scalar reference, for correctness only.
pub struct Slow {
    arena: Arena,
    pub why: Option<Stop>,
}
impl Default for Slow {
    fn default() -> Self {
        Self { arena: Arena::default(), why: None }
    }
}
impl Slow {
    pub fn run(&mut self, t: &Tape, out: &mut Out) -> Result<(), Stop> {
        let l = lanes(&self.arena, t, out);
        slow::classify(t, l)?;
        slow::run(machine(), l);
        post::finish(t, out, l)
    }
}
impl Parser for Slow {
    fn name(&self) -> &'static str {
        "vpa0"
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.why = self.run(t, out).err();
        if std::env::var("WHY").is_ok() {
            if let Some(Stop(i, why)) = self.why {
                let text = |j: usize| if j < t.n { t.text(j).chars().take(20).collect::<String>() } else { String::new() };
                println!("   vpa0 stops at {i}: {why}: {} >>{}<< {}", text(i.saturating_sub(1)), text(i), text(i + 1));
            }
        }
        self.why.is_none()
    }
    fn why(&self) -> String {
        self.why.map_or(String::new(), |s| s.1.into())
    }
    fn stopped(&self) -> usize {
        self.why.map_or(0, |s| s.0)
    }
    fn lean(&self) -> bool {
        true
    }
    fn lanes(&self) -> Option<(*const u8, *const u8)> {
        // SAFETY: inside the arena.
        unsafe { Some((self.arena.0.add(D), self.arena.0.add(C))) }
    }
}

/// How many streams a file of `n` tokens is worth: every cut costs some 300 cycles.
fn streams(n: usize, max: usize) -> usize {
    match n {
        0..160 => 1,
        160..500 => 2,
        500..1600 => 4,
        _ => 8,
    }
    .min(max)
}

/// The vector passes around the step loops.
pub struct Fast {
    pub name: &'static str,
    pub arena: Arena,
    pub cuts: cut::Cuts,
    pub m: fast::Masks,
    /// Most streams, and tokens of one stream in a row.
    pub max: usize,
    pub group: usize,
    /// Right ends one at a time.
    pub old: bool,
    pub why: Option<Stop>,
}
pub static PASSES: [&str; 9] = ["classify", "cut", "automaton", "sort", "levels", "ends", "brackets", "far ends", "marks"];
impl Fast {
    pub fn new(name: &'static str, max: usize, group: usize) -> Self {
        Self { name, arena: Arena::default(), cuts: cut::Cuts::new(machine()), m: Default::default(), max, group, old: false, why: None }
    }

    /// Where the streams start, and the slots there.
    #[inline(never)]
    unsafe fn cut(&self, l: L) -> (usize, kern::Run) {
        unsafe {
            let total = l.n + 1;
            let s = streams(total, self.max);
            let count = total / s / self.group;
            let table = self.arena.0.add(T).cast::<u64>();
            *self.arena.slots(0) = [0, row_of(machine().start) as u16];
            let mut i = [0; 8];
            for k in 1..s {
                i[k] = k * count * self.group;
                self.cuts.resolve(table, l, i[k - 1], self.arena.slots(k - 1), i[k], self.arena.slots(k));
            }
            (s, kern::Run { arena: self.arena.0, role: l.role, count, i })
        }
    }

    /// Raw roles for tokens `0..=n`, the last step being the one that says whether the input may end.
    #[inline(never)]
    unsafe fn automaton(&self, l: L, s: usize, mut run: kern::Run) {
        unsafe {
            let total = l.n + 1;
            if run.count > 0 {
                kern::KERNELS[self.group - 1][s - 1](&run);
            }
            let part = run.count * self.group;
            // What does not divide evenly goes on where the last stream stopped.
            let done = part * s;
            if done < total {
                if s > 1 {
                    let depth = *l.d.add(done).sub(1) as usize + 1;
                    self.arena.slots(0).copy_from_nonoverlapping(self.arena.slots(s - 1), depth);
                }
                run.i[0] = done;
                run.count = total - done;
                kern::KERNELS[0][0](&run);
            }
        }
    }

    #[inline(always)]
    fn run(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) -> Result<(), Stop> {
        self.m.reserve(t.n + 1);
        let l = lanes(&self.arena, t, out);
        // SAFETY: `lanes` checked the sizes, the passes run in the order they need.
        unsafe {
            mark(0);
            fast::classify(t, l, &mut self.m)?;
            mark(1);
            let (s, run) = self.cut(l);
            mark(2);
            self.automaton(l, s, run);
            mark(3);
            fast::sort(l, &mut self.m);
            mark(4);
            fast::unmark(t, out, l, &mut self.m, &machine().special)?;
            mark(5);
            if self.old {
                mark(6);
                fast::brackets(l, &mut self.m);
                mark(7);
                fast::operators(l, &mut self.m)?;
            } else {
                ends::keys(l);
                ends::near(l, &mut self.m)?;
                mark(6);
                ends::far_brackets(l, &mut self.m);
                mark(7);
                ends::far_operators(l, &mut self.m)?;
            }
            mark(8);
            post::P::new(t, out, l).marks(&self.m.marks)?;
            mark(9);
        }
        Ok(())
    }
}
impl Parser for Fast {
    fn name(&self) -> &'static str {
        self.name
    }
    fn reserve(&mut self, n: usize) {
        self.m.reserve(n + 1);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.why = self.run(t, out, &mut |_| {}).err();
        self.why.is_none()
    }
    fn passes(&self) -> &'static [&'static str] {
        &PASSES
    }
    fn parse_timed(&mut self, t: &Tape, out: &mut Out, mark: &mut dyn FnMut(usize)) {
        self.why = self.run(t, out, mark).err();
    }
    fn why(&self) -> String {
        self.why.map_or(String::new(), |s| s.1.into())
    }
    fn stopped(&self) -> usize {
        self.why.map_or(0, |s| s.0)
    }
    fn lean(&self) -> bool {
        true
    }
    fn lanes(&self) -> Option<(*const u8, *const u8)> {
        // SAFETY: inside the arena.
        unsafe { Some((self.arena.0.add(D), self.arena.0.add(C))) }
    }
}
