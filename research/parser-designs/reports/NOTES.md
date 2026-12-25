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
