#!/bin/bash
# build lab7, the generator and the mutation fuzzer, run the cases, then `gram` for $1 seconds with seed base $2 and mutants
S=/tmp/claude-0/s/869047970030/scratchpad
cd $S/lab7 && HEAVY_MAX=600 $S/tools/heavy cargo build --release 2>&1 | grep -E "^(error|warning)" -A9 | head -60
(cd $S/gen7 && HEAVY_MAX=600 $S/tools/heavy cargo build --release --offline 2>&1 | grep -E "^error" -A9 | head -60) &
(cd $S/fuzz7 && HEAVY_MAX=600 $S/tools/heavy cargo build --release --offline 2>&1 | grep -E "^error" -A9 | head -60) &
wait
cd $S/gen7; echo "== cases"; $S/tools/heavy ./target/release/cases $S/t/bugs7/cases.txt > $S/t/bugs7/out.txt 2>&1; tail -70 $S/t/bugs7/out.txt
echo "== gram"; i=0; for l in js,jsx ts,tsx dts,jsm; do i=$((i+1)); SHOW=${SHOW:-60} PER=${PER:-2} HEAVY_MAX=$((${1:-60}+120)) $S/tools/heavy ./target/release/gram $l ${1:-60} $((${2:-100}+i)) > $S/t/bugs7/gram.$l.txt 2>&1 & done; wait; grep -av "oxc" $S/t/bugs7/gram.*.txt | grep -aE "^[^:]*:( *[0-9]+ |PANIC|HANG)" | cut -c1-260
echo "== mutants"; NOFALL=1 $S/tools/fuzz7 v6 ${1:-60} ${2:-100}
echo "== done"
