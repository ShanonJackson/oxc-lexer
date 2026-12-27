#!/bin/bash
# run.sh <folder of tools/fetch.sh> [every]: instructions and wrong guesses per token of the parse stage, for the best designs with both trees, from Valgrind and
# a model of the branch predictor (`prototypes/descent-variants/tools/bpsim`). Unlike a timing this gives the same numbers on every machine and beside other work.
# Needs valgrind with its development files. Every third file takes about ten minutes with three processes. CARGO_TARGET_DIR and OUT say where to build and where to write.
set -e
here="$(cd "$(dirname "$0")" && pwd)"; input="$(cd "$1" && pwd)"; export EVERY="${2:-3}" RUSTC_BOOTSTRAP=1 target="${CARGO_TARGET_DIR:-$here/target}" out="${OUT:-$here/out}"
bpsim="$here/../../prototypes/descent-variants/tools/bpsim"
[ -e "$bpsim/lib/bpsim-amd64-linux" ] || bash "$bpsim/build.sh"
export VALGRIND_LIB="$bpsim/lib"
for p in ast flat; do (cd "$here/$p" && cargo build --release --target-dir "$target"); done
mkdir -p "$out"
one() {
  valgrind --tool=bpsim --vex-guest-chase=no --read-inline-info=no --bp-out="$out/$2.$3.$5.bp" "$target/release/$1" "$5" "$3" "$4" > "$out/$2.$3.$5.log" 2>&1
}
export -f one
{
  for l in js min; do
    for d in descent descent-ahead threaded automaton inplace-uniform; do echo simast ast $l "$input/js" $d; done
    for d in descent-simd threaded-ts single automaton; do echo simflat flat $l "$input/js" $d; done
  done
  for l in ts tsx dts; do
    for d in descent descent-ahead threaded; do echo simast ast $l "$input/ts" $d; done
    for d in descent-simd-ts threaded-ts automaton; do echo simflat flat $l "$input/ts" $d; done
  done
} | xargs -P 3 -L 1 bash -c 'one "$@"' _
python3 -I "$here/sum.py" "$out"
