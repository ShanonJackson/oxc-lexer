//! Tools to break the tape parser of `lab`: a grammar generator, the tape oxc's AST asks for, comparisons, a minimiser.
#![allow(non_upper_case_globals)]
pub mod check;
pub mod expect;
pub mod grammar;
pub mod rng;
pub mod shrink;
