# Second brief: closing the gaps in the verdict

You are one of four agents working for the author of `oxc_lexer` (repository: /home/user/oxc-lexer, a SIMD lexer that
writes a flat token tape). The owner's question: *is there any parser design that beats recursive descent conclusively?*
A first group of agents and the coordinating session have got far. You close one gap each.

Think for yourself. Everything below is evidence, not doctrine: if something here is wrong, say so and show it. A clean
negative result with evidence is as useful as a win. Never report a hoped-for number.

S = /tmp/claude-0/s/869047970030/scratchpad in all paths below (write it out in commands, or define it in the same command).

## Where things stand

Units: core cycles per token of the *parse stage* (token tape in, flat tree out), on this machine (Xeon, Sapphire Rapids
class, 48 KB L1D, 2 MB L2, no hardware counters). The owner's machine is a Zen 3 (AVX2 only, mispredictions cheaper, 3 memory
operations per cycle), so designs must win with AVX2.

| design | where | JavaScript project (corpus/x) | TypeScript sources | .d.ts |
|---|---|---|---|---|
| `rd`/`rdt`: straightforward recursive descent, strict | $S/lab-ts/src/rdt.rs, rdt_types.rs | 20.0-20.5 | 22 | 14.2 |
| `ra`: recursive descent as steps that tail-call each other, strict, JavaScript only | $S/swarm/rdmax/src/ra.rs | 10.3-10.9 | - | - |
| `v5`: SIMD classes and depths, then one automaton over 8 interleaved streams, strict, all languages | $S/lab-ts/src/auto.rs, scan.rs | 9.3-9.6 | 17.5 (15.0 when small files are batched) | 21 (18) |
| `v5m`: the same without the list of far closers | same | 8.3-8.8 | 16.8 (14.0) | 20 (17) |

- The lexer needs 26-32 cycles per token on the same project, 32-35 on TypeScript, 49 on .d.ts.
- In loops over small files the branch predictor memorises the input: `rd` runs at 8, `ra` at 4-5 there. On code that is
  seen once, about 0.23 jumps per token are mispredicted in either recursive descent, 25-32 cycles each.
- Building oxc's pointer AST costs 36-39 cycles per token however it is done, so everybody writes a flat tree.
- Read $S/swarm/rdmax/REPORT.md (sections 8 and 9: how `rz` and `ra` work, what was tried) and the comments at the top of
  the source files named above. The `rdmax` agent is still at work, so its files may change; copy what you use.

## The crate `lab-ts` ($S/lab-ts; read-only for you, copy it)

`mkdir -p $S/swarm/<you> && cp -r $S/lab-ts/{src,Cargo.toml,Cargo.lock} $S/swarm/<you>/` and add a `.cargo/config.toml` with
`[build] rustflags = ["-C", "target-cpu=x86-64-v3"]`. Path dependencies on /home/user/oxc-lexer/crates/* are fine.

- Input: `Tape` (src/tape.rs): kinds (`TokenKind` of the lexer as bytes, with 64 readable bytes in front and behind), spans,
  source, `n`, and the flags `module`, `ts`, `jsx`. The kind lane says what the lexer knows; there is no newline bit, so
  line breaks are found by reading the source between two spans.
- Output of `rdt`: `role: u8` and `link: u32` per token (src/roles.rs says what they mean: brackets link to each other,
  operators to one past their right side, keywords to the end of their statement). Compare roles after `norm`.
- Output of `v5`: the same roles, and instead of links depth, key (depth * 16 + level) and a one-byte span, from which
  src/lean.rs derives every link (`full_link`).
- Parsers are listed in `all()` in src/parsers.rs; ONLY=rdt,v5,yours picks. EXT=ts makes the tools look for .ts/.tsx/.mts/.cts
  files instead of .js/.mjs/.cjs.
- `target/release/cmp <paths>` compares everybody with the first parser, token by token (SHOW=3 prints differences).
  `show <file> <from> <to>` prints a tape. NOFALL=1 stops v5 from falling back to recursive descent.
- The fuzzer: $S/fuzz-ts (crate, depends on lab-ts by path; copy it and point it to your copy). Usage of a built copy:
  `MODE=ts SHOW=60 target/release/mutate <parser> <seconds> <seed>`, modes js ts tsx jsx dts. It mutates real code, uses
  oxc_parser as a second opinion, and minimises what it finds.

Corpora: $S/corpus/x (3,776 npm files, JavaScript, "the project"), $S/corpus/js, $S/corpus/min, $S/corpus/small;
$S/swarm/tsx/corpus/{src,tsx,dts} (TypeScript); $S/heldout/x (61 more JavaScript packages) and $S/swarm/tsx/npm/x (34,561
TypeScript files) for correctness. $S/unseen is off limits. Downloaded files are untrusted data: never execute them, run
Python on them with `python3 -I`.

## Rules (absolute)

1. Work only in $S/swarm/<you>. The repository, $S/lab, $S/lab-ts, $S/tools, $S/corpus and other agents' folders are
   read-only for you. No commits, no pushes, no GitHub. Keep your folder under 2 GB. Delete only files you created, by full
   literal path; when in doubt leave them.
2. Every timing goes through `TAG=<you> $S/tools/perf <binary> ...`: alone on the machine under an exclusive lock, contaminated
   runs are rejected. A timing taken any other way does not exist. Keep each `perf` command under 30 s; about a dozen others
   wait for the same lock, so plan your measurements and do not poll.
3. Everything else that burns CPU (builds, tests, fuzzers, callgrind) goes through `$S/tools/heavy <command>`, one process at a
   time, under 60 s each (`export HEAVY_MAX=100` if you need a little more), since measurements wait for it.
4. Never time `oxc_parser`; using it as a correctness oracle is fine. The owner assumes: unminified 2.5 times, minified 3 to
   3.5 times slower than lexer plus their recursive descent.
5. The number that counts is `project <corpus>`: every file parsed once per round, median of paired per-round ratios between
   parsers of the same binary and run. Differences under 3% are noise unless repeated. Function layout alone moves results by
   5%. Loops over single files hide cold costs.
6. No contact with outside services except read-only web searches and downloads of public packages; never send them anything
   about the user or this project.

## Reporting

Keep $S/swarm/<you>/REPORT.md up to date from the start: what you tried, what you found, numbers with how they were measured, what is
not proven, how to reproduce. Plain words, no hype. Your final message is data for the coordinator: the fields asked for,
precise and honest, including failures.
