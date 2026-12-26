# Parsers faster than recursive descent

> **Interim state.** The code in this folder is newer than this page: five more agents have checked it since, and what they found is fixed. The final measurements
> are running, the page will be replaced together with them.

Research on one question: is there a design that beats a recursive descent parser on the token tape of `oxc_lexer`?

**Yes, two of them.**

* **A table automaton that works on eight places of the file at once** (`automaton/`, `joined/`). On JavaScript it is 2.1 to 2.8 times as fast as the
  best conventional recursive descent parser I could write, on minified code 2.2 to 2.9 times.
* **Recursive descent cut into steps that end in tail calls** (`threaded/`, `threaded-ts/`). It gains less on JavaScript, 1.7 to 1.9 times, but it is
  the faster of the two on TypeScript, 1.46 times.

Both need another AST: flat arrays with four bytes per token instead of nodes with addresses. Whoever has to build today's `oxc_ast` from them
loses the gain again (measured, see [The tree](#the-tree)).

*Preliminary numbers, the final series is still to be measured.*

Core cycles per token, and how many times as fast as the first row:

| parse stage alone, every file seen once | JavaScript | minified | TypeScript | TSX | `.d.ts` |
|---|---|---|---|---|---|
| recursive descent (`descent`, `descent-ts`) | 21.3 | 21.2 | 22.9 | 20.3 | 14.6 |
| the same in steps with tail calls (`threaded-ts`) | 12.2 = 1.75x | 11.2 = 1.85x | **15.7 = 1.46x** | **15.2 = 1.33x** | **12.9 = 1.15x** |
| automaton, one table for all languages (`automaton`) | 10.4 = 2.07x | 9.7 = 2.19x | 17.8 = 1.29x | 17.2 = 1.18x | 20.8 = 0.70x |
| automaton for JavaScript only (`joined`) | **8.5 = 2.51x** | **8.2 = 2.63x** | | | |
| the same, distant ends left to the reader (`joined-lazy`) | 7.3 = 2.83x | 7.3 = 2.93x | | | |
| *your lexer on the same files* | *31.3* | *19.8* | *32.7* | *35.6* | *41.0* |

3,869 JavaScript files with 10.2 million tokens, 51 minified ones with 6.3 million, 5,782 TypeScript files with 4.4 million, 1,248 of TSX
and 6,301 `.d.ts`, all from npm packages. All parsers write the same tree for every one of them. The numbers are medians over five builds with
the functions in different random orders; ratios move by about 5 % between such builds.

Another 58,194 files from other packages were kept aside until the parsers were finished. They give the same picture: on JavaScript `automaton` 1.99x,
`joined` 2.49x, `joined-lazy` 2.88x, `threaded-ts` 1.78x; on TypeScript `threaded-ts` 1.48x and `automaton` 1.27x.

**With the lexer included, much less is left**, because the parser no longer takes most of the time: 1.26 to 1.36 times on JavaScript that is seen once,
1.39 to 1.51 on minified code, 1.15 on TypeScript. See [The lexer](#the-lexer).

## Next to oxc_parser

I did not time `oxc_parser`, as you asked, so this is arithmetic. Your `LEDGER.md` has a budget for `pdf.mjs` on Zen 3: the lexer takes 19.4 cycles per token, a parse stage of 24
cycles makes a parser 3.1 times as fast as `oxc_parser`, 32 makes it 2.6 and 40 makes it 2.2. All of this fits if `oxc_parser` takes 133 cycles per token. With my cycles for
`pdf.mjs`, also in a loop:

| `pdf.mjs` | cycles per token in the parse stage | times recursive descent | lexer and parser together against `oxc_parser` |
|---|---|---|---|
| your parser, today's AST (your notes) | 38 to 40 | | 2.2 |
| `descent`, flat tree | 23.7 | 1 | 3.1 |
| `threaded-ts` | 13.2 | 1.8 | 4.1 |
| `automaton` | 8.8 | 2.6 | 4.7 |
| **`joined`** | **7.9** | **3.0** | **4.9** |
| `joined-lazy` | 7.0 | 3.4 | 5.0 |

So by this estimate the flat tree alone gets to the 3x you asked for, even with plain recursive descent, the threaded parser to about 4x, and the automaton beyond that. On `vue.global.js`,
`react-dom.development.js` and `angular.js` the parse stages take less (`automaton` 8 cycles, `joined` 7), but there I have no number for `oxc_parser`.

For `react-dom.production.min.js` I only have your "around 3.5 times" and the 35 cycles of its parse stage. With the 10.9 cycles that the lexer takes here, `oxc_parser` would need
161. My parse stages take 25.5 cycles (`descent`), 12.4 (`threaded-ts`), 8.1 (`automaton`) and 6.8 (`joined`), which would be 4.4, 6.9, 8.5 and 9.1 times. This is
rougher than the table.

**All of this is an estimate.** My cycles are from an Intel server core, and nobody has run any of it on Zen 3 yet. What speaks for it: the code uses nothing beyond AVX2 and BMI2, and
`llvm-mca` expects about the same cycles per step there. What speaks against it: the caches are smaller. In a simulation the automaton gets 0.03 more reads per token from the
third level there than here, recursive descent 0.01. That is at most 1.4 against 0.4 cycles.

## What I would build

1. **The flat tree, written by plain recursive descent** (`descent/`, `automaton/src/rdt.rs`). It is the largest single step, from your 31 to 40 cycles to 21 to 25. You need this
   parser in any case: as the reference, for error messages, and for what the table does not know.
2. **The same parser cut into steps** (`threaded-ts/`). One parser for every language, the fastest for TypeScript, and it still reads like a parser. It needs two unstable
   features of Rust; `threaded/` shows for JavaScript that stable Rust gets 97 % of the speed. If you want one design with little machinery, stop here.
3. **For JavaScript the automaton in front of it** (`joined/`, or `automaton/` if JSX has to go through it as well). What it refuses goes to step 2. Of the 58,194 files that it had
   never seen, 19 needed that (`joined`: 6 of 18,846): `new.target` behind `&&`, `new new a`, variables called `type` or `accessor`, unusual conditional types.
4. **Then the lexer again.** Behind a parser of 7 to 10 cycles it takes three quarters of the time. `lexer-patches/` has five small patches that make it 8 to 16 % faster on code
   that is seen once, with the same output.

## Where the gain is small

* **TypeScript for the automaton.** Return types, type lists and `? :` have to be found before the table can run, and that eats much of the gain. On `.d.ts` files, which are
  mostly types, it is slower than recursive descent. Threaded recursive descent does not have that problem.
* **Small files.** Up to 6 KB `automaton` gains 1.22x, `joined` 1.54x and `threaded-ts` 1.52x; between 60 and 600 KB it is 2.40x, 2.76x and 1.73x. The first tokens of a file
  are cold for everybody. If the lexer writes several files on one tape, small ones gain as much as large ones (`automaton` 2.37x, `joined` 2.95x), and `automaton` gets 1.53x
  on TypeScript.
* **Consumers that walk the tree with enter and leave**, or look up single nodes at random. They are 1.4 to 2.8 times slower than on `oxc_ast`. Consumers that look for few
  kinds of nodes, or can take the tokens in order, are 1.6 to 100 times faster.

## How the automaton works

1. **Depth.** The kind of a token says whether it opens a bracket, closes one, or does neither. A running sum gives the depth of every token, 32 at a time, before anything is
   parsed. `? :`, `case :` and the `< >` of types count as brackets, too. Where the kind is not enough (does this `:` belong to a key, a label or a conditional?), neighbours and
   line breaks decide first.
2. **State.** What a token means depends on what stands in front of it in the innermost open bracket, and on what that bracket is. So the parser needs one small number per open
   bracket, kept in an array at the bracket's depth. An opener writes one level deeper, a closer makes the level below count again. There is no push, no pop and no branch.
3. **Step.** `table[state][class]` gives the token's role, its level and the next state. A step waits about a dozen cycles for the one before it. But since the depths are known
   everywhere, parsing can start anywhere: eight places take turns, and nobody waits. The state at each starting point is computed exactly, nothing is guessed.
4. **Ends.** With `16 * depth + level` as a key, whatever a token opens (a right operand, a statement, a bracket) ends at the first token behind it whose key is low enough. Comparing
   every key with the twelve behind it finds nearly all of these, 32 tokens at once. **Precedence costs nothing beyond that.** It is the idea of your SIMD precedence, applied to
   everything that has an end.
5. **Second looks.** Some rules are no matter of the state: `[a, b] = c` needs a pattern on the left, `await` an async function around it. The table marks such tokens, one in 170 on
   JavaScript and one in 50 on TypeScript, and they are checked in the finished tree.

The table is generated from a readable grammar (`automaton/src/vpa/grammar.txt`): regular expressions over tokens, with brackets as the only recursion. Written down naively,
TypeScript needs 62,098 states; as it stands there are 6,290. Real code uses 1,419 of them, and 3,855 have a row in the table. What reaches one of the others goes to
recursive descent.

`joined` goes one step further, for JavaScript only: an operand and the punctuation behind it are one step, which makes 0.63 steps per token.

## Why recursive descent is slow

It asks "what comes next?" and jumps to the answer. On real code the processor guesses that jump wrong every four to five tokens, at 22 to 28 cycles each: 5 to 7 of its 20 cycles.
Another 7 or so are the 40 to 48 instructions that it needs per token.

The wrong guesses are no flaw of the code, they are the surprise in the program: given everything a parser knows at that point, the kind of the next token still holds 1.8 bits. No
order of the branches removes that, and a wrong guess cannot be hidden behind other work. **A table pays with latency instead, and latency can be hidden** by working on another
part of the file meanwhile. That is the whole trick, and the reason why it needs the depths first.

The threaded parser guesses wrong just as often. It gains because each step has its own jump at its end and everything the next step needs in registers: 15 instructions per
token.

This is also why a faster precedence algorithm inside of recursive descent brought you nothing: the tokens it handles still have to be recognised, one hard to predict branch each.

| what else was tried | what came of it |
|---|---|
| a skeleton of statements first, then their insides | 2.8 to 3.0 times as long as nothing is checked, no better than the automaton once it has to refuse bad programs |
| roles as bit planes, and/or/shift instead of a table | correct, 2.0 times with AVX2, 2.4 times with AVX-512 |
| stepping over whole windows of tokens found by hash | correct, but slower: 1.45 times |
| guessing the state where a stream starts | not needed, the state can be computed |
| LR parsers and other generated ones as published | none beats a good hand-written parser of a real language on one core, but for one claim of 1.2 times (Go, unequal conditions) |
| profile-guided optimisation | 8 to 14 % for plain recursive descent, nothing for the threaded one; not used for the numbers above |

`reports/theory.md` has the information theory, the cost of every kind of dependency, and the literature.

## The tree

One byte each per token, four lanes:

| lane | says |
|---|---|
| `role` | what the token is: `BIN`, `CALL`, `ARROW`, `KEY`, .. |
| `depth` | the number of open brackets behind it |
| `key` | 16 × the depth in front of it + its level: how tightly it holds to what is in front of it |
| `span` | the distance to the end of what it opens; 0 means "far", those ends are in a list (`-lazy`: without the list, whoever needs such an end searches it) |

A node is its anchor token: `a + b` is the token `+`, its right side is `[i + 1, end(i))`, its left side is what stands in front of it. That is 13 bytes per token with the lexer's
own 9, against 38 for `oxc_ast`. `automaton/src/read.rs` answers the usual questions. Measured against `oxc_ast` on the same files, right after parsing, in cycles per token
(`reports/consume.md`, repeated with the final code):

| consumer | `oxc_ast` | this tree |
|---|---|---|
| five lint rules in one pass | 14.1 to 21.7 | 4.2 |
| complete visit by node type | 25.0 | 7.9 |
| scope analysis | 44.8 | 27.4 |
| printing | 31.5 | 17.6 |
| visit in tree order with enter and leave | 25.0 | 36.2 |
| typed views of every node | 25.0 | 69.2 |
| building today's `oxc_ast` from it | - | 42 to 63 |

The last line is why there is no shortcut: your parser builds `oxc_ast` directly for 31 to 40. Building only the statements that a tool asks for pays as long as these are less
than about 60 % of the code.

## Correctness

| check | result |
|---|---|
| 138,363 real files with 236 million tokens (58,194 of them used only once the parsers were finished) | recursive descent and the automaton build the tree of `oxc_parser` in every file that they accept. Refused although valid: 3 files that the lexer cuts wrongly, and 5 that are too deep for the automaton |
| 75,434 of these files with the other designs | the same trees, nothing refused |
| 45 to 145 million damaged pieces of real code for each parser | none accepts what recursive descent refuses, none builds another tree |
| programs written from the grammar, every step of the table, constructs inside of each other, real files spliced together, several files on one tape | the same |
| all 1,981 valid programs of `test262-parser-tests` | accepted, with the tree of `oxc_parser` |
| AddressSanitizer on damaged programs | no complaint |
| 205 families of programs made to be slow, and 2.9 million random ones | none exponential; see the limits |

What "refuses" means: all parsers here refuse the same programs. They do not report everything that `oxc_parser` does, see below.

**Limits**

* AVX2 and BMI2. The lexer needs them anyway.
* **Nesting and size.** `automaton` refuses more than 200 open brackets, more than eight million tokens, and more than seven types without brackets of their own that end in front of
  the same token (`infer a extends infer b extends ..`). This holds for its fallback as well, since depth and distance have one byte. It concerns 5 of the real files, the asm.js builds of
  sql.js, 304 levels deep. `rdt::parse` reads all of this; it writes links instead of depths. `joined` goes to 119 levels, and
  `threaded` has the limit of eight million tokens, too.
* **Several files on one tape** have no fallback: if the automaton refuses the tape, the files have to be parsed one by one. It also refuses a few programs there that it accepts
  alone, for example a later file that begins with a line break and `a ? (a) : b`.
* **What the automaton leaves to recursive descent**: second looks beyond a fixed amount of work per token, and rare constructs, marked `fb` in `generator/cases.txt` (`import defer`,
  decorators in front of a class expression, `<` right behind `as number`, ..).
* **Stack and time.** Recursive descent overflows a stack of 8 MB at 35,000 to 130,000 nested constructs. For TypeScript it takes quadratic time for deeply nested type arguments
  that turn out to be comparisons (`a<a<a<..`), since it reads them on trial.
* **JavaScript only.** `descent`, `threaded`, `threaded-nightly` and `joined` do not know `using`, `accessor`, `import defer`, `import source` and decorators in front of class
  expressions. The parsers for all languages do.

**What none of them reports although `oxc_parser` does**: required parameters behind optional ones, order and repetition of modifiers, empty type parameter lists, `readonly` on
other types than arrays, types of index signatures, what is allowed in ambient contexts, reserved names of types, missing initialisers of `const`, `return` and `new.target`
outside of functions, tags that do not match and escapes in JSX, a name exported twice, and some more of this kind. Most are checks on a finished tree and cost every design the same.

**What they refuse although `oxc_parser` accepts it**: `a as b = c` and `[a as b = c] = d`, as TypeScript does; `a || b - c as d * e` and the like; a function declaration as the body of
a loop.

## The lexer

* On code that is seen once it needs 31 to 38 cycles per token (JavaScript), 20 to 26 (minified), 33 to 35 (TypeScript) and 41 to 66 (`.d.ts`). In a
  loop over one file it takes 10 to 24 on most files, which hides mispredicted branches and unread memory. `reports/coldlex.md` has the details.
* **Patches**, not applied: `lexer-patches/`. With `all.patch` JavaScript is lexed 1.11 times as fast, minified code 1.14, TypeScript 1.16, TSX 1.08 and `.d.ts` 1.14, with the same
  tokens for 17,251 files, and the crate's own tests pass. Files under 1 KB lose 2 to 5 % if they are lexed in a loop.
* **Bugs found on the way**: `generator/lexer-bugs.txt` lists 38 short valid programs that `oxc_lexer` takes apart wrongly, by cause. The likeliest to meet:
  `let a: b.number<c<d>>` keeps `>>` as one token, `class a { b<⏎const T extends c<d<e>>>() {} }` keeps `>>>`, and in TSX the type `of<b>` begins an element.
* `joined` wants the kinds numbered so that the number is the table's column. The benchmark makes that lane outside of the clock; a lexer would do it in its own tables.
* `oxc_parser` itself panics on ``type a = import("b", { `\n` })``, a template with an escape in the place of `with` (`lexer/string.rs:477`), and reads `await` as a name in
  `abstract class a { [await (b)] }`.

## What is where

| folder | content |
|---|---|
| `automaton/` | the automaton for all languages: `engine.rs` (in chunks, use this one), `auto.rs` (pass by pass, easier to read), `scan.rs` (classes and depths), `vpa/` (grammar, generator, cuts), `looks.rs` (second looks), `read.rs` (the tree), `rdt.rs` (recursive descent for all languages, the baseline and the fallback) |
| `joined/` | JavaScript only: `pda` (one token per step), `jl` (operand and punctuation in one step) |
| `threaded-ts/` | threaded recursive descent for all languages, with guaranteed tail calls (`become`, an unstable feature) |
| `threaded/` | the same idea for JavaScript on stable Rust |
| `descent/` | recursive descent for JavaScript, plain (`rd.rs`) and threaded with unstable features (`ra.rs`) |
| `bench/` | the benchmark of all of them |
| `generator/` | writes programs from the grammar and compares all parsers with each other and with `oxc_parser`; `cases.txt` has the short programs, `lexer-bugs.txt` the lexer's |
| `mutator/` | damages real files token by token and puts pieces of one file into another |
| `lexer-patches/` | patches for `crates/oxc_lexer`, not applied |
| `reports/` | the reports of the single investigations, with everything that failed |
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

`/tmp/inputs/ts` has the TypeScript files. `--join 32768` puts several files on one tape, and a single file with `--rounds 200` gives the loop you usually measure. Without
`RUSTC_BOOTSTRAP=1` and `--features unstable` the benchmark has only the designs that stable Rust can build. `tools/check.sh 60 1 <files>` runs every check for a minute each.

## How it was measured

* A Xeon (Sapphire or Emerald Rapids, about 4 GHz, 4 virtual cores), built for `x86-64-v3`. No hardware counters; instructions come from callgrind, mispredictions from a simulator.
* One benchmark at a time, behind a lock that all agents had to use, with a test of core and memory speed before and after. Runs on a disturbed machine were thrown away and
  repeated (`tools/perf`).
* All designs parse all files, one design after the other, each round in another order. What counts is the ratio within the round.

Traps, for whoever repeats this:

* **Small loops lie.** The branch predictor learns a small file by heart: files of 6 to 45 KB cost `descent` 13 to 14 cycles per token in a loop and 20.70 to 23.36 when they are
  seen once.
* **The layout of the binary counts.** The same code moves by up to 5 % when its functions change places.
* **Checks cost.** Parsers that did not refuse bad programs yet were a third faster than their finished versions.
* **Real files do not find the bugs.** 40,000 files and 60 million damaged ones showed no difference while there still were some 25 wrong trees in TypeScript. Programs written
  from the grammar, pieces of one program put into another, and an agent told to break the parser found them.

All code and all reports in this folder were written by AI agents (Claude Code), and no person has reviewed them yet. `reports/` holds what the agents wrote at the time: where a
number there differs from this page, this page is newer. `$S` in them is the directory the agents worked in, which is not kept; the parsers had other names then (`rd` = `descent`,
`rdt` = `descent-ts`, `ra` = `threaded-nightly`, `tail` = `threaded`, `rat` = `threaded-ts`, `pda` = `single`, `jk` and `jn` = `joined` and `joined-lazy`, `v5` and `v6` = `automaton`,
`v3` and `v4` = its forerunners for JavaScript).
