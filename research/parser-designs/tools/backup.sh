#!/bin/bash
# Copies the current state of the prototype, its tools and the reports into the repository (own workspace, nothing of
# oxc's own touched). Committing is left to the caller.
S=/tmp/claude-0/s/869047970030/scratchpad; R=/home/user/oxc-lexer/research/parser-designs
mkdir -p $R/lab $R/lab-ts $R/fuzz $R/tools $R/reports
for d in lab lab-ts fuzz tools; do
  # What the last copy left is removed file by file, only below the folder this script fills.
  (cd $R/$d && find . -type f -delete)
  tar -C $S/$d --exclude ./target --exclude ./.git --exclude ./old --exclude ./unused -cf - . | tar -C $R/$d -xf -
done
sed -i 's#path = "/home/user/oxc-lexer/crates/#path = "../../../crates/#' $R/lab/Cargo.toml $R/lab-ts/Cargo.toml $R/fuzz/Cargo.toml
for d in $S/swarm/*/; do n=$(basename $d); [ -f $d/REPORT.md ] && cp $d/REPORT.md $R/reports/$n.md; done
[ -f $S/swarm/BRIEF.md ] && cp $S/swarm/BRIEF.md $R/reports/BRIEF.md
[ -f $S/swarm/NOTES.md ] && cp $S/swarm/NOTES.md $R/reports/NOTES.md
du -sh $R
