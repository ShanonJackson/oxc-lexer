//! A visibly pushdown automaton for JavaScript: one table step per token, no unpredictable branch.
pub mod classes;
pub mod gen_table {
    pub use super::r#gen::*;
}
#[path = "gen.rs"]
pub mod r#gen;
