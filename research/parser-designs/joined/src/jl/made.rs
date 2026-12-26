//! The automaton over joined entries as the parser reads it, see `pda::made`.
use super::columns::COLUMNS;
use super::cut::Resets;
use super::table::{Step, join};
use crate::pda::r#gen::Automaton;
use crate::roles::ERROR;
use std::path::Path;

/// A state is kept as the distance of its row in cache lines.
pub const ROW: usize = COLUMNS / 8;

/// Writes the tables made from the automaton over tokens into a directory, for `auto.rs` to include.
pub fn write(a: &Automaton, to: &Path) -> std::io::Result<()> {
    let j = join(a);
    assert!(j.steps.len() * ROW <= 1 << 16, "{} states", j.steps.len());
    let mut mains = [(ERROR, 0); 96];
    mains[..j.mains.len()].copy_from_slice(&j.mains);
    let mut operands = [(ERROR, 0); 128];
    operands[..j.operands.len()].copy_from_slice(&j.operands);
    // By state and column: state of this frame, state of the frame a bracket opens, and the four bytes at `R`.
    let entry = |e: &Step| {
        e.here as u64 * ROW as u64 | (e.below as u64 * ROW as u64) << 16 | (e.main as u64) << 32 | (e.x4 as u64) << 40 | (e.operand as u64) << 48
    };
    let steps: Vec<u8> = j.steps.iter().flatten().flat_map(|e| entry(e).to_le_bytes()).collect();
    std::fs::write(to.join("jl.steps"), steps)?;
    let resets = Resets::new(&j, ROW as u16);
    let bytes: Vec<u8> = resets.tables.iter().flat_map(|r| r.bytes()).collect();
    std::fs::write(to.join("jl.resets"), bytes)?;
    let small = format!(
        "const START: u16 = {};\nstatic MAINS: [(u8, u8); 96] = {mains:?};\nstatic OPERANDS: [(u8, u8); 128] = {operands:?};\nstatic RESETS_OF: [u16; {}] = {:?};\n",
        j.start * ROW as u16,
        resets.of.len(),
        resets.of
    );
    std::fs::write(to.join("jl.rs"), small)
}
