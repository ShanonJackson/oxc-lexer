# bitplane: can bit planes replace the byte-parallel passes of the skeleton?

Working notes. All timings are accepted runs of `tools/perf` (TAG=bitplane) on the shared Xeon (Sapphire Rapids class), code
built for x86-64-v3 (AVX2). Unit: core cycles per token of the parse stage. Lab copied from scratchpad/lab at 06:03.
"loops" = `bench` on pdf.mjs, vue.global.js, jquery.js; "project" = `project corpus/x`, 3,776 files, 16.48 M tokens.

## Answer so far (07:50 UTC, being refined)

- Yes, both byte passes can be written as boolean equations over planes. The parser `bits` does so and produces the lean tape
  (roles, links, depth, level) of `rdl` on all 3,954 corpus files.
- No, the cost does not drop by a factor on AVX2: `scan` + `roles` 4.6 -> 3.1-3.5 in the project, 3.65 -> 2.4 in loops, about 1.5x.
  What does not shrink: the transposition in (s2p) and out (p2s), the depth bytes, and everything per bracket or operator.
- The parser as a whole: project 9.9-10.7 against v3 11.1-11.5 and rd 20.2, that is 1.9-2.0x rd where v3 has 1.76x.

## Facts established first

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

## The parser `bits` (src/bits.rs, src/planes.rs, src/rb.rs)

Passes: `planes1` (kinds -> 8 planes -> events, depth, first class lane), `links` (closers find openers through an array by depth, as
v3), `openers` (one table lookup per opener or keyword), `planes2` (spreads the frame context by carry chains, computes every other
role and the level lane, writes roles back), `operators` (as v3), `marks`, `patches`.
- The frame context is spread with an addition: `fill(value at events, events)` gives every token the value of the last event before it.
  One 256-bit addition with carry (0.021) replaces the parity prefix by carry-less multiplication (0.050 on this machine, latency bound).
- Role numbers were renumbered so that the bits of a role are cheap to compute (src/rb.rs, `NORMB` maps back to roles.rs).

Correctness: `cmpall rd,bits`: 1257 + 1744 + 935 + 18 files, 21.03 M tokens, all the same as rd (roles, stored links, and the links
derived through lean.rs from my depth and level lanes), no refusal, no fallback. The parser does not validate.

## Timings

project corpus/x, version A (host 1.07): rd 20.24, rdl 20.18, v3 11.52 (1.76x), bits 10.69 (1.89x, 10-90% 1.82-1.94).
  passes v3:   scan 2.39, brackets 1.92, openers 2.69, roles 2.21, operators 1.55, marks 1.50, patches .07
  passes bits: planes1 1.79, links 2.05, openers 2.99, planes2 1.70, operators 1.55, marks 1.50, patches .07
By size of file (version A): >= 1.5 MB rd 19.84, v3 11.61, bits 10.83; 40 KB-1.5 MB rd 19.68, v3 10.66, bits 9.59 (2.07x);
  < 40 KB (avg 450 tokens) rd 19.24, v3 13.03, bits 11.58 (1.66x): the last block of 256 tokens is half empty.
loops, version A: bits 8.16/8.14/8.02, v3 9.00/8.45/8.48, rd 20.4.
After two fixes of the opener loop (below) loops: bits 7.80/7.43/7.30 (geomean 7.51; rd 20.37);
  planes1 1.24/1.28/1.24, links 1.30/1.40/1.48, openers 1.84/1.78/1.81, planes2 1.37/1.21/1.19, operators .75/.79/.73, marks .89/.73/.60.

## What was learned on the way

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

## Results of the second half (08:00-08:25 UTC; accepted runs unless said otherwise)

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

## Statistics that decide what is worth doing (corpus/x, per 1000 tokens)

openers and keywords visited 132.2; operators 113.4 (4.9 of them end more than 32 tokens away); marks 27.0 (var 14.8, return 9.6, new 1.9,
label .26, throw .34); declarations with commas 1.74; line break checks 1.75; patches .41; every other rare result < .4.
Leaf brackets 83.1 pairs, of these 23.5 with another bracket directly before or behind; pairs with something inside 41.7.
Far right sides (4.9 per 1000): 1.36 are one bracket, .81 begin otherwise, .46 are a function, .21 `x (...)`.

## Third part: what the planes taught about the leading design, in bytes (08:30-09:20 UTC)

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
