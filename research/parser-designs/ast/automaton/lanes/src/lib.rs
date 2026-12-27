//! The automaton of `joined::pda` for a reader who makes another tree of it.
//!
//! `joined` says for every token what it is and where what it opens ends, because its lanes are the tree. Whoever writes nodes in the order of the tokens comes
//! by the end of everything anyway and only has to know what the tokens are. So the driver here does not look for the ends, which is every seventh cycle of the
//! automaton, and writes two lanes less. `read::Ast` finds the few ends that somebody does ask for in the depths, 32 tokens at a time.
//!
//! `auto.rs`, `read.rs` and `tape.rs` are the files of `joined` without what is not needed. Everything else, the grammar and the second looks among it, is
//! shared with it. Its `lib.rs` explains how the automaton works and what it refuses.
#![recursion_limit = "256"]
#![allow(unused_unsafe, non_upper_case_globals)]
#[path = "../../../../joined/src/kinds.rs"]
pub mod kinds;
#[path = "../../../../joined/src/lean.rs"]
pub mod lean;
pub mod rdl;
pub mod read;
#[path = "../../../../joined/src/roles.rs"]
pub mod roles;
#[path = "../../../../joined/src/simd.rs"]
pub mod simd;
pub mod tape;
#[path = "../../../../joined/src/pda"]
pub mod pda {
    #[path = "../../../ast/automaton/lanes/src/auto.rs"]
    pub mod auto;
    pub mod classes;
    pub mod cut;
    pub mod r#gen;
    pub mod kernels;
    pub mod looks;
    pub mod made;
}
