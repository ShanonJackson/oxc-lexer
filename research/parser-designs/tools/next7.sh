#!/bin/bash
# After the order of states: build lab7 with it, run check6, build the generator, run the cases.
S=/tmp/claude-0/s/869047970030/scratchpad
while pgrep -f "release/order $S/t/order7.all" > /dev/null; do sleep 1; done
head -c 100 $S/t/order7.all; echo
cp $S/t/order7.all $S/lab7/src/vpa/order.txt
cd $S/lab7 && HEAVY_MAX=600 $S/tools/heavy cargo build --release 2>&1 | grep -E "^(error|warning: unused)" -A9 | head -40
cd $S/gen7 && HEAVY_MAX=600 $S/tools/heavy cargo build --release --offline 2>&1 | grep -E "^(error|warning: unused)" -A9 | head -60
echo "== cases"; $S/tools/heavy ./target/release/cases $S/t/bugs7/cases.txt > $S/t/bugs7/out.txt 2>&1; tail -60 $S/t/bugs7/out.txt
echo "== check6"; HEAVY_MAX=400 $S/tools/heavy $S/tools/check6
