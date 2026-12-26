//! The automaton as the parser reads it. `build.rs` makes this once, so that a parser finds its table ready.
use super::classes::{CLASS_OF, COLUMNS, EOF, bound, level};
use super::cut::Resets;
use super::r#gen::{ASI, Automaton, GRAMMAR, SPECIAL, automaton};
use crate::roles::ERROR;
use std::path::Path;

/// A state is kept as the distance of its row in cache lines.
pub const ROW: usize = COLUMNS / 8;

pub fn make() -> Automaton {
    let mut a = automaton(GRAMMAR);
    // Behind the end of a file another one may follow.
    for row in &mut a.steps {
        let e = &mut row[EOF as usize];
        if e.role != ERROR {
            e.next = a.start;
        }
    }
    assert!(a.steps.len() * ROW <= 1 << 16, "{} states", a.steps.len());
    a
}

/// Writes the tables into a directory, for `auto.rs` to include.
pub fn write(a: &Automaton, to: &Path) -> std::io::Result<()> {
    let mut special = [(ERROR, 0); 96];
    special[..a.special.len()].copy_from_slice(&a.special);
    // By state and column: state of this frame, state of the frame a bracket opens, role and level.
    let mut steps = Vec::new();
    for row in &a.steps {
        for x in 0..COLUMNS {
            let class = CLASS_OF[x];
            let e = row[class as usize];
            let (here, below) = if e.opens { (e.cont, e.next) } else { (e.next, 0) };
            let (role, why) = if e.role >= SPECIAL { special[(e.role - SPECIAL) as usize] } else { (e.role, 0) };
            let level = |r| if why & ASI != 0 { 1 } else { level(class, r) };
            let x4 = if role == ERROR { 0 } else { level(role) | (14 - bound(class, role)) << 4 };
            let e = here as u64 * ROW as u64 | (below as u64 * ROW as u64) << 16 | (e.role as u64) << 32 | (x4 as u64) << 40;
            steps.extend(e.to_le_bytes());
        }
    }
    std::fs::write(to.join("pda.steps"), steps)?;
    let resets = Resets::new(a, ROW as u16);
    let bytes: Vec<u8> = resets.tables.iter().flat_map(|r| r.bytes()).collect();
    std::fs::write(to.join("pda.resets"), bytes)?;
    let small = format!(
        "const START: u16 = {};\nstatic SPECIALS: [(u8, u8); 96] = {special:?};\nstatic RESETS_OF: [u16; {}] = {:?};\n",
        a.start * ROW as u16,
        resets.of.len(),
        resets.of
    );
    std::fs::write(to.join("pda.rs"), small)
}
