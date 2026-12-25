#!/bin/bash
# build lab7 and the generator, run the cases, then `gram` on all languages for $1 seconds with seed base $2
S=/tmp/claude-0/s/869047970030/scratchpad
cd $S/lab7 && HEAVY_MAX=600 $S/tools/heavy cargo build --release 2>&1 | grep -E "^(error|warning)" -A9 | head -60
cd $S/gen7 && HEAVY_MAX=600 $S/tools/heavy cargo build --release --offline 2>&1 | grep -E "^error" -A9 | head -60
echo "== cases"; $S/tools/heavy ./target/release/cases $S/t/bugs7/cases.txt > $S/t/bugs7/out.txt 2>&1; tail -70 $S/t/bugs7/out.txt
echo "== gram"; i=0; for l in js,jsx ts,tsx dts,jsm; do i=$((i+1)); SHOW=${SHOW:-60} PER=${PER:-2} $S/tools/heavy ./target/release/gram $l ${1:-60} $((${2:-100}+i)) > $S/t/bugs7/gram.$l.txt 2>&1 & done; wait; head -${LINES:-70} $S/t/bugs7/gram.*.txt | cut -c1-260
