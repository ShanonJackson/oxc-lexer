#!/bin/bash
# Unpacks only the JavaScript files of each tarball into a directory of its own.
S=/tmp/claude-0/s/869047970030/scratchpad; cd $S/unseen/tgz
for f in *.tgz; do
  d=$S/unseen/x/${f%.tgz}; [ -d "$d" ] && continue; mkdir -p "$d"
  tar -xzf "$f" -C "$d" --no-same-owner --no-same-permissions --wildcards '*.js' '*.mjs' '*.cjs' 2>/dev/null
done
find $S/unseen/x -type l | wc -l
