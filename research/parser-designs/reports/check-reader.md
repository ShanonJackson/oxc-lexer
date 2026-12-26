# reader: the README read as its owner will read it

Version under review: clone at f7fd3c0f, package `research/parser-designs` (P). Timings only from `$S/tools/perf` (tag `verify-reader`) or from the raw
files of the final series (`$S/t/series`). S = $S, R = $S/verify/reader. Everything else ran through `$S/tools/heavy`.
Line numbers are those of P/README.md unless a file is named.

## In short

The numbers of the main table are what the raw files say, and the trees are right: nothing I tried gave a wrong tree. The explanations around the numbers are
weaker than the numbers. Worst: the package does not link on Windows, where its owner works; it is x86-64 only, while the page says the lexer needs AVX2 anyway (it
has NEON, wasm and scalar versions); the baseline is not "the best conventional recursive descent parser", the reports have one 1.36 to 1.41 times as fast; and the
"whole trick" (eight places at once) is worth 1.1x to 1.35x, while the table without any interleaving is already 1.6x (`automaton`) and 2.3x (`joined`).

## Hands-on

* **A consumer of the tree** from the documentation: every function with its parameters and the end of its body, 25 lines on `read::Ast` (R/keep/fns.rs).
  Compared with oxc_parser's AST: 3,920 JavaScript files, 175,869 functions, all the same; 13,331 TypeScript files, 84,948 functions, all the same. The JavaScript part
  was right at the first try. Stuck: no example of the way from a file to a tree (taken from bench/src/designs.rs); `role`, `frame`, `find` sit in the trait `Nodes`
  in lean.rs, which read.rs does not mention; 181 roles without a word of explanation; for TypeScript PARAMS also marks signatures inside of types.
  The same on `joined` (R/keep/fnj.rs): another view type, another `Nodes`, other numbers for the roles, a renumbered tape, 17 lines changed; 3,920 files the same.
* **A small change of the grammar** (a function declaration as the body of `for`): one word in automaton/src/vpa/grammar.txt:86 (`Stmt` -> `Sub`), one line in
  automaton/src/rdt.rs:1008, then tools/renumber.sh (85 s). Works: the new programs get oxc_parser's tree, cases.txt is unchanged, 17,251 files the same. Stuck: nothing says that
  the rule has to be changed twice, that renumber.sh exists (neither README nor grammar.txt name it), or what happens without it: the build passes and
  452 JavaScript and 1,584 TypeScript files silently go to recursive descent (change with one new bracket).
* `tools/check.sh 3 1 lodash zod` runs through (3 min 48 s, most of it building): nothing refused more, nothing accepted more, no other tree.

## My timings

`STREAMS=<n>` (R/bench.0338 `--rounds 5 --only descent,threaded-ts,automaton,joined $S/t/fetched/js`, the first four runs with `single` in the place of
`threaded-ts`; tag verify-reader, 05:32 to 05:50 UTC; the ledger does not record the variable). Times recursive descent:

| places at once | 1 | 2 | 4 | 8 |
|---|---|---|---|---|
| `joined`, JavaScript | 2.34 2.31 2.28 | 2.42 | 2.57 | 2.54 2.60 2.70 |
| `joined`, minified | 2.32 2.43 2.48 | 2.73 | 3.11 | 3.07 3.24 3.21 |
| `automaton`, JavaScript | 1.61 1.63 1.60 | 1.82 | 2.03 | 2.08 2.20 2.16 |
| `automaton`, minified | 1.59 1.67 1.70 | 1.93 | 2.28 | 2.34 2.45 2.46 |
| `automaton`, TypeScript | 1.15 | | | 1.29 |

Start (R/keep/startup.rs, three runs): first `Engine::default()` 738/757/758 ms, first `Jl::default()` 342/345/357 ms, every further engine 7 ms and 42 MB (automaton),
9 ms and 48 MB (joined) of resident memory.

## Findings, worst first

 1. **`bench` does not link on Windows** (joined/src/pda/auto.rs:115, `madvise` without cfg), `generator` does not compile there (generator/src/check.rs:72,
    `std::os::unix`). Tried: `cargo +stable build --target x86_64-pc-windows-gnu` in bench ends with "undefined reference to `madvise'". START_HERE.md:18: the owner measures on Windows. (Fixed for `joined` in $S/pkg.)
 2. **175 "AVX2 and BMI2. The lexer needs them anyway."** crates/oxc_lexer/README.md: AVX2, Neon, SIMD128, scalar elsewhere. automaton, joined, threaded-ts, descent import `core::arch::x86_64`
    without condition, so they do not build for ARM or wasm. `threaded/` does (AVX2, SSE4.1, NEON, none; stable.md: 1.61x with 16-byte vectors). The page does not say so.
 3. **7-8 "best conventional recursive descent parser I could write"**: rdmax.md section 1 has `rx`, plain recursive descent by its own definition, 13.80 against 19.39 cycles (1.41x; js 1.36, min 1.41), and says
    "The baseline to beat is `ra`"; stable.md has `rv` 1.26x and `re` 1.37x. None is in the package or on the page.
 4. **92-93, 111-113 the "whole trick"**: see the table above; vpa.md:161 says 5.5 to 6.8 cycles, not a dozen. Without interleaving `joined` keeps 2.3 of 2.6x.
 5. **22, 68, 115 the threaded parser**: "because each step has its own jump at its end": stable.md: own jump 1-2 % of the gain, 57 % is a SIMD pass in front that the page never mentions, 35 % one small function per step.
    "The same parser cut into steps", "little machinery": 7,641 lines, twice the recursive descent (3,824) and more than either automaton.
 6. **12, 131-144 "four bytes per token", one tree**: only `automaton` and `single` write those lanes. descent and threaded write role + link (5 bytes), `joined` 5 bytes per entry in another layout with other role numbers.
    Steps 1-2 and step 3 of "What I would build" end with two trees.
 7. **143-154 "repeated with the final code"**: ledger 1244, binary e2a33da431cd: the tape of v4, the forerunner ("0 read by v4's recursive descent"); one of two runs; consumers are not in the package.
 8. **Start-up and memory** are not on the page (numbers above).
 9. **38-58 next to oxc_parser**: LEDGER.md:308-312 says "No comparison with the budget is made until the lexer, the RD parse stage and the external kernel are re-measured"; the page compares with exactly
    that budget. "3x drop-in" there means building oxc_ast. pdf.mjs is another version (112,442 against 176,554 tokens). In seven runs `automaton` took 8.4 to 11.8 cycles there, `joined` 7.4 to 10.5. LEDGER.md:422 has the
    owner's first run: 66.9 cycles against 37.0 warm; the page does not use it.
10. **35, 64-74 what each step is worth** is not said: with the lexer on JavaScript `threaded-ts` 1.21x, `automaton` 1.26x, `joined` 1.32x. The range "1.26 to 1.36" leaves the threaded parser out without a word.
    Step 3 over step 2: 1.09x (mine 1.10 to 1.11x), `automaton` 1.04x.
11. **60-61 "llvm-mca expects about the same cycles per step there"**: 1.63 -> 2.33 and 1.75 -> 2.67 (R/mca.py; theory.md:140 1.03 against 1.47; vpa.md:181).
12. **Changing the grammar**: see Hands-on; tools/renumber.sh:4 "until then the build stops or the numbers do not fit" is not what happens.
13. **253 "Parsers that did not refuse bad programs yet were a third faster"**: rdmax.md:95 "Strictness costs nothing", vpa.md:166 free for the table, validate.md:8 20 % at most. No report has a third.
14. **186-187 JavaScript designs and decorators**: they refuse all decorators (`@b class c{}`, `class c{@b d(){}}`), not only those in front of class expressions.
15. **24-25, 204 `joined` gets a tape with renumbered kinds, made outside of the clock**: worth 0.5 cycles per token (theory.md:173, 1.16 -> .65), 6 % of its 8.5. Not said at the table.
16. **29-30, 252 "about 5 %"**: over the five builds automaton 1.93 to 2.11 on JavaScript, 1.97 to 2.36 on common tapes, 1.20 to 1.56 (TypeScript, common tapes).
17. **139-140 `key` and `span`**: key holds depth mod 16; 0 in span means "in a list" for brackets only: 2.8 % of all tokens (JavaScript; 2.6 % TypeScript) are operators or statements whose end is in no list
    and is searched at each question (R/keep/stats.rs).
18. **93, 125 "nothing is guessed", "not needed"**: `joined` does guess (jl/cut.rs:57, pda/cut.rs:99) and runs a stream again (jl/auto.rs:714).
19. **163 "138,363 real files"**: 111,862 different ones (R/dups.py): src, tsx and dts are copies of files in npm/x, and packages contain copies.
20. **66-71 and 9-10**: smaller claims, see the structured result.

## Held (tried to refute)

Main table, unseen files, lexer row, sizes, traps, loops against t/series: equal. `bench --check` on fetched and unseen files: same trees. oxc_parser arithmetic. All 38 programs of lexer-bugs.txt: valid for
oxc_parser, cut wrongly by the lexer. Panic of oxc_parser at string.rs:477 and `await` in abstract classes. Limits: 200 brackets for `automaton`, 201 refused; `joined` 120 (the page says 119). Stack: overflow between
35,000 and 131,000 levels. Second looks one in 180 (JavaScript) and 53 (TypeScript). About 90 programs against "What none of them reports". Memory, theory and consumer numbers agree with the reports.

## Not done

Nothing ran on Zen 3, Windows (only linked) or ARM (no standard library for it here). Lexer patches not timed. Mutation campaigns not repeated at full length. The grammar change was not made in `threaded-ts` and `joined`.
`rx`, `rv`, `re` are not in the package and were not timed again. attack.md, oracle.md, validate.md, coldlex.md read in parts.

## How to repeat

* Programs of mine: R/keep/{fns,fnj,stats}.rs go to generator/src/bin (with `oxc_ast_visit`, `oxc_syntax` from ../../../crates and `joined = { path = "../joined" }` added to generator/Cargo.toml), startup.rs to
  bench/src/bin. `stats` also wants a field `looked` in `Engine`, set to `s.later` where `parse` runs the second looks. `EXT=ts` for TypeScript.
* The change of the grammar: `git apply R/change.for-function.with-debugger.diff` (it also holds the change with a new bracket), then with and without `tools/renumber.sh $S/t/fetched/js $S/t/fetched/ts`.
* Verdicts on short programs: `R/target/release/tokens <file>` with lines `<language> <program>`, R/target/release/cases with `<language> ok <program>`; my programs are in R/claims.txt, claims2.txt, last.txt, oxcbugs.txt, oxcpanic2.txt.
* Each design on one small file: `R/each.sh <files>`; nesting in R/samples/lim, syntax in R/samples/jsonly and tsonly. Stack: `python3 -I R/deep.py <names>`.
* Windows: `cargo +stable-x86_64-unknown-linux-gnu build --release --offline --bin bench --target x86_64-pc-windows-gnu` in bench with `RUSTFLAGS="-C target-cpu=x86-64-v3"`; `check` in generator.
* Copies among the corpora: `python3 -I R/dups.py`. My ledger entries: `python3 -I R/mine.py '2026-12-26 05:26'`.
