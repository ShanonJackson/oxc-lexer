//! Recursive descent for JavaScript: `rd` as one would write it, `rs` the same on classes from a pass with SIMD, `ra` with every trick we know.
#![allow(unused_unsafe, non_upper_case_globals, unused_doc_comments)]
#![cfg_attr(feature = "unstable", allow(incomplete_features), feature(explicit_tail_calls, rust_preserve_none_cc))]
pub mod kinds;
#[cfg(feature = "unstable")]
pub mod ra;
pub mod rd;
pub mod rs;
pub mod roles;
pub mod simd;
pub mod tape;
