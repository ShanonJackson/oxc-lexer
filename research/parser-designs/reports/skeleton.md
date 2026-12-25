# How fast can the skeleton parser get with AVX2 only?

Status: work in progress. Numbers below come only from accepted `tools/perf` runs.

## Baseline (copy of the lab, unchanged v3)

`project`, cycles per token of the parse stage, parse only, no validation, no fallback included:

| run | rd | v3 | speed |
|---|---|---|---|
| corpus/x (3,776 files, 16.48M tokens) | 19.26 | 11.02 | 1.74 (1.71-1.79) |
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

## Attempts

Measured with `bin/duel` (tight pairing against v3 or v5_0 on corpus/x, median of per-round ratios).

| # | change | time against the version without it | verdict |
|---|---|---|---|
| 1 | v4: all passes in blocks of 1,024 tokens, three stages one block apart | 1.034 (1.018-1.049) | no gain |
| 1a | same, 512 tokens | 1.067 | no |
| 1b | same, 2,048 tokens | 1.048 | no |
| 1c | same, 4,096 tokens | 1.008 (0.993-1.019) | even |
| 1d | same code, whole file as one block | 1.051 (1.045-1.070) | the bookkeeping costs 5%, locality wins it back |
| 2a | marks: `var` in a loop of its own, `return` without a search | 0.974 (0.959-0.980) | keep |
| 2b | operators: first batch of 12 positions per 64 tokens instead of 4 | 0.978 (0.970-0.988) | keep |
| 2c | operators: right sides beyond 32 tokens in a second loop | 1.001 (0.985-1.016) | no gain |
| 2d | 2a + 2b + 2c | 0.973 (0.963-0.978) | keep 2a + 2b |

## Where blocks could still pay: five giant files

Five files of 3 MB and more hold 4.65M of the 16.48M tokens (28%). There the lanes (about 11 bytes per token)
leave the 2 MB L2: in one run v3 needed 11.83 cycles/token, v4 in blocks of 4,096 tokens 11.06 and the same code
unblocked 12.39. In another run v3 took 18.2 on these files, so their cost depends on how fast the shared L3
happens to be. On the other 82 files above 60 KB blocks gain nothing (1.04 against v3).

## How often the special cases occur (corpus/x, per 1,000 tokens)

Opener loop events 132, of these rare paths about 2; operators 113 (a right side beyond 32 tokens 5.8);
`var let const` 14.8; `return` 9.6; `new` 1.95; `function` 6.15; colon 25.9; comma 74; `;` 55; `?` 4.1;
`] :` 1.34; `++ --` 1.36; gaps (missing semicolon or modifier) 1.73; keyword as a key 0.048; `x : y :` 0.024;
odd `let` 0.001; `function *` 0.003; keyword after a dot 0.000 (the lexer delivers an identifier there).
