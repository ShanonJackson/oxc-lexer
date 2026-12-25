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

## 3. Version 2 (src/pda): complete, correct, faster than the skeleton

Kinds as columns of the table (no translation for most tokens), exact cutting with reset tables, a grammar that also
knows what stands behind an operator, ends stored as one byte per token plus a short list of far ones, chunks that stay
in the cache, an assembly step of 8 instructions. Generated from `src/pda/grammar.txt`: 13,373 nodes, 3,394 states before
merging, 2,469 after, 62 special roles.

**Correctness (first complete state, copy in `v2a/`).** `cmpall rd,pda`: 3,954 files, 21,030,987 tokens: all the same,
0 differ, 0 refused, 0 accepted more, all derived links included. Not fuzzed at that point.

**First complete state, project corpus/x** (accepted, host 1.03, 5 rounds; validation and all lanes included, no fallback
needed; `v4` is the lead's parser from the 07:58 snapshot, measured in the same binary):

| rd    | v3                      | v4                     | pda                    | lexer |
|-------|-------------------------|------------------------|------------------------|-------|
| 19.93 | 11.29 (1.75, 1.69-1.84) | 9.22 (2.18, 2.07-2.26) | 8.46 (2.36, 2.28-2.45) | 30.27 |

By size of file and pass (cycles/token):

| files        | rd    | v4    | pda          | classify | settle | cut  | automaton | split | ends | far  | looks |
|--------------|-------|-------|--------------|----------|--------|------|-----------|-------|------|------|-------|
| all          | 19.93 | 9.22  | 8.46 (2.36x) | 1.03     | 1.46   | 0.95 | 2.56      | 0.63  | 0.69 | 0.93 | 0.21  |
| up to 6 KB   | 18.51 | 13.63 | 12.97 (1.42x)| 1.87     | 1.51   | 2.79 | 5.12      | 1.09  | 1.09 | 1.49 | 0.50  |
| 60 to 600 KB | 21.54 | 8.31  | 7.67 (2.79x) | 0.92     | 1.03   | 0.88 | 2.53      | 0.55  | 0.64 | 0.87 | 0.18  |
| above 2 MB   | 20.38 | 9.67  | 8.97 (2.27x) | 1.09     | 1.87   | 0.83 | 2.27      | 0.64  | 0.64 | 0.94 | 0.08  |

**Where the time goes against my estimate (5.5)**
* settle 1.46 instead of 0.2: 19 events per 1,000 tokens, about 75 cycles each, growing with the size of the file.
* cut 0.95: about 2,290 cycles per cut; 4.2 open frames, 27.7 blocks looked at, 43.5 table steps per cut; 1.5 of the 4.2
  frames have no token that fixes the state. Worst 1,363 steps (long `var a, b, c` lists).
* automaton 2.56 instead of 2.0. Simulated (`cachesim`, six big files, 48 KB/12 ways): 30 table misses per 1,000 tokens
  with 2,469 states, 22 without the `tight` contexts, 21 without `Cases` too; 63 per 1,000 from the windows, which cannot be
  avoided. 1,040 table entries (548 cache lines) cover 99% of all steps; only 497 states ever occur.

**Step loop alone, real chunks** (`kernbench`, 201 chunks of corpus/js and corpus/min, stacks ready, 0 wrong roles;
accepted, host 1.03; cycles/token): one token per stream and round 2.13, two 2.04, two with a joint store 2.06, four 2.37,
with prefetching 2.05-2.07, four streams and then the other four 2.70.

**Instructions per token** (antd.js / antd.min.js): pda 21.4 / 21.4 (kernel 8.0, far 3.1, classify 2.9, ends 1.8,
settle 1.8, split 1.6, cuts 0.7-1.1, colons 0.7), v4 23.7 / 23.3, v3 25.6 (from the ledger).
