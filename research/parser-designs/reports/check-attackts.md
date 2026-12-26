# attackts: breaking the TypeScript parsers

Parsers: descent-ts, threaded-ts, automaton, automaton-lazy. Judges: oxc_parser, TypeScript (its parser and its checker), the parsers
against each other. Everything here is in `$S/verify/attackts` (`A` below); the clone `repo` was not changed.

## How to repeat

* `A/scripts/build.sh` builds the harness `A/atk` (newest binary `A/bin/atk14`). `atk14 one ts 'text'` prints the verdicts and all trees,
  `verdict` one line each, `seq` parses texts in turn into an output that nobody clears. Languages `ts tsx dts js jsx`, with `!` as a script; `\n` is a line break.
* `A/scripts/final.sh` and `A/scripts/final2.sh` run every example below; what they printed is in `A/t/final1.txt` and `A/t/final2.txt`.
* `A/bin/bench` is the package's own benchmark (`bench/`, `--features unstable`). `A/scripts/time13.sh` shows findings 1 and 2 with it, `A/t/time13.txt`.
* `A/bin/grow2 deep` counts how often a parser looks at a token (a copy of both parsers with a counter), `A/bin/growtiny` the same with the feature `tiny`.
* The clone is commit f7fd3c0f. The build directory is deleted to save space, the binaries are in `A/bin` (`atkc` = the harness with an automaton that counts its searches, `atkfix` = with the changed line of finding 2a).
* All times come from `tools/perf` (TAG=verify-attackts), undisturbed runs only, best of several rounds; `A/t/time*.txt`.

## Findings, worst first

### 1. Exponential time, on valid programs too (README line 169: "none exponential")

`z=` + `<a>(b=a?(b):c=>` k times + `a` + `)=>c` k times + `;`, for k = 1: `z=<a>(b=a?(b):c=>a)=>c;`. All parsers here and oxc_parser accept it, with one tree.

| k | tokens | bytes | descent-ts | threaded-ts | automaton |
|---|---|---|---|---|---|
| 12 | 208 | 232 | 0.63 ms | 0.010 | 0.003 |
| 16 | 276 | 308 | 10.3 ms | 0.017 | 0.005 |
| 18 | 310 | 346 | 41.9 ms | 0.022 | 0.007 |
| 20 | 344 | 384 | 169.9 ms | 0.027 | 0.008 |

(`t/time3.txt`.) With `x=@a class{};` in front the automaton falls back and takes 175 ms at k = 20 (`t/time4.txt`). The package's benchmark agrees: 2,018,322 cycles per token
in descent-ts, 379 in threaded-ts. With types only: `<a>(b:{[a?(b):c=>` .. `]:a})=>c`, the same growth. In TSX, with `<a,>`, it is not exponential.

On programs that are refused, descent-ts, threaded-ts and the automaton's fallback: `z=` + `c<{[a<keyof{[` k times + `a;`, k = 18: 166 tokens, 238 bytes, 29.9 / 33.7 / 31.8 ms, four times
as much for every two levels. Only descent-ts and the fallback: `z=` + `(a):b=><a>(b=` k times + `a;`, k = 20: 244 tokens, 77.7 / 84.6 ms (`t/time1.txt`). For an editor that parses while
somebody types, refused programs count as well.

Cause: `failed` (`automaton/src/rdt.rs:404`; `threaded-ts/src/rat_rest.rs:35`) remembers a failed attempt only if the error is more than 16 tokens behind its start. It asks where the error
is, not how far the attempt has read. In `a?(b):c=>X` the arrow function counts only if a `:` follows; so `<a>(..)=>c` behind it is read whole, given up, and read again as a type assertion, which
fails after a few tokens. That error is the one that is compared with 16, nothing is kept, and every level doubles the work. In threaded-ts `try_targs` (`rat_types.rs:543-557`) and the
attempt at `infer a extends b` (`:254-257`) pass the error too, although `try_targs` has worked out `far` just before.
Proof: with the feature `tiny`, which keeps every failure, all three families are quadratic or better (k = 18 of the valid one: 17,676 looks at tokens instead of 44,300,550).
Why it was not found: the package's tests run with `tiny`, and `generator/src/bin/grow.rs` pumps one stretch around a middle of at most ten tokens; it does not put two different constructs into each other in turn.
How common: of all 30,195 chains of one or two constructs (out of 449) and all 94,200 of three (out of 91), as finished programs, 3,320 go over a limit of 1,500 looks per token at 56 levels.
38 of these are valid, all of them only in descent-ts. In TSX 312 of 30,195, none valid. (`scripts/queue14.sh`, `t/ov2.sum.txt`)

### 2. The automaton takes quadratic time for flat, valid, real code; the page says nothing of it

README line 182 says that second looks beyond a fixed amount of work per token go to recursive descent, and `spend` in `looks.rs` says what for ("Some programs would take the square of their
length"). Six searches do not count their work:

a) `looks.rs:173`: every `import` and `export` inside of `namespace {}`, `declare module "x" {}` or `declare global {}` walks back to the `{`, 32 tokens at a time (`a.enclosing(i)`; the other looks use
`self.enclosing(i)`, which remembers it). With the package's own benchmark, cycles per token (`t/time13.txt`):

| file | descent-ts | threaded-ts | automaton | the automaton without the wrapper around the same text |
|---|---|---|---|---|
| `types-vscode-1.150.0/vscode/index.d.ts` (784 such words, 23,809 tokens, in `unseen_ts`) | 16.9 | 16.0 | 34.9 | 15.4 |
| `aws-sdk@2.1692.0/clients/ec2.d.ts` (3,212, 108,866 tokens, from unpkg) | 7.9 | 9.0 | 82.7 | 14.6 |
| `declare namespace a {` + `export let b;` x 38,400 + `}` | 10.6 | 20.3 | 1,728 | |

My own cold timing (every file after 506,185 tokens of 676 other files, `t/time10.txt`) says the same: 8.68 ns per token against 4.53, and 20.0 against 3.38.
With this one call changed (`A/fix/automaton`): 4.10 and 3.68 (`t/time10fix.txt`), and no difference in 21,236,669 programs around namespaces.
How often: of 39,288 real `.d.ts` files 7 have more than one extra step per token, 3 more than two; of 11,187 `.ts` files none. So averages do not show it, single well known files do.
All 28 forms of `import` and `export` that I tried in such a body do it, and nothing else among 368 everyday lists of declarations, members, statements and elements (`t/usual.3.txt`).
`automaton-lazy` has three more: long lists `export { default as b, .. } from`, `{ "b" as c, .. }`, `{ default, .. }`.

b) `scan.rs:1279`, `behind_function`: every `a ? (b) : c => d` reads on, token by token, to the next `;` or `,` or to the end of the bracket around it. In code without semicolons that is the rest of the
file: `const f = a ? (b) : c => d` + line break, 300 times (3,600 tokens, 8 KB): automaton 902 cycles per token, descent-ts 17.0, threaded-ts 17.8 (`t/time20.txt`); `a ? (b) : c => d` + line break, 4,800 times
(43,200 tokens): 167 ms (`t/nested.b.3.txt`) against 0.24 (`t/nested.0.txt`). The blanks matter: `a?(b):c=>d` is refused at once and goes to recursive descent.

c) `looks.rs:63-70`, `cast`: from every `satisfies`, and from every `as` with an operator behind its type, back over the whole expression. `x=a` + `+b as c` x 4,800 + `;` (19,204 tokens, 33.6 KB):
automaton 39,984 cycles per token (192 ms), descent-ts 12.5 (`t/time13.txt`). `x = a satisfies b satisfies b ..`, 9,604 tokens: 62 ms against 0.04. Instructions in `cast` for 600 and 2,400 repeats: 76.9 and 1,227.7 million.

d) `scan.rs`, `ask`: `x=a?a?a?..b:c:c:c;` with 4,800 levels (19,204 tokens): 155 ms, and then it is refused (finding 6). descent-ts 0.044, threaded-ts 0.022 ms (`t/nested.3.txt`).

e) `looks.rs`, `simple_target`: `(a!!!..)=b`, `++a!!!..`, 9,600 times `!`: 20,191 cycles per token against 6.2 (`t/time17.txt`).

f) `auto.rs:726`, `typed`: members called `in` or `instanceof` at the start of a line, without semicolons, in interfaces and object types. `interface a{` + line break + `in:b`, 9,600 times: 292 cycles per token against 9.8.

Only a) costs real files anything. In a copy of the automaton with counters (`fix/count`, `bin/atkc loops`, `t/loops.txt`), over 52,664 files that it accepts (11,182 `.ts`, 2,202 `.tsx`, 39,280 `.d.ts`, 22.8 million tokens),
b) was called once, f) never, and c), d), e) take at most 0.16 steps per token in files of more than 500 tokens. b) to f) matter for input that somebody makes on purpose or generates.
Causes of b), c), e) confirmed with callgrind: the function's instructions grow 16 times for 4 times the length. Apart from these none of 43,582 random stretches without casts that can be repeated grows (20,582 in ts, 23,000 in `.d.ts`, 1,200 and 19,200 repeats),
nor of 23,000 in tsx (150 and 2,400 repeats), `t/big.ts.3.txt`, `t/big.dts.3.txt`, `t/flat.nc.tsx.3.txt`.

### 3. automaton and automaton-lazy accept what recursive descent refuses (README lines 165, 171)

`class a{const enum:b}`. descent-ts and threaded-ts refuse at token 4, oxc_parser says "A class member cannot have the 'const' keyword.", TypeScript's checker 1248.
The automaton: `CLASS_DECL 8, BIND, CLASS_BODY 7, MOD, KEY, ANNOT 7, TREF, CLOSE 2`. The same with `const enum?:b`, `static const enum:b`, `x=class{const enum:a}`. The package's `bench --check` says "accepts what descent-ts refuses 1".
Cause: `scan.rs:981-983` makes `const` in front of `enum` a modifier, and the second look that `grammar.txt:150` (`ENUM:KEY!`) asks for is apparently not reached when a `:` or a `?` follows.
It is the only one: 68.7 million damaged programs and all exhaustive walks found nothing else.

### 4. The verdict of descent-ts depends on the file before

`atk14 seq ts 'export import "s"' 'export import a=b' 'export import "s"'`: refused at token 1, accepted, **accepted**. The same with `declare import "s"`. threaded-ts and the automaton with its fallback always refuse, oxc_parser
says "Unexpected export.". Cause: `is_import_equals` (`rdt_types.rs:1071`) reads the roles at `p + 2` and `p + 3`, which this parse has not written yet. If the output comes cleared, it does not happen.
It is the only such place that 4.5 million programs with the output filled with every role in turn have found.

### 5. Wrong tree on a valid program: `await` with a bracket as first type argument

`async function f(){a<await[b]>(c)}`: here a call with type arguments, in oxc_parser and TypeScript two comparisons, `(a < await [b]) > (c)`. All parsers here agree with each other. Also `a<b,await[c]>(d)`, `new a<await[b]>(c)`.
Two more differ from oxc_parser on programs that are errors for TypeScript: `class x{#b;z(){a<b.#b>(c)}}` (here TARGS, oxc_parser comparisons) and `a as asserts as\nb` (here `(a as asserts) as b`, oxc_parser and TypeScript the predicate `asserts as`).

    token  a<await[b]>(c)        here         oxc_parser
      1    <                     TARGS 6      BIN 6
      2    await                 TREF         AWAIT 6
      3    [                     TINDEX 5     ARRAY 5
      6    >                     CLOSE 1      BIN 10
      7    (                     CALL 9       GROUP 9

### 6. A limit that the page does not name: conditionals count as brackets

`x=` + `a?` 201 times + `b` + `:c` 201 times + `;` (809 bytes, no bracket in it) is refused by the automaton and by its fallback; descent-ts, threaded-ts and oxc_parser accept it, and 3,000 levels as well (oxc_parser not asked there).
With 200 levels it passes. The same with `type x=` + `a extends b?` 201 times. Together with brackets the limit comes at half: `a?(a?(..b..):c):c`, `a?b=>c?..d..:e:f` and in TSX `<a>{<a>{..}</a>}</a>` are refused with 101 levels.
README lines 176-177 say "more than 200 open brackets" and "more than seven types without brackets of their own". `bench --check` on the file: "refuses more 1". (`t/depth.txt`, `t/depth2.txt`, `t/rep3/cond201`, `t/rep3/type201`)
Chains to the right, `a?b:c?d:e?..`, are fine with any length.

### 7. More than one family is quadratic for recursive descent, a flat list among them, and that list overflows the stack

README lines 184-185: "quadratic time for deeply nested type arguments that turn out to be comparisons (`a<a<a<..`)". A flat list of comparisons is enough, since `b,a<b,a<b..` is read as type arguments inside of each other (`t/time17.txt`):

| `x=[a<b,a<b,..,c];` | descent-ts | threaded-ts | automaton |
|---|---|---|---|
| 60 elements (246 tokens) | 351 cycles per token | 435 | 27 |
| 600 elements (2.4 KB) | 3,038 | 3,765 | 20 |
| 4,800 elements (19 KB) | 24,975 | 31,158 | 22 |

The same as arguments of a call, `f(a<b,a<b,..)`. And it needs stack for every element: in a thread with 8 MB descent-ts dies at 42,000 elements and threaded-ts at 44,000 (40,000 and 42,000 survive, `t/flatstack4.txt`), with 2 MB, which is what
a new thread gets in Rust, at 10,000 and 11,000 (8,000 and 10,000 survive), a file of 40 KB. oxc_parser reads 20,000 elements with 2 MB (`t/flatstack2.txt`, `t/flatstack3.txt`). The automaton reads 200,000.

All others are nested; all valid (`t/time1.txt`, `t/time2.txt`, `t/time17.txt`):

| program | levels | descent-ts | threaded-ts |
|---|---|---|---|
| `z=<a extends({[` .. `a` .. `]:a})=>b>(b)=>c;` | 50 / 100 / 200 (5.6 KB) | 0.27 / 1.81 / 13.4 ms, cubic | 0.41 / 2.53 / 16.7 ms |
| `x=a?(b):c=>a?(b):c=>..d;` | 2,400 (21.6 KB) | 25,920 cycles per token | 21,477 (automaton 8,598) |
| `x=a?(b=a?(b=..a..):c):c;` | 1,000 / 4,000 (32 KB) | 19.7 / 354.5 ms | linear, 0.049 ms |
| `x=a?async(a?async(..a..):b):b;` | 1,000 / 4,000 (44 KB) | 17.8 / 322.8 ms | 18.5 / 335.2 ms |
| `let x:([([a])]);` | 8,000 (32 KB) | 56.0 ms | 55.8 ms |

`reports/threadts.md:67` knows the first and the last kind. Nobody writes these by hand; they matter for hostile input, and the page gives the impression of a single case.

### 8. "What none of them reports" leaves out plain syntax errors

oxc_parser and TypeScript's own parser (not its checker) refuse these, all parsers here accept them: type assertions in TSX (`x=<1>a`, `x=<{}>a`, `x=<[a]>b`, `x=<(a)>b`, `x=<-1>a`), `class a{b!(){}}`, `a<b>.c`,
`type a=b extends [infer c?]?d:e`, `a as asserts as b`, `a as asserts in b`, `let [a]! =b`, `yield as a`, `let c:a[const]`, `a<const>(b)`, `class a<async extends b>{}`, `let x:{readonly get b():c}`, `let a:b.#c`,
`type a=typeof b.#c`, `let x:import("a",)`. oxc_parser alone: `@await class a{}`.
Checks that the page does not name: `(a,this)=>b`, `(this)=>b`, `function f(a,this){}`, `class a{constructor(a):b{}}`, a decorator on an overload or on a function's parameter, `class a{*b():c}`, `let x:{get b(c):d}`, `using a;`.
"and some more of this kind. Most are checks on a finished tree" does not cover the first group: these are other languages than TypeScript.
But the parsers here are equally strict among themselves, apart from 3 and 4.

### 9. "What they refuse although oxc_parser accepts it" is not complete

The only valid ones: `.d.ts` files with `export const {a};` or `export let [a];` (oxc_parser and TypeScript, checker included, say nothing; `declare const {a};` and `export const {a}:b;` are accepted here).
The others are errors for TypeScript: `let a:!b`, `a as b!`, `let a:?b` (JSDoc types), `let a:in`, `let a:keyof class`, `a as asserts b`, `type a=asserts b`, `a as b*=c`, `a as 1=b`, `export type` + line break + `a=b` (also `interface`, `namespace`,
`module`), `{export{}}`, `{export default a}`, `a:import"b"`, ``type a=`${b c}` ``.

### 10. Valid programs that the lexer takes apart wrongly and that `generator/lexer-bugs.txt` does not have

* `>=>` behind the return type of an arrow function in a conditional: `x=a?(b):c<d>=>e:f`, `x=a?():c<d>=>e:f`, `x=a?<g>(b):c<d>=>e:f`, `x=a?(b):c<d<e>>=>f:g`, `x=y?(a):a is b<c>=>d:e` (the list has only the one with `async`).
* `>=` and `>=>` with a blank or a line break in front: `let x:a<b >=c`, `class a{b:c<d >=e}`, `function f(a:b<c >=d){}`, `z=(b):a<c >=>d` (the list has only the type alias).
  Someone who breaks a long type argument list and closes it with `>= new Map()` meets it.
* `>>` behind a computed key with `>`, `>=`, `>>` or `<<`: `a<b<{[c>d]:e}>>(f)`. Accepted, but with the wrong tree: `BIN 3, REF, BIN 17, OBJECT ..` instead of `TARGS 13, TREF, TARGS 16, TOBJECT .. CLOSE, CALL 16`.

### 11. Stack

README line 184 says 35,000 to 130,000 levels in 8 MB. In my build (opt-level 3, 4 codegen units, a thread with 8 MB) fewer fit: threaded-ts `<a>(b=§)=>c` 14,910, `(a):b=>§` 24,450; descent-ts `()=>({a:§})` 15,927, `({a(){§}})` 16,461, `([a[§]]=b)` 17,012, `({a:b=§}=c)` 18,172,
`({...§})` 22,147. `reports/threadts.md` itself says 22,000 to 130,000. The automaton's fallback has a guard of 1 MB (`rdt.rs:302`) and refuses what needs more: chains of `await`, `yield`, `new` and `with(a)` pass with 9,000 levels, and somewhere between
9,000 and 40,000 they are refused. The page does not say so.

## What held

(no difference between descent-ts, threaded-ts, automaton, automaton-lazy and the fallbacks, unless a finding says so)

* All sequences of 3 words out of 75 in 84 places: ts, tsx and ts as scripts, 35,916,384 programs each; in 13 places of JSX 5,558,488 as tsx and as ts. All with oxc_parser as a judge.
* All sequences of 3 words out of 107, among them every keyword and contextual keyword, in 20 places in ts and 9 in tsx: 35,861,400 programs, 719,154 accepted.
* All sequences of 4 words out of 23 to 40 in 21 places (class, statement, type, expression, member, module, parameter): 33,436,761 programs.
* Guided walks (only what descent-ts can go on with, up to 9 or 12 words): 230,854,758 programs in the same kinds of places, ts and tsx, 2,393,730 accepted; before that 43 million with oxc_parser.
* 94 kinds of lists x 260 odd elements x lengths 1 to 40: 13.6 million programs; the same program moved through the chunks of the automaton: 10.6 million; names stretched: 6.4 million.
* Damaged pieces of real files: 68,693,729 programs, 8,028,643 accepted. Damaged at the level of bytes, also where the lexer complains: 71,573,366 texts. No panic, no hang.
* AddressSanitizer with buffers of the exact size, about 8.9 million programs, one round with fresh parsers for every program: no report. That it would report was shown with a deliberate read past the end.
* threaded-ts reserves 8 entries of stack per token and does not check it: at most 4.03 in 23.4 million programs made to be deep.
* What the output held before: 4,523,251 programs and 773,331 damaged ones, the output filled with every role in turn: only finding 4.
* Real files: 993 of `unseen_ts` against oxc_parser, all trees equal; `ec2.d.ts` and `vscode/index.d.ts` as well.
* Limits: 8,388,606 tokens are fine, 8,388,609 are refused by the automaton; descent-ts and threaded-ts build the same tree there and for 16,777,219. 78 kinds of chains without brackets with 9, 60, 300 and 3,000 levels: the automaton with its fallback refuses only
  `infer b extends`, as the page says.
* Time of flat code: 368 everyday lists, 304 with line breaks instead of semicolons, and 298 shapes aimed at every loop of the automaton, 16 times as long: descent-ts and threaded-ts grow only in the kinds of finding 7
  (the lists with line breaks were not measured with threaded-ts), the automaton only in those of finding 2. Of 7,932 and 7,298 random stretches in ts (300 and 4,800 repeats) those that grow in descent-ts and threaded-ts are chains of `<`.
* 29 kinds of chains without brackets that are closed in the opposite order (`a?a?b:c:c`, `do do a;while(b);while(b);`, `if..else`), up to 3,000 levels: descent-ts and threaded-ts accept all, the automaton with its fallback all but conditionals (finding 6).
* False alarms that I followed to the end: `.cts` read as a module, `a<b extends c ? d : e>(f)`, `z=a<|typeof a<{[..`, `<a<b extends c ? d : e>>f` in TSX.

## Not done

* Chains of three constructs out of all 449, chains of four; TSX and unfinished programs only in part.
* The stack test for all constructs (it stopped when its time was over); no figure for the package's own profile (one codegen unit).
* Several files on one tape. JavaScript files with threaded-ts apart from the walks. The 138,363 files of the page: I read 993 with oxc_parser and 50,475 with descent-ts alone.
* The speed claims, apart from the files in finding 2.
* TypeScript was asked for single programs, not for all of them; where oxc_parser and the parsers here are wrong together I would not see it.
