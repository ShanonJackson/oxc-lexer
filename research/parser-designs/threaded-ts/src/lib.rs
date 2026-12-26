//! Recursive descent for JavaScript, JSX and TypeScript as steps that jump to each other. Needs guaranteed tail calls and the calling
//! convention `preserve_none`, both unstable: `RUSTC_BOOTSTRAP=1`.
#![recursion_limit = "256"]
#![allow(unused_unsafe, non_upper_case_globals, private_interfaces, incomplete_features, unused_doc_comments)]
#![feature(explicit_tail_calls, rust_preserve_none_cc)]
pub mod kinds;
pub mod rat;
pub mod roles;
pub mod simd;
pub mod tape;
