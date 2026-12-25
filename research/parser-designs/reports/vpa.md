# vpa: a table-driven automaton with interleaved streams

Unit: core cycles per token of the parse stage. Every timing is an accepted run of `tools/perf`; ratios are medians of paired
rounds inside one run (10%-90% in brackets). Machine: the shared Xeon, code built for x86-64-v3 (AVX2).

## 1. Answer

Yes. One table step per token, eight places of the same file in turns: **about 7.6 cycles/token on corpus/x, 2.6 times as
fast as `rd` and 1.48 times as fast as `v3`**, one file at a time, with validation, with all lanes, tables ready, and
without a single fallback on the corpus. corpus/js 2.9x, corpus/min 3.1x.

On code that nothing was tuned on (160 packages, 18,320 files, 84.7 M tokens), with every refused file parsed again by `rd` inside the
timed part: **8.41, 2.36x `rd`**, `v3` with the same fallback 12.26 (1.61x). Six files, 6% of these tokens, needed it.

Interleaving is what does it: with one stream the same parser needs 11.3 and only equals `v3` (which does not validate).
Many files at once: 10.9 -> 6.8 for the 3,689 files up to 60 KB (1.83x -> 2.95x).

What it costs: 4.5 MB of generated tables; nothing is gained below 1 KB per file (0.89x) and little up to 6 KB (1.33x).
Not measured: Zen 3. Not done: TypeScript and JSX.

The parser is `src/pda` (name `pda` in the tools). `src/vpa` is version 1, `src/v4` the coordinator's parser of 07:58.

## 2. How it works

`src/pda/grammar.txt` (139 lines without comments) describes ES2025 as regular expressions over token classes; brackets are the
only recursion. `gen.rs` makes an automaton of it: 15,418 nodes, 3,322 states, 2,115 after merging, 74 roles that carry a mark
for a second look. `? :` and `case :` count as brackets. Then, in chunks of 33,280 tokens that stay in the near caches:

1. `classify` (SIMD): the column of a token is the lexer's kind, except where its neighbours decide (a name in front of `:`,
   `(`, `=>`; a `:` that closes nothing). Depth by prefix sum.
2. `settle`: 19 tokens in 1,000 whose column needs more than the neighbours, mostly a line break: `return` 9.6, `=>` 2.6,
   `break`/`continue` 2.1, `++`/`--` 1.4, `] :` 1.3. `word`: `async`, `of`, `as`, labels (1.5 in 1,000).
3. `cut`: the chunk is cut into up to eight streams of equal length. The state in front of any token follows exactly from the
   open brackets around it: from the outside in, search backwards in each for a token that fixes the state by itself and take
   the steps from there, jumping over nested pairs. About 1,000 cycles per cut. Afterwards each stream's final stack must equal
   the one the next stream started with, else that one runs again: **correctness does not depend on this step.**
4. `automaton`: 8 instructions per token. `slot[d]` holds the state of the open bracket at depth `d`. A token reads its slot,
   looks up `T[state][kind]` and writes, with one store, the state in which this bracket goes on and the one in which a bracket
   it may open starts. No branch, no compare, no stack pointer.
5. `split`: roles, levels, errors. `ends`: near right ends of everything, 12 distances with one compare each. `far`: closers
   of long brackets as a dense list.
6. `looks`: 1.1 marked tokens in 1,000, for what no finite memory per bracket can decide (assignment patterns, `else` and
   `while` behind nested statements, `await` as a name, `?? ||`, getters ..).

Output per token: `role`, `depth`, `key` (depth in front * 16 + level), `span` (distance to the end, one byte, 0 = far), and a
dense list for the far ones. `read.rs` answers `link` from that, `lean.rs` derives the rest.

Size: 1,934 lines of engine, 487 of generator, 139 of grammar (`rd` has 2,156, `v3` 1,125 and its tables).

## 3. Numbers

`pda` includes validation and all lanes. No file needed the fallback. Final sources (`v2f/`), binary `perf/project-o`.

| corpus, run (host) | rd | v3 | v4 | pda | lexer |
|---|---|---|---|---|---|
| x 1 (1.04) | 19.65 | 11.21 (1.77) | 9.12 (2.16) | **7.63 (2.61, 2.48-2.67)** | 28.01 |
| x 2 (1.04) | 20.06 | 11.26 (1.79) | 9.15 (2.18) | **7.61 (2.62, 2.50-2.75)** | 28.90 |
| x 3 (1.03) | 19.76 | 10.96 (1.79) | 8.87 (2.24) | **7.30 (2.71, 2.58-2.78)** | 26.11 |
| js (1.04) | 20.01 | 10.99 (1.82) | 8.64 (2.32) | **7.03 (2.86, 2.74-2.92)** | 27.25 |
| min (1.03) | 22.57 | 11.73 (1.92) | 8.45 (2.67) | **7.28 (3.06, 2.93-3.17)** | 14.51 |

**Spread.** 15 accepted runs of this engine on corpus/x (`p20`, `main-o`, `p23`, `p26` to `p28`): median 2.61x. Ten quiet ones 7.22 to 7.63 cycles, 2.59
to 2.71x. Four in slow phases of the shared machine 8.4 to 9.2 cycles, 2.44 to 2.52x (there its passes take 12 to 42% longer, `rd` 6 to 11%). One that the tool
accepted although `rd` ran between 20.5 and 32.3: 2.20x. Two earlier builds of nearly the same code: x 2.61, 2.65, 2.67 and 2.55, 2.77, 2.69;
js 2.80, 2.79; min 3.14, 3.13. So a machine whose memory is busy takes more from this design than from descent.

| passes | classify | settle | cut | automaton | split | ends | far | looks |
|---|---|---|---|---|---|---|---|---|
| x (3 runs) | 1.00 1.04 0.98 | 0.92 0.93 0.89 | 0.55 0.52 0.50 | 2.69 2.61 2.51 | 0.66 0.70 0.66 | 0.69 0.68 0.66 | 0.72 0.73 0.70 | 0.27 0.28 0.26 |
| js | 0.90 | 1.01 | 0.33 | 2.32 | 0.62 | 0.64 | 0.72 | 0.15 |
| min | 0.99 | 0.73 | 0.55 | 2.43 | 0.58 | 0.59 | 0.83 | 0.22 |

**Without the later passes** (sums of the passes above, x): up to and including the automaton 5.0 to 5.2; with `split`, that is
roles, depths, levels and errors known, 5.5 to 5.8; `ends` and `far` add 1.4, `looks` 0.3.

**Streams inside one file** (same binary, same run):

| corpus (host) | rd | 1 stream | 2 | 4 | up to 8 |
|---|---|---|---|---|---|
| x (1.04) | 19.68 | 11.26 (1.75) | 9.57 (2.06) | 8.36 (2.42) | 7.59 (2.64) |
| js (1.04) | 20.26 | 11.45 (1.77) | 9.64 (2.10) | 8.21 (2.47) | 7.66 (2.63) |
| min (1.04) | 22.86 | 11.13 (2.10) | 9.05 (2.52) | 7.75 (2.93) | 7.12 (3.24) |

The automaton's pass alone falls from 6.5-7.0 with one stream to 2.3-2.7; all other passes stay the same, `cut` appears (0.3-0.55).

**By size of file** (x, 5 rounds, host 1.03):

| bytes | files | tokens | rd | v3 | v4 | pda | classify settle cut automaton split ends far looks |
|---|---|---|---|---|---|---|---|
| up to 6 K | 3,252 | 724,300 | 18.25 | 13.77 (1.33) | 13.68 (1.33) | 13.66 (1.33) | 1.74 1.70 2.46 5.90 1.39 1.08 1.44 0.59 |
| 6 to 60 K | 437 | 1,063,046 | 19.38 | 10.59 (1.85) | 9.07 (2.11) | 8.14 (2.35) | 1.05 0.75 1.30 2.78 0.72 0.63 0.75 0.20 |
| 60 to 600 K | 59 | 3,413,172 | 21.80 | 10.73 (2.02) | 8.64 (2.46) | 7.31 (3.01) | 0.95 0.77 0.51 2.69 0.65 0.61 0.67 0.24 |
| 0.6 to 2 M | 22 | 6,183,601 | 18.46 | 10.57 (1.75) | 8.20 (2.28) | 6.66 (2.79) | 0.94 0.74 0.46 2.49 0.62 0.67 0.65 0.39 |
| above 2 M | 6 | 5,099,158 | 19.68 | 11.38 (1.74) | 8.87 (2.21) | 7.29 (2.71) | 1.01 1.20 0.30 2.33 0.68 0.61 0.77 0.15 |

(Row four shows the passes of build l. In the run of the final build they added up to 8.3 against a total of 6.66, measured apart
from them; in the runs of two other builds they add up to 6.9 and 7.0. So something disturbed them there.)

**Code never seen, fallback included** (`perf/unseen.sh`, binary `perf/project-p`: the same engine with `rd` behind each parser; all 18,320 files that `rd`
accepts; 3 rounds). Refused files cost the attempt and the descent:

| run (host) | rd | v3+rd | v4+rd | pda+rd | lexer |
|---|---|---|---|---|---|
| 1 (1.05) | 19.60 | 12.26 (1.61) | 9.82 (2.00) | **8.41 (2.36, 2.31-2.36)** | 29.56 |
| 2 (1.03) | 20.00 | 12.52 (1.59) | 10.09 (1.98) | **8.53 (2.33, 2.33-2.42)** | 30.00 |

Without the fallback, on the first 90 MB of it, files that all four accept (3,086 files, 18.4 M tokens, 7 rounds): rd 18.22 and 18.66, v3 10.95 (1.66) and
11.40 (1.65), v4 8.79 (2.07) and 9.02 (2.08), pda 7.19 (2.54) and 7.44 (2.49).

**Many files at once** (`many`, host 1.05: tapes put one behind the other outside of the timed part, scripts and modules apart,
at most 33,279 tokens each; the automaton starts anew at an end of file; 0 batches refused, 0 tokens differ from `rd`):

| bytes | files | tokens | batches | rd | one by one | in batches |
|---|---|---|---|---|---|---|
| up to 1 K | 1,873 | 104,121 | 4 | 20.72 | 23.26 (0.89) | 6.54 (3.21) |
| 1 to 3 K | 887 | 259,720 | 9 | 20.32 | 13.85 (1.48) | 6.92 (2.90) |
| 3 to 6 K | 494 | 360,976 | 12 | 18.57 | 11.05 (1.65) | 6.16 (3.02) |
| 6 to 15 K | 336 | 540,837 | 18 | 19.73 | 9.02 (2.16) | 6.45 (3.06) |
| 15 to 60 K | 101 | 522,209 | 20 | 19.71 | 7.37 (2.75) | 6.35 (3.10) |
| up to 60 K | 3,689 | 1,787,346 | 58 | 19.29 | 10.94 (1.83) | **6.77 (2.95)** |

Putting the tapes together is not in these numbers; a lexer that writes many files into one tape would save it. (Two older
files, `perf/p16-many.txt` and `p18-many.txt`, measured the binary of 09:41 with the lenient grammar, not the builds they were
meant for: the script ignored its argument. Only `p22-many.txt` counts.)

## 4. Correctness

All of it for the final sources (`v2f/`), if nothing else is said. "Same" means every role, every link of the full tape (derived
through `lean.rs`), against the corrected `rd`; or the syntax tree of oxc_parser, never timed.

| check | result |
|---|---|
| corpus against `rd` (`cmpall`) | 3,954 files, 21,030,987 tokens: all the same, 0 refused, 0 accepted that `rd` refuses |
| corpus against oxc_parser | 3,940 files the same tree; all 16,477,692 nodes rebuilt from the tape alone |
| **never seen**: 316 packages nobody tuned `pda` on (`perf/heldout.sh`) | 62,546 files, 196.8 M tokens; of 62,528 valid ones **62,518 the same, 10 refused, 0 different**, 0 accepted that `rd` refuses |
| 165 packages the grammar was tuned on | 27,563 files, 82.5 M tokens; of 27,288 valid ones 27,284 the same, 4 refused, 0 different (about 17 refused before tuning) |
| test262-parser-tests | all 676 syntax errors of `fail` and all 44 of `early` refused; valid programs refused: 83 of 1,981 in `pass`, 73 of 1,981 in `pass-explicit` |
| damaged programs against oxc_parser (`oracle.sh`) | 28 million: 0 syntax errors accepted, 0 wrong trees |
| the same, each cut into up to 3 or 8 streams | 22.4 million: 0, 0 |
| damaged programs against `rd` (`fuzz-e`, 3 x 200,000, and 3 x 200,000 without semicolons) | 0 wrongly accepted, 0 different; refused though valid 357, 332, 347 of about 23,560 and 243, 284, 219 of about 119,500 |
| valgrind memcheck (corpus/small; 800 damaged programs; 800 with 8 streams) | 0 errors. It sees only accesses outside of the parser's own blocks |
| streams whose guessed start was wrong and that ran again | 0 on x, js, min; 42 in the 82.5 M tokens of the 165 packages; 1 with semicolons stripped |

**What is refused although it is valid** (then `rd` parses the file). In the 10 unseen files: brackets nested deeper than 120 (five variants of sql.js,
compiled asm.js, 302 deep), `++(a.b)` (three files of highcharts), `new new Proxy(..)` (Tone.js), `case a = b, 46:` (a bundle in next). Of the 4 tuned ones:
`class extends class extends class` (photoswipe). In made-up programs mostly `let`, `yield`, `await`, `static` as names.
Few files, but not few tokens: the 10 files have 5.5 of the 196.8 M tokens (2.8%), sql.js alone 5.1 M. I left the grammar as it is, so that this set
stays unseen and all numbers belong to one state of the sources.

For comparison on the same 316 packages: `v3` (my lab copy's) 14 files with a wrong tape, 36 refused, 7 accepted that `rd` refuses; `v4` 13 refused.

Bugs found on the way, all fixed before the runs above: `++a` + line break + template and `a?.b` + line break + template were accepted; class fields one per line,
a literal in front of `name:`, a template in front of `:`, and `export {a as in}` were refused; the first grammar accepted 82 of the 676 and built one wrong tree.

## 5. The assumptions against the facts

| assumption in the task | result |
|---|---|
| The token class alone decides push, pop or neither | Right, if `? :` and `case :` are brackets and the class may look at two neighbours; 19 tokens in 1,000 need a line break or a look behind a bracket, 1.5 are contextual words |
| One table step per token without an unpredictable branch | Right, and cheaper than thought: 8 instructions, because the state lies in memory by depth. No stack pointer, no conditional move |
| About 8 cycles of latency per token in one stream | 5.5 in the bare loop on the real table, 6.8 in the parser on corpus/x |
| Two to four streams close the gap | **No, it takes eight**: 5.5, 3.8, 2.5, 2.2, 2.0 cycles with 1, 2, 4, 6, 8 streams; 10 to 16 bring nothing more |
| Streams inside a file are function bodies queued by the parent | Not needed. Exact cuts at any token give streams of equal length, so no tails, no queue, and it works for minified code |
| Large frames have to be found ahead by a SIMD depth pass | Only the depth lane is needed, a prefix sum |
| Links between brackets come free by storing at every token | **Wrong.** The machine completes about one store per cycle that goes to another line than the store before: 2.1, 3.4, 3.9 cycles/token with 2, 3, 4 stores (`micro3`, four streams). Finding all ends afterwards costs 1.4 |
| A complete table validates for free | Right in time, wrong in effort. Same engine, same binary, same run: strict grammar 2.52x and 2.59x, the lenient one 2.52/2.50x and 2.62/2.57x (the lenient one measured twice per run, `p23.1` and `.2`; a third run was accepted by the tool, but `rd` wandered between 20.5 and 32.3 in it, so it is not used). But a table is only as strict as its grammar: the lenient one accepted 82 of the 676 wrong programs of test262-parser-tests, inherited from the old `rd`. The strict one needs 74 marked roles and 373 lines of `looks` |
| 16 to 19 instructions per token | 20.5 and 20.3 for everything (antd.js, antd.min.js; callgrind): step 8.1, `classify` 3.0, `far` 2.6, `settle` 2.1, `ends` 1.8, `split` 1.7, cuts 0.5 to 0.8, the rest 0.7. `v4` 23.7 and 23.3, `v3` 25.6 |

## 6. What limits it now

* **The step does not get below two cycles per token here**, whatever is changed (`kernbench`, `kernmore`, `kernwide`, `kernload`,
  `kernpair`; real chunks, 0 wrong roles): 7, 8 or 9 instructions, 4 or 2.5 loads, 2 or 1.5 stores, 6 to 16 streams, everything in L1:
  1.8 to 2.3, two layouts 2.5. Without storing roles 1.65 to 1.77. In the parser it takes 2.5 to 2.7, because small files get fewer streams and the
  first run over a chunk costs 0.3 to 0.5 more than a repeated one (`coldkern`).
* Cache: 1,050 table entries in 554 lines make up 99% of the steps, 506 of 2,115 states occur at all. Simulated misses per 1,000
  tokens: 25 of the table with 48 KB of L1, 38 with 32 KB, plus 63 of the lanes, which any parser has.
* `settle` pays about 48 cycles per event, two cache misses, one in the spans and one in the text. The bitplane agent has measured the
  alternative with this parser: a line-break bit per token from the lexer saves 0.3 on x, 0.9 on js, 0.4 on min, and making the
  bits in a pass of their own costs 0.3 to 0.9. It pays only if the lexer has them almost for free.
* Files of 6 to 60 KB pay 1.3 cycles/token for cuts, small files 2.5.
* **Zen 3**, by llvm-mca only: the step is limited by the three address units for loads and stores. 2.67 cycles/token for the step I
  had first, 2.34 with roles stored in pairs (in the parser now), 1.94 with column and depth loaded together as well. The last one is
  in the parser as an option (`PDB="pairs=1"`), here equal within noise (7.66, 7.69, 7.63 against 7.47, 7.52, 7.60). Try it there first.

## 7. Judgement

* **Against `v3`**: 1.48x on the project, 1.56x on js, 1.61x on min, equal on files up to 6 KB. `v3` accepts 55% of the damaged programs
  that `rd` refuses (validate agent); with complete validation it needs 13.3 cycles/token (their `v3v`), so the fair ratio is
  about 1.75. A change of the language is a change of the grammar file rather than of six passes.
* **Against recursive descent**: 2.6x the lab's `rd`. The best one of the rdmax agent (`ra`, tail calls through tables, strict) takes 10.9, so
  about 1.4x against that; not measured in one binary.
* **Against `v4`**, the coordinator's automaton of 07:58: 1.2x on x and js, 1.16x on min. By the passes the bitplane agent measured for it (another
  binary), the gap is in the first pass (2.8 against 1.9 for `classify` and `settle`) and a little in every other one. I have not taken it apart further.
* `rd` should keep files below about 100 tokens and all refusals and error messages. That means a second writer of the same format.
* The price is generated data: 3.1 MB for the automaton (184 columns of 8 bytes) and 1.4 MB for the cuts. It has to be made at build
  time; at start it takes 0.2 s.
* With the lexer's 28 cycles the whole goes from 48 to 36 cycles/token, 1.34x. Parsing is no longer where the time goes.

## 8. Tried without success

* Version 1 (section 12): 4-byte links and passes over the whole file, no faster than `v3`.
* Prefetching the most used 250, 400 or 600 table lines before a file: 7.19, 7.20, 7.05 against 7.10 (p8); prefetching for tokens ahead of
  the step: 7.62, 7.63 against 7.54 (p14). Nothing.
* Chunks half as large: 7.53 against 7.38 (p7). A loop of its own for exactly eight streams: 7.43 twice against 7.39 (p11). In the bench:
  four streams and then the other four 2.70 against 2.04, four tokens of a stream in a row 2.37, more than eight streams 2.03.
* Leaving out the store of the roles and reading them later from the table: 0.3 cheaper in the step, dearer afterwards (estimate).
* Many streams for tiny files (p4, lenient grammar): at 55 tokens per file one stream is best (20.9), at 292 two (13.6 against 14.3), at 730 three, at 1,600
  four, from 5,000 on eight. Hence the thresholds 200, 600, 2,000, 6,000.
* `class extends class extends ..` in the table: without a bracket of its own the states multiply. Left to `rd`.
* Huge pages: only the working block gets them; without them 8.76 and 8.69 against 8.81 and 9.18 (slow phase), 7.59 against 7.47. No difference.
* Judged below 3% and not built: outer frames resolved lazily at cuts (about 2%), one-byte raw roles (at most 2%).

## 9. Not proven

* **Zen 3: nothing measured.** For it: AVX2 only, 8 instructions per token, near data in 32 KB. Against it: fewer address units.
* That the grammar equals the language is tested, not proven. The generator prints every place where two alternatives compete and
  which one wins (14 kinds, `pdagram`), so the ambiguities can be read and argued about.
* TypeScript and JSX: `<..>` in types is no bracket for the lexer; a pass in front would have to decide each `<`. The tsx agent has such a pass
  (`angles`, right on all 110,554 cases of its corpus). JSX text needs the lexer. I have not tried either.
* **Nesting deeper than 120** goes to `rd`. A chunk could count depth from its own lowest bracket and end early where the range gets too large, since cuts are
  possible anywhere. Not built. It would bring the unseen set from 2.35x to about 2.55x (estimate), all of it sql.js.
* Early errors (duplicate names, `break` without a loop, regular expression syntax ..) are left out, as in `rd`.
* The tables are built at start in these tools and are not part of any timing.

## 10. How to run it

    cd /tmp/claude-0/s/869047970030/scratchpad/swarm/vpa
    ../../tools/heavy cargo build --release
    ../../tools/cmpall $PWD rd,pda                            # corpus against rd
    TAG=vpa ONLY=rd,v3,v4,pda PASSES=pda ../../tools/perf target/release/project ../../corpus/x
    perf/main.sh <project binary> <name>                      # main table and streams; classes.sh, many.sh for the others
    perf/oracle.sh <seed> e; perf/oracle_streams.sh <seed> e  # damaged programs against oxc_parser's tree
    ../../tools/heavy target/release/pdagram                  # states, marks, conflicts of the grammar

`ora/` is a crate of its own with copies of the oracle agent's checker. Streams: `STREAMS=n`, or `PDB="streams=1"` with
`ONLY=rd,pda,pdb` to compare in one run. States of the sources: `v2c` before the grammar was strict, `v2f` as reported, `exp` the
engine of `v2f` with both grammars (`PDB="lenient=1"`), without huge pages (`small=1`) and with `rd` behind each parser (`v3+rd`, `v4+rd`, `pda+rd`); its
binaries are `perf/project-p` and `perf/project-q`.

## 11. Wrong or missing in shared material

* The original `rd` accepts invalid programs (136 of 676 grammar violations, oracle agent). The corrected one is in the lab; I use it here.
  All fuzzing against the old one proved less than it seemed to.
* `v3` does not validate and takes some code without semicolons wrongly, for example `var _a` + line break + `(_a = b)`, and
  `import x from 'y'` + line break + `export default`.
* `lean.rs` derived a wrong link for the middle of a template with a comma expression (fixed in the lab).
* The brief's "12 of 19.5 cycles of `rd` are mispredictions" is too high according to the rdmax agent (7 to 8.7).
* From reading only, not checked: `v3`'s `marks` looks for a line break behind `return` only if the gap is longer than one byte; the
  coordinator's `Far::fill` compares depths as signed bytes while his limit for the depth is 200.
* The oracle's checker calls two early errors syntax errors: `let \u{69}f` and a class field named `constructor` behind a line break.
* An accepted run is not always a quiet one: `perf/p23.3.txt` was accepted with `host=1.03` while `rd` ran between 20.5 and 32.3.

## 12. Version 1 (src/vpa) and what it taught

Design: classify every token into one of 88 classes (vector code), running depth, cut the token lane into streams at
exact places, run the table (one step per token, state in memory by depth), then passes for operator levels, right ends,
bracket links and the marked tokens. The table is generated from `src/vpa/grammar.txt` (4,571 nodes, 725 states).

**Correctness.** `cmpall rd,vpa,vpa1`: 3,954 files, 21,030,987 tokens, 0 differ, 0 refused, 0 accepted more, all links that
`lean.rs` derives included. Lanes checked against the scalar reference: 3,940 files, 0 differ. Cuts: 2,352,508 + 53,465 +
7,177 arbitrary places, 0 wrong. Step loops: 320 runs, 0 wrong roles. Fuzzing (scalar version `vpa0` only): 200,000
mutations, 333 valid inputs refused, 0 wrongly accepted, 0 different; 60,000 without semicolons: 76 refused, 0 wrong.
For comparison v3 on 60,000 mutations: accepts 21,485 inputs that rd refuses, 114 different tapes.

**Step loop on the real table** (accepted, host 1.07; geomean of 20 files, cycles/token):

| streams              | 1    | 2    | 3    | 4    | 5    | 6    | 7    | 8    |
|----------------------|------|------|------|------|------|------|------|------|
| one token per round  | 5.49 | 3.74 | 2.85 | 2.43 | 2.18 | 2.14 | 2.15 | 2.18 |
| two tokens per round | 5.52 | 3.80 | 2.90 | 2.50 | 2.30 | 2.16 | 2.09 | 2.01 |

**Complete, project corpus/x** (accepted, all lanes, validation included, no fallback needed, 4-byte links):

| run             | rd    | v3           | one stream   | 4 streams    | 8 streams    | 8, vector ends |
|-----------------|-------|--------------|--------------|--------------|--------------|----------------|
| host 1.05       | 20.22 | 11.79 (1.74) | 14.54 (1.40) | 12.12 (1.68) | 11.60 (1.76) |                |
| host 1.02       | 20.26 | 11.42 (1.80) | 15.28 (1.33) |              | 11.66 (1.74) | 11.90 (1.69)   |
| host 1.03, v4 is the lead's assembly: 9.62 (2.14) | 19.93 | 11.61 (1.75) | | | 11.70 (1.71) | |

Passes (cycles/token, 8 streams): classify 3.15, cut 1.01, automaton 2.40, sort 0.26, levels 0.27, brackets 1.52,
operators 2.42, marks 0.65.

By size of file: up to 6 KB 1.05x (v3 1.34x), to 60 KB 1.62x (1.81x), to 600 KB 1.90x (2.00x), to 2 MB 1.73x (1.72x),
larger 1.66x (1.63x).

**What was learned**
* Interleaving inside a file pays about 3 cycles/token. The automaton is not the problem: 2.2 to 2.4 cycles.
* The rest is what surrounds it: translation of tokens into classes (3.15), links as 4-byte lanes (3.9 together), and
  passes over the whole file, whose lanes do not fit into L2 (cut 1.0, mostly in files above 2 MB).
* A vector search for all near right ends saves nothing as long as the result is written to 4-byte links.

**The bare step, before there was a grammar.** `src/bin/micro.rs`, `micro2.rs` (Rust) and `micro3.rs` + `gen/micro3.py` (exact assembly) run the bare step over
real class and depth lanes with a stand-in table. Cycles per token, geomean of six big files, tools/perf:

| step (exact assembly)                    | 1 stream | 2    | 3    | 4    |
|------------------------------------------|----------|------|------|------|
| role, stack, link[i], link[opener]       | 6.34     | 3.84 | 3.85 | 3.89 |
| without link[opener]                     | 6.28     | 3.29 | 3.32 | 3.36 |
| role and stack only                      | 6.26     | 3.14 | 2.16 | 2.08 |
| 8-byte records, stack threaded through   | 7.59     | 3.87 | 2.68 | -    |

* First Rust version: 8.2 for one stream, as estimated in the task (load 5 + lea + cmov + and). With the class
  pointer computed off the chain it is 6.2 = load 5 + cmov 1.
* Interleaving works, but past two streams the limit is not latency and not instruction count: it is about one
  store per cycle that goes to another cache line than the store before.
* 2 KB between table rows costs 1 cycle (L1 set conflicts), so rows must be dense or oddly spaced.
