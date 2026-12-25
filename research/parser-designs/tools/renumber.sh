#!/bin/bash
# renumber.sh <directory of JavaScript> <directory of TypeScript>...: numbers the automaton's states anew by how often real files use them, which
# puts the rows of the table that belong together next to each other. Needed after every change of automaton/src/vpa/grammar.txt, classes.rs or
# constructs.txt; until then the build stops or the numbers do not fit. Writes automaton/src/vpa/order.txt.
set -u
js=$(realpath "${1:?usage: renumber.sh <JavaScript> <TypeScript>...}"); shift
ts=(); for d in "$@"; do ts+=(-- "$(realpath "$d")"); done
P=$(realpath "$(dirname "$0")/.."); T=$(mktemp -d); order=$P/automaton/src/vpa/order.txt
cd "$P/automaton" || exit 1
cp "$order" "$T/old"
echo 0 > "$order"   # no order: the states keep the numbers they get from the grammar
if cargo build --release --bin order && (cd "$P/generator" && cargo build --release --bin gram); then
  # Programs of the generator name the states of rarer constructs; they come behind those the files use.
  i=0; for l in js,jsm,jsxm ts,tsx dts,ts; do i=$((i+1)); NOOXC=1 SIZE=12 DUMP=1 SHOW=0 "$P/generator/target/release/gram" $l 25 $((7000+i)) > "$T/p$i" & done; wait
  for i in 1 2 3; do awk '/^[0-9]+ programs, /{exit} {print}' "$T/p$i"; done > "$T/programs"
  ./target/release/order "$T/new" "$js" "${ts[@]}" -+ src/vpa/constructs.txt "$T/programs" | tail -25
fi
if [ -s "$T/new" ]; then cp "$T/new" "$order"; else cp "$T/old" "$order"; echo "failed, nothing changed"; exit 1; fi
cargo build --release && ./target/release/grammar | tail -4
