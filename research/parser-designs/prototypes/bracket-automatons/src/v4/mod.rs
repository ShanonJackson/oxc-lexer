//! The coordinator's assembly of the same design, as it was in lab/src at 07:58 UTC on December 25 (`auto.rs`, `looks.rs`,
//! `kernels.rs`, `vpa/`), unchanged but for paths. Here only to be measured in the same run.
pub mod auto;
pub mod classes;
pub mod cut;
#[path = "gen.rs"]
pub mod r#gen;
pub mod kernels;
pub mod looks;
