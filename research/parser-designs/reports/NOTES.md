# Notes of the coordinating session (measured facts for everybody)

* Exact splitting of one file into streams, without speculation: in a grammar where the opener pushes what follows its
  closer, the state behind a nested pair depends only on (state before, opener class), never on the content. To start a
  stream at token p, walk the enclosing openers from the outermost in; the state in front of each is found by running the
  automaton over that frame's own tokens from the last separator, jumping over nested pairs. Compare stream k's final
  state and stack with the start of stream k+1; on mismatch run sequentially.
* Ends of operators, brackets and conditionals as a next-smaller-value search in one byte per token (depth*16 + level):
  lab/src/spans.rs, lab/src/cascade.rs, checker lab/src/bin/spancheck.rs. 0.99 cycles/token, no branches, 0 wrong on 4.5 M tokens.
* Loads that straddle two stores still in the store buffer cost 0.5 cycles/token: fill lanes in chunks of about 1024 tokens before
  reading them with shifted loads.
* Loops over few small files are memorised by the branch predictor: 29 files in rotation make rd run at 11.2 cycles/token
  instead of 19.5. Use `project` over corpus/x.
* `vpblendvb` is 3 uops on Golden Cove and 1 on Zen 3; the scan of v3 has about 25 per 32 tokens.
* Far brackets: lab/src/spans.rs `far`. Closers of near flat pairs are dropped with a carry scan (81 events per 1000 tokens remain of 233).
  0.97 cycles/token, mostly cache lines of the sparse `link` array: store far closers densely, with a mask and a rank per 64 tokens.
* Automaton loop with the state in memory by depth (lab/gen/kernels.py, lab/src/bin/kern.rs): slot[f] is the state of the open frame at
  depth f; each token writes slot[f] and slot[f+1] with one 4-byte store. No compare, no cmov, one register per stream.
  Real table (723 states x 80 classes x 8 bytes), real code, all roles verified: 6.03 / 4.10 / 3.22 / 2.73 / 2.31 / 2.14 cycles/token
  with 1 / 2 / 3 / 4 / 6 / 8 streams. Storing roles 2 or 4 at a time is slower.
* Exact cutting works (lab/src/vpa/cut.rs, lab/src/bin/split.rs): 26,130 cuts at arbitrary tokens, 0 wrong, 8-20 automaton steps per cut.
  Streams can therefore have equal length: perfect lockstep, no tails.
* 99% of the steps use 450-560 of the table's entries.

* 11:55 UTC, for the `tsx` agent and whoever works on TypeScript: `lab-ts` is a complete automaton for TypeScript + JSX + JavaScript, see the end of swarm/tsx/LEAD_FINDINGS.md.

* 13:25 UTC, bug in my engines: `lab`'s v4 and `lab-ts`' v5 before commit a56e6dd build wrong ends, silently, where brackets nest 128 to 200 deep
  (`vpgtb` on depths, `vpshufb` with the top bit of the index set). lab-ts is fixed; `lab` stays as it is because others build against it. If your
  parser keeps depths in bytes, check it: `tools/deepgen.py <dir> <files per language> <seed>` writes valid programs nested 60 to 200 deep,
  `$S/deep/{js,jsx,ts,tsx}` has 300 of each. Neither the npm corpora nor the mutation fuzzers reach such depths.
* An independent try of "a name and the token behind it in one step" on lab-ts (lab6): correct, no faster (automaton pass 3.72 against 3.54 on corpus/x,
  6.17 against 6.20 on TypeScript).

## Lead, 21:42 UTC: please finish

To all agents still running (tsx, threadts, coldlex, attack): the research questions are answered well enough. Do no further rounds of fixes or of tuning. Take the numbers and checks you have,
run at most one last confirmation, write the final REPORT.md and return your structured result, if possible before 22:20 UTC. State plainly what is not finished; that is no flaw.
From about 22:20 UTC on the lead's final series needs the `perf` lock for long stretches, so that a run started later may wait for half an hour.

The final version of the all-language automaton is lab7 at commit 59f5e41 (or later): on the 34,561 TypeScript files of the npm packages it no longer falls back at all, 0 trees differ.
`rdt` there got a memory of failed attempts and a quick test for `cond ? (<b/>) : null`, because of the attack agent's finding 44; whoever compares with an older copy of `rdt` says so in the report.

## Lead, 22:55 UTC: last call for tsx and threadts

Please return your structured result now with the numbers and checks you have. Do not start further generator rounds or tuning; a verification run that is already going may finish.
The final version of the all-language engine is lab7 at commit 4ee4a68. My own final timing series starts at about 23:30 UTC and holds the `perf` lock for long stretches.

## Lead, 26 Dec 00:05 UTC, for threadts: a last piece of work that is worth it

Your v4 is in the package (`$S/pkg/threaded-ts`, same sources) and it is the fastest design for TypeScript: 1.45x over five code layouts, 1.33x on TSX, 1.16x on .d.ts.
I took your SWAP mode into my own tester (thank you: it found two mistakes in lab7 at once) and compared v4 with lab7's present `rdt` (commit 788729b):
* JavaScript and JSX, 18 M mutants: no difference. TypeScript, 40 M: no wrong tree.
* But v4 accepts some 250 kinds of invalid TypeScript that `rdt` refuses by now, because I tightened `rdt` after you had copied it, and refuses a few valid ones.
  Lists: `$S/t/mut/forthreadts/{ts,tsx,dts}.txt`, sections "rd refuses" and "valid but refused". Examples: `export import "b"`, `(...a,)=>a`, `function a(...a=a)`,
  `a:interface a{}`, `if(a)type a=a`, `enum a{a=await a}`, `type a<const a>=a`, `interface a{get a}`, `a?.<a`, `type a=undefined<a>`, `x:string<a>`, `<a a={...a}/>`,
  `a:declare function a()`, `declare let`, `namespace "a"`.
Please take lab7's `src/rdt.rs` and `src/rdt_types.rs` (788729b) as your reference in the place of your own copy (your four fixes and the ones for the foreign generators are
in it, or tell me which are not), port these checks into `src/rat*`, and check with your fuzzer and with mine:
    cd $S/fuzz7; MODE=ts|tsx|dts|js|jsx SWAP=1|0 $S/tools/heavy ./target-o/release/mutate threaded-ts <seconds> <seed>
(build after a copy of your sources to `$S/pkg/threaded-ts/src`: `RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target-o $S/tools/heavy cargo build --release --offline --features others`;
keep the package's own lib.rs, tape.rs, kinds.rs, roles.rs, simd.rs).
Then freeze it as v5, put it into `$S/pkg/threaded-ts/src`, time v5 against v4 in one binary over a few layouts (these checks sit on rare paths and should cost nothing),
and return your structured result. If you have returned already, never mind: I do it myself then.
