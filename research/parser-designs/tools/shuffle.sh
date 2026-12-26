#!/bin/bash
# shuffle.sh <seed>...: the benchmark with its functions in another random order for every seed, as bench/target/bench.s<seed>. Where a function lies
# in memory moves its speed by up to 5 %, so a difference counts only if it shows in several of these builds. Linux, needs lld.
set -eu
cd "$(dirname "$0")/../bench"
for s in "${@:?usage: shuffle.sh <seed>...}"; do
  RUSTC_BOOTSTRAP=1 cargo rustc --release --features unstable --bin bench -- -C link-arg=-fuse-ld=lld -C "link-arg=-Wl,--shuffle-sections=.text*=$s"
  cp target/release/bench "target/bench.s$s"
done
