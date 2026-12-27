#![recursion_limit = "256"]
#![allow(unused_unsafe)]
// For the reference `ra` only; build with RUSTC_BOOTSTRAP=1.
#![cfg_attr(feature = "ra", allow(incomplete_features, unused_doc_comments), feature(explicit_tail_calls, rust_preserve_none_cc))]
pub mod clock;
pub mod input;
pub mod roles;
pub mod kinds;
pub mod tape;
pub mod rd;
pub mod skel_tables;
pub mod skel;
pub mod simd;
pub mod skel2_tables;
pub mod skel2;
pub mod parsers;
pub mod skel3;
pub mod skel4;
pub mod skel5;
pub mod count3;
#[path = "rd.rs"]
pub mod rdl;
pub mod lean;
pub mod gen6;
pub mod skel6_tables;
pub mod rd6;
pub mod skel6;
pub mod skel7;
pub mod skel7p;
/// The fastest recursive descent, copied from the `rdmax` agent (its `ra.rs` and `roles.rs`), for comparison only.
#[cfg(feature = "ra")]
pub mod ref_ra;
#[cfg(feature = "ra")]
pub mod ref_roles;
