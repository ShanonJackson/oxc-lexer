use std::{env, fs, path::Path};

/// Which form the steps of `tail.rs` get; its first comment says what the forms are.
fn steps() -> String {
    println!("cargo:rustc-check-cfg=cfg(steps, values(\"jump\", \"asm\", \"return\"))");
    println!("cargo:rerun-if-env-changed=STEPS");
    if let Ok(steps) = env::var("STEPS") {
        return steps;
    }
    // Calls in the last place become jumps only when LLVM optimises. Nobody has looked at other processors.
    let optimised = env::var("OPT_LEVEL").unwrap() != "0";
    let known = matches!(&*env::var("CARGO_CFG_TARGET_ARCH").unwrap(), "x86_64" | "aarch64");
    if optimised && known { "jump" } else { "return" }.into()
}

fn main() {
    println!("cargo:rustc-cfg=steps=\"{}\"", steps());

    // Only for the measurements here: all three forms in one binary.
    println!("cargo:rerun-if-changed=final/src/tail.rs");
    // An included file can have neither comments nor attributes for the module it is in.
    let source = fs::read_to_string("final/src/tail.rs").unwrap().replace("//!", "//").replace("#![allow(", "// #![allow(");
    for form in ["jump", "asm", "return"] {
        let mut s = source.clone();
        for (condition, holds) in [
            ("steps = \"jump\"", form == "jump"),
            ("steps = \"asm\"", form == "asm"),
            ("not(any(all(), any()))", form == "return"),
            ("not(any(any(), all()))", form == "return"),
            ("not(any(any(), any()))", form == "return"),
        ] {
            s = s.replace(condition, if holds { "all()" } else { "any()" });
        }
        fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join(format!("tail_{form}.rs")), s).unwrap();
    }

    // The text of `mod neon` with a model of its instructions, see `neon_model.rs`.
    let mut s = fs::read_to_string(Path::new(&env::var("OUT_DIR").unwrap()).join("tail_jump.rs")).unwrap();
    for (a, b) in [
        ("#[cfg(all(target_arch = \"aarch64\", target_feature = \"neon\"))]\nmod neon {\n    use core::arch::aarch64::*;", "mod neon {\n    use crate::neon_model::*;"),
        ("vector_first_pass!(\"neon\")", "vector_first_pass!(\"sse2\")"),
        ("operations! { \"neon\";", "operations! { \"sse2\";"),
        ("        #[cfg(target_arch = \"x86_64\")]\n        {\n            if widest >= 32", "        #[cfg(any())]\n        {\n            if widest >= 32"),
        ("        #[cfg(all(target_arch = \"aarch64\", target_feature = \"neon\"))]\n        if widest >= 16 {", "        if widest >= 16 {"),
    ] {
        assert_eq!(s.matches(a).count(), 1, "{a}");
        s = s.replace(a, b);
    }
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("tail_neon.rs"), s).unwrap();

    // `ra` keeps the addresses of its steps in four bytes.
    println!("cargo:rustc-link-arg-bins=-no-pie");
    println!("cargo:rerun-if-changed=build.rs");
}
