//! Second version of the token automaton: the lexer's kinds are the columns of the table, and everything runs in
//! chunks that stay in the cache.
pub mod auto;
pub mod classes;
pub mod cut;
pub mod r#gen;
pub mod kernels;
pub mod looks;
pub mod planep;
