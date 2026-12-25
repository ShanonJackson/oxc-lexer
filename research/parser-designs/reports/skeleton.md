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

## Machine facts (bin/micro, accepted run)

| fact | cycles |
|---|---|
| store, all to one cache line | 0.50 |
| store, alternating between lines | 0.99 |
| `vpblendvb ymm`, throughput | 1.00 |
| `vpshufb ymm`, throughput | 0.50 |
| `vpand ymm`, throughput | 0.33 |
| byte store followed by a word load over it | 18.8 latency |

A blend costs as much as two shuffles or three logic operations here. On Zen 3 it is one micro-op
(from published tables, not measured), so removing blends helps this machine more than the owner's.

## Attempts

| # | change | effect | verdict |
|---|---|---|---|
| 1 | v4: all passes in blocks of 1,024 tokens, three stages one block apart | 1.034x the time of v3 (1.018-1.049) | no gain |
| 1a | same, 512 tokens | 1.067x | no |
| 1b | same, 2,048 tokens | 1.048x | no |
| 1c | same, 4,096 tokens | 1.008x (0.993-1.019) | even |
| 1d | same code, whole file as one block | 1.051x (1.045-1.070) | shows the bookkeeping costs 5% and locality wins it back |

Measured with `bin/duel` (tight pairing against v3 on corpus/x).
