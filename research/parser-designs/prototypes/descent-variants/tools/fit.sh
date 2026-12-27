#!/bin/bash
# fit.sh <parsers,comma> <out> [files]: simulated branch counts and measured cycles per file, for a cost model.
R=${RDMAX:?the folder of this crate}; S=${S:?the folder with corpus/}
ps=$1; out=$2; shift 2; [ $# -eq 0 ] && set -- $S/corpus/js/*
: > $out
for f in "$@"; do
  TAG=rdmax ROUNDS=9 ONLY=$ps $S/tools/perf $R/target/release/project $f 2>&1 | awk -v f=$(basename $f) '$1 ~ /^(rd|rdl|v3|r[a-z0-9]+)$/ && NF>=5 {print "time", f, $1, $2, $3}' >> $out
  for p in ${ps//,/ }; do
    EVERY=1 $R/tools/bp.sh $p $R/bp/fit.tmp $f > /dev/null 2>&1
    python3 -I $R/tools/bpsum.py $R/bp/fit.tmp 0 | awk -v f=$(basename $f) -v p=$p 'NR==1{i=$4} /per token/{print "sim", f, p, i, $4, $6, $9, $11}' >> $out
  done
done
