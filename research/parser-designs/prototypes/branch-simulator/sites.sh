#!/bin/bash
# sites.sh <binary> <trace> <branch table> <tokens>: the most mispredicted branches with their source lines
n=$(($(stat -c %s $2)/4))
./predict $2 $3 0 > p.$$.txt
head -2 p.$$.txt | tail -1
grep ^site p.$$.txt | while read _ off _ cnt _ miss _ taken; do
  loc=$(addr2line -i -f -C -e $1 0x$off | paste - - | awk '{print $NF}' | sed 's#.*/##' | tr '\n' ' ' | cut -c1-110)
  fn=$(addr2line -i -f -C -e $1 0x$off | paste - - | tail -1 | awk '{print $1}' | sed 's/.*:://')
  printf '%7d missed of %7d (taken %4.0f%%) %6.2f per 1000 tokens  %-14s %s\n' $miss $cnt $(echo "100*$taken/$cnt" | bc -l) $(echo "1000*$miss/$4" | bc -l) "$fn" "$loc"
done
