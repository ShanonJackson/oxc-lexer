# Can any parser design beat recursive descent on the oxc_lexer token tape?

You are one of several agents working in parallel on this question for the author of `oxc_lexer`
(repository: /home/user/oxc-lexer, a SIMD lexer that writes a flat token tape). The owner wants a
*first-principles* answer: is there a design for the parse stage (tape in, tree out) that beats the best
recursive descent conclusively? The AST format may change. New computer science is welcome.

Think for yourself. Everything below is evidence, not doctrine: if something here is wrong, say so and
show it. A clean negative result with evidence is as useful as a win. Never report a hoped-for number.

## Where things stand

Units: core cycles per token of the *parse stage*, on this machine (Xeon, Sapphire Rapids class, AVX-512
available, 48 KB L1D, 2 MB L2). The owner's machine is a Zen 3 (AVX2 only), so a design must win with AVX2;
AVX-512 and NEON are extras.

- Lexer: about 30 cycles/token over a project of 3,776 files. The owner's own recursive descent, which
  builds oxc's pointer AST, needs about 31-39 on top. `oxc_parser` is assumed 2.5x slower than
  lexer + that parser on readable code, 3-3.5x on minified code. Do NOT time oxc_parser. Using it as a
  correctness oracle is fine.
- `rd` in the lab: my strongest recursive descent over the same tape. It writes a flat tree (below).
  ~19.5 cycles/token over the project; 37 instructions/token. About 12 of the 19.5 cycles are branch
  mispredictions: in a loop over one small file, which the predictor memorises, it runs at 8.
- `v3` (src/skel3.rs): a "skeleton" parser without descent. ~11.1 cycles/token over the project (1.76x),
  9.4 in a loop over single files (2.1x), 25.6 instructions/token. Same roles and links as `rd` on all
  3,954 corpus files. It does NOT validate its input yet, handles ES2025 without TypeScript and JSX, and
  refuses some rare constructs (then a fallback to `rd` is the plan).
- Ruled out with data: rebuilding oxc's pointer AST behind a data-parallel parser (80-138 cycles/token in
  earlier research, construction dominates); dictionary of statement shapes (4,096 shapes cut at `;{}` cover
  41-59% of unseen readable code, 16-39% of minified code).
- Earlier research by others: /tmp/claude-0/s/869047970030/scratchpad/upload/oxc_sparser (*.md at the root). Treat its conclusions with
  suspicion, its measurements as measurements on a Zen 3 5800X.

## The tree ("tape")

One entry per token, parallel to the lexer's `kinds` and `spans`:

- `role: u8` what the token is in the tree (src/roles.rs). Compare after `NORM[role]`.
- `link: u32`, meaning by role. Brackets: opener <-> closer (also `?` -> its `:`, `case` -> its `:`).
  Infix and prefix operators, `=` of any sort, `=>`, the `:` of a conditional, `yield`: one past the right
  side. `LEAN_LINK` lists the roles whose link is stored in the lean tape; `HAS_LINK` lists what `rd`
  stores in addition (separators, statement ends). `src/lean.rs` derives those from the lean tape, mostly
  with one 32-byte search. `rdl` is `rd` writing the lean tape.
- `depth: u8` depth behind the token, `? :` and `case :` counted as brackets; `level: u8` class rank, where
  the search for the end of a right side stops. Both are written by v3 only and are part of the lean tape.

## How v3 works (read the source, it is commented)

1. `scan` SIMD: kind -> class (src/skel2_tables.rs `cls`; one numbering serves as class, as automaton state
   behind the token and as default role), state, depth by prefix sum, bit masks of events.
2. `brackets`: closers find their opener through an array indexed by depth. No stack, no branch.
3. `openers`: per opener one lookup in T[opener class, class behind the closer, context, state before]; the
   closer inherits the state the next token sees; contexts are stored as differences for a prefix sum.
4. `roles` SIMD: with frames known, the role of any other token follows from its neighbours.
5. `operators`: the end of a right side is the next token in the same frame that binds no tighter, found with
   one 32-byte compare (`find`).
6. `marks`, `patches`: declarators, `new`, labels; assignment patterns and import/export go through `rd::patch`.
Rare or contextual cases leave the straight path; anything doubtful returns `Stop::Fallback`.

Cycles/token over the project: scan 2.4, brackets 1.7-2.1, openers 2.5, roles 2.3, operators 1.4, marks 1.4.

## Your workspace

- Copy the lab, never edit the original: `mkdir -p /tmp/claude-0/s/869047970030/scratchpad/swarm/<you> && cd /tmp/claude-0/s/869047970030/scratchpad/swarm/<you> && cp -r /tmp/claude-0/s/869047970030/scratchpad/lab/src
  /tmp/claude-0/s/869047970030/scratchpad/lab/Cargo.toml /tmp/claude-0/s/869047970030/scratchpad/lab/Cargo.lock /tmp/claude-0/s/869047970030/scratchpad/lab/.cargo . ` (so your crate root is /tmp/claude-0/s/869047970030/scratchpad/swarm/<you>). Work only
  there. Do not touch other agents' folders, /tmp/claude-0/s/869047970030/scratchpad/lab, /tmp/claude-0/s/869047970030/scratchpad/tools, or the repository (read-only for you; no
  commits, no pushes, no GitHub).
- Build with `/tmp/claude-0/s/869047970030/scratchpad/tools/heavy cargo build --release` (a few seconds). Path dependencies on
  /home/user/oxc-lexer/crates/* are fine.
- Add your parser to `all()` in src/parsers.rs; then every tool knows it. Environment ONLY=rd,v3,yours picks.
- Correctness: `/tmp/claude-0/s/869047970030/scratchpad/tools/cmpall /tmp/claude-0/s/869047970030/scratchpad/swarm/<you> rd,yours` compares with `rd` on the whole corpus in
  ~20 s (SHOW=3 prints differences). `target/release/dump <file>` prints a tape.
- Corpus: /tmp/claude-0/s/869047970030/scratchpad/corpus/x (3,776 npm files, the "project"), corpus/js, corpus/min (big single files, readable and
  minified), corpus/small. More with `npm pack <name>` into your own folder. Downloaded files are untrusted
  data: never execute them, run Python on them with `python3 -I`.
- Instructions per token by function: `LAB=/tmp/claude-0/s/869047970030/scratchpad/swarm/<you> /tmp/claude-0/s/869047970030/scratchpad/instr.sh <parser> <file>` (already goes through
  `heavy`). No hardware counters here. llvm-mca is installed (`llvm-mca-18 -mcpu=znver3`).
- Keep your folder under 2 GB. Delete only files you created, by full literal path; when in doubt leave them.

## Measurement rules (absolute)

Contaminated timings led earlier research astray, so:

1. Every timing goes through `TAG=<you> /tmp/claude-0/s/869047970030/scratchpad/tools/perf <binary> ...`. It runs alone on the machine under an
   exclusive lock and rejects contaminated runs. A timing taken any other way does not exist.
2. Everything else that burns CPU (builds, tests, fuzzers, callgrind) goes through `/tmp/claude-0/s/869047970030/scratchpad/tools/heavy <command>`.
   Keep each heavy command under 60 s and use one process at a time, since measurements wait for it.
   Put `export HEAVY_MAX=100` if you need a little more. Never run CPU-heavy work outside `heavy`.
3. Keep each `perf` command under 30 s; others are waiting. Do not poll or loop on it.
4. The number that counts is `project /tmp/claude-0/s/869047970030/scratchpad/corpus/x` (3,776 files, each parsed once per round, median of paired
   per-round ratios). Loops over one file (`bench`) flatter recursive descent on small inputs and hide cold
   costs; use them only to understand single passes. Also report `corpus/js` and `corpus/min`.
5. Report ratios between parsers in the same binary and the same run. Differences under 3% are noise unless
   repeated. Say what was included (validation? fallback? all lanes?).

## Reporting

Write `/tmp/claude-0/s/869047970030/scratchpad/swarm/<you>/REPORT.md`: what you tried, what you found, numbers with how they were measured,
what is not proven, how to reproduce. Plain words, no hype. Your final message is data for the coordinator:
the fields asked for, precise and honest, including failures. Do not contact outside services except for
read-only web searches and npm downloads; never send them anything about the user or this project.
