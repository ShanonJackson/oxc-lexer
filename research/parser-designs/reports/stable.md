# stable: how much of `ra` survives on stable Rust

Work in progress; newest numbers at the end of each section. All timings are `project corpus/x` runs through `tools/perf` (core cycles per
token of the parse stage, median of rounds; "x rd" is the median of the paired per-round ratios).

## State of the work

- 12:38 copy of rdmax's crate, trimmed to `rd`, `v3`, `ry`, `rz`, `ra`; new: `src/st/steps.rs` (the grammar, once) and `src/st/mod.rs`
  (what a step is in the machine, one module per variant).
- `src/tape.rs`: the output lanes and one lane of four bytes per token for the parser lie in one arena with constant distances. All parsers
  of the binary use it, so none has an advantage from it.
- `s2` (stable: `extern "sysv64"` functions that end with a call) is identical to `rd` on corpus/x, js, min, small (3,954 files, 21,030,987 tokens).

## First results (13:20, layout noise not yet removed; see below for the shuffled repeats)

`project corpus/x`, two runs of 7 rounds, cycles per token (rd 19.5 and 20.0):

| form | what it is | cycles/token | x rd |
|---|---|---|---|
| ra | rdmax's version, unstable features | 10.75, 10.99 | 1.82, 1.81 |
| b2 | the same steps from my source: preserve_none + become, all prepared | 11.25 | 1.74 |
| b0 | b2 with nothing prepared | 11.74 | 1.66 |
| d2 | b2, but one shared indirect jump for all steps | 11.24 | 1.73 |
| d0 | b0 with one shared jump | 11.87 | 1.65 |
| e2, e0 | b2, b0, but every token is an event | 14.08, 14.43 | 1.39, 1.36 |
| s2 | stable: sysv64 functions, tail calls by the optimiser, all prepared | 11.41, 11.40 | 1.71, 1.73 |
| s1 | s2, only position and class of the next event prepared | 11.44 | 1.72 |
| s0 | s2 with nothing prepared | 11.78, 11.88 | 1.68, 1.65 |
| l2, l0 | `loop { match }`, prepared or not | 14.61, 13.93 | 1.35, 1.41 |
| t1 | trampoline, next step and event returned in rax:rdx | 14.06 | 1.40 |
| j2 | s2 with the jump written in `asm!` and rsp reset | 12.00 | 1.67 |

All are identical to `rd` on corpus/x, js, min, small.

- A shared dispatch jump costs nothing here (d2 = b2). The loop forms are slow for other reasons.
- A `rust-preserve-none` function with 12 arguments is miscompiled in some tail calls (rustc 1.100.1, LLVM 23.1.5): the last argument, in rax,
  gets lost. Eleven are fine.

## 13:50, the whole family on the lane of two bytes per token (as in `ra`); three runs of 7 rounds, cycles per token

| form | runs | x rd |
|---|---|---|
| rd | 19.59, 19.70, 20.07 | 1 |
| re: recursion as in rd, but over events, classes from SIMD | 14.86 | 1.32 |
| l0, l2: one loop with explicit stack | 13.94, 14.50 | 1.42, 1.35 |
| t1: trampoline | 14.13 | 1.40 |
| d0, d2: functions, one shared jump | 11.60, 11.35 | 1.72, 1.76 |
| b0, b2: functions, own jumps (unstable features) | 11.77 / 11.61, 10.87 / 11.06 | 1.67 / 1.73, 1.80 / 1.82 |
| s0, s1, s2: the same on stable, sysv64 | 11.61, 11.14, 11.03 / 11.31 / 11.45 | 1.72, 1.76, 1.78 / 1.74 / 1.75 |
| j2: s2, jump in `asm!` | 11.33 | 1.73 |
| e0, e2: b0, b2 visiting every token | 14.60, 13.80 | 1.36, 1.42 |
| a2, ab: s2, b2 with the lane of four bytes per token | 11.63, 11.50 | 1.71, 1.75 |
| r3: s2, class of the next event packed with p | 11.68 | 1.71 |
| ra | 10.68, 10.90, 11.05 | 1.80, 1.80, 1.81 |



## 14:00-14:35, leaner register sets, still on corpus/x, 9 rounds unless said otherwise

What a step gets in registers (sysv64 has six integer and eight vector argument registers; everything else is reached from `info`):

| form | integer registers | vector registers | runs, cycles/token (x rd) |
|---|---|---|---|
| s2 | info p q h top tab | fp up | 11.19 (1.74), 11.57 (1.75), 11.37 (1.77), 11.61 (1.79) |
| s1 | info p q top tab, one free | fp up | 11.25 (1.73), 11.66 (1.72) |
| s3 | info p q h top tab | fp | 11.14 (1.74), 11.63 (1.72), 11.47 (1.77), 11.60 (1.77) |
| s4 | info p q top tab fp | none | 11.25 (1.73), 11.68 (1.71) |
| s5 | info p q c top tab | fp | 11.35 (1.77), 11.52 (1.77) |
| s7 | info q c h top tab | p fp | 11.48 (1.75), 11.73 (1.75) |
| ra in the same runs | | | 10.75 (1.81), 11.27 (1.78), 10.97 (1.84), 11.19 (1.82) |
| b2 in the same runs | | | 10.89 (1.79), 11.33 (1.79), 11.06 (1.81), 11.17 (1.81) |

(c = class of the next event, h = address of the step that the table `tab` has for it, `up` = table of the place around the bracket.)
All stable forms lie within 1-2% of each other; 3-4% behind `ra`, 2-3% behind `b2` (the same steps with the unstable features).

- What a `match` costs besides the jump: n0/n2 are b0/b2 with numbers of steps in the tables and a second lookup from number to address.
  One run of 7 rounds: rd 20.60, ra 11.48, b2 11.53, b0 11.95, n2 12.68, n0 12.95, l2 15.39, l0 16.15.
- LLVM does not copy the dispatch jump into the arms of `loop { match }` by itself (one jump in l0::run and l2::run, plus three of nested
  matches). With `-C llvm-args=-tail-dup-pred-size=1000 -C llvm-args=-tail-dup-succ-size=1000` it does (about 150 jumps):
  rd 20.34, ra 11.01, b2 10.91, s5 11.29, re 14.64, l2 13.20, l0 13.44 (7 rounds).

## 14:35-16:05, the final file and the main measurement (interim notes; to be put in order at the end)

The deliverable is `final/`: a crate of its own, stable Rust, no feature flags, no target flags. `final/src/tail.rs` is the parser; the lab
includes the same file (as `tail`, and with every form fixed as `tj` = jump, `ta` = asm, `tr` = return).

Forms: "jump" = `extern "sysv64"` functions whose last act is a call (LLVM makes a jump of it; Rust does not promise that); "asm" = the jump
is written in `asm!` with the stack pointer reset (x86-64 only, holds by construction); "return" = a step returns the next step to a loop
(guaranteed by the language).

Main measurement: all variants in one binary, eight orders of functions (lld --shuffle-sections, seeds 1-8), 3 rounds each, corpus/x,
eight accepted `perf` runs (15:11-15:35), averages by `tools/table.py '2026-12-25 15:11' shuf`:

    cycles/token (min-max), x rd, time relative to ra
    rd 20.41 (19.48-23.00) 1.000        v3 11.84 1.711 1.047     ra 11.29 1.790 1.000    re 15.47 1.328 1.370
    tj 11.66 1.751 1.033+-0.009         ta 11.88 1.711 1.052+-0.019                      tr 15.57 1.314 1.379
    s4 11.95 1.696 1.058                s5 11.86 1.731 1.051     s0 12.12 1.691 1.074
    b2 11.43 1.774 1.012+-0.016         b0 12.01 1.694 1.065     d2 11.61 1.771 1.028    d0 12.02 1.684 1.065
    n2 12.39 1.643 1.098                n0 13.12 1.569 1.161     l2 15.29 1.343 1.354    l0 15.98 1.279 1.417
    e2 14.40 1.416 1.275                e0 14.86 1.379 1.316     t1 14.87 1.373 1.317

Normal layout, 7 rounds: rd 19.70, ra 10.91 (1.78), tj 11.23 (1.74), ta 11.54 (1.73), tr 14.90 (1.30), b2 10.91 (1.81), s5 11.32, j5 11.55.

Instructions per token (callgrind, angular.js, first pass included): rd 39.04, rv 29.12, re 26.43, l0 20.47, l2 23.50, t1 21.68, n0 14.07,
n2 15.46, d0 14.09, d2 15.14, b0 13.70, b2 14.71, s0 13.82, s4 13.86, s5 14.43, tj 15.00, ta 15.52, tr 22.42, e0 15.70, e2 17.44, ra 14.92.
(rv = re, but every token is visited.)

Checks so far: tail, tj, ta, tr give the same tree as rd for all 3,954 files (21,030,987 tokens) of corpus/x, js, min, small (repeated 16:05
with the file in `final/`). `final/tools/check_steps.py` finds no step that calls a step: release, opt-level 1, 2, s, z, a build like oxc's
coverage profile, unwinding, fat LTO, frame pointers; x86-64 Linux, x86-64 Windows, aarch64 Linux. At opt-level 0 it finds 98 (s5).
20,000 repetitions of 8 small programs fit in 256 KB of stack in the cov, unwind, fat and frame-pointer builds for tj, ta, tr.
A comparison I ran at 16:00 was void: the build had failed and the old binary was used. `tools/b.sh` now stops in that case.

## 16:05-17:45, checks of the final file, and today's grammar (interim notes)

- Mutants found that every parser derived from the 12:38 `ra`/`rd` (mine too) hangs on cut-off programs such as `class a { b ( ) { import .`
  and accepts `import .`. The rdmax agent had replaced `rd` at 15:22 by a stricter one and `ra` at 16:01. So I ported that grammar into
  `final/src/tail.rs` (`gen/port.py`: rare part converted, steps edited by hand). The variants in `src/st` keep the 12:38 grammar;
  `rdo` and `rao` are the old `rd` and `ra`, `rd` and `ra` are today's.
- Against today's `rd`: 3,954 corpus files the same (tail, tj, ta, tr); held-out packages 32,753 files, 90,050,357 tokens: 32,751 the same,
  2 refused by all.
- Mutants (verdict and tree against `rd`): tj 62.3 M (seed 1), 39.7 M (long programs, seed 4), 59.0 M (random walk, seed 5), ta 69.5 M (seed 2),
  tr 64.4 M (seed 3): no difference. An earlier run found one mistake of my port (a template on a new line behind `a?.()` was accepted), fixed.
- `final/tools/check_all.sh <target> [sysroot]`: 14 kinds of builds each for x86-64 Linux, x86-64 Windows, aarch64 Linux. No step calls a step
  at opt-level 1, 2, 3, s, z, with unwinding, 256 codegen units, debug assertions, overflow checks, frame pointers, coverage
  instrumentation, profile generation. At opt-level 0 the checker finds 160 such calls on each target, as it should.
- **Exception: `-C control-flow-guard` on Windows.** LLVM does not pass the target of a call through an `extern "sysv64"` pointer to the guard in
  rax (it goes where the next argument would go), so such calls are wrong in general (read from the machine code of a four-line example,
  asm/cfg/cfg.rs; not run), and the steps call instead of jumping. My checker missed it at first. `build.rs` now picks "return" if
  it sees the flag. oxc does not use it.
- opt-level 0: default ("return") passes the small-stack test, `STEPS=asm` too, `STEPS=jump` overflows the stack, which the test shows.
- `OPT_LEVEL` in build.rs is that of the crate itself, also with `[profile.*.package.x]` overrides (tried).
