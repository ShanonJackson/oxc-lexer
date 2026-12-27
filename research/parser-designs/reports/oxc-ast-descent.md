# Conventional recursive descent, writing `oxc_ast`

## Summary

`$R/ast/descent` is a complete recursive descent parser for JavaScript, JSX, TypeScript, TSX and .d.ts that writes `oxc_ast` directly: 7,083 lines in 14 files, split by
topic. It builds without warnings and is formatted. The hash over `src/*.rs` is 0c8d1f39.
`src/rules.rs` (the public interface) is NEW and not yet tracked by git, so it has to be added when somebody commits.
Every rule is a method that takes a token and a context and gives back a node and the token behind it. A node travels as one register: its address and its variant.
Expressions use precedence climbing. The precedence of the operator in front is the upper half of the context.
One jump finds out what an operand starts with, and one what follows it. Each rule for "what follows" ends with a call that the compiler turns into a jump, so `a.b.c.d`
and `a + b + c` need no stack.
Nodes are written as bytes. They go downwards from the end of one block, so the memory at the end stays warm from file to file.
Lists wait on a stack of 8-byte values and are widened to 16 bytes with AVX2 when they end. Lists with one element are written directly behind their node.
Parentheses, arrays and objects are read as expressions, and `targets.rs` turns the finished nodes into patterns or parameters.
In TypeScript an attempt (`a<b>(c)`, `(a): b => c`) saves and restores a small state. Failed attempts are remembered, so nested ones do not grow exponentially.
An error is remembered once, and from then on every rule finds itself at the end of the file, where all loops end. When the 8 MB stack is nearly used up, the file is
refused instead of crashing.
There are two variants from one source, by a const generic. `descent` makes names and literals where it meets them. `descent-leaves` uses the leaf pass of `common`.
`descent` is faster on every kind of file and comes first in `all()`.
Other parsers can use `ast_descent::rules`: two non-generic types, `Rules` (leaves exist) and `RulesInPlace`. They can be put together at any token from `Input` and
`Parts` (memory, marks, cursors) with context flags such as IN, AWAIT, YIELD and AMBIENT, and offer all rules you listed. Nobody calls them yet.
Files that may be a script or a module (`.ts`, `.tsx`) are read as a module first, and again as a script if only `await` as a name is in question.
PURE and NO_SIDE_EFFECTS comments, `pife` flags, directives and hashbangs come out as in `oxc_parser`.
My decisions: where `oxc_parser` is laxer or stricter than the flat parsers of stage 1, I followed the flat parsers and the README list, unless `oxc_parser` accepts a
program that the grammar allows as well.
In this last round I fixed what a comparison with `oxc_parser` alone showed, among it `@a<b> export class x{}`, `class x{@new a [y]}`, `#a in b as c ** d` and `for (await
using of of b)`. The first, second and last are refused by the flat parsers too. None of these fixes costs measurable time.

## Checks

* **`--check` on $S/t/fetched/js, $S/t/fetched/ts and my 188 JSX files (final source, both variants)** JavaScript 3,869 and 51 minified, JSX 188, TypeScript 5,782, TSX
  1,248, d.ts 6,301: the same tree for every file, 0 different, 0 refused more, 0 accepted more.
* **`--check` on $S/corpus and $S/swarm/tsx/corpus (final source, both variants)** 0 different trees. Refuses 1 file more: effect-4.2.2 src__reactivity__AtomRpc.ts, the
  known lexer bug with a `const` type parameter at the start of a line. Accepts 1 file that oxc_parser refuses: drizzle-orm version.d.ts, a known laxness.
* **`--cases` with generator/cases.txt (1,187) and together with ast/cases.txt (1,419)** 0 not as they should be, both variants. My own small lists: only `for(const a:b
  of c)`, which is refused on purpose.
* **`--fuzz` of the bench with new seeds, both variants** Seeds 7001-7003 on JavaScript and JSX, 17.8 million pieces: nothing. Seeds 7101-7102 on TypeScript, TSX and
  d.ts, 9.2 million pieces: only known kinds (JSDoc types, `await<a/>` and `await/a/` lexed as in a script, rules about modifiers).
* **All short programs over 84 small sets of tokens, compared with oxc_parser and the flat parser** 159,978,736 programs, 1,754,276 of them valid: only known kinds, plus
  `typeof is ..` as a return type, which oxc_parser reads as a predicate and I read as TypeScript does (from memory, not run against TypeScript).
* **Written lists, nested phrases with noise, damaged pieces (token by token)** Lists of about 730,000 programs, 1,000,000 nested phrases (seeds 21, 22) and 40.5 million
  damaged pieces (seeds 6001, 6002; these also showed what the flat parser refuses): JavaScript and JSX 0 findings, TypeScript only known kinds or lexer bugs.
* **Texts damaged character by character (seeds 8101, 8102)** 53.8 million texts. JavaScript and JSX: nothing in the parser. TypeScript: 5 cases, all JSDoc types. They
  showed one new lexer bug (kind of comments with U+2028 or U+2029).
* **Programs generated from the grammar (`gram`, seeds 41001 js/jsx, 41002 ts/tsx/dts)** 530,112 programs, 470,128 valid: 0 findings.
* **Build with assertions on all memory bounds** All corpora (54,238,668 tokens) with each variant, about 90 deep nesting programs with 3,000 and 30,000 levels, 10,022
  grown programs, 18.1 million texts damaged by characters: no failure. The 68 million short programs ran under assertions only with an earlier version.
* **Texts that the lexer has already refused, given to the parser all the same** 5.9 million texts: no assertion about memory fails, but the parser panics on strings and
  templates without an end. The leaf pass of `common` does the same. The bench never does this.
* **valgrind memcheck, both variants** 90 files (102,567 tokens) and 2,838 case programs, whole and cut off: 0 errors.
* **Deep nesting, about 80 patterns, 20,000 and 150,000 levels** No crash and nothing over 5 seconds. Three patterns were skipped because the lexer needs quadratic time
  for them (type arguments inside of type arguments).
* **Public rules used in the middle of files, compared with the tree of the whole file** 63,584 parts of 3,339 files, 20 rules, both variants: 0 wrong.
* **Very small and odd files (empty, BOM, NUL, hashbang only, 70,000 byte names), 280 files** No different tree and nothing refused more. 18 d.ts files are accepted that
  oxc_parser refuses: statements in ambient code, a known laxness.

## Numbers

* **Unit and conditions for all entries** Cycles per token for comments + leaves + parser + tree, without the lexer. Written as descent / descent-leaves. perf called the
  memory slow in all three final4 runs (1.36 to 1.48x), so absolute numbers are a little high, the ratios are fine.
* **JavaScript up to 300 KB (2,513 files, 1,501,443 tokens; tag descent/final4-js)** 37.90 / 42.85 (0.88x). By file size up to 6 KB, 60 KB, 600 KB: 41.54, 34.83, 38.52 /
  44.55, 39.56, 46.00. Lexer 41.3.
* **JavaScript, minified, up to 300 KB (34 files, 1,251,265 tokens; final4-js)** 37.64 / 46.10 (0.82x). Lexer 19.2.
* **JavaScript over 300 KB (6 files, 2,543,949 tokens; final4-js-large)** 50.05 / 61.19 (0.83x). Lexer 53.5.
* **JavaScript, minified, over 300 KB (7 files, 2,531,207 tokens; final4-js-large)** 37.31 / 46.96 (0.81x). Lexer 27.8.
* **TypeScript (1,812 files, 1,500,690 tokens; final4-ts)** 40.90 / 47.18 (0.87x). By size: 47.73, 39.84, 36.03 / 52.16, 45.17, 46.87. Lexer 46.7.
* **TSX (1,248 files, 832,038 tokens; final4-ts)** 38.04 / 43.22 (0.87x). By size: 42.46, 35.74, 31.36 / 46.16, 42.24, 40.73. Lexer 51.1.
* **TypeScript declarations (3,088 files, 1,500,020 tokens; final4-ts)** 37.41 / 48.30 (0.76x). By size, last one larger than 600 KB: 41.64, 34.93, 33.45, 35.41 / 49.87,
  47.84, 48.39, 48.22. Lexer 61.3.
* **What the last fixes cost, old against new in the same run (strict-js, strict-ts)** JavaScript 37.57 to 37.87 (0.99x), minified 37.59 to 36.33 (1.03x), TypeScript
  40.73 to 40.60 (1.00x), TSX 37.71 to 37.50 (1.00x), d.ts 36.38 to 36.66 (0.99x): no measurable change.

## What was tried

* First correct version (descent / descent-leaves): JavaScript 67.3/71.6, minified 46.5/50.1, TypeScript 97.6/107.0 (in a slow phase of the machine), TSX 65.5/70.9, d.ts
  43.5/50.0 cycles per token.
* Kept: put the block over the whole free chunk instead of an address that differs for every file. JavaScript 1.31x, TypeScript 1.10x, TSX 1.03x, d.ts 1.13x, minified
  1.00x.
* Kept: write nodes downwards from the end of the block. TypeScript 51.6 to 49.1, TSX 46.1 to 44.3, d.ts 42.1 to 41.0; JavaScript 0.99x overall, but 1.04 to 1.14x on
  small and middle files.
* Kept: nothing generic is public, so rules call each other directly and not through a table. JavaScript 1.06x, TypeScript 1.07x, TSX 1.07x, d.ts 1.11x.
* Kept: the hot fields of the parser in its first 128 bytes. TypeScript 1.11x, TSX 1.09x, d.ts 1.05x.
* Kept: the new expression core with one jump per decision and rules that end in jumps. JavaScript 1.03x, minified 1.07x, TypeScript and TSX 1.03x, d.ts 0.96x; a second
  step JavaScript 1.04x, minified 1.06x, TypeScript 1.02 to 1.04x, TSX 1.02x, d.ts 0.98x.
* Kept: read the stack pointer with inline asm instead of taking the address of a local, which had prevented tail calls. JavaScript 1.04x, minified 1.05x, TypeScript
  1.03x, TSX 1.04x, d.ts 1.01x.
* Kept, small or neutral: one variable or argument without the list stack (0.98 to 1.03x), statements (1.02x), types (d.ts 1.06x, TypeScript 1.01x, TSX 0.98x), class and
  interface members (0.98 to 1.03x), import and export names as bytes (0.97 to 1.03x).
* Rejected: prefetching the memory for nodes (1.00x), the statement jump inside of the list loop (0.96 to 1.02x), `binary` never inlined to save code size (0.98 to
  0.99x).
* Rejected: the idea of `rst.rs`, jumping over simple operands in one go with SIMD, tried on argument lists of up to 8 leaves in the variant with leaves: 0.98 to 1.01x.
  In place it is not possible, since every name has to be hashed and written.
* Experiment: the faster leaf and comments pass of the agent `leaves` below both variants (in place / leaves): JavaScript 38.81/38.76, minified 38.61/43.05, TypeScript
  41.87/41.80, TSX 37.32/37.83, d.ts 37.19/42.90. With it the two variants are equal on JavaScript, TypeScript and TSX; in place stays ahead on minified files and d.ts.
* For orientation, from the simulator and not from perf: instructions per token of the version in place went from 85.6 to 56.7 on JavaScript, 67.6 to 62.9 on TypeScript
  and 76.8 to 67.4 on d.ts.

## What is missing

* Laxer than oxc_parser, like the flat parsers and the README list: const/using without a value, `using` right behind a `case`, new.target outside of functions, duplicate
  exports, escapes in keywords, adjacent JSX elements, order and combination of modifiers, statements and implementations in ambient code, places of `this` parameters,
  decorators in invalid places, quoted module names without `declare`, reserved type names, `a as b<<c`.
* Stricter than oxc_parser on purpose: JSDoc types (`?a`, `a!`), reserved words as names of types, nameless `class {}` as a statement, a function as the body of a loop,
  `for (const a: b of c)`, `import` and `export` inside of blocks, `await` in the parameters of an async arrow in scripts, `a as b = c`, a name on the next line behind
  `export type`, several types in one `${..}` of a template literal type.
* Programs that the lexer takes apart wrongly come out wrong here too: they are refused, or in a few cases (escapes in names of types, `>>` behind them) another tree
  comes out.
* The time for type arguments nested in each other grows faster than their length: 7.7 to 9.7 times the instructions for 4 times the length (measured on an earlier
  version). It stays bounded by the depth of the nesting.
* The parser must not be given tokens of a text that the lexer has refused: it panics on strings and templates without an end, as the leaf pass of `common` does.
* Nobody uses the public rules yet, so that interface is tested only by my own tool.
* Two of my checks ran by mistake outside of `heavy`: about one minute until 13:56:33 and about three minutes until 14:32:30 UTC. No accepted run lies in these windows; a
  waiting one may have been delayed. Both scripts now take the lock themselves.
* Not looked at and not run, as asked: $S/unseen, $S/unseen_ts, $S/heldout. oxc_parser was never timed.

## Remarks on shared code

* common: `comments::attach` costs 2.9 to 5.5 instructions and about 0.036 wrong predictions per token (simulated). The agent `leaves` has a faster one and a faster leaf
  pass; both are worth merging for all designs.
* common: `comments::attach` differs from oxc_parser where that one reads a place twice, for example `await/*\n*/=1`, `{}.continue/* */*=a`, `case/*\n*/&a`.
* common: `Marks::pure` and `Marks::no_side_effects` search a list for every token asked about. A bitmap saved 6 instructions per token in files with such comments (I
  have one in my crate).
* common: the `layout!` and `none!` macros and the hash helpers are private, so I had to copy them. `tag!` cannot be used in patterns, nor for enums that hold nodes
  themselves (`ModuleExportName`).
* common: ids written by `raw` as bytes read back as the complement, ids written through `node_id` as the number itself. They are unique, but the two kinds are mixed.
* bench: `.ts` and `.tsx` are lexed with `source_type_module: false`, because their source type is undecided. So a regular expression or JSX element right behind a
  top-level `await` comes as a division or a less-than, and no design can accept it.
* bench: the brief calls `.ts` files modules, but `SourceType::ts()` is undecided, so every design has to find out by itself what the file is. `common::program` just
  copies the source type of the input.
* bench: `--fuzz` prints only one sample per kind for what a design refuses and oxc_parser accepts, which hides others. A sample by `--tokens` alone is dominated by giant
  JavaScript files; use `--max 300000`. The corpora contain no `.jsx` files (188 made from TSX files are in $S/ast/work-descent/jsx).
* Not a proof: `refused by the flat parsers too`. `rdt.rs` also refuses `@a<b> export class x{}`, `class x{@new a [y]}` and `for (await using of of b)`, which oxc_parser
  accepts. Other designs ported from it probably do the same.
* Lexer bug not in lexer-bugs.txt: a block comment whose only line break is U+2028 or U+2029 gets the kind SingleLineBlock; oxc_parser says MultiLineBlock
  (crates/oxc_lexer/src/pipeline/carve/comments.rs, line 81). This is a different `Program::comments` for every design.
* Lexer bugs not in lexer-bugs.txt, all with examples in $S/ast/work-descent/lexer.txt: `>>` stays whole behind `asserts` in type arguments (`x<y<asserts b>>()`) and
  behind a name with an escape (`c<a<a\u{62}<b>>>(d)`, another tree); with JSX on, `export default(class{}<x)` and `x?(y):<a>()=>b=>z:w` are read as elements; `-->` at
  the start of a line is no comment in scripts when JSX is on.
* Lexer: `jsx_depth += 1` in crates/oxc_lexer/src/pipeline/disambiguate/context/jsx.rs, line 58, can overflow and then panics in builds with overflow checks.
* Tools for other designs in $S/ast/work-descent (they use `ast_descent::all()`, exchange that): `grow/src/bin/every.rs` with `areas.txt` (all short programs, damage by
  tokens and by characters, three parsers), `product*.py`, `words.py`, `deep.py`. They found many differences that the corpora, the case lists and `--fuzz` had not.

## Advice

Merge the faster leaf and comments passes of the agent `leaves` into `common` first: they help every design, and with them my two variants are equal on JavaScript,
TypeScript and TSX. For this parser itself I see no large step left that keeps it conventional. My last experiments gave 0.96 to 1.03x each, which is mostly within the
noise. By the simulator about 640 wrong predictions per 1,000 tokens remain on JavaScript, mostly at four places: which statement starts, which operand starts, what
follows an operand, and what follows a name. At 16 to 20 cycles each that would be roughly a quarter to a third of the time (an estimate from the simulator, not a
measurement). In TypeScript misses of the instruction cache come on top (0.62 per token against 0.17). Both need another design, such as `threaded`, and not more tuning
here. On files over 300 KB memory seems to be the limit (50 instead of 38 cycles per token), which will concern every design that writes `oxc_ast`; only smaller nodes
would help there. Before the final comparison I would run my short-program and character-damage tools on the other designs, and add the three programs that the flat
parser refuses to the case list.
