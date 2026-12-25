#!/bin/bash
# after a change of the grammar or the classes: number the states anew by how often they are used
S=/tmp/claude-0/s/869047970030/scratchpad
cd $S/lab7 || exit 1
old=$(mktemp -p $S/t); cp src/vpa/order.txt $old
echo 0 > src/vpa/order.txt
HEAVY_MAX=600 $S/tools/heavy cargo build --release > $S/t/order7.build.txt 2>&1 || { grep -E "^error" -A9 $S/t/order7.build.txt | head -60; cp $old src/vpa/order.txt; exit 1; }
HEAVY_MAX=400 $S/tools/heavy ./target/release/order $S/t/order7.new $S/heldout/x -- $S/train/src -- $S/train/tsx -- $S/train/dts -+ $S/lab7/src/vpa/constructs.txt $S/t/programs.txt | tail -25
[ -s $S/t/order7.new ] || { echo "no order"; exit 1; }
cp $S/t/order7.new src/vpa/order.txt
HEAVY_MAX=600 $S/tools/heavy cargo build --release 2>&1 | grep -E "^error" -A9 | head -60
./target/release/grammar 2>&1 | tail -4
