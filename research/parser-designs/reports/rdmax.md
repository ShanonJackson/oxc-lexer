# rdmax: how fast can recursive descent get on this tape?

Status: work in progress (see the end for open points).
Unit: core cycles per token of the parse stage. "Measured" means `tools/perf` (TAG=rdmax), binary `project`, corpus/x (3,776 files,
16.48 M tokens), median of rounds, ratios paired per round. "Simulated" means the own Valgrind tool `tools/bpsim`. Everything else is
marked as an estimate.

## 1. Where the line is drawn

* **A. Recursive descent.** One walk from left to right; every decision is made by control flow at the token in hand. Allowed:
  tables indexed by a token class, profile-guided optimisation, superinstructions, an explicit stack instead of the call stack.
  -> `rd`, `rdl` (lab), `rx`.
* **B. The same with token-local hint lanes** written by one cheap SIMD pass (class of the token, "a simple operand of length 1/3/5
  starts here, and this class follows it"). Control still visits every construct of the grammar. -> `ry`.
* **C. Hybrid.** SIMD resolves local structure (ends of near operators, flat calls), descent only visits the rest. Beyond the line.
* **D. Uniform automaton**, the grammar in tables, no control flow per construct. Beyond the line.
* **E. v3**, no control state at all.

`rm` (= `ry` + a table that replays statements the descent itself has parsed before) is B with superinstructions learned at run time.

## 2. Results so far (accepted runs only, no PGO unless it says so)

| run | rd | rdl | v3 | rx | ry | rm |
|---|---|---|---|---|---|---|
| 1 | 20.01 | 19.44 | 11.62 | | | |
| 2 | 20.42 | 20.03 | 11.60 | 14.75 (1.36) | | |
| 3 | 19.41 | | 11.26 (1.74) | 14.39 (1.36) | 13.71 (1.42) | |
| 4 | 19.81 | | 11.17 (1.79) | | 13.41 (1.47) | 16.55 (1.20) statement table |
| 5 | 21.75 | | 13.82 (1.70) | | 15.20 (1.44) | 15.90 (1.42) blocks on the explicit stack, no table |
| 6 | 19.74 | | 11.54 (1.71) | | 14.11 (1.41) | first pass of ry alone: 1.13 |

In parentheses the speed against `rd` of the same run. `rx`, `ry`, `rm` write the full tape (every link) and validate like `rd`.

PGO (`tools/pgo.sh`, trained on antd, three, d3, vue): rd 17.45, rdl 17.20, v3 11.15. On packages outside of the training set
(typescript, pdfjs, angular, jquery, lodash, react-dom; 1,223 files) rd 19.05 instead of 21.84. rx gains nothing (14.74; the layout
it was written with is already the profiled one).

WARM=mem (tape and output in cache): rd 19.68, v3 11.08, rx 14.17. WARM=run (each file parsed once untimed right before): rd 19.04,
v3 10.62, rx 13.43. WARM=run, files over 60 KB: rd 19.30, v3 10.36, rx 13.78. Memory misses cost about 0.5 cycles/token.
Loops over 12 small files (predictor trained): rd 8.44, v3 7.93, rx 6.15 cycles/token.

## 3. Mispredictions

* Calibration (measured, bin `bpcal`): a misprediction costs 25.3 cycles when the branch waits for one load, 19.2 with a fence per element.
* `tools/bpsim`: two software predictors, "glc" (sizes fitted to the calibration loops) and "big" (idealised).
* Per token, every 8th file of corpus/x:

| parser | instructions | branches | mispredicted glc | mispredicted big |
|---|---|---|---|---|
| rd | 45.7 | 7.73 | 0.249 | 0.213 |
| rx | 27.5 | 4.76 | 0.222 | 0.188 |
| ry | 26.4 | 4.42 | 0.233 | 0.194 |
| rm, blocks on the explicit stack | 25.6 | | 0.238 | 0.201 |
| rm, with the statement table | 29.1 | | 0.265 | 0.213 |
| v3 | 26.5 | 1.35 | 0.040 | 0.039 |

* Fit over 11 files of corpus/js: cycles = 0.375 x instructions + 22.2 x mispredictions (rms 1.14); recursive descents alone
  0.31 / 28.4 (rms 0.93).
* So about 7 to 8.7 of rd's 20 cycles are mispredictions, not 12 of 19.5. The figure in the brief rests on files small enough for the
  predictor to memorise them, which also hides cold misses and everything that runs at better throughput when repeated.
  14.7 M of the 16.48 M tokens are in 87 files over 60 KB, which no predictor memorises.

## 4. The least number of decisions (bin `floor`)

One ideal dispatch per decision, no other branches, on corpus/x (every 8th file), per 100 tokens:

| what is resolved without a decision | steps | mispredicted glc | big |
|---|---|---|---|
| nothing | 100 | 30.6 | 20.5 |
| operands | 69.7 | 24.3 | 17.3 |
| + chains a.b.c (this is what ry does) | 59.9 | 21.8 | 15.2 |
| + flat calls and indexes | 55.8 | 19.8 | 13.6 |
| + unary | 55.0 | 19.0 | 12.9 |
| + `op a` where nothing waits | 51.3 | 17.0 | 12.0 |
| + `= a`, `: a`, `, a` | 38.1 | 14.9 | 11.2 |
| + ends of everything known as data | 38.1 | 14.5 | 11.0 |
| + whole simple statements | 37.5 | 14.1 | 10.8 |
| all operators ending within 12 tokens, flat calls | 41.4 | 12.7 | 10.0 |
| + brackets holding only such | 37.4 | 12.3 | 9.7 |
| + near `=`, `: value`, return, var | 31.0 | 12.0 | 9.6 |

corpus/js is worse (every token 37.3 / 26.6, best row 15.1 / 12.6).

`merge`: mispredictions left if one uniform step handles a set of constructs (glc, per 100 tokens, 55.4 steps): nothing 33.3;
operators 29.1; + ( [ 18.5; + ?: 17.6; + objects 16.2; + `;` 12.0; + var , return throw 9.3; + if ( ) { } 4.9; + functions 2.7; + else 2.45; + new 2.2.
Mispredictions only go away when nearly the whole common grammar is data.

## 5. The statement table (`rm`), a failed attempt

82% of the segments between `;`, `{`, `}` were seen before with the same classes, but those are the short ones (52% of tokens; whole simple
statements that fit 16 tokens and a 4K table: 28% of tokens). As built: decisions behind operands fall from 36.7 to 23.3 per 100 tokens, but
these were well predicted; the check of the segment length (2.0) and hit/miss (1.5 mispredictions per 100 tokens) are new, and learning costs
instructions. 16.55 against 13.41 cycles/token. It also refuses 6 valid files (heads of generators are replayed without their context). Not fixed yet.

## 6. Correctness

`cmpall rd,rx,ry`: 1,257 + 1,744 + 935 + 18 files, all the same as rd, none refused.
Not done yet: mutated inputs. Known: rx accepts `++a => b` and `await a => b`, which rd refuses.
