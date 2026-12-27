//! Bit planes: 256 tokens per AVX2 register (512 with AVX-512), bit `t` belongs to token `t` of the block.
//!
//! The conversions between byte lanes and planes, neighbour access, and the two operations that carry
//! information along the token stream: parity prefix (contexts) and addition (runs).
//!
//! `RUSTFLAGS="-C target-cpu=sapphirerapids --cfg wide512"` picks the wide version.
#[path = "planes256.rs"]
pub mod p256;
#[cfg(wide512)]
#[path = "planes512.rs"]
pub mod p512;

#[cfg(not(wide512))]
pub use p256::*;
#[cfg(wide512)]
pub use p512::*;
