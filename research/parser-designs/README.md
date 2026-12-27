# Is there a parser design that beats recursive descent?

Research on the token tape of `oxc_lexer`. Written, measured and checked by AI agents (Claude Code). No person has reviewed it yet.

**Yes for JavaScript: a table automaton that works on eight places of the file at once** (`automaton/`, `joined/`). Its parse stage takes 9.0 to 10.2 cycles per token. The fastest
recursive descent parser of the usual shape that I got to takes 16.1, so the automaton is 1.6 to 1.8 times as fast, and precedence costs it nothing extra.

Three things put this into proportion:

* **Recursive descent can get closer than expected.** Cut into small steps that jump to each other (`threaded-ts/`), it takes 12.1 cycles. The automaton leads that by only
  1.2 to 1.3 times on JavaScript. On TypeScript it loses, unless many files are put on one tape: then it is 1.04 times as fast on `.ts`, 1.10 on `.tsx` and 0.82 on `.d.ts`.
* **The tree brings more than the parser.** Everything here writes a flat tree of about five bytes per token. Even plain recursive descent needs only 21.2 cycles for that, where your
  notes have 31 to 40 for building `oxc_ast`. Whoever has to build `oxc_ast` from the flat tree loses the gain again.
* **The lexer is now the larger part.** On files that are seen once it takes 33 cycles per token. Lexer and parser together gain 1.14 to 1.18 times on JavaScript and 1.19 to
  1.24 on minified code.

By the budget in your `LEDGER.md` this would be 4.1 to 4.7 times `oxc_parser` on `pdf.mjs`, where your parser is at 2.2. That is [an estimate](#next-to-oxc_parser), not a measurement.

| parse stage alone, every file seen once: cycles per token | JavaScript | minified | TypeScript | TSX | `.d.ts` |
|---|---|---|---|---|---|
| recursive descent, token by token (`descent`, `descent-ts`) | 21.2 = 0.76x | 20.7 = 0.71x | 22.6 = 0.91x | 20.7 = 0.93x | 14.9 = 1.09x |
| **the reference:** the same on token classes made with SIMD, a loop per bracket (`descent-simd`, `descent-simd-ts`) | 16.1 = 1 | 14.7 = 1 | 20.5 = 1 | 19.0 = 1 | 16.0 = 1 |
| recursive descent in steps that jump to each other (`threaded-ts`) | 12.1 = 1.34x | 10.9 = 1.33x | **15.8 = 1.29x** | **15.6 = 1.22x** | **13.3 = 1.19x** |
| automaton, one table for all languages (`automaton`) | 10.2 = 1.58x | 9.0 = 1.60x | 18.4 = 1.12x | 18.2 = 1.06x | 21.8 = 0.73x |
| automaton for JavaScript only (`single`) | **9.0 = 1.80x** | **7.9 = 1.82x** | | | |
| *your lexer on the same files* | *32.6* | *19.3* | *33.4* | *35.1* | *41.9* |

3,869 JavaScript files with 10.2 million tokens, 51 minified ones with 6.3 million, 5,782 TypeScript files with 4.4 million, 1,248 of TSX and 6,301 `.d.ts`, all from npm packages. The trees
mean the same in every file. The numbers are medians over nine builds with the functions in different random orders. On 17,429 other files that were kept aside until the parsers were
finished, `automaton` is at 1.56x and `single` at 1.77x (JavaScript), on TypeScript `threaded-ts` at 1.30x and `automaton` at 1.06x.

## Next to oxc_parser

I did not time `oxc_parser`, as you asked, so this is arithmetic. Your `LEDGER.md` has a budget for `pdf.mjs` on Zen 3: the lexer takes 19.4 cycles per token, a parse stage of 24
makes a parser 3.1 times as fast as `oxc_parser`, 32 makes it 2.6 and 40 makes it 2.2. All of this fits if `oxc_parser` takes 133 cycles per token. With my cycles for `pdf.mjs` in a loop:

| `pdf.mjs` | parse stage | lexer and parser against `oxc_parser` |
|---|---|---|
| your parser, today's AST (your notes) | 38 to 40 | 2.2 |
| `descent`, flat tree | 23.5 | 3.1 |
| `descent-simd` | 18.5 | 3.5 |
| `threaded-ts` | 13.4 | 4.1 |
| `automaton` | 8.7 | 4.7 |
| `single` | 9.0 | 4.7 |

So the 3x you asked for would already come with the flat tree and plain recursive descent. The designs beyond that would add up to half as much again.

**Four reasons for doubt.** Your ledger itself warns that the budget comes from sessions whose method was not validated. My cycles are from an Intel server core, and nobody has run this on
Zen 3: `llvm-mca` expects a step of the automaton to take 2.3 cycles there instead of 1.6. My `pdf.mjs` is another version than yours (112,442 tokens against 176,554). And your budget is
about building `oxc_ast`, mine about the flat tree. For `react-dom.production.min.js` I only have your "around 3.5 times" and the 35 cycles of its parse stage; there my stages take
26.7 (`descent`), 19.5, 12.4, 8.1 and 7.2 (`single`).

## What I would build

1. **The flat tree, written by conventional recursive descent on SIMD classes** (`descent/src/rs.rs`, for all languages `automaton/src/rst.rs`). The largest single step, on stable Rust, and
   still an ordinary parser. You need one in any case, for error messages and for what a table does not know.
2. **The same grammar as steps** (`threaded-ts/`). 1.3 times as fast on JavaScript and 1.3 on TypeScript, one parser for every language. The price is 9,000 lines instead of 4,200 and two unstable
   features of Rust; `threaded/` does the same for JavaScript on stable Rust, at 0.93 times that speed.
3. **For JavaScript the automaton in front of it** (`automaton/`, or `single` in `joined/` if JSX may take the slower way). Another 1.19 to 1.34 times for the parse stage, and with the lexer
   1.04 to 1.07. It pays for projects and bundles, not for single small files, see the next section.
4. **Then the lexer again.** It is three quarters of the time behind such a parser. `lexer-patches/` has five small patches that make it 8 to 16 % faster on code that is seen
   once, with the same output: more than step 3 brings.

## Where the automaton is not faster

It needs its tables in the cache, and small files give it no time to warm up. Speed against the reference:

| | `threaded-ts` | `automaton` | `single` |
|---|---|---|---|
| JavaScript files up to 2 KB (68 % of the files, 2 % of the tokens) | 1.20x | 0.77x | 0.91x |
| TypeScript files up to 2 KB (51 %, 8 %) | 1.15x | 0.72x | |
| `.d.ts` | 1.19x | 0.73x | |
| 4 MB of other memory used between two files, JavaScript up to 60 KB | 0.95x | 0.71x | 0.75x |
| the same, TypeScript | 0.96x | 0.75x | |
| the same with files put on common tapes of 32,768 tokens, JavaScript | 1.28x | 1.52x | 1.66x |
| a new process for one file of 6 KB | 0.60x | 0.22x | 0.23x |
| a new process for lodash (1,046 files, 116 tokens each) | 1.09x | 0.73x | 0.87x |
| a new process for antd (1,742 files, 1,190 tokens each) | 1.19x | 1.34x | 1.52x |

The last three rows include creating the parser, 321 µs for `automaton`. **Batches help**: the lexer can write several files on one tape. With tapes of 32,768 tokens and nothing in
between, `automaton` gets 1.75x on JavaScript and 1.35x on TypeScript (`threaded-ts` 1.36x and 1.30x), and on JavaScript files up to 6 KB 2.00x instead of 0.96x.

**Files with a syntax error** take `automaton` 28 to 35 cycles per token where `descent-simd` takes 9 to 12: once the automaton has given up, recursive descent starts again at the beginning.

## How the automaton works

1. **Depth.** The kind of a token says whether it opens a bracket, closes one, or does neither. A running sum gives the depth of every token, 32 at a time, before anything is
   parsed. `? :`, `case :` and the `< >` of types count as brackets, too. Where the kind is not enough (does this `:` belong to a key, a label or a conditional?), neighbours and
   line breaks decide first.
2. **State.** What a token means depends on what stands in front of it in the innermost open bracket, and on what that bracket is. So the parser needs one small number per open
   bracket, kept in an array at the bracket's depth. An opener writes one level deeper, a closer makes the level below count again. There is no push, no pop and no branch.
3. **Step.** `table[state][class]` gives the token's role, its level and the next state. Each step has to wait for the one before it. But since the depths are known everywhere, parsing
   can start anywhere: eight places take turns, and nobody waits. The state at each starting point is computed from the tokens in front of it. (`single` and `joined` guess in one case, a comma that
   could belong to a `let`. The end of the stream in front shows whether that was right; if not, the stream runs again. It never had to in 101 million tokens.)
4. **Ends.** With `16 * depth + level` as a key, whatever a token opens (a right operand, a statement, a bracket) ends at the first token behind it whose key is low enough. Comparing
   every key with the twelve behind it finds nearly all of these, 32 tokens at once. **Precedence costs nothing beyond that.** It is the idea of your SIMD precedence, applied to
   everything that has an end.
5. **Second looks.** Some rules are no matter of the state: `[a, b] = c` needs a pattern on the left, `await` an async function around it. The table marks such tokens, one in 180 on
   JavaScript and one in 53 on TypeScript, and they are checked in the finished tree.

What it refuses is read again by recursive descent, which counts in all numbers here. In real files that is rare: 19 of the 58,194 files kept aside.

| places at once | 1 | 2 | 4 | 8 |
|---|---|---|---|---|
| `automaton`, JavaScript, against the reference | 1.23x | 1.37x | 1.56x | 1.59x |

The table is generated from a readable grammar (`automaton/src/vpa/grammar.txt`): regular expressions over tokens, with brackets as the only recursion. Written down naively,
TypeScript needs 62,098 states; as it stands there are 6,291. Real code uses 1,420 of them, and 3,855 have a row in the table. After a change of the grammar run `tools/renumber.sh`,
and change the same rule in `rdt.rs`; the build stops if the numbers of the states no longer fit.

`joined` reads an operand and the punctuation behind it in one step, 0.63 steps per token. It is no faster than `single` (1.78x) unless the lexer numbers its token kinds the way the table
wants them, which would save it 0.8 cycles.

## Why recursive descent is slow

It asks "what comes next?" and jumps to the answer. On real code the processor guesses that jump wrong every four to five tokens, at 22 to 28 cycles each: 5 to 7 of the 20 cycles of
`descent`. Another 7 or so are the 40 to 48 instructions that it needs per token.

The wrong guesses are no flaw of the code, they are the surprise in the program: given everything a parser knows at that point, the kind of the next token still holds 1.8 bits. No
order of the branches removes that, and a wrong guess cannot be hidden behind other work. **A table pays with latency instead, and latency can be hidden** by working on another
part of the file meanwhile. That needs the depths first.

This is also why a faster precedence algorithm inside of recursive descent brought you nothing: the tokens it handles still have to be recognised, one hard to predict branch each.

The threaded parser guesses wrong just as often as `descent`. Its gain has other sources: a SIMD pass that prepares the class of every token and lets the parser skip tokens that decide nothing
(57 %; `descent-simd` has the first half of this), one small function per step with everything it needs in registers (35 %), the next step prepared early (6 %). That each
step has a jump of its own, the usual explanation, is worth 1 to 2 %.

### Next to the pipeline in your notes

`LEDGER.md` ends with 26 cycles per token on `pdf.mjs` for "builder, keys and forward pass, before any node is written", and at about the speed of your parser once nodes are written. The automaton
answers the same questions in 6.4 (both in a loop; mine on the Xeon and on another version of the file, so only the proportions count):

| `pdf.mjs`, cycles per token | your pipeline | `automaton` |
|---|---|---|
| what is every token, and how tightly does it hold | 11.1: four speculative chains over a joint table | 5.1: `scan`, `cuts`, `run`, `split` |
| what belongs to what, where does it end | 14.8 for the forward pass; 10.3 for the kernel, 17 more to make a tree of that | 1.1: `ends`, `far` |
| the nodes | 10.5 to 16 | none, the lanes are the tree |

Your notes have the right parts: tables, lanes and SIMD precedence. Three things were missing. **Depths first:** then eight places can start without speculation, and the state of the outer brackets lies in an array
instead of being multiplied into the table (39.6 MB in your T1, 523 KB in its packed form, which is 4 % slower). **Ends instead of parents:** an end is a comparison with the next twelve keys, a parent needs a stack or a search.
**No nodes:** writing them would cost more than everything before it.

| what else was tried | what came of it, against `descent` |
|---|---|
| a skeleton of statements first, then their insides | 2.8 to 3.0 times as long as nothing is checked, no better than the automaton once it has to refuse bad programs |
| roles as bit planes, and/or/shift instead of a table | correct, 1.9 times with AVX2, 2.35 times with AVX-512 |
| stepping over whole windows of tokens found by hash | correct, but 1.45 times |
| LR parsers and other generated ones as published | none beats a good hand-written parser of a real language on one core, but for one claim of 1.2 times (Go, unequal conditions) |
| profile-guided optimisation | `descent` gains 8 to 14 %, `descent-simd` 4 to 8 %, the threaded parser nothing; not used for the numbers above |

`reports/theory.md` has the information theory, the cost of every kind of dependency, and the literature.

## The tree

`automaton` and `single` write one byte per token in each of four lanes. Recursive descent writes the role and a link of four bytes to the end, `joined` five bytes per step in an
order of its own.

| lane | says |
|---|---|
| `role` | what the token is: `BIN`, `CALL`, `ARROW`, `KEY`, .. (`roles.rs` explains all of them) |
| `depth` | the number of open brackets behind it |
| `key` | 16 × the depth in front of it + its level: how tightly it holds to what is in front of it. Only compared with near keys, so one byte is enough |
| `span` | the distance to the end of what it opens; 0 means "far". For brackets those ends are in a list, for the other 2.8 % of the tokens a reader searches them |

A node is its anchor token: `a + b` is the token `+`, its right side is `[i + 1, end(i))`, its left side is what stands in front of it. That is 13 bytes per token with the lexer's
own 9, against 38 for `oxc_ast`. **`automaton/examples/functions.rs`** goes from a file to its tree and lists all functions with their parameters; `automaton/src/read.rs` answers the usual
questions.

| consumer, cycles per token right after parsing | `oxc_ast` | this tree |
|---|---|---|
| five lint rules in one pass | 14.1 to 21.7 | 4.2 |
| complete visit by node type | 25.0 | 7.9 |
| scope analysis | 44.8 | 27.4 |
| printing | 31.5 | 17.6 |
| visit in tree order with enter and leave | 25.0 | 36.2 |
| typed views of every node | 25.0 | 69.2 |
| building today's `oxc_ast` from it | - | 42 to 63 |

These consumers were written for a forerunner of `automaton` with the same lanes and give the same results on today's; they are described in `reports/consume.md` and not in this folder. The last line is why
there is no shortcut: your parser builds `oxc_ast` directly for 31 to 40. Building only the statements that a tool asks for pays as long as these are less than about 60 % of the code.

**A consumer takes back some of the gain.** Recursive descent writes the end of every node, the automaton leaves the far ones to be searched. Parser and scope analysis together take 38.2
cycles with `descent-simd` and 31.8 with `automaton` (1.20 times; 1.26 on minified code), 32.5 with `joined`, 42.6 with `descent`. Making all the links that recursive descent writes from the automaton's
tree would cost 9.9 cycles, more than it saved.

## Correctness

| check | extent | result |
|---|---|---|
| every real file against `oxc_parser` | 138,363 files from npm (111,862 different ones), 236 million tokens. 58,194 files were kept aside until the end | recursive descent and the automaton build the tree of `oxc_parser` in every file they accept. They refuse eight valid ones: three because of bugs in the lexer, five for their depth |
| the same files, all designs against each other | | the same trees |
| every sequence of up to six or seven words from each of about a hundred small vocabularies, in 50 to 67 places | 4.5 billion programs, 13 million of them valid | the same verdict and the same tree in all designs that know the language |
| programs from the grammar, one for every step of the table, every construct in every other, real code put together anew | 189 to 677 million programs for each design | the same |
| damaged pieces of real files | 22 to 446 million for each design | none accepts what recursive descent refuses, no other tree |
| leftovers in memory | 561,000 programs, with the output zeroed and with random bytes in it; 697,000 programs, each behind many others in the same memory | no difference |
| `test262-parser-tests` | the 1,981 valid programs | accepted |
| AddressSanitizer | 365 million damaged pieces of real files over all designs, generated programs, cut files | no complaint |
| growing programs | 205 constructs in themselves, 19 million random ones | the automatons take linear time, recursive descent up to cubic time in some nests of types (see the limits) |
| two fresh agents, told to break the parsers | 298.6 million programs and 22,766 real files for JavaScript, about 630 million programs for TypeScript, tapes that end at protected pages | everything they found is fixed or listed below |

What "refuses" means: all parsers here refuse the same programs. They do not report everything that `oxc_parser` does, see below.

**Limits**

* **x86-64 with AVX2 and BMI2.** Your lexer also has NEON, WebAssembly and scalar versions; of the parsers only `threaded/` has (SSE4.1, NEON and one without SIMD).
* **Nesting and size.** `automaton` refuses more than 200 open brackets (a conditional up to its `:`, a JSX element and `${` count, too), more than eight million tokens, and more than seven types without brackets of their own that end in front of
  the same token (`infer a extends infer b extends ..`). This holds for its fallback as well, since depth and distance have one byte. It concerns 5 of the real files, the asm.js builds of
  sql.js, 304 levels deep. `rdt::parse` reads all of this; it writes links instead of depths. `joined` and `single` go to 120 levels, and
  `threaded` has the limit of eight million tokens, too.
* **Several files on one tape** have no fallback: if the automaton refuses the tape, the files have to be parsed one by one. It also refuses a few programs there that it accepts
  alone, for example a later TypeScript file that begins with a line break and `a ? (a) : b`.
* **What the automaton leaves to recursive descent**: second looks beyond a fixed amount of work per token (`single` and `joined` do so, too), and rare constructs, marked `fb` in `generator/cases.txt`
  (`import defer`, decorators in front of a class expression, `<` right behind `as number`, ..). That fallback may use 1 MB of stack and refuses what needs more, for example 10,000 labels in a row or 16,000 nested
  `if (a) b; else`; `rdt::parse` has no such limit.
* **Stack and time.** Recursive descent overflows a stack of 8 MB at 15,000 to 130,000 nested constructs, threaded recursive descent at 27,500 at the earliest. For TypeScript it takes quadratic time for some deeply nested constructs, since it reads them on trial: type
  arguments that turn out to be comparisons (`a<a<a<..`), `([` and `({a:` in types, and parentheses in the middle of a conditional that begin like parameters (`a ? (b, ..) : c`). 1,600 levels of `a<` take 11 ms. Three
  such constructs around each other can take cubic time if the program is not finished: 200 times `({[<a extends `, 1,200 tokens, take 5 to 6 ms, and 400 times take 32 to 36. In plain JavaScript that is not a
  module, the parsers for all languages need quadratic time for async arrow functions in the defaults of each other: 3.4 ms for 1,280 levels.
* **Endless chains cost a reader quadratic time.** It searches far ends one by one, and in `if (a) b; else if (a) b; else ..` every one of them is the end of the chain: all ends take 4 ms with 640 links and
  65 ms with 2,560 (`joined` 14 and 231), while the parse takes 0.01 and 0.05 ms. A pass that stores the far ends once makes this linear. It costs 2.8 cycles per token (`reports/consume.md`) and brings
  real code nothing, so it is not in here.
* **Errors of the lexer.** Look at its list of errors before you parse. Some parsers go on over a token that it calls invalid, `automaton` takes `a; #` for a program.
* **Memory.** A parser reserves 32 to 40 MB of address space and touches what it uses. The tables are constants in the program: 4.2 MB for `automaton`, of which real code reads 1.5 MB, and 4.0 to 4.5 MB
  for `joined` and `single`.
* **Plain JavaScript only.** `descent`, `descent-simd`, `threaded`, `threaded-nightly`, `single` and `joined` do not know JSX, decorators, `using`, `accessor`, `import defer` and `import source`.
  The parsers for all languages do. None of the JavaScript files above needs them.

**What none of them reports although `oxc_parser` does.** Most of this are checks on a finished tree, which cost every design the same.

* JavaScript: `const` and `using` without a value, `using` right behind a `case`; `return` and `new.target` outside of functions, `import.meta` in a script; a name or a default exported twice, an import attribute
  given twice, `export { static }` without a `from`; keywords written with escapes, wrong escapes in a template without a tag; members that may not be called `constructor` or `prototype`; in JSX, hyphens behind a
  dot, escapes in names, the comma in `<a>{b, c}</a>`, and `<a/> < b` with its two elements side by side; `@a<b>(c) class d {}`, whose type arguments belong to TypeScript.
* TypeScript: order, repetition and combination of modifiers, and modifiers on parameters of ordinary functions; required parameters or tuple elements behind optional ones; `this` as a later parameter or as one of an
  arrow function or constructor; return types, type parameters and decorators of constructors; decorators of overloads and of parameters outside of classes; generators without a body, getters with a
  parameter in types; empty type parameter lists; `readonly` on other types than arrays; `const` as a type argument or an index (`a[const]`); a comma at the end of `import("a",)` in a type; `!` on a declaration with a
  value; values, bodies and statements in ambient contexts; bodies of abstract methods; types called `any` or `string`; a default import beside other names in `import type`, and `import type a = b.c`; in TSX,
  `async<a, b>(c)` without an arrow.
* And some more of this kind.

**What they refuse although `oxc_parser` accepts it.** V8 or TypeScript refuse nearly all of this, too: a function as the body of a loop, also behind a label; `class {}` as a statement; `for (var [a] = b in c)`,
`for (let a = 1 of c)`, `for (let a!: b of c)`; `await` in the parameters of an async arrow function; `a as b = c`, `a as b *= c` and `[a as b = c] = d`; type predicates (`asserts x`) outside of return types;
`export type` with the name in the next line; `export` inside of a block; the types of JSDoc (`?a`, `a!`) and keywords as types (`let a: in`). TypeScript accepts two of the things they refuse:
`a || b - c as d * e` and the like, and `export const { a };` in a `.d.ts` file.

## The lexer

* On code that is seen once it needs 33 to 37 cycles per token (JavaScript), 19 to 28 (minified), 33 to 41 (TypeScript) and 42 to 73 (`.d.ts`). In a
  loop over one file it takes 10 to 24 on most files and 34 to 42 on those with many comments (`react-dom.development.js`, `angular.js`); loops hide mispredicted branches and unread memory. `reports/coldlex.md` has the details.
* **Patches**, not applied: `lexer-patches/`. With `all.patch` JavaScript is lexed 1.11 to 1.16 times as fast, minified code 1.14 to 1.20, TypeScript 1.12 to 1.16, TSX 1.08 and `.d.ts` 1.14 to 1.16, with the same
  tokens for 17,251 files, and the crate's own tests pass. Files under 1 KB lose 2 to 5 % if they are lexed in a loop.
* **Bugs found on the way**: `generator/lexer-bugs.txt` lists 60 short valid programs that `oxc_lexer` takes apart wrongly, by cause. The likeliest to meet:
  `let a: b.number<c<d>>` keeps `>>` as one token, `class a { b<⏎const T extends c<d<e>>>() {} }` keeps `>>>`, and in TSX the type `of<b>` begins an element.
* `oxc_parser` itself panics on ``type a = import("b", { `\n` })``, a template with an escape in the place of `with` (`lexer/string.rs:477`), and reads `await` as a name in
  `abstract class a { [await (b)] }`.

## What is where

| folder | content |
|---|---|
| `automaton/` | the automaton for all languages: `engine.rs` (in chunks, use this one), `auto.rs` (pass by pass, easier to read), `scan.rs` (classes and depths), `vpa/` (grammar, generator, cuts), `looks.rs` (second looks), `read.rs` (the tree); recursive descent for all languages: `rdt.rs` (`descent-ts`, the fallback), `rst.rs` (`descent-simd-ts`) |
| `joined/` | the automatons for JavaScript only: `pda` (`single`), `jl` (`joined`: operand and punctuation in one step) |
| `threaded-ts/` | threaded recursive descent for all languages, with guaranteed tail calls (`become`, an unstable feature) |
| `threaded/` | the same idea for JavaScript on stable Rust |
| `descent/` | recursive descent for JavaScript: `rd.rs` (`descent`), `rs.rs` (`descent-simd`), `ra.rs` (`threaded-nightly`) |
| `bench/` | the benchmark of all of them |
| `generator/` | writes programs from the grammar and compares all parsers with each other and with `oxc_parser`; `cases.txt` has the short programs, `lexer-bugs.txt` the lexer's |
| `mutator/` | damages real files token by token and puts pieces of one file into another |
| `lexer-patches/` | patches for `crates/oxc_lexer`, not applied |
| `prototypes/` | the code of every other design that was tried, with what came of it: SIMD without a walk, bit planes, learned windows, steps from ordinary to tail-calling descent, `oxc_ast` built from the flat tree |
| `reports/` | the reports of the single investigations, with everything that failed; `check-*.md` are from five agents that were told to refute this page |
| `tools/` | input, locks, checks |

Nothing outside of this folder is touched, and nothing here belongs to oxc's workspace.

```bash
research/parser-designs/tools/fetch.sh /tmp/inputs
```

```bash
cd research/parser-designs/bench && RUSTC_BOOTSTRAP=1 cargo build --release --features unstable && ./target/release/bench --check /tmp/inputs/js
```

```bash
cd research/parser-designs/bench && ./target/release/bench --rounds 7 /tmp/inputs/js
```

`/tmp/inputs/ts` has the TypeScript files. `--join 32768` puts several files on one tape, `--cold` parses in new processes, `--between 4096` uses 4 MB of other memory between two files, and a single file
with `--rounds 200` gives the loop you usually measure. `.cargo/config.toml` sets the processor features; crates that are copied elsewhere need them, too, or they take ten times as long. Without `RUSTC_BOOTSTRAP=1` and `--features unstable` the benchmark has only the designs that stable Rust can build. `tools/check.sh 60 1 <files>` runs every
check for a minute each.

**On Windows** the commands work in Git Bash; in PowerShell set the variable first (`$env:RUSTC_BOOTSTRAP=1`). `tools/perf`, `tools/heavy` and `tools/check.sh` are for Linux, the
benchmark itself is not. I tried a Windows build (made with the GNU toolchain, run under wine): the same trees, and the same ratios as on Linux. For
Microsoft's toolchain everything compiles, but there was no linker here to finish it.

## How it was measured

* A virtual machine on a Xeon (Granite Rapids, about 4 GHz, 4 virtual cores), built for `x86-64-v3`. No hardware counters; instructions come from callgrind, mispredictions from a simulator.
* One benchmark at a time, behind a lock that all agents had to use, with a test of core and memory speed before and after (`tools/perf`). The lexer does the same work in every round, so its time shows how quiet the machine
  was: the quietest rounds of each design count.
* The last series ran on an afternoon when others used the memory of the host heavily: on JavaScript the lexer took 32.6 cycles per token, where it had taken 29.0 in the quiet hours before. In those, with nearly
  the same code and in one build, `automaton` was at 1.61x and `single` at 1.86x; on TypeScript `threaded-ts` was at 1.33x and `automaton` at 1.16x.
* All designs parse all files, one design after the other, starting with another one in each round. What counts is the ratio within the round. Everything that a design needs beyond the lexer's output is on its clock.
* Another agent repeated the tables with a timing program of its own, without seeing how these numbers came about, and got the same picture.

Traps, for whoever repeats this:

* **Small loops lie.** The branch predictor learns a small file by heart: files of 6 to 45 KB cost `descent` 12 to 15 cycles per token in a loop and 21 to 24 when they are seen once.
* **A busy neighbour costs the automatons more**, since they read more memory: in the loudest hour, with the lexer 30 % slower than usual, `automaton` was at 1.47x and `single` at 1.70x on JavaScript. Between single runs `automaton` moved from 1.54 to 1.59x. The layout of the binary moves everything by up to 5 %.
* **Large files weigh most.** Files over 600 KB are 0.4 % of the JavaScript files above and two thirds of their tokens.
* **Real files do not find the bugs.** 40,000 files and 60 million damaged ones showed no difference while there still were some 25 wrong trees in TypeScript. Programs written
  from the grammar, pieces of one program put into another, and agents told to break the parsers found them. The last ones, `a > <|a>(a)` accepted in TSX and `a<await>(b)` accepted in a module by
  `descent-simd-ts`, only showed when every short program was tried, by the billion.
* **Real files do not show slow cases either.** A program that repeats one stretch thousands of times does. Several second looks needed quadratic time and some types in recursive descent exponential time until an agent
  searched for such stretches. Repeating every real file 16 times, and single statements in them thousands of times, found three more.

`reports/` holds what the agents wrote at the time, about the code of that time. The bugs that `check-*.md` name are repaired or listed above. Where a number there differs from this page, this page is newer. `$S` in them is the directory the agents worked in, which is not kept; the parsers had
other names then (`rd` = `descent`, `rdt` = `descent-ts`, `rs` and `rst` = `descent-simd` and `descent-simd-ts`, `ra` = `threaded-nightly`, `tail` = `threaded`, `rat` = `threaded-ts`, `pda` = `single`,
`jk` and `jn` = `joined` and `joined-lazy`, `v5` and `v6` = `automaton`, `v3` and `v4` = its forerunners for JavaScript).
