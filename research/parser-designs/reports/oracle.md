# Is the tree that `rd` writes really the JavaScript syntax tree?

Agent "oracle". Folder: /tmp/claude-0/s/869047970030/scratchpad/swarm/oracle (paths below are relative to it).

## Answer

**On real code: yes, with one exception in 31,244 files.** On all 3,954 corpus files (21,030,987 tokens) role and link of
every token are what the AST of `oxc_parser` implies, also with the original `rd`. All timings against `rd` on the corpus
were therefore timings against a correct tree. In 27,290 valid files of 165 other npm packages (82 M tokens) the original got
one file wrong: `vega/index.js`, where the link of `with` in an import attribute was never written.

**On code real files do not contain: no.** The original `rd` has 34 kinds of mistakes. Of my 111 minimal programs it accepts
99 that are syntax errors, refuses 7 that are valid and builds a wrong tree for 5. It accepts 136 of the 676 grammar
violations in test262-parser-tests (`fail`), and its time doubles with every level of nested default values. Checks of other
parsers against it on generated or damaged code were wrong in part.

**The corrected `src/rd.rs` has no known mistake left** (28 M damaged programs on the final version, 104 M on states of it
that differ only in three rare checks, test262-parser-tests, both sets of real files). It costs about 1% speed: 1.012 +-
0.006 times the cycles on corpus/x, mean over 20 code layouts.

**The tape holds the whole tree.** `src/reader.rs` rebuilds oxc's nodes (type, first and last token) from roles, links and
token kinds alone, without looking at the text, line breaks or precedence. All 16,506,717 nodes of the corpus and all
65,396,234 of the other packages come back.

## To take over

The lab has the corrected `rd.rs` since 08:22, in my version of 07:14. Three rare checks in it still take quadratic time on
contrived input. `src/rd.rs` here is the lab's file of 08:22 with those made linear; all results below are about this
version.

`python3 -I tools/merge_into.py <lab folder>` brings any state of the lab up to date. It writes nothing if it does not
recognize a place.

- `src/rd.rs`: replaced if it is the original, else only the three checks are changed (`tools/fix5.py <rd.rs>` does just
  that).
- `src/oracle.rs`, `src/reader.rs`, `src/bin/oracle.rs`, `src/bin/nest.rs` and six dependencies for the checks. **Not in the
  lab yet.**
- `src/lean.rs`: the link of `with` in import attributes, and the end of `new async function () {}`. The lab has both.
- `src/input.rs`: `is_module` took three corpus files with a long `export{..}` at the end for scripts (three.module.min.js in
  corpus/min and corpus/x, ktx-parse.module.js), which the corrected `rd` refuses. The lab now looks at tokens; that is right
  for all files here.

## The tool

    cargo build --release                                      # as always through tools/heavy
    ONLY=rd,v4 target/release/oracle files <file or dir>...    # real code
    ONLY=rd,v4 target/release/oracle nodes <file or dir>...    # rebuild the AST's nodes from the tape alone
    ONLY=v4 target/release/oracle mutate 6000000 seeds data/t262/package/pass       # damaged programs
    ONLY=v4 target/release/oracle list lists/rd.jsonl lists/v3.jsonl                # programs that found mistakes
    ONLY=rd target/release/oracle t262 data/t262/package
    target/release/oracle snippet 'a = b\n++c'                 # the tapes side by side
    tools/verify.sh rd,rdl <out dir>                           # everything, 10 minutes for two parsers
    tools/coverage.sh                                          # what of rd.rs and of the checker the checks never execute

It works for every parser in `all()`, full tape or lean: links that a lean tape leaves out are asked from the parser
(`full_link`) or derived from its lanes. A parser that does not return is reported with the program it hangs on. For a parser
that does not validate, `VALID=1` shows only programs without any error. More in the head of `src/bin/oracle.rs`.

What it does. It walks the AST of `oxc_parser` (`preserve_parens`), finds the token at every byte offset and writes down the
role and link of every token, also of tokens the AST has no node for (commas, `;`, modifiers, `as`). Every token must get
exactly one role, and its kind must fit. Then it compares role by role after `NORM` and link by link where `HAS_LINK`. For
programs oxc refuses it separates violations of the grammar from "early errors" (rules the specification puts next to the
grammar, see below), which a parser of this kind may leave out.

Is the checker itself right?
- Damaged tapes: 412,000 changed roles and 232,050 changed links in 2,060 files that use all 113 roles. Every one was
  reported, at the right token, and nothing else.
- It is independent of `rd`: no code is shared but the names of the roles.
- `oxc_parser` could be wrong in the same way as `rd`. So V8 12.4 (compile only) and acorn 8.16 judged 2,049,202 mutants on
  which both agree. All disagreements are choices or mistakes of V8 or acorn: `f() = 1` (V8 accepts it, as browsers must),
  `async () () => a` (acorn accepts it), `class A { s\u0065t<newline>x(v) {} }` (V8 refuses it), top-level `return`. No
  mistake shared by `rd` and oxc was found.
- Coverage: what the checks never execute in the checker are complaints and TypeScript. In `rd.rs` 3,703 of 3,766 regions are
  executed; the others are tables computed by the compiler, code for `v3` and `v4` (`patch`, marks) and refusals only `patch`
  can reach. One real gap showed up (a static block in the parameters of an async arrow function) and is now tested in
  `lists/uncovered.jsonl`.

Not covered: TypeScript, JSX, decorators, `accessor` fields, `using`, import phases, V8 intrinsics (`%f()`); what is inside
of tokens (regular expressions, escapes, numbers); where an error is reported; the depth and level lanes, except through the
links derived from them. Covered are the 102 other node types of oxc's JavaScript AST (`TemplateElement` and `Elision` only
through their tokens) and all 113 roles. The corpus alone has 93 of the types and 109 of the roles; it never has import
attributes (`WITH`, `ATTRS`), `#!`, static blocks, `new.target`, `#a in b` and the `with` statement, and only a few of
`for await`, tagged templates, `debugger`, `import.meta`.

## Mistakes of the original `rd`

`lists/rd.jsonl` has all 111 programs, one a line. `ONLY=old target/release/oracle list lists/rd.jsonl` shows what the
original says (it is still here as `src/rd_old.rs`, parsers `old` and `oldl`). M = as a module, <nl> = line break.

| What | Programs |
|---|---|
| Wrong tree: `yield` in an arrow function in a generator | `function* a(){ () => yield }`, `function* a(){ [b = () => yield] = c }` |
| Wrong tree: `async` read as the class name | `new async function(){}` |
| Wrong tree: argument of `yield` missed | `function* a(){ yield of }` |
| Wrong tree: `let` behind a label is a name | `a: let<nl>a` |
| Link never written | M `import a from "a" with {type: "b"}` |
| Valid, refused | `function* a(){ b => c * yield }`, `async function a([a = () => await]) {}`, `new yield`, `if (a) let<nl>{ 0 }` |
| Exponential time | `x = (a1 = (a0 = 1) => 1) => 1`, nested 30 deep: about 300 bytes, 2^30 steps. Same for `[a = [b = ..]] = 1` |
| Error forgotten when parameters are read again | `f() = (a, ...b) => c` |
| `{b = 1}` outside of a pattern | `[a = {b = 1}] = c`, `[{a=a}.a, {}] = a` |
| Assignment to what is no target (14 programs) | `a()++`, `(0)--`, `new a++`, `a?.b = 1`, `-a.b = 1`, `(a, a.b) = 1`, `for (a + b.c of d);` |
| `??` next to `\|\|` or `&&` | `a \|\| b ?? c` and the three others |
| `#a in` as an operand | `#a in #a in c`, `1 + #p in a`, `for (#p in a);` in a class |
| `super` | `super.#x`, `new super()`, `new super` |
| Meta properties | `new.a`, M `import.a`, M `import.` |
| `import()` | `import()`, `import(...a)`, `import(a, b, c)` |
| Tag with `?.` | <code>a?.b\`\`</code> |
| `yield`, `await` where there is none | `function* a(){ () => yield a }`, `async function a([a = a => await a]) {}` |
| Names missing | `class {}`, `class extends a {}`, `function () {}` |
| Parameters of accessors | `({set a(){}})`, `({get a(b){}})`, `({set a(...b){}})` |
| Modifiers without a method (8) | `({get a: a})`, `({*a: a})`, `({async get a(){}})`, `class A { async a }`, `class A { *a = 1 }` |
| `extends` with an operator | `class A extends -a {}`, `class A extends a-- {}` |
| Rest not last or with a default | `var [...a, b] = c`, `(...a, b) => {}`, `function a([...a = b]) {}`, `[...a, b] = c` |
| Pattern without a value | `let {}`, `var a, []`, `const {}` |
| `return` outside of a function | M `return`, `class A { static { return } }` |
| Two defaults | `switch (a) { default: default: }` |
| Declaration as a body | `if (a) const b = 1`, `if (a) let b`, `a: class b {}`, `if (a) function* b(){}`, `do let a; while (a)` |
| Heads of `for` | `for (let.a of b);`, `for (async of a);`, `for (let a, b in c);`, `for await (a of b);`, `for (let a = 1 of b);` |
| `yield`, `await` as names | `function* a(yield){}`, `function* a(){ yield: 0 }`, M `var await`, `async a => ({await})` |
| `import`, `export` in the wrong place | `import a from "a"` in a script, M `{ export let a }`, M `a: export {}` |
| Clauses of `import` and `export` (12) | M `import a, from "a"`, M `import a {b} from "a"`, M `import {default} from "a"`, M `export {class}`, M `export let` |

V8 and acorn say the same as oxc about 107 of the 111. The other four: V8 accepts `f() = ..` and `a()++` on purpose, acorn
accepts `[{a=a}.a, {}] = a` and `new super()` by mistake.

## What was changed in `src/rd.rs`

About 450 lines more, 2,352 in all, nearly all for rare constructs and out of the hot path.

- Contexts got `return` allowed, top level of a module, body of a statement. `RESERVED` says per kind in which context it is
  no name.
- `??` has a binding power of its own; `coalesce` looks for `&&` and `||` in its operands.
- `target_start` reads the finished part of the tape backwards to see whether something is an assignment target. `a`, `a.b.c`
  and `this.a` are recognized before that.
- `covers` counts the `{a = 1}` that no pattern has claimed; before, one position was kept and could be lost.
- An error once found is never reset (`(a, ...b) =>` did that).
- `known`: when a literal or a group turns out to be a pattern or parameters, default values and computed keys are taken from
  the tape instead of being read again. That ends the exponential time.
- Methods with a modifier go through `method`, which checks accessors; fields and properties refuse modifiers.
- Heads of `for`, clauses of `import` and `export`, meta properties, `import()`, class and function names: the missing
  conditions.

Decisions you may want to change:
- **`return` at the top level passes unless the file is a module.** The tape has only `module: bool` and cannot tell a script
  from CommonJS, where it is allowed. Refusing it cost 6 valid files in the other packages.
- `f() = 1` and `f()++` are refused, like in oxc and acorn. V8 accepts them in sloppy code.
- A comma behind the parameter of a setter passes (not in the grammar, but V8, acorn and oxc take it).
- `import.meta` passes in scripts too (an early error).

Still left out, as before: early errors, that is, rules that need names, strict mode or the inside of tokens. Names declared
twice, `break` and `continue` without a target, labels used twice, `super()` in the wrong place, private names nobody
declared, strict mode (octal numbers, `with`, `delete a`, reserved words such as `static`), `const` without a value, `yield`
and `await` expressions in parameters, two `constructor`s, duplicate `__proto__`, invalid regular expressions. The corrected
`rd` does find a few of them: labelled functions as bodies of loops, `await` in the parameters of async arrow functions, some
escaped keywords.

## Checks

| | corrected `rd` and `rdl` | original |
|---|---|---|
| corpus: 3,954 files, 21.0 M tokens | same tree | same tree |
| 165 other packages: 27,290 valid files, 82 M tokens | same tree | 1 wrong tree |
| test262-parser-tests, pass and pass-explicit: 1,981 each | same tree | 1 wrong tree, 1 refused |
| fail: 676 violations of the grammar | refuses all | accepts 136 |
| fail and early: 655 programs with early errors only | takes 637, with the right tree | takes all, one with an odd tree |
| fail and early: 24 programs oxc takes too (outdated tests, top-level `return`) | same tree | same tree |
| misc/pass and my seeds: 109 programs in ES2025 | same tree | 1 wrong tree, 1 refused |
| misc/fail: 113 syntax errors | refuses all | accepts 25 |
| 10 M mutants of small programs | all right | accepts 66,949 syntax errors, refuses 1,344 valid, 17,494 wrong trees |
| 10 M mutants of programs full of patterns | all right | 38,640, 2,887, 28 |
| 2 M mutants of corpus code, up to 120 tokens | all right | 13,788, 10, 2 |
| 6 M mutants with `/` and regular expressions in odd places | accepts 2 to 5 syntax errors that the lexer hides, see below | not run |

"All right": refuses every violation of the grammar, takes every valid program, builds the right tree. The original's 17,494
wrong trees are nearly all the missing link of `with` in import attributes. The mutants are cut from 2,700 small programs
(test262-parser-tests, misc/pass, `seeds`) or from the corpus; one to six tokens are deleted, doubled, swapped or replaced.
Both saw the same ones (seeds 302 to 304, `data/verify.301`). The final version passed 28 M others of the same kinds (seeds
402 to 405, `verify`).

Records: `t262.rd.txt` has every program of `fail` and `early` with what `rd` and oxc say about it, `misc.fail.rd.txt` the
same for misc/fail, `more.final.txt` and `more.nodes.final.txt` the other packages. `data/earlier-results` has the output of
earlier runs, among them the ones with V8 and acorn (`cross*`).

## Effect on speed

Everything through `tools/perf`, `project`, cycles per token of the parse stage, all grammar checks included, lexing not
included, lanes: `rd` and `old` write role and full links, `rdl` and `oldl` role and the links of the lean tape.

One binary cannot answer this. With `rd.rs` unchanged, the corrected `rd` was 2% faster than the original in one build and 4
to 5% slower in the next. So I built `project` 20 times with the functions in a random order (`tools/layouts.sh`: same
machine code, other addresses):

| corrected / original, cycles | `rd` | `rdl` | range over layouts, `rd` | range, `rdl` |
|---|---|---|---|---|
| corpus/x | 1.012 +- 0.006 | 1.004 +- 0.008 | 0.96 to 1.06 | 0.93 to 1.10 |
| corpus/js | 1.013 +- 0.005 | 1.010 +- 0.005 | 0.98 to 1.06 | 0.97 to 1.05 |
| corpus/min | 1.008 +- 0.005 | 1.007 +- 0.005 | 0.97 to 1.04 | 0.97 to 1.05 |

(+- is the standard error of the mean.) Median over the layouts on corpus/x: rd 20.26 cycles/token, original 19.87, rdl
19.42, original 19.26. Instructions per token, original -> corrected: react-dom.development 38.91 -> 39.34 (`rdl` 37.59 ->
36.85), react-dom.production.min 42.31 -> 42.58 (40.71 -> 39.98), three.module 37.92 -> 38.62 (36.51 -> 36.04). The three
rare checks were made linear after the timing; these counts did not change by that.

The final build, one accepted run each (`perf.last.txt`; one layout, so differences of a few percent mean nothing):

| cycles/token | rd | original | rdl | original | lexer |
|---|---|---|---|---|---|
| corpus/x | 20.32 | 19.83 | 19.73 | 19.91 | 30.02 |
| corpus/js | 20.80 | 20.32 | 20.01 | 19.99 | 27.33 |
| corpus/min | 23.68 | 23.40 | 22.70 | 22.76 | 14.72 |

**For all other measurements:** repeating a run of one binary does not help against this, the bias is in the binary. Two
recursive descent parsers in one binary can differ by 5% for no reason. Small gains need several layouts (`tools/layouts.sh`,
`tools/run_layouts.sh`, `tools/layout_stats.py`; one `perf` command of 23 s covers ten layouts). A 1.7x is not in doubt.

## Other findings

**`oxc_lexer` cuts some valid code wrongly** (`lists/lexer.jsonl`: 11 valid programs, which oxc_parser, V8 and acorn accept;
none of it occurs in 31,244 real files). It takes `/` for the start of a regular expression, or the other way round, behind:
- an import or export clause on several lines: `import a<nl>from "a"<nl>/r/`, `export * as a<nl>from "a"<nl>/r/`,
  `import "a"<nl>with {}<nl>/r/`
- class and function expressions behind `export default`: `export default (class {} / a)`,
  `export default - class {}<nl>/a/g`
- `for await (async of /r/)`, `break a\u{61}<nl>/r/` with an escaped label, `if (a) let<nl>a<nl>/b/g`

It also takes U+0085 and U+200B for white space (the last two programs of the list), which oxc_parser, V8 and acorn refuse. A
tape parser cannot repair any of that. And a caller must look at `tokens.diagnostics()`: the lab's `Tape` does not carry the
lexer's errors, so an unterminated string alone does not make a parser refuse.

**`v4`** (automaton, with `rd` behind it, state of 08:23): right on the corpus, the other packages, all of
test262-parser-tests and my lists. In 56 M mutants one kind of mistake: it takes a number as key or value in import
attributes, `import "a" with {b: 0}` and `with {0: "b"}` (107 mutants). My earlier findings against its state of 07:31 (47
syntax errors of `lists/rd.jsonl` accepted, wrong trees for `a: let<nl>a` and `function* a(){ () => yield }`) are settled.
Without `rd` behind it (`NOFALL=1`) the automaton refuses some rare valid code (10 of the 12 valid programs in
`lists/rd.jsonl`), as intended, and builds no wrong tree in the lists.

**`v3`** is right on the corpus but does not only refuse rare code, as the brief says: it also builds wrong trees without a
word. In the other packages 14 files are wrong (apexcharts and traceur: `import` without `;`, photoswipe:
`class v extends class extends class`, a method named `function` in stylus and `enum` in web3, ghost, tern) and 18 are
refused (`lists/v3-real.txt`). `lists/v3.jsonl` has 167 small valid programs it got wrong, e.g. `return<nl>{}`,
`var a<nl>[]`, `a++<nl>++b`, `class a { if }`. On `) ( { yield a }` and on `new class let { }();` it never returns.

**`v1`** and **`v2`** read a link they have never written on every `import(..)` (skel.rs:202, skel2.rs:384). In buffers full
of zeros that goes unnoticed; the oracle fills the lane with 0x77777777 first, and they crash.

**`instr.sh`** counts everything in `lab::` but the lexer, so also the tables `v4` builds when `all()` is called: 209.7
instructions per token for the original `rd` on react-dom.development.js instead of 38.9. `tools/instr_rd.sh` counts one
parser's own functions.

**`perf`**: in one accepted run all numbers of the first two seconds were 1.5 times too high, the lexer's too. The checks
before and after a command do not see such a disturbance. Ratios within a round are not affected.

## Limits, and what is not proven

- "No known mistake" is a statement about these tests, not a proof.
- `rd` calls itself for every level of nesting and has no limit: with 8 MB of stack it is killed at 37,000 to 260,000 levels
  (`target/release/nest rd array` and so on), the original at about the same. Long lists, chains, sums and statement lists
  have no limit.
- Time is linear in all 39 shapes of `src/bin/nest.rs` (`tools/growth.sh`), which were chosen after reading every loop in the
  file.
- Not compared: where errors are reported, only whether.
- Whether an error is an early one was decided with the text of the specification and checked with acorn (its "recoverable"
  errors switched off) on 34,886 mutants; by kinds, not one by one.
- Speed was measured on this machine only.
