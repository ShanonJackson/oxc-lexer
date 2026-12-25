# rdmax: how fast can recursive descent get on this tape?

Unit everywhere: core cycles per token of the parse stage (token tape in, flat tree out).

* "Measured": `tools/perf` with TAG=rdmax, accepted run (alone=True), binary `project`, every file parsed once per round, median of the rounds; the
  speed against `rd` is the median of the ratios per round, with the 10%-90% range where it matters.
* "Simulated": my Valgrind tool `tools/bpsim` (counts instructions, runs two software branch predictors), every 16th file of corpus/x.
* Everything else says "estimate" or "guess".

## 0. Answer in short

1. The fastest recursive descent I could build is **`ra` (src/ra.rs): 10.4 to 11.3 cycles per token on corpus/x, 1.82 to 1.86 times as fast as `rd`** in the
   same runs (three runs of the final source). On corpus/js 11.5 (1.80), on corpus/min 11.9 (1.95). It writes the link of every token and refuses invalid code; `v3`, which does neither, needs 10.8 to 11.6.
2. It gives the same verdict and the same tree as the corrected `rd` of the `oracle` agent: 3,954 corpus files, 32,751 held-out files, 300 deeply nested
   programs, 5,787 hand-written cases, 262 million mutated programs, no difference (section 5).
3. It did not get there by avoiding mispredictions. The simulator counts 0.217 per token in `rd` and 0.216 in `ra` (the real number in `ra`, found by holding jumps back, is about 0.24). It does everything else with a third of the
   instructions: 15.4 against 48.2 per token. More than a dozen ideas against the mispredictions themselves gained nothing in the real parser (section 7).
4. About 6 of `ra`'s 11 cycles are mispredicted jumps and whatever else is only paid on code seen for the first time, 1.2 are the first pass, 3.5 the work itself.
5. Floor (estimate, section 6): a descent that decides construct by construct cannot get below about 8.5 cycles per token on this machine, and I see no way
   below 9.5 to 10. `ra` is 5 to 20% above that. Whoever wants less has to stop deciding by jumps.
6. So a comparison with `rd` flatters every other design by a factor of 1.8. **The baseline to beat is `ra`.** Profile-guided optimisation helps `rd` (about 8-14%) and
   does nothing for `ra`; with it `rd` still needs 18.4 (the original, lenient one 17.1 to 18.2).

## 1. Where the line is drawn

* **A. Recursive descent.** One walk from left to right; every decision is made by control flow at the token in hand. Allowed: tables indexed by a token class,
  profile-guided optimisation, superinstructions, an explicit stack instead of the call stack. -> `rd`, `rdl` (lab), `rx`.
* **B. The same with token-local hint lanes** written by one cheap SIMD pass (class of the token; "a simple operand of 1, 3 or 5 tokens starts here, and
  this class follows it"). Control still visits every construct of the grammar in order, one jump each, and the place in the grammar is where the code is.
  -> `ry`, `rm`, `rz`, `rk`, **`ra`**, `rp`, `rb`, `rc`, `ras`, `rax`.
* **C. Hybrid.** SIMD resolves local structure (ends of near operators, flat calls), descent only visits the rest. Beyond the line, reported separately. -> `rh`, `ri`, `rj`.
* **D. Uniform automaton**, the grammar in tables, no control flow per construct. Beyond the line.
* **E. `v3`**, no control state at all.

I call B recursive descent because the hints replace no decision of the grammar: they only say where the operand ends that a scalar loop would step over. Whoever
objects to the hints takes `rx` (A): 13.8 cycles, 1.41 times `rd`. (`rx` has a SIMD pass too, but it only translates token kinds into classes, 32 at a time.)

## 2. Numbers

Final sources, one binary. `rd` = corrected reference, `rd0` and `rdl` = the lab's originals, `ra0` = `ra` before it was made strict.

| corpus/x, run | rounds | rd | rdl | rd0 | v3 | rx (A) | ry (B) | rj (C) | rz (B) | **ra (B)** | ra0 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 47 | 9 | 21.11 | | 20.27 (1.04) | 11.57 (1.78) | | | | | **11.27 (1.82, 1.74-1.89)** | 11.40 (1.81) |
| 48 | 7 | 19.39 | 18.74 (1.04) | 18.54 (1.05) | 10.78 (1.80) | 13.80 (1.41) | 12.93 (1.50) | 12.54 (1.55) | 10.82 (1.79) | **10.42 (1.86, 1.82-1.88)** | 10.35 (1.87) |
| 49 | 15 | 20.34 | | | 11.31 (1.80) | | | | | **11.01 (1.85, 1.81-1.88)** | |
| WARM=mem | 9 | 20.68 | | | 11.37 (1.83) | | | | 11.45 (1.81) | 11.00 (1.87) | |
| WARM=run | 9 | 20.61 | | | 11.58 (1.77) | | | | 11.28 (1.80) | 11.07 (1.87) | |

| other corpora | rounds | rd | rdl | v3 | rx | ry | rj | rz | **ra** |
|---|---|---|---|---|---|---|---|---|---|
| corpus/js (11 big files) | 15 | 20.56 | 19.80 (1.04) | 12.23 (1.69) | 15.16 (1.36) | 14.04 (1.47) | 13.74 (1.49) | 11.96 (1.72) | **11.49 (1.80, 1.76-1.83)** |
| corpus/js, first run, noisy | 9 | 23.79 | 22.69 (1.04) | 14.47 (1.67) | 17.73 (1.37) | 16.11 (1.46) | 16.09 (1.50) | 13.34 (1.78) | 13.47 (1.75, 1.40-2.08) |
| corpus/min (9 minified files) | 9 | 23.13 | 22.09 (1.05) | 12.44 (1.90) | 16.43 (1.41) | 15.53 (1.49) | 14.41 (1.62) | 12.67 (1.85) | **11.87 (1.95, 1.89-2.02)** |
| corpus/min again | 21 | 23.28 | 22.21 (1.04) | 11.96 (1.96) | | | | 12.71 (1.83) | 11.87 (1.95, 1.88-2.00) |

By size of the file (corpus/x):

| files | tokens | rd | v3 | rz | ra |
|---|---|---|---|---|---|
| up to 15 KB: 3,588 | 1.27 M | 20.16 | 12.97 (1.56) | 12.40 (1.63) | 12.23 (1.64) |
| 15-60 KB: 101 | 0.52 M | 19.98 | 9.63 (2.05) | 10.71 (1.87) | 10.51 (1.91) |
| over 60 KB: 87 | 14.70 M | 20.06 | 10.86 (1.85) | 11.08 (1.82) | 10.62 (1.89) |

What the numbers include: `rd`, `rd0`, `rdl`, `rx`, `ry`, `rz`, `rj`, `ra` validate; all but `rdl` write every link; the first pass of the B and C parsers is in the time; there is no
fallback to anything. `v3` writes roles, the links of its lean tape, depth and level, and does not validate. `rd` and `ra` are as strict as the corrected `rd`; `rx`, `ry`, `rj`, `rz`, `rp`
still accept the invalid code that the original `rd` accepted, and a bit more.

Profile-guided optimisation (`tools/pgo.sh`, trained on antd, three, d3, vue with rd, rdl, v3, ra; all in one binary):

| | rd | rdl | v3 | ra |
|---|---|---|---|---|
| corpus/x, with profile | 18.38 | 17.68 (1.04) | 11.76 (1.58) | 11.86 (1.55) |
| packages outside of the training set (1,223 files, 7.48 M tokens), with profile | 18.69 | 18.18 (1.03) | 10.73 (1.72) | 11.78 (1.59) |
| the same packages, normal build | 21.33 | 20.51 (1.04) | 11.42 (1.87) | 11.52 (1.85) |

The same source built for AVX-512 (`target-cpu=x86-64-v4`, no code written for it), two runs: rd 21.16/20.68, v3 11.09/10.70 (1.91/1.93), rz 11.53/11.21 (1.84), ra 11.05/10.85 (1.90/1.91). No gain in cycles.

So even `rd` with a profile (18.4) is about 1.7 times slower than `ra` in its normal build (10.4-11.3; two binaries, therefore an estimate).

## 3. How `ra` works

* **First pass** (`lanes`, AVX2, 2.7 instructions and 1.2 cycles per token): the class of every token, and for every token that starts a simple operand (`a`, `1`, `this`, `a.b`, `a.b.c`)
  how long that is and which class follows. The descent then never visits these operands and dots, only the 48.5% of the tokens at which the grammar decides something.
* **One step per decision, 0.485 per token.** Every place in the grammar (statement, declaration, return, arguments, array, index, group, head, object, conditional) has a table indexed by the class
  of the next event. A step does its work and ends with a guaranteed tail call (`become`) through the table of the current place. Opening a bracket saves the table on the
  explicit stack, closing it restores it: that is the return address of recursive descent. The frequent steps never ask "where am I".
* **All state in registers**: with the ABI `rust-preserve-none` eleven values travel in registers from step to step, no spills.
* **One step ahead**: every step starts with position, class and handler of the *next* event already in registers. The list of events does not depend on decisions, so this is always
  right, and a mispredicted jump is found out without waiting for two loads. (`rz` -> `ra`: 4 to 6%.)
* **Links without loops**: the ends of waiting operators are written with two or three unconditional stores; a loop only runs for the rare rest.
* Rare constructs (class members, `for` heads, `switch`, templates, patterns, modules) are ordinary functions out of line that call the engine again.
* Machine code 35 KB in 123 functions, tables 96 KB of which little is touched (`rd`: 26 KB in 44 functions).

**Strictness costs nothing** (run 47: 11.27 strict, 11.40 lenient; run 48: 10.42 and 10.35), because all checks sit in steps that are rare anyway: `??` is a step of its own, which waits at a
level above all operators, and `?.` leaves an entry there, so whatever could be wrong behind them takes the existing rare way; "a name in this context" is a table lookup in the rare functions;
statements that may not be declarations have their own levels.

Price: it needs two unstable features of rustc (`explicit_tail_calls`, `rust_preserve_none_cc`; RUSTC_BOOTSTRAP=1) and it is 3,169 lines, mostly `unsafe`. Without these features the same idea
in a `match` loop gives `rx`/`ry` (section 7).

## 4. Where the cycles go

Per token, corpus/x. The split of `ra` is partly an estimate: the first pass and the memorised state are measured, the last line is the difference.

| | rd | ra | v3 |
|---|---|---|---|
| instructions (simulated) | 48.2 | 15.4 | 27.0 |
| branches / taken (simulated) | 8.23 / 5.60 | 1.76 / 0.92 | 1.36 / 0.70 |
| mispredicted, realistic / ideal predictor (simulated) | 0.217 / 0.187 | 0.216 / 0.156 | 0.034 / 0.034 |
| ... of these jumps through tables | 0.092 | 0.172 | 0.001 |
| first pass (measured alone) | | 1.1-1.3 | |
| everything, when one small file is parsed over and over (measured, bin `steady`) | 9.3 | 4.7 | 7.6 |
| -> the same without the first pass: everything predicted and in cache | 9.3 | 3.5 | 7.6 |
| cache misses of tape and output (measured, WARM=mem) | about 0-0.5 | about 0-0.3 | about 0-0.3 |
| the rest: mispredictions and everything else that is only seen once | about 10.5 | about 6 | about 3.5 |
| total | 19.4-21.1 | 10.4-11.3 | 10.8-11.6 |

**Is "12 of 19.5 cycles are mispredictions" right?** Most likely not. 10 to 12 cycles is the size of all costs that vanish when a file is memorised, but these are not all flushes. `rd` has 0.217 to 0.249
mispredictions per token (simulated, two samples), and one costs 22 to 28 cycles (fit over 11 files: cycles = 0.375 x instructions + 22.2 x mispredictions, rms 1.14; over the descents alone 0.31 and 28.4). That is **5 to 7
cycles, a quarter to a third of `rd`**; with the highest price per flush that I measured anywhere (35 cycles, an upper bound) it would be 8.7. WARM=run does not separate the two, because 14.7 of the 16.5 M tokens are in
87 files that no predictor can memorise.

**Which branches** (simulated, mispredictions per 100 tokens):

* `rd`: loop and level tests in `expr` 5.8, the `match` behind an operand (`postfix`) 4.3 plus its conditions 1.6, the `match` over statements 2.9 plus 1.4, the `match` over operands 1.9, argument lists 1.3.
* `ra`: the jump at the end of `)`/`]` 1.98, of `;` 1.60 + 0.56, of `=` 1.58, of `(` 1.01 plus its test for a flat call 0.63, of the end of a block 0.86 + 0.55 + 0.35, of `,` 0.74, of `[` 0.74, of groups 0.64, `if (` 0.57.
  No site stands out: the ten worst have half of it, and what is asked there is always "what did the programmer write next".

**Real mispredictions without hardware counters:** copies of the parser hold back only the operand of the dispatch jump by 12 cycles; another copy does the same instructions off the path. A predicted jump does not care,
a mispredicted one resolves exactly that much later. Result: 0.222 mispredicted dispatch jumps per token in `ra` (runs 21, 29, 30), 0.23 in `rz`, 0.174-0.184 in `rp`; with the conditions held back 0.016-0.02 more. That is 46% of all
dispatch jumps. This machine predicts them hardly better than "the same as last time" (0.52-0.54 wrong in `dispatch16`, where nothing else runs; "last target" gives 0.49-0.54; models with long histories 0.27-0.45).
One flush in `ra` therefore costs at most about 6 / 0.24 = 25 cycles.

## 5. Correctness

Reference: src/rd.rs = the corrected `rd` of the `oracle` agent.

| check, final `ra` | result |
|---|---|
| `cmpall rd,ra` (corpora x, js, min, small; 3,954 files, 21 M tokens) | all same, none refused, none accepted that rd refuses |
| held-out packages (`tools/held.py`; 61 packages, 32,753 files, 90,050,357 tokens, never used for tuning) | 32,751 same, 2 refused by both |
| programs nested 60 to 200 deep ($S/deep/js, 300 files) | all same |
| 9 programs nested 600 deep (arrow defaults, patterns, computed keys, `new new ...`) | all same |
| 22 programs nested 100,000 deep, one per construct, with an unlimited stack | all same. With the normal 8 MB stack `rd` overflows on 10 of them (brackets, calls, objects, functions, arrows, patterns, classes, templates), `ra` on 2 (classes, templates), because only rare constructs still use the call stack |
| 5,787 hand-written cases (script and module) | false accepts 0, false refusals 0, wrong trees 0. 45 are accepted by rd and ra and refused by oxc_parser only (`const a` without value, constructor rules, `new.target`/`import.meta` placement, duplicate exports ...); 25 are refused by rd and ra and accepted by oxc_parser (`return` at the top of a module, decorators, `for (let a = 1 of b)` ...) |
| 261.9 M mutated programs (4 seeds, after the last fix; 34.0 M valid) | accepted by ra but not by rd 0, valid but refused 0, other tree 0 |
| AddressSanitizer, buffers of exactly the requested size, 103,424 programs (22,880 valid) | no report, no difference. The same for `rd`: 242,688 programs |

Bugs that this found in earlier versions of `ra` (all fixed): `() = a`; a template behind `a?.[b]`; `await a++ .b`; and one **wrong tree for valid code**: `await a--` followed by a line that starts with `(`. The 36,700 real files had not
shown it. So agreement on a corpus alone does not prove a parser right.

Not proven: equality with `rd` is tested, not shown by argument. TypeScript and JSX are not supported.

**The other parsers of this folder are experiments.** `rx`, `ry`, `rz`, `rk`, `rj`, `ri`, `rh`, `rp`, `rb`, `rc`, `ras` gave the tree of the original `rd` on all corpus files, but they were not made strict, `rz` and `ra0` hang on
some broken input (found by the fuzzer: `class a { b ( ) { new .`), and `rm` refuses 6 valid files.

## 6. The floor

*What is the least that a recursive descent can cost on real code?* An estimate from measured parts, not a proof.

1. **Decisions.** Descent makes the next construct a question to the branch predictor. With operands and member chains folded there are 0.485 such questions per token. The real predictor gets 46% wrong, the ideal model in
   my simulator 25% (0.121 per token; with conditions 0.156). Folding more did not help: what is folded are the well predicted cases (section 4 of the log: folding flat calls, unary operators, `= a`, `, a` and whole simple statements, each
   with a perfect oracle, takes the decisions from 60 to 37 per 100 tokens but the mispredictions only from 21.8 to 14.1), and finding out *that* something can be folded costs a decision or a pass.
2. **Price of a wrong answer.** At least 17 to 19 cycles (measured with nothing else in flight: 19.2), 25 when the branch waits for one load, about 25 in `ra`.
3. **Work.** First pass: 1.2 in `ra`; one load, one table lookup and two stores per 32 tokens could do with 0.6 to 1.0. Steps with everything predicted: 0.485 x the 6 cycles of one load and one addition from one event to the next = 2.9 (3.5 in `ra`).

| | first pass | steps | wrong answers | sum |
|---|---|---|---|---|
| `ra` today | 1.2 | 3.5 | 0.24 x 25 = 6 | 10.7 |
| everything at its minimum, this machine's predictor | 1.0 | 2.9 | 0.24 x 19 = 4.6 | **8.5** |
| what I consider reachable (guess) | 1.1 | 3.2 | 0.23 x 23 = 5.3 | **9.6** |
| an ideal predictor on top (no such machine) | 1.0 | 2.9 | 0.156 x 19 = 3.0 | 6.9 |

So strict step-by-step descent ends at about 2.1 times the speed of `rd`, at the very most at 2.4 times. Below that the decisions themselves have to disappear, and `bin/merge` shows that this pays only when nearly all of the common grammar is
turned into data: with operators, brackets, `?:`, objects, `;` and declarations as data there are still 9.3 mispredictions per 100 tokens left of 33.3, with functions, `if` and blocks 2.7. That is an automaton (D) or `v3` (E), not a descent.
The hybrids in between (`rh`, `ri`, `rj`) confirm it: they pay 3.7-4 cycles for the pass and save as much; the best needs 12.5 (1.55).

On another machine: a Zen 3 has cheaper flushes (about 13 cycles at least instead of 17), another indirect predictor and a cheap `vpblendvb`. All parts of `ra` are AVX2. I have no Zen 3, so I do not know the numbers there.

## 7. What was tried, and what came of it

Won, in this order (cycles per token, corpus/x): `rd` 20 -> `rx` 14 (a bracket is one loop, operators wait on a small stack instead of one call per level of precedence, flat argument lists recognised with one
SIMD compare, nothing looked up ahead for arrows and labels) -> `ry` 13.5 (hint lanes, one explicit stack for brackets and statements, everything hot in one function) -> `rz` 11.4 (one step per decision, tail calls through the
table of the place) -> `ra` 10.8 (dispatch prepared one step ahead).

Did not win:

| idea | result |
|---|---|
| fused steps for the most frequent pairs of events (`rp`, with 0, 6, 12, 60 pairs) | 20% fewer mispredicted jumps (0.18 instead of 0.222), same time: 10.87-11.03 against 10.86-10.88. Two runs of 11 rounds |
| knowing two events ahead (`rb`) | 2% slower |
| copies of the frequent steps per place (`rc`) or per previous step, so that the predictor sees more context | 0.49 -> 0.45 mispredicted in a bare dispatcher, nothing in the parser (10.96/10.23 against 10.94/10.15) |
| next handler by address arithmetic instead of a load (`ras`: tables of `jmp` instructions) | between 1% slower and 1.6% faster in four runs; the load costs 0.7 cycles per token, the extra jump 0.5 |
| whole steps copied into 128/256-byte slots (`rax`, `ray`) | 3.5 to 10% slower: too much hot code (guess: micro-op cache) |
| hiding the first pass behind mispredictions (weaving a block of 32 tokens into the `;` step) | 37.7 cycles per block there, 38.4 in a pass of its own: no free time |
| comparing with the most frequent successors before the jump; trees of compares | -2 to +10% in the bare dispatcher |
| operators, `=`, `,`, closers, `;` as data, one group at a time | 0 until nearly everything is one group |
| static prediction from the last 1-5 steps, trained on other files | 53-68% wrong, as bad as "last target" |
| condensed list of events (`rk`) | the pass costs 0.8 more, the rest gains 0.2-0.3 |
| table of statements seen before (`rm`) | 82% of the segments repeat, but the short, well predicted ones; looking up and learning costs more: 1.20 instead of 1.47. It also refuses 6 valid files; not repaired |
| hybrids (`rh`, `ri`, `rj`) | 1.38-1.55 |
| profile-guided optimisation of rx, ry, ri, rz, rk, ra | nothing, or slower. Helps `rd` only |
| functions aligned to 64 bytes, no jump tables, everything in one loop | nothing, or slower |
| two parsers interleaved in one thread | not built: a flush throws away the younger work of both |

Why fewer mispredictions did not show up as time: in a bare dispatcher pairs save 10-29%, but the gain shrinks as the steps get longer (7.69 -> 7.19 with 14 instructions of work per step, 8.81 -> 8.53 with 24) and is gone at `ra`'s 27. More steps also
mean more hot code (misses in a 16 KB instruction cache per 1000 tokens: ra 29, rp 69). That this is the reason is a guess.

## 8. Wrong or misleading in the shared material

* "`rd` is my strongest recursive descent": it is 1.8 times slower than recursive descent can be.
* "About 12 of 19.5 cycles are mispredictions": 5 to 7, see section 4. The experiment behind it measures everything that is only seen once.
* "37 instructions per token" for `rd` comes from single files; on a sample of the project it is 45.7 (original) and 48.2 (corrected).
* The machine is not of the Sapphire Rapids class: 64 KB L1I and 504 MB L3 say Granite Rapids. The model number (167) is made up by the hypervisor.
* `rdl` writes no depth and level lanes, so it is not the "lean tape" that v3 writes.
* The original `rd` accepted much invalid code, and it (like my old `ra`) read nested arrow defaults again and again, in time exponential in the depth. The corrected one costs 3-5% more in my runs, not 1%.
* `tools/instr.sh` silently shows nothing for a parser that is not in `all()`.

## 9. Reproduce

All in this folder; S=/tmp/claude-0/s/869047970030/scratchpad.

```
export RUSTC_BOOTSTRAP=1 HEAVY_MAX=100 CARGO_PROFILE_RELEASE_DEBUG=0
$S/tools/heavy cargo build --release                                      # 18 s; build.rs adds -no-pie
TAG=rdmax ONLY=rd,v3,rz,ra ROUNDS=11 $S/tools/perf ./target/release/project $S/corpus/x     # also corpus/js, corpus/min
TAG=rdmax LOW=1200 HIGH=5000 EVERY=17 REPS=60 ONLY=rd,v3,rz,ra $S/tools/perf ./target/release/steady $S/corpus/x   # memorised
SHOW=2 LINES_EACH=16 $S/tools/cmpall $PWD rd,ra; python3 -I tools/held.py rd,ra 8 2
fuzz/build.sh; cd fuzz; ONLY=rd,ra SHOW=60 $S/tools/heavy ./target/release/cases ra; ONLY=rd,ra NOOXC=1 WALK=1 $S/tools/heavy ./target/release/mutate ra 75 <seed>
tools/pgo.sh pgo rd,rdl,v3,ra                                             # needs `rustup component add llvm-tools`
EVERY=16 tools/bp.sh ra $PWD/bp/ra.txt; python3 -I tools/fns.py bp/ra.txt target/release/bptrace; python3 -I tools/bpsum.py bp/ra.txt 25
```

* The engine experiments (held back jumps, weaving, slots, pairs, clones) are compiled with `--features experiments` from the lenient source src/ra_before.rs, see src/variants.rs.
* `src/ra.rs` was put together by `tools/strict/apply.py` from the lenient version (tools/before_strict) and tools/strict/rest1.rs, rest2.rs. It can be edited directly; then do not run apply.py again.
* Changed outside of this folder: `rustup component add llvm-tools` for the toolchain 1.100.1, as the task suggested. Nothing else.

---

# Appendix: the log as it grew

Older numbers were taken against the lab's original `rd` and with lenient versions of my parsers. Where the log and the sections above differ, the sections above count.

### Log 1. Where the line is drawn

* **A. Recursive descent.** One walk from left to right; every decision is made by control flow at the token in hand. Allowed:
  tables indexed by a token class, profile-guided optimisation, superinstructions, an explicit stack instead of the call stack.
  -> `rd`, `rdl` (lab), `rx`.
* **B. The same with token-local hint lanes** written by one cheap SIMD pass (class of the token, "a simple operand of length 1/3/5
  starts here, and this class follows it"). Control still visits every construct of the grammar. -> `ry`.
* **C. Hybrid.** SIMD resolves local structure (ends of near operators, flat calls), descent only visits the rest. Beyond the line.
* **D. Uniform automaton**, the grammar in tables, no control flow per construct. Beyond the line.
* **E. v3**, no control state at all.

`rm` (= `ry` + a table that replays statements the descent itself has parsed before) is B with superinstructions learned at run time.

### Log 2. Results so far (accepted runs only, no PGO unless it says so)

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

### Log 3. Mispredictions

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

### Log 4. The least number of decisions (bin `floor`)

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

### Log 5. The statement table (`rm`), a failed attempt

82% of the segments between `;`, `{`, `}` were seen before with the same classes, but those are the short ones (52% of tokens; whole simple
statements that fit 16 tokens and a 4K table: 28% of tokens). As built: decisions behind operands fall from 36.7 to 23.3 per 100 tokens, but
these were well predicted; the check of the segment length (2.0) and hit/miss (1.5 mispredictions per 100 tokens) are new, and learning costs
instructions. 16.55 against 13.41 cycles/token. It also refuses 6 valid files (heads of generators are replayed without their context). Not fixed yet.

### Log 6. Correctness (outdated, see section 5)

`cmpall rd,rx,ry`: 1,257 + 1,744 + 935 + 18 files, all the same as rd, none refused.
Not done yet: mutated inputs. Known: rx accepts `++a => b` and `await a => b`, which rd refuses.

### Log 7. The hybrid (variant C, beyond the line): `rh`, `ri`

One SIMD pass (`scan`) gives each token its class, finds the end of every operator that ends within 8 tokens, settles brackets that hold only
settled tokens, and lists the rest as *events*. The descent visits only events. Identical to `rd` on all 3,954 files (`cmpall`).

| run | rd | v3 | ry | rh | ri | rh's pass | ri's pass |
|---|---|---|---|---|---|---|---|
| 7 | 20.38 | 11.53 (1.77) | | | | 3.97 | |
| 8 | 19.26 | 10.89 (1.76) | 13.37 (1.46) | 13.82 (1.38) | | | |
| 9 | 19.87 | 11.36 (1.74) | 13.86 (1.42) | 14.16 (1.39) | 13.73 (1.45) | 3.89 | 3.66 |

`ri` = `rh` with a leaner pass and arrays, groups and heads settled as well. So the plain hybrid does not beat `ry`: the pass costs 3.7 to 4
cycles and saves about as much.

Simulated (every 8th file), per token: rh 29.06 instructions, 3.11 branches, 0.178 / 0.131 mispredictions (glc / big);
ri 26.46 instructions, 2.99 branches, 0.166 / 0.128. 38% of all jumps on an event are mispredicted.

What a stronger pass or a jump on several events at once could give (bin `evsim`; per 100 tokens; `events`, then `jumps, mispredicted glc, big`
for 1, 2 and 3 events per jump):

| settled by the pass | events | 1 per jump | 2 per jump | 3 per jump |
|---|---|---|---|---|
| as in rh | 41.2 | 32.2 12.6 10.0 | 16.4 8.8 8.0 | 11.1 6.9 6.6 |
| + commas in flat calls | 38.2 | 29.8 11.6 9.3 | 15.2 8.1 7.5 | 10.3 6.4 6.1 |
| + arrays | 37.4 | 29.1 11.4 9.2 | 14.8 8.0 7.4 | 10.0 6.3 6.0 |
| + groups, heads (as in ri) | 34.4 | 26.9 10.9 9.1 | 13.7 7.5 7.1 | 9.3 5.9 5.7 |
| + near `=` | 30.3 | 24.1 11.1 9.3 | 12.3 7.5 7.1 | 8.3 5.8 5.6 |
| + quiet `;` | 28.4 | 22.2 10.3 8.5 | 11.3 6.9 6.5 | 7.7 5.3 5.2 |
| + nested twice | 27.6 | 21.6 10.0 8.4 | 11.0 6.8 6.4 | 7.5 5.2 5.1 |

Only the most frequent pairs of adjacent events (trained on antd, three, d3, vue; row "commas"): 40 pairs 22.6 jumps, 11.0 / 9.4 mispredicted;
100 pairs 20.2, 10.0 / 8.9; 200 pairs 18.9, 9.5 / 8.6; 300 pairs 18.5, 9.3 / 8.4.
The point: once the coming events are data, one jump can settle several decisions, so the "one decision per jump" floor of section 4 does not bind.

#### `rj`: `ri` with a small hot loop (interim)

* The event behind the current one is loaded one event ahead. Making the chain event -> jump 6 cycles longer costs 0.61 cycles/token
  (13.11 -> 13.72), as expected from 10 mispredicted jumps per 100 tokens; loading ahead wins 0.2 of the possible 0.5.
* The full loop had 5,500 instructions and 580 to 1,080 stack accesses. `rj` has only the frequent short ways in its loop (1,450 instructions,
  170 stack accesses) and calls a complete, cold `step` for the other 1.7 of 27.8 events per 100 tokens.
* All 256 values of the class are listed in the `match`: with a default arm LLVM keeps a range check (even one that is constant).
* Run 10: rd 19.67, v3 11.38 (1.74), ry 13.60 (1.45), ri 13.64 (1.44), rj 13.20 (1.50). Identical to rd on all 3,954 files.
* Simulated: 25.43 instructions, 2.65 branches, 0.162 / 0.124 mispredictions per token.
* PGO with one profile for all of them: rd 18.17, rdl 17.58, v3 11.40, rx 14.58, ry 13.63, ri 13.83; packages outside the training set: rd 18.53 instead
  of 20.57, ry 13.93 instead of 14.22, ri 14.21 instead of 13.99, v3 11.37 instead of 11.49. Only rd gains.

### Log 8. `rz`: strict recursive descent as steps that tail-call each other (variant B)

Source: src/rz.rs (made from ry.rs by tools/mk_rz.py + tools/rz_ops.rs, then edited by hand). Needs RUSTC_BOOTSTRAP=1 (set in .cargo/config.toml) for
`explicit_tail_calls` and `rust_preserve_none_cc`.

* One SIMD pass writes the class of every token and, where a simple operand (`a`, `1`, `this`, `a.b`, `a.b.c`) starts, its length and the class behind it (as in `ry`).
* `tab` points to the table of the current place (statement, declaration, return, arguments, array, index, group, head, object, conditional, ...).
  A step does its work, loads the class of the next token and jumps through `tab`. Opening a bracket saves `tab` on the explicit stack, closing it restores it:
  that is the return address of recursive descent. Blocks and function bodies are entries on the same stack.
* Rare constructs (class members, `for` heads, `switch`, templates, patterns, modules) are ordinary functions that call the engine again.

Run 14 (ROUNDS=11, host 1.05): rd 20.24, v3 11.44 (1.77), ry 13.90 (1.46), rj 13.54 (1.49), rz 11.75 (1.75, 1.71-1.79).
Simulated: 13.17 instructions, 1.63 branches, 0.212 / 0.156 mispredictions per token (glc / big).

### Log 9. Runs 15-21

All timings by `tools/perf`, corpus/x unless noted, median cycles/token (speed against `rd` of the same run).

- Run 15: rd 20.18, v3 11.57 (1.75), rz 11.60 (1.74). Run 16: rd 20.02, v3 11.38 (1.76), rz 11.47 (1.73), rz2 12.22 (three cycles more latency between
  one position and the next). Run 17: rd 20.15, v3 11.34 (1.76), rz 11.47 (1.76), rk 12.42 (1.63). With WARM=run: rd 18.60, rz 10.47, rk 11.32.
- `rk` = `rz` on a condensed list of events (`pext`); identical output on all 3,954 files; slower: its first pass costs 2.05 instead of 1.28 and the
  rest gains only 0.2-0.3. The latency between positions was not the bottleneck.
- **How many jumps are really mispredicted (no hardware counters needed):** copies of `rz` hold back only the operand of the dispatch jump by
  12 and by 24 cycles (`imul r, r, 1`; the same instructions off the path cost 0.26). rz 11.36, same work 11.62, +12 cycles 14.38, +24 cycles 17.28.
  A correctly predicted jump does not care, a mispredicted one resolves later by exactly that much, so 0.22-0.23 jumps per token are mispredicted, of 0.4855
  executed. My software model of the predictor had said 0.164 (or 0.121 for an ideal one): the real one is worse for indirect jumps.
  About 0.225 x 32 cycles = 7.2 of 11.4 cycles/token are therefore mispredicted dispatch, waiting for its two loads included.
- **The price of the decisions alone** (`src/bin/dispatch.rs`, `dispatch16.rs`: machine code that does nothing but follow the list of steps that `rz` takes on
  the corpus, one indirect jump per step): 12.9-14.2 cycles per step, 2.0 when predictable, i.e. 6.5-7.1 of rz's 11.4 cycles/token. Comparing with the
  1/2/3 most frequent successors first: -0..-2%. Search trees of compares instead of a jump: +2..+10%. Cloning steps so that the place of the jump knows
  two steps: 0. Making groups of steps one (operators, `=`, `,`, closers, `;` as data): 0 until nearly everything is one group (then -25%).
  Two steps per jump (pairs of events) help: 60 / 170 pairs -22% / -29% if any two steps could be fused, -14% / -20% with those a parser can know in time.
  Address of the next step loaded one step ahead: -21..-23% (the jump is resolved 10 cycles earlier); only its number: -10%.
- PGO on rz: 11.70 against rd 17.05 (1.45): PGO helps rd by 12-15%, rz not at all. All functions aligned to 64 bytes: no effect.

#### ra: rz with dispatch prepared one step ahead (runs 20, 21)

`ra` (src/ra.rs) is `rz` with another register layout: every step starts with the position (`q`), class (`c`) and handler address (`h`) of the
*next* event already in registers, because the list of events does not depend on any decision. A mispredicted dispatch jump is then resolved
without waiting for two loads (class, table).

* run 20 (corpus/x, 11 rounds): rd 19.93, v3 11.64 (1.73), rz 11.46 (1.74), **ra 10.89 (1.83, 1.79-1.89)**
* run 21 (9 rounds): rd 20.17, rz 11.56 (1.73), **ra 10.91 (1.83)**, ra3 = ra with every jump held back 12 cycles 13.90, ra4 = same work,
  nothing held back 11.19 -> (13.90 - 11.19) / 12 = 0.226 mispredicted dispatch jumps per token, the same as in rz. First pass alone 1.29
  (rz 1.20).
* These two runs were made with a build that still refused 20 files of the corpus because of two bugs in rare paths (template behind a
  closer; `&mut self` + a raw pointer to it stored in memory: the compiler moved a store of `ctx` behind the call). Both are fixed; `cmpall
  rd,ra` afterwards: 1,257 + 1,744 + 935 + 18 files, all the same.

#### Runs 22-43

* `ra` got another lane format: the length byte is the distance from the token before the operand to the event behind it, so the way from one position
  to the next is one byte load and one addition. Run 34: rd 20.23, v3 11.30 (1.79), rz 11.40 (1.77), **ra 10.90 (1.86)**, rp 10.88 (1.86). Run 35: rd 19.60,
  v3 11.23 (1.73), ra 10.80 (1.81), rp 10.87 (1.81), rb 10.97 (1.78). Run 36: rd 19.59, ra 10.73 (1.83), rp 10.71 (1.84), rb 10.96 (1.78).
* `rp` = `ra` + steps for frequent pairs of events (16 codes for each of the frequent kinds of the first token, found by the first pass). It has 20% fewer
  mispredicted dispatch jumps (0.174-0.184 instead of 0.222 per token, by holding back the jumps) and costs the same as `ra`.
* `rb` = `rp` that knows two events ahead: 2% slower than `rp`.
* By size of the file (run 32), cycles/token (speed): up to 15 KB (3,588 files) rd 19.40, v3 12.95 (1.51), rz 12.40 (1.57), ra 11.95 (1.62), rp 12.04 (1.62); 15-60 KB
  rd 18.98, v3 9.61 (1.94), ra 10.29 (1.85); 60-400 KB rd 22.87, v3 10.80 (2.12), ra 11.95 (1.89), rp 11.91 (1.93); 0.4-2 MB rd 20.15, v3 10.97 (1.82), ra 10.63 (1.88),
  rp 10.45 (1.93); over 2 MB rd 20.45, v3 11.89 (1.73), ra 11.58 (1.77), rp 11.46 (1.79).
* Memorised (bin `steady`: one parser again and again over one file of 1.2-5 K tokens, best of 60): rd 8.3, v3 7.4-8.1, rz 4.1-4.2, ra 4.54-4.7, rp 4.45; first pass
  of ra 1.12-1.17.
* Injections (copies of the same source that differ in one thing): 3 cycles more latency on position and class of the next event: +0.7..+0.9; on the position
  alone +0.4..+0.6; a branch on random data that goes wrong 1/8 or 1/4 of the time per step: one more flush costs 31-35 cycles (upper bound, it also spoils the history);
  jumps held back 12 cycles: 0.222 (ra) and 0.18 (rp) mispredicted dispatch jumps per token; conditions held back: 0.016-0.02 (ra), 0.009-0.017 (rp) mispredicted
  conditional jumps per token.
* First pass woven into the `;` steps, to hide it behind mispredictions: a block of 32 tokens costs 37.7 cycles there and 38.4 in a pass of its own. No free work.
* Guessing the next step from the last 1-5 steps, trained on other files: 0.68-0.53 wrong. Last target: 0.54. So static guesses are useless.
* Copies of the steps by the step before or by the place in the grammar, on the real predictor without the work of the steps (`dispatch16`): 0.49 -> 0.45-0.46 mispredicted,
  -1.1 cycles per step at best. In the real engine (`rc`, frequent steps once per place; run 39, twice): ra 10.96 / 10.23, rc 10.94 / 10.15, rc2 (same source, one place) 10.94 / 10.23:
  nothing.
* Computed jump addresses (`ras`): a table is code with a `jmp` in every 8 bytes, so the address of the next step is an addition and no load. Run 40: ra 11.15, ras 10.97,
  rat (same, address loaded) 11.66. So the load costs 0.7 and the extra jump 0.5 cycles/token.
* Whole steps at computed addresses (`rax`, `ray`: 128 or 256 bytes per entry of a table, the steps copied there at start-up, so there is neither a load nor an extra
  jump): 5-6% and 10% slower than `ra`; with the tables shifted against each other, so that the same class of all tables does not compete for the same sets of the
  instruction caches, still 3.5-4% slower (run 43: ra 11.22, ras 11.08, rax 11.61, ray 11.67; run 41/42 before the shift: ra 11.00/10.92, ras 11.03/11.02, rax 11.74/11.54,
  ray 12.24/12.08). Memorised: ra 4.90, ras 4.76, rax 4.83, ray 4.80. So more copies of hot code cost more than the load they save.

#### Runs 44-49 and the last experiments

* Runs 44/45 (number of fused pairs): rd 20.01/20.20, ra 10.86 (1.85)/10.88 (1.85), rp 10.88/10.87, no pairs 10.95/11.03, 6 pairs 10.87/10.98, 12 pairs 10.92/10.87.
* Run 46, bare dispatcher with work in the steps (`dispatch16`, FULL=1, cycles per token when the jump target comes from the class / number / address; mispredicted per token). WORK=4: no pairs 6.92/6.59/5.89, 0.291;
  60 pairs 6.23/5.82/5.13, 0.247. WORK=14: 7.69/6.95/6.25, 0.237; 60 pairs 7.19/6.37/5.64, 0.214. WORK=24: 8.81/8.04/7.28, 0.258; 60 pairs 8.53/7.81/6.99, 0.237; 150 pairs 8.49/7.81/7.01, 0.227.
* Run 47 is the first with the strict `ra`: rd 21.11, v3 11.57 (1.78), ra 11.27 (1.82), rd0 20.27 (1.04), ra0 11.40 (1.81), rp 11.11 (1.85). Runs 48 and 49 are in section 2.
* Cachegrind, misses of the instruction cache per 1000 tokens (lenient versions), caches of 8 / 16 / 32 KB: ra 123/29/14, rp 221/69/21, rd 72/14/12, v3 19/19/18, rz 84/21/14. Misses of loads in L1D: ra 115, rp 142.
* Guessing the next step (8.27 M steps, `staticpred`): the same as last time per step 0.538 wrong, per last 2/3/4 steps 0.434/0.392/0.361; profile from the other half of the files with 1-5 steps of context 0.682, 0.602, 0.566, 0.539, 0.529.
* Models of the predictor against the real one on the bare dispatcher (4.13 M jumps): real 0.521-0.537; my "glc" 0.418; three tables of 1K entries with histories 17/33/194 0.430; short histories with large tables 0.265-0.329; last target 0.490.
  With 60 pairs: real 0.540, ideal 0.310.
* Pairs of events that a cheap pass can see (at most one token between): jumps per token 0.5015 -> 0.4138 with 60 pairs, 0.4054 with 150. Most frequent: `, a ,` in arrays 2.9% of the steps, closer and `;` 2.6, `( a ,` 2.0, `, a )` 1.7, `= a ;` 1.6, `) {` 1.2.
* Most frequent steps (`rz`): closer 9.1%, `,` in lists 8.1, `(` of calls 7.4, `;` 5.9 + 4.2, `=` 4.4, end of a block 4.3, `,` in objects 2.8, unwinding 2.7, `var` 2.7, `[` 2.6, `{` 2.3, all infix operators 8.5.
* Extra cycles per element in small loops over random choices (`bpcal`; second number with a fence per element): random bit 12.8/9.0, operand or not 5.7/3.8, dot 1.7/0.6, infix or not 2.3/1.2, tree of three conditions 8.5/5.7, 8-way jump 9.4/7.1.
* Fuzzing before the last fix: 17.1 M mutants (seed 1) without a difference, then 209.2 M (seeds 2-4) with 25 false accepts and 2 wrong trees, all from `await a++` at the start of an operand. After the fix: seeds 11, 12, 21, 22 (48.4 + 93.7 + 42.5 + 77.3 M), nothing.
