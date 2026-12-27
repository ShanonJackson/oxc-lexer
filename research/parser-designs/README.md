# Is there a parser design that beats recursive descent?

Research on the token tape of `oxc_lexer`. Written, measured and checked by AI agents (Claude Code). No person has reviewed it yet. The parsers are prototypes for finding the best design: they read all real files that I have, but none of
them is finished ([what is open](#what-is-open-in-each-design)).

**It depends on the tree that the parser has to write.**

* **Flat tree, JavaScript in large files: yes.** A table automaton that works on eight places of the file at once takes 13.7 cycles per token, the fastest recursive descent parser of the usual shape that I got to takes 23.5. That makes it about
  1.7 times as fast, and precedence costs it nothing extra. It needs large files for that (1.8 times above 600 KB, 1.1 times up to 6 KB), and its tree says less: whoever reads every link of every node afterwards loses the lead again
  ([when the order changes](#when-the-order-changes)).
* **Flat tree, everything else: recursive descent stays ahead, but not in its usual shape.** Cut into small steps that tail-call each other it is 1.3 (`.d.ts`: 1.1) times as fast as the fastest one of the usual shape. On TypeScript it beats
  the automaton ([why](#why-recursive-descent-stays-ahead-on-typescript)), and on JavaScript packages without large bundles as well (1.4 against 1.3 times).
* **`oxc_ast`: the design hardly matters.** The steps take 39.0 cycles on JavaScript, conventional recursive descent 40.7, and with a look ahead 39.0. On minified code and in the other languages the best two are level within 4 %. The automaton is slower there ([why](#why-the-automaton-loses-with-oxc_ast)).

## The best designs

Cycles per token of the parse stage alone: everything between the lexer's tokens and the finished tree. Every file is seen once in each round.

| tree | design | code | JavaScript | minified | `.ts` | `.tsx` | `.d.ts` |
|---|---|---|---|---|---|---|---|
| flat | `single`: the automaton for JavaScript | [`joined/`](joined/) | **13.7** = 1.71x | **12.9** = 1.66x |  |  |  |
|  | `threaded-ts`: recursive descent in steps that tail-call each other | [`threaded-ts/`](threaded-ts/) | 17.9 = 1.30x | 16.2 = 1.36x | **20.1** = 1.31x | **20.1** = 1.26x | **18.3** = 1.22x |
|  | `automaton`: one table for all languages | [`automaton/`](automaton/) | 16.8 = 1.39x | 15.7 = 1.37x | 26.1 = 1.01x | 25.8 = 0.99x | 31.2 = 0.71x |
|  | `descent-simd`: the usual shape on classes made with SIMD | [`descent/src/rs.rs`](descent/src/rs.rs), [`automaton/src/rst.rs`](automaton/src/rst.rs) | 23.5 = 1 | 21.4 = 1 | 26.2 = 1 | 25.3 = 1 | 22.1 = 1 |
|  | `descent`: the usual shape, token by token | [`descent/src/rd.rs`](descent/src/rd.rs), [`automaton/src/rdt.rs`](automaton/src/rdt.rs) | 29.7 = 0.79x | 28.9 = 0.74x | 29.4 = 0.89x | 27.0 = 0.93x | 20.6 = 1.07x |
| `oxc_ast` | `ast/threaded`: recursive descent in steps | [`ast/threaded/`](ast/threaded/) | 39.0 = 1.04x | 34.0 = 1.00x | **39.6** = 1.04x | **37.3** = 1.01x | 35.9 = 1.00x |
|  | `ast/descent-ahead`: the usual shape with a look ahead | [`ast/descent-ahead/`](ast/descent-ahead/) | **39.0** = 1.04x | 35.1 = 0.97x | 40.4 = 1.01x | 37.7 = 1.00x | 43.4 = 0.82x |
|  | `ast/descent`: the usual shape | [`ast/descent/`](ast/descent/) | 40.7 = 1 | **33.9** = 1 | 41.0 = 1 | 37.5 = 1 | **35.7** = 1 |
|  | `ast/automaton`: `single` with a builder behind it | [`ast/automaton/`](ast/automaton/) | 49.2 = 0.82x | 45.9 = 0.74x |  |  |  |
| | *your lexer on the same files* | | *46* | *30* | *47* | *51* | *60* |

`x` is the speed against `descent-simd` (flat tree) or `ast/descent` (`oxc_ast`) in the same column: the middle of the ratios in each run, so dividing the cycles can give a slightly different number. The files are from npm packages: 3,869 of JavaScript with 10.2 million tokens, 51 minified ones with 6.3 million, 5,782 of TypeScript with 4.4 million, 1,248 of TSX
with 0.8 million and 6,301 `.d.ts` with 2.6 million.

Two thirds of the JavaScript tokens are in files above 600 KB, so look at the size of your files. **`single` needs large ones:** it passes `descent-simd` at about 2 KB, but `threaded-ts` only somewhere between 8 and 130 KB, and most files are smaller than that. Cycles per token:

| JavaScript, files | up to 6 KB | 6 to 60 KB | 60 to 600 KB | larger |
|---|---|---|---|---|
| share of the tokens | 7 % | 9 % | 16 % | 68 % |
| flat: `single` | 22.4 | 13.1 | 12.6 | 13.1 |
| `threaded-ts` | 19.4 | 13.9 | 15.9 | 18.6 |
| `descent-simd` | 24.4 | 20.1 | 21.7 | 24.0 |
| `oxc_ast`: `threaded` | 40.8 | 30.8 | 35.4 | 40.7 |
| `descent-ahead` | 41.5 | 32.4 | 35.9 | 40.3 |
| `descent` | 43.5 | 35.7 | 37.0 | 42.0 |
| `automaton` | 59.7 | 43.4 | 46.2 | 49.6 |

| TypeScript, files | up to 6 KB | 6 to 60 KB | 60 to 600 KB |
|---|---|---|---|
| share of the tokens | 26 % | 57 % | 17 % |
| flat: `threaded-ts` | 25.2 | 18.7 | 16.1 |
| `automaton` | 38.2 | 22.3 | 21.1 |
| `descent-simd-ts` | 30.9 | 25.5 | 22.2 |
| `oxc_ast`: `threaded` | 48.0 | 36.6 | 36.0 |
| `descent-ahead` | 48.2 | 37.5 | 37.3 |
| `descent` | 47.9 | 39.3 | 35.6 |

One thing speaks against the automatons: their tree says less. It knows what every token is and where every operand and bracket ends nearby, but a far end has to be looked up in a list, and recursive descent has simply written it down, see [below](#when-the-order-changes).

### How far to trust this

* **Real core cycles.** One virtual machine (Xeon, Cascade Lake, 3.4 GHz), every run alone on it. Medians over 7 to 14 runs of five or more builds, and in each run all designs take turns. The clock rate is measured in front of every parse and behind it, because it is not constant. That
  uncovered a mistake of mine: a blend instruction in the first pass of `descent-simd` slowed this processor down to 2.9 GHz, and I had counted that as up to 17 % more cycles. Benchmark and parsers are both repaired, all designs run at 3.4 GHz now, and time
  says the same as cycles.
* **Two agents tried to refute it**, each with a timing program of its own. When a parser reads one file after the other, as here, the three programs agree, mostly to 5 %:

| speed against `descent-simd` or `ast/descent` | this benchmark | second program | third program |
|---|---|---|---|
| flat, JavaScript: `single` | 1.71 | 1.66 to 1.70 | 1.59 to 1.79 |
| flat, JavaScript: `automaton` | 1.39 | 1.31 to 1.39 | 1.29 to 1.37 |
| flat, JavaScript: `threaded-ts` | 1.30 | 1.24 to 1.30 | 1.24 to 1.30 |
| flat, minified: `single` | 1.66 | 1.54 to 1.58 | 1.66 |
| flat, minified: `threaded-ts` | 1.36 | 1.27 to 1.36 | 1.40 |
| flat, `.ts`: `threaded-ts` | 1.31 | 1.25 to 1.35 | 1.33 |
| flat, `.ts`: `automaton` | 1.01 | 0.89 to 0.97 | 0.96 |
| `oxc_ast`, JavaScript: `ast/threaded` | 1.04 | 0.98 to 1.00 | 1.05 to 1.07 |
| `oxc_ast`, JavaScript: `ast/descent-ahead` | 1.04 | 1.01 to 1.04 | 1.04 to 1.06 |
| `oxc_ast`, JavaScript: `ast/automaton` | 0.82 | 0.80 to 0.82 | 0.78 to 0.85 |
| `oxc_ast`, `.ts`: `ast/threaded` | 1.04 | 0.99 to 1.02 | 1.03 |
| `oxc_ast`, `.ts`: `ast/descent-ahead` | 1.01 | 1.01 | 1.02 |
| `oxc_ast`, `.d.ts`: `ast/descent-ahead` | 0.82 | 0.81 to 0.83 | 0.84 |

* **Differences below 5 % mean nothing.** That is how far the ratios move from build to build, and a neighbour of the virtual machine on the same core or in the same memory moves them as much. With `oxc_ast` this is as much as separates the three recursive descent parsers.
* **The files matter.** 15 bundles hold 68 % of the JavaScript tokens, and four near copies of the TypeScript compiler alone 35 %. On 4,243 files of other packages, none above 600 KB, the order is another one: the steps are at 1.4 times and `single` at 1.3 times
  with the flat tree. With `oxc_ast` the steps are at 1.1 times there.
* On the clock: the parser's own copy of the token kinds, comments, ids of nodes, and the second try where the automaton refuses a file. Not on it: the lexer, reading files, making the parser, and freeing memory.
* Not known: Zen, which you use, and ARM. On another Xeon (Granite Rapids) the flat designs had about the same ratios, see [below](#the-flat-tree-in-detail). A core with a larger cache will be closer to the columns for smaller files.

### When the order changes

In the tables above a parser stays warm: it reads one file after the other and uses its memory again. The two agents changed that, one thing at a time. JavaScript, speed against the usual shape (`descent-simd`, `ast/descent`) under the same condition:

| | flat: `single` | `threaded-ts` | `oxc_ast`: `descent-ahead` | `threaded` | `automaton` |
|---|---|---|---|---|---|
| as above | 1.59 to 1.79 | 1.24 to 1.30 | 1.01 to 1.06 | 0.98 to 1.07 | 0.78 to 0.85 |
| other parsers run between two files | 1.26 to 1.33 | 1.11 to 1.19 | 1.00 to 1.02 | 0.95 to 0.98 | 0.72 to 0.74 |
| the same, files up to 6 KB | 0.51 to 0.65 | 0.72 to 0.85 | 1.01 to 1.05 | 0.80 to 0.90 | 0.48 to 0.56 |
| a new process for one file of 6 KB | 0.18 | 0.69 | 0.87 | 0.82 | 0.17 |
| all files are lexed first, then parsed | 1.93 | 1.23 | 1.00 | 1.04 | 0.87 |
| new memory for every tree | 1.39 | 1.29 | 0.97 | 0.93 | 1.50 |
| all trees stay in memory | 1.35 | 1.30 | 1.06 | 1.03 | 0.90 |
| somebody reads every node and link afterwards, both together | 0.74 | 1.13 | 1.11 to 1.15 | 1.12 to 1.16 | 0.99 |
| `oxc_semantic` runs afterwards, both together | | | 1.07 to 1.11 | 1.10 to 1.25 | 1.07 to 1.12 |
| built with a profile (PGO) | 1.66 | 1.23 | 1.02 | 1.03 | 0.84 |

* **Cold parsers.** The first thousand tokens wait for code and tables. That is why conventional recursive descent is the best choice for a tool that parses a single small file, whatever the tree.
* **Make a parser once, not for every file.** Recursive descent is made in 300 to 3,000 cycles, `threaded-ts` in 12,000, the automatons in 8 to 34 million, because they fill their tables then.
* **How the memory is used matters more than the design.** With a new arena for each tree `ast/descent` takes up to 104 cycles per token on JavaScript instead of 41 to 44, and 99 to 132 if all trees stay in memory: the kernel has to hand out every page, which is
  expensive in a virtual machine like this one. A part of that is not the tree but the way I ask for memory: the three recursive descent parsers reserve 256 bytes per token in one piece, and above 32 MB the C library fetches such a piece from the kernel anew for
  every file. This is also why the automaton is at 1.50 in that row, it is no merit of its design. Smaller pieces should cure it, which I have not tried. The flat tree has 5 bytes per token, and `descent-simd` takes 27 cycles in all three cases. For a tool that keeps its trees, as a bundler does, this is the best reason to give up `oxc_ast`.
  If it has to stay: `ast/descent` makes the smallest trees, and with all trees kept it is 1.2 times as fast as the two others on `.ts`.
* **The flat automatons leave work to the reader.** To find every end costs 41 cycles per token behind `single` and 16 behind recursive descent, which has written them down. `single` is ahead only if the reader needs few of them, as scope analysis does
  ([1.20 times](#the-tree) as fast together).

### Why: instructions and wrong guesses

These come from a simulator (Valgrind, two models of the branch predictor), so nothing that happens on the machine moves them.

| tree | design | JavaScript | minified | `.ts` | `.tsx` | `.d.ts` |
|---|---|---|---|---|---|---|
| flat | `single` | 22, **2** | 20, **1–2** |  |  |  |
| flat | `threaded-ts` | 16, **19–25** | 16, **15–21** | 21, **25–31** | 20, **22–29** | 26, **15–20** |
| flat | `automaton` | 25, **3** | 24, **2** | 44, **9–10** | 44, **8–9** | 54, **9–11** |
| flat | `descent-simd` | 27, **23–26** | 30, **17–21** | 36, **29–34** | 36, **24–29** | 36, **16–20** |
| `oxc_ast` | `ast/threaded` | 52, **31–39** | 45, **19–26** | 59, **30–37** | 58, **27–34** | 67, **22–26** |
| `oxc_ast` | `ast/descent-ahead` | 54, **23–28** | 50, **17–21** | 63, **30–36** | 61, **27–33** | 81, **21–26** |
| `oxc_ast` | `ast/descent` | 58, **31–36** | 54, **20–23** | 61, **36–42** | 58, **31–38** | 68, **22–26** |
| `oxc_ast` | `ast/automaton` | 69, **31–37** | 65, **23–31** |  |  |  |
| `oxc_ast` | `ast/inplace` (`inplace-uniform`) | 102, **30–32** | 99, **21–23** |  |  |  |

The first number is instructions per token, the second wrongly guessed jumps **per 100 tokens**, each of which costs some 20 cycles. (A third of the files above. `tools/simulate/run.sh` makes this table.)

* The automaton guesses wrong 2 times where recursive descent does 19 to 26 times. That is its whole point, and it is why it wins with the flat tree.
* With `oxc_ast` this is gone. All designs guess wrong about equally often, because every node has a kind that somebody has to ask for. The automaton only adds its own instructions.
* A look ahead does more against wrong guesses than tail calls do: on JavaScript `ast/descent-ahead` has the fewest. The steps make up for it with fewer instructions.
* `ast/inplace` is the attempt to write `oxc_ast` without those jumps. It gets rid of a few and pays with twice the instructions.

## The designs, one by one

**`single`: a table automaton, eight places at once** (flat tree, JavaScript). First a running sum gives the depth of every token, 32 at a time. Then `table[state][class]` says what a token is, with one state for each open bracket, kept in an array at
the bracket's depth: no push, no pop, no branch that depends on the program. Because the depths are known, eight places of the file can take turns, so that nobody waits for the table. At the end every right operand, statement and bracket finds its end
by comparing keys with the twelve tokens behind it. Precedence is a part of the key and costs nothing. `automaton` is the same with one table for all languages. [How it works](#how-the-automaton-works)

**`threaded-ts`: recursive descent in steps** (flat tree, all languages). One small function for each pair of place in the grammar and class of token. All it needs is in registers, and it ends by jumping straight to the next step through a table. A SIMD pass
makes the classes in advance and lets the steps skip tokens that decide nothing. Needs `become` and `extern "rust-preserve-none"`. `threaded` is the same for JavaScript on stable Rust, at 0.93 times that speed.

**`descent-simd`: the usual shape at its best** (flat tree, all languages as `descent-simd-ts`). A function for each rule and a loop for each bracket, on classes made with SIMD. Stable Rust.

**`ast/threaded`: the steps, writing `oxc_ast`** (all languages). In front of the steps, 2,048 tokens at a time, one pass turns all names and literals into nodes and one makes classes. A step writes its node with a few wide stores into a block that fills
from its end to its start, and asks for the memory 1 KB ahead. Types and declarations are ordinary functions with loops: steps gain nothing there. [Report](reports/oxc-ast-threaded.md)

**`ast/descent-ahead`: the usual shape with a look ahead, writing `oxc_ast`** (all languages). The same pass for names and literals, and one that notes for every token how long the simple operand is that starts there (`a`, `1`, `a.b.c`) and what class of token
follows it. One comparison then says whether an expression ends. Stable Rust. `ast/descent` is the same without the two passes, and the better one for `.d.ts`. [Report](reports/oxc-ast-round3-descent.md)

**`ast/automaton`: `single` with a builder behind it** (JavaScript). The best of four builders jumps once for every operator, bracket and keyword and writes the node there. The three others are in `ast/inplace`. [Report](reports/oxc-ast-automaton.md)

### What is open in each design

| | what is missing |
|---|---|
| `single` | JSX, decorators, `using`, `accessor`, `import defer`: another parser has to read those files. More than 120 open brackets |
| `automaton` | what it refuses goes to `rdt.rs`. More than 200 open brackets |
| `threaded-ts`, `descent-simd` | most early errors ([list](#correctness)) |
| `ast/threaded`, `ast/descent-ahead`, `ast/descent` | the rest of `ParserReturn` (module record, a list of errors), most early errors, options such as `preserve_parens: false`; [details](ast/README.md#what-the-same-tree-means) |
| `ast/automaton` | the same, and what `single` lacks |

### If you finish one of them

* **Start with `lib.rs` of its crate**: what the design does, and which rules are in which file. Then its report: what each trick brought, and what did not help.
* **Four kinds of mistakes came back again and again**, in every design:
  1. Work in advance keeps its results in a small window that is used again. A rule that looks at a name some hundred tokens later finds another one there. (The last mistakes in `ast/descent-ahead` and `ast/threaded` were of this kind.)
  2. Nobody checks for room while writing, so the block has to be large enough for the worst program, not for the usual one.
  3. A class or a depth is given before anybody parses. That is wrong as soon as it depends on something further on: `case` as a name, `<`, `? :` around types, `async` in front of a line break.
  4. SIMD reads some bytes in front of a lane and behind it.
* **The checks are ready to use.** `ast-bench --check` compares files with `oxc_parser`, `--cases` runs the short programs that some parser once got wrong, `--programs` the long lists that `generator/lists.py` writes, `--fuzz` damages real files. Build once with `-C debug-assertions=on`
  and the feature `ast-threaded/checks`: then every window, block and lane is watched, and the first three kinds stop the program where they happen.
* **Time it on files that are seen once.** In a loop over one small file the processor learns its jumps by heart: `descent` then takes 12 to 15 cycles per token instead of 21 to 24.

## Why the automaton loses with `oxc_ast`

Its passes say for every token what it is and how deep it lies, without ever asking "what comes next?". But whoever writes a node of `oxc_ast` has to know which kind of node it is, and that is a jump for every operator, bracket and keyword, as hard to
guess for the processor as the one in recursive descent. There it is one and the same jump: it also does the parsing. Behind the automaton it comes on top.

| cycles per token | JavaScript | minified |
|---|---|---|
| the passes of the automaton alone | 11.2 | 10.4 |
| and nodes for all names and literals, comments, and a list of events | 26.9 | 23.0 |
| and one jump for each event that does nothing | 36.0 | 32.4 |
| `ast/automaton`, complete | 47.7 | 43.9 |
| for comparison: `ast/threaded`, complete | 37.8 | 32.6 |

Even if the automaton itself cost nothing, its builder would still take 36.6 and 33.5 cycles: about what `ast/threaded` takes for everything.

I have built three others. The most radical one (`inplace-uniform`) never asks what comes next: it does one kind of work for many tokens at a time. That works, and it guesses wrong a little less often than the tail-calling parser. But it needs twice as many
instructions, because it has to find and sort in memory what a jump simply knows. The three reach 0.65 (`inplace`), 0.58 (`inplace-ordered`) and 0.56 times (`inplace-uniform`) the speed of `ast/descent` on JavaScript. So this is a floor for builders that jump once for every node, and the best I got to without that jump, not a proof that nothing can be faster.

## Why recursive descent stays ahead on TypeScript

With the flat tree the automaton is level with the usual shape on `.ts` (1.01 times as fast) and `.tsx` (0.99), the steps are 1.31 and 1.26 times as fast, and on `.d.ts` everything is faster than the automaton. The simulation shows where it loses: from
JavaScript to `.ts` the steps go from 16 to 21 instructions per token, the automaton from 25 to 44, and it guesses wrong three times as often as before. What differs from JavaScript:

| | JavaScript | minified | `.ts` | `.tsx` | `.d.ts` |
|---|---|---|---|---|---|
| binary operators, assignments and conditionals per 100 tokens | 5.4 | 12.4 | 2.2 | 1.2 | 0.0 |
| of 100 tokens are inside of types | 0 | 0 | 17 | 7 | 82 |
| size of the file in the middle | 949 bytes | 132 KB | 1,933 bytes | 2,191 bytes | 1,083 bytes |
| tokens in files up to 2 KB | 2 % | 0 % | 8 % | 12 % | 13 % |

* **`<` is not decided by its kind.** Whether `a < b` opens a list of types has to be known before the depths are, since everything else is built on them. That needs a pass of its own, and recursive descent simply knows it when it gets there.
* **More second looks.** One token in 53 has to be looked at again, one in 180 in JavaScript: arrow functions with types, `<`, modifiers, words such as `type` and `as` that are names as well. Each of them is a jump that is hard to guess.
* **Hardly any operators.** The best part of the automaton is that precedence costs nothing. The more of it there is, the more it wins: most on minified code, least on declarations.
* **Declarations are easy for recursive descent.** In `.d.ts` files it guesses wrong a quarter less often than in JavaScript, so there is less to win for a table. (In `.ts` files it guesses wrong more often than in JavaScript.)
* **More states, colder tables.** 6,291 states instead of the 2,115 for JavaScript alone, and files so small that the tables are not in the cache yet when the file ends. This is the only one of the five that can be fixed: with many files on one tape the
  automaton is 1.04 times as fast as the steps on `.ts` and 1.10 times on `.tsx`. On `.d.ts` it stays behind (0.82).

## Next to oxc_parser

I did not time `oxc_parser`, as you asked, so this is arithmetic. Your `LEDGER.md` has a budget for `pdf.mjs` on Zen 3: the lexer takes 19.4 cycles per token, a parse stage of 24 makes a parser 3.1 times as fast as `oxc_parser`, 32 makes it 2.6 and 40
makes it 2.2. All of this fits if `oxc_parser` takes 133 cycles per token. With my cycles for `pdf.mjs` in a loop, which is how you measure:

| parse stage in a loop, cycles per token | `react-dom.production.min.js` | `pdf.mjs` | lexer and parser on `pdf.mjs`, times as fast as `oxc_parser` |
|---|---|---|---|
| your parser, from your notes | 35 | 38 to 40 | 2.2 |
| `ast/descent` | 36 | 40 | 2.2 |
| `ast/descent-ahead` | 33 | 37 | 2.4 |
| `ast/threaded` | 31 | 42 | 2.2 |
| `ast/automaton` | 40 | 48 | 2.0 |
| `descent-simd`, flat tree | 25 | 22 | 3.2 (3.5) |
| `threaded-ts`, flat tree | 16 | 15 | 3.9 (4.1) |
| `single`, flat tree | 9 | 11 | 4.4 (4.7) |

**Three times `oxc_parser` takes a parse stage of 25 cycles per token or less. With `oxc_ast` no design comes below 37 on this file, with the flat tree every design does it.** (The numbers in brackets use the cycles from the other machine, see [below](#the-flat-tree-in-detail).
In a loop with a single parser the processor knows the file and the tables by heart, so these cycles are lower than those at the top.)

**Reasons for doubt.** Your ledger itself warns that the budget comes from sessions whose method was not validated. My cycles are from an Intel server core, and nobody has run this on Zen 3: `llvm-mca` expects a step of the automaton to take 2.3 cycles
there instead of 1.6. My `pdf.mjs` is another version than yours (112,442 tokens against 176,554).

## What I would build

**If `oxc_ast` stays: conventional recursive descent on stable Rust.** By your notes your parser takes 38 to 40 cycles per token on `pdf.mjs`, which is what `ast/descent` takes here. Beyond that a look ahead (`ast/descent-ahead`) brings 4 % on all of the JavaScript and 11 % on files of 6 to 60 KB, and the steps (`ast/threaded`) 4 % and 17 %. In larger files the memory decides, not the parser. The steps cost two unstable features of the compiler,
one of which has a [bug](tools/twelve-arguments.rs) that makes wrong code without a warning. What makes `ast/descent-ahead` and `ast/threaded` faster can be taken over into your parser one by one:

* **names and literals become nodes in advance**, 2,048 tokens at a time, just in front of the rules. Alone this brings nothing, it only pays together with the next point, and in `.d.ts` files it costs 20 %,
* **a second pass looks ahead**: it notes for every token how long the simple operand is that starts there and what class of token follows it. With classes ordered by precedence, one comparison says whether an expression ends (4 % on JavaScript, 6 % on minified code),
* **the rule comes from a table** by class, not from a chain of comparisons (2 %),
* **what is made in advance uses the same few pages again and again** and not memory as long as the file (8 % on JavaScript, 12 % on minified code),
* **one large block for the nodes**, filled from its end towards its start, each node written once and with a few wide stores, and nobody checks for room in between,
* **the memory 1 KB ahead is asked for** with `prefetchw` (5 to 8 % in files above 60 KB),
* **lists wait on a stack of their own** until their length is known, and **errors do not travel through the results**: the parser remembers the first one and jumps to the end of the file,
* **large pages**, if the tool can choose: 6 % less time on JavaScript, 7 to 10 % on minified code and nothing on TypeScript, in every design.

**If the tree may change**, that brings far more than any design does with `oxc_ast`: on JavaScript the usual shape goes from 40.7 to 23.5 cycles per token, the steps from 39.0 to 17.9, the automaton to 13.7. In this order:

1. **The flat tree, written by conventional recursive descent on SIMD classes** (`descent/src/rs.rs`, for all languages `automaton/src/rst.rs`). The largest single step, on stable Rust, and still an ordinary parser. You need one in any case, for error
   messages and for what a table does not know.
2. **The same grammar as steps** (`threaded-ts/`), one parser for every language. The price is 9,000 lines instead of 4,200 and the two unstable features.
   One thing is worth a try before that, I have not done it: the look ahead of `ast/descent-ahead` in the flat parser. With `oxc_ast` it brings as much as the steps do, so a part of their lead may be had on stable Rust.
3. **For JavaScript the automaton in front of it** (`automaton/`, or `single` in `joined/` if JSX may take the slower way). It pays for projects and bundles, not for single small files, and only if the reader of the tree
   needs few of the far ends, see [above](#when-the-order-changes).
4. **Then the lexer again.** It is three quarters of the time behind such a parser. `lexer-patches/` has five small patches that make it 8 to 16 % faster on code that is seen once, with the same output: about as much as step 3 brings, or more.

**For V8** the automaton fits best where no nodes are needed. A pre-parser has to know where functions end, which names they declare and which they use, and the automaton's lanes say all of that. But do not expect the whole gain of the bare parse stage:
the names still have to be resolved, and that costs every design the same. The closest thing I have measured is [parser and scope analysis together](#the-tree), 1.20 times as fast as with recursive descent and 1.26 on minified code. The automaton also
wants the tokens of the whole file at once, which V8's scanner does not deliver today.

## The flat tree in detail

What follows, up to "The lexer", is about the flat tree alone and was measured earlier on a faster machine (Granite Rapids, about 4 GHz), with nine builds:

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

Recursive descent in steps comes close to the automaton here as well: on JavaScript `single` leads it by 1.34 to 1.38 times, `automaton` by 1.19 to 1.21. The lexer is by now the larger part. On files that are seen once it took 33 cycles per token, and lexer and
parser together gain 1.14 to 1.18 times on JavaScript and 1.19 to 1.24 on minified code.

### Where the automaton is not faster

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

### How the automaton works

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

### Why recursive descent is slow

It asks "what comes next?" and jumps to the answer. On real code the processor guesses that jump wrong every four to five tokens, at 22 to 28 cycles each: 5 to 7 of the 20 cycles of
`descent`. Another 7 or so are the 40 to 48 instructions that it needs per token.

The wrong guesses are no flaw of the code, they are the surprise in the program: given everything a parser knows at that point, the kind of the next token still holds 1.8 bits. No
order of the branches removes that, and a wrong guess cannot be hidden behind other work. **A table pays with latency instead, and latency can be hidden** by working on another
part of the file meanwhile. That needs the depths first.

This is also why a faster precedence algorithm inside of recursive descent brought you nothing: the tokens it handles still have to be recognised, one hard to predict branch each.

The threaded parser guesses wrong just as often as `descent`. Its gain has other sources: a SIMD pass that prepares the class of every token and lets the parser skip tokens that decide nothing
(57 %; `descent-simd` has the first half of this), one small function per step with everything it needs in registers (35 %), the next step prepared early (6 %). That each
step has a jump of its own, the usual explanation, is worth 1 to 2 %.

#### Next to the pipeline in your notes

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

### The tree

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

### Correctness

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

The parsers that write `oxc_ast` were checked in the same ways but on their own; [`ast/README.md`](ast/README.md#how-it-was-checked) has the results.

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
* **Stack and time.** Recursive descent overflows a stack of 8 MB at 15,000 to 130,000 nested constructs, threaded recursive descent at 27,500 at the earliest. `joined`, `single` and `automaton` do so on `do ` with 300,000 times
  `if(a)` behind it, and on 40,000 to 80,000 nested arrow functions or operators in the default values of a pattern that is assigned to. For TypeScript it takes quadratic time for some deeply nested constructs, since it reads them on trial: type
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
`export type` with the name in the next line; `export` inside of a block; the types of JSDoc (`?a`, `a!`; in `[...b?]` and `a<!b>(c)` they read something else instead) and keywords as types (`let a: in`); `type a = unique.b`;
`@a<b> export class c {}` and `@new a`; `for (await using of of b)`. TypeScript accepts three of the things they refuse:
`a || b - c as d * e` and the like, `export const { a };` in a `.d.ts` file, and there and in `declare function a(...b,);` the comma behind the last parameter.

## The lexer

* On code that is seen once it needs 33 to 37 cycles per token (JavaScript), 19 to 28 (minified), 33 to 41 (TypeScript) and 42 to 73 (`.d.ts`). In a
  loop over one file it takes 10 to 24 on most files and 34 to 42 on those with many comments (`react-dom.development.js`, `angular.js`); loops hide mispredicted branches and unread memory. `reports/coldlex.md` has the details.
* **Patches**, not applied: `lexer-patches/`. With `all.patch` JavaScript is lexed 1.11 to 1.16 times as fast, minified code 1.14 to 1.20, TypeScript 1.12 to 1.16, TSX 1.08 and `.d.ts` 1.14 to 1.16, with the same
  tokens for 17,251 files, and the crate's own tests pass. Files under 1 KB lose 2 to 5 % if they are lexed in a loop.
* **Bugs found on the way**: `generator/lexer-bugs.txt` lists 83 short valid programs that `oxc_lexer` takes apart wrongly, by cause. The likeliest to meet:
  `let a: b.number<c<d>>` keeps `>>` as one token, `class a { b<⏎const T extends c<d<e>>>() {} }` keeps `>>>`, and in TSX the type `of<b>` begins an element. Two of them concern comments: a `@license` at the very end
  of a comment is not seen if something else stands in front of it. The file also has the one difference that is no mistake: U+0085 and U+200B are white space for `oxc_lexer`, as for TypeScript, and illegal for `oxc_parser` and the specification.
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
| `ast/` | the parsers that write `oxc_ast`, with a benchmark and a [README](ast/README.md) of their own: conventional recursive descent, the same in tail-called steps, the automaton for JavaScript with four builders |
| `generator/` | writes programs from the grammar and compares all parsers with each other and with `oxc_parser`; `cases.txt` has the short programs, `lexer-bugs.txt` the lexer's; `lists.py` writes long lists of them |
| `mutator/` | damages real files token by token and puts pieces of one file into another |
| `lexer-patches/` | patches for `crates/oxc_lexer`, not applied |
| `prototypes/` | the code of every other design that was tried, with what came of it: SIMD without a walk, bit planes, learned windows, steps from ordinary to tail-calling descent, `oxc_ast` built from the flat tree |
| `reports/` | the reports of the single investigations, with everything that failed; `check-*.md` are from five agents that were told to refute this page |
| `tools/` | input, locks, checks; `simulate/` counts instructions and wrong guesses; `twelve-arguments.rs` shows a bug of the compiler that tail-called steps can run into |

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

* Two virtual machines with 4 cores: a Xeon (Cascade Lake, 3.4 GHz) for everything in front of [the flat tree in detail](#the-flat-tree-in-detail), another one (Granite Rapids, about 4 GHz) for the tables in there. Built for `x86-64-v3`.
  No hardware counters; instructions come from callgrind, wrong guesses from a simulator.
* On the first machine a cycle is a real core cycle: both benchmarks run three short chains of multiplications in front of every parse and behind it, which says how fast the clock is at that moment. (A change in the middle of a parse goes unseen, but no design causes one any more.) On the second one it is a quarter of a nanosecond, and `descent-simd`, `joined` and
  `threaded-ts` still had the instruction in them that slows down some processors, see the first trap.
* One benchmark at a time, behind a lock that all agents had to use, with a test of core and memory speed before and after (`tools/perf`). The lexer does the same work in every round, so its time shows how quiet the machine
  was: the quietest rounds of each design count.
* The last series on the second machine ran on an afternoon when others used the memory of the host heavily: on JavaScript the lexer took 32.6 cycles per token, where it had taken 29.0 in the quiet hours before. In those, with nearly
  the same code and in one build, `automaton` was at 1.61x and `single` at 1.86x; on TypeScript `threaded-ts` was at 1.33x and `automaton` at 1.16x.
* All designs parse all files, one design after the other, starting with another one in each round. What counts is the ratio within the round. Everything that a design needs beyond the lexer's output is on its clock.
* Three agents repeated the tables, each with a timing program of its own: one those of the second machine, two [those at the top](#how-far-to-trust-this).

Traps, for whoever repeats this:

* **The clock is not constant.** A loop full of `vpblendvb`, `vpmuludq` or `vmulps` with 256 bits takes a Cascade Lake from 3.4 to 2.9 GHz, from 0.07 ms after the first one until 0.7 ms behind the last one. `descent-simd` did that in its first pass and looked 15 % slower than it was,
  and so did the lexer that ran behind it. The flat parsers now choose with `and` and `or`. The feature `blend` brings the instruction back: Zen keeps its clock rate, and it is cheap there.
* **Small loops lie.** The branch predictor learns a small file by heart: files of 6 to 45 KB cost `descent` 12 to 15 cycles per token in a loop and 21 to 24 when they are seen once.
* **A busy neighbour costs the automatons more**, since they read more memory: in the loudest hour, with the lexer 30 % slower than usual, `automaton` was at 1.47x and `single` at 1.70x on JavaScript. Between single runs `automaton` moved from 1.54 to 1.59x. The layout of the binary moves everything by up to 5 %.
* **Large files weigh most.** Files over 600 KB are 0.4 % of the JavaScript files above and two thirds of their tokens.
* **Real files do not find the bugs.** 40,000 files and 60 million damaged ones showed no difference while there still were some 25 wrong trees in TypeScript. Programs written
  from the grammar, pieces of one program put into another, and agents told to break the parsers found them. The last ones, `a > <|a>(a)` accepted in TSX and `a<await>(b)` accepted in a module by
  `descent-simd-ts`, only showed when every short program was tried, by the billion.
* **Real files do not show slow cases either.** A program that repeats one stretch thousands of times does. Several second looks needed quadratic time and some types in recursive descent exponential time until an agent
  searched for such stretches. Repeating every real file 16 times, and single statements in them thousands of times, found three more.

`reports/` holds what the agents wrote at the time, about the code of that time. The bugs that `check-*.md` name are repaired or listed above. Where a number there differs from this page, this page is newer. `$S` in them is the directory the agents worked in, which is not kept, `$R` is this one; the parsers had
other names then (`rd` = `descent`, `rdt` = `descent-ts`, `rs` and `rst` = `descent-simd` and `descent-simd-ts`, `ra` = `threaded-nightly`, `tail` = `threaded`, `rat` = `threaded-ts`, `pda` = `single`,
`jk` and `jn` = `joined` and `joined-lazy`, `v5` and `v6` = `automaton`, `v3` and `v4` = its forerunners for JavaScript).
