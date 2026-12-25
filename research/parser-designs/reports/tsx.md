# Does the skeleton survive TypeScript and JSX? (agent "tsx", work in progress)

## Setup
- Lab copy in this folder, synced with the lab of 06:08 (hashbang, late, ended fixes). `cmpall` on the copy: rd, rdl, v3 agree on all 3,954 files.
- Corpus (`corpus/`, made by `scripts/fetch.sh` + `scripts/select.py`, npm packages, never executed): 8,901 files.
  src 4,587 files / 3.71 M tokens (.ts sources), tsx 1,258 / 0.77 M (.tsx sources), dts 3,056 / 1.32 M (.d.ts).
- `oracle/` turns oxc_parser's AST into the tape a parser should write (role and link of every token).
  It explains every token of 8,900 of the 8,901 files (the last one is a lexer bug, below) and of 964 JavaScript files,
  where rd and v3 agree with oxc on all 5.56 M tokens. oxc is never timed.
- Tools: `EXT=ts oracle/target/release/oracle self|check|stats|angles <paths>`.

## Facts measured so far (per 1,000 tokens; src / tsx / dts)
See stats_src.txt, stats_tsx.txt, stats_dts.txt.
- tokens inside types 177 / 97 / 675; of these in a region of a value frame 43 / 19 / 99.
- annotations 32 / 15 / 93; type argument lists 10.6 / 6.8 / 32; `as` 1.9 / 1.1 / 0; conditional types 0.5 / 0.1 / 2.1.
- `<`: a token-level scan plus a follower rule (src/angles.rs) agrees with oxc on all 110,554 `<` of the corpus and on all
  `<` of 640 accepted adversarial fixtures.
- `?`: the next token tells optional marks from conditionals except for `name?(`: 0.018 / 0.014 / 0.16 per 1,000.
- `:`: closes a conditional exactly if one waits in its frame; exceptions (return types inside a conditional's middle): 8 in 5.8 M tokens.

## Lexer bug found
`function f<\n  const Id,\n  RM = A<B<C>>\n>(id: Id) { return 1 }`: a `const` type parameter at the start of a line is taken for the
start of a `const` declaration (context/anchor.rs), so `>>` stays one token. Seen in effect-4.2.2 src/reactivity/AtomRpc.ts line 159.

## rdt: recursive descent with TypeScript and JSX (baseline)
`scripts/mk_rdt.py` derives src/rdt.rs from rd.rs, src/rdt_types.rs has types, declarations and JSX. Same tree as oxc's AST (every role and
every link of every token) on src 4,586 of 4,587 files, tsx 1,258 of 1,258, dts 3,055 of 3,055 accepted files, and on 1,011 of the 1,018
adversarial fixtures the converter explains (13 refused, 0 differ). The one refused corpus file is the lexer bug.

## Design of the skeleton for TypeScript (vt), decided from the counts above
- `<`: src/angles.rs marks type lists before the scan; they are then ordinary brackets.
- `? :` cannot be decided in the scan any more (`) :` is a return type 5.9 times per 1,000 tokens). Depth counts real brackets only; a `?`
  finds its `:` in the opener loop (first `:` of the frame, 2.4 searches per 1,000 tokens) and raises the depth of the middle.
- A type annotation is a region of its frame with context TYPE. Its end is one search in the level lane.

## Baseline timings (accepted `perf` runs, `project`: each file parsed once per round; cycles per token of the parse stage)
| corpus | files / tokens | rdt | rdtl (lean) | lexer |
|---|---|---|---|---|
| corpus/src (EXT=ts, 9 rounds) | 4,546 / 3,709,666 | 21.95 | 21.66 (1.02x) | 33.0 |
| corpus/tsx | 1,254 / 768,955 | 19.89 | 19.15 (1.04x) | 35.6 |
| corpus/dts | 2,986 / 1,322,599 | 14.13 | 14.04 (1.00x) | 49.2 |
JavaScript corpus/x (5 rounds): rd 19.93, rdl 19.54, v3 11.28 (1.78x), rdt 19.93 (1.00x), rdtl 19.25: TypeScript support costs recursive descent
nothing on JavaScript.

## vt (src/vt.rs, src/vt_tables.rs): first complete version, 07:50
Checked against oxc's AST: roles of all tokens and the links the lean tape stores (DERIVE=0).
- src: same 4,586 of 4,587 files (3,709,862 tokens), 1 differs (the lexer bug), 0 refused.
- tsx: same 1,258 of 1,258 (768,983 tokens). dts: same 3,055 of 3,055 (1,322,853 tokens).
- oxc's own fixtures (crates, tasks, apps of the repository): 2,113 same, 8 differ, 9 refused; the 8 are `typeof super`, `await`/`yield` as names
  in scripts, HTML comments inside types, one lexer/parser disagreement.

## Held-out files (07:58)
All 34,561 TypeScript files of the 114 downloaded packages (25,660 of them never used while tuning) through vt, against oxc's AST:
first run 34,549 same, 8 differ, 2 refused (2 rejected by oxc). Of these 10, three are the lexer bug above (all in effect-4.2.2) and seven were
real gaps of the rules (`do` without braces and semicolons 2x, methods named `class`/`case` 3x, `as` on a new line in a mapped type 1x,
`keyof readonly` 1x). After fixing them: 34,556 same (19,291,965 tokens), 3 differ (the lexer bug), 0 refused.
The first number is the honest estimate for unseen files: about 1 file in 5,000 had a gap; the second is after tuning on them.

## vt on JavaScript (cmpall rd,vt)
vt refuses scripts by design (they go to v3). Modules: 1,779 same, 11 differ; the 11 are two gaps: `!` behind the head of `if`/`for` taken for a
non-null mark, and `const a = b ? "x" : "y", { c } = d`.

## First timings of vt: correct but slower than recursive descent
`TAG=tsx EXT=ts ONLY=rdt,rdtl,vt PASSES=vt ROUNDS=9 perf target/release/project corpus/<c>`; cycles per token of the parse stage.
| corpus | rdt | rdtl | vt | vt against rdt |
|---|---|---|---|---|
| src (host 1.08x slow) | 21.74 | 21.07 | 25.82 | 0.83x (0.79-0.89) |
| tsx | 19.96 | - | 24.63 | 0.81x (0.80-0.82) |
| dts (host 1.11x slow) | 14.18 | - | 34.14 | 0.41x (0.41-0.42) |
Passes on src: prepare 4.48, scan 2.41, brackets 1.56, ends 1.15, openers 9.47, roles 4.68, operators 1.34, marks 1.20, patches 0.70.
With a trained predictor (WARM=run) on src: rdt 12.77, vt 19.17; only files over 60 KB: rdt 19.75, vt 23.32.

## Second design of vt (current; to be merged into one text at the end)
Passes: prepare, angles, scan, brackets, claims (right to left: `?`, `extends`, words that take a colon or an end), regions (right to left: end of
every annotation), openers, roles, operators, marks, patches. Saved versions: attic/vt3* (first correct one), vt4*, vt5* (before the new roles
pass), vt6* (after it).
- Checks of vt6 against oxc (DERIVE=0): src same 4,586 of 4,587 (1 = lexer bug), tsx 1,258 of 1,258, dts 3,055 of 3,055, 0 refused.
- Timings, each a paired comparison inside one accepted run (`project`, each file parsed once per round):
| version | corpus | rdt | rdtl | vt | vt against rdt |
|---|---|---|---|---|---|
| vt3 (7 rounds) | src | 21.29 | 20.74 | 21.74 | 0.98x (0.94-1.00) |
| vt5 (5 rounds) | src | 21.41 | - | 21.88 | 0.98x (0.97-1.00) |
| vt5 WARM=run | src | 12.95 | - | 17.35 | 0.75x (0.74-0.77) |
| vt5 (7 rounds) | dts | 13.67 | - | 30.24 | 0.45x (0.44-0.47) |
| vt6 (7 rounds) | src | 20.11 | 20.13 | 18.02 | 1.12x (1.10-1.13) |
| vt6 | tsx | 20.17 | 19.68 | 18.38 | 1.11x (1.08-1.14) |
| vt6 | dts | 14.12 | 13.95 | 27.10 | 0.53x (0.49-0.56) |
| vt6 WARM=run (5 rounds) | src | 13.15 | 13.33 | 14.67 | 0.90x (0.88-0.92) |
- Passes of vt6 on src: prepare 3.07, angles 1.29, scan 1.89, brackets 1.34, claims 1.23, regions 2.10, openers 4.14, roles 2.18, operators 1.21,
  marks 0.56, patches 0.16. On dts: 5.80, 3.58, 2.06, 1.52, 2.90, 3.90, 5.27, 2.49, 1.10, 0.42, 0.28.
- What made vt6 faster: the role pass asks every question by a lookup whose codes were chosen for it (states, frames and roles renumbered so that
  each question is a rectangle of low times high nibble): 375 -> about 220 instructions per 32 tokens, 4.69 -> 2.18 cycles per token.
- What did not help: step B (fewer instructions in scalar loops, 55 -> 49 per token) brought no time, because branches that cannot be predicted
  ate the savings.
- The cost of small files against the cost of types: `oracle strip` deletes all type syntax from corpus/src by AST span (corpus/src_js, 4,529
  files that parse as JavaScript, 2.68 M tokens, 591 per file). Two accepted runs (7 rounds): rd 20.92, rdl 20.22, v3 14.15 = 1.48x
  (1.43-1.51); rd 21.63, v3 14.17 = 1.52x (1.48-1.53), rdt 21.92, vt 15.05 = 1.44x (1.36-1.45). So without any types v3's 1.78x of the JavaScript
  corpus is already down to 1.5x on files of this size, and vt pays about 6% for knowing TypeScript when there is none.
  The 1.03 M tokens that types add cost vt about 26 cycles each (18.02 x 3.71 M - 15.05 x 2.68 M) and recursive descent about 18.
- v3 differs from oxc on 49 of the 4,529 stripped files (49 = decorators, `static for =`, `import * as x from "y"` + new line + `(`, a member
  named `await` behind `}`, `break` + new line + `--x`).
- Step D1 (vt7: names that look like keywords settled in the vector loop): src 21.53 / 19.67 = 1.10x (1.09-1.12), dts 14.11 / 26.32 = 0.54x
  (0.51-0.54). prepare on dts 5.80 -> 5.07, nothing gained on src. Words left for the scalar loop 43.4 -> 16.7 per 1,000 tokens (dts 100 -> 42.6).
- Step D3 (vt8: optional marks and types of one token settled in the scan): src 21.57 / 18.83 = 1.15x (1.14-1.17), rdtl 21.13; dts 13.70 / 24.59 =
  0.55x (0.54-0.57). Passes on src: prepare 3.02, angles 1.31, scan 2.54, brackets 1.33, claims 1.14, regions 1.37, openers 4.19, roles 2.49,
  operators 1.28, marks 0.59, patches 0.14; on dts 4.93 3.18 2.65 1.32 2.14 2.56 4.90 2.58 1.06 0.40 0.24.
- Is it cold memory? WARM=mem (every file touched right before, predictor cold): 21.02 / 19.21 = 1.09x, the same as cold (1.09x in that 5-round
  comparison); WARM=run (parsed once right before) 12.81 / 15.67 = 0.83x. So the difference between warm and cold is the branch predictor, not memory.
- Simulated mispredictions (callgrind's predictor) per 1,000 tokens on src: rdt about 570, vt6 294: prepare 71, type lists 35, regions 34, openers 29,
  angles 22, claims 21, operators 16.5.

## Answers to (a), (b), (c): constructs, how often, and the rule (numbers per 1,000 tokens: src / tsx / dts)
"Neighbours" = the tokens next to it; "frame" = kind of the innermost bracket. Best possible lookup tables (learned on half of the packages, tested on
the other half) still get wrong per 1,000 tokens: neighbours only 55 / 49 / 31; plus frame 11.6 / 6.7 / 4.8; plus "inside a type" 10.4 / 4.9 / 4.2; two
neighbours on each side plus frame 1.70 / 1.55 / 2.01. So a finite window is never enough; a state that runs from left to right is needed as in JavaScript.
| construct | how often | can neighbours + frame tell? | rule that works |
|---|---|---|---|
| annotation behind `:` | 32.2 / 15.3 / 92.7 (60% are one token long) | the start yes: every `:` that no conditional, `case` or label takes; the end no | state goes on through the type; vt: search for the first token of its depth that ends a type |
| type lists `<..>` | 13 / 7.5 / 40 | no: `a < b > (c)` | token walk to the matching `>`, then what follows it; 0 wrong of 110,554 `<`. Slow walk instead of the vector rule 1.26 / - / 2.99 |
| `? :` against optional marks | conditionals 1.87 / 2.55 / 0, conditional types .52 / .10 / 2.1, marks 5.5 / 4.3 / 24 | mark if `: , ) ] } ; = >` follows; only `name?(` needs the frame: .018 / .014 / .162 | a conditional `?` takes the first free `:` of its frame, from the right |
| return type `) :` | 5.9 / - / 13.1 | no: `a ? (b) : c` | the `:` is one unless a `?` or `case` took it. Exceptions 8 in 5.8 M tokens |
| arrow function with return type | .69 | no | `(` whose `)` is followed by a free `:`, in front of an operand |
| `as`, `satisfies` | 2.12 / 1.27 / 0 | yes: operand before it, type start behind it, same line | ends like a type; binds like `<` |
| `<T>x` | .06 (none in .tsx) | yes: `<` of a list where an operand is expected and no `(..) =>` follows | |
| object types, interfaces | 1.78 / 1.60 / 6.3, 1.16 / .73 / 6.8 | yes, by the state before `{` | own frame |
| mapped types, index signatures | .14, .19 | yes: `[ name in`, `[ name :` | role of the outer `{` set afterwards |
| conditional types with `infer` | .52 / .10 / 2.1 | `?` as above; `infer U extends V ?` needs one search | |
| modifiers, `abstract`, `declare`, `type`, `interface`, `namespace`, `enum` | MOD 4.9 / .7 / 17.6; declarations 3 / 1.9 / 13 | yes: next one or two tokens (and no line break) | |
| functions and methods without a body | .35 / .03 / 10.6 | no `{` behind the type | state behind the type allows `;`, a line break or a body |
| decorators | .09 | yes, by state | |
| definite assignment `x!:`, `x!` | .09, .63 | yes: operand before it on the same line | |
| type predicates | .21 / .03 / .28 | yes: name + `is` | |
| `import type`, `import x = ..`, `export =`, `typeof import()` | 2.37 / 2.37 / 4.6, .002 | yes, next two tokens | |
| missing semicolon behind a type | in front of `[`, `(`, `<` | no: needs the line break | checked at these three only |
| JSX elements | 9.6 per 1,000 in .tsx | nest like brackets from `<` to the end of the closing tag | the lexer's kinds already tell them apart; attributes and children by state |
Slow path needed: none of these. Refused by vt in 5.8 M tokens: nothing (and `declare module "x" with {}`, `import source`, JSDoc types by design).


## The automaton (`ta`), first version

Built because the `vpa` agent's automaton is much faster than v3 on JavaScript and "TypeScript and JSX" was open there. Files:
`src/ta/` (grammar.txt, gen.rs, classes.rs, cut.rs, kernels.rs, auto.rs, words.rs, frames.rs, looks.rs, read.rs), parser `ta`.
One table step per token; the grammar (ES2025 + TypeScript + JSX, roles as in rdt) has 12,812 nodes, 2,856 states, 1,986 after
merging, 120 columns. What made it fit: whatever ends without a bracket of its own and is found by the pre-pass is a bracket
all the same ("ends in front of a token"): the type behind `as`, heads of functions and classes, return types of arrow
functions, the type between `extends` and `?`. Without that: 8,187 states; with return types and heads 2,445.

Correctness against oxc (DERIVE=0: all roles, links of the lean tape), third build:
src 4,586 of 4,587 same (3,709,862 tokens), 1 refused (lexer bug); tsx 1,258 of 1,258 (768,983); dts 3,055 of 3,055 (1,322,853).

Timing (project, 7 rounds, cycles per token of the parse stage; no validation, no fallback, all lanes the tree needs):
src rdt 20.87, rdtl 20.18, vt 18.27 (1.13x), ta 15.24 = 1.36x (1.31-1.42);
tsx rdt 21.14, rdtl 20.18, vt 18.44 (1.15x), ta 16.49 = 1.28x (1.24-1.34);
dts rdt 14.27, rdtl 13.98, vt 25.16 (.56x), ta 19.73 = .73x (.71-.74).
Passes on src: classes 2.39 words 1.10 angles 1.65 depth .79 frames 1.66 turns .79 cut 1.68 automaton 4.03 split 1.03 ends .78 far .97 looks .21;
dts: 2.56 2.90 3.93 .95 2.35 .60 1.20 4.63 .97 .91 .95 .29.

## The automaton, second version of its pre-pass (attic/ta2/), 12:50

`ends` of type lists found per `<` in a window of 32 tokens, contextual words by a table (group of the word x sort of the next token), arrow functions
in a loop of their own, `extends` found from its `?`. Same correctness (src 4,586 same + 1 refused, tsx 1,258, dts 3,055; 0 differ).
Timing (7 rounds, same setting as above): src rdt 21.42 / ta 14.26 = 1.49x (1.45-1.52); tsx 20.80 / 15.06 = 1.36x (1.34-1.44);
dts 14.22 / 17.07 = 0.84x (0.83-0.87).
Passes on src: classes 2.31 words 1.01 turns 1.01 angles 1.29 arrows .48 frames 1.19 cut 1.67 automaton 3.63 split 1.05 ends .76 far .95 looks .20;
tsx: 2.48 .87 .82 .90 .63 1.04 1.98 4.46 .89 .83 1.23 .20; dts: 2.51 2.06 .60 3.11 .68 1.42 1.17 4.13 .99 .90 .93 .27.
WARM=run (caches and predictor trained on the file; explains, is no result): src 12.79 / 11.36 = 1.13x, dts 9.35 / 13.94 = 0.67x.
Simulated mispredictions per 1,000 tokens: src 147 (before 203), dts 160. Instructions per token without `cut`: src 34, dts 36.

## Batches and lean line breaks (13:40)
- `src/bin/batch.rs`: many files in one tape (EOF between them, the automaton starts anew behind it); every file gets the same tree as alone
  (src, tsx, dts: 0 batches refused, 0 tokens differ). Timing on src, 5 rounds, same binary and run: rdt one by one 22.17; ta one by one 14.70 =
  1.50x; ta in batches of at most 16,384 tokens 11.60 = 1.91x (1.85-1.95); 8,192: 1.79x, 32,768: 1.83x, 65,536: 1.62x.
  Putting the tapes together is not in the numbers (a lexer that appends would do it).
- By file size on src, one by one: up to 2 KB 1.04x (24.94), 2-6 KB 1.26x, 6-20 KB 1.54x, above 1.71x (12.73).
- `turns` with a loop for the common case (gap of nothing or one blank): 1.01 -> 0.46 on src. Whole: src 20.80 / 14.04 = 1.50x (1.44-1.51),
  tsx 20.59 / 14.63 = 1.40x (1.38-1.43).

## Third version of the pre-pass (attic/ta5/), 15:00
- Tried and dropped (attic/ta4/): type lists by carry arithmetic on 64-bit masks (three nesting levels per word, the rest one by one). src 1.40x instead
  of 1.50x, dts 0.87x instead of 0.85x: ten movemasks and the expansion of masks cost more than the 13 events per 1,000 tokens they save on src.
- Kept: the depth of all type lists is raised in one vector pass instead of list by list. Loads that overlap a store which is still under way have to
  wait for it; that alone cost 1.3 cycles per token on dts.
- src 21.37 / 14.11 = 1.51x (1.47-1.52), dts 14.38 / 15.57 = 0.92x (0.90-0.94), 9 rounds. Same correctness, 0 differ.
- In batches of 16,384 tokens (5 rounds; same binary and run as the one-by-one numbers): src rdt 21.24, ta 14.12 = 1.51x, batches 10.82 = 1.96x (1.91-1.99);
  tsx 20.15, 14.09 = 1.41x, 9.65 = 2.09x (1.95-2.14); dts 14.68, 16.22 = 0.89x, 12.37 = 1.17x (1.14-1.20).
- Simulated mispredictions on dts 160 -> 128 per 1,000 tokens; most of what is left are the ends of loops, about 15 per pass sequence, i.e. per file.
