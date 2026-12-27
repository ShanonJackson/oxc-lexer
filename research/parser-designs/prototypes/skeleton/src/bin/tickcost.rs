//! What one `tick()` costs, and how many core cycles an empty timed interval reports.
use lab::clock::{core_per_tsc, pin, tick};
fn main() {
    pin(std::env::var("CORE").ok().and_then(|c| c.parse().ok()).unwrap_or(3));
    let ratio = core_per_tsc();
    let mut v: Vec<u64> = Vec::new();
    for _ in 0..200_000 {
        let a = tick();
        let b = tick();
        v.push(b - a);
    }
    v.sort();
    let q = |p: f64| v[(v.len() as f64 * p) as usize] as f64 * ratio;
    println!("core cycles per tsc tick {ratio:.3}");
    println!("empty interval, core cycles: min {:.0} median {:.0} 90% {:.0} 99% {:.0} 99.9% {:.0}", q(0.0), q(0.5), q(0.9), q(0.99), q(0.999));
    println!("mean {:.0}", v.iter().sum::<u64>() as f64 * ratio / v.len() as f64);
}
