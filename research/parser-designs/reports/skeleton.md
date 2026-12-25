# How fast can the skeleton parser get with AVX2 only?

Status: work in progress. Numbers below come only from accepted `tools/perf` runs, unless a line says otherwise.
Cycles are core cycles per token of the parse stage: no validation, no fallback, lexer not included.
All parsers of a table ran in the same binary and the same run.

## Result so far

`project`, all lanes written, output identical to recursive descent on 3,954 files:

| corpus | rd | v3 | v7 | v7 against rd |
|---|---|---|---|---|
| x (3,776 files, 16.48M tokens) | 20.18 | 11.46 | **7.92** | **2.55 (2.08-2.65)** |
| js (11 files) | 20.12 | 10.79 | 7.06 | 2.85 (2.79-2.89) |
| min (9 files) | 23.39 | 12.06 | 8.75 | 2.71 (2.51-2.82) |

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

The timings of steps v to y were taken while the shared tables of these steps sent four large files of the corpus into the slow mode in both versions
(see "A trap" below), so their ratios are a little too close to 1. Step z was measured again after the repair.

### Also tried

* Warming all lanes before each parse (not timed): 0.971 (0.962-0.977); only the lanes that are no output: 0.991. So lanes
  that are reused per block instead of growing with the file could gain 1% at most. Not built.
* One array indexed by depth for all bracket events, instead of a search per opener: estimated with llvm-mca, no clear win
  (1.04 against 1.14 cycles per token), not built.
* Byte spans from a vector search over all tokens (the coordinator's `cascade.rs`, 0.99 cycles/token) instead of lists of operators: my
  lists cost 0.37 (flattening) + 0.80 (searches), and the far right sides would still need theirs. Estimated even; not built.

### A trap: correct output, wrong time

For about two hours all my absolute numbers crept up (6.9 -> 8.4 -> 11.6 cycles per token for nearly the same code). I first blamed
neighbours on the shared L3. The real cause: a pair rule sees the class of the left neighbour; when a keyword at the end of a group of
32 tokens turned out to be an object key (`{class: 1}`), the lanes were repaired but not the register that carries the neighbour into the next
group. The check for odd tokens then fired and four files, among them two of the giant ones, were parsed twice: once fast, then again
in the slow mode. The output was right, so no comparison noticed. `cmp` now prints how many files left the fast path (0 of 3,954).
Ratios between two versions hid it because both had the fault.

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

## Where blocks could still pay: five giant files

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
