# consume: is the token tape a usable syntax tree?

Status: in progress. Numbers below are only listed once they came from an accepted `tools/perf` run.

## Setup
- Own copy of the lab, crate name kept as `lab`. Extra path dependencies on oxc crates (AST, visitor, parser, semantic, codegen without source maps).
- `oxc_parser` is used only as the untimed oracle and to supply ASTs.

## Log
- Node check (`nodes`): the tree-order walk over the tape finds exactly oxc's nodes (type, byte span, parent) in all 3,920 project
  files, 34 files of js/min/small, and 293 small rare-syntax programs. 13,033,045 nodes in the project, 0.79 a token.
- First timing (ledger, tag consume, fresh AST or tape, 3 rounds): oxc `Visit` 22.8, `VisitJs` 20.8, naive safe tape walk 33.5 cycles/token.
  The naive tape walk loses.
- Defects found in v3 (all accepted with a wrong tape; rd is right): prefix `++`/`--` starting a statement after a line break without `;`
  has link 0 (fixed in my copy); `class A extends class B {} {}`; `new new.target(1)`; `x = () => {}` + newline + `(`/`[`; `extends { … }`.
  Hashbang: the lexer hands it out as token 0; rd refuses, v3 gives it no role.
- **AST from the tape, two complete builders, both exact** (`builds`: ContentEq, plus type, span and parent of every node, on 3,954 files,
  13,033,045 nodes in the project and 3.6 M in the other files; `pure` flags from comments and `Program::comments` not built). `src/build.rs` is recursive, `src/linear.rs` is one forward
  pass: every expression lives in a slot, an operator swaps itself into the slot, links say in O(1) which slot.
  Project corpus, fresh: recursive 36.4-39.7, linear 38.3-39.3 cycles/token (4 runs, ledger). `CloneIn` of oxc's own AST: 63.
  So v3 (11) + builder is about 48-50, against 31-39 for the owner's parser that builds the AST directly. **No gain with the pointer AST.**
- Why (looped runs, `looped`): small file that the predictor has memorised 18-19; the same file 34 times over (memorised, but data as large
  as react-dom) 20-22; react-dom 35-37. So about 18 cycles are plain execution (75-80 instructions a token), 3 cache, 14 mispredictions.
  The linear pass saves calls but needs the same dispatch per token. A branch-free name hash and matching on raw roles changed nothing (< 3%).
- Memory: oxc_parser's arena 37.6 B/token (35.05 B without spare capacity and dead nodes); lean tape 7 B + lexer 9 B; source 5 B.
- **Visits** (`visit:*`, 3 rounds interleaved): `Visit` 28.2, `VisitJs` 24.0, tape in tree order 35.2, tape in token order 21.8 cycles/token.
  Counts per type agree with oxc on 3,954 files (`counts`).
- **Scope analysis** (`src/scope.rs`, checker `scopes`): one resolver, fed from the AST by a visitor or from the tape by a role scan.
  Number of scopes and symbols, and the target of every reference, equal oxc_semantic's on 3,920 project files (412,512 scopes, 694,136
  symbols, 2,804,319 references), 34 loose files and 90 corner cases (hoisting, Annex B, catch, arguments, names of function expressions).
  Project, fresh: AST 41.7, tape 24.3 cycles/token (1.7x). `SemanticBuilder::new()` 98.2, but it does more (node ids, flags, spans,
  redeclarations, labels, writes ids into the AST).
- **Lint** (`src/lint.rs`, checker `lints`): identical findings from tape, visitor and oxc's node table on all files and 29 corner cases.
  Project, fresh, cycles/token (visitor / prebuilt node table / tape): no-debugger 22.8 / 3.6 / 0.22; eqeqeq 23.4 / 5.7 / 0.40;
  no-empty 23.2 / 5.3 / 0.36; no-unused-labels 23.6 / 4.8 / 0.45; no-dupe-keys 20.8 / 7.1 / 3.3; all five 21.5 / 12.7 / 4.1.
  The node table's build (part of oxc_semantic) is not included.
- **Printing** (`src/print.rs`, checker `prints`): both printers give the same bytes on 3,954 files, and those parse to the same AST.
  Project, fresh: AST 26.6, tape 16.6 cycles/token (1.6x). oxc_codegen with `minify` 49.3, but it does more.
  Difference between the formats: oxc's AST drops parentheses around assignment targets, `(a) = 1`; the tape keeps them.
- **Random access** (superseded setup removed; `bin/access` now gives every variant its own data and reads it once before "hot" timing):
  197,427 calls of 980 files, cycles per query, oxc | tape: callee hot 41.5 | 75.3, shuffled 47.3 | 131.9, cold 85.1 | 117.8;
  arguments 56.1 | 104.7, 69.0 | 184.2, 135.1 | 237.7; enclosing function by search 136.5 | 644.2, 338.1 | 954.7, 846.7 | 1720;
  with the function index 135.0 | 131.5, 333.6 | 161.1, 670.8 | 219.3; all three with the index 195.1 | 210.6, 434.5 | 467.4, 1081.9 | 678.3.
- **Typed API** (`src/tree.rs`): checked against oxc on all files: every child in order, type, span, parent (13,033,045 nodes), and the
  node of every token (`node_of`, 11.7 M answers). Complete traversal through typed views 63.2 cycles/token (first version 83): 2.5x `Visit`.
  Five lint rules written only with it: 8.2 cycles/token against 24.0 (visitor), 13.7 (prebuilt node table), 4.0 (direct on the lanes).
- **Packed entries** (role, class, depth, level, link, span in 16 bytes per token): no faster access, 4.1 cycles/token to write. Rejected.
- **Names numbered in the unused link slots**: scope analysis falls from 22.9 to 13.4 (warm), but the numbering pass costs 11.4-12.4
  (15.7 with property names). It moves the cost of hashing, it does not save it, unless several consumers need the numbers.
- **Linearity**: 25 of 27 generated shapes cost the same per token at any size; `if(a)if(a)...` without braces and `new new ...` grow with
  depth, because the tape stores no end for `if` and `new`.
- **Second format.** The lab's newer parser `v4` (commit 4bc6ee0) writes another tape: role, depth, key (depth * 16 + level) and a one-byte
  span per token (distance to the end of what it opens, 0 if more than 12), plus a list of closers of long brackets. My consumers now
  compile for both formats from one source (`SPANS`, `src/v4.rs`). All checkers agree on 3,920 project files, 34 loose files and on all
  308 valid rare-syntax programs (v4 has recursive descent behind it, so nothing is refused).
- Harness now times parsers and consumers of both formats in one binary; shared arena for everything that builds ASTs (separate arenas cost
  the builders 8 cycles/token more, because each one's memory had left the cache).
- **Cold** (all files parsed and kept first): oxc's visitor 41.8 (`VisitJs` 41.4) against 22-28 fresh; tape 33.8-35.9 in tree order, 25.3 in
  token order. Scope AST 68.1 / tape 27.1 (links) 26.1 (spans); print AST 51.1 / tape 17.9, 17.7; oxc_semantic 138.
- **Statement ends in the spans format are exact**: the printer needs none of its cleanup code and gives the same bytes on all files.
- Random access on the spans format is as fast as on links; the direct queries are the fastest of all tape variants.
