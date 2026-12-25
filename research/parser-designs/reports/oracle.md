# Is the tree that `rd` writes really the JavaScript syntax tree?

Agent "oracle". Folder: /tmp/claude-0/s/869047970030/scratchpad/swarm/oracle (all paths below are relative to it).

## Answer

**On real code: yes, also for the original `rd`.** On all 3,954 corpus files (21.0 M tokens) and on 27,563 further files
from 165 npm packages that are not in the corpus (82.5 M tokens), role and link of every token are what the AST of
`oxc_parser` implies. Measurements against `rd` on the corpus were made against a correct tree.

**On code the corpus does not contain: no.** The original `rd` accepted 99 of my 111 minimal reproductions although they
are syntax errors, refused 7 valid ones and built 5 wrong trees (`lists/rd.jsonl`; 32 kinds of mistakes). Of the 680
files with grammar violations in test262-parser-tests it accepted 140. It also needed time that doubles with every level
of nested default values. Whoever used it as the reference for generated or damaged code got wrong answers from it.

**The corrected `src/rd.rs`** has no known mistake left: test262-parser-tests, 57 million mutants of the original kind and
54 million on the final version (42 of them after the last change) show no wrong tree, no refused valid program and no
accepted grammar violation. It costs about 1 % of `rd`'s speed (1.012 +- 0.006 on corpus/x, averaged over 20 code layouts).

**The tape is complete.** `src/reader.rs` rebuilds the nodes of oxc's AST (type, first and last token) from roles, links
and token kinds alone, without looking at the text, at line breaks or at precedence: all 16,506,717 nodes of the corpus and
all 65,396,234 of the other packages come back, from `rd`'s tape and also from the lean tapes of `v3` (corpus) and `v4`.
