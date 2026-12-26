#![recursion_limit = "256"]
#![allow(unused_unsafe, non_upper_case_globals, private_interfaces)]
pub mod angles;
pub mod auto;
pub mod cascade;
pub mod clock;
pub mod input;
pub mod kinds;
pub mod lean;
pub mod engine;
pub mod mend;
pub mod looks;
pub mod parsers;
pub mod scan;
pub mod rdt;
/// The same once more, marking where statements without a `;` end, for `Auto::fall_back`.
#[path = "rdt.rs"]
pub mod rdtm;
/// Conventional recursive descent on classes from a pass with SIMD, written by tools/make_rst.py from `rdt`.
pub mod rst;
pub mod read;
pub mod roles;
pub mod simd;
pub mod spans;
pub mod tape;
pub mod vpa;
