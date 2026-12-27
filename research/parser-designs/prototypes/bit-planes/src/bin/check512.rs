//! Checks the 512-bit plane primitives against naive versions. Does nothing in an AVX2 build.
fn main() {
    #[cfg(wide512)]
    lab::planes::p512::check();
    println!("{} tokens per plane register", lab::planes::WIDE);
}
