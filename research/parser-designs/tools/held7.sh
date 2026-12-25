#!/bin/bash
# the frozen copy of lab7's `cmp` in run/held7 on everything held out: JavaScript, then the TypeScript downloads
S=/tmp/claude-0/s/869047970030/scratchpad
$S/tools/cmpheld $S/run/held7 rdt,v6 2 > $S/t/held7.js.txt 2>&1
ROOT=$S/swarm/tsx/npm/x EXT=ts $S/tools/cmpheld $S/run/held7 rdt,v6 2 > $S/t/held7.ts.txt 2>&1
echo done >> $S/t/held7.ts.txt
