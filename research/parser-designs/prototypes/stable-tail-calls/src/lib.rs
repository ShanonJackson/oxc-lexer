#![recursion_limit = "256"]
#![allow(unused_unsafe, incomplete_features, unused_doc_comments, unused_imports, unused_macros, private_interfaces, dead_code, non_upper_case_globals, improper_ctypes_definitions)]
// For `ra` and `rz` only; build with RUSTC_BOOTSTRAP=1.
#![feature(explicit_tail_calls, rust_preserve_none_cc)]
pub mod clock;
pub mod input;
pub mod roles;
pub mod kinds;
pub mod tape;
pub mod simd;
pub mod lean;
pub mod rd;
#[path = "rd.rs"]
pub mod rdl;
pub mod skel_tables;
pub mod skel;
pub mod skel2_tables;
pub mod skel3;
pub mod ry;
pub mod rz;
pub mod ra;
/// `rd` and `ra` as they were at 12:38, before their grammar became stricter. All variants in `st` have that grammar.
#[path = "rd_1238.rs"]
pub mod rdo;
#[path = "ra_1238.rs"]
pub mod rao;
pub mod st;
#[path = "../final/src/tail.rs"]
pub mod tail;
/// All forms of `tail`, for measurements; see `build.rs`.
pub mod tail_jump { include!(concat!(env!("OUT_DIR"), "/tail_jump.rs")); }
pub mod tail_asm { include!(concat!(env!("OUT_DIR"), "/tail_asm.rs")); }
pub mod tail_return { include!(concat!(env!("OUT_DIR"), "/tail_return.rs")); }
/// `tail_jump` with the first pass for NEON on a model of NEON.
pub mod tail_neon { include!(concat!(env!("OUT_DIR"), "/tail_neon.rs")); }
pub mod neon_model;
pub mod parsers;
