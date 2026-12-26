# Does the skeleton survive TypeScript and JSX, and at what cost? (agent "tsx")

All numbers are core cycles per token of the parse stage, from accepted `perf` runs of `project` (each file parsed once per round) unless something
else is said. Ratios come from the same binary and the same run. "src" = .ts sources, "tsx" = .tsx sources, "dts" = .d.ts files.

## 1. Answer

1. **The design survives.** Nothing in TypeScript or JSX needs a slow path by its nature. Two complete prototypes give the tree of oxc_parser on every
   file of my corpus except the one that a lexer bug breaks: `vt` (the skeleton with more passes) and `ta` (one table step per token behind a pre-pass).
2. **A finite window never suffices, a state does.** With neighbours alone the best possible table is wrong 55 times per 1,000 tokens, with the kind of the
   bracket around as well 11.6 times, with "inside a type" 10.4 times. What is needed is what JavaScript needs already, a state per open bracket, and three
   things more: which `<` is a bracket, which `:` belongs to a `?`, and where a type without a bracket of its own ends.
3. **Speed.** Against recursive descent with the same constructs (`rdt`), one file at a time, parse stage only: `ta` runs at
   **1.49x (1.46-1.50 in 4 runs)** on .ts sources, at 1.33x (1.27-1.37 in 4 runs) on .tsx, and at **0.85x (0.84-0.86 in 4 runs)** on .d.ts, where it is slower than descent.
   With several files in one tape (batches of 16,384 tokens) it is 1.92x, 2.02x and 1.12x. The extended skeleton `vt` reaches 1.17x, 1.15x and .56x.
   So TypeScript costs the table design part of its lead: on the same code without its types it is 1.70x, on the big JavaScript files of corpus/x 2.04x.
4. **JavaScript-only code pays nothing** if .js files go on to the JavaScript parser: `ta` is a parser and a table of its own. If one parser had to do everything: descent with
   TypeScript and JSX is 0-4% slower on JavaScript than without, and `ta` on JavaScript modules is as fast as or faster than v3 (section 7).
5. **Declaration files are the weak point.** There recursive descent is at its best (14 cycles per token, against 22 on .ts) and
   the pre-pass at its worst. Use descent for .d.ts, or batches (section 8).

## 2. What exists here

| what | where |
|---|---|
| corpus: 8,901 files of 114 npm packages, never executed | `corpus/{src,tsx,dts}`: 4,587 files / 3.71 M tokens, 1,258 / 0.77 M, 3,056 / 1.32 M; `corpus/src_js` = src with all types deleted; `npm/x` = all 34,561 TypeScript files |
| oracle: oxc_parser's AST turned into the tape (role and link of every token) | `oracle/`, `oracle self\|check\|stats\|angles\|strip`; it explains every token of all but one file |
| mutation tester | `oracle/src/bin/mutate.rs` (programs and mutators copied from the shared `fuzz-ts`) |
| `rdt`, `rdtl`: recursive descent of the lab with TypeScript and JSX = timing baseline | `src/rdt.rs` (generated from `rd.rs` by `scripts/mk_rdt.py`), `src/rdt_types.rs` |
| `vt`: the skeleton extended | `src/vt.rs`, `src/vt_tables.rs`, `src/angles.rs` |
| `ta`: the automaton | `src/ta/` (`grammar.txt` is the whole language, 257 lines) |
| batches of files in one tape | `src/bin/batch.rs` |
| three labs in one binary | `both/` (copies of the coordinator's `lab7` and of `threadts`) |

## 3. (a) What cannot be told by neighbours and frame, how often; (b) the rule; (c) JSX

Numbers per 1,000 tokens: src / tsx / dts. Tokens inside of types: 177 / 97 / 675.

Best possible lookup tables, learned on one half of the packages and tested on the other (wrong roles per 1,000 tokens):

| the table sees | src | tsx | dts |
|---|---|---|---|
| the token and its two neighbours | 55.0 | 49.0 | 31.2 |
| .. and the kind of the bracket around | 11.6 | 6.7 | 4.8 |
| .. and whether it stands inside a type | 10.4 | 4.9 | 4.2 |
| two neighbours on each side, bracket | 1.70 | 1.55 | 2.01 |

| construct | how often | neighbours + frame? | rule in the skeleton's terms |
|---|---|---|---|
| annotation `: T` | 32.2 / 15.3 / 92.7 | start yes, end no | the `:` is an annotation unless a `?`, `case` or label takes it. State "in a type" from there on; in `ta` the type is simply a stretch of states of the same frame, so its end needs no search. In `vt` one search for the first token of that depth which ends a type (60% of the types are one token long) |
| type lists `<..>` | 13 / 7.5 / 40 | no: `a < b > (c)` | before everything else: walk from `<` to the matching `>`, refuse what no type contains, then look at the token behind it. Then `<` and `>` are ordinary brackets (table entry at the opener: TARGS, TPARAMS, TASSERT). 0 wrong of 110,554 `<` |
| comparisons `<` | 2.0 / .5 / 0 | same | what the walk refuses |
| `? :` against optional marks | `? :` 1.87 / 2.55 / 0; conditional types .52 / .10 / 2.1; marks 5.5 / 4.3 / 24 | only `name?(` needs the frame (.018 / .014 / .16) | a mark if `: , ) ] } ; = >` follows. A conditional takes the first free `:` of its frame, going from right to left; the middle becomes a frame of its own |
| conditional types, `infer` | .52 / .10 / 2.1 | `?` as above | the type between `extends` and `?` is a frame too; so nests are nests of frames. `infer U extends V ?` is settled by the same search |
| return types `) :` | 5.9 / 1.1 / 13.1 | no: `a ? (b) : c` | the `:` is one unless a `?` took it (8 exceptions in 5.8 M tokens: a return type inside the middle of a conditional) |
| arrow functions with return type | .69 / .12 / 0 | no | from `=>` backwards to the `)`; the return type becomes a frame, the parenthesis gets the class "parameters" |
| `as`, `satisfies` | 2.12 / 1.27 / 0 | yes: operand in front, start of a type behind, same line | operator of the level of `<`; the type behind it is a frame that ends in front of a token |
| `<T>x` | .06 (not in .tsx) | yes, by state | an operand is expected and no `(..) =>` follows |
| generics of declarations, generic arrows | 2.23 / .74 / 8.0, .14 | yes, by state; arrows by the `=>` | as type lists |
| object types, interfaces | 1.78 / 1.60 / 6.3; 1.16 / .73 / 6.8 | yes, by the state in front of `{` | table entry at the opener |
| mapped types, index signatures | .14, .19 | yes: `[ name in`, `[ name :` | class of the `[` by its two followers; role of the outer `{` is set afterwards |
| overloads, abstract methods, declarations without body | .35 / .04 / 10.6 | no `{` behind the type | state behind the head: body, `;` or line break |
| modifiers, `abstract`, `declare` | 4.9 / .7 / 17.6; of these `declare` .10 / .01 / 7.2, `abstract` .11 / 0 / .17 | yes: one or two tokens behind, no line break | class "modifier" |
| type aliases, enums, namespaces | 1.64 / 1.07 / 6.2, .09, .09 | yes | class of the keyword |
| decorators, definite assignment `x!:`, `x!` | .09, .09, .63 | yes | state |
| type predicates | .21 / .03 / .28 | yes | class of `is` and of the name in front |
| `import type`, `export type`, `import x = ..`, `typeof import(..)` | 2.37 / 2.37 / 4.6; .002; 0 / 0 / 2.0 | yes, next two tokens | class of `type` |
| no semicolon behind a type | in front of `[ ( <` and names | needs the line break | asked at these places only |
| JSX: elements, attributes, texts, `{..}` | tsx 9.6, 17.8, 10.7, 16.9 | yes | the lexer has kinds for `<`, the end of a tag and texts. An element is one bracket from its `<` to the end of the closing tag, children are frames in it; names and attributes by state |

What goes to the slow path (recursive descent) in `ta`: on the corpus nothing but the file with the lexer bug, that is 1 of 8,900 files and 3 of 34,561. By design: names written with
escapes, scripts (JavaScript files that are no modules; TypeScript files always count as modules), `yield`/`await` as names, JSDoc types, `declare module "x" with {}`, brackets nested deeper
than 100, members with odd names (`class<T>()`, `as()` behind a brace on the same line), and about twenty rare shapes where a rule of the pre-pass would be a guess (list in 5.3).

## 4. The two designs

Both decide type lists first (`src/angles.rs`): from a `<` that could open one, walk to its `>`. The walk stops at what no type contains (a statement
keyword, `&&`, a `;` outside of braces ..), and the token behind the `>` decides like the rules of TypeScript do. On 110,554 `<` of the corpus and 768 of
oxc's fixtures it never disagrees with oxc_parser. From then on the two kinds of `<` have different classes. This cannot be left to the automaton: the
class of the first token depends on what comes any number of tokens later.

### 4.1 `vt`: the skeleton with more passes (2,792 lines + tables)

prepare (classes, contextual words) -> angles -> scan (states and depths in vector registers, as in v3) -> brackets -> claims (from right to left: which
`:` belongs to a `?`, which `?` to an `extends`, words that take a `:` or an end) -> regions (end of every type annotation: a search in the level lane) ->
openers (table entry per bracket) -> roles -> operators -> marks -> patches.
In the terms of v3: 60 more classes, a context bit "inside a type" that is on from an annotation's `:` to the end of its region, and more entries at the
opener. It works, but most of what it adds are loops over events: 32 annotations, 13 type lists and 43 contextual words per 1,000 tokens, each with
branches nobody can predict.

### 4.2 `ta`: one table step per token (3,700 lines with the generator, 257 lines of grammar)

The idea is that of the `vpa` agent's `pda` for JavaScript, whose kernels and cutting into streams I took over: every token reads the state of the bracket it
stands in, looks up (state, class) and writes the state of this bracket and of the one below. The whole of ES2025, TypeScript and JSX is one grammar
with **2,072 states and 120 classes** (JavaScript alone in `pda`: 2,115 states).
What keeps it that small: **everything that ends without a bracket of its own, but whose end can be found before the automaton runs, is made a bracket** that ends
in front of a token: the type behind `as`, the head of a function or class, the return type of an arrow function, the type between `extends` and `?`, the
middle of `? :`. The pre-pass raises the depth of the tokens inside. Without this the grammar has 8,187 states, because "inside the middle of a conditional
inside a type behind `as`" multiplies; the coordinator's `lab-ts`, which has only part of it, has 8,167.
The table is 1.9 MB big, but the whole src corpus touches 152 KB of it: 90% of the steps hit 20 KB, 99% hit 58 KB (dts: 11 and 27 KB; `src/bin/lines.rs`).

Passes and cost (cycles per token on src and dts, medians of the runs of section 6):
| pass | src | dts | what it does |
|---|---|---|---|
| classes | 2.4 | 2.7 | class of every token from its kind and neighbours, bracket depth (vectors) |
| words | 1.0 | 2.0 | contextual keywords that need more than a look at the neighbours (scalar, by table) |
| turns | 0.5 | 0.5 | line breaks behind `return`, `yield`, in front of `[`, `++` |
| angles | 1.4 | 2.8 | which `<` is a bracket |
| arrows | 0.5 | 0.7 | `) =>`: the parenthesis holds parameters |
| frames | 1.2 | 1.3 | brackets without characters: middle of `? :`, type behind `as`, `extends .. ?`, heads, return types |
| cut | 1.8 | 1.4 | cutting the file into 1-8 streams of equal length and guessing their states |
| automaton | 3.9 | 4.3 | one table step per token, writes role and link to the opener |
| split | 1.1 | 1.1 | raw role to role and level |
| ends | 0.8 | 0.9 | end of the right side of every operator with a short one (vectors) |
| far | 1.0 | 0.9 | the rest, by a walk over the levels |
| looks | 0.3 | 0.5 | second looks |

Annotations (92 per 1,000 tokens in declaration files) cost nothing extra here: they are states. What is left for scalar loops are the type lists, contextual
words that the vector loop cannot settle, `? :`, arrow functions with a return type, and heads.
A second look (`looks.rs`) at 1 or 2 tokens per 1,000 checks line breaks and the few roles that are only known later.
The automaton refuses what the grammar cannot derive, so it finds most errors without a pass for them; what it misses is in 5.4.

## 5. Correctness

### 5.1 What "same" means
For every token its role (which of 150 things it is: annotation, type operator, call, JSX attribute ..) and every link the lean tape stores (closer to
opener, operator to the end of its right side, prefix, `=>`, `? :`, `as`, annotation ..) equal what the oracle derives from oxc_parser's AST. So starts and ends of all types,
declarations and value expressions are compared. The oracle explains every token of all files but the one with the lexer bug. oxc_parser was never timed.

### 5.2 Real files
| files | same | other tree | refused |
|---|---|---|---|
| src: 4,587 .ts | 4,586 (3,709,862 tokens) | 0 | 1 (lexer bug, section 10) |
| tsx: 1,258 | all (768,983) | 0 | 0 |
| dts: 3,056, of which oxc rejects 1 | 3,055 (1,322,853) | 0 | 0 |
| **everything downloaded: 34,561**, of which oxc rejects 2 | 34,556 (19.3 M tokens) | 0 | 3 (lexer bug) |
| oxc's own TypeScript fixtures, 2,254 valid ones: small files full of rare syntax | 2,207 | 0 | 47 |
| 600 made-up files with very deep nests | 104 | 0 | 496 (deeper than 100 brackets) |

The rows with everything and with the fixtures were not used while the grammar was written: 25,660 files are outside of my corpus. When I first ran them, a handful of files was refused
(members named `case` and `function`, a hashbang, `` readonly `..`[] ``, `infer as`), none had another tree; these gaps are fixed. So on real code the share of tokens handled is above 99.9%.
`rdt`, `rdtl` and `vt` give the same trees on the three corpora (`vt` has one other tree, at the lexer bug).

### 5.3 Made-up programs
| test | programs | valid | same | refused | other tree | accepted though oxc refuses |
|---|---|---|---|---|---|---|
| random walks from pieces of src | 4,059,648 | 1,595,522 | 1,547,893 | 47,502 | 127 | 39,793 of 2,393,234 (`rdt` 21,615) |
| .. of tsx | 4,519,168 | 1,815,435 | 1,769,134 | 46,196 | 105 | 42,236 of 2,392,689 (`rdt` 27,719) |
| .. of dts | 5,940,736 | 2,091,383 | 2,072,604 | 18,743 | 36 | 641,350 of 3,769,663 (`rdt` 608,632) |
| whole files with mistakes | 184,832 | 24,570 | 23,909 | 660 | 1 | 1,456 of 158,600 (`rdt` 790) |
| long pieces | 291,328 | 61,178 | 60,142 | 1,036 | 0 | 2,520 of 225,149 (`rdt` 1,694) |
| every keyword as a name in every place | 7,695 | 7,091 | 7,011 | 80 | 0 | 8 of 604 |
| every form of type in every place, and nests of them | 53,000 | 44,155 | 40,712 | 3,388 | 55 | 2,721 of 8,824 |
| the `attack` agent's generator, ts, final version | 2,962,816 | 2,277,468 | 1,805,310 | 472,141 | 17 | 119,069 of 665,986 |
| the `attack` agent's generator, tsx, final version | 2,645,696 | 2,181,674 | 1,809,622 | 372,042 | 10 | 92,969 of 416,057 |
| the `attack` agent's generator, dts, final version | 1,451,200 | 1,129,173 | 913,109 | 216,062 | 2 | 83,763 of 317,833 |

**An independent test found what mine had missed.** All of my own tests were clean when I ran the known cases and the program generator of the `attack` agent for the first time
(it writes programs from grammars of its own, not from my corpus). First contact, .ts, 40 s: of 1,080,512 programs `ta` gave 261,997 the right tree
and **3,170 another one**, from about twenty causes. All of them are odd (`import.defer(a)`, `for ((a) of b)` [an error of my oracle], `{a = b = c} = d`, `class extends {} {}`, `static static`, a decorator in front of a
type assertion, `keyof 1`), none occurs in 34,561 real files. I fixed them or made `ta` refuse, and took names with escapes out of the generator, since `ta` refuses these by
design. Now: of 7,059,712 new programs 4,528,041 have the same tree, 29 another one, 1,060,245 valid ones are refused.
I went through all 29. By my reading of TypeScript's rules (tsc was not run) it reports an error for each of them, while oxc_parser takes them: two types in one hole of a template
(`` `${private a}` ``, 10), a function type with a default value inside of a type list (`a<(b=-c)=>d>(e)`, 9), `a<unique>(b)` (4), `a as b<c >=d` (2), types that begin with `?` (2), `keyof in` (1),
`export module` + new line (1). The 55 of the type test are the first and the third kind again (`` `${infer T[]}` ``, `f<keyof>(a)`). The random walks add a few that are valid but mean nothing: `a as unique as` + new line, where the
type is called `as`; `a.export` + new line + `module` + new line + `a`; `let` + new line + `yield`. None of these is fixed.

**Valid programs that `ta` refuses** (they need the slow path): for 82% of those of the generator the table has no entry, the rest are places where the pre-pass gives up on purpose. Most are odd: `import.defer(a)`,
`import source a from`, `new new a`, `class a extends new b {}` (or `import(..)`, `class ..`, nothing), `a: | & b`, `-1[]`, types called `async` or `await`, `infer`, `static` or `async` alone as a value.
Two could stand in real code: an optional member without a type and without a semicolon (`a?` + new line + `b`), and a line that begins with `!` behind a line without a semicolon. Neither
occurs in the 34,561 files.

With AddressSanitizer (final code): 4.4 M programs, no report. (The kernels are hand-written assembly, which it cannot see into.) No program made `ta` loop, panic or depend on the program before it.

**What this says about a pre-pass plus automaton:** wrong trees came mostly from the places where a local rule stands in for the grammar: contextual words, type lists, line breaks. The table itself was
involved where the grammar was too generous (`static static`, a decorator in front of any expression) and in one real bug, the link of the brace around a statement that ends without a semicolon.

### 5.4 What is not checked
There is no validation pass, but the table refuses what the grammar cannot derive, and that is most of it: of the damaged programs that oxc refuses, `ta` accepts 1.7% (39,793 of 2,393,234 on .ts),
`rdt` about half as many. (For comparison, from the `validate` agent: v3 without checks accepts 55% of what `rd` refuses.) The `attack` agent's generated programs follow the
grammar and break only rules like those below; of these `ta` accepts far more: 18% (.ts), 22% (.tsx) and 26% (.d.ts) of what oxc refuses. What `ta` lets through and `rdt` does not:
`export a` without a declaration, some targets (`[1] = a`), a line break before `=>` or behind `throw`, doubled modifiers and modifiers on members of types, `-a ** b`, `yield` outside of generators.
What both let through: `using a` and `const a` without a value, `a ?? b && c`, `readonly a` on something that is no array, names that a statement may not have, and in .d.ts files statements where only
declarations may stand (almost all of the .d.ts number). Most of these are single states or one test at a rare token; they are not built, so their price is not known.

## 6. Timings

All of them accepted `perf` runs of the final code, .ts/.tsx/.d.ts files of at least 8 tokens, each parsed once per round, files that some parser refuses left out (1 of 4,547, 0, 0). **Included:** all roles and
links the tree needs, line breaks, the pre-pass. **Not included:** the lexer (table below), what is missing of the validation (5.4), recursive descent after a refusal.
Median of four runs with 9 rounds each; in brackets the lowest and the highest median of a run. (One of the four was made before the last small fixes for rare words; it does not stand out.)

### 6.1 One file at a time
Cycles per token, and how many times as fast as `rdt` in the same run:

| corpus | descent `rdt` | `ta` | v6m (coordinator) | `rat` (threadts) |
|---|---|---|---|---|
| src, 816 tokens per file | 21.8 | 14.8 = **1.49x** (1.46-1.50) | 16.1 = **1.35x** (1.34-1.37) | 16.2 = **1.35x** (1.34-1.36) |
| tsx, 613 | 20.2 | 15.0 = **1.33x** (1.27-1.37) | 15.4 = **1.31x** (1.21-1.32) | 15.9 = **1.27x** (1.22-1.27) |
| dts, 443 | 14.6 | 17.1 = **0.85x** (0.84-0.86) | 20.2 = **0.72x** (0.72-0.73) | 14.7 = **1.00x** (0.98-1.00) |

`rdt` is the lab's `rd` with TypeScript and JSX. During the work the `attack` agent pointed out that it read the parentheses in the middle of a conditional twice, which would make the comparison unfair.
I fixed that and measured again: no difference (1.37x before, 1.39x after on tsx).
v6m and `rat` are other agents' parsers for the same tape, in the same binary (`both/`), as of 18:21 and 17:32 UTC.
With the lexer, whose time no parser changes:

| corpus | lexer | `rdt` with lexer | `ta` with lexer | ratio |
|---|---|---|---|---|
| src | 32.4 | 54.2 | 47.1 | 1.15x |
| tsx | 35.2 | 55.4 | 50.2 | 1.10x |
| dts | 49.2 | 63.7 | 66.2 | 0.96x |

### 6.2 Several files in one tape
A tape with the tokens of many files, an end-of-file token between them, at most 16,384 tokens. Same trees as one by one (compared token by token). Putting the tapes together is not in the timing.

| corpus | batches | `rdt` one by one | `ta` one by one | `ta` in batches |
|---|---|---|---|---|
| src | 250 | 22.21 | 14.81 = 1.52x | 11.63 = **1.92x** (1.85-1.96) |
| tsx | 51 | 20.03 | 14.80 = 1.34x | 9.87 = **2.02x** (1.96-2.07) |
| dts | 95 | 14.24 | 16.77 = 0.85x | 12.79 = **1.12x** (1.07-1.16) |

### 6.3 By size of the file

| files | | `rdt` | `ta` | `rat` |
|---|---|---|---|---|
| src, up to 2 KB | 2038 files, 124 tokens each | 24.81 | 24.00 = 1.04x | 21.03 = 1.20x |
| src, 2-6 KB | 1380 files, 495 tokens each | 23.10 | 17.75 = 1.30x | 17.77 = 1.30x |
| src, 6-20 KB | 833 files, 1384 tokens each | 22.01 | 14.11 = 1.57x | 15.98 = 1.38x |
| src, above 20 KB | 295 files, 5485 tokens each | 21.32 | 12.26 = 1.74x | 15.46 = 1.38x |
| dts, up to 2 KB | 2038 files, 78 tokens each | 19.32 | 27.63 = 0.70x | 21.08 = 0.93x |
| dts, 2-6 KB | 530 files, 316 tokens each | 17.06 | 20.70 = 0.81x | 17.97 = 0.97x |
| dts, 6-20 KB | 269 files, 925 tokens each | 15.42 | 17.07 = 0.89x | 15.51 = 0.98x |
| dts, above 20 KB | 149 files, 5006 tokens each | 12.99 | 13.58 = 0.94x | 12.59 = 1.03x |

On .ts files below 2 KB (124 tokens on average) the automaton gains nothing, above 20 KB it wins clearly. The reason is the number of streams and the fixed cost per file, 1,700-2,700 cycles.
**Warm and cold:** with the same file parsed three times in a row (`WARM=run`) the lead on src shrinks to 1.17x (`rat`: 1.35x): recursive descent learns the branches of a file,
the automaton has little to learn. A loop over one file therefore shows the wrong picture, in favour of descent.

## 7. Cost on JavaScript

**.js files do not touch any of this.** `ta` is a parser and a table of its own; the choice by file extension happens before the lexer already (it has to know `ts` and `jsx`). v3 or
its successors stay as they are. That is free by construction, not by measurement.

If one parser had to do both, this is what TypeScript costs on code without types:

| cycles per token (ratio to `rd`) | rd | rdt = rd + TypeScript + JSX | v3 | vt | ta |
|---|---|---|---|---|---|
| corpus/x, 3,776 files | 20.1 | 20.4 = 0.99x | 11.2 = 1.79x | - | - |
| corpus/js | 19.8 | 20.2 = 0.98x | 10.8 = 1.85x | - | - |
| corpus/min | 22.6 | 22.9 = 1.00x | 11.6 = 1.97x | - | - |
| src_js, 4,039 files | 21.3 | 22.1 = 0.97x | 13.7 = 1.57x | 15.1 = 1.41x | 12.6 = 1.70x |

`src_js` is my .ts corpus with all types deleted: the same code as src, 591 tokens per file.
So TypeScript support costs recursive descent 0-4% on JavaScript (one flag test at a few places), and the automaton nothing against v3.
On the 1,635 modules of corpus/x (the only files `ta` takes there; the rest are scripts), against the other agents' parsers: `rdt` 20.0, `ta` 9.7 = **2.04x**, v6m 8.3 = 2.41x, `rat` 11.2 = 1.79x, `ra` (JavaScript only) 10.7 = 1.86x.
There the TypeScript automaton needs 17% more cycles than the coordinator's JavaScript + TypeScript parser v6m and is faster than `rat`. On my src corpus, whose files are 3.6 times smaller, it
is 8% ahead of v6m. Probably v6m has the higher fixed cost per file; I have not taken it apart.

## 8. Why declaration files are slow, and what would change it

Three things come together:
1. **Declaration files are easy for recursive descent.** Simulated with callgrind: `rdt` runs 29.1 instructions and .21-.24 mispredicted branches per token there, on .ts sources
   38.8 and .34-.39. Declarations are regular: name, colon, type, semicolon. Its time falls from 22 to 14.6 cycles per token.
2. **They are hard for the pre-pass.** Per 1,000 tokens 40 type lists and about 100 contextual words (`readonly`, `declare`, `type`, `keyof`, names such as `string` in odd places) go
   through scalar loops; type lists cost 2.8 cycles per token there instead of 1.4, words 2.0 instead of 1.0. The automaton itself costs nearly the same (4.3 against 3.9).
3. **They are small:** 443 tokens per file; two thirds of the files are below 2 KB, with 78 tokens on average. The fixed cost of `ta` is about 1,700-2,700 cycles per file (cold tables, starting the streams).

What would change it:
- **Batches**: several files in one tape take the fixed cost away and give all eight streams work: 12.79 cycles per token = 1.12x.
- **Brackets from the lexer.** It runs into every `<` anyway and decides already which `>>` to split. If it gave type-list brackets kinds of their own, the pass would shrink to nothing. Upper bound
  by leaving the pass out: 2.6 of 15.9 cycles on dts, 1.35 of 14.2 on src. That would bring dts to about 1.0x. Not built.
- **Names in the vector loop**: `<Name>` lists could be settled there, estimated 4-7% on dts and 3% on src. Not built.
- Or simply: **.d.ts files go to recursive descent.** It is there anyway, as the slow path.

## 9. What failed or did not pay

- **More passes** (`vt`): complete and right, but the first version was slower than recursive descent (src .83x, dts .41x). Two rewrites of its role pass and
  settling frequent cases in the vector loop brought it to 1.17x and .56x. Annotations, type lists and contextual words are too many events for loops with
  branches. The automaton replaced it.
- **Fewer instructions in scalar loops** (`vt`, 55 -> 49 per token): no time gained, mispredicted branches ate it.
- **Type lists by carry arithmetic** on 64-bit masks (attic/ta4): three nesting levels per word at once, the rest one by one. src 1.40x instead of 1.50x, dts .87x instead of
  .85x: ten extra movemasks and spreading masks cost more than the 13 events per 1,000 tokens they save.
- **Flags instead of frames** in the grammar ("inside the middle of a conditional", "behind `as`"): 3,594 states and more than 255 raw roles; frames that end in
  front of a token give 2,072.
- **A leaner test for contextual words** (fewer instructions per word): no change in time.
- **Keeping the state in a register** instead of a stack by depth: rejected without building it, `vpa` had measured 6.2 against 5.5 cycles per token.
- **A test that would have been wrong**: my last rule for `-1[]` also refused `T extends -1 ? a : b`. The mutation tests and 40,000 generated programs did not show it at once,
  two files of the corpus did. All kinds of tests are needed.
- **A slip that only the timing showed**: `|` instead of `||` made the test behind a type list walk back over all earlier lists. Every tree stayed right, but the pass went from 2.7 to 11.9 cycles
  per token on dts. A correctness suite alone is not enough either.

## 10. Problems found in the lexer and in shared material

1. The task says that the lexer "emits type argument brackets". It does not: `<` and `>` of type lists have the kinds of the operators, only `>>` is split.
   The parser has to decide (section 4).
2. **Lexer bug** (`crates/oxc_lexer/src/pipeline/disambiguate/context/anchor.rs`, `anchor_of`, branch for `const`): a `const` type parameter at the start of
   a line is taken for a `const` declaration, so a later `>>` that closes two lists stays one token.
   `function f<\n  const Id,\n  RM = A<B<C>>\n>(id: Id) { return 1 }`. Three of 34,561 files, all in effect-4.2.2
   (`src/reactivity/AtomRpc.ts` line 159, `src/cli/Prompt.ts` line 822, `src/ui/Component.ts` line 7411).
3. Lexer and oxc_parser disagree on `tasks/coverage/misc/pass/jsx-await-yield-extends-attribute.tsx` (`<await extends disabled />`).
4. The lab's test for modules (`is_module`) misses some (three.module.min.js, ktx-parse.module.js).
5. v3 differs from oxc on 49 of the 4,529 files of src_js: decorators, `static for = ..` and `static null = ..`, a member named `await` behind `}`,
   `import * as x from "y"` + new line + `(`, `break` + new line + `--x`, `if (x) yield` + new line + a declaration. rd refuses 39 of these files: they contain `using` or `accessor`, which are not in ES2025.
6. `rd` and `rdt` read links from the output buffer; behind an error these can be left over from the file before, so that the verdict can depend on it (found by
   `threadts`). My `rdt` could loop for ever on `++ { a b }` because of this (fixed here in `rdt_types.rs`, function `cast`).
7. `mask()` of the lab's simd.rs is turned into scalar code by LLVM if its result crosses a branch; `bits()` in my copy uses inline assembly.
   `instr.sh` counts the construction of tables at start-up as if it were parsing.
8. The brief's "v3 is 1.76x" holds for files of about 3,600 tokens. On files of 591 tokens (src_js) it is 1.48-1.57x, and `pda` falls from 2.6x to 1.78x.
9. The brief did not say that the coordinator was building a TypeScript automaton (`lab-ts`) at the same time; its note in `LEAD_FINDINGS.md` reached me when mine was
   finished. So there are two, built independently. They can check each other, and section 6 compares them.
10. `rdt` (and with it everything that is checked against it) accepts `a > b as c - d`. oxc_parser refuses it on purpose: an assertion has to be erasable
    without changing how the operators around it bind (TypeScript issue 63527, `parse_binary_expression_rest`). It also accepts `for (using x of y)` without checks etc.;
    see 5.4 for what my parsers accept against oxc.

## 11. What is not proven

- **Zen 3.** All kernels are AVX2, but everything was measured on this Xeon only. The automaton lives on instruction-level parallelism over up to 8 streams, and 99% of its
  steps need 58 KB of table; with 32 KB of L1D instead of 48 this may cost more. This is the first thing to measure on the owner's machine.
- **The rest of the validation** (5.4) is missing, and its price is unknown. `rdt`, the baseline, lacks part of it as well.
- **The slow path was not timed.** Files that `ta` refuses are left out of all runs (1 of 4,547, 0 of 1,254, 0 of 2,986). With real errors in the input the cost would be the
  automaton up to the error plus recursive descent.
- **Batches**: putting the tapes together is not in the timing (the lexer would have to write them that way).
- **An AST** has not been built from these roles. Compared with JavaScript there are about 60 more roles; `NORM` maps the raw ones to them.
- `rat` and v6m are snapshots of other agents' work of 17:32 and 18:21 UTC; they may be faster by now.
- The files are npm packages. Application code without published sources may look different (more JSX, fewer declarations).
- oxc_parser is the oracle: where it is wrong (some shapes that TypeScript itself refuses), my parsers follow it or refuse.

## 12. How to reproduce

```
cd $S/swarm/tsx
H=$S/tools/heavy
scripts/fetch.sh; scripts/select.py                          # only to make the corpus again (npm pack, nothing is executed)
$H cargo build --release; (cd oracle; $H cargo build --release --offline)
scripts/checkp.sh ta "src tsx dts"                           # against oxc's AST; also: vt, rdt, rdtl
scripts/heldout.sh npm/x held/final ta                       # all 34,561 files
MODE=ts|tsx|dts WALK=1 $H oracle/target/release/mutate <seconds> <seed>
scripts/words_test.py > t/words.bin; FROM=t/words.bin $H oracle/target/release/mutate 0 0      # every keyword in every place of a name
scripts/types_test.py 4 40000 > t/types.bin; FROM=t/types.bin $H oracle/target/release/mutate 0 0   # every type in every place, and nests
scripts/final.sh                                             # all of that
scripts/gram.sh <seed> <seconds>                             # the attack agent's program generator, all languages and sizes
MODE=ts FROM=t/attack_ts.bin $H oracle/target/release/mutate 0 0                               # its known cases; t/attack_{tsx,dts}.bin as well
P=$S/tools/perf
TAG=tsx EXT=ts ONLY=rdt,vt,ta PASSES=ta ROUNDS=9 $P target/release/project corpus/src
TAG=tsx EXT=ts ONLY=rdt,ta BATCH=16384 PASSES=1 ROUNDS=5 $P target/release/batch corpus/src
TAG=tsx EXT=ts ONLY=rdt,rat,v6m,ta ROUNDS=9 $P both/target/release/both corpus/src    # build with (cd both; $H cargo build --release --offline)
$H target/release/tagram                                     # size of the grammar's automaton
EXT=ts $H target/release/lines corpus/src                    # how much of its table is touched
scripts/time_all.sh; scripts/time_last.sh t/time12            # all timings of this report (OUT=t/time11 for the first)
scripts/assemble_report.py REPORT.md                         # this file from t/report_draft.md, t/sec_*.md and the results in t/
```
`EXT=ts` makes the tools take .ts, .tsx, .mts and .cts files. `corpus/` is used by other agents, so do not delete it.
The final sources are also in `attic/ta10/`, those from before the independent tests in `attic/ta9/`. `scripts/ta*.py`, `step_*.py`, `edit_tables.py` and `assemble.py` were one-off edits: do not run them again.
