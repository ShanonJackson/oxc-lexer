//! Generates the tables of both automatons from `src/pda/grammar.txt`. Without optimisation this takes long; `Cargo.toml` asks for it by name.
#![allow(dead_code, non_upper_case_globals)]
#[path = "src/kinds.rs"]
mod kinds;
#[path = "src/roles.rs"]
mod roles;
#[path = "src/pda"]
mod pda {
    pub mod classes;
    pub mod cut;
    pub mod r#gen;
    pub mod made;
}
#[path = "src/jl"]
mod jl {
    pub mod columns;
    pub mod cut;
    pub mod made;
    pub mod table;
}

fn main() {
    for path in ["build.rs", "src/kinds.rs", "src/roles.rs", "src/pda", "src/jl"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let to = std::env::var("OUT_DIR").unwrap();
    let a = pda::made::make();
    pda::made::write(&a, to.as_ref()).unwrap();
    jl::made::write(&a, to.as_ref()).unwrap();
}
