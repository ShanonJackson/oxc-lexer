# Builders that put every node at its place at once, behind the JavaScript automaton

## Summary

The crate $R/ast/inplace holds three complete builders behind the unchanged automaton (`joined::pda`, used by path). All three write the tree of oxc_parser for all
JavaScript that the automaton accepts; what it refuses returns `Err`.
The answer to the research question is no: the hard-to-predict branch per event can be avoided, but the result is slower than the tail-calling parser. The best builder,
with the automaton in front, takes 1.6 | 1.7 times as long (plain | minified) with the same leaf pass in the same process.
`inplace` (src/backward, the best) goes from right to left in blocks of 4,096 tokens.
A node becomes the value of its own last token. Inner nodes come first in this order, so the value in front of the end of a right side is the whole right side.
It therefore needs no operand stack, no precedence and no search for a place. Every kind of node has its own loop over bit masks; brackets and operators are driven by
tables.
A second pass from left to right gives operators their left sides, then elements go to their lists and statements to theirs. What a later block needs waits, sorted by
token.
`inplace-ordered` (src/ordered) goes token by token with a `match` per role. It uses the rotation at an open place that the brief describes; the place is found by a SIMD
search for the nearest open one.
`inplace-uniform` (src/uniform) uses the same rotation, but in one loop per step of the work, driven by tables. Only rare roles have handlers.
All three write list elements straight to their final place, in one stream per depth and kind of list.
How low it can go: comments, automaton and leaves together cost 39 | 28 cycles per token before any builder starts, about 33 | 26 with the improved leaf pass of the
tail-calling agent. That parser needs 39 to 42 | 32 to 35 for everything.
A builder would have to take about 7 cycles to draw level. Mine takes 32 | 29. Writing the inner nodes alone costs 3.5 | 5, and expression operators alone 9 | 10 in the
best form I found. Even a free builder would be only 1.2 to 1.3 times as fast as the tail-calling parser.
The reason is that V3 saves .10 | .11 wrong guesses per token, worth under 2 cycles, and pays with about 46 more instructions. It has to find, sort and look up again in
the lanes what a jump already knows.
I decided to keep all three builders as modules because they are complete and correct. Numbers of the variants that lost are in $S/ast/work-inplace/report.md.
`examples/costs.rs` prints the cost of each pass. I deleted my earlier examples `lab.rs` and `indirect.rs`, which were already committed.

All timings are cycles per token from runs of `tools/perf`, `plain | minified`, every file parsed once per round: 379 plain files with 2.66 million tokens, 16
minified ones with 2.73 million, or 13 with 2.0 million where `ast-bench` picked them. The memory of the machine was slow in most runs (1.1 to 1.3 times its
best), so numbers of different runs differ by up to 10 %; compare within a run. Instructions and wrong guesses are simulated (`bpsim`, a model of a TAGE
predictor, about 0.5 million tokens) and marked as such.

## What a builder can hope for

* Fixed cost in front of any builder (`inplace/last-costs`): comments 6.9 | .0, automaton 13.3 | 12.5, leaves 19.2 | 15.5. Together 39 | 28. With the leaf and
  comment passes that another agent has improved meanwhile (`work-threaded/src.w9/common`) about 33 | 26. The tail-calling parser needs 39 to 42 | 32 to 35 for
  everything, with the improved passes in it.
* The passes of the automaton (`inplace/lab2`): classify 1.5 | 1.4, settle 2.3 | 1.4, cut .6 | .6, automaton 5.0 | 5.1, split 1.8 | 1.6,
  ends .9 | .8, far 1.1 | .9, looks .4 | .5.
* Writing the inner nodes: .17 | .23 nodes of 51 bytes on average per token. A loop that does nothing but write them takes 3.1 to 3.6 | 4.5 to 4.9, that is
  20 to 24 cycles for a line of memory that is in no cache.
* Guessing: one jump per event through a table of handlers costs 10.6 | 10.2 where the same loop without it takes 1.4 | 1.3. With similar roles merged 10.0 | 8.7;
  if only odd roles jump 4.6 | 3.6; if only the common expression operators jump .8 | 1.0. An indirect jump takes 2.5 to 4.1 ticks if it can be predicted, 14 to
  27 if its target is random among 2 to 32.
* A uniform action for all inner expression nodes, driven by a table, without a branch (41 instructions and 5 stores per event): 8.8 to 10 | 9.8 to 11.2 on
  the corpus, 2.7 to 2.9 | 3.4 to 3.6 if all its memory is in the nearest cache, 7.1 to 8.3 | 7.7 to 9.4 if only the nodes go to a ring of 8 KB.
* The nearest open place on the left (the `F` of the rotation) by a SIMD pass that mirrors `spans::ends`, 12 steps: 1.1 to 1.3 | 1.0 to 1.1.

So 8 cycles are what the expression operators take alone. Statements, functions, declarations, lists and patterns are what the rest of the time goes to; they
have little in common that a table could describe.

## The three complete builders (all in the crate, all with the trees of `oxc_parser`)

| | `inplace-ordered` (V1) | `inplace-uniform` (V2) | `inplace` (V3) |
|---|---|---|---|
| order | token by token, a `match` per role | a loop per step over 4,096 tokens | right to left, then left to right, a loop per kind of node |
| operators | rotation at an open place | rotation driven by a table | node at the last token of its right side, driven by a table |
| instructions per token, everything (simulated) | 102 \| 90 | 106 \| 93 | 99 \| 89 |
| wrong guesses per token, everything (simulated) | .44 \| .37 | .35 \| .27 | .25 \| .20 |
| cycles, builder without leaves (`inplace/last-costs`) | 42.3 \| 37.2 | 47.7 \| 45.3 | 32.3 \| 28.8 |
| cycles, everything (same run) | 82.3 \| 66.2 | 88.9 \| 75.7 | 71.6 \| 56.9 |
| speed against the tail-calling parser, same leaf pass, same process (`inplace/last-even`, `last-even.2`) | .53x \| .50x | .48x \| .44x | .61x \| .60x |

In the second of these runs, with slow memory: tail-calling parser 40.9 | 33.8, V3 65.8 | 57.5, V1 75.9 | 68.7, V2 85.9 | 79.4, leaves and comments alone 19.4 | 13.2.
By the size of the files (first run, plain): up to 6 KB V3 has .46x of its speed, up to 60 KB .50x, larger .62x. The conventional parser of stage 2 (`descent`) took
50.1 | 38.2 in a run in which V3 took 73.7 | 60.8 (`inplace/final-compare`, both with the shared leaf pass).

The tail-calling parser takes 52 | 43 instructions and .35 | .31 wrong guesses per token for everything (simulated); the leaf and comment passes in it 21 | 19 and
.035 | .014. The simulator counts each byte that `rep stos` clears as an instruction, which made the first counts of the three builders too high by 26 to 53 per
token; the numbers here are without them. They come from buffers that grow, and in a benchmark with several rounds they do not happen.

V2 lost although it guesses less than V1: it does more work per token. The handlers of the rare tokens (16.4 | 11.3) and the loop over brackets and operators
(16.2 | 21.7) are its largest parts.

V3 in `inplace/last-costs`: comments 6.9 | .0, automaton 13.3 | 12.5, leaves 19.2 | 15.5, lanes 2.7 | 2.7, right sides 15.5 | 14.3, left sides 2.0 | 2.4, elements
5.8 | 3.9, statements 6.2 | 5.5. The profile is flat: operators 4.8, brackets 3.0, ends that are far away 2.6, variables 2.4, sorting by loop 2.3, all other
expressions 2.0. In a loop over one small file, with everything in the cache, the builder still takes 27 (`05_NodeMaterial.js`) and 31 (`08_FilterDropdown.js`):
it is the work, not the memory.

## Variants that are not in the crate any more

* **The kernel of V3** (`kernel/`: only the frequent roles, no correct tree): 69.6 | 57.1 for everything, right sides 14.2 | 15.7, elements 4.4 | 2.8, statements 3.3 | 2.8.
  The complete V3 is hardly slower, so completeness is not what the time goes to.
* **V3 with one loop from right to left for all roles** (complete and correct, kept in `v3-first/`): right sides 26.7 | 19.9, with 35 | 27 instructions and
  .17 | .14 wrong guesses per token. Separate loops for brackets, dots, functions, operators, variables, `if` and the rest: 17.6 | 16.9 with 28 | 21 and .14 | .09.
  What the processor could not predict was what kind of node comes next.
* **Comments with a meaning (`PURE`) looked up at the end**, by sorting all calls: 7.2 | 0 of its own. Now their tokens are looked up from the lanes before the
  first block: .03.
* **The bracket around a token by a search back to its opener**: 2.9 in plain code, because every statement in a long body searched again. Now the search
  stops at the last token whose bracket is known.
* **Block size**: V1 whole file 93 | 79, 256 tokens 83 | 71, 1,024 84 | 71, 4,096 80 | 68. V3 1,024 79 | 68, 2,048 78 | 62, 4,096 77 | 66 (noisy). Smaller blocks fit into the
  nearest cache, but every block ends about 15 loops, and each end is a wrong guess.
* **Values for the whole file instead of a window that moves along**: 3 to 4 more in the leaf pass, up to 8 in files above 600 KB.
* **Brackets with a branch for near and far closers** instead of always looking up both; **an expression statement with a branch** instead of a node that may be
  overwritten: together less than 1, not certain.
* **Asking for memory ahead** (`prefetchw`, 1 KB ahead): right sides -.5 to -1.3, elements -.1 to -.6, statements 0 to -.8. The same in handlers and declarations:
  nothing (not kept). Asking for the token behind a long bracket, with larger first pieces for the lists: 1.5 to 2 less.

## The ideas of the coordinator

1. *Values go where they belong at once.* Holds. There is no operand stack, and nothing is copied but `case` clauses, bound properties and parts of templates.
2. *`fields[depth][bound]` and a mask with `lzcnt`.* The same as a search for the nearest open place, 32 tokens at a time (V1, V2). Either way a chain of loads
   and stores connects one operator with the next. V3 needs no such place at all.
3. *A stream per depth and kind of list.* Holds, in all three. About 23 instructions per element, and the address of the next element is a chain through memory
   (5 cycles per element of the same depth). Declarators can lie behind their `var` at once, since their number can be counted.
4. *One action for many roles from a table.* Holds for operators (57 instructions) and brackets (40). It does not carry over to statements, functions and
   declarations: their nodes have too little in common.
5. *Order-free building.* V3 is the simplest form of it: going from right to left, the end of the right side is all that is needed, since everything inside
   is done by then and the outermost of several nodes with the same last token comes last. Precedence never has to be looked at.
6. *`else`, ends of nodes, expression statements*: a pass of its own from left to right with one entry per depth: 6.2 | 5.5, .04 | .05 wrong guesses.

## Why it ends here

V3 guesses wrong .10 | .11 times less often per token than the tail-calling parser. At about 17 cycles each that is worth 1.7 | 1.9 cycles. It pays with 47 | 45
more instructions per token. Apart from wrong guesses both parsers finish only about 1.5 to 1.6 instructions per cycle, because of the memory and of steps
that wait for each other, so these cost nearly 30 cycles. Measured were 25 | 23 more in all.

In stage 1 the automaton won because the parsers behind the lexer guessed much more and wrote less. Now the conventional way has one jump per event as well, but
it does everything at that jump: what a token is, where its value goes, and the node. The automaton writes its answers to lanes first, and the builder has to read
them, find its tokens, sort them, and look up again what the jump knows for nothing.

To draw level with the tail-calling parser, the builder would have to take about 7 cycles. The floor for the memory alone is 3.5 | 5, and the expression
operators alone take 9 | 10 in the best form that was found. So this is out of reach, and even a builder that costs nothing would only be 1.2 to 1.3 times as
fast as the tail-calling parser.

## Found late

Programs from the grammar (`generator/`, `gram`) found what 8,443 files and 24 million damaged pieces had not: in V1 and V2 a suffix behind a class with
`extends` (`class extends a {}.b`) went to the operand of `extends`, and `new class extends a {}(b)` crashed. V3 has no such places and was right. Valgrind's
memcheck found two reads one entry in front of a lane in V1 (a program that begins with `var` or a class, and an empty one). All of it is fixed.

## Checks

* **--check on 3,954 JavaScript files (fetched/js, corpus/js, corpus/min, corpus/small), final sources, build with debug assertions, all three designs** 3,954 same trees
  each; different 0, refuses more 0, accepts more 0
* **--check on swarm/tsx/corpus (JavaScript files only), all three designs** 4,470 plain and 19 minified same, different 0; 40 refused by the automaton
* **--cases generator/cases.txt (68 of 1,187 cases are JavaScript)** 25 'ok'/'fb' cases refused, the same list for all three, all refusals by the automaton (decorators,
  JSX, import defer/source, using, accessor, class{}{} as heritage, `-a\n{}\na**b`); no wrong tree
* **--fuzz with --show 1000000, inplace, seeds 1, 2, 9, 10, 51, 52** about 31 million pieces with every finding shown, plus 25 million with the short list; no other tree,
  no crash
* **--fuzz, inplace-ordered: seeds 5, 6 before its last fixes, 53, 54 after the `extends` fix, 57, 58 with the final code** 11.5, 11.4 and 10.3 million pieces; no other
  tree, no crash. The first set did not find the `extends` bug
* **--fuzz, inplace-uniform: seeds 7, 8 before its fix, 55, 56 after** 12.2 and 7.4 million pieces; no other tree, no crash. The first set did not find the `extends` bug
* **Blocks of 64 instead of 4,096 tokens, to test what waits across blocks (inplace seeds 21, 22, 31, 32; inplace-ordered seeds 33, 34 before its last fixes)** 15.1 and
  3.7 million pieces, partly up to 3,000 tokens long; no other tree, no crash; the 3,954 files also same for inplace
* **Programs made from the grammar (gram)** Found wrong trees and a crash in inplace-ordered and inplace-uniform (suffix behind a class with `extends`). After the fix
  50,745 programs each without another tree; inplace about 74,000 runs, never wrong. After one more small change to inplace-ordered only 5,343 were repeated
* **Valgrind memcheck (invalid accesses and undefined values)** Found two reads one entry in front of a lane in inplace-ordered, fixed. Now 0 errors: inplace on
  corpus/small, the case list, jquery, lodash and 231,000 fuzz pieces; final inplace-ordered and inplace-uniform on 31 class cases and about 40,000 pieces each
* **Clean build in the shared workspace from an empty target directory** No errors, no warnings
* **With the improved leaf pass of the tail-calling agent (private workspace)** Compiles with one warning; 3,954 files different 0 for all three, but with the code before
  the `extends` fix and before prefetching

## Numbers

* **Unit of all rows: cycles per token, plain | minified. inplace/last-costs (host 1.04, memory 1.15, shared common; 379 files with 2.66 M tokens | 16 files with 2.73 M).
  Passes in front of the builder** comments 6.9 | 0.0, automaton 13.3 | 12.5, leaves 19.2 | 15.5
* **inplace/last-costs: builder of `inplace`, without leaves** 32.3 | 28.8 (lanes 2.7 | 2.7, right sides 15.5 | 14.3, left sides 2.0 | 2.4, elements 5.8 | 3.9, statements
  6.2 | 5.5)
* **inplace/last-costs: builder of `inplace-ordered`, without leaves** 42.3 | 37.2 (lanes 4.0 | 3.4, handlers 38.3 | 33.8)
* **inplace/last-costs: builder of `inplace-uniform`, without leaves** 47.7 | 45.3 (handlers 16.4 | 11.3, lanes 4.1 | 3.7, nodes 16.2 | 21.7, lists 8.1 | 7.2, program 3.0
  | 1.3)
* **inplace/last-costs: everything behind the lexer** inplace 71.6 | 56.9, inplace-ordered 82.3 | 66.2, inplace-uniform 88.9 | 75.7
* **inplace/last-even.2: all designs in one process with the improved leaf pass (13 minified files). Memory 1.38 times slower than at its best: ratios valid, absolute
  values too high** threaded 40.9 | 33.8, inplace 65.8 | 57.5, inplace-ordered 75.9 | 68.7, inplace-uniform 85.9 | 79.4, leaves and comments alone 19.4 | 13.2
* **Speed against threaded, inplace/last-even and last-even.2** inplace .61x, .62x | .61x, .59x; inplace-ordered .52x, .54x | .51x, .49x; inplace-uniform .48x, .48x |
  .44x, .43x
* **inplace/last-even: `inplace` against threaded by file size, plain** up to 6 KB .46x, up to 60 KB .50x, larger .62x
* **inplace/final-compare: against the conventional parser, both with the shared leaf pass, separate programs, before prefetching (memory 1.31)** descent 50.1 | 38.2,
  inplace 73.7 | 60.8
* **inplace/last-compare: threaded in its version of 13:36, separate program (memory 1.17)** 39.5 | 32.3
* **inplace/lab2: the automaton's passes** classify 1.48 | 1.42, settle 2.29 | 1.37, cut .62 | .61, automaton 5.03 | 5.09, split 1.76 | 1.62, ends .92 | .80, far 1.11 |
  .92, looks .35 | .49
* **inplace/lab1 to lab4 and jumps: table-driven action for all inner expression nodes, without a branch** 8.8 to 10.0 | 9.8 to 11.2; with all memory in the nearest cache
  2.7 to 2.9 | 3.4 to 3.6; only writing the nodes 3.1 to 3.6 | 4.5 to 4.9
* **inplace/jumps: cost of one jump per event through a table of handlers** all roles 10.6 | 10.2, similar roles merged 10.0 | 8.7, only odd roles 4.6 | 3.6, only common
  expression operators .8 | 1.0
* **inplace/profile-hot and final-hot: builder of `inplace` with one small file in the cache** about 27 (05_NodeMaterial.js) and 31 (08_FilterDropdown.js)

## What is missing

* The goal is not reached: the builder takes 32 | 29 cycles per token, not 8, and the whole is slower than both conventional parsers.
* JavaScript only, without JSX and TypeScript, like the automaton. The conventional parser has to stand behind it.
* The automaton also refuses legal JavaScript outside of the case list: `++(a.b)`, `new new a`, contextual keywords as names in some places, some forms of class heritage.
* All three accept what oxc_parser refuses, as listed in the README: `const a` without a value, a field named `constructor`, generator/get/set constructors, `new.target`
  outside of functions, duplicated exports, several default exports.
* The final code was not checked again with the improved leaf pass, only timed with it. Repeat --check and --fuzz once that is merged.
* Instructions and wrong guesses are simulated (Valgrind, a model of the branch predictor), because the machine has no hardware counters.
* Memory was slow in all late timings (1.15 to 1.49 times its best), so absolute numbers may be a few cycles too high. The comparison with `descent` is from an older run;
  its plain row in the last run was disturbed.
* The pass costs with the improved leaf pass were timed only once and disturbed, so the split by pass exists only for the shared leaf pass.
* `trait Stretch` in $R/ast/inplace/src/backward/builder.rs becomes unused when the improved common arrives and should be deleted then.

## Remarks on shared code

* The improved leaf and comment passes ($S/ast/work-threaded/src.w9/common) are not in ast/common yet. Until then comparisons between `threaded` and the others are uneven
  by about 5 | 3 cycles per token.
* --fuzz and --programs print only the 5 most frequent findings, so a rare 'another tree' goes unnoticed. They should always print those first; until then use --show
  1000000.
* --programs prints nothing before its end and spends most of its time on shortening refusals, so a run cut off by the time limit looks empty.
* Programs from the grammar found a wrong tree and a crash that 8,443 files and 24 million fuzz pieces had missed. Run them on every design.
* The threaded agent's copy of bench has --long (pieces of up to 3,000 tokens); the shared one does not.
* The id scheme in the brief collides: an ExpressionStatement or Directive at its last token with number 3 gets the id of the TemplateElement there, if the statement ends
  with a template and has no semicolon. My crate uses other ids.
* --check with a single file sees zeroed arena memory, so a field that is never written can go unnoticed. Several files in one run or memcheck find it.
* The leaf pass writes `val` for the whole file. Calling it in blocks with a moving window saves 3 to 4 cycles per token, up to 8 in files above 600 KB.
* The comment pass costs about 7 cycles per token in plain files (4.7 with the improved version).
* The brief names ast/.cargo/config.toml, which does not exist; cargo finds the one in parser-designs/.cargo. A workspace elsewhere needs a copy, otherwise it is built
  without AVX2.
* --cases looks only at programs whose language the design takes: 68 of 1,187 for JavaScript.
* ast/Cargo.lock was changed by cargo when my crate got its dependencies.
* The comment on `joined::spans::Far` says that a set bit of `mask` is an opener; closers left over are set, too.
* Under Valgrind the simulator counts every byte cleared by `rep stos` as an instruction. That inflated whole-design counts by 26 to 53 per token; my numbers are without
  it.

## Advice

I would not tune this further. Merging passes and trimming the lanes might bring the builder from 32 | 29 to about 28 | 27 cycles per token (an estimate), which changes
nothing in the ranking. Even a builder that costs nothing would win by only 1.2 to 1.3 times over the tail-calling parser, and the floor for writing nodes plus the
operators alone already uses up that margin.
For the tree of oxc_ast, use the tail-calling parser and put the effort into what all designs share: leaves and comments are 19 | 13 of its 41 | 34 cycles even in the
improved version. So merge that version into common first, then look at names, literals and the attachment of comments.
The automaton keeps its advantage where no tree is needed: consumers that read its lanes directly (13 | 12.5 cycles per token), or that build only the nodes of the places
they look at.
If someone still wants a tree from lanes, start from src/backward, not from the other two. Two things have not been tried there: letting the automaton itself put out the
sorted token lists that `lanes` and the far ends compute again (at most about 5 cycles), and smaller nodes, since the memory for 51-byte nodes sets the floor.
