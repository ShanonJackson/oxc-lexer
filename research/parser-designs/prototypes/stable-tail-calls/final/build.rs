//! Picks the form that the steps of `tail.rs` get; the first comment of that file says what the forms are.
use std::env;

/// Compiler flags with which a call in the last place does not become a jump. The two sanitizers put code behind the call. With control-flow guard
/// (Windows) LLVM 23.1.5 loses the target of a call through a pointer to an `extern "sysv64"` function.
const OBSTACLES: [&str; 5] = ["opt-level=0", "no-prepopulate-passes", "sanitizer=thread", "sanitizer=memory", "control-flow-guard"];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=STEPS");
    println!("cargo:rustc-check-cfg=cfg(steps, values(\"jump\", \"asm\", \"return\"))");
    let is = |name: &str, values: &[&str]| values.contains(&env::var(name).unwrap().as_str());
    // LLVM has to optimise, and nobody has looked at other processors.
    let known = !is("OPT_LEVEL", &["0"]) && is("CARGO_CFG_TARGET_ARCH", &["x86_64", "aarch64"]);
    let flags = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap();
    let jumps = known && !OBSTACLES.iter().any(|o| flags.contains(o));
    let steps = env::var("STEPS").unwrap_or(if jumps { "jump" } else { "return" }.into());
    println!("cargo:rustc-cfg=steps=\"{steps}\"");
}
