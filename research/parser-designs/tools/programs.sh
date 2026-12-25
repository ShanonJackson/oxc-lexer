#!/bin/bash
# programs of the generator for the order of the states: t/programs.txt
S=/tmp/claude-0/s/869047970030/scratchpad; cd $S/gen7
for x in "js,jsm,jsxm 1" "ts,tsx 2" "dts,ts 3"; do set -- $x; NOOXC=1 SIZE=12 DUMP=1 SHOW=0 HEAVY_MAX=100 $S/tools/heavy ./target/release/gram $1 25 $((7000+$2)) > $S/t/programs.$2 2>&1 & done; wait
for i in 1 2 3; do awk '/^[0-9]+ programs, /{exit} {print}' $S/t/programs.$i; done > $S/t/programs.txt
grep -c "^--- " $S/t/programs.txt; ls -la $S/t/programs.txt | cut -c20-60
