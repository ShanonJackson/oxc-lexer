//! The automaton as the engine reads it. `build.rs` makes this once, so that a parser finds its table ready.
use super::classes as c;
use super::cut::{Fixed, VARIES};
use super::r#gen::{Automaton, ERROR as NO_STEP, GRAMMAR, SPECIAL, automaton};
use crate::roles::ERROR;

/// A state is kept as the distance of its row in cache lines. A row is one line longer than it has entries: at a distance of
/// 1 KB a column would find its entries of all rows in 4 of the 64 sets of the first cache.
pub const ROW: usize = c::COLS / 8 + 1;
/// Two of the entries a row has to spare: a step that leads nowhere, and which of the `resets` its state has.
pub const STAY: usize = c::COLS;
pub const RESETS: usize = c::COLS + 1;
/// States that have a row. All others lead to the error state: they are the last ones in the order of use.
pub const ROWS: usize = (1 << 16) / ROW;
/// The states by use, most used first, as `bin/order` found them, behind their count and the `mark` of the grammar they are numbered by.
/// `0` stands for no order.
const ORDER: &str = include_str!("order.txt");

/// What a class fixes the state to, wherever a frame can get to from some state.
#[repr(C, align(64))]
pub struct Reset {
    pub cols: [u8; 16],
    pub rows: [u8; 16],
    pub to: [u16; c::COLS],
}

pub struct Tables {
    /// By state and class: state of this frame, state of the frame a bracket opens, role and level.
    pub steps: Vec<u64>,
    pub start: [u16; 2],
    /// Role and reasons of the raw roles from `SPECIAL` on.
    pub special: [(u8, u8); 128],
    pub resets: Vec<Reset>,
}

/// A number that changes when a step does: the states of another grammar can be as many and still have other numbers.
pub fn mark(a: &Automaton) -> u32 {
    let all = a.steps.iter().flatten().flat_map(|e| [e.role, e.next, e.cont]);
    all.fold(0x811c_9dc5, |h, x| (h ^ x as u32).wrapping_mul(0x0100_0193))
}

/// The automaton of the grammar, with the numbers the generator gives its states.
pub fn natural() -> Automaton {
    let mut a = automaton(GRAMMAR);
    a.repeat();
    a
}

/// The states of `natural` in the order of `order.txt`, and how many it names.
pub fn order(a: &Automaton) -> (Vec<usize>, usize) {
    let n = a.steps.len();
    let mut words = ORDER.split_whitespace().map(|x| x.parse::<usize>().unwrap());
    let mut order = vec![0];
    if let Some(count) = words.next().filter(|&count| count != 0) {
        let known = words.next().unwrap();
        assert!(count == n && known == mark(a) as usize, "src/vpa/order.txt belongs to another grammar: run tools/renumber.sh");
        order.extend(words);
    }
    let named = order.len() - 1;
    let mut seen = vec![false; n];
    order.iter().for_each(|&s| seen[s] = true);
    order.extend((0..n).filter(|&s| !seen[s]));
    (order, named)
}

pub fn make() -> Tables {
    let a = natural();
    let n = a.steps.len();
    let (order, _) = order(&a);
    let a = a.reorder(&order);
    let rows = n.min(ROWS);
    let row = |s: u16| if (s as usize) < rows { s * ROW as u16 } else { 0 };
    let mut special = [(ERROR, 0); 128];
    special[..a.special.len()].copy_from_slice(&a.special);
    let mut steps = vec![0u64; rows * ROW * 8];
    for s in 0..rows {
        for x in 0..c::COLS {
            let e = a.steps[s][x];
            let (here, below) = if c::OPENERS.contains(&(x as u8)) { (e.cont, e.next) } else { (e.next, 0) };
            let role = match e.role {
                NO_STEP => {
                    steps[s * ROW * 8 + x] = (NO_STEP as u64) << 32;
                    continue;
                }
                r if r >= SPECIAL as u16 => special[(r - SPECIAL as u16) as usize].0,
                r => r as u8,
            };
            // Without a row there is no way on. Openers fail at what they lead to.
            let level = c::level(x as u8, role) | (14 - c::bound(x as u8, role)) << 4;
            steps[s * ROW * 8 + x] = row(here) as u64 | (row(below) as u64) << 16 | (e.role as u64) << 32 | (level as u64) << 40;
        }
    }
    // Behind an error nothing is a step.
    steps[..c::COLS].fill((NO_STEP as u64) << 32);
    let fixed = Fixed::new(&a);
    let resets = fixed
        .tables
        .iter()
        .map(|t| {
            let mut r = Reset { cols: [0; 16], rows: [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0], to: [0; c::COLS] };
            for x in 0..c::COLS {
                if t[x] < VARIES {
                    r.cols[x % 16] |= 1 << (x / 16);
                    r.to[x] = row(t[x]);
                }
            }
            r
        })
        .collect();
    for s in 0..rows {
        steps[s * ROW * 8 + STAY] = row(s as u16) as u64;
        steps[s * ROW * 8 + RESETS] = fixed.of[s] as u64;
    }
    Tables { steps, start: a.starts.map(row), special, resets }
}

impl Tables {
    /// Writes them into a directory, for `engine.rs` to include.
    pub fn write(&self, to: &std::path::Path) -> std::io::Result<()> {
        let steps: Vec<u8> = self.steps.iter().flat_map(|e| e.to_le_bytes()).collect();
        let mut resets = Vec::new();
        for r in &self.resets {
            resets.extend(r.cols.iter().chain(&r.rows).copied().chain(r.to.iter().flat_map(|s| s.to_le_bytes())));
            resets.resize(resets.len().next_multiple_of(size_of::<Reset>()), 0);
        }
        std::fs::write(to.join("steps.bin"), steps)?;
        std::fs::write(to.join("resets.bin"), resets)?;
        let small = format!("const START: [u16; 2] = {:?};\nstatic SPECIALS: [(u8, u8); 128] = {:?};\n", self.start, self.special);
        std::fs::write(to.join("small.rs"), small)
    }
}
