#!/bin/bash
# bp.sh <parser> <out> [files...]: branch simulation of one parser; EVERY=<n> samples files.
R=${RDMAX:?the folder of this crate}
p=$1; o=$2; shift 2
export VALGRIND_LIB=$R/tools/bpsim/lib EVERY=${EVERY:-8} HEAVY_MAX=${HEAVY_MAX:-100}
[ $# -eq 0 ] && set -- ${S:?the folder with corpus/}/corpus/x
${S:?the folder with corpus/}/tools/heavy valgrind --tool=bpsim --vex-guest-chase=no --read-inline-info=yes --bp-out=$o ${BPOPT} ${BIN:-$R/target/release/bptrace} $p "$@"
