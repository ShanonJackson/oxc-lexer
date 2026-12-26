//! Generates the automaton's table from `src/vpa/grammar.txt`. Without optimisation this takes long, and cargo does not optimise build scripts
//! unless the profile names the package, as the one in `Cargo.toml` does. Who depends on this package has to do that again.
#![allow(dead_code, non_upper_case_globals)]
#[path = "src/kinds.rs"]
mod kinds;
#[path = "src/roles.rs"]
mod roles;
#[path = "src/vpa/mod.rs"]
mod vpa;

fn main() {
    for path in ["build.rs", "src/kinds.rs", "src/roles.rs", "src/vpa"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let to = std::env::var("OUT_DIR").unwrap();
    vpa::table::make().write(to.as_ref()).unwrap();
}
