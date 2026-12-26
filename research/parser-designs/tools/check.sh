#!/bin/bash
# check.sh <seconds> <seed> <file or directory>...: every check of the automaton for JavaScript, JSX and TypeScript. The random ones run for
# <seconds> each; a new seed gives other programs. What each part finds is explained in its own first lines:
#   cases    generator/cases.txt, some 1,200 small programs that once went wrong or nearly did
#   every    all sequences of up to four words from small alphabets, in some 60 places each
#   gram     programs from a grammar: trees and verdicts against recursive descent, and against oxc_parser
#   mutate   mutants of statements from the given files, in five languages; half of the time with pieces of other statements in them
#   cmp      the trees of all given files against recursive descent
#   fallback the lanes that recursive descent writes in the automaton's place against the automaton's own
#   group    several files on one tape, whole and with one of them damaged
# NOFALL=1 keeps recursive descent from standing in, so that "refused" shows what the automaton cannot read by itself.
set -u
[ $# -ge 3 ] || { sed -n 2,12p "$0"; exit 2; }
seconds=$1 seed=$2; shift 2
files=(); for f in "$@"; do files+=("$(realpath "$f")"); done
P=$(realpath "$(dirname "$0")/.."); T=$(mktemp -d); echo "full output in $T"
for c in automaton generator mutator; do (cd "$P/$c" && cargo build --release 2>&1 | grep -E "^error|Finished") || exit 1; done
A=$P/automaton/target/release G=$P/generator/target/release M=$P/mutator/target/release
echo "== cases (eleven are listed on purpose: deep chains of \`infer\`, and where the parsers and oxc_parser do not agree, see Limits in the README)"
"$G/cases" "$P/generator/cases.txt" | tee "$T/cases" | tail -12
echo "== every"
for m in js jsx ts tsx; do MODE=$m "$M/every" v6 4 "$P/mutator/every/contexts.$m" "$P/mutator/every/words.$m" "$seconds" > "$T/every.$m" 2>&1 & done; wait
for m in js jsx ts tsx; do echo "-- $m"; tail -n +5 "$T/every.$m" | cut -c1-200 | head -12; done
echo "== gram"
i=0; for l in js,jsx ts,tsx dts,jsm; do i=$((i+1)); PER=2 "$G/gram" $l "$seconds" $((seed+i)) > "$T/gram.$l" 2>&1 & done; wait
for l in js,jsx ts,tsx dts,jsm; do echo "-- $l"; grep -aE "programs|PANIC|HANG" "$T/gram.$l"; grep -aE "^ *[0-9]+ [a-z]" "$T/gram.$l" | grep -v oxc | cut -c1-200; done
echo "== mutate"
for swap in 0 1; do
  for m in js jsx ts tsx dts; do SWAP=$swap MODE=$m NOFALL=1 "$M/mutate" v6 "$seconds" "$seed" "${files[@]}" > "$T/mutate.$m.$swap" 2>&1 & done; wait
  for m in js jsx ts tsx dts; do echo "-- $m"; grep -aE "mutants|accepted by|PANIC|HANG" "$T/mutate.$m.$swap" | cut -c1-260; done
done
for e in "" jsx ts; do
  echo "== cmp, fallback and group on ${e:-js} files"
  EXT=$e NOFALL=1 ONLY=rdt,v5,v6 SHOW=2 "$A/cmp" "${files[@]}" > "$T/cmp.$e" 2>&1 &
  EXT=$e "$A/fallback" "${files[@]}" > "$T/fallback.$e" 2>&1 &
  EXT=$e NOFALL=1 ONLY=v6 DAMAGE=2 "$A/group" "${files[@]}" > "$T/group.$e" 2>&1 &
  wait
  tail -3 "$T/cmp.$e"; tail -1 "$T/fallback.$e"; tail -4 "$T/group.$e"
done
