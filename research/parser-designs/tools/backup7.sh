#!/bin/bash
# Copies the all-language engine, its generator and mutator, the tools and the reports into the repository. Nothing of
# oxc's own is touched, committing is left to the caller.
S=/tmp/claude-0/s/869047970030/scratchpad; R=/home/user/oxc-lexer/research/parser-designs
put() { # <from> <to>
  mkdir -p "$R/$2"
  (cd "$R/$2" && find . -type f -delete)
  tar -C "$S/$1" --exclude './target*' --exclude ./.git --exclude ./old --exclude ./unused --exclude ./attic -cf - . | tar -C "$R/$2" -xf -
}
put lab7 engine; put gen7 generator; put fuzz7 mutator; put tools tools
sed -i 's#path = "/home/user/oxc-lexer/crates/#path = "../../../crates/#; s#path = "../lab7"#path = "../engine"#' $R/engine/Cargo.toml $R/generator/Cargo.toml $R/mutator/Cargo.toml
for d in $S/swarm/*/; do n=$(basename $d); [ -f $d/REPORT.md ] && cp $d/REPORT.md $R/reports/$n.md; done
cp $S/t/bugs7/cases.txt $R/generator/cases.txt
du -sh $R/*
