# The JavaScript automaton, writing oxc_ast

## Summary

None of the automaton's lead survives once `oxc_ast` has to be written. On the same files, in accepted runs, the automaton with its builder takes 1.15 to 1.27 times as
long as the conventional parser (`descent`) and 1.20 to 1.36 times as long as the tail-calling one (`threaded`). This holds for plain and minified code and for every file
size. For those two I used the threaded agent's private, unfinished benchmark build of 11:50, with the same new leaf pass as mine.
The reason: writing nodes needs one hard-to-predict jump per operator, bracket and keyword. In the direct parsers the same jumps also do the parsing, so the automaton's
10 to 13 cycles per token come on top instead of replacing something.
The crate is $R/ast/automaton (feature `automaton`, about 5,860 lines). It builds without warnings and gives the tree of `oxc_parser` for all JavaScript it accepts,
including directives, hashbang, PURE and NO_SIDE_EFFECTS comments and `pife` flags.
How it works:
1. The automaton gives every token of the whole program a role, a depth and a key. It lives in the sub-crate `lanes/`, a reduced copy of the driver of `joined::pda`.
Grammar, kernels and tables are shared with `joined` by path, and `joined` is unchanged.
2. The rest runs in windows of 448 tokens (128 in programs above 16K tokens). For each window the leaf pass of `common` makes names, literals and simple members, comments
are attached, and a vector loop picks out the events, about every second token.
3. Each event has one step function, reached by a guaranteed tail call. The state is in eleven registers. Which step follows depends on the role and on a table for the
current place in the grammar.
4. A step writes its node as raw bytes into the bump block. Ends of nodes that end with their last child are filled in by a sweep at the end of each function. Operands
lie in a small ring of 640 entries.
Cost by part (cycles per token, obtained by leaving parts out, large sample, plain / minified): automaton 11.1 / 10.3, leaf pass 21.5 / 13.8, builder with events 16.9 /
18.4. In files up to 60 KB: 13.1 / 9.8, 10.7 / 9.4, 20.8 / 19.8. The leaf part includes the shared comment pass, which the full design replaces with its own, so the
builder's share is slightly understated for plain code.
Refused files: 0 of the 3,920 in `fetched/js`, 40 of 8,483 JavaScript files in all (decorators, `accessor`, `using`). The original `joined::pda` gives the same verdict on
every file, so the "13 of 3,900" in the task does not fit the automaton as it is now.
Decisions I made: JavaScript without JSX only; partial designs `lanes` and `lanes+leaves` appear only with `AST_PARTS` set; errors the automaton does not check stay
unchecked; the builder keeps its memory between programs; huge pages are left to the allocator; speed was also measured with the leaves agent's new leaf pass (snapshot of
09:06) in a private workspace, now deleted.
I made no commits. Before committing, `git add` the untracked files `lanes/` and `src/{build,comments,marks,modules,statements}.rs`; without them the crate does not
build. All earlier versions are archives in $S/ast/work-automaton/keep; the crate on disk is `12-no-token`.

## Checks

* **`--check` on `fetched/js` and `corpus/{js,min,small}`, final version, once with the leaf pass in `common` and once with the leaves agent's new one** 3,954 programs
  (3,894 plain, 60 minified): all the same tree, 0 different, 0 refused, 0 accepted wrongly.
* **`--check` on the JavaScript files of `swarm/tsx/corpus` and `fetched/ts`, both leaf passes** 4,489 the same tree, 0 different, 40 refused (decorators, `accessor`,
  `using`).
* **My reduced driver against the original `joined::pda`: verdict, and role, depth and key of every token (own scratch tool; a control with errors put in on purpose was
  detected in all 78 cases)** 8,483 files with 23.7 million tokens: no difference, both refuse the same 40. 19.9 million damaged pieces, 3.6 million accepted by both: no
  difference, not even in the token where they refuse.
* **`--cases` on `generator/cases.txt` and `ast/cases.txt`** 61 cases with 20 not as they should be, and 75 cases with 20 not as they should be. All 40 are refusals, none
  is another tree.
* **Own lists (58 operators, 74 assignment targets, 22 escapes, 18 programs without tokens), 24 files with escapes and 18 files with hardly any token** No other tree.
* **Fuzzing of the final version, seeds 111 to 114 and 121 to 124, both leaf passes, all kinds of findings printed** 22.9 million pieces, 3.65 million valid: no other
  tree, no crash.
* **Fuzzing of the version before it, which differs only by the fix for programs without tokens (seeds 81 to 86, 91 to 94)** 123 million pieces, 18.6 million valid: no
  other tree, no crash.
* **AddressSanitizer with debug assertions and overflow checks, final version with the new leaf pass: whole corpus, lists, 17,420 refused programs, 9,008 generated
  programs, fuzz seeds 101 to 104 (5.5 million pieces, 737,000 valid)** Clean. An earlier run of this build found a read 8 bytes in front of the span array in programs
  without any token. The value was thrown away, so no tree was wrong; fixed.
* **Programs generated from the grammar, with all kinds of comments, escapes and line breaks (same version as in the 123 million run)** 200,281 programs, 120,485 of them
  refused by the automaton, 79,087 compared: no other tree, no crash.
* **Who refuses: 5,670 distinct refused programs from fuzzing and 11,095 generated ones, run through the automaton alone** Every one is refused by the automaton itself,
  none only by the builder.

## Numbers

* **How to read these values** Cycles per token without the lexer, plain / minified. Two values are two turns of the same run. The machine's memory was 1.26 to 1.31 times
  slower than at its best in all final runs, so ratios are fine but absolute numbers are too high.
* **Large sample (`--tokens 2500000`, mostly files above 600 KB), new leaf pass, run automaton/final-versus** automaton 48.48, 50.54 / 42.18, 42.85; threaded 40.93, 41.48
  / 32.82, 34.24; descent 42.54, 43.63 / 33.17, 33.69
* **Files up to 60 KB (3,481 plain, 16 minified), new leaf pass, run automaton/final-versus-small** automaton 44.63, 44.55 / 39.28, 38.66; threaded 32.93, 33.21 / 28.62,
  28.67; descent 37.40, 37.06 / 32.92, 32.57
* **The same run, plain files only: up to 6 KB, then 6 to 60 KB** automaton 52.07, 51.95 then 39.31, 38.87; threaded 37.72, 37.95 then 29.16, 29.48; descent 40.97, 40.72
  then 34.74, 34.43
* **Files of 60 to 600 KB, new leaf pass, run automaton/final-versus-middle** automaton 43.99, 44.46 / 43.06, 42.03; threaded 34.21, 34.11 / 37.52, 31.41; descent 36.46,
  36.59 / 37.75, 33.72. The first minified values of threaded and descent look disturbed (the lexer was slower in that turn too).
* **Parts, large sample, run automaton/final-versus** automaton passes alone 10.99 to 11.24 / 10.07 to 10.48; with leaf pass 32.20 to 33.22 / 23.78 to 24.52; the rest up
  to the whole is the builder: about 16.9 / 18.4
* **Parts, files up to 60 KB, run automaton/final-versus-small** automaton passes alone 12.87 to 13.33 / 9.53 to 10.16; with leaf pass 23.64 to 24.09 / 17.98 to 19.90;
  builder about 20.8 / 19.8
* **Parts, files of 60 to 600 KB, run automaton/final-versus-middle** automaton passes alone 9.57 to 10.06 / 9.66 to 9.95; with leaf pass 23.58 to 24.48 / 21.98 to 22.71;
  builder about 20.2 / 20.2
* **The repository as it is now, with the old leaf pass in `common`, large sample, run automaton/final-old** whole 55.26 / 47.83; automaton passes 11.62 / 10.88; with
  leaf pass 37.88 / 27.60. Nineteen seconds later with the new leaf pass (automaton/final-new): 51.33 / 44.33
* **Share of time by function in the final version (sampling profile through `perf`), large sample** steps 37 / 38 %, leaves and picking of events 34 / 37 %, automaton 24
  / 23 %, comments 3.5 / 0 %, other 2 / 1 %
* **The same profile for files up to 60 KB** steps 39 / 43 %, leaves and picking of events 26 / 28 %, automaton 31 / 28 %, comments 2.5 / 0 %, other 2 / 1 %

## What was tried

* Kept: comments attached window by window together with the leaves, 7 % faster on plain code than a pass of their own, and 6 % faster than the shared function in its
  version of 07:42.
* Kept: address of the next step loaded at the start of a step, 3 %; together with prefetching the first lines of the next pages of nodes, 9 %.
* Kept: a ring of 640 operands instead of an entry for every token, 4 %.
* Kept: own reduced driver of the automaton without the passes for ends and far closers, 5 to 6 %.
* Kept: windows of 448 instead of 128 tokens in programs up to 16K tokens, 7 % in files up to 60 KB (48.68 to 45.56).
* Kept: fewer streams of the automaton in small programs, 1 to 2 %; less set-up per file, 1 to 2 % in the smallest files.
* No gain, reverted: the next event already in a register, as the threaded parser has it. Files up to 60 KB 45.70 to 45.79 and 45.99 to 45.61; large sample 50.72 to 49.70
  and 49.77 to 49.61; minified 44.13 to 43.69 and 44.67 to 44.43. The first version crashed because of the compiler bug listed under `shared`; the measured one moved the
  span pointer to memory.
* No gain, reverted: joined events for `f()`, `f(a)`, `a[b]`, `var a =` and similar pairs, to save jumps: 55.40 to 56.01 against 54.54 without.
* No gain, reverted: no prefetching in small programs; list elements copied four at a time without a branch; compiler flags for branch and function alignment.
* No gain or slower: each new node fetching memory 256 bytes to 8 KB ahead (0.96 to 1.04 times), prefetching into the second cache (0.86 to 0.91 times), zeroing with `rep
  stosb`, prefetching spans or text.
* Dropped after a preliminary test: automaton and builder taking turns over the file, so that the memory of nodes stays in the cache. The test puts the gain at 3 to 4 %
  at most.
* Counted in a model (valgrind, not a timing; files up to 60 KB, plain / minified): 70 / 63 instructions per token against 50 / 44 for threaded and 58 / 55 for descent,
  with about as many wrongly guessed branches per token in all three. An average step takes 47 instructions. My steps alone cost as much as the whole threaded engine
  without its leaves.

## What is missing

* Never run on the sets kept aside (`unseen`, `unseen_ts`, `heldout`), as the brief demands.
* Refused, so another parser has to take over: decorators, `accessor`, `using`, `import.defer` and `import.source`, `yield`, `let`, `static` and `await` as names, `new
  new a`, `++(a)`, a class that extends a class expression, `-a` followed by a block and `**`; also programs above about 8.4 million tokens or with very deep nesting.
* Accepted although `oxc_parser` refuses: `const` without initialiser, duplicated exports, several default exports, `new.target` outside of functions, `class
  a{constructor}`, and constructors with `get`, `set` or `*`. The automaton does not check these and neither does the builder.
* Needs AVX2 and BMI2; there is no other version.
* The best numbers need the new leaf pass, which is not in `common` yet. With what is in the repository now the crate is about 7 % slower.
* The comparison with threaded and descent used their unfinished private versions of 11:50; it should be repeated with their final versions.
* No timing in a quiet phase of the machine's memory, so the absolute numbers are too high.
* Lapses against the rules: six tiny `ast-bench --check` calls early on ran without `heavy`, and a copy of my own sources landed in /tmp/src by mistake and was removed.

## Second look: what a fresh pair of eyes found

Another agent, who had not written it, attacked the automaton and the in-place builders afterwards. All of this is repaired in `ast/automaton` and `ast/inplace`:

* `do if (a) b; else c; while (d)`: an `else` behind a `do` whose body has an inner `if` without one was refused.
* Comments such as `#__PURE__` behind `async` were attached to the wrong token.
* Two stack overflows. `stmt_end` followed long chains by calling itself (`do if(a) if(a) ..`), and nested assignment patterns were read again at every level. Both are loops now, with a limit of
  4,000 brackets (`DEEP` in `lanes/src/rdl.rs`) behind which the parser refuses the file.
* Quadratic time on long chains `a?.b.a?.b..` and on lists of `yield`.
* Contextual words as names of parameters of async arrow functions and as labels were refused.
* A constant without a value was accepted.

After that 248,671 generated programs, 12,992 valid programs from the test suites of other parsers and all real JavaScript files gave no wrong tree.

**The flat designs of the first stage have the same two stack overflows.** `joined` and `automaton` share `lean.rs::stmt_end` and `rd.rs::patch` and overflow the stack on `do ` followed by 300,000 times `if(a)`, and on 40,000 to
80,000 nested arrow functions or operators in the default values of a pattern that is assigned to. They are left as they were measured.

## Remarks on shared code

* Compiler bug, important for the tail-calling parsers: with 12 integer arguments, `become` through a function pointer of type `extern "rust-preserve-none"` is
  miscompiled without any warning (rustc 1.100.1, LLVM 23.1.5). The twelfth argument travels in `rax`, and the jump target is put there too. 11 arguments are fine. Small
  reproduction: `tools/twelve-arguments.rs`.
* bench, `--fuzz`: `--show` keeps only the most frequent kinds of findings, and `another tree` is sorted among plain refusals. With a small `--show`, a rare wrong tree is
  cut off silently, and the exit code is 1 for mere refusals as well. Better print other trees first and always, or use `--show 1000`.
* bench, `--cases`: refusals are silent with `?`, and `\n` becomes a real line break even inside of strings, so an escape cannot be written there. Use files for that.
* bench, `--programs`: every new kind of refusal is shortened, which takes minutes for a design that refuses much. An option to leave refusals out would help.
* bench, samples: `--tokens 2500000` consists almost only of files above 600 KB, while `--tokens 1500000 --max 3000000` is far more even. Numbers of agents who used
  different samples cannot be compared.
* common/src/leaves.rs is still the version of 04:02. The leaves agent's new one makes my parser 5 to 7 % faster; my crate works with both.
* common/src/comments.rs: its separate pass over all spans costs about 6 % on plain code. Attaching comments window by window with the leaves avoids that and may help the
  other designs too.
* common: an operand entry for every token costs 4 to 5 % in large files; a small ring avoids it. Huge pages in the arena make the lexer and all parts about 6 % faster.
* joined::pda writes to `out.link` without checking its length (only `role` is asserted), so a caller with a short `link` gets a write out of bounds.
* $R/ast/Cargo.lock was changed by cargo when `lanes` was added; it belongs to my crate's change.

## Advice

Do not pursue this design for `oxc_ast`; put the effort into the tail-calling parser, which is faster in every size of file. The automaton pays only where no nodes are
written: for the flat tree, or for a consumer that reads the roles directly.
If it is to be pursued anyway, I would take these in order: one step per operator level with constants instead of a table lookup; `f()`, `f(a)` and `a[b]` finished inside
the call or index step without opening a bracket; ends of nodes written when the operand ends, instead of a list and a sweep; huge pages in the arena. My estimate, from
counting instructions and not measured, is about 35 instead of 39.5 cycles per token in small files and 39 instead of 43 in large minified ones. That would still be
behind the tail-calling parser. The two dispatch ideas I did build, joined events and the next event in a register, brought nothing.
For the final comparison: put the new leaf pass into `common`, rebuild all three designs from the repository, and time them on the same sample in one run, by file size.
