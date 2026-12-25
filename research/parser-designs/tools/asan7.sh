#!/bin/bash
# lab7 built with AddressSanitizer on all corpora; sizes of files vary, so ends of lanes fall everywhere
S=/tmp/claude-0/s/869047970030/scratchpad; export ASAN_OPTIONS=detect_leaks=0; B=$S/lab7/target-asan/x86_64-unknown-linux-gnu/release; t=$S/t/asan7; mkdir -p $t
one() { HEAVY_MAX=500 $S/tools/heavy "$@"; }
( ONLY=rdt,v6,v5,v5m one $B/cmp $S/corpus/small $S/corpus/min $S/corpus/js > $t/js.txt 2>&1; ONLY=rdt,v6 EXT=jsx one $B/cmp $S/deep/jsx > $t/deepjsx.txt 2>&1; one $B/fallback $S/corpus/small $S/corpus/js > $t/fall.txt 2>&1 ) &
( ONLY=rdt,v6,v5 EXT=ts one $B/cmp $S/swarm/tsx/corpus/src $S/deep/ts $S/deep/tsx > $t/src.txt 2>&1 ) &
( ONLY=rdt,v6,v5 EXT=ts one $B/cmp $S/swarm/tsx/corpus/tsx $S/swarm/tsx/corpus/dts > $t/tsx.txt 2>&1; ONLY=rdt,v6 one $B/cmp $S/corpus/x > $t/x.txt 2>&1 ) &
wait
for f in $t/*.txt; do echo "$(basename $f): $(grep -c 'ERROR: AddressSanitizer' $f) errors | $(grep -E 'same' $f | tr -s ' ' | tr '\n' ';' | cut -c1-240)"; grep -A12 "ERROR: AddressSanitizer" $f | cut -c1-200 | head -14; done
echo done
