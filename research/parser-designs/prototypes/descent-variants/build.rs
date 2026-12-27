fn main() {
    // `rp` keeps the addresses of its steps in four bytes.
    println!("cargo:rustc-link-arg-bins=-no-pie");
    println!("cargo:rerun-if-changed=build.rs");
}
