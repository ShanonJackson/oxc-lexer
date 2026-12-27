# Parsers that write `oxc_ast`

Every parser in here takes the tokens of `oxc_lexer` and returns the `Program` that `oxc_parser` makes of the same text. What came of the comparison is [one page up](../README.md#with-oxc_ast-instead-of-the-flat-tree).

| crate | what it is |
|---|---|
| `descent/` | conventional recursive descent for JavaScript, JSX, TypeScript and `.d.ts`, on stable Rust. `descent` makes names and literals when it meets them, `descent-leaves` all of them in advance |
| `threaded/` | the same languages in small steps that tail-call each other. Needs `become` and `extern "rust-preserve-none"`, two unstable features |
| `automaton/` | the automaton for JavaScript (`single` from `../joined`; `automaton/lanes/` compiles a reduced version of it) with the best builder for it: one tail-called step for every operator, bracket and keyword |
| `inplace/` | three other builders behind the same automaton: right to left with every node at its place at once (`inplace`), token by token (`inplace-ordered`), a loop for each kind of work, without branches (`inplace-uniform`) |
| `common/` | what all of them share: reading the lexer's output, names and literals (`leaves.rs`), comments (`comments.rs`), nodes written as plain memory (`raw.rs`), and assertions that `oxc_ast` is laid out the way the code believes |
| `oracle/` | `oxc_parser`, which says what is right |
| `bench/` | timings, comparisons with `oxc_parser`, damaged programs |
| `cases.txt` | short programs, one in a line, that some parser once got wrong |

## What "the same tree" means

* Equal by `ContentEq`, which leaves out spans, ids and what literals look like in the source (`raw`), so these are compared separately.
* The same span for every node.
* The same comments: position, kind, what they belong to, line breaks around them, and what they say (`#__PURE__`, `@license`, ..).
* The same source type (a `.ts` file is a module or a script depending on what is in it), hashbang and directives.
* A `node_id` for every node that no other node has. The numbers are others than those of `oxc_parser`: they come from the token that a node belongs to, `4 * token + 4 + which`, so that no parser has to
  count. Whoever relies on their order has to number them anew.

**What is missing for a replacement of `oxc_parser`:** the other fields of `ParserReturn` (the module record, irregular whitespace, a list of errors: these parsers only say at which token they gave up), most of the early errors that `oxc_parser`
reports on programs that have a tree, and Flow.

**What they refuse although `oxc_parser` accepts it.** The tail-calling parser: `a as b = c` and the like; `class {}` as a statement; a function as the body of a loop; `for (var [a] = b in c)`, `for (let a = 1 of c)`; `export` inside of a
block; `asserts a` outside of return types; reserved words in predicates; `export type` with the name in the next line; types with something unfinished inside of a template. V8 or TypeScript refuse all of that, too. The conventional parser refuses in addition `await` in the parameters of an async arrow function
in a script, which the language forbids as well. The automaton is for JavaScript alone, without JSX, and leaves out decorators, `accessor`, `using`, `import defer` and `import source`, the names `yield`, `let`, `static` and `await`, `new new a`, `++(a)`, a class that extends a class or a function,
`await` and `yield` in the default values of a pattern that is assigned to, and more than 120 brackets within each other. The builders in `inplace/` refuse the same and a little more.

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
On stable Rust, build with `--no-default-features --features descent`.

**Look at the lexer's errors before you parse** (`Tokens::diagnostics`), as `ast-bench` does. On a text that the lexer has refused, for example one that ends inside of a string or a template, the parsers may give a wrong tree or panic.

**Large pages** help every parser that writes `oxc_ast`, most on files above 60 KB, if the system hands them out on demand (`madvise` in `/sys/kernel/mm/transparent_hugepage/enabled`, with glibc):

```bash
GLIBC_TUNABLES=glibc.malloc.hugetlb=1 ./target/release/ast-bench --only descent,threaded /tmp/inputs/js
```
