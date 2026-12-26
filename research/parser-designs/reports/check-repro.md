# repro: repeat the numbers

S = `$S`, R = `S/verify/repro`. `R/repo` is my clone (commit f7fd3c0f). In it `bench/src/main.rs` is patched to print the lexer's time per design
(original: `R/main.rs.original`) and `crates/oxc_lexer_patched` is a copy of the lexer with `all.patch`. Raw output of every timing: `R/out/<name>.txt`; what `perf` said about each: `R/out/log`.
All timings went through `TAG=verify-repro S/tools/perf`, everything else through `S/tools/heavy`. `oxc_parser` was never timed.

## In short

- The page's tables repeat. In quiet runs every ratio of the main table is within 5 % of the page, but for minified code, where the page is 5 to 13 % too low for the automatons. The largest difference anywhere else is
  `joined-lazy` on the files kept aside, 2.69x against 2.88x (my two runs there had a slow lexer, so they count as disturbed).
- Four things the page does not say change conclusions. The tolerance of 5 % is wrong for the automatons (-22 % to +11 % within the page's own five builds). Their lead is gone on files up to 60 KB when the tool does
  something else between two files (2 MB of other memory are enough). They need 0.35 to 0.69 s to start in every process. And the fastest one does not write the tree that the page describes.

## Tools of mine

- `R/seeds.sh "<seeds>" <arguments of bench> [-- ..]` runs `R/bins/bench.s101` to `s105` (functions in random order), `python3 -I R/sum2.py R/out/<name>.txt` sums up.
  The builds: README's command with `RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld -C link-arg=-Wl,--shuffle-sections=.text*=<seed>"`. `-fuse-ld=lld` is needed, `.cargo/config.toml` of the
  repository turns lld off.
- `R/own`: my own timing program, shares nothing with `bench`. One process per parser and round, parsers and files in random order, every file once. `drive <rounds> <parsers> [options] <paths>`,
  `cold <rounds> <parsers> <file>`, `forked ..` (tables made in the parent process), `mem`. Options: `--clock whole` (one clock around everything), `--between <KB>` (other work between two files: that much memory
  read and written, two other files lexed and walked), `--threads`, `--passes`, `--unwarmed`, `--sorted`, `--kind js|min|ts|tsx|dts`, `--min/--max <bytes>`. Binaries in `R/bins/own.*`; to rebuild:
  `R/own/build.sh <name> <target-cpu>`.
- `python3 -I R/perbuild.py`: every accepted run of the main table, sorted by the lexer's speed. `R/spread.py`: how far they lie apart. `R/gauge.py`: only those with a fast lexer.
- `R/lex2`: the lexer with and without the patches in one program.

## 1. Build and --check

README's build (`--offline`) takes 98 s, no error. `--check` on the fetched folders: 3,869 + 51 + 5,782 + 1,248 + 6,301 files, all designs the same trees, nothing refused, nobody falls back. The same without
`--features unstable`. `--check` on the JavaScript kept aside: 17,429 + 1,417 files, no different tree; `joined` needed recursive descent in 2 + 4 = 6 files of 18,846, exactly the page's number.
`tools/check.sh 5 1 vue-3.4.21 maplibre-gl-6.23.1`: runs, no wrong tree, nothing accepted that recursive descent refuses.

## 2. The main table and its uncertainty

13 accepted runs of JavaScript (5 of the coordinator, 8 of mine, 10 layouts), 10 of TypeScript. "Quiet" = the lexer was within 8 % of its best on the same files.

| times recursive descent | page | median of all runs (lowest to highest) | quiet runs only |
|---|---|---|---|
| js automaton | 2.07 | 2.08 (1.77 to 2.16) | 2.10 (2.06 to 2.16) |
| js joined | 2.51 | 2.57 (2.37 to 2.69) | 2.62 (2.51 to 2.69) |
| js joined-lazy | 2.83 | 2.86 (2.57 to 3.00) | 2.90 (2.83 to 3.00) |
| js threaded-ts | 1.75 | 1.74 (1.67 to 1.78) | 1.75 (1.71 to 1.78) |
| js single, not on the page | - | 2.43 (2.08 to 2.52) | 2.46 (2.37 to 2.52) |
| min automaton | 2.19 | 2.19 (1.92 to 2.36) | 2.29 (2.16 to 2.36) |
| min joined | 2.63 | 2.87 (2.47 to 3.06) | 2.98 (2.87 to 3.06) |
| min joined-lazy | 2.93 | 3.09 (2.62 to 3.32) | 3.25 (3.09 to 3.32) |
| min threaded-ts | 1.85 | 1.85 (1.75 to 1.89) | 1.85 (1.81 to 1.88) |
| ts threaded-ts | 1.46 | 1.45 (1.38 to 1.48) | 1.45 (1.43 to 1.48) |
| ts automaton | 1.29 | 1.29 (1.14 to 1.32) | 1.29 (1.28 to 1.30) |
| tsx threaded-ts / automaton | 1.33 / 1.18 | 1.32 (1.24 to 1.35) / 1.17 (1.12 to 1.20) | 1.33 / 1.17 |
| d.ts threaded-ts / automaton | 1.15 / 0.70 | 1.13 (1.11 to 1.18) / 0.70 (0.67 to 0.73) | the same |

With the lexer: js automaton 1.26 (1.18 to 1.28), joined 1.33 (1.27 to 1.35), joined-lazy 1.36 (1.30 to 1.38), threaded-ts 1.21 (1.17 to 1.22); min 1.39 (1.30 to 1.44), 1.50 (1.39 to 1.55), 1.53 (1.44 to 1.59);
ts threaded-ts 1.15 (1.12 to 1.16), automaton 1.10 (1.03 to 1.11).

The page's own five builds (`S/t/series`): ts automaton with `--join` 1.20, 1.28, 1.56, 1.53, 1.56; js joined with `--join` 2.42, 2.97, 2.93, 2.90, 2.79; min automaton 2.28, 2.19, 1.92, 2.25, 2.01. The threaded parsers and
recursive descent stay within 5 to 7 %.

**Why runs differ.** Not the layout: seed 104 gave 1.77x (lexer 44.5) and an hour later 2.06x (lexer 29.3), the same binary. Sorted by the lexer's speed (`perbuild.py`) the runs fall into two groups. JavaScript, lexer 29.2 to
32.3: automaton 2.06 to 2.16 (9 runs); lexer 34.4 to 44.5: 1.77 to 1.93 (4 runs). Minified, `joined`: lexer 17.4 to 19.0: 2.87 to 3.06 (7 runs); 19.8 to 25.4: 2.47 to 2.63 (6 runs). Of the five runs behind the page's 2.63x three
belong to the second group (lexer 19.8, 22.0, 22.2). `perf` tests the memory before and after a run, not in between; what it printed (1.08 to 1.20) says nothing about the group. The automatons read more memory per token, so a
busy neighbour costs them 10 to 15 %, recursive descent of either kind less.

## 3. The other numbers of the page

| | page | mine |
|---|---|---|
| `--join 32768`, files up to 6 KB: automaton, joined | 2.37, 2.95 | 2.32, 2.95 (4 layouts) |
| `--join 32768`, ts automaton | 1.53 | 1.51 (1.47 to 1.55) |
| pdf.mjs in a loop: descent, threaded-ts, automaton, joined, lazy | 23.7, 13.2, 8.8, 7.9, 7.0 | 22.2, 11.7, 8.2, 7.3, 6.6 (ratios 1.82, 2.67, 2.94, 3.34) |
| react-dom.production.min.js in a loop | 25.5, 12.4, 8.1, 6.8 | 23.9, 12.4, 8.0, 6.7 |
| kept aside, js: automaton, joined, lazy, threaded-ts | 1.99, 2.49, 2.88, 1.78 | 2.02, 2.46, 2.69, 1.70 |
| kept aside, ts: threaded-ts, automaton | 1.48, 1.27 | 1.46, 1.24 |
| lexer with all.patch: js, min, ts, tsx, d.ts | 1.11, 1.14, 1.16, 1.08, 1.14 | 1.16, 1.20, 1.12, 1.08, 1.16 (2 layouts, tokens identical) |
| third level reads per token, smaller cache against larger (callgrind) | 0.03, recursive descent 0.01 | 0.027 (js) 0.036 (ts), joined 0.018; 0.009, 0.004 |
| files of 6 to 45 KB in a loop: descent | 13 to 14 | 8.5 to 10.2 (6 KB, 15 processes, 5 layouts), 10.6 to 11.5 (10 KB), 12.7 (20 KB), 12.5 (45 KB) |

## 4. My own program

js: threaded-ts 1.73 to 1.77x, single 2.55x, automaton 2.12 to 2.27x, joined 2.68 to 2.94x. min: 1.89x, 2.44x (automaton), 3.15x (joined). ts: 1.41x, 1.26x. The same picture as the harness. Files sorted by path or in random order:
no difference. One clock around lexer, extra lanes and parser: threaded-ts 1.22x (1.14 to 1.26), single 1.32x, automaton 1.25x (1.15 to 1.28), joined 1.27x (with 2.4 cycles for its extra lane, which the page
leaves out and says so); ts threaded-ts 1.17x, automaton 1.05x. Other target-cpu (v3, native, v3 tuned for znver3): the same ranking, ratios within 8 %.

## 5. Where the ranking changes

**Other work between two files** (`--between`; files up to 60 KB = 98.7 % of the JavaScript files with 16 % of the tokens, 99.2 % of the TypeScript files with 83 %; only lexer and parser are timed):

| other memory between two files | js threaded-ts | js automaton | js joined | ts threaded-ts | ts automaton |
|---|---|---|---|---|---|
| none (= the page's way) | 1.64 | 1.51 | 1.95 | 1.43 | 1.27 |
| 256 KB | 1.70 | 1.55 | 1.89 | 1.42 | 1.25 |
| 1 MB | 1.55 | 1.40 | 1.75 | 1.34 | 1.13 |
| 2 MB (size of the second level cache), 5 rounds | 1.19 | **0.95** | 1.07 | 1.09 | **0.91** |
| 4 MB, 7 rounds | 1.17 (1.12 to 1.25) | **0.90** (0.67 to 0.96) | 1.11 (1.08 to 1.20) | 1.01 (0.99 to 1.10) | **0.81** (0.78 to 0.86) |

With the lexer, at 4 MB: 1.07, 0.94, 1.05; 0.99, 0.90. All JavaScript files, large ones too, at 4 MB: threaded-ts 1.57x, automaton 1.62x, joined 2.13x. It is the memory, not the code: with two other files lexed in between but
only 1 KB of memory nothing changes (1.67, 1.61, 1.91). A cold start costs about 5,900 cycles per file for `automaton`, 4,500 for `joined`, 3,500 for `threaded-ts` and 2,600 for `descent` (files up to 2 KB, 91 tokens on average).
What a real tool touches between two files I do not know. The third level is slow here (44 ns); where it is nearer, less is lost per read, but the second level of a Zen 3 is only 512 KB.

**Very small files** (nothing in between). The package's own harness, `--max 2000 --rounds 15`, 3 layouts: js automaton **0.96x**, joined 1.22x, threaded-ts 1.44x; ts automaton **0.78x**, threaded-ts 1.23x; tsx **0.76x**, 1.14x; d.ts **0.51x**,
0.99x. These are 68 %, 51 %, 47 % and 64 % of the files (2.3 %, 7.8 %, 11.5 % and 12.5 % of the tokens). My own program: the same within 0.04. The page's class "up to 6 KB" hides it.

**A process that parses one file** (`own.v3 cold 7`, vue.global.js, 93,241 tokens, medians of 7): descent 3.6 ms, threaded-ts 3.5 ms, automaton 692 ms, joined 354 ms: the tables are generated at first use. Peak memory 9, 9, 85 and 77 MB.
Generating the automaton's table is earned back after some 260 million tokens, more than all files on the page. With the tables made before (`forked 41`): 2.6 to 2.8, 2.5 to 2.7, 7.7 to 8.1 and 8.5 to 8.8 ms, because each engine
writes 40 to 48 MB of zeros: `alloc_zeroed` with an alignment of 2 MB does that (`automaton/src/engine.rs:170`, `joined/src/pda/auto.rs:126`; `threaded/src/tape.rs:49` knows it). With the block from `mmap` (`own.lazy`) 4.6 and 4.8 ms.
No huge page is ever used (AnonHugePages stays 0), so the comment "lies on huge pages if the system has some" is wrong, and asking before the first write (`LAZYHUGE=1`) made the parser no faster.

**Threads.** 2 and 4 threads with own lexers and parsers, second pass over the files: automaton 2.18x and 2.09x, joined 2.78x and 2.62x, threaded-ts 1.77x and 1.74x (one thread 2.27x, 2.94x, 1.77x). The first pass is another matter:
`Engine::reserve` leaves out the lists of `Scan`, so each thread grows them while it parses. The same binary, 4 threads, every file once (`first.sh`, 7 rounds):

| | js automaton | js joined | ts automaton | ts threaded-ts |
|---|---|---|---|---|
| parsers as `new` + `reserve` leave them | **0.86x** (0.61 to 0.90) | 2.64x | **0.78x** (0.69 to 0.91) | 1.34x |
| lists grown on the largest file before the clock | 1.99x (1.71 to 2.02) | 2.47x | 1.22x (1.20 to 1.26) | 1.45x |

The harness hides it: it runs all files once before the clock.

**One small file in a loop** ("the loop you usually measure"): 6 KB: automaton 1.06 to 1.22x, joined 1.59 to 1.96x, threaded-ts 1.77 to 2.03x; 10 KB: 1.09 to 1.25x, 1.36 to 1.64x, 1.50 to 1.63x.

## 6. Reading the code

- `bench/src`: each design parses all files, clock around the parser alone and around the lexer alone, ratio per round, median: as the page says. "Each round in another order" is a rotation, not random; my random orders give the same.
- "All parsers write the same tree" is true after the harness has converted them (`tree()`, outside of the clock). `descent`, `descent-ts` and `threaded-ts` write a byte and a 4-byte link per token (`tape.rs`), `automaton` and
  `single` the four lanes of "The tree", `joined` five lanes per *entry* (0.63 per token) and a bitmap with ranks (`joined/src/jl/view.rs`: "A consumer would read entries."). No consumer was measured on
  `joined`'s output: `reports/consume.md` does not mention it, and the consumers are not in the package. `joined/src/lib.rs` says "five per entry in `jl`", the README does not.
- The package has no command for builds with other function orders, though the page's numbers are medians over five of them.
- CPU: 64 KB L1i per core, 504 MB L3 and AMX-FP16 are Granite Rapids, not Sapphire or Emerald Rapids.
- Weighting: files over 600 KB are 0.4 % of the JavaScript files and 68 % of the tokens, so "JavaScript, every file seen once" is mostly 15 large bundles, several of them near duplicates (typescript.js, tsc.js, tsserver.js).

## 7. Withdrawn, or not a fault

- "The lexer is 3 to 4 cycles slower next to the automatons": was my own program (tables made after reading the files, lists growing inside of the clock). Repaired; the harness, patched to keep the lexer's time per design, shows 29.9
  against 29.6.
- react-dom.production.min.js "10 % off": I had used another copy of the file.
- Loops over small files depend on the layout: no, 5 layouts and 15 processes lie within 10 %.
- `joined`: 6 of 18,846: right.

## 8. Not done

Zen 3 or any other processor; the consumer table; profile-guided optimisation; the patches for the lexer in a loop on files under 1 KB; a real linter around the parser instead of my `--between`; TSX and `.d.ts` with `--between`.
I ran `tools/check.sh` once, which starts up to five processes at a time inside of `heavy`.
