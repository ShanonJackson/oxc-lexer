# stable: how much of `ra` survives on stable Rust

Paths are below `/tmp/claude-0/s/869047970030/scratchpad/swarm/stable/` unless they start with `/`. Every timing is an accepted run of
`tools/perf`: core cycles per token of the parse stage (first pass and engine; lexer not included), `project <corpus>`, corpus/x (3,776 npm
files, 16,483,277 tokens) unless said otherwise. The machine is a virtual Sapphire Rapids; nothing here was measured on Zen 3 or on Arm.

## Answer

About 97%. The steps of `ra`, written as ordinary functions `extern "sysv64"` whose last act is the call of the next step, take 11.1-11.5 cycles
per token where `ra` takes 10.7-11.2 and `rd` 19.5-20.5: 1.75-1.77 times as fast as `rd`, and 3% (0.35 cycles) behind `ra`. LLVM turns each
of these calls into a jump. Rust does not promise that, but a test and a script notice if it stops being so, and at worst the stack
overflows; results never become wrong. If one does not want to rely on it: the same steps with the jump written in `asm!` are 4% behind `ra`
(x86-64 only). With a loop that calls step after step, for which nothing but the language is needed, they take 35% more time than `ra`, yet are still
1.35 times as fast as `rd`.

The deliverable is `final/`, a crate of its own for stable Rust 1.98 and later, without feature flags and target flags:

| file | what |
|---|---|
| `final/src/tail.rs` | the parser, one file, commented; the form of the steps is `cfg(steps = "jump" / "asm" / "return")` |
| `final/build.rs` | picks the form: "jump" with optimisation on x86-64 and aarch64, otherwise "return"; `STEPS=...` overrides |
| `final/tests/small_stack.rs` | parses 103 small programs, 50,000 repetitions each, on a stack of 64 KB |
| `final/tools/steps_taken.py` | which steps that test does not take (today: only `wrong`, which is for illegal programs) |
| `final/tools/check_steps.py` | reads the machine code of a binary or library and finds every step that calls a step |
| `final/tools/check_all.sh` | does that for 14 kinds of builds of one target |
| `final/src/{tape,roles,kinds}.rs`, `final/src/bin/hash.rs` | input and output as in the lab; tree hashes for comparisons |

Its grammar is that of rdmax's `rd` of 15:22 and `ra` of 16:01 (both unchanged when I compared them at 20:44). JavaScript only, like those.

## Timings of the deliverable (19:01-19:30, final state of the file)

| run | rd | ra | v3 | jump | asm | return |
|---|---|---|---|---|---|---|
| corpus/x, normal order of functions, 7 rounds | 19.56 | 10.97 | 11.13 | **11.21** (1.75 x rd) | 11.37 (1.74) | 14.58 (1.34) |
| the same, repeated | 19.46 | 10.66 | 11.04 | **11.10** (1.76) | 11.24 (1.73) | 14.40 (1.36) |
| corpus/x, median of 8 orders of functions, 5 rounds each | 20.50 | 11.20 | 11.59 | **11.55** (1.77) | 11.56 (1.75) | 15.07 (1.35) |
| corpus/js (11 large files), 9 rounds | 20.86 | 11.81 | 11.71 | **12.08** (1.71) | 12.34 (1.69) | 15.89 (1.31) |
| corpus/min (minified), 9 rounds | 22.52 | 11.97 | 11.94 | **12.47** (1.81) | 12.89 (1.75) | 16.00 (1.41) |
| corpus/x, built for any x86-64 (as oxc ships), 7 rounds | 19.96 | - | - | **11.46** (1.76) | 11.44 (1.73) | 14.97 (1.32) |

Time relative to `ra`, within each run, median (smallest to largest) of the 8 orders: jump 1.030 (0.934-1.056), asm 1.040 (0.974-1.081), return
1.346 (1.139-1.366), v3 1.039 (1.019-1.094). Over all 23 runs of shuffled binaries since 15:11, "jump" is 0.36 cycles per token behind `ra` (middle
half of the runs: 0.29 to 0.45).

The first pass (classes of all tokens, and what follows an operand) exists for AVX2, SSE4.1 and NEON and without vectors, chosen when the
program runs. What the width means, form "jump", corpus/x, 7 rounds: 32 bytes 11.21, 16 bytes 12.20 (1.61 x rd), no vectors 17.81 (1.11 x rd).
So on aarch64 the 16-byte figure is the better guess. Without vectors *and* with the form "return" nothing is left of the gain (not
measured together; 17.8 + 3.4 = 21).

## Where the gain of `ra` over `rd` comes from

Variants of the same grammar, all in one binary, output identical to `rd`. Cycles: medians of 8 orders of functions with 5 rounds each (e and s: an
earlier series of 8 orders with 3 rounds, scaled by `ra`). Instructions: callgrind, angular.js, first pass included.

| variant | what it is | cycles/token | x rd | instr./token |
|---|---|---|---|---|
| rd | recursive descent, visits every token | 20.50 | 1 | 38.9 |
| rv | rd's recursion on classes from the first pass, every token visited | 16.40 | 1.26 | 31.9 |
| re | rv, but visits events only | 15.00 | 1.37 | 29.2 |
| l0 | explicit stack, one function: `loop { match step }` | 15.91 | 1.31 | 23.2 |
| l2 | l0, next step prepared | 15.04 | 1.36 | 26.3 |
| n0 | a function per step, state in registers; tables hold numbers of steps, a second table their addresses | 12.73 | 1.62 | 16.8 |
| d0 | tables hold the addresses of the steps; all steps share one dispatch jump | 11.80 | 1.73 | 16.8 |
| b0 | d0, every step has its own jump | 11.69 | 1.75 | 16.5 |
| d2 | d0, next step prepared | 11.29 | 1.79 | 17.9 |
| **b2** | b0, next step prepared: this is `ra`, written by me | 11.08 | 1.84 | 17.5 |
| ra | rdmax's | 11.20 | 1.85 | 18.1 |
| e0, e2 | b0, b2, but every token is an event | 14.7, 14.3 | 1.37, 1.42 | 18.5, 20.2 |
| s0 | b0 with stable `extern "sysv64"` functions | 12.0 | 1.69 | 16.6 |
| s5 | b2 with stable `extern "sysv64"` functions | 11.45 | 1.79 | 17.2 |
| tj | s5 with today's grammar: the deliverable, form "jump" | 11.55 | 1.77 | 18.0 |
| t1 | trampoline: a step returns the next step and event in two registers | 14.59 | 1.42 | 24.4 |

What each change is worth, in cycles per token of a run in which `rd` takes 20 (`tools/pairs.py`; median over 23 runs, 15 for rv, 8 for e and
s; the middle half of the runs lies within 0.2-0.4 of it):

| question | change | cycles | share of the 9.0 that `ra` gains |
|---|---|---|---|
| (1) events, SIMD classes | rd -> re | -5.1 | 57% |
| | of that: classes and "what follows an operand" from SIMD (rd -> rv) | -3.8 | |
| | of that: visiting events only (rv -> re) | -1.5 | |
| (2) explicit stack, lean state | re -> d0 | -3.1 | 35% |
| | of that: the explicit stack in one loop (re -> l0) | +0.65 | |
| | of that: one function per step, state in registers (l0 -> n0) | -2.9 | |
| | of that: addresses instead of numbers of steps in the tables (n0 -> d0, b0) | -0.9 | |
| (3) own dispatch jump per step | d0 -> b0; prepared: d2 -> b2 | -0.1; -0.2 | 1-2% |
| (4) preparing the next step early | b0 -> b2 | -0.55 | 6% |
| (5) calling convention | stable (s5, tj) instead of preserve_none (b2) | +0.4 | 4% |

- The order matters for (1): with the steps in place, visiting events only is worth 2.8-2.9 (e0 -> b0, e2 -> b2), twice as much as in the recursion.
- The explicit stack is not what makes `ra` fast. In one function with a loop it is slower than recursion over the same events. What counts is
  that every step is a small function of its own: the compiler then keeps the state in registers, and a rare case in one step cannot
  force the others to save anything.
- One shared dispatch jump costs next to nothing on this machine; presumably its predictor goes by the history, not by the address of the jump.
  Older processors may differ. Not tested on Zen 3.

## What was tried, form by form

**Functions that end with a call (sysv64).** Six integer registers carry arguments, eleven do with preserve_none. All lanes lie at constant
distances from one base pointer, so the state is: base, position `p`, position `q` and class of the next event, top of the stack, table of the
current place, and the entry that the current brackets stand on (`fp`), which goes into xmm0. Six ways of sharing out the registers
(`src/st/`: s1, s2, s3, s4, s5, s7) differ by 1-2%, no more than function layout does. What matters more: a step that contains a call
to an ordinary function saves the state's registers around it on *every* way through the step, even if the call is rare. Therefore rare calls sit
in steps of their own and steps are `#[inline(never)]`. Breaking that rule cost 5 to 7 pushes in hot steps.

**One function with `loop { match }`.** 15.0 cycles with the next step prepared, 15.9 without: hardly better than recursion over events. LLVM
(23.1.5) does not copy the dispatch jump into the arms: one jump for about 150 arms, plus three for nested matches. Told to
(`-C llvm-args=-tail-dup-pred-size=1000 -C llvm-args=-tail-dup-succ-size=1000`, about 150 copies), it gets to 13.2 and 13.4 in a binary where `rd`
takes 20.3, `re` 14.6, `ra` 11.0. So copying does matter in this form, by 2 cycles, although sharing a jump as such costs nothing
(d0, b0). My explanation, not proven: with one dispatch point all state has to be in the same places there. The flags are for a whole program
and not something to ship.

**Trampolines.** A step that returns the next step and event in rax and rdx (t1) takes 14.6 cycles, the "return" form of the deliverable, with its state
in memory, 15.1. The call, the return and the reloads cost about 7 instructions per token, and all steps share one indirect call.

**`asm!`.** The form "asm" is the same source with `mov rsp, [base - 16]; jmp next` instead of the call. It costs 0 to 0.1 cycles more than "jump"
(23 runs; middle half 0.0 to 0.5). Hand-written or naked hot steps were not written: what they could win is bounded by `b2`, whose steps have
all registers for themselves: 0.4 cycles, 3.5%.

**Not tried:** profile-guided optimisation, BOLT, the code generators Cranelift and GCC.

## What is guaranteed, what merely works, and how a build checks it

| form | who promises that the stack does not grow | what goes wrong if it fails | where it works |
|---|---|---|---|
| "return" | the language | - | everywhere |
| "asm" | the instruction itself; relies on the rules for `asm!` blocks that do not return, and on leaving frames without destructors | - | x86-64, every build, also opt-level 0 |
| "jump" | nobody: LLVM's sibling call optimisation does it at every opt-level but 0 | the stack grows with every event, a large file overflows it; results stay right | x86-64, aarch64 |

LLVM makes a jump of the last call if caller and callee have the same calling convention, all arguments are in registers, no local variable's
address escapes, no local needs an alignment above 16 bytes, and nothing is left to do after the call. The file keeps to these rules everywhere.

What a build can do:
1. `build.rs` chooses the form from what it can see (`OPT_LEVEL`, which cargo sets per package, overrides included; target; flags).
2. `cargo test` runs `tests/small_stack.rs`. It fails, as it should, for "jump" at opt-level 0. It takes 103 of the 104 steps, all but `wrong`
   (`tools/steps_taken.py`, by callgrind). Until 20:50 it took only 92, although a comment claimed all: the claim was checked late.
3. `tools/check_steps.py <binary or rlib>` reads the machine code (x86-64, aarch64; ELF, COFF, Mach-O) and lists every step that calls a step, by name,
   through a pointer, or through a piece of code LLVM has cut out. It needs symbols, so it has to look at an unstripped build.

## Without optimisation, with other flags, on other targets

At opt-level 0 every step calls the next one: the checker lists 171 calls of steps by steps, and the test overflows its stack. `build.rs` picks
"return" there, with which the test passes; "asm" passes as well.

Form "jump", no step calls a step (checker, and the control at opt-level 0 with 171 complaints each time):

| | x86-64 Linux | aarch64 Linux | aarch64 macOS | x86-64 Windows | aarch64 Windows |
|---|---|---|---|---|---|
| opt-level 1, 2, 3, s, z | yes | yes | yes | yes | yes |
| like oxc's coverage profile: 256 codegen units, unwinding, debug assertions, overflow checks (opt-level 2 and 1) | yes | yes | yes | yes | yes |
| frame pointers; debug info; coverage instrumentation; profile generation | yes | yes | yes | yes | yes |
| x86-64-v3, x86-64-v4, static relocation | yes | | | | |
| fat and thin LTO (whole program) | yes | | | | |
| address and leak sanitizer, mcount, xray, stack protector, cf-protection, function-return thunks, retpolines (nightly flags) | yes | | | | |

Where it fails: thread sanitizer (168 complaints) and memory sanitizer (148), which put code behind each call; `-C no-prepopulate-passes` (166);
`-C control-flow-guard` on x86-64 Windows (90), see the bugs below. `build.rs` picks "return" when it finds one of them in RUSTFLAGS (tried: thread,
memory, opt-level=0, control-flow-guard: 0 complaints each). oxc does not use control-flow guard (looked for in its .cargo, .github, Cargo.toml,
napi, apps, justfile).

Only x86-64 Linux was run. For the others the machine code was read. On aarch64 the step for `+` is 13 instructions, that for `;` 27, without a
frame, with all seven arguments in registers, and ending with `br x7`. The NEON version of the first pass (59 instructions for 16 tokens) was tested by compiling its
text against a model of the intrinsics in plain Rust (`src/neon_model.rs`, parser `tn`): that tests my use of the instructions, not the
instructions. `cargo test` on an Arm machine tests the real one (`first_pass_at_every_width`). On other processors the form is "return" and the
first pass goes token by token; wasm32 was compiled, not run.

Cost in a normal position-independent program: 36 KB of code (rd: 26 KB), 69 KB of tables, and 207 KB of relocations, since a table entry is the
address of a step (8,600 of them). In a shared library or a PIE the loader has to fill them in at start; I estimate 20-50 microseconds, not
measured. Tables of step numbers would avoid that and cost 1 cycle per token (n0 against b0). Stable Rust has no constant differences of
addresses, which would be the usual way out.

## Correctness (everything compared with today's `rd`: same verdict, same roles and links)

The file was timed at 19:01-19:30. Afterwards only comments, line breaks and the constant for 32-bit targets changed: code, constants and tables of
the lab's binary are byte for byte the same as in the binary that was timed. The delivered state (md5 of `final/src/tail.rs`: 3ea2b674...) was
tested once more at 20:44 (`asm/final_last.log`).

- corpus/x, js, min, small: 3,954 files, 21,030,987 tokens: jump, asm, return, and the first pass at 32, 16, 0 bytes and the NEON text: all the same.
- Held-out packages (`tools/cmpheld`): 32,753 files, 90,050,357 tokens: the same six, 32,751 the same, 2 refused by `rd` and by all of them.
- `final/` built on its own by stable Rust for any x86-64: the hashes of all 3,954 trees equal those of `rd`, at 32, 16 and 0 bytes. Built at
  opt-level 2 with overflow checks and debug assertions, at opt-level 0, with fat and with thin LTO: 25 files (corpus/js and small), the same.
- Mutants, short programs with random changes, 89% of them illegal: no difference in verdict or tree:
  tj 57.5 M, ta 75.3 M, tr 24.4 M, NEON text 28.8 M, 16 bytes 87.3 M, no vectors 48.4 M (seeds 31-36). Before the last change of the first pass: tj 62.3 M,
  39.7 M longer programs, 59.0 M random walks, ta 69.5 M, tr 64.4 M.
- AddressSanitizer, mutants: tj 6.0 M, tw 5.1 M, tp 5.0 M, tn 1.8 M (before: tj, ta, tr 15 M each); with every input buffer exactly as long as
  documented and guard patterns behind the output lanes: tj 58 K, ta 73 K, tr 97 K, tw 74 K, tp 74 K, tn 89 K programs. No error, no difference.
- The unit test compares the lanes of the first pass at all widths on 20,000 random token rows. It found that my first NEON version gave the kind
  `Invalid` the class 0 instead of "error"; no program had shown it.

## Bugs and traps found

1. In `rd` and `ra` as of 12:38 (rdmax's folder; replaced there at 15:22 and 16:01): `import .` was accepted, and `ra` never returned from cut-off
   programs such as `class a { b ( ) { import .`. Everything derived from the 12:38 `ra` has this; `swarm/threadts/src/ra.rs` still is that version
   but for one line. Found with mutants; the watchdog in my copy of the mutation tester prints the program.
2. rustc 1.100.1 / LLVM 23.1.5, `extern "rust-preserve-none"`: the twelfth integer argument travels in rax, and a tail call through a pointer loads its
   target into rax. The argument is lost, silently, at every opt-level. `asm/pn/pn12b.rs` (26 lines) shows it: "12 arguments: WRONG", 11 are right.
   `ra` and everything derived from it in the swarm pass 10 or 11 today: **one more argument would break them.** I found no report of it.
3. LLVM 23.1.5, `-C control-flow-guard`, x86_64-pc-windows-msvc: a call through a pointer to an `extern "sysv64"` function does not put the target into rax,
   where the guard's dispatch function expects it, but where the next argument would go; `win64` pointers are fine. Read from the machine code of
   `asm/cfg/cfg.rs`, not run.
4. The shared mutation tester reuses its buffers, so AddressSanitizer cannot see reads just past the end of an input. `fuzz/src/bin/exact.rs` gives every
   program buffers of the documented size.

## What went wrong on the way

- A comparison at 16:00 was void: the build had failed and the old binary ran. `tools/b.sh` stops now.
- Instruction counts before 19:30 left out the first pass (3.0 per token) although I had written the contrary; all were counted again
  (`tools/count.sh`; cross-checked by differences of whole program runs).
- My port of today's grammar had one mistake (a template on a new line behind `a?.()` was accepted); mutants found it.
- My first pass without vectors had branches and took 19 cycles per token more than AVX2, which made the file slower than `rd` (0.70). Without
  branches it is 6.6 more.
- The file did not compile for 32-bit targets until 19:54 (a constant with bit 63).
- State packed into one register (r3, t1) crashed at first, because position -1 did not survive 32 bits.

## Not proven, open

- Nothing was timed on Zen 3 or Arm. (3) and (4) of the table are the most likely to look different on another processor.
- Rust 1.98 was not at hand: checked with clippy's `incompatible_msrv` (which does complain when the crate claims 1.85), not compiled.
- The variants in `src/st` have the grammar of 12:38, `rd`, `ra`, tj, ta, tr that of today. `rdo` and `rao` are the old ones: 1-2% apart from the new.
- TypeScript, errors with messages, and an AST are not part of this.

## How to reproduce

    cd /tmp/claude-0/s/869047970030/scratchpad/swarm/stable
    tools/b.sh                                      # lab with all variants
    ONLY=rd,ra,tj TAG=stable ROUNDS=7 /tmp/claude-0/s/869047970030/scratchpad/tools/perf target/release/project /tmp/claude-0/s/869047970030/scratchpad/corpus/x
    tools/series.sh                                 # all timings of this report; output of 19:01: asm/time3.log
    tools/table.py '2026-12-25 19:01' corpus/x 'project\.[1-8] '   # averages from the ledger; tools/pairs.py: single changes
    tools/count.sh <file> <parser>...               # instructions per token
    tools/cmpheld $PWD rd,tj,ta,tr                  # held-out packages
    tools/verify.sh                                 # mutants, AddressSanitizer (needs fuzz/ built)
    tools/final_checks.sh                           # everything about final/ by itself; output: asm/final_checks.log

Names in the lab: tj, ta, tr = the final file as "jump", "asm", "return"; tw, tp = tj with 16-byte vectors, without vectors; tn = NEON text on its
model; `tail` = form chosen by `build.rs`. `asm/REPORT_interim.md` has the notes of the day in the order they were written.
