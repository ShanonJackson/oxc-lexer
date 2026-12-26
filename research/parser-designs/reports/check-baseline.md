# baseline: is recursive descent treated fairly?

Everything is in `$S/verify/baseline` (= B). `B/repo` is my clone (commit f7fd3c0f) with my additions,
`B/changes.patch` the same as a patch, `B/runs` the binaries and the raw output of all timings, `B/tools` scripts, `B/cg` and `B/bp` profiles.
P = `B/repo/research/parser-designs`. All timings: `TAG=verify-baseline PERF_MAX=60 tools/perf`, about 45 runs. Numbers are core cycles per
token; ratios are of medians of one run unless the benchmark prints them. fetched = the files of `tools/fetch.sh`, unseen = those kept aside.

## 0. In short

* The page's own table repeats. Its baseline is weak: conventional recursive descent can be 1.3 times as fast on JavaScript and 1.4 times on
  minified code. The package knew: `reports/rdmax.md` says so of `rx`; the README does not mention it.
* Against the better baseline the lead shrinks on JavaScript from 2.1x / 2.6x / 2.8x (automaton, joined, joined-lazy) to 1.6x / 2.0x / 2.15x,
  minified from 2.4x / 3.1x / 3.4x to 1.7x / 2.2x / 2.4x, on TypeScript from 1.3x to 1.17x and 1.20x (threaded-ts from 1.45x and 1.49x to 1.33x). It
  does not vanish.
* `automaton` is no faster than the better baseline on single files up to 6 KB, and slower if other data went through the caches in between.
* `joined` writes another tree than the page describes and gets its input lane for nothing. Once somebody reads the tree, it is no faster than
  `automaton`.
* A scope analysis costs the same on the tree of `automaton` as on that of recursive descent. The gain is not moved to that consumer.

## 1. Better conventional recursive descent

`rx`: the agent rdmax's (`swarm/rdmax/src/rx.rs`), lenient. `rs` (`P/descent/src/rs.rs`, made by `B/tools/make_rs.py` from `B/tools/rs_own.rs`
and the rare functions of `ra.rs`): the same loop made as strict as `descent`. `rst` (`P/automaton/src/rst.rs`, `make_rst.py`, `rst_own.rs`): the
same for all languages, `rdt.rs` with another expression half. No hint lanes, no steps, no tail calls, stable Rust, all links written, the lane
of classes is made inside of the clock. What is different from `descent`:

* kinds become classes 32 at a time and stay in the role lane, so there is one load per decision and few roles are written later;
* a bracket is one loop, waiting operators lie on a small stack instead of one call per level;
* arrows are noticed at `=>` and labels at `:`, nothing is looked up ahead;
* `()`, `(a)`, `(a, "b", 3)` are recognised with one comparison.

Where the class of a token says its role, `rs` and `rst` leave the class in the role lane, as the package's `threaded-nightly` does (`NORM` in roles.rs folds
them). For the scope analysis that costs 0.4 cycles more (section 3).

Checked: `rs` against `descent`: fetched/js (3,869 + 51 files) and unseen/x (7,971 + 731) the same trees and refusals, 127.5 million mutants
(only `using` is unknown to it, as to `descent`). `rst` against `descent-ts`: fetched (17,251 files), unseen/x and unseen_ts/x (48,050) the same,
268 million mutants in five modes no difference to `descent-ts` in verdict or tree and none to oxc_parser's verdict (`runs/mut*.txt`).

| run | what | descent | rx | rs | threaded | threaded-nightly / -ts | joined | joined-lazy | automaton |
|---|---|---|---|---|---|---|---|---|---|
| js.3 | JavaScript | 20.00 | 15.00 | **15.34** | 11.68 | 11.35 | 7.40 | | 9.52 |
| | minified | 19.54 | 13.55 | **13.99** | 10.59 | 10.20 | 6.28 | | 8.21 |
| js.6 | JavaScript | 22.30 | | **17.11** | 13.10 | 12.67 (ts) | 8.65 | 7.97 | 11.08 |
| | minified | 20.18 | | **14.16** | 10.93 | 10.55 (ts) | 6.52 | 5.97 | 8.32 |
| unseen.js | JavaScript | 20.16 | | **15.23** | | 10.99 (ts) | 7.94 | | 9.66 |
| | minified | 21.92 | | **15.53** | | 11.18 (ts) | 7.05 | | 9.14 |

Other builds agree: `-C target-cpu=native` 20.42 / 15.41 / 9.28 (descent, rs, automaton), `opt-level=2` 20.23 / 15.85 / 9.35. Compiler settings
bring nothing for anybody. `rs` is 1.27 to 1.33 times as fast as `descent` in all builds without profiles, minified 1.31 to 1.44; with profiles 1.22 to 1.23
and 1.31 to 1.32. In all runs `automaton` is 1.54 to 1.70 times as fast as `rs`, `joined` 1.92 to 2.13 times.

By size, js.3: up to 6 KB rs 18.02, automaton 17.92, joined 13.92; 6 to 60 KB 15.58, 10.29, 7.96; 60 to 600 KB 15.90, 7.95, 6.64.
With the lexer (28.2): rs 43.6, automaton 37.8 = 1.15x, joined 35.6 = 1.22x; minified 32.0, 26.3 = 1.22x, 24.3 = 1.32x.

| all languages, run ts.4 | descent-ts | rst | threaded-ts | automaton | automaton-lazy | automaton against rst |
|---|---|---|---|---|---|---|
| TypeScript | 22.92 | 20.56 | 15.30 | 17.58 | 16.26 | 1.17x (up to 6 KB 0.94x) |
| TSX | 20.01 | 18.56 | 14.77 | 17.13 | 15.51 | 1.08x (0.93x) |
| .d.ts | 14.98 | 16.11 | 12.86 | 20.80 | 19.89 | 0.77x (0.65x) |

So for TypeScript the page's baseline is within 7 to 11 % of the best I could write, and for `.d.ts` it is better than mine.
Up to 6 KB (26 % of the TypeScript tokens, 38 % of TSX) the page's own designs give automaton / descent-ts 1.01x, 0.99x, .d.ts 0.61x (ts.0, the
unmodified package). The README's "up to 6 KB `automaton` gains 1.22x" is JavaScript only and does not say so.

### Profile-guided optimisation
`B/tools/pgo.sh`, trained on unseen, timed on fetched, everything in one binary:

| | descent(-ts) | rs / rst | threaded-ts | joined | joined-lazy | automaton |
|---|---|---|---|---|---|---|
| JavaScript (js.pgo) | 18.16 | 14.70 | 11.38 (nightly) | 7.34 = 2.00x rs | 6.74 = 2.18x | 9.31 = 1.58x |
| minified (js.pgo) | 16.92 | 12.83 | 9.89 (nightly) | 6.12 = 2.10x | 5.48 = 2.34x | 7.92 = 1.62x |
| JavaScript (js.pgo2) | 19.16 | 15.55 | 12.42 | 7.79 = 2.00x | | 9.95 = 1.56x |
| TypeScript (ts.pgo2) | 20.82 | 19.41 | 15.70 = 1.24x rst | | | 17.21 = 1.13x rst |
| TSX | 17.81 | 17.20 | 15.00 = 1.15x | | | 16.23 = 1.06x |
| .d.ts | 14.21 | 13.95 | 12.94 = 1.08x | | | 19.95 = 0.70x |

### Where the gain of `rs` comes from
The package's own simulator (`swarm/rdmax/tools/bpsim`, `B/tools/bp.sh`), 156 files of fetched/js, 531,340 tokens, per token:

    descent  44.2 instructions  7.81 branches  0.260 wrong guesses (realistic model)  0.228 (ideal model)
    rx       25.6               4.53           0.229                                   0.203
    rs       26.4               4.84           0.237                                   0.209

So "40 to 48 instructions that it needs per token" is `descent`, not recursive descent. "The wrong guesses are no flaw of the code" holds: only
9 % of them go away. (callgrind's simple model says 0.60 and 0.41; it exaggerates.)

Tried without gain: jumping over `.a.b.c` without a branch (`rs` got 5 % slower, js.5), telling `a < b` from type arguments early (noise, ts.5).
Writing less: the package's `rdl`, without the links that follow from others, 19.03 against 19.83, minified 19.30 against 19.82 (sides.lean).

## 2. Work outside of the clock or on one side only
Program `P/bench/src/bin/sides/`: the benchmark's loop, but each task has two clocks, parser and what is done behind it. `sides --check`: the
conversions give the same as the package's own functions in all files. JavaScript of fetched, runs/sides.js.{1,2,3}.txt:

| | cycles per token |
|---|---|
| tree in memory of its own for every file | descent +1.3, rs +1.3, automaton +1.6 to 1.8 (it copies three lanes and the list out of the engine) |
| huge pages for recursive descent | 19.96 -> 19.83, rs 15.55 -> 15.50: nothing |
| no huge pages for anybody (`nothp`) | descent 20.67, rs 16.16, joined 8.32 = 2.53x, automaton 10.27 = 2.02x: nothing unfair |
| copy of the kinds with room around them | 0.29 (0.81 up to 6 KB); all but `descent` need it |
| kinds in the numbers of `joined`, with AVX2 | 0.75 to 0.78 (2.0 up to 6 KB, minified 0.66): 2.60x -> 2.36x, up to 6 KB 1.51x -> 1.35x |
| `joined`: roles by token | +0.64 |
| `joined`: the four lanes of the page | +4.8 (first version +7.0): 12.75 against 10.04 of `automaton`, which writes them directly |
| `automaton`: all links of recursive descent (closer -> opener, ends of all statements) | +9.9 with my best passes, +17.4 with the package's `full_link`: 20.0 together, descent 21.1, rs 16.3 |

Tables: `automaton` 3,855 rows x 17 x 64 bytes = 4.2 MB, `joined` 2,116 states x 232 x 8 = 3.9 MB; the second cache here has 2 MB. They are made at
the first use: 736 to 899 ms and 360 ms (the comments in joined/src/lib.rs and reports/vpa.md say 0.2 s). Every further engine, one per thread, takes
7 to 9 ms and 42 to 48 MB of resident memory (start.txt).

Damaged files (one token taken out, only those that are no program any more; damage.js.txt, damage.ts.txt):

    JavaScript  descent 11.64   rs 9.32    automaton 27.95   joined, then descent 17.86
    minified    descent 10.70   rs 8.11    automaton 24.12   joined, then descent 14.60
    TypeScript  descent-ts 12.47  rst 12.03  automaton 34.56;   TSX 11.21, 11.29, 33.34;   .d.ts 9.65, 10.59, 33.43

## 3. A consumer: scope analysis
`P/bench/src/bin/sides/scope.rs`: resolver and rules of the agent `consume`, one feed for all trees. It needs the ends of functions, arrows without
braces, loops, classes and declarations. The same scopes, symbols and references from all trees in all 3,920 files. Parser + consumer
(scopes.js.2.txt, 9 rounds; the lazy ones scopes.lazy.txt, 7 rounds, another run):

    JavaScript   descent 20.9 + 21.8 = 42.6   rs 16.2 + 22.2 = 38.2   automaton 9.9 + 21.8 = 31.8   joined 8.3 + 24.2 = 32.5
    minified     descent 20.3 + 14.6 = 35.0   rs 14.4 + 14.8 = 29.3   automaton 8.8 + 14.4 = 23.2   joined 6.8 + 16.2 = 23.0
    lazy run     automaton 9.39 + 20.96 = 30.38    automaton-lazy 8.88 + 21.84 = 30.67    joined 7.61 + 23.28 = 30.94    joined-lazy 6.89 + 24.07 = 30.97

So the gain does not move to this consumer: automaton 1.35x descent, 1.20x rs (minified 1.48x, 1.26x). But everything that `joined` and the lazy
designs gain over `automaton` is lost again. The parsers take as long with the consumer between two files as without.

## 4. Settings
One file in a loop, 200 rounds (loop.*.txt):

    6 KB  SelectionBox              descent  9.57   rs  6.69   threaded-ts  4.84   automaton 8.68   joined 5.83   joined-lazy 5.28
    45 KB 13_index                  descent 13.36   rs  8.95   threaded-ts  8.74   automaton 8.33   joined 5.83   joined-lazy 4.81
    pdf.mjs                         descent 22.71   rs 17.83   threaded-ts 11.62   automaton 8.41   joined 7.44   joined-lazy 6.69
    react-dom.production.min        descent 25.57   rs 19.33   threaded-ts 13.24   automaton 8.46   joined 7.02   joined-lazy 6.14

Files up to 6 KB, JavaScript, other memory read between lexer and parser (between*.js.txt; in brackets against descent):

    nothing   descent 20.96   rs 17.16   automaton  16.98 (1.24x)   joined 13.83 (1.53x)
    1 MB      descent 24.03   rs 19.28   automaton  20.88 (1.17x)   joined 17.08 (1.41x)
    2 MB      descent 28.19   rs 23.78   automaton  33.37 (0.85x)   joined 27.87 (1.01x)
    4 MB      descent 68.64   rs 58.73   automaton 111.08 (0.62x)   joined 98.51 (0.70x)

Files of all sizes, 4 MB read once per file before the designs parse it one after the other (between.bench.ts.txt): TypeScript descent-ts 34.33, threaded-ts 30.63,
automaton 38.14 (0.89x); TSX 34.12, 33.29, 43.48 (0.78x); .d.ts 23.16, 47.24, 80.18 (0.29x). The more code and tables a parser has, the more it
loses. Reading memory is an artificial neighbour, of course; with the scope analysis in between nothing changes (section 3).

Several files on one tape (js.join.txt, ts.join.txt), what the page offers for small files, holds: JavaScript up to 6 KB descent 21.78, rs 16.67,
automaton 9.11, joined 7.14; TypeScript, all sizes, descent-ts 21.89, rst 20.08, threaded-ts 15.16, automaton 14.64 = 1.51x (rst 1.37x); TSX 1.50x
(1.39x); .d.ts 0.89x.

## 5. Side find: a verdict that depends on the file before
`is_import_equals` (automaton/src/rdt_types.rs:1071, the same in threaded-ts) reads the role two tokens behind `import`. For `export import "a"`
that is the slot behind the last token, which nobody writes. `stale 'export import a = b' 'export import "a"'` (P/bench/src/bin/stale.rs, one `Out`
for both, as in the benchmark): `descent-ts` refuses the second program alone and accepts it behind the first. `declare import "a"` as well.
`automaton` and `threaded-ts` refuse both times.

## 6. For and against
For: on JavaScript that is seen once the automaton takes the tape 1.5 to 1.7 times as fast as the best conventional recursive descent that I could
build, `joined` 1.9 to 2.1 times, with the same verdicts, in ten builds, on two sets of packages, with and without profiles; between 60 and
600 KB up to 2.0 and 2.4 times. A scope analysis reads the tree of `automaton` as fast as the other. With many files on one tape small ones gain 1.8 and
2.3 times, and TypeScript 1.37 times.

Against: one file at a time, up to 6 KB, `automaton` gains nothing; on TypeScript it gains 1.13 to 1.2 times, on `.d.ts` it loses. With the lexer 1.15 and 1.22
times are left, with a scope analysis 1.20 without the lexer. The lead of `joined` over `automaton` is gone as soon as the tree is read. The same recursive
descent in steps with tail calls gets 1.3 to 1.4 times out of the same decisions (with profiles 1.25 to 1.3), writes the complete tree, knows all
languages, needs no large table and no second parser; next to it `automaton` is 1.14 to 1.25 times as fast on JavaScript, `joined` 1.4 to 1.6 times,
and on TypeScript `automaton` is slower (0.87x).

## 7. Not done
Hardware counters (there are none). Any machine but this one; the caches of Zen 3 are smaller. A consumer on TypeScript, or one that needs parents or enter and
leave (`reports/consume.md` has the latter for the forerunners: 31.95 with links, 35.14 with spans). What a real linter leaves in the caches between two
files. `rst` keeps the type half of `rdt`; nobody has tried to make that faster.

## 8. How to repeat
    cd P/bench; RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=B/target tools/heavy cargo build --release --offline --features unstable
    tools/heavy B/runs/bench6 --check --only descent,rs fetched/js            (rst: --only descent-ts,rst fetched/ts)
    tools/perf B/runs/bench6 --rounds 9 --only descent,rs,threaded-ts,joined,joined-lazy,automaton fetched/js
    tools/perf B/runs/sides8 --rounds 7 --only rd+scopes,rs+scopes,automaton+scopes,joined+scopes fetched/js
    tools/perf B/runs/sides8 --max 6000 --rounds 5 --tokens 300000 --between 4194304 --only rd,rs,automaton,joined fetched/js
    tools/perf B/runs/sides6 --damage --rounds 7 --only rd,rs,automaton,joined+rd fetched/js
    tools/perf B/runs/sides5 <some files> --start
    B/runs/stale 'export import a = b' 'export import "a"'
    B/tools/pgo.sh <name> <designs>, B/tools/flags.sh <name> <rustflags>, B/tools/bp.sh <design> <out> <files>, B/tools/mut_all.sh
Binaries: bench0 = unmodified, bench3 = js.3, bench6 = js.6, unseen, between.bench, join; pgo-all = *.pgo, pgo-two = *.pgo2. The ones of js.1, js.4, js.5, ts.4
and ts.5 are deleted.
