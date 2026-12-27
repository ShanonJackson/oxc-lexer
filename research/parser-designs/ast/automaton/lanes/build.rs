//! Generates the tables of the automaton from the grammar of `joined`, `pda/grammar.txt`.
#![allow(dead_code, non_upper_case_globals)]
#[path = "../../../joined/src/kinds.rs"]
mod kinds;
#[path = "../../../joined/src/roles.rs"]
mod roles;
#[path = "../../../joined/src/pda"]
mod pda {
    pub mod classes;
    pub mod cut;
    pub mod r#gen;
    pub mod made;
}

fn main() {
    for path in ["build.rs", "../../../joined/src/kinds.rs", "../../../joined/src/roles.rs", "../../../joined/src/pda"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let to = std::env::var("OUT_DIR").unwrap();
    pda::made::write(&pda::made::make(), to.as_ref()).unwrap();
}
