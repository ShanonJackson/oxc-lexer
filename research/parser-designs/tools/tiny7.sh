#!/bin/bash
# tiny7.sh <seconds> <seed>: chunks of a few hundred tokens instead of 33,280, so that cuts and seams fall everywhere
S=/tmp/claude-0/s/869047970030/scratchpad
cd $S/fuzz7 && HEAVY_MAX=900 $S/tools/heavy cargo build --release --offline --features tiny --target-dir $S/fuzz7/target-tiny 2>&1 | grep -E "^error" -A9 | head -40
cd $S/gen7; i=0
for l in js,jsx ts,tsx dts,jsm; do i=$((i+1)); SIZE=400 MUT=20 SHOW=60 PER=2 HEAVY_MAX=$(($1+200)) $S/tools/heavy ./target-tiny/release/gram $l $1 $(($2+i)) > $S/t/bugs7/tiny.$l.txt 2>&1 & done; wait
for l in js,jsx ts,tsx dts,jsm; do head -1 $S/t/bugs7/tiny.$l.txt; grep -av "oxc" $S/t/bugs7/tiny.$l.txt | grep -aE "^( *[0-9]+ [a-z]|PANIC|HANG)" | cut -c1-260; done
BIN=$S/fuzz7/target-tiny/release/mutate OUT=$S/t/fuzz7tiny NOFALL=1 $S/tools/fuzz7 v6 $1 $2 | grep -E "^#|^accepted|^ +[0-9]|HANG|PANIC"
echo "== done"
