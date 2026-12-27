# Third round: the tail-calling parser on types

> The wrong tree for `a as()=>asserts a|b` has been repaired since.

## Summary

I looked for the time that the parser in small steps (`threaded`) loses on types when it writes the tree of `oxc_ast`. I changed it there and timed it against the version
before and against conventional recursive descent (`descent`), always in the same run. All timings are cycles per token of the parser alone.
In declaration files the main loss was the pass that makes the nodes of all names and literals before the engine starts. In a simulation it took 17.9 of 78.8 instructions
per token, where `descent` needs 66.3 for everything. Of 100 tokens in a .d.ts file 34 get such a name, and 12 of these are words like `readonly`, `undefined` or `string`
whose name no node uses. In .ts it is 4 of 31, in .tsx 3 of 29.
Declaration files are now read by ordinary functions with loops, which write names and literals straight into the node that holds them. What is unusual there
(expressions, other statements, function bodies) is still read by the steps, which can now start at any statement of a file.
This made .d.ts 15 to 17 % faster in three accepted runs, for example 41.68 to 35.21 cycles per token. That is level with `descent` (35.24 in the same run), not ahead of
it.
.tsx became 1 to 3 % faster, which is little more than the noise, and is now about 2 % ahead of `descent`. .ts did not change beyond the noise and is 2 to 5 % ahead.
JavaScript and minified code did not change beyond the noise either; there the lead over `descent` is 9 to 11 % and 6 to 9 %.
For the question of the user this means that types and declarations want ordinary functions with loops and names made in place, while the steps pay in expressions and
statements. The fastest parser on one token stream is therefore a mixture. With this tree the steps are worth 0 to 5 % on TypeScript over conventional recursive descent,
and 0 to 2 % if the time of the lexer is counted, which is the same for both. On JavaScript it is about 10 % for the parser alone and 5 % with the lexer.
Why the lead of the flat tree is gone I can explain only in part. In .ts the simulated difference between the designs is about 0.05 wrong branch guesses per token, worth
roughly one of 38 cycles; I take it that the rest of the time goes to work that both designs have to do, but I have not proven that.
.ts files of 60 to 600 KB are still 4 to 9 % slower than with `descent`, as they were before. A cache simulation points at memory, but I have not established the cause.
My new code had three mistakes, all repaired: a crash that a real file showed, and two kinds of wrong trees that only generated programs showed. One older wrong tree of
`threaded` remains: `a as()=>asserts a|b`. The final state gave no other wrong tree that is not a known bug of the lexer. That covers 30,715 real files, about 674,000
small programs, 18 million damaged pieces with ten seeds, and a smaller set with the assertion build. There was no run with AddressSanitizer.

## Findings

* **threaded (the version before and the new one)**, not repaired. ts: `a as()=>asserts a|b`. Another tree. `threaded` reads `|` as an operator of the expression, `(a
  as()=>asserts a)|b`; `oxc_parser` and `descent` read a union type. The same happens with `&`, with `satisfies`, with `new()=>` and with `asserts this`. Where no
  operator can follow, valid programs are refused instead: `let x:()=>asserts a[]`, `function f():asserts a|b{}`, `(a):asserts a|b=>c`. Cause: `type_or_predicate` in
  threaded/src/types.rs returns directly behind `asserts a`. In descent/src/types.rs a predicate with `asserts` is a type like all others, so that `|`, `&`, `[]` and
  `extends` can follow. Found by the generator at 17:43, too late to change the engine and repeat all checks.
* **threaded, my new loops for declaration files**, repaired. dts: `class a{a()}class b{get[a++]()}`. Another tree. When a member could not be read, the loop went on with
  the member read before it and wrote the end of the new one into that node, which belongs to the class in front. 2 of 58,779 generated declaration files showed it, no
  real file. The loop now checks for a failure directly behind the call.
* **threaded, my new loops for declaration files**, repaired. dts: `module \u0061b{class a{}}import a from'm'`. Another tree. The mark that the steps have to read a
  statement was set by the name of the namespace, but taken by the first statement in its body. 82 of 7,807 generated declaration files showed it, no real file.
* **threaded, my new loops for declaration files**, repaired. dts: a class field with a value, `class a{b=c}`. Crash when the tree was read: the field kept a tag that
  only the engine uses internally. Found on the real file maplibre-gl.d.ts.
* **lexer (all designs give the same wrong tree)**, not repaired. ts: `a<!b,c<d>>(f)`. Another tree: a sequence of comparisons, not a call with type arguments, because
  `>>` stays one token behind a type list that contains `!`. This belongs to the known group "Behind a type with `!` or `?`" in generator/lexer-bugs.txt; this shape gives
  another tree. `a<?b,c<d,e>>(f)` is refused. Found once in 18 million damaged pieces.

## Changes

* `threaded/src/ambient.rs (new)`: Declaration files are read by ordinary functions with loops: lists of statements, imports, exports, variables, functions, classes,
  namespaces. A statement that they cannot read goes to the steps, which also decide what is wrong with it. Used if no comment has a meaning for the parser and the lexer
  has found nothing wrong. Together with names.rs: .d.ts from 40.12 to 36.15 cycles per token, `descent` 34.44 (r3-steps/loops-dts).
* `threaded/src/names.rs (new)`: Names, strings, numbers, templates without substitutions and simple values like `a.b` or `-1`, written where they are needed. Part of the
  effect above; not measured alone.
* `threaded/src/types.rs, rare.rs, declarations.rs, lists.rs`: The functions exist in two kinds, with and without leaves made in advance, and give back the token and the
  value where they used to store the value in the lane. Template types are read in place. Template types in place: .d.ts from 1.05 to 1.00 times the time of `descent`
  (r3-steps/loops-dts and r3-steps/templ-dts). Before that, 454 statements in about 2.5 million tokens needed the steps, about 90 % of them because of such types.
* `threaded/src/engine.rs`: `Core` has a parameter for the two kinds; the engine can read one single statement (`run_statement`) and start in the middle of a file
  (`skip_to`); a fixed number of entries is written behind the end of the lanes. No change on JavaScript beyond the noise.
* `common/src/leaves.rs`: Three new functions, so that the leaf pass can leave out a part of the file and use another block of memory. Nothing else in it is changed. None
  for the other designs that use it.
* `threaded/src/jsx.rs`: A closing tag of one name is compared with the opening one in one step and made after it; elements and components are told apart without a loop;
  an attribute and its name are one piece of memory. .tsx from 58.6 to 57.6 instructions per token (simulation). In time .tsx became 1 to 3 % faster, all changes
  together.
* `threaded/src/lib.rs`: Chooses between loops and steps. The nodes of declaration files lie at the end of the arena, so that small files reuse the same memory. Not
  measured alone.
* `threaded/src/statements.rs, expressions.rs, README.md`: Adjustments to the changed functions, and half a sentence in the table of designs. None.

## Checks

* **Both case lists with the final `ast-bench` (773 and 1,187 programs).** `descent`, `descent-leaves` and `threaded` 0 not as they should be; `automaton` 51 and 20.
* **New short programs in cases.new (28).** 0 not as they should be in all eight designs of the final `ast-bench`.
* **Real files, final state of `threaded`: t/fetched/ts, t/fetched/js, swarm/tsx/corpus, corpus/js, min, small; 30,715 files (10,369 .ts, 2,506 .tsx, 9,357 .d.ts, 8,404
  JavaScript, 79 minified).** 0 other trees. One file refused more (src__reactivity__AtomRpc.ts of effect 4.2.2: the known lexer bug with a `const` type parameter at the
  start of a line). One accepted more (version.d.ts of drizzle-orm: a known laxness). The version before and `descent` do the same with both.
* **Fixtures (39,362), the lists of lists.py (455,395; of the list `long` every 25th program) and generated programs (105,794 in js, ts, tsx, dts), version before against
  new version.** Every kind of difference from `oxc_parser` occurs equally often in both versions. Other trees: 16 for the known lexer bug with U+2029 in comments, 1 for
  `asserts` (see findings). No crash.
* **73,206 more generated declaration files (seed 811), only looking for other trees.** 0, in the version before and in the new one.
* **3,000 long declaration files (6,295,260 tokens) made of valid generated statements with usual declarations between them, so that the steps start far into a file.** 0
  other trees. 1,911 have the same tree as `oxc_parser`; 719 are accepted although `oxc_parser` refuses them, the same number as in the version before, and their trees
  could not be compared; the other 370 are refused by both.
* **Damaged pieces, seeds 1 to 10, five seconds for each kind of file, every third seed with long pieces: 18,230,083 pieces, 2,524,223 of them valid (JavaScript
  3,702,779; minified 1,550,763; .ts 3,786,710; .tsx 4,387,970; .d.ts 4,801,861).** Every kind of difference occurs equally often in the version before and in the new
  one. One other tree, `a.a<!a,a<a,a>>(a)`, which comes from the lexer. No crash.
* **Assertion build (feature `ast-threaded/checks`): all 13,331 files of t/fetched/ts, both case lists and the new one, the 3,000 long files, 177,527 small programs,
  2,036,952 damaged pieces (seeds 21, 22, 24, all kinds of files).** No assertion failed; the same verdicts as without assertions. The generated programs for js, ts and
  tsx, four of the lists and the JavaScript corpora were not run with this build.
* **Build.** No warnings. The patch is the difference between the original and the sources that were tested, and it applies to the original. `crates/` is untouched.

## Numbers

* **.d.ts, 4,030 files, 1,500,364 tokens: descent / descent-leaves / threaded before / threaded now.** 35.24 / 40.46 / 41.68 / 35.21 cycles per token  (`r3-steps/final
  (before the last repair, which adds one test per class member in declaration files)`)
* **.d.ts by size of file (up to 6 KB; 6 to 60 KB; 60 to 600 KB): descent / threaded before / now.** 40.02 / 48.20 / 40.97; 34.51 / 38.70 / 33.47; 29.68 / 35.44 / 28.75
  (`r3-steps/final`)
* **.ts, 1,812 files, 1,500,690 tokens: descent / descent-leaves / threaded before / now.** 39.05 / 39.99 / 38.28 / 37.47 cycles per token  (`r3-steps/final`)
* **.ts by size of file (up to 6 KB; 6 to 60 KB; 60 to 600 KB): descent / threaded before / now.** 46.96 / 46.71 / 47.38; 38.98 / 35.64 / 35.45; 31.23 / 32.36 / 32.56
  (`r3-steps/final`)
* **.tsx, 1,248 files, 832,038 tokens: descent / descent-leaves / threaded before / now.** 36.40 / 37.01 / 36.20 / 35.85 cycles per token  (`r3-steps/final`)
* **.tsx by size of file (up to 6 KB; 6 to 60 KB; 60 to 600 KB, the last with only 43,968 tokens): descent / threaded before / now.** 40.79 / 43.05 / 41.28; 34.44 / 33.00
  / 32.50; 27.46 / 29.14 / 27.41  (`r3-steps/final`)
* **JavaScript, 1,816 files, 1,596,574 tokens: descent / descent-leaves / threaded before / now.** 36.67 / 38.56 / 33.33 / 32.93 cycles per token  (`r3-steps/final`)
* **Minified JavaScript, 36 files, 1,719,839 tokens: descent / descent-leaves / threaded before / now.** 33.47 / 36.85 / 30.76 / 30.89 cycles per token
  (`r3-steps/final`)
* **Speed of lexer and parser together against the lexer with descent, threaded now: JavaScript, minified, .ts, .tsx, .d.ts.** 1.05, 1.05, 1.02, 1.01, 1.00
  (`r3-steps/final`)
* **Final state, slow memory (1.33 times): descent / threaded before / now for .d.ts; .ts; .tsx; minified.** 35.65 / 42.08 / 35.04; 39.25 / 37.83 / 38.32; 37.18 / 37.02 /
  36.57; 35.00 / 32.05 / 32.05  (`r3-steps/final2 (do not use its part on JavaScript: the lexer alone took 70 cycles per token there, against 37 otherwise)`)
* **Final state, .ts files of 60 to 600 KB: descent / threaded before / now.** 31.24 / 33.17 / 33.91 cycles per token  (`r3-steps/final2`)
* **Final state, slow memory (1.42 times): descent / threaded before / now for JavaScript; minified.** 37.05 / 33.57 / 33.61; 33.92 / 31.45 / 31.88
  (`r3-steps/final3-js`)
* **State before the two repairs of wrong trees: descent / threaded before / then for JavaScript; minified; .ts; .tsx; .d.ts.** 37.59 / 33.87 / 33.53; 35.50 / 32.31 /
  32.39; 39.19 / 37.32 / 37.30; 36.89 / 37.08 / 36.04; 34.74 / 40.85 / 34.55  (`r3-steps/inline`)
* **Untouched parsers at the start: descent / descent-leaves / threaded / leaf pass alone for .ts; .tsx; .d.ts.** 40.26 / 40.41 / 38.34 / 10.17; 36.90 / 37.59 / 37.84 /
  8.65; 36.11 / 42.25 / 43.71 / 12.55  (`r3-steps/base2-ts (memory 1.9 times slower than at best)`)
* **First version of the loops, .d.ts: descent / before / now.** 34.44 / 40.12 / 36.15  (`r3-steps/loops-dts`)
* **With template types in place, .d.ts: descent / before / now.** 34.32 / 40.17 / 34.18  (`r3-steps/templ-dts`)
* **Phases of the new version on .d.ts: comments, loops, all; all for files up to 2,000 bytes and for files of 60 to 600 KB.** 1.20, 30.36, 32.81; 50.07 and 27.81 cycles
  per token  (`r3-steps/parts-dts`)
* **Phases of the new version on .tsx: comments, names and literals in advance, lanes, engine, all; all for files up to 2,000 bytes and for files of 20 to 60 KB.** 1.00,
  7.16, 1.49, 24.40, 35.22; 48.33 and 29.80 cycles per token  (`r3-steps/parts-tsx`)
* **Phases of the new version on JavaScript: comments, names and literals in advance, lanes, engine, all.** 4.69, 13.50, 1.36, 20.41, 40.25 cycles per token
  (`r3-steps/parts-js`)
* **Instructions per token on .d.ts (987 files, 400,291 tokens): threaded before (of which leaf pass, steps, lanes) / descent / threaded with the loops.** 78.8 (17.9,
  6.6, 2.9) / 66.3 / 65.3  (`simulation: callgrind`)
* **Instructions per token on .tsx (628 files, 400,194 tokens), before and after the change for JSX.** 58.6 / 57.6  (`simulation: callgrind`)
* **Wrong branch guesses per token in two models of a predictor: .d.ts before / descent / new loops.** 0.2045 and 0.1749 / 0.2303 and 0.1994 / 0.2385 and 0.2010
  (`simulation: branch predictor`)
* **Wrong branch guesses per token in two models of a predictor: .ts threaded before / descent.** 0.3532 and 0.2917 / 0.3992 and 0.3451  (`simulation: branch predictor`)
* **32 large .ts files, 518,058 tokens, per token: instructions, read misses and write misses of the first data cache (32 KB); threaded / descent.** 55.0, 0.78, 0.83 /
  58.7, 0.33, 0.58  (`simulation: callgrind with caches (a part of the misses of threaded can be an artefact, because its lanes are one memory mapped several times)`)
* **.tsx files up to 6,000 bytes (943 files, 300,126 tokens), per token: instructions, misses of the instruction cache, read misses and write misses of the first data
  cache; threaded / descent.** 61.5, 1.66, 0.53, 0.99 / 58.1, 1.39, 0.25, 0.69  (`simulation: callgrind with caches`)
* **Of 100 tokens: names, words that can be names and get a node in advance, and how many of these words no node uses; .d.ts / .ts / .tsx.** 21.2, 12.9, 12.1 / 26.7, 4.5,
  4.0 / 26.3, 2.8, 2.6  (`count over t/fetched/ts, no timing`)
* **Tokens in imports, exports, types, interfaces, enums and functions without a body, of 100: .ts / .tsx / .d.ts.** 13.6 / 10.3 / 44.9  (`count over t/fetched/ts, no
  timing`)

## What was tried

* Shorter stretches of the leaf pass, 512 tokens and not 2,048, to touch less memory. Version before against the new one with 512: JavaScript 34.13 / 34.77, minified
  32.33 / 32.93, .ts 37.40 / 37.65, .tsx 36.43 / 36.28 (r3-steps/ab-a512). About 2 % slower on JavaScript and nothing gained on .ts, so taken back.
* Writing the state of the parser field by field at the start of each file, together with fewer nested calls in the functions for types: JavaScript 33.53 to 33.28,
  minified 32.39 to 32.47, .ts 37.30 to 37.31, .tsx 36.04 to 36.05, .d.ts 34.55 to 34.73 (r3-steps/inline). At most 0.7 %, within the noise, so taken back.
* The same loops for the imports, types and interfaces at the start of .ts and .tsx files: not built. A count shows only 10.1 % (.ts) and 9.6 % (.tsx) of the tokens
  there, and leaves can only be left out in pieces of 64 tokens. I expected 1 to 2 % at most.
* Suspicion that comments cost the time: they take 1.2 of 32.8 cycles per token on .d.ts and 1.0 of 35.2 on .tsx (r3-steps/parts-dts, r3-steps/parts-tsx), so they are not
  the cause.
* Suspicion that small files cost the time: yes per token (.d.ts 50.07 cycles up to 2,000 bytes, 27.81 for 60 to 600 KB), but `descent` pays most of that too. With the
  new version, files up to 6 KB are level with `descent` or up to 2 % slower (r3-steps/final).
* Change for JSX timed alone (r3-steps/jsx-tsx, slow memory): descent 54.28, before 57.34, now 56.91. The difference of 0.8 % is within the noise of that run.

## What is missing

* The wrong tree for `a as()=>asserts a|b` in `threaded` is not repaired.
* No run with AddressSanitizer on the new code. Reads behind the text and the room for nodes were checked by reading the code; the assertion build covers the lanes and
  the leaves.
* .ts files of 60 to 600 KB remain 4 to 9 % slower than with `descent` (r3-steps/inline, final, final2). The cause is not established.
* How many tokens attempts read twice (arrow functions, `<`) was not measured separately.
* Stretches of 256 tokens for the leaf pass were not timed, nor the effect of each part of the change for JSX or of the fixed number of entries behind the end of the
  lanes.
* The ledger entry r3-steps/base-ts (15:53) is invalid, because that binary was built without `target-cpu`. Do not quote it.
* r3-steps/final was taken before the last repair in the loop for classes. The final state was timed in r3-steps/final2 (.ts, .tsx, .d.ts, minified) and
  r3-steps/final3-js (JavaScript), both with slow memory.
* The files that are kept aside were not looked at, as told.

## Advice

Take the patch: declaration files gain 15 to 17 % and nothing else becomes slower beyond the noise.
For the write-up I would claim no more than this. On TypeScript the steps and conventional recursive descent are within 5 % of each other when they write the tree of
`oxc_ast`: .ts 2 to 5 % for the steps, .tsx about 2 %, .d.ts level, and `descent` ahead on large .ts files. `descent` needs no unstable feature of the compiler. The clear
lead of the steps is on JavaScript.
When merging with other changes to types.rs, rare.rs, declarations.rs or lists.rs, note that these functions now give back `(token, value)` and no longer store into the
lane. The loops have to look at `err` directly after each call whose result comes back in a field of `Core` (`member`, `slot`), because after a failure that field still
holds the old result.
After every change to ambient.rs, read at least 100,000 generated declaration files. Real files did not show either of the two wrong trees.
Repair `asserts` the way descent/src/types.rs does it, and then add the programs at the end of cases.new, which are commented out now.
If more is wanted on .ts and .tsx, two places are left: names that the leaf pass makes for words nobody asks for (4.0 and 2.6 of 100 tokens), and the memory of the leaves
in large files.
