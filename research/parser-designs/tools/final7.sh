#!/bin/bash
# final7.sh <seconds> <seed>: the whole validation of lab7 in one go; every part writes a file of its own to t/final7
S=/tmp/claude-0/s/869047970030/scratchpad; t=$S/t/final7; mkdir -p $t
say() { echo "$(date +%H:%M) $*" >> $t/log.txt; }
echo "start $(date) seconds $1 seed $2 lab7 $(cd $S/lab7; git rev-parse --short HEAD) $(cd $S/lab7; git diff | md5sum | cut -c1-8)" > $t/log.txt
$S/tools/next7d.sh $1 $2 > $t/next7d.txt 2>&1; say next7d
HEAVY_MAX=600 $S/tools/heavy $S/tools/check6 > $t/check6.txt 2>&1; say check6
mkdir -p $S/run/held7/target/release; cp $S/lab7/target/release/cmp $S/run/held7/target/release/; $S/tools/held7.sh; say held7
cd $S/lab7
EXT=ts NOFALL=1 ONLY=v6 DAMAGE=2 HEAVY_MAX=300 $S/tools/heavy ./target/release/group $S/swarm/tsx/corpus/src > $t/group.src.txt 2>&1
EXT=ts NOFALL=1 ONLY=v6 DAMAGE=2 HEAVY_MAX=300 $S/tools/heavy ./target/release/group $S/swarm/tsx/corpus/tsx $S/swarm/tsx/corpus/dts > $t/group.td.txt 2>&1
NOFALL=1 ONLY=v6 DAMAGE=2 HEAVY_MAX=300 $S/tools/heavy ./target/release/group $S/corpus/x $S/corpus/small > $t/group.x.txt 2>&1; say group
echo end >> $t/log.txt
