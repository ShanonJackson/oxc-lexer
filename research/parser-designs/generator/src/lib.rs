//! Tools to break the parser of `automaton`: a grammar generator, the tape oxc's AST asks for, comparisons, a minimiser.
#![allow(non_upper_case_globals)]
pub mod check;
pub mod damage;
pub mod expect;
pub mod grammar;
pub mod rng;
pub mod shrink;
