# Parsers that write `oxc_ast`

Every parser in here takes the tokens of `oxc_lexer` and returns the `Program` that `oxc_parser` makes of the same text. What came of the comparison is [one page up](../README.md#with-oxc_ast-instead-of-the-flat-tree).

| crate | what it is |
|---|---|
| `descent/` | conventional recursive descent for JavaScript, JSX, TypeScript and `.d.ts`, on stable Rust. `descent` makes names and literals when it meets them, `descent-leaves` all of them in advance |
| `descent-ahead/` | the same languages, conventional and on stable Rust as well, with two passes in front of the rules, 2,048 tokens at a time: one makes the nodes of all names and literals, the other notes for every token how long the operand is that starts there and what follows it, so that most rules need one comparison. Faster than `descent` on JavaScript, slower on `.d.ts` |
| `threaded/` | the same languages in small steps that tail-call each other, declaration files in functions with loops. Needs `become` and `extern "rust-preserve-none"`, two unstable features |
| `automaton/` | the automaton for JavaScript (`single` from `../joined`; `automaton/lanes/` compiles a reduced version of it) with the best builder for it: one tail-called step for every operator, bracket and keyword |
| `inplace/` | three other builders behind the same automaton: right to left with every node at its place at once (`inplace`), token by token (`inplace-ordered`), a loop for each kind of work, without branches (`inplace-uniform`) |
| `common/` | what all of them share: reading the lexer's output, names and literals (`leaves.rs`), comments (`comments.rs`), nodes written as plain memory (`raw.rs`), and assertions that `oxc_ast` is laid out the way the code believes |
| `oracle/` | `oxc_parser`, which says what is right |
| `bench/` | timings, comparisons with `oxc_parser`, damaged programs |
| `cases.txt` | short programs, one in a line, that some parser once got wrong |

## What "the same tree" means

* Equal by `ContentEq`, which leaves out spans, ids and what literals look like in the source (`raw`), so these are compared separately. For programs of up to 2,000 bytes every field is, printed with `Debug`.
* The same span for every node.
* The same comments: position, kind, what they belong to, line breaks around them, and what they say (`#__PURE__`, `@license`, ..).
* The same source type (a `.ts` file is a module or a script depending on what is in it), hashbang and directives.
* A `node_id` for every node that no other node has. The numbers are others than those of `oxc_parser`, which follow the order in which it makes the nodes: they come from the token that a node belongs to,
  `4 * token + 4 + which`, so that no parser has to count. Nothing in the toolchain relies on the order: `oxc_semantic` gives every node a new number before the linter, the mangler or the React compiler read one.
* No vector claims room for more elements where a node lies, so that tools can push to all of them, and no symbol, reference, scope or label has a number yet.

The trees can be used, not only compared: 19 tools of oxc (semantic analysis, code generation with source maps, ESTree, transformer, minifier, isolated declarations, React compiler, formatter, linter with fixes and others) have given the
same output, byte by byte, for the trees of `descent`, `threaded` and `automaton` as for those of `oxc_parser` on 2,373 real files ([report](../reports/oxc-ast-round3-tools.md)). A tree refers only to the source text and to the arena: the
parser, the tokens and the padding behind the text may go before it. Raw transfer to JavaScript (`napi/parser`) works.

**What is missing for a replacement of `oxc_parser`:** the other fields of `ParserReturn` (the module record, irregular whitespace, a list of errors: these parsers only say at which token they gave up), most of the early errors that `oxc_parser`
reports on programs that have a tree, and Flow.

**Options of `oxc_parser` that these parsers do not have.** Parentheses are always kept (`preserve_parens: true`), and patterns of regular expressions stay text (`parse_regular_expression: false`). The formatter wants no parentheses and
panics when it meets a `ParenthesizedExpression` or `TSParenthesizedType`; the linter wants parsed patterns, and without them its rules about regular expressions silently report nothing. A short pass over the tree makes up for each. The linter
also needs the module record, and the irregular whitespace, which `Tokens::irregular_whitespaces` has. `return` outside of functions is accepted only with `SourceType::cjs()`, `%name()` of V8 never.

**What they refuse although `oxc_parser` accepts it.** The tail-calling parser: `a as b = c` and the like; `class {}` as a statement; a function as the body of a loop; `for (var [a] = b in c)`, `for (let a = 1 of c)`; `import` and
`export` inside of a block or behind a label; `export type`, `export interface` and `export namespace` with the name in the next line; `async declare function`; reserved words in predicates; types with something unfinished inside of a template. V8 or TypeScript refuse all of that, too. The conventional parsers refuse in addition `await` in the
parameters of an async arrow function in a script, which the language forbids as well. All refuse `<a>{...b, c}</a>`, which JSX does not have, and, where it is not known whether a source is a script or a module, `await` in front of a regular
expression, which the lexer has read as divisions. The tail-calling parser takes no file of more than 16.7 million tokens.
The automaton is for JavaScript alone, without JSX, and leaves out decorators, `accessor`, `using`, `import defer` and `import source`; the names `yield`, `let`, `static` and `await`, and `async` in front of `[` or `*` at the start of a
statement or behind a comma; `case` or `break` renamed in lists of imports and exports, `case a, [b]:`, `for (var a = b in c)`; `new new a`, `new super.a` and `new import.meta.a`; `++` and `--` in front of anything that does not begin with a
name, `this` or `super`; a class that extends a class, a function, `new a`, `import(a)`, `a?.b` or a template; `await` and `yield` in the default values of a pattern that is assigned to; more than 120 brackets within each other, and files of
more than 8.3 million tokens. It has to know whether a source is a script or a module. The builders in `inplace/` refuse the same and accept a `const` without a value. `automaton+descent` reads all of that.

**What they accept although `oxc_parser` refuses it:** besides the early errors, for example modifiers in a wrong order, `let a!: b = 1`, `class a { constructor }`.

**Two weaknesses of the tail-calling parser** that only somebody will meet who looks for them: arrow functions in default values of arrow functions, `(a = (a = (a = b) => c) => c) => c`, take memory that grows with the square of the
nesting (3,000 levels, 21 KB: 399 MB, with `descent` 17 MB), and `x = a<b<b<b..` in TypeScript takes such time (8,000 levels, 16 KB: some 8 seconds, with `descent` a tenth of a second). In every design, and in `oxc_parser`, nested parentheses with a
`/*#__PURE__*/` in front of each take time that grows with the square of their number.

## How it was checked

Enough to trust the timings, not enough to ship it. These parsers gave the tree of `oxc_parser`:

* on all real files I have: 13,331 of TypeScript and 3,920 of JavaScript from npm, and some 13,000 others,
* on the 2,194 short programs in `cases.txt` and `../generator/cases.txt`, 1.3 million programs from lists of words, operators and constructs, and 39,362 fixtures of other parsers,
* on 4 million damaged pieces of real files, also under AddressSanitizer and with all assertions (`cargo build` with `-C debug-assertions=on` and the feature `ast-threaded/checks`), which look for reads outside of the lanes and for blocks that are
  too small.

The last mistakes that turned up were reads of a name whose place had been used again, in programs with some hundred tokens between a name and its use. More of that kind may be left: finish the checks before you build on one of them.

## Running it

```bash
research/parser-designs/tools/fetch.sh /tmp/inputs
```

```bash
cd research/parser-designs/ast && RUSTC_BOOTSTRAP=1 cargo build --release
```

```bash
cd research/parser-designs/ast && ./target/release/ast-bench --check /tmp/inputs/js /tmp/inputs/ts
```

```bash
cd research/parser-designs/ast && ./target/release/ast-bench --only descent,threaded,automaton --rounds 7 /tmp/inputs/js
```

`--oxc` times `oxc_parser` in the same rounds. **I have not done that**, as you asked. `--cases cases.txt` runs the short programs, `--fuzz 60` damages real files for a minute, `--help` lists the rest. The design `automaton+descent` is the automaton with the conventional parser for what it refuses.
On stable Rust, build with `--no-default-features --features descent,descent-ahead`.

**In a build of your own** pass `-C target-cpu=x86-64-v3` as `../.cargo/config.toml` does here. Without it the trees are the same, but on minified JavaScript `threaded` has taken about five times as long and `descent` 1.3 times.

**Memory.** `descent`, `descent-ahead` and `threaded` ask the arena for one block that is enough for any program with so many tokens, around 256 bytes for a token and more for names and literals, use what they need and give back the rest. What
stays is 36 to 43 bytes for a token with `descent` (`oxc_parser`: 37 to 56) and 56 to 72 with the others, which make the nodes of all names and literals. The automaton gives nothing back: 154 to 183 bytes for a token of ordinary JavaScript, and at
least 256 KB for a file.

**Stack.** The conventional parsers give up by themselves 5 MB below where they were called. A thread with less stack than that, 2 MB is usual in Rust, overflows earlier, as it does with `oxc_parser`; most things may be nested deeper than there,
chains of unary operators and parentheses around types less deep.

**Look at the lexer's errors before you parse** (`Tokens::diagnostics`), as `ast-bench` does. On a text that the lexer has refused, for example one that ends inside of a string or a template, the parsers may give a wrong tree or panic.

**Large pages** help every parser that writes `oxc_ast`, most on files above 60 KB, if the system hands them out on demand (`madvise` in `/sys/kernel/mm/transparent_hugepage/enabled`, with glibc):

```bash
GLIBC_TUNABLES=glibc.malloc.hugetlb=1 ./target/release/ast-bench --only descent,threaded /tmp/inputs/js
```
