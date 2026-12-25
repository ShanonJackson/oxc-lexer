# How fast can the skeleton parser get with AVX2 only?

**About 7.2 cycles per token over the project: 2.8 times as fast as recursive descent and 1.6 times as fast as v3** (medians of eight accepted runs;
6.9 to 8.5 cycles, 2.66 to 2.88 times; where v7 needed more than 7.2, recursive descent and the lexer were slower as well). The goal was 8 or less.
The output is identical to that of recursive descent on the whole corpus, and on 32,751 files of 61 npm packages that never served to tune the speed.

Numbers come only from accepted `tools/perf` runs, unless a line says otherwise. Cycles are core cycles per token of the parse
stage. Not included: validation (v7 does not validate: it accepts many invalid programs), a fallback (no file of the corpus needs one) and the lexer. Included:
all lanes of the lean tape (role, link, depth, level) and all repairs of rare cases. All parsers of a table ran in the same binary and the same run.
`rdl` is recursive descent that writes the lean tape; `ra` is the tail-calling recursive descent of the `rdmax` agent (copied, unchanged; it checks
its input and refuses 2 files).

## Result

`project`, final version (`src/skel7.rs`), each line one run:

| corpus | rd | rdl | v3 | ra | v7 | v7 against rd (10%-90%) |
|---|---|---|---|---|---|---|
| **x** (3,776 files, 16.48M tokens) | 19.85 | 19.75 | 11.25 | | **7.00** | **2.86 (2.80-2.92)** |
| x | 20.02 | | 11.51 | | 7.20 | 2.80 (2.72-2.83) |
| x, noisy (lexer 35 instead of 28) | 23.14 | 22.78 | 13.87 | | 8.50 | 2.74 (2.54-2.86) |
| x | 19.73 | 19.56 | 11.07 | | 6.89 | 2.88 (2.74-2.92) |
| x | 19.84 | | 11.06 | | 7.14 | 2.79 (2.72-2.85) |
| x | 19.36 | | 10.93 | | 6.86 | 2.85 (2.62-2.94) |
| x without the 2 files that `ra` refuses, noisy | 21.10 | | 12.65 | 11.90 | 7.92 | 2.66 (2.27-2.73) |
| same, before the last changes to rare paths | 20.33 | | 11.67 | 11.30 | 7.20 | 2.82 (2.61-2.89) |
| **js** (11 files) | 20.83 | 20.61 | 11.86 | | **7.11** | **2.95 (2.79-3.06)** |
| js | 20.54 | | 11.02 | | 6.55 | 3.14 (3.03-3.20) |
| js | 22.43 | | 12.61 | 12.78 | 7.27 | 3.12 (3.03-3.22) |
| **min** (9 files) | 22.95 | 22.64 | 12.03 | | **7.56** | **3.03 (2.98-3.09)** |
| min | 24.04 | | 12.48 | | 8.05 | 2.98 (2.87-3.19) |
| held-out packages (30,939 files, 85.9M tokens, 5 rounds) | 20.37 | 20.39 | 10.81 | | 7.00 | 2.91 (1.63-2.91; one round was disturbed) |

The first three rows of x and the first rows of js and min are the final source. The others were taken up to four hours earlier; since then only code for rare
constructs and checks for broken input changed (paired: 1.005, see step af).

Against `ra`, the fastest recursive descent I had, v7 is 1.50-1.76 times as fast (`ra` checks part of the grammar on the way, v7 nothing).

By file size (one run, corpus/x):

| bytes | files | tokens | rd | v3 | v7 | v7 against rd |
|---|---|---|---|---|---|---|
| below 1,000 | 1,872 | 0.10M | 21.27 | 22.87 | 17.14 | 1.23 |
| 1,000 to 3,000 | 886 | 0.26M | 19.65 | 14.35 | 9.66 | 2.09 |
| 3,000 to 8,000 | 626 | 0.51M | 20.08 | 12.20 | 7.80 | 2.56 |
| 8,000 to 20,000 | 242 | 0.51M | 19.20 | 10.77 | 7.05 | 2.74 |
| 20,000 to 60,000 | 63 | 0.40M | 18.64 | 9.60 | 6.00 | 3.17 |
| 60,000 to 400,000 | 50 | 2.33M | 22.44 | 10.73 | 7.02 | 3.20 |
| 400,000 to 3,000,000 | 32 | 7.72M | 19.89 | 10.77 | 7.02 | 2.81 |
| more | 5 | 4.65M | 19.41 | 10.72 | 6.00 | 3.25 |
| all below 60,000 (other run) | 3,689 | 1.79M | 19.43 | 12.14 | **8.13** | 2.38 |
| all from 60,000 (same) | 87 | 14.70M | 19.94 | 11.05 | 6.79 | 2.95 |

A file costs about 600 cycles whatever its size (estimated from the smallest class; first runs through a dozen loops, each with a mispredicted exit).
This is why the smallest files gain little.

By package (one run): angular 24.65 / 10.54 / 6.21 (rd / v3 / v7), antd 20.01 / 12.40 / 7.36, d3 22.91 / 12.40 / 7.82, jquery 26.25 / 11.67 / 7.38,
lodash 23.91 / 16.70 / 11.59 (1,047 tiny files), pdfjs 20.87 / 10.74 / 6.73, react-dom 22.96 / 10.62 / 6.92, three 18.36 / 10.46 / 6.97,
typescript 20.27 / 11.15 / 6.32, vue 24.87 / 11.27 / 7.14.

Passes of v7 (`duel` with PASSES=1, one step before the final version): scan 1.48, flatten events 0.32, openers 2.58, roles 0.83, flatten operators 0.35, operators 0.81,
declarations 0.48, marks 0.23, rest 0.04, patches 0.03. v3 for comparison: scan 2.24, brackets 1.86, openers 2.26, roles 2.05, operators 1.36, marks 1.29.

Simulated (callgrind): pdf.mjs 21.5 instructions per token and 3.1 mispredictions per 100 tokens (v3: 25.6 and 4.9); antd.min.js 24.1 and 4.2 (v3: 7.2 mispredictions).
So the gain comes mostly from fewer mispredictions, shorter dependency chains and better locality, less from fewer instructions.

### What a lexer that delivers classes would save (a simulation, not part of the numbers above)

`v7_given`: the class lane is filled before the clock starts and the loop kind -> class is skipped. 6.98 -> 6.39 cycles per token, **0.924 (0.912-0.939)**;
scan 1.48 -> 1.00. The lane is warm in the L1 cache then, as it would be right behind the lexer; in a real pipeline it might not be.

## Baseline (copy of the lab, unchanged v3)

| run | rd | v3 | speed |
|---|---|---|---|
| corpus/x | 19.26 | 11.02 | 1.74 (1.71-1.79) |
| corpus/js | 19.85 | 11.09 | 1.79 |
| corpus/min | 22.81 | 11.98 | 1.93 |
| x, files up to 60 KB (3,689 files, 1.79M tokens) | 18.95 | 11.92 | 1.58 |
| x, files from 60 KB (87 files, 14.70M tokens) | 19.76 | 11.49 | 1.76 |

Passes, big files: scan 2.24, brackets 1.86, openers 2.26, roles 2.05, operators 1.36, marks 1.29.
Small files: 2.82, 1.74, 2.72, 2.49, 1.35, 1.41, patches 0.44.

Instructions per token (callgrind, pdf.mjs): 25.6 in total: openers 6.15, scan 5.69, roles 4.76, brackets 3.26,
operators 2.83, marks 1.58, canon 0.39, rare 0.28. Simulated mispredictions per 100 tokens: pdf.mjs 4.92, antd.min.js 7.24.

## Machine facts (bin/micro, accepted run)

| fact | cycles |
|---|---|
| store, all to one cache line | 0.50 |
| store, alternating between lines | 0.99 |
| `vpblendvb ymm`, throughput | 1.00 |
| `vpshufb ymm`, throughput | 0.50 |
| `vpand ymm`, throughput | 0.33 |
| `vpmovmskb` | 1.00 |
| byte store followed by a word load over it | 18.8 latency |
| `vpbroadcastb` from memory / `vbroadcasti128` from memory | 1.02 / 0.35 |

A blend costs as much as two shuffles or three logic operations here. On Zen 3 it is one micro-op
(from published tables, not measured), so removing blends helps this machine more than the owner's.

## The design of v6 and v7

v3 keeps three numberings (class, state, role) and moves between them with table lookups and blends. v6 uses one
numbering for all three:

* A program (`solver/`, a randomised search) chose the 7-bit class numbers so that every set of tokens the parser asks
  for is a rectangle over (high nibble, low nibble). Eight such sets are tested with two shuffles and one `and`.
* State (what may follow) and role are the class with single bits flipped (`xor`) where a pair rule holds
  (set of the left neighbour x set of the token itself). No blends.
* The role is a sum: class + bits + code of the frame (a prefix sum over a lane of steps that the opener pass writes) +
  code of the next class. One 256-entry table (`NORM6`) turns the sums into role names. Consumers may use the sums as
  they are; the comparison applies the table.
* The class lane doubles as the level lane (binding strength): lower class = ends more.

v7 keeps these numbers and rewrites every loop. Passes: `scan` (three short loops per 1,024 tokens) -> then, in blocks of
4,096 tokens with a lag of 64 tokens per stage: `openers` (closers found by one 32-byte compare on the depth lane) ->
`roles` -> `operators` -> declarations and marks -> `rest` (searches that had to wait) -> `patches` (scalar parser for
assignment patterns and module declarations).

## Attempts

Measured with `bin/duel` (tight pairing on corpus/x, median of per-round ratios, 10%-90%).

### On v3 (against v3)

| # | change | time | verdict |
|---|---|---|---|
| 1 | v4: all passes in blocks of 1,024 tokens, three stages one block apart | 1.034 (1.018-1.049) | no gain |
| 1a | same, 512 tokens | 1.067 | no |
| 1b | same, 2,048 tokens | 1.048 | no |
| 1c | same, 4,096 tokens | 1.008 (0.993-1.019) | even |
| 1d | same code, whole file as one block | 1.051 (1.045-1.070) | the bookkeeping costs 5%, locality wins it back |
| 2a | marks: `var` in a loop of its own, `return` without a search | 0.974 (0.959-0.980) | keep |
| 2b | operators: first batch of 12 positions per 64 tokens instead of 4 | 0.978 (0.970-0.988) | keep |
| 2c | operators: right sides beyond 32 tokens in a second loop | 1.001 (0.985-1.016) | no gain |
| 2d | 2a + 2b + 2c (v5) | 0.973 (0.963-0.978) | keep 2a + 2b |
| 3 | v6: one numbering, sums instead of blends | 0.869 (0.864-0.879) | keep; roles 2.08 -> 0.83 |

### On v6 (against v6, cumulative)

| step | change | time | pass it touched |
|---|---|---|---|
| a | scan writes 32-bit masks straight into the arena, cheaper check for unknown kinds | 0.972 (0.950-0.981) | scan 2.01 -> 1.69 |
| b | scan split into three loops over blocks of 1,024 tokens | 0.947 (0.941-0.957) | scan -> 1.56 |
| c | brackets matched from the end of the file, no store address depends on a load | 0.924 (0.912-0.930) | brackets 1.55 -> 1.27 |
| d | `return` asks for spans only when `{`, function, class or async follows | 0.892 (0.879-0.899) | marks 1.59 -> 1.39 |
| e | only commas at statement level instead of every `var`; branch-free filter for returns | 0.853 (0.842-0.867) | marks -> 0.99 |
| f | no bracket pass: a closer is the next token at the same depth | 0.835 (0.830-0.845) | brackets 1.29 gone, openers 2.05 -> 3.03 |
| g | all closers of 256 openers first, far ones collected without a branch, then the openers | 0.815 (0.811-0.827) | openers -> 2.70 |
| h | everything behind the scan in blocks of 4,096 tokens | 0.798 (0.784-0.818) | whole file as one block 0.816 in the same run |
| h' | same with 1,024 / 2,048 / 8,192 tokens | 0.816 / 0.801 / 0.792 (4,096: 0.792) | from 2,048 on flat |

### On v7 (each step against the one before)

| step | change | time | verdict |
|---|---|---|---|
| k | slimmer opener loop: merged tables, constant offsets, own function without calls (46 -> 38 instructions per event) | 0.972 (0.962-0.992) | keep |
| l | both semicolons of a `for` head found by one compare | 0.995 (0.981-1.011) | neutral, kept |
| m | far closers without a call | 0.985 (0.977-0.991) | keep |
| n | events flattened in batches of 12 instead of a byte table | 0.998 (0.993-1.010) | neutral, kept |
| o | operators: far right sides collected without a branch | 0.980 (0.973-0.990) | keep |
| q | commas of declarations decided and written without branches | 0.961 (0.938-0.981) | keep |
| r | `prefetchw` for the link lane | 1.028 (1.013-1.034), five giant files 1.054 | rejected |
| s | colons behind `]` by a suffix sum over the depth lane | 0.993 (0.969-1.006), antd 0.957 | keep |
| t | searches that wait are resumed in every block | 1.010 (0.996-1.026) | rejected |
| u | far search may end on the token beyond the limit; generator stars no longer count as operators | 0.980 (0.976-0.989) | keep |
| v | scan trimmed: stray `let` by a pair rule, one event mask, frame lane cleared in `roles` | 0.980 (0.972-0.987) | keep |
| w, x | correctness (see below): keyword behind a dot, reserved word in front of `=`, `case a, b:`, and others | 1.006 (0.988-1.034) | needed |
| y | statement ends in front of tokens that a handler takes, `enum`, `this()` as names | not measured, rare handlers only | needed |
| z | module lines parsed at once at their keyword instead of at the end | 1.009 (0.993-1.019) | no gain, kept for line breaks inside imports |
| aa | the neighbour register is repaired when a keyword at the end of a group turns out to be a name (see "A trap") | 11.6 -> 6.9 cycles per token | needed |
| ab, ac | correctness: end of the statement in the walk behind `, [`; keywords as names in `export { ... }` | rare handlers only | needed |
| ad | right sides within 8 tokens by a vector search over all tokens instead of a list of operators | 1.016 (1.013-1.032) | **rejected**, see below |
| ae | hashbang line as an empty statement, signs behind module lines | rare only | needed |
| af | no access outside the lanes, no endless and no quadratic search on any input | 1.005 (0.996-1.012), again 1.005 (0.973-1.034) | needed |

Blocks of 2,048 tokens instead of 4,096 with the final version: 1.043 (1.020-1.051), mostly because more right sides cross the end of a block.

The timings of steps v to y were taken while the shared tables of these steps sent four large files of the corpus into the slow mode in both versions
(see "A trap" below), so their ratios are a little too close to 1. Step z was measured again after the repair.

### Also tried

* Warming all lanes before each parse (not timed): 0.971 (0.962-0.977); only the lanes that are no output: 0.991. So lanes
  that are reused per block instead of growing with the file could gain 1% at most. Not built.
* One array indexed by depth for all bracket events, instead of a search per opener: estimated with llvm-mca, no clear win
  (1.04 against 1.14 cycles per token), not built.
* Right sides by a vector search (step ad; the idea of the coordinator's `cascade.rs`). For 32 tokens at a time: key = depth x 16 + level, limit = key plus a
  value by class, then the first of the next 8 tokens whose key is below the limit. 83.6% of all right sides end within 8 tokens. The list
  of operators shrinks from 113 to 18.6 per 1,000 tokens. It saves 0.69 cycles per token in flattening and searching and 0.40 in `openers`, but costs 1.15
  itself. llvm-mca puts its loops at 18.8 cycles per 32 tokens (0.59 per token) here and 20.7 on Zen 3; the rest are cache misses on the
  link lane that `openers` took before. A list of positions with one 32-byte compare each is as cheap, because operators are only 11% of the tokens.
  The code is kept in `attic/skel7_near.rs`.
* `project` with `ra` in the same binary needs `RUSTC_BOOTSTRAP=1 cargo build --release --features ra --target-dir target-ra`.

### A trap: correct output, wrong time

For about two hours all my absolute numbers crept up (6.9 -> 8.4 -> 11.6 cycles per token for nearly the same code). I first blamed
neighbours on the shared L3. There was a real fault: a pair rule sees the class of the left neighbour; when a keyword at the end of a group of
32 tokens turned out to be an object key (`{class: 1}`), the lanes were repaired but not the register that carries the neighbour into the next
group. The check for odd tokens then fired and four files, among them two of the giant ones, were parsed twice: once fast, then again
in the slow mode. The output was right, so no comparison noticed, and ratios between two versions hid it because both had the fault. `cmp` now prints how
many files left the fast path (0 of 3,954). (Neighbours do exist as well: much later the final code measured 12.4 in one accepted run and 7.2 in the next.)

## Why the loops were slow

* The scan as one loop was a dependency chain of about 55 cycles per iteration that the out-of-order window cannot
  overlap enough; three short loops cut the llvm-mca estimate per 32 tokens from 41 to 32 cycles (this machine) and from
  47 to 29 (Zen 3).
* v3's bracket loop stores to addresses that depend on a load of the stack (the closer's partner), so later loads wait.
* v3 visits every `var` (14.8 per 1,000 tokens) and every `return` (9.6), though only 10.4 statement-level commas and
  0.48 returns per 1,000 tokens need it.
* The chain "context of an opener depends on the opener before" does not limit the loop (model `bin/chain`:
  8.3 against 8.2 cycles per event).
* Flattening a mask costs 18 cycles per 64 tokens, whatever it contains.

## Five giant files (before blocks came in)

Five files of 3 MB and more hold 4.65M of the 16.48M tokens (28%). There the lanes (about 11 bytes per token)
leave the 2 MB L2: in one run v3 needed 11.83 cycles/token, v4 in blocks of 4,096 tokens 11.06 and the same code
unblocked 12.39. In another run v3 took 18.2 on these files, so their cost depends on how fast the shared L3
happens to be. On the other 82 files above 60 KB blocks gain nothing (1.04 against v3).

## How often the special cases occur (corpus/x, per 1,000 tokens)

Opener loop events 132, of these rare paths 3.18 (for heads 1.46, class 0.31, default 0.31, import 0.31, export 0.21,
static 0.17, do 0.16, others at most 0.06). Bracket pairs 118.1, of which 104.1 close within 32 tokens.
Operators 113 (102.0 right sides searched, 98.7 end within 32 tokens); `var let const` 14.8; commas of declarations 6.2;
comma operators 4.2; `return` 9.6 (0.48 need a look at the line); `new` 1.95; `function` 6.15; arrow 2.6; if 10.2;
colon 25.9; comma 74; `;` 55; `?` 4.1; `] :` 1.34; `++ --` 1.36; gaps (missing semicolon or modifier) 1.73;
keyword as a key 0.048; `x : y :` 0.024; odd `let` 0.001; `function *` 0.003; keyword after a dot 0.000 (the lexer
delivers an identifier there).

Handlers for rare openers cost 0.50 cycles per token in total: 0.21 for `for` heads (145 cycles each).

## Is it right?

All with the final version, against `rd` (roles of all tokens; stored links as they are, the others derived by `src/lean.rs`):

| what | result |
|---|---|
| corpus/x, js, min, small: 3,954 files, 21.0M tokens | all the same; none given back; none in the slow mode |
| 61 held-out packages: 32,753 files, 90.1M tokens (`rd` refuses 2) | 32,751 the same, 0 different, 0 given back; 14 take the slow mode (parsed twice, right output) |
| 300 generated programs nested 60 to 200 deep | all the same |
| 277 lines by hand (`tests/`) | 257 the same, 4 different (kinds listed below), 8 given back, 3 refused by both, 5 accepted although `rd` refuses them |
| fuzzing: 14.2M mutants of 4,200 statements, 4.26M accepted by `rd` | 4,200,208 the same (98.7%), 41,337 given back, 4,593 different and valid for oxc_parser, 11,245 different but not valid |
| AddressSanitizer and overflow checks: the corpus; 834,480 whole files with damaged tokens (1.0G tokens); 105M random sequences of up to 12 tokens; 1.2M mutants | no finding in the final version |
| all 357,911 triples of token classes (`src/bin/closed.rs`) | the pair rules never change the depth of a token, except for `default :` as intended; so every bracket the depth lane sees has a link |
| 40 artificial worst cases of 40,000 tokens (long chains of `a = b = ...`, `a ? b : ...`, `a => b => ...`, labels, `new new ...`) | right or given back; a budget of steps keeps the total below 54 cycles per token, recursive descent behind it included (except for a file of 202 tokens with 40 nested `do`: 155) |

The held-out packages were used to find errors, never to tune speed. They brought up about a dozen constructs that the corpus had not
(it has almost no code without semicolons); the count above is after those repairs. So it shows that the repairs work, not how often still another package would
bring up something new. The fuzzer says more about that.

What the sanitizer and the damaged files found, all repaired: a colon as the first token wrote one byte in front of the role lane; a comma without a statement in front
read there; `new function` at the end and some operators in broken programs searched past the end; an empty file read one byte too early; a token kind that the lexer
never delivers became a bracket without a link and the search for a right side went round in circles. Valid programs could only meet two of them, the comma and the empty
file, and both only read a byte too early. Every comparison had passed before, so the lesson is to run these checks early.

### Valid programs that come out wrong

None of these occurs in the 111M tokens above. They came from fuzzing; one run (7.3M mutants, 2,510 differences) was sorted completely (`classify.py`):

| share | what |
|---|---|
| 45% | a class field named by a keyword, without a value: `class { if }` |
| 23% | a declared name, or a label behind `break`, then a bracket, a sign or a template on the next line: `var a` + line break + `(b)`. The language ends the statement there; v7 makes it a call |
| 23% | `let` as a name in sloppy code: `a = let[0]` |
| 3% | a method named `function` behind a comma: `{a: 1, function() {}}` |
| 2% | `break`, `continue` or `debugger` without a semicolon, then a template, a function, a class or `++` on the next line |
| 4% | `async * a`, `static * a`, `{} * a`, a sign on the line behind `() => {}`, `with {}` of an import on a line of its own |

The second and the fifth are what people might write, in code without semicolons. A check for the second in the vector loop would cost
0.3-0.8% (estimated); I left it out. As far as I can see all of them leave two neighbours in the tree that cannot stand next to each other, so a pass that validates
neighbours would notice them (reasoned, not built).

Given back to recursive descent although valid (right, but slow): `await` and `yield` as names, `for (var a = b in c)`, a labelled function,
`return` + line break, `[a]` + line break + `*[b]() {}` in a class, a method named `case`.

Accepted although invalid: v7 does not validate. Whoever uses it needs a check of neighbours and of early errors on top; its cost is not in the numbers above.

## What limits it now

* `openers` is 36% of the time: 132 events per 1,000 tokens at 19.5 cycles each. llvm-mca gives 6.2 (search for the closer) + 7.2 (table lookup and stores) here,
  5.2 + 9.1 on Zen 3; the rare handlers add 0.5 cycles per token, `for` heads alone 0.21; the rest is cache misses and mispredictions.
* `scan` needs 47 cycles per 32 tokens, the model says 39 (Zen 3: 31), so it is near its bound.
* What is left is small. Each of these is estimated at 1.5% or less: `for` heads through the opener table; marks through the list of operators; a short path for `new X(`;
  less fixed cost for tiny files; lanes that are reused per block instead of growing with the file (measured upper bound 0.9%).
* A bigger step needs another contract: classes from the lexer (7.6%, simulated), or links of 16 bits (not tried).

On Zen 3 nothing could be measured. By the model the vector loops are faster there (blends and shuffles are cheaper) and the opener loop slower. The block of 4,096 tokens
needs about 46 KB of lanes, more than the 32 KB L1 cache of Zen 3; 2,048 tokens would fit but cost 4% here. This should be tried on the target (`V7::blocks`).

## Problems in the shared material

* The brief's "9 bracket pairs per 100 tokens" is 11.8 pairs (12-13.5 with `? :` and `case :`); its "27 bracket events" is right.
* `project` weights by tokens: 87 of 3,776 files hold 89% of them, five giant files 28%. Files below 60 KB, the usual ones, are 11%.
* A parser that silently leaves its fast path is not visible in `project` or in the lab's `cmp`. Mine now counts it.
* `PASSES` in `project` is a separate loop that is not paired with the other parsers.
* `lean.rs`: the derived link of a template middle stopped at a comma (`${a, b}`), and `with` of import attributes got a link that `rd` does not store. Repaired in my copy.
* v3 on the 277 lines by hand: 222 the same, 25 different, 22 refused. On the held-out packages: 23 files different, 271 refused, among them `export { default } from` (209 files), `await` in code without semicolons, methods named `do` or
  `import`, `case a, b:`, `function async()`. It refuses 12 of the 300 deep programs. By hand also wrong: `a` + line break + `++b`, `1024` + line break + `function`, a field
  `class;`, `() => {}` + line break + `(b)`, `new new.target(a)`, `yield` + line break + `c`, `*if() {}`, `class A extends class B {} {}`.
* The lab's `rd` refuses files with a hashbang line, which the lexer now delivers as a token (20 files of the held-out packages). My copy takes it as an empty statement.
* `perf` can accept a run in which everything is 1.8 times slower: the same code measured 6.9 and 12.2 cycles per token in accepted runs (`host=` 1.02 and 1.04), probably because of
  neighbours on the shared cache. The ratio between the versions was 1.005 in both. So only ratios within a run count, as the brief says.

## Reproduce

```
S=/tmp/claude-0/s/869047970030/scratchpad; D=$S/swarm/skeleton; cd $D; export TAG=skeleton HEAVY_MAX=100
$S/tools/heavy cargo build --release
$S/tools/cmpall $D rd,v7; $S/tools/cmpheld $D rd,v7 2          # comparison; ./verify.sh runs all checks (25 to 40 minutes)
ONLY=rd,v3,v7 $S/tools/perf $D/target/release/project $S/corpus/x
ONLY=prev,v7 ROUNDS=13 PASSES=1 $S/tools/perf $D/target/release/duel $S/corpus/x    # one step against the one before
$S/tools/perf $D/final/sizes.sh; $S/tools/perf $D/final/packages.sh                  # by size, by package
```

The final binaries and their outputs are in `final/`.

## What others can use

* `src/skel7.rs` (parser), `src/gen6.rs` + `src/rd6.rs` (generated by `mk6.py`), `src/skel6_tables.rs`: the parser itself.
* `solver/`: finds class numbers so that every token set is a rectangle over the two nibbles; eight sets then cost two shuffles and one `and`.
* `src/bin/duel.rs`: pairs two versions per file, with passes, spread, size classes (MIN_BYTES, MAX_BYTES) and a series per round.
* `fuzz7/`: fuzzer against `rd` with shrinking (`fuzz7 v7 <seconds> <seed> <files>`) and `fuzz7 damage v7 ...` for damaged files; `asan.sh`, `asanfuzz.sh` build them with the sanitizer.
* `tests/held.js`, `tests/held.mjs`, `tests/rare.js`: 277 lines with the cases that real code and fuzzing brought up; `mkpatho.py`: 40 worst cases; `src/bin/worst.rs` times them.
* `mca.py`, `mcab.py`: llvm-mca for every inner loop of a function in a binary, for this machine and Zen 3; `bp.sh`: simulated mispredictions by function.
* `src/bin/slowfiles.rs`, `near.rs`, `dist.rs`, `rarefreq.rs`, `micro.rs`: files off the fast path, distances, frequencies, machine facts.
