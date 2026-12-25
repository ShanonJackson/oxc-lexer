# bitplane: can bit planes replace the byte-parallel passes?

Final report, 12:00 UTC. All timings are accepted runs of `tools/perf` (TAG=bitplane) on the shared Xeon (Sapphire Rapids class).
Unit: core cycles per token of the parse stage (c/t). "project" = `project corpus/x`, 3,776 files, 16.48 M tokens, median of paired
rounds, 10-90% range in brackets. Code is built for x86-64-v3 (AVX2) unless it says AVX-512.

## 1. Answer

**They can replace them, but not at a fraction of the cost.** On AVX2 the plane version is 1.4 times cheaper than v3's byte passes and exactly
as cheap as good byte passes. With AVX-512 both get a quarter to a third cheaper in the project (the kernels alone almost half), and again
neither is ahead.

- Skeleton: `bits` replaces v3's `scan` + `roles` (4.4) by two plane passes (3.1-3.2). Whole parser 2.02x rd where v3 has 1.78x.
  The lean tape is the same as rd's on the whole corpus.
- Automaton parsers, whose first pass does the same kind of work: planes and bytes tie in both designs tried (v4k 7.62 / v4p 7.53;
  pdl 7.16 / pdp 7.34).
- AVX-512: planes of 512 beat 256-bit bytes by 0.2-0.3 c/t, but a byte version with `vpermb` ties with them (pdz 6.75, pdp 6.61).
- The expectation in the question was right about the logic: 291 operations per 256 tokens, 1.1 per token. What it left out: into planes 112,
  back to bytes 112, depth 128. And the opponent is not v3's scan but a table lookup, see section 3.
- On AVX2 none of my parsers beats the `vpa` agent's `pda` by more than the line-break bits are worth (section 4), and these are not free.
  With AVX-512, pdp and pdz save .6-.7 of pda's 7.33 c/t, .4 of it by the line-break bits.

## 2. Measurements

### Skeleton: v3 against `bits` and `bitse` (no validation in v3 and bits, no fallback, all lean lanes)

| corpus, host | rd | rdl | v3 | bits | bitse (with error plane) |
|---|---|---|---|---|---|
| x, 1.01 | 19.74 | | 11.03 (1.78x, 1.75-1.85) | **9.87 (2.02x, 1.99-2.03)** | 10.28 (1.93x, 1.88-1.96) |
| x, 1.02 | 20.16 | | 11.49 (1.75x, 1.69-1.83) | 10.04 (2.03x, 1.98-2.06) | |
| js, 1.03 | 20.26 | 19.23 | 11.34 (1.80x, 1.71-1.87) | 10.20 (2.00x, 1.84-2.10) | 10.60 (1.91x, 1.83-2.09) |
| min, 1.03 | 22.00 | 20.93 | 11.57 (1.95x, 1.84-1.96) | 9.68 (2.28x, 2.20-2.33) | 10.29 (2.19x, 2.10-2.23) |
| x, AVX-512, 1.06 | 20.11 | | 9.96 (1.98x, 1.92-2.04) | **8.19 (2.41x, 1.90-2.50)** | 8.51 (2.35x, 1.95-2.44) |
| x, AVX-512, 1.02 (older build) | 20.88 | | 10.60 (1.99x) | 8.68 (2.39x, 2.36-2.41) | |
| x, AVX-512, 1.04 (slow all over) | 21.31 | | 11.29 (1.90x) | 9.59 (2.22x, 2.15-2.25) | 9.92 (2.13x) |
| js, AVX-512, 1.04 | 21.14 | | 10.08 (2.05x) | 8.32 (2.50x, 2.37-2.61) | 8.76 (2.44x) |
| min, AVX-512, 1.03 | 22.74 | | 10.51 (2.17x) | 8.41 (2.68x, 2.54-2.81) | 8.90 (2.60x) |

Passes on x, AVX2 (host 1.02): v3 scan 2.32, brackets 1.83, openers 2.37, roles 2.09, operators 1.40, marks 1.34, patches .07;
bits planes1 1.64, links 1.87, openers 2.09, planes2 1.55, operators 1.40, marks 1.32, patches .06.
AVX-512 (host 1.06): planes1 1.10, links 1.56, openers 1.89, planes2 .94, operators 1.33, marks 1.29.

### Automaton parsers (validation included, no fallback; line-break bits of v4k, v4p, pdl, pdp, pdz are made outside the clock)

v4 = coordinator's `auto.rs` of 08:19, v4k = kinds as columns + line-break bits, v4j = v4k that reads the text for line breaks, v4p = v4k with
its first pass on planes. pda = the `vpa` agent's parser of 10:35, pdl = pda + line-break bits, pdp = pdl with its first pass on planes,
pdz = pdl with a 512-bit byte version of that pass.

| corpus, host | rd | |
|---|---|---|
| x, 1.03 | 20.41 | v4 9.04 (2.28x), v4k 7.84 (2.58x, 2.54-2.70), v4j 8.76 (2.37x) |
| x, 1.06 | 18.57 | v4 8.76 (2.13x), v4k 7.62 (2.43x, 2.41-2.46), v4p 7.53 (2.48x, 2.38-2.50) |
| js, 1.03 | 20.47 | v4 9.01 (2.25x), v4k 7.61 (2.70x), v4j 8.63 (2.37x), v4p 7.66 (2.66x) |
| min, 1.04 | 22.64 | v4 8.73 (2.57x), v4k 7.68 (2.92x), v4j 8.28 (2.70x), v4p 7.61 (2.98x) |
| x, 1.03 | 20.93 | pda 7.45 (2.83x, 2.77-2.89), **pdl 7.16 (2.93x, 2.89-3.02)**, pdp 7.34 (2.83x, 2.77-2.96) |
| js, 1.03 | 21.44 | pda 8.48 (2.54x, 2.38-3.01), pdl 7.54 (2.85x), pdp 7.50 (2.87x) |
| min, 1.03 | 23.43 | pda 7.18 (3.29x), pdl 6.74 (3.50x), pdp 6.73 (3.45x) |
| x, AVX-512, 1.06 | 19.72 | v4 8.73 (2.26x), v4k 7.89 (2.49x), v4p 7.37 (2.66x, 2.46-2.76) |
| x, AVX-512, 1.06 | 19.80 | pda 7.33 (2.69x, 2.68-2.74), pdl 6.92 (2.85x), **pdp 6.61 (2.97x, 2.92-3.01)**, pdz 6.75 (2.95x, 2.90-2.99) |
| js, AVX-512, 1.04 | 20.27 | pda 7.12 (2.87x), pdl 6.47 (3.11x), pdp 6.16 (3.31x), pdz 6.19 (3.26x) |
| min, AVX-512, 1.03 | 22.99 | pda 7.12 (3.20x), pdl 6.74 (3.38x), pdp 6.63 (3.47x), pdz 6.66 (3.44x) |

First pass alone (classify + settle), corpus/x:

| | AVX2 | AVX-512 build |
|---|---|---|
| pda, bytes, looks at the text for line breaks | 1.02 + .90 = 1.92 | .91 + .88 = 1.79 (256-bit bytes) |
| pdl, bytes, line-break bits | 1.00 + .44 = **1.44** | .93 + .41 = 1.34 (256-bit bytes) |
| pdp, planes, line-break bits | 1.35 + .14 = **1.49** | 1.00 + .14 = **1.14** (planes of 512) |
| pdz, bytes of 512 bits, line-break bits | | .82 + .27 = **1.09** |

With one file per round (pdf.mjs, 41 rounds): AVX2 pdl .87 + .46, pdp 1.20 + .23; AVX-512 pdl .75 + .42, pdp .61 + .22, pdz .55 + .34.
About .3-.4 c/t of the project numbers is therefore not computing but cold code, cold data and half empty last blocks.

### Kernels alone (warm, `bin/kern`, `auto/src/bin/kern6`), c/t
Into planes .158 with shuffles (.282 with movemask), back to bytes .152, neighbour shift .009, 256-bit addition with carry .021, parity of one plane
.050, depth as bytes from planes .249, depth as bit-sliced counters .677; for comparison depth by byte prefix sum .191.
First pass of v4 (geomean of 14 files): bytes 1.13 without line breaks, planes 1.08 with them; AVX-512 build 1.12 and .60.

## 3. Why there is no factor

- One plane operation handles 256 tokens but computes one two-input gate. One `pshufb` handles 32 tokens but computes eight arbitrary
  functions of four bits. An arbitrary function of four bits takes 5.2 gates on average (`bin/synth`, all 32,768 functions). So where a class
  decides, a byte register does as much work as a plane register or more. Planes win only where bytes waste bits: masks (0xFF/0x00), chains of simple
  conditions, events, spreading a context.
- Neighbours are free for bytes (an unaligned load) and cost five operations per plane on AVX2 (a shift by one across 256 bits). v4p needs twelve.
- The lexer delivers bytes and the next passes read bytes. The two conversions are 224 of 643 operations.
- The depth is a sum over tokens. Bit-sliced it costs 3.5 times a byte prefix sum.
- The rest of the skeleton is per event, not per token: `links`, `openers`, `operators`, `marks` are 6.5 of 9.9 c/t in `bits`.
- The model says the same for other processors (llvm-mca on the two loops, not measured there), cycles per 256 tokens, bytes / planes:
  Sapphire Rapids 179/224, Zen 3 167/209, Zen 4 184/243, Skylake 196/286, Haswell 227/309. The planes include the line breaks, the bytes do not.

Zen 3 has no GFNI (GCC and LLVM `-march=znver3` leave it off, WikiChip lists it from Zen 4 on), so AVX2 planes must be made with shuffles.

## 4. Going further

- **Event masks** come free with planes, as expected: no movemask, no compare. They replace v3's compares, not its loops over the events.
- **Context.** `fill(value at events, events)`, one 256-bit addition with carry, gives every token the value of the last event before it. It is 2.4
  times cheaper than the parity prefix by carry-less multiplication here and needs no pairing of toggles.
- **Declarators.** The first name behind `var` is a plane equation. Lists with commas (1.74 per 1000 tokens) stay scalar in `marks`.
- **Semicolon insertion.** "An operand starts behind a complete operand" is one more plane (`gaps`); 1.75 per 1000 tokens then need the line-break test.
- **Line-break bits** (one bit per token: a line ends in front of it) are worth .3-.45 c/t to pda on x, .65-.95 on js, .4 on min. Making them in a pass of
  its own costs .70 on x, .88-.94 on js, .34 on min (`nlcost`), so for pda it pays only if the lexer can do it for less than about .3. The lexer has LF and CR in its
  white-space lookup but keeps no mask of them. What it would cost there is not measured.
- **Validation.** 16 adjacency rules as an error plane (`bitse`) cost about .4 c/t on AVX2 (.38-.46 in planes2), .3 on AVX-512. No false alarm on 21 M corpus tokens. Of 1.9 M
  mutants with one token edit that rd refuses, tables + "two operands in a row" + planes catch 99.2%. What they miss is structure (declarator lists,
  targets of assignments, pairing of `else`, class heads), so this is no complete validation. The exact relation costs planes as much as bytes
  (estimate: 336 against 360 operations per 256 tokens; the `validate` agent measured 1.1-1.3 c/t for it in bytes).
- **What remains per bracket pair.** In `bits` 3.9 c/t (link + opener), about 13 cycles per opener, bound by latency. Leaves are 66.6% of the pairs.
  Resolving their roles in planes, too, and two interleaved opener streams would save about 1.4 c/t (estimate, not built): 8.4 is still behind pda.
  In pda only pairs longer than 12 tokens are left, 28.9 per 1000 tokens with two events each. Dropping the closers of near pairs in a
  second round of the carry trick would remove 12.8 of about 81 events, a third round .6 (`mine_far`): not worth it.
- **Fewer automaton steps.** If operands and `.name` chains, which a mask finds, became a property of the next token, 564 of 1000 steps would be left
  (js 570, min 541; `mine_units`). A step would need one more load and two more stores, the columns would multiply. I expect at most .3 c/t (4%) and
  did not build it. The `theory` agent's words of tokens promise more.

## 5. Correctness

- `bits`, `bitse`: roles, links, depth and level the same as rd's (`cmp`, `cmpall`) on x (3,920 files), js 11, min 9, small 14, 21.03 M tokens in all; nothing refused.
  AVX2 and AVX-512 builds of the final source.
- v4k, v4j, v4p and pdl, pdp, pdz: the same corpora, same trees, nothing refused. The AVX-512 builds of v4p, pdl, pdp and pdz passed all four, that of v4k x;
  v4j was only built for AVX2, pdz only exists for AVX-512.
- Mutants (1 to 3 random edits of tokens or line breaks, rd as judge): v4k/v4j/v4p 8.0 M mutants, 1.08 M valid: nothing accepted that rd refuses, no other
  role, the same verdicts as v4. pdl, pdp 3.9 M mutants, 511,141 valid: nothing accepted that rd refuses, no other role; pdl has pda's verdict everywhere, pdp
  differs on 3 valid ones, which it accepts and pda refuses. pdz (3.1 M, 407,388 valid): pda's verdict everywhere.
- `bits` does not validate and inherits v3's wrong trees outside of the corpus: 1,088 of 713,133 valid mutants (.15%; v3 1,080).

## 6. Tried without success

- Depth as bit-sliced counters (.677), parity by carry-less multiplication (.050 against .021 for the addition).
- Planes in the first pass of the automaton parsers on AVX2: ties (twice).
- Links with two stores per event instead of three: 2.4 times slower, the address of the second store is known too late.
- Merging opener results into the role lane: no effect. Huge pages for the arena: no effect. Table columns in groups: +8% hot lines.
- Error plane as a full validation: misses structure, see above.
- Dropping closers of near pairs in more rounds: refuted by counting. Folding operands into the next step: too little expected.
- Seen on the way: a plane parser is worse on small files (v4p 11.10 against 10.65 below 40 KB) because its last block is half empty and its code is
  larger, and better on large ones (7.36 against 7.73 above 1.5 MB).

## 7. Not proven

- Nothing was measured on AMD, on older Intel processors or on NEON.
- The cost of line-break bits inside the lexer; the gain of leaf pairs in planes and of interleaved openers; the gain of folded operands.
- That .3-.4 c/t of the first pass are cold effects is a difference between two kinds of runs, not a separate measurement.
- pdl, pdp and pdz were not checked against test262 or by the `oracle` agent's tools.

## 8. Wrong or missing in shared material

- `case a, b:` is valid, but v3, v4 and pda take it for an error (they would fall back). So are labels like `of:`, `from:`, `async:` for v4 and pda
  (v3: only `async:`) and `await` as a name in scripts for all of them (`cases/run_cases.sh`).
- v3 gives a wrong tree for `return` + line break + `function g() {}` or `{ .. }`, for some templates and `(` on a new line behind a statement without semicolon,
  and for `await` as a name. The corpus has none of these.
- The lab's rd of 06:03 accepted garbage as import and export names (`import * as ; from`) and behind `new .`; the current one refuses it in import and export lists.
- `LEAN_LINK` lacks CASE although lean.rs reads the `link` of `case`. v3's `marks` computes a `find` for RETURN and THROW that nobody uses.
- `project` pads the kinds right before the clock starts, so every parser finds them in the caches.
- `perf` can accept a run that is visibly disturbed (rd 23 to 33, or 31 as maximum). Look at min and max. Absolute numbers of accepted runs differ by up to
  8%, ratios by up to 4% (one of my AVX-512 runs by 8%).
- The repository holds 63 untracked `default_*.profraw` files (in 12 crates, 08:59:04). They are not mine; `oracle/tools/coverage.sh` and
  `rdmax/tools/pgo.sh` build with profiling. I left them where they are. They must not get into a commit.
- `bench` shows the shortest single interval per pass, which means nothing for parsers that work in chunks. Use `project` on one file.

## 9. How to reproduce (in this folder; H = tools/heavy, P = tools/perf)

- Skeleton: `$H cargo build --release`; `ONLY=rd,bits,bitse $H ./target/release/cmp corpus/x`; `TAG=.. ONLY=rd,v3,bits,bitse PASSES=v3,bits,bitse
  ROUNDS=7 $P ./target/release/project corpus/x`. AVX-512: `./b512.sh wide`, then `target/wide512`. Test of the 512-bit helpers: `bin/check512`.
- v4 family: `cd auto; cp mine/codes.rs mine/classk.rs src/; python3 mine/make_autok.py; python3 mine/make_autop.py; $H cargo build --release` (sources in `auto/mine`).
- pda family: `cd pda; python3 mine/planep.rs.py; python3 mine/make_pdp.py; $H cargo build --release`; for AVX-512
  `RUSTFLAGS="-C target-cpu=sapphirerapids --cfg wide512" HEAVY_MAX=100 $H cargo build --release --target-dir target/wide512`. `make_pdp.py` rebuilds
  `src` from `snapshot_1035`.
- Mutants: `SECS=45 SHOW=6 ONLY=rd,pda,pdl,pdp $H ./target/release/mutk corpus/x corpus/small`. Catch rate of the error plane: `bin/catch`; false alarms: `bin/alarms`.
- Formulas: `$H ./target/release/synth "name: 0 2 4 | 1 3"`. Counts: `bin/stats`, `pda/src/bin/mine_far.rs`, `mine_units.rs`. Model: `mca2.sh`.
- The build folders other than `target/release` and `pda/target/release` were deleted to stay under 2 GB.

---

# Appendix: working notes in the order they were written (07:50 to 11:05 UTC)

## bitplane: can bit planes replace the byte-parallel passes of the skeleton?

Working notes. All timings are accepted runs of `tools/perf` (TAG=bitplane) on the shared Xeon (Sapphire Rapids class), code
built for x86-64-v3 (AVX2). Unit: core cycles per token of the parse stage. Lab copied from scratchpad/lab at 06:03.
"loops" = `bench` on pdf.mjs, vue.global.js, jquery.js; "project" = `project corpus/x`, 3,776 files, 16.48 M tokens.

### Answer so far (07:50 UTC, being refined)

- Yes, both byte passes can be written as boolean equations over planes. The parser `bits` does so and produces the lean tape
  (roles, links, depth, level) of `rdl` on all 3,954 corpus files.
- No, the cost does not drop by a factor on AVX2: `scan` + `roles` 4.6 -> 3.1-3.5 in the project, 3.65 -> 2.4 in loops, about 1.5x.
  What does not shrink: the transposition in (s2p) and out (p2s), the depth bytes, and everything per bracket or operator.
- The parser as a whole: project 9.9-10.7 against v3 11.1-11.5 and rd 20.2, that is 1.9-2.0x rd where v3 has 1.76x.

### Facts established first

- Zen 3 has NO GFNI (GCC 13 and LLVM 18/21 `-march=znver3` leave it off, WikiChip lists it from Zen 4 on). It has
  256-bit VPCLMULQDQ (uops.info: 4 uops, one per 2 cycles, latency 4), `vpmovmskb ymm` one per cycle, fast PEXT/PDEP.
  So planes have to be made with shuffles + bit swaps or with movemask.
- Primitive kernels (bin/kern, pdf.mjs, 32768 tokens, min over 200 runs, each checked against a naive version), cycles/token:
  s2p by movemask 0.282, s2p by shuffles 0.158, p2s 0.152 (0.178 when merged into an existing lane, 4 planes 0.139),
  parity of one plane 0.050 (latency bound), 256-bit add with carry 0.021, neighbour shift 0.009,
  depth as byte lane from two planes 0.249, depth as 7 planes + p2s 0.677.
  For comparison v3's building blocks: kind -> class table 0.449, byte prefix sum 0.191, flatten of all brackets 0.265.
- Corpus statistics (bin/stats, 16.5M tokens): 12.5% of tokens open a bracket (`?` and `case` included), 66.6% of these are
  leaves (no bracket inside), 84% have height <= 2. Leaves are short: 48% end within 2 tokens, 75% within 4, 93% within 8.
  11.3% of tokens are operators with a right side; 54% of them end 2 tokens later, 67% within 4, 91% contain only leaves.

### The parser `bits` (src/bits.rs, src/planes.rs, src/rb.rs)

Passes: `planes1` (kinds -> 8 planes -> events, depth, first class lane), `links` (closers find openers through an array by depth, as
v3), `openers` (one table lookup per opener or keyword), `planes2` (spreads the frame context by carry chains, computes every other
role and the level lane, writes roles back), `operators` (as v3), `marks`, `patches`.
- The frame context is spread with an addition: `fill(value at events, events)` gives every token the value of the last event before it.
  One 256-bit addition with carry (0.021) replaces the parity prefix by carry-less multiplication (0.050 on this machine, latency bound).
- Role numbers were renumbered so that the bits of a role are cheap to compute (src/rb.rs, `NORMB` maps back to roles.rs).

Correctness: `cmpall rd,bits`: 1257 + 1744 + 935 + 18 files, 21.03 M tokens, all the same as rd (roles, stored links, and the links
derived through lean.rs from my depth and level lanes), no refusal, no fallback. The parser does not validate.

### Timings

project corpus/x, version A (host 1.07): rd 20.24, rdl 20.18, v3 11.52 (1.76x), bits 10.69 (1.89x, 10-90% 1.82-1.94).
  passes v3:   scan 2.39, brackets 1.92, openers 2.69, roles 2.21, operators 1.55, marks 1.50, patches .07
  passes bits: planes1 1.79, links 2.05, openers 2.99, planes2 1.70, operators 1.55, marks 1.50, patches .07
By size of file (version A): >= 1.5 MB rd 19.84, v3 11.61, bits 10.83; 40 KB-1.5 MB rd 19.68, v3 10.66, bits 9.59 (2.07x);
  < 40 KB (avg 450 tokens) rd 19.24, v3 13.03, bits 11.58 (1.66x): the last block of 256 tokens is half empty.
loops, version A: bits 8.16/8.14/8.02, v3 9.00/8.45/8.48, rd 20.4.
After two fixes of the opener loop (below) loops: bits 7.80/7.43/7.30 (geomean 7.51; rd 20.37);
  planes1 1.24/1.28/1.24, links 1.30/1.40/1.48, openers 1.84/1.78/1.81, planes2 1.37/1.21/1.19, operators .75/.79/.73, marks .89/.73/.60.

### What was learned on the way

- Store forwarding: a load of 2 bytes over a byte that has just been stored waits for the store to reach the cache (~19 cycles). The opener
  loop did this whenever two brackets are neighbours. Two single-byte loads: openers 2.34/2.53/2.75 -> 2.01/2.09/2.24 in loops.
- One table of 16 bits per entry (role, class for the closer, context) instead of three byte tables: 2.05 -> 1.8 in loops.
- Links with two stores per event (the second to a place chosen by a conditional move) are 2.4 times slower than with three stores
  (3.0-3.5 against 1.25-1.35): the next load from the array cannot start before the address of the store is known.
- Merging the lane of opener results into the role lane: no effect (< 1%).
- The opener loop is bound by latency: 41 instructions per event, about 13 cycles; the chains are the context by depth and the class
  written at a closer that the next opener reads (`) {`).
- `flatten_sparse` mispredicts: the number of events per word varies (mean 7.2 operators per 64 tokens).

- Two-store links, combined tables etc. see above; "leaf brackets in planes" was only counted, not built.

### Results of the second half (08:00-08:25 UTC; accepted runs unless said otherwise)

Final AVX2 build of `bits`, lean lanes complete, no validation, no fallback:
- corpus/x (host 1.02): rd 20.16, v3 11.49 (1.75x, 1.69-1.83), bits 10.04 (2.03x, 1.98-2.06).
  passes v3: scan 2.32, brackets 1.83, openers 2.37, roles 2.09, operators 1.40, marks 1.34, patches .07
  passes bits: planes1 1.64, links 1.87, openers 2.09, planes2 1.55, operators 1.40, marks 1.32, patches .06
- the same with rdl (slow host 1.08): rd 19.64, rdl 18.75, v3 10.97 (1.79x), bits 9.64 (2.04x, 2.01-2.20)
- corpus/js (slow host 1.08): rd 21.37, rdl 20.58, v3 11.63 (1.83x), bits 10.28 (2.08x, 1.97-2.12)
- corpus/min (slow host 1.08): rd 22.93, rdl 22.04, v3 12.22 (1.90x), bits 10.42 (2.21x, 2.07-2.36)

AVX-512 (`b512.sh`), corpus/x:
- all parsers compiled for sapphirerapids, planes still 256 wide (slow host 1.09): rd 20.82, v3 10.54 (1.97x), bits 9.41 (2.23x)
- planes 512 wide with GFNI (host 1.02): rd 20.88, v3 10.60 (1.99x), bits 8.68 (2.39x, 2.36-2.41);
  planes1 1.13, links 1.80, openers 1.95, planes2 .92, operators 1.35, marks 1.34
- loops: AVX2 bits 7.93; AVX-512VL 7.35; 512-bit planes 6.38 (planes1 .65, planes2 .55-.70, i.e. half of AVX2)

Coordinator's automaton parser `v4` in my copy (project, host 1.05): 9.40; its scan 3.12 = classify 1.89 + settle 1.42;
automaton 3.58, marks .52, ends 1.03, far .95, looks .27.
Table cache lines with columns by the lexer's kind (keywords minus 32) instead of by class: 90% of a file's accesses
106 -> 114 lines, 99% 259 -> 281, all 430 -> 464 (`auto/src/bin/folded.rs`). So the class lookup could be dropped.

### Statistics that decide what is worth doing (corpus/x, per 1000 tokens)

openers and keywords visited 132.2; operators 113.4 (4.9 of them end more than 32 tokens away); marks 27.0 (var 14.8, return 9.6, new 1.9,
label .26, throw .34); declarations with commas 1.74; line break checks 1.75; patches .41; every other rare result < .4.
Leaf brackets 83.1 pairs, of these 23.5 with another bracket directly before or behind; pairs with something inside 41.7.
Far right sides (4.9 per 1000): 1.36 are one bracket, .81 begin otherwise, .46 are a function, .21 `x (...)`.

### Third part: what the planes taught about the leading design, in bytes (08:30-09:20 UTC)

`auto/` is my copy of the lab as of 08:19 with two variants of the automaton parser `v4`:
- `v4k`: the automaton's columns are the lexer's kinds, renumbered by `code(kind) = kind - OFF[kind >> 4]` to 120 columns, so that the
  kind -> class lookup (table of 256 bytes) disappears; and the line breaks are taken from a bit per token "a line ends in front of it"
  that the lexer would have to deliver. In the experiment the bits are made outside the clock.
- `v4j`: the same, but line breaks are read from the text as in `v4`.
Both give the same trees as rd on corpus/x (3,920 files), js, min, small: 0 differ, 0 refused, 0 accept more.

project corpus/x, host 1.03: rd 20.41, v4 9.04 (2.28x, 2.20-2.34), v4k 7.84 (2.58x, 2.54-2.70), v4j 8.76 (2.37x, 2.26-2.38).
An earlier run, host 1.03: rd 19.47, v4 8.99 (2.17x), v4k 7.89 (2.45x), v4j 8.79 (2.21x).
  scan: v4 2.83, v4k 1.69, v4j 2.53; automaton 3.48/3.43/3.45, marks .49, ends 1.00, far .90, looks .33 are the same in all three.
  split of the scan (two time stamps per 1024 tokens): classify 1.51 (v4k), 1.46 (v4j); settle .45 (v4k), 1.25 (v4j); lab's v4 1.89 and 1.42.

The class pass alone (`bin/kern4`, least time over many runs): 1.00-1.10 c/t on pdf.mjs, vue, jquery, d3; antd.js 1.33 (many computed
keys `[x]: v`), about 80 vector ALU operations and 110 instructions per 32 tokens. llvm-mca puts the ports at 26.9 cycles per 32 tokens
(sapphirerapids) and 26.2 (znver3), i.e. .84 c/t.

#### v4p: the first pass of the automaton parser on bit planes (09:20-10:15 UTC)

`auto/mine/planek.rs`: 256 kinds -> 8 planes -> all refinements by neighbours and by line breaks (names behind `.`, keywords as keys,
free colons, names in front of `:`, `(`, `=>`, labels behind `break`, `from`, `return`/`yield`/`++` with a line break, errors, escaped
variants of names, strings and numbers) -> 7 planes of code + 1 plane "changes the depth" -> bytes. One shuffle on the low four bits of the
code then gives +1/-1 and a prefix sum the depth. Only `) =>` and the words `async` and `of` are left for a scalar loop.
The columns of the table are renumbered (`auto/mine/pcodes.rs`, 128 columns) so that planes can compute them with few operations.
Same trees as rd on corpus/x, js, min, small, also in the 512-bit build (js, min, small).

Kernel alone, least time over 60 runs (`auto/src/bin/kern6`, geomean of 14 files), cycles/token:
  bytes (without line breaks) 1.13, planes of 256 (with line breaks) 1.08; AVX-512 build: bytes (256 bit) 1.12, planes of 512 0.60.
  The plane loop has 820 instructions per 256 tokens, 643 of them vector ALU operations (llvm-mca: 230 cycles, measured 264):
  into planes 112, back to bytes 112, depth 128, logic 291 (12 neighbour shifts of 5 operations among them).
project corpus/x, AVX2, host 1.06: rd 18.57, v4 8.76 (2.13x), v4k 7.62 (2.43x), v4p 7.53 (2.48x). Scan 2.69 / 1.57 / 1.63.
  another run, host 1.01: rd 19.82, v4 9.13 (2.16x), v4k 8.02 (2.47x), v4p 8.03 (2.49x).
project corpus/x, everything built for sapphirerapids, planes of 512, host 1.02: rd 20.42, v4 9.10 (2.26x), v4k 8.28 (2.50x),
  v4p 7.58 (2.69x, 2.61-2.82); scan v4k 1.72, v4p 1.00. (An earlier run with rd between 23 and 33 was thrown away as disturbed.)
By size of file (AVX2; v4k/v4p): below 40 KB 10.65/11.10 (the last block is half empty), 40 KB to 1.5 MB 7.35/7.19, above 7.73/7.36.

Line-break bits (`auto/src/bin/nlcost`): made in a pass of its own from the text and two bitmaps (first bytes of tokens, bytes between
tokens), 64 bytes at a time: line breaks inside a gap carry through the rest of the gap (one addition with carry) onto the next token,
PEXT packs them into a bit per token. All bits right on 3,920 files. With the text in the caches 0.68-0.70 cycles/token on corpus/x,
0.88 js, 0.34 min; inside the lexer, which has the text and the token starts in registers, it should be less (not measured).
It saves the parser 0.9 (v4j 8.76 against v4k 7.84). So the net gain is at least 0.2 cycles/token.

Mutants (`bin/mutk`: one to three edits of tokens or line breaks in small corpus files, lexed again, rd as judge): 8.0 M mutants with 1.08 M
valid ones: v4, v4k, v4j and v4p accept nothing that rd refuses, give the same roles wherever they accept, refuse 1.7% of the valid ones
(fallback) and agree with each other on every verdict. (The first version of v4p took `as` behind `continue` in `export {continue as x}` for
a label; found this way, fixed.)

### Fourth part: an error plane, and the planes inside the fastest AVX2 design (10:15-11:05 UTC)

#### Error plane (`bitse` = `bits` + one plane of errors)
Rules about neighbours and frames in `planes2` (16 rules, `check` in src/bits.rs), plus a cold scalar look at the 1.3 odd tokens per 1000.
- No false alarm on 21,030,987 corpus tokens.
- One token edit per mutant, 1,896,958 mutants that rd refuses: opener tables see 42.1%, "two operands in a row" 34.2%, the planes 31.5%,
  all together with the import/export patches 99.2% (delete 99.5, double 99.6, swap 99.8, insert 99.1, replace 98.0).
  False alarms on 358,028 valid mutants: 263 (.07%), nearly all keywords as names in import/export lists (my older rd is lax there) or `let` as a name.
- What it misses is structure, not adjacency: `var a.b`, `var a, f(x)`, `const a` without initializer, assignment to something that is no
  target, `else` without `if`, class heads, `export default :`. So it is NOT a complete validation.
- Cost, corpus/x, host 1.01, 7 rounds: rd 19.74, v3 11.03 (1.78x, 1.75-1.85), bits 9.87 (2.02x, 1.99-2.03), bitse 10.28 (1.93x, 1.88-1.96).
  planes2 1.54 -> 1.98, everything else equal. 183 more boolean operations per 256 tokens, 344 more instructions (registers spill).
- bits on valid mutants (713,133): refuses 6,013, other roles than rd on 1,088 (.15%); v3 5,992 and 1,080. Both take a template or `(` on a
  new line behind a statement without semicolon wrongly, `return` + line break + `function`, `await` as a name, class members named by keywords.
  `bits` inherits the defects of v3's rules; it adds 97 verdicts of its own.

#### `synth`: smallest formulas
`bin/synth` finds the smallest formula over four planes for a set of kinds with don't-cares. All 32,768 functions of four inputs (up to
complement) in 12 ms; number of functions by two-input operations 0..7: 4, 30, 228, 1237, 5312, 12092, 12320, 1544.
So an arbitrary function of four bits needs 5 to 6 operations. One `pshufb` computes eight of them for 32 tokens, i.e. 32 functions x tokens per
bit of register width, where a plane operation does 1/5.5. This is why bytes keep up.

#### pdl and pdp: line-break bits and planes in the `vpa` agent's `pda` (`pda/`, snapshot of 10:35)
pdl = pda with a given line-break bit per token instead of looking at the text; pdp = pdl with the first pass on planes (`pda/mine/planep.rs`,
derived from v4p's). All outputs of both are equal to rd on corpus/x (3,920 files), js, min, small, also in the 512-bit build.
Mutants: 3,918,746 that lex, 511,141 valid: nothing accepted that rd refuses, no other roles, pdl = pda on all of them, pdp differs on 3
(accepts `from` + line break + `:` where pda refuses).
AVX2, line-break bits made outside the clock, validation included, no fallback used:
- corpus/x host 1.03: rd 20.93, pda 7.45 (2.83x, 2.77-2.89), pdl 7.16 (2.93x, 2.89-3.02), pdp 7.34 (2.83x, 2.77-2.96)
  classify + settle: pda 1.02 + .90, pdl 1.00 + .44, pdp 1.35 + .14
- corpus/js host 1.03: rd 21.44, pda 8.48 (2.54x), pdl 7.54 (2.85x), pdp 7.50 (2.87x); 1.09 + 1.04, 1.08 + .40, 1.36 + .13
- corpus/min host 1.03: rd 23.43, pda 7.18 (3.29x), pdl 6.74 (3.50x), pdp 6.73 (3.45x); 1.06 + .73, 1.03 + .32, 1.46 + .10
All compiled for sapphirerapids, planes of 512, corpus/x host 1.02: rd 19.71, pda 7.39 (2.67x, 2.63-2.72), pdl 6.93 (2.84x, 2.65-2.92),
  pdp 6.75 (2.95x, 2.87-3.00); classify + settle .92 + .88, .92 + .41, .96 + .14.
So: on AVX2 planes and good bytes tie for the third time; the line-break bits are worth .3 (net of making them: nothing on x, more on js).
