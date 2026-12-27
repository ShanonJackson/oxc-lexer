#![recursion_limit = "256"]
#![allow(unused_unsafe)]
pub mod clock;
pub mod input;
pub mod roles;
pub mod kernels;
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
#[path = "rd.rs"]
pub mod rdl;
#[path = "rd.rs"]
pub mod rdm;
pub mod lean;
pub mod cascade;
pub mod spans;
pub mod vpa;
pub mod auto;
pub mod looks;
pub mod read;
// ---- consumers of the tape ----

/// Which format the modules below read: links of 32 bits, as `skel3` writes them, or the spans of one byte that `auto`
/// writes, see `read`. [`v4`] holds the same modules for spans. The feature is for the checkers, which only know these.
pub const SPANS: bool = cfg!(feature = "spans");
pub mod view;
pub mod walk;
pub mod oracle;
pub mod visits;
pub mod tapes;
pub mod tasks;
pub mod flat;
pub mod build;
pub mod builders;
pub mod linear;
pub mod bulk;
pub mod parts;
pub mod types;
pub mod ends;
pub mod scope;
pub mod values;
pub mod lint;
pub mod print;
pub mod access;
pub mod index;
pub mod tree;
pub mod rules;
pub mod packed;
pub mod v4;
