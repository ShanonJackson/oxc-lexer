#!/bin/bash
# pgo.sh <name> <parsers> [training files or directories]: a build of the whole lab optimised with a profile of the
# given parsers, in target-<name>. The training run lexes and parses every file once per round, like `project`.
R=${RDMAX:?the folder of this crate}; H=${S:?the folder with corpus/}/tools/heavy
X=${S:?the folder with corpus/}/corpus/x
name=$1; parsers=$2; shift 2
[ $# -eq 0 ] && set -- $X/antd-5.12.8 $X/three-0.160.0 $X/d3-7.8.5 $X/vue-3.4.21
cd $R || exit 1
export HEAVY_MAX=100
prof=$R/prof/$name; mkdir -p $prof
for f in $prof/*.profraw; do [ -e "$f" ] && rm "$f"; done
flags="-C target-cpu=${CPU:-x86-64-v3} $EXTRA"
RUSTFLAGS="$flags -C profile-generate=$prof" $H cargo build --release --target-dir $R/target-gen --bin project 2>&1 | grep -E "^error" -A6
CORE=2 ROUNDS=1 ONLY=$parsers $H $R/target-gen/release/project "$@" | tail -4
P=$(ls -d /root/.rustup/toolchains/1.100.1-*/lib/rustlib/x86_64-unknown-linux-gnu/bin)/llvm-profdata
$P merge -o $prof/merged.profdata $prof/*.profraw || exit 1
RUSTFLAGS="$flags -C profile-use=$prof/merged.profdata $USE" $H cargo build --release --target-dir $R/target-$name 2>&1 | grep -E "^error|Finished" -A6
ls -la $R/target-$name/release/project
