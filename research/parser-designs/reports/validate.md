# validate: what does complete validation cost the skeleton parser, and is it still faster than descent?

Status: finished. Everything is measured or counted unless it says "estimated". Timings are accepted runs of
`tools/perf` (TAG=validate), core cycles per token of the parse stage, one binary per table, ratios paired per round. The final code is "version 10".

## 1. Answer

* `v3v` (src/skelv.rs) is `v3` with complete validation. **The checks cost about 2.2 cycles per token**, 16% of v3v's time or +20% on top of v3. No file of the corpus is
  refused, so no fallback hides in the numbers.
* **It is still about 1.45 times as fast as the lab's recursive descent `rd`** (corpus/x 1.44, js 1.39, min 1.67, files up to 60 KB 1.32; final code, final runs). In the ten
  accepted runs since version 3 the ratio on corpus/x was between 1.44 and 1.54 (median 1.47; versions 1 and 2 had 1.33 to 1.42). It goes with the time the lexer takes in the same run (28.8 cycles in the runs with 1.44, 25.2 in the one with 1.54,
  correlation -0.88), so probably with the speed of the shared memory: `v3v` reads and writes lanes, `rd` waits for branches. Two binaries with different code layout gave the same numbers within the same minutes (perf17).
  When something else loads the memory, `v3v` loses more than `rd`: in the disturbed runs that I left out the ratio was as low as 1.16 (section 9).
* **It is slower than the best recursive descent and far slower than the table automaton, and both validate, too:**

  | corpus/x, 11 rounds (perf14_x3) | rd | v3 | **v3v** | ra | pda | v7 |
  |---|---|---|---|---|---|---|
  | cycles/token | 19.52 | 11.29 | **13.46** | 10.97 | **7.60** | 8.00 |
  | speed against rd (10%-90%) | 1 | 1.73 (1.69-1.77) | **1.45** (1.43-1.47) | 1.78 (1.73-1.80) | **2.58** (2.51-2.61) | 2.46 (2.42-2.50) |
  | validates | yes | no | yes | yes | yes | no |

  `ra` is rdmax's descent by tail calls (its strict version of 16:01), `pda` the vpa agent's automaton with eight streams, `v7` the skeleton agent's fastest version. Two more runs of the
  same binary: v3v 13.32 and 13.52 (1.44, 1.44).
* So validation is not free for a skeleton, and it decides the contest: `v7` *without any* check is 5% slower than `pda`, which checks everything as a side effect of
  its table. Whatever the checks cost, a skeleton with checks cannot win against it on this corpus. Only on the files up to 60 KB, where the streams of `pda` do not fill, `v7` is ahead (8.6 against 10.2 cycles).
  Estimate, not measured: these checks on top of `v7` would give about 10 cycles on corpus/x, a little ahead of `ra` and well behind `pda`, and about the time of `pda` on the small files.
* On code that no parser here was tuned on, with the fallback inside the timed part (329 packages, 27,863 files, 56.5 M tokens, perf15): rd 19.76, v3v+rd 13.14 (1.51), ra+rd 10.97 (1.80),
  pda+rd 8.27 (2.37). On the 231 packages of the last unseen set (10,581 files, 25.6 M tokens, perf18, a noisy run): rd 22.4, v3v+rd 14.6 (1.56, 1.37-1.62), ra+rd 12.5 (1.84), pda+rd 8.9 (2.53).
* **Zero false accepts in 2.1 billion programs (2.0 billion of them invalid) with the final code**, and in 3.7 billion with the version before it (section 5), but only after four holes that earlier, equally clean-looking campaigns had missed. **Refusals**: none on the corpus and none on 231 packages the
  final version had never seen (10,767 files, 25.6 M tokens); on the four unseen sets before that, the version of the moment refused 5.7, 1.4, 0.8 and 0.3% of the tokens, mostly because of a few huge files (section 7).

## 2. What v3 does not check

`mutate v3 20 1` on v3 with only three hang fixes (first_v3.txt). Mutants of 1,199 statements cut from the corpus, lexed again, compared with `rd` and
with oxc_parser.

| | mutants |
|---|---|
| tried | 2,221,568 |
| lex without error | 2,194,213 |
| refused by `rd` | 1,855,277 |
| valid (`rd` and oxc_parser accept) | 334,705 |
| **accepted by v3, refused by `rd`** | **1,015,206** (55% of what `rd` refuses) |
| accepted by all, but v3 builds another tree | 516 |
| valid, refused by v3 | 1,226 |

v3 checks brackets, a few openers and the operands of patterns, nothing else. It also does not come back from some invalid programs:
`} from './x' export yield {` (depth -1 passes a signed compare), `new class ( a ) ;` (looks for a class body that is not there).

## 3. How the validation works

Everything local is one relation, `vt::legal(state, class, frame)`: may a token of this class stand behind this state in this kind of frame. The state
is what the scan already computes behind every token, the frame is one of 19 kinds. This only works if the state is *exact*: it has to tell
apart what the grammar tells apart, for example a name that is being bound, a value that can be assigned to and one that cannot, the end of an arrow
function, `class` before and behind `export`.

1. **SIMD, all tokens** (`block`): the relation is covered by boxes, products of a set of states, a set of classes and a set of frames, each set again a
   product of high and low nibble. Four sets of eight boxes, 5 shuffles per set and 32 tokens. A box may only contain legal combinations; the solver
   (`src/bin/boxes.rs`) picks them for the corpus. They settle 96.7% of the tokens (98.1% of those that need no scalar work anyway).
2. **Scalar bit test** (`neighbours`) for the other 3.3%: the complete relation as a bit table. What it forbids goes to `odd`: a missing semicolon needs a
   line break, `get`/`set`/`static` modify, `#a in b`, a sign that turns out to be a prefix operator. Everything else there is an error.
3. **Openers** (`openers`): a table with one entry per kind of opener, what follows its closer (`=>`, `=`, `in`), state and frame. The same table that gives the
   role says "not allowed", which refuses the file on the spot. Closers are compared with their opener's kind in the same loop.
4. **Keywords** (`keyword`, `rare`): class headers, functions, imports, exports, `for` heads, `case`, `default` read their few tokens directly.
5. **Ends of operands** (`operators`): the search for the right end of an operator already stops at the class that ends it. One bit test on a table says
   whether this class may end it: `a + b = c`, `-a ** b`, `a ?? b || c`, `a || b => c` all fail there.
6. **Line breaks** (`breaks`): behind `return`/`throw`, in front of `=>` and postfix `++`. Three short loops over a list that `neighbours` makes without a branch.
7. **Statements** (`marks`): `else` finds its `if` by walking outwards, `do` its `while`, `try` its `catch`; what nobody has taken is an error.
8. **Assignment patterns** go through `rdl::patch`, as in v3.

Searches are limited: 4 steps per token of the file, 120 brackets, 20 nested `new`/`class extends`, 400 statements in a braceless `do`. Beyond that the file is refused.

## 4. The checks and what they cost

Measured by switching them off one at a time: `duel` on corpus/x, four accepted runs (perf13_ablation1/2.log with version 9, perf16_ablation1/2.log with version 10). Cycles = share of 13.46.

| check | time without it, v3v = 1 (four runs) | cost, cycles/token | what it covers |
|---|---|---|---|
| neighbours (boxes, bit test, `odd`) | 0.906 0.916 0.907 0.909 | **1.24** | operand/operator alternation, holes, keys, members, statement starts, missing semicolons |
| line breaks | 0.968 0.970 0.967 0.966 | **0.44** | `return`/`throw`, `=>`, postfix `++` |
| targets | 0.984 0.980 0.975 0.979 | **0.28** | declarators, `++`, optional chains, `new`, rest elements, labels |
| `else`, `do`, `try` | 0.993 0.994 0.986 0.979 | 0.14 (at the edge of noise) | every `else` has an `if`, and so on |
| ends of operands | 1.000 0.999 0.990 0.991 | 0.07 (noise) | mixed `??`, assignment to an operator's result, unary in front of `**` |
| scopes | 0.998 0.997 0.992 0.995 | 0.05 (noise) | `await`/`yield` in parameters and class fields |
| **all of these** | **0.877 0.883 0.875 0.866** | **1.67** | |
| not switchable: v3 against v3v without the checks above | 0.857/0.875 0.842/0.866 | about 0.3 | opener table that can say "not allowed", kinds of closers, class headers, `for` heads, import/export |
| **v3 instead of v3v** | 0.830 0.836 0.831 0.839 0.857 0.842 | **about 2.2** | |

Simulated (callgrind, every 12th file of x, 355,600 tokens): v3v 36.1 instructions and 0.0704 mispredictions per token, the same code
without the switchable checks 31.4 and 0.0624. The 4.7 instructions: boxes 1.7, bit tests 1.35, declarators 0.62, line breaks 0.43, ends of operands 0.29, `else`/`do`/`try`/labels/
targets 0.21, rest 0.1.

## 5. Why it should be sound

Three layers, from argument to test.

**(a) Structure: every production of the grammar has a check that owns it.** ("frame" = the innermost open bracket, `? :` and `case :` included.)

| part of the grammar | what is checked | where |
|---|---|---|
| Brackets, template parts, `? :`, `case :` | depth 0 at the end, each closer fits its opener | scan, openers (`closes`) |
| Which opener, `?`, `case`, `function` may stand here, and as what | table by kind, what follows the closer, state, frame | openers |
| Expressions: operand / operator alternation, holes, trailing commas, spreads, member names, calls, templates, `new.`, `super`, private names | relation (state, class, frame) | roles |
| Precedence: assignment behind an operator, unary in front of `**`, `??` with `\|\|`, arrow functions as operands, `yield` as an operand | relation for the left side (`tight`), `NOT` table for the right end | roles, operators |
| Assignment targets: `=`, `op=`, `++`, for heads | state says "can be assigned to"; `(a.b)`, optional chains, `new a` by a walk along the chain | roles, marks |
| Assignment patterns | re-read by the descent's own routine | patches |
| Declarations: names, patterns, missing initialisers, one declarator in `for in/of` | queue of declarators | marks (`declarations`) |
| Parameters, binding patterns, rest last, one name in `catch`, getters and setters | relation in frames of their own; `rest`, `accessor` | roles, marks, openers |
| Statement positions, bodies of `if`/`for`/`while`/`do`/labels, no declaration there | states STMT and BODY | roles |
| `else`, `do .. while`, `try .. catch .. finally`, `case`/`default` once | owner found from the token, or claimed by the statement | marks, openers |
| Missing semicolons, class members without one, `return`/`throw`/`break`/`yield`/`async`/`++`/`=>` and line breaks | the text between two tokens | roles (`odd`, `breaks`), marks, openers |
| Classes: members, modifiers, generators, accessors, static blocks, fields, one `extends` | frame CLASS, `keyword`, `rare`, `odd` | openers, roles |
| Object literals: keys, shorthands, methods, accessors; `{a = 1}` only as a pattern | frame OBJECT against OBJTGT | roles |
| Modules: import and export forms, lists, attributes, reserved names in lists, only at the top level, one default | token by token | openers (`import`, `export`, `specifiers`) |
| `return`, `new.target`, `await`, `yield` only in their functions | frame kinds STMT_O/SWITCH_O; walk outwards | roles, marks (`last`) |

The scan guesses: whether a colon closes something, whether `++` is postfix, whether a sign is an operator, whether `case a, b:` ends a clause. Guesses are safe because later passes check the
result: every closer against its opener, every token against the relation.

What this argument needs: the frames are exact (no opener survives where none may stand, no closer of the wrong kind), and a check sees the final state of the token in
front. Scalar code changes states only (i) in the opener pass, which goes from left to right and finishes before any neighbour is checked, and (ii) at five places in `odd`,
where the one token that can see the change is checked again on the spot. `boxcheck` proves the lemma that (ii) needs for signs (what may follow `+` does not depend on
whether it was infix or prefix).

**(b) Exhaustive checks of the tables** (`boxcheck`, seconds): the vector code of the boxes is run for all combinations of bytes and must never say "fine" where the bit
table does not, except for combinations that cannot occur or decide nothing (`moot`, itself checked against the opener table and asserted at run time by the fuzz build on every accepted
program). Result: 41,174 covered combinations (1,809 of them moot), 116,389 illegal ones that can occur, **0 wrong**.

**(c) Every table entry has a witness.** The tables only hold entries that some program needed which `rd`, oxc_parser and `v3v` accept, with the same tree and the
right state behind every token (`src/vtw.rs`, collected by `witness.sh` and by a search for programs that use missing entries, `hunt`). 10,652 neighbours and 7,194 openers have one. The rules
would allow 2,517 more neighbours and 10,427 more openers; those are refused. I went through the list of the 404 that are missing in otherwise possible places: all belong to
forms that are never valid (`a => yield b`, `extends !a`) or that `v3v` refuses on purpose (`await` in patterns).

**(d) Programs.** Four oracles run on each: the verdict of `rd`; the verdict of oxc_parser where `rd` accepts; the whole tree (all links); and the *state oracle*: for every
check of an accepted program, the state it assumed must be the one that `rd`'s tree implies for the token in front (`fits` in fuzz/src/lib.rs). The last one finds a wrong
state even when no wrong program has slipped through yet.

### What was tried

The final code (version 10), tables closed, as it ships (`final/totals.txt`). "Refused by `rd`" are the invalid programs that `v3v` had to refuse:

| | programs | refused by `rd` | accepted by `v3v` | false accepts | wrong trees | wrong states |
|---|---|---|---|---|---|---|
| all sequences of 2 out of 160 words and of 3 out of 99 in 112 frames, as script and module, a line break in any one gap or none; all pairs of a left and a right piece (191 x 205) in 200 frames; 249 million random programs of four pieces | 1,389,577,664 | 1,343,303,417 | 20,780,795 | 0 | 0 | 0 |
| random walks through accepted programs, 6 runs | 242,528,512 | 195,034,827 | 39,644,435 | 0 | 0 | 0 |
| mutants, one or several changes, 1 run | 48,692,480 | 42,846,867 | 4,574,822 | 0 | 0 | 0 |
| completions of refused programs (`finish`), 10 runs | 402,942,750 | 401,604,566 | 717,622 | 0 | 0 | 0 |
| long programs (`far`), 1 run, 2.3 billion tokens | 4,347,840 | 3,439,367 | 770,100 | 0 | 0 | 0 |
| **sum** | **2,088,089,246** | **1,986,229,044** | **66,487,774** | **0** | **0** | **0** |

So 694 million of these are mutants (or completed mutants) and 639 million of the mutants are invalid. The same code with *open* tables (every entry that the rules allow): 269 million programs more, 0/0/0. The same code with the scalar
test for every token instead of the boxes: 57 million mutants, 0/0/0, and the same counts as `v3v` on the hand-written cases.

Version 9, which differs only in rare forms, had the longer battery (`final/v9/totals.txt`): 3,719,049,622 programs, 3,574,328,813 refused by `rd`, 88,186,091 accepted, 0/0/0. The enumerations of both versions are partly the same programs.

oxc_parser refuses 10,445 of the programs that `rd` and version 10 accept (0.016%). I looked at all samples that the fuzzers keep. All are of three kinds: rules about the text of names (`\u0061wait` in modules, and so on; almost all), import attributes given twice,
and one real gap that `v3v` shares with `rd` (section 6, second point).

Other checks of version 10: corpora x, js, min, small: 3,954 files, 21,030,987 tokens, 0 refused, all links and states right. test262: 0 false accepts, 0 wrong trees (of 1,981 valid programs 68 refused). 6,300 generated programs nested 60 to 200 deep: 1,445 accepted, all
right, the others refused for depth. 320 programs of 200,000 tokens made to be slow: no hang, none slow. AddressSanitizer with overflow checks: 9.0 M mutants and 0.4 M long programs (213 M tokens) clean.

How strong is `finish`? It takes an invalid program, keeps everything up to the token where `rd` stops, completes it in many plausible ways, and asks whether the parser objects at
or before that token at all. On version 7 (three holes) it found 110, 205 and 116 distinct false accepts in three runs of 85 s, where 514 million enumerated programs had found none and random walks
one or two per run. On version 8 (hole 4, about one in half a billion mutants) it found one and two.

**Places where the objection comes late.** Hole 4 was a place where the parser only objected at some later token. So `finish` counts the kinds of places (last four tokens with their roles, frames around them) at which `v3v` never
objects at the wrong token or before it: 0.16% of the places tried 24 times or more. Such a place is harmless if the program up to there can still become valid, or if the late objection is only a matter of the order of the passes. For the 310 late places of two runs the tool searches a
program that is valid with another token at that place and puts the wrong token back: 25 have a valid completion, for 241 it found such pairs (1,246 pairs, `v3v` refuses every one, so it does object to that token), 44 stayed open. Of these nearly all are a head without its bracket or a wrong
closer inside a `do` without braces (`do for a`). I enumerated that family (`fz/dofam.py`: contexts x nesting x head x wrong token x rest x end): 6,901,440 programs, 111,594 valid ones accepted, 0 false accepts.

### Holes that were found, and by what

The order matters for how much to trust the zeros above: each new kind of test found something the ones before it had not.

| found by | holes |
|---|---|
| hand-written cases, first mutants | dozens in version 1: functions without a name, `1 => a`, `get`, line break, `set }`, `++import.meta`, reserved names in lists, two defaults, `super.#x`, `[new a.a] = a`, `[a?.[a]] = a`, `a = a`, line break, `in () {}` in classes |
| every sequence of 2 and 3 tokens in 52 frames (520 M programs) | `yield`, line break, `* b`; `class a { else; }` |
| memory limits, very long programs | quadratic searches, unbounded recursion, one endless loop |
| **random walks** through accepted programs | version 7, after half a billion clean programs: `class a { a = a ++`, line break, `a ? a : a }` (needs five tokens in the right place), and a second family with `++` alone on its line in front of a bracket: `{ } ++`, line break, `{ } [ ]`; a third with a template there |
| the state oracle | the same first hole from one single *valid* program that uses it |
| long programs with deep nesting (`far`) | no wrong verdict; the links of `case` inside a function inside an assignment pattern (also wrong in the lab's v3) |
| **an assertion** in the fuzz build ("this combination cannot occur") | version 8, after 1.0 billion clean programs on it (253 M mutants, 759 M enumerated ones): `for ( function ( a ) function ( a ) { a } ; ; d ) ;`. A nameless `function` where none may stand got the frame of an error, its two steps in the running sum of frames did not cancel, all later frames were off by one, and one of the shifted frames allows everything |
| the hand-written cases for a *new* form | version 10 while it was made: `case a, if:` and `case a, default:`; the scan turns keywords in front of a colon into names |

The first three holes had one cause: the scan guesses whether `++` is postfix from the token in front, and does not see line breaks. Now nothing but a name, `this` or
`super` may follow a `++` that turns out to be a prefix operator, since only their roles do not depend on it; and `++` ends a statement only behind an operand on its own line.
Hole 4 is closed by refusing any opener without a role at once, instead of relying on the next token to notice.

## 6. What stays unproven

* That the state is exact and the relation right is tested, not derived from the grammar by machine. The scalar code (`keyword`, `rare`, `odd`, `marks`, import/export) is only tested. A mistake
  would have to be in a combination that no test hit. The history above says how to read "0 of N": it bounds the rate of *that generator* at about 3/N, and says nothing about programs it does not make.
* Oracles can share a mistake. `rd` is the reference; oxc_parser is asked wherever `rd` accepts. What both accept wrongly, `v3v` may accept, too. One mistake
  is shared with `rd` alone: `import "b"`, line break, `with (a) {}` is accepted, although the grammar inserts no semicolon there, because `with` could continue the import. The program is invalid in any case, since modules are strict code and may not
  contain `with` statements; but neither parser checks that, so a later stage must.
* Import and export lists are read token by token and exempt from the state oracle.
* What a parser on token kinds cannot see, or `rd` leaves to later stages: test262's directory `fail` has 582 programs that lex without an error, and `rd` accepts 59 of them, `v3v` 57. 39 are escapes and octal numbers
  in strict code and in templates, 4 the contents of regular expressions, 3 unusual characters, 4 a `return` outside of functions (allowed here on purpose, for CommonJS), 5 import/export in a script (the loader takes them for modules), 3 are valid by
  now (class fields, `for (var a = 1 in b)`). The last one is a gap of `rd` and oxc_parser, which `v3v` refuses: `function f() { var await }` in a module. oxc_parser, without its semantic analysis, refuses 6 of the 59
  (escapes in templates) and accepts 19 others that `rd` and `v3v` refuse: an initialiser in `for (var a = 1 of b)`, functions as bodies of loops and `with`, `class {}` without a name.
* Rules about the *text* of names are checked by neither `rd` nor `v3v`: escaped keywords, `constructor` as a field, accessor or generator, static `prototype`, `#constructor`, duplicate exports, duplicate
  import attributes, lone surrogates in export names. So is everything that needs scopes: redeclarations, labels of `break`, `delete a` in strict mode, undeclared private names.
* The precondition: the lexer reported no error. For plain JavaScript that also rules out `Invalid` tokens (read in `oxc_lexer`; only skipped TSX type arguments can drop a diagnostic).
* TypeScript and JSX are not covered at all.
* Zen 3 was not measured. The checks are byte shuffles, compares and logic, nothing with a known penalty there.

## 7. Refusals of valid programs

A refused file goes to `rd`, so a refusal costs time, not correctness. On the corpus the parser was developed with there are none. **That number is worthless.** What counts is the first contact
with packages it had never seen, each time with the version of that moment; what was found was then supported where it was cheap:

| set | version | valid files | refused | of the files | of the tokens | what |
|---|---|---|---|---|---|---|
| 1: 165 packages (oracle agent) | 6 | 27,293 | 263 | 0.96% | 5.67% | `return`, line break, statement keyword; `(a.b) = c`; members named `super`, `enum`, `function`; `extends class {}`; import attributes |
| 2: 257 packages | 7 | 39,567 | 8 | 0.020% | 1.44% | one file nested 302 deep (sql.js) has 1.42 of the 1.44 points |
| 3: 329 packages | 9 | 28,311 | 3 | 0.011% | 0.79% | one bundle with `` `${a}${yield* b}` ``, for which the closed tables had no witness; `return`, line break, `async function`; `import.meta` in a file taken for a script |
| 4: $S/heldout/x, 61 packages | 9 + new witnesses | 34,259 | 5 | 0.015% | 0.26% | `case a, b:` (terser bundle), `++(a.b)` (highcharts, 3 files), `((a.b)) = c` (webpack) |
| 5: 231 packages | 10 (final) | 10,767 | **0** | **0%** | **0%** of 25.6 M | |

* A few huge bundles decide the number by tokens; by files the goal of 0.1% was met from set 2 on, by tokens only by the final version on set 5. Its zero is one sample: 0 of 10,767 files means
  below 0.03% of the files at 95%, and one bundle of half a million tokens in 20 million would still be 2%. Version 10 knows all forms of the table except `return`, line break, `function`, and nesting beyond
  120, which would need a depth lane wider than a byte.
* What a refusal costs: for depth only the first pass, about 2.3 cycles per token; most others are found in the third or fourth pass, so up to 13 cycles before `rd` starts. At the worst rate above (1.44% of the
  tokens) that is 0.3 cycles per token on average.
* Refused on purpose, because they are rare and would need more code: `for (var a = b in c)`; labels named `async`, `await`, `yield`, `static`, `let`; `let a`, line break, `(b)`;
  `return`, line break, `{ }` or a function; `yield`, line break, operand; fields named `function` or `var`, keyword-named fields without `;`; `new new.target`; `extends function(){} {}`;
  `a: function b(){}`; `if (a) function b(){}`; `if (a) async () => {}`; `for ((a.b) in c)`; `new super.x`; `new async function(){}()`; `import {let}`; `[{}.a] = x`;
  `await` and `yield` in defaults of parameters or in patterns; `++` alone on a line in front of a bracket; `case a, this:`; brackets deeper than 120; more than 4 search steps per token.

## 8. How strict the other parsers are

My fuzzers on the parsers of the other agents (copies in arena/, see arena/COPIED). False accepts / wrong trees / valid programs refused:

| | hand-written, 8,969 programs | `finish`, 60 s | random walk, 60 s | pairs of pieces, 31.3 M programs |
|---|---|---|---|---|
| `ra` of 12:58 | 901 / 39 / 26 (of 7,649) | | | |
| **`ra` of 16:01** | 0 / 0 / 0 | 0 / 0 (54.4 M) | 0 / 0 / 0 (32.7 M) | 0 / 0 / 0 |
| **`pda`** (11:09) | 0 / 0 / 377 | 0 / 0 (18.9 M) | 0 / 0 / 67,153 of 1.96 M valid (11.9 M) | 0 / 0 / 412,081 of 3.04 M valid |
| `v3v`, for comparison | 0 / 0 / 317 | 0 / 0 | 0 / 0 / about 2.2% of the valid | 0 / 0 / 203,140 of 3.04 M valid |

So the strict version of `ra` is exactly as strict as `rd` in all of this, and `pda` as sound as `v3v`. The comparison of section 1 is between equals.

## 9. Timing log

All accepted by `tools/perf`. Speed against `rd` of the same run in parentheses.

| run | code | corpus, rounds | rd | v3 | v3v | others |
|---|---|---|---|---|---|---|
| perf1 | version 1 | x | 19.84 | 11.44 (1.74) | 14.41 (1.38) | |
| perf2 | 2 | x | 20.10 | 11.09 (1.81) | 14.12 (1.42) | |
| perf4 | 2 | x | 19.28 | 11.23 | 14.29 (1.35) | without line breaks 13.40 |
| perf5 | 2 | x | 19.68 | 11.39 | 14.77 (1.33) | without line breaks 13.48 |
| perf6 | 2 | x, files up to 60 KB | 18.37 | 11.62 (1.58) | 14.43 (1.27) | |
| perf8 | 3 | x | 20.32 | 10.98 (1.85) | 13.24 (1.53) | without checks 11.19 |
| perf9 | 4 | x | 20.02 | 11.45 | 13.38 (1.48) | without checks 11.59 |
| perf10 | 6 | x | 19.51 | 11.23 (1.75) | 13.31 (1.48) | without checks 11.47 |
| perf10 | 6 | js | 20.26 | 12.02 | 14.23 (1.43) | |
| perf10 | 6 | min | 22.84 | 12.20 | 13.33 (1.72) | |
| perf11 | 8 | x | 20.50 | 11.17 (1.79) | 13.55 (1.51) | ra 10.99 (1.86), pda 7.67 (2.65), v7 7.86 (2.58) |
| perf12 | 9 | x, 9 | 20.14 | 10.86 (1.85) | 13.09 (1.54) | ra 10.56 (1.92), pda 7.24 (2.76), v7 7.70 (2.62), lexer 25.17 |
| perf12 | 9 | js, 15 | 20.92 | 11.37 (1.84) | 13.68 (1.53) | ra 11.38 (1.84), pda 7.45 (2.83), v7 7.67 (2.74), lexer 27.81 |
| perf12 | 9 | min, 15 | 23.41 | 11.94 (1.98) | 13.49 (1.73) | ra 11.77 (2.02), pda 7.12 (3.29), v7 8.64 (2.74), lexer 14.74 |
| perf12 | 9 | x, files up to 60 KB, 15 | 19.69 | 11.85 (1.67) | 14.14 (1.39) | ra 11.08 (1.77), pda 10.45 (1.89), v7 8.88 (2.22), lexer 26.51 |
| perf14 | **10** | x, 9 / 11 / 11 | 19.19 / 19.58 / 19.52 | 11.14 / 11.23 / 11.29 (1.73, 1.74, 1.73) | **13.32 / 13.52 / 13.46 (1.44, 1.44, 1.45)** | strict ra 10.72 / 10.91 / 10.97 (1.80, 1.79, 1.78), pda 7.44 / 7.70 / 7.60 (2.58, 2.53, 2.58), v7 7.85 / 8.09 / 8.00 (2.43, 2.42, 2.46), lexer 28.7 |
| perf14 | **10** | js, 21 | 19.89 | 11.89 (1.68) | **14.40 (1.39**, 1.37-1.42) | ra 11.59 (1.72), pda 7.97 (2.49), v7 8.13 (2.44), lexer 28.10 |
| perf14 | **10** | min, 15 | 22.63 | 11.89 (1.90) | **13.50 (1.67**, 1.64-1.73) | ra 11.58 (1.94), pda 7.57 (2.98), v7 8.57 (2.61), lexer 14.31 |
| perf14 | **10** | x, files up to 60 KB, 15 | 18.10 | 11.70 (1.55) | **13.70 (1.32**, 1.29-1.35) | ra 10.92 (1.66), pda 10.17 (1.79), v7 8.61 (2.09), lexer 25.71 |
| perf15 | **10** | data/third with fallback, 5 | 19.76 | 11.25 (1.76) | **13.14 (1.51**, 1.46-1.52) | ra 10.97 (1.80), pda 8.27 (2.37), lexer 28.11 |
| perf18 | **10** | data/fifth with fallback, 9, noisy | 22.39 | 12.38 (1.83) | **14.59 (1.56**, 1.37-1.62) | ra 12.45 (1.84), pda 8.92 (2.53), lexer 27.92 |
| perf17 | **10** | x, 9, two binaries | 19.57 / 19.55 | 11.15 / 11.16 (1.75, 1.74) | 13.43 / 13.48 (1.46, 1.44) | lexer 27.24 / 28.53 |

With the lexer in front (perf14_x3): rd 48.1, v3 39.9, v3v 42.0, ra 39.6, pda 36.2, v7 36.6 cycles per token.

Passes of v3v (perf10, version 6): scan 2.31, brackets 1.79, openers 2.75, roles 3.37, operators 1.37, marks 1.38, patches 0.04. The same without checks: 2.34, 1.86, 2.87, 2.23, 1.41, 1.04, 0.04.

Four accepted runs were visibly disturbed (rd or the lexer swung by 35% and more between rounds); I repeated them and use the repetition. They would have made `v3v` look the same or worse, never better:

| run left out | lexer | rd | v3v | the repetition |
|---|---|---|---|---|
| version 2, x, 08:25 | 36.7 | 25.17 | 21.51 (1.16, 1.02-1.48) | 1.33 to 1.42 |
| version 10, js (perf14_js_disturbed.log) | 31.2 | 21.80 | 16.86 (1.37, 1.26-1.54) | 1.39 |
| version 10, data/fifth, first (perf18_disturbed.log) | 27.6 | 22.50 | 14.38 (1.57, 1.45-1.93) | 1.56 |
| version 10, data/fifth, second | 37.5 | 22.00 | 21.26 (1.43, 1.00-1.61) | 1.56 |

So under memory pressure (lexer above 35 cycles) most of the lead over `rd` can disappear. `ra` and `pda` keep more of theirs (1.85 and 2.24 in the last of these runs).

## 10. What failed

* Estimate against measurement: version 2 was estimated at 12.4 cycles and measured at 14.1 to 14.3. The line break checks loaded a span and then a byte of the source for every
  candidate, inside one loop of 90 instructions. Three short loops over a list brought 1 cycle.
* Touching spans and source text beforehand: no gain. Four instead of three sets of boxes: no difference on the corpus (0.994, 1.001, 0.996), 2.4% on small files.
* Simulated annealing for the boxes: worse than greedy search with restarts.
* Judging refusals by the development corpus (0%): the first unseen packages had 5.67% of their tokens refused.
* Trusting enumeration: half a billion short programs were clean while three holes were open; plain mutation missed them, too.
* Relying on "the next token will see the state ERR" for openers that may not stand where they stand: hole 4.
* The first collection of witnesses was polluted by an empty program that counted as accepted; it had to be thrown away.
* Closing the tables naively cut the boxes from 97% to 79% of the tokens, because frames share nibbles; the notion of combinations that decide nothing (`moot`) brought it back. My first definition of `moot` was wrong; `boxcheck` caught it.

## 11. Problems in shared material

* The original `rd` accepted many invalid programs (corrected during the day by the oracle agent): missing initialisers, declarations without a name, bad targets, mixed `??`, rest not last, `new.a`, two `default`s,
  several declarators in for-in/of heads, `for (async of a)`, tagged templates in optional chains, `await` in non-async functions of modules, lexical declarations as bodies, import/export in scripts, `return` in
  static blocks, wrong argument counts of `import()`; and it refused the valid `yield of`. The corrected one still accepts `const a;`, `new.target` at the top level, `import.meta` in scripts,
  two `export default`, `import {yield} from` and `var await` in modules; `v3v` refuses these. It also accepts `import "b"`, line break, `with (a) {}`, as does `v3v` (section 6).
* `skel3.rs:1265` in the lab calls `rd::patch` instead of `rdl::patch`: wrong links of `case` for a function with a `switch` inside an assignment pattern.
* v3 does not come back from some invalid programs, has wrong trees on several valid ones (section 2; consume's report lists more), and its `find` is quadratic/32 on long chains such as `a ? b : c ? d : ...`.
* oxc_lexer: `let in a`, line break, `/ b / c` (also `let instanceof a` and `let`, line break, `void a`, line break, `/ b / c`): the tape has a regular expression where oxc_parser sees two divisions.
* `is_module` of the lab missed three minified modules (fixed since); `lean.rs::full_link` used the wrong class for the middle of a template (fixed since).
* The brief says that 12 of `rd`'s 19.5 cycles are mispredictions. rdmax's measurements say 7 to 8.7.
* `tools/perf` accepts runs in which `rd` swings by 40% between rounds (20.4 to 30.7, 19.7 to 29.1, 20.9 to 30.8 cycles per token): it sees other processes of this machine, not other users of the shared memory.
  The 10%-90% range of the paired ratios shows it.
* The brief's goal "refusals below 0.1% of tokens" depends on single files: one bundle of 440,000 tokens is 0.8% of 329 packages.

## 12. Files, and how to repeat it

All in /tmp/claude-0/s/869047970030/scratchpad/swarm/validate.

* `src/skelv.rs` the parser, `src/vt.rs` classes, states, frames and the rules, `src/vtw.rs` the entries with witnesses (generated), `src/vtc.rs` the boxes (generated), `src/bin/boxes.rs` the solver,
  `src/bin/boxcheck.rs` the exhaustive check of the tables. `old/v*/src` earlier versions.
* `fuzz/` the fuzzers: `mutate` (WALK=1 for random walks), `every` (all sequences of n tokens in 112 frames), `pieces` (all pairs of larger pieces in 200 frames), `finish` (the version with minimal pairs is bin/probe10v/finish), `far` (programs of up to a megabyte),
  `cases` (8,969 programs from `cases/*.txt`), `files`, `stress`, `hunt` (witnesses), `seen` (writes src/vtw.rs), `dump`. They work with every parser of the lab: `mutate v3 20 1`.
* `build.sh`, `wbuild.sh "<features>" <name>`, `arenabuild.sh` (with the parsers of the other agents), `regen.sh 4 60 1` (boxes), `witness.sh`, `final.sh <step>...` (the whole battery; `PROBE=bin/probe10` for the final code), `totals.py`.
* Timings: `TAG=validate ROUNDS=9 ONLY=rd,v3,v3v,ra,pda,v7 $S/tools/perf bin/arena/project $S/corpus/x`; ablation: `VARIANTS=1` and `duel`; `FALLBACK=1` puts `rd` behind every parser.
* `perf*.log` raw timings, `final/` raw results of the battery (`final/v9` for version 9), `fz/` everything before that.
