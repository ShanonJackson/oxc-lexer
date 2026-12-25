# vpa: a table-driven visibly pushdown automaton with interleaved streams

Status: work in progress (notes are kept here as they come up).

## 1. Is the core assumption right? (micro kernels, before any grammar)

`src/bin/micro.rs`, `micro2.rs` (Rust) and `micro3.rs` + `gen/micro3.py` (exact assembly) run the bare step over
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

## 2. Version 1 (src/vpa): complete, correct, only as fast as the skeleton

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

## 3. Version 2 (src/pda), in progress

Kinds as columns of the table (no translation for most tokens), a grammar without "= behind an operator", ends stored as
one byte per token plus a short list of far ones, chunks that stay in the cache.
