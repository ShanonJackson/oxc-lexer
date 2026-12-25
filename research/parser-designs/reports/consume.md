# consume: is the token tape a usable syntax tree?

Status: in progress. Numbers below are only listed once they came from an accepted `tools/perf` run.

## Setup
- Own copy of the lab, crate name kept as `lab`. Extra path dependencies on oxc crates (AST, visitor, parser, semantic, codegen without source maps).
- `oxc_parser` is used only as the untimed oracle and to supply ASTs.

## Log
- Node check (`nodes`): the tree-order walk over the tape finds exactly oxc's nodes (type, byte span, parent) in all 3,920 project
  files, 34 files of js/min/small, and 286 small rare-syntax programs. 12.85 M nodes, 0.79 a token.
- First timing (ledger, tag consume, fresh AST or tape, 3 rounds): oxc `Visit` 22.8, `VisitJs` 20.8, naive safe tape walk 33.5 cycles/token.
  The naive tape walk loses.
- Defects found in v3 (all accepted with a wrong tape; rd is right): prefix `++`/`--` starting a statement after a line break without `;`
  has link 0 (fixed in my copy); `class A extends class B {} {}`; `new new.target(1)`; `x = () => {}` + newline + `(`/`[`; `extends { … }`.
  Hashbang: the lexer hands it out as token 0; rd refuses, v3 gives it no role.
- **AST from the tape, two complete builders, both exact** (`builds`: ContentEq, plus type, span and parent of every node, on 3,954 files,
  16.6 M nodes; `pure` flags from comments and `Program::comments` not built). `src/build.rs` is recursive, `src/linear.rs` is one forward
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
- **Random access** (`src/access.rs`, `bin/access`): 809,139 calls, same answers. Project, cycles per query (oxc / tape):
  callee 76 / 104 in source order, 92 / 142 shuffled over all files; arguments 95 / 111 and 132 / 216; enclosing function by backward
  search 279 / 830 and 1042 / 2725. **The tape loses here.** With an index of all functions (`src/index.rs`, 0.17 B/token,
  0.9 cycles/token to build) the enclosing function costs 133 and 366: 2.2-3.1x faster than oxc's walk over parents.
  oxc's AST has no parents without the node table of oxc_semantic.
