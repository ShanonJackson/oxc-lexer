# consume: is the token tape a usable syntax tree?

All numbers are core cycles per token of the lexer (the same denominator for both formats), medians of paired rounds, from accepted
`tools/perf` runs with tag `consume`. "Project" is `corpus/x` (3,776 files, 16,483,277 tokens). "Fresh" means right after the file was
parsed, "warm" the same again at once, "cold" after all files had been parsed and the caches cleared.

## Answer

1. **For consumers that only read, the tape is a usable syntax tree, and for most of them a faster one than oxc's AST.** All five
   consumers asked for run on it and give the same results as on oxc's AST.
2. **It is fast when a consumer goes through the tokens and slow when it goes through a tree.** Against the same work on oxc's AST, fresh:
   searching for a few kinds of nodes is 60-120 times faster, a complete visit 2.6 times (with a new lane that holds the type of
   every node), scope analysis 1.6, printing 1.8. Cold it is 4.8 for the visit, 2.6 and 2.9. But a walk in tree order takes 1.7-1.8 times as
   long as `VisitJs`, a traversal through typed views 3.2-3.4 times, and a single hot lookup of a callee or its arguments 1.7-2.6 times.
3. **oxc's pointer AST cannot be built from the tape at a gain.** Three complete, exact builders need 37, 38-40 and 61 cycles/token.
   With the fastest tape parser in front (v4, 10) that is 47, against 31-39 for the owner's parser, which builds this AST directly
   (number from the brief, not measured by me).
4. **Building only parts of it does pay.** A prototype builds any statement on request. The cost is proportional to the tokens in it, 35-37
   cycles each, with no overhead for splitting. Together with v4 this beats the 31-39 of the direct parser while a tool needs pointers for less
   than 59-81% of the tokens. This is the one way to use the tape without changing oxc's AST that my numbers support.
5. **The newer format (v4, "spans", 4.3 bytes a token) serves consumers nearly as well as the older one (v3, "links", 7 bytes).** It needs
   no change that costs the parser more than two stores per file. What some consumers want in addition can be made on
   demand by passes of 1 to 4 cycles/token.

## What was built

Everything is in `src/` of this folder (a copy of the lab at commit 4bc6ee0, crate name `lab`). One source is compiled for both formats:
`lab::x` reads links, `lab::v4::x` spans (`SPANS`).

| File | What it is |
|---|---|
| `tree.rs` | **the typed, safe API**: `Parsed::new(input)`, `tree()`, categories `Expr`, `Stmt`, `Pattern`, `Element` with `kind()`, 58 typed views, `for_each_child`, `parent`, `text`, `span`, `with_roles` (scan) and `node_of` (from a token to its node). Its header has an example, the costs, and which tool fits which question |
| `view.rs` | the level below: roles, frames, ends, steps of an expression, searches; describes both formats and their costs |
| `types.rs` | the type of every node as a lane (spans only): `for_each`, `all(type)`, `count` |
| `walk.rs`, `flat.rs` | complete visits: tree order with enter and leave, and token by token |
| `index.rs` | list of all functions, for "which function am I in" |
| `ends.rs` | stores the ends that the spans format only searches for |
| `scope.rs`, `lint.rs`, `rules.rs`, `print.rs`, `values.rs`, `access.rs` | the consumers, each for the tape and for oxc's AST; `rules.rs` is the lint rules written only with the typed API |
| `build.rs`, `linear.rs`, `bulk.rs`, `parts.rs` | three builders of oxc's whole pointer AST, and one for single statements |
| `bin/demo.rs` | the API in use: `target/release/demo t/tmp/demo.mjs` |

A node is not an object but two token numbers: its first token and its *anchor*, the token that makes it what it is (the operator, the `(`
of a call, the keyword). What is natural for the format, fastest first: scan the role lane and jump over brackets; go through all
tokens with a table indexed by depth; walk the steps of an expression from left to right. Going from the outermost node inwards is
possible (that is what the typed views do) but finds the same ends again and again.

"Safe" means: code without `unsafe` can read everything and change nothing, so it cannot read outside of the lanes. This was not so at first.
`Ast` had public fields, and `tree.n = 1_000_000` before `types.fill(&tree)` would have read wild memory; now the compiler
refuses that. The builders trust the tape and are `unsafe`.

## How it was checked

Seven checkers compare with oxc_parser and oxc_semantic on 3,954 files (3,920 of the project, 34 of js, min and small), in both formats:
**0 files differ.** (`t/check.log`, `t/check.1.log`)

| Checker | Compares |
|---|---|
| `nodes` | type, byte span and parent of every node of the walk in tree order (13,033,045 nodes in the project) |
| `trees` | every child in order through the typed views, `parent()`, and `node_of` for every token (11.7 M answers) |
| `counts` | nodes per type of all complete visits; for the lane of types also every anchor |
| `scopes` | number of scopes and symbols and the target of every reference, against oxc_semantic (412,512 scopes, 694,136 symbols, 2,804,319 references) |
| `prints` | same bytes from both printers, and the output parses to the same AST |
| `builds` | `ContentEq`, type, span and parent of every node, no node id twice. Not built: `pure` flags from comments, `Program::comments` |
| `lints` | findings from tape, visitor and node table: my three versions of each rule **against each other, not against oxlint itself** |

* Lint findings in the project: 4 no-debugger, 27,932 eqeqeq, 492 no-empty. The other two rules find nothing there; they are tested by 29 small
  programs only.
* `access`: callee, arguments and enclosing function of 394,691 calls in six variants, on every fourth file of the project (980) and the other 34.
* `parts`: 711,226 statements of the project, built one by one, in order and backwards. `long`: stored long ends against the search.
* 430 small programs: 311 with rare syntax (3 invalid on purpose), 90 for scopes, 29 for lint. With spans all valid ones agree. With links v3
  refuses 11 valid ones and builds a wrong tape for 2. `prints` differs for 4 more, because oxc's AST has no node for the
  parentheses in `(a) = 1` and the tape keeps them.
* 300 programs nested up to 219 deep (`scratchpad/deep/js`). Here v4 as of commit 4bc6ee0 fails: with 158 of them my consumers panicked. The
  cause is the bug the coordinator reported at 13:25 UTC (depths over 127 compared as signed bytes), and it is worse than reported, see "Problems in
  shared material". With that fix ported to my copy (`auto.rs` 2 lines, `spans.rs` 2), 221 agree with oxc, about 160 of them deeper than 127; v4
  refuses 39 with more than 200 open frames, oxc refuses 40 for a duplicate export. With links 249 agree and 51 are refused.
* Valgrind's memcheck finds no invalid access and no use of uninitialised memory: `trees`, `counts`, `scopes`, `lints`, `prints`, `builds` and `parts` in both
  formats over 414-428 small programs, and `trees`, `counts` and `scopes` with spans over the 221 deep ones.
* One parser and one output buffer serve all files. `role` and `link` are filled with wrong values before every parse, the other lanes hold
  what the last file left there. I added that after stale roles behind the last token had crashed a timing run; it reproduces the crash.

After the complete check three things changed. The lanes became read-only: 24 of 27 tape tasks execute exactly the same number of instructions as
before, the other three differ by at most 0.64% (`t/after_wrapper.log`). `build.rs` was split for `parts.rs`: the builders were checked again on
everything (`t/after_parts.log`). v4 got the fix for deep nesting: all its lanes are bit for bit the same as before on all 4,384 files of the corpora and small
programs (`bin/digest.rs`), so the checks above still apply. The timings were taken before the last two changes; v4 takes 9.70 with the fix
(`t/final/x_v4fix`), 9.40-9.96 without.

## Measurements

Same binary for all rows of a table; rows of one block come from one run. The host has slow phases of minutes, in which everything costs
10-35% more and code on the pointer AST suffers most. With the final consumers I made 17 runs on the project (not counting two short ones of the parsers alone, to see
whether the host was calm). I kept the 9 in which `parse:rd` took less than 22 cycles and set 8 aside (22.7-27.5). This choice does not favour the tape: in
those 8 it looks better against visitors of the AST than in the tables below, for example 2.9-3.3 times `VisitJs` instead of 2.7 for the lane of types and
1.7-1.8 instead of 1.6 for scope analysis. Three runs on `min` were marked as slow by the tool and repeated.

### Project, fresh / warm

| Task | links (v3) | spans (v4) | oxc AST |
|---|---|---|---|
| parse (rd in that run 20.71 / 19.07) | 11.76 / 10.49 (1.76x rd) | 9.40 / 8.33 (2.22x rd) | |
| visit, lane of types, histogram | | **7.43 / 6.77** | `VisitJs` 19.78 / 18.57, `Visit` 22.21 / 20.58 |
| visit, lane of types, a call per node | | **7.60 / 7.24** | |
| visit, token by token | 21.02 / 19.58 | 22.71 / 20.79 | `VisitJs` 19.23 / 18.00, `Visit` 23.12 / 21.15 |
| visit, tree order with enter and leave | 31.95 / 29.64 | 35.14 / 32.10 | |
| visit, typed views | 61.85 / 58.22 | 66.28 / 62.04 | |
| scope analysis | **24.82 / 22.27** | **25.68 / 22.94** | 40.82 / 37.65 with the same resolver; oxc_semantic 86.82 / 81.97, which does more |
| print, minimal whitespace | **16.85 / 16.30** | **16.59 / 16.02** | 29.82 / 27.66 with the same rules; oxc_codegen minify 47.42 / 44.93, which does more |
| list of functions | 0.99 / 0.81 | 1.23 / 1.01 | |
| fill the lane of types only | | 4.29 / 3.86 | |
| store all long ends | | 2.80 / 2.41 | |

oxc_semantic also assigns node ids, records symbol flags, spans and redeclarations, reference flags and labels, and writes ids into the AST;
oxc_codegen decides on parentheses, quotes and number formats and keeps some comments. They are here for orientation, not as rivals.

`Visit` depends on what else runs: 19.3 with only visitors in the run, 22-24 with tape visits in the rotation, 28.2 in an earlier build, 30.6 on js.
`VisitJs`, which has less code, stays at 19-22, so I compare with that. My guess is that `Visit`'s branch history and code get displaced; I did
not measure it.

### Lint rules, project, fresh

| Rule | visitor on the AST | oxc_semantic's node table | links | spans |
|---|---|---|---|---|
| no-debugger | 19.57 | 3.24 | 0.17 | 0.17 |
| eqeqeq | 20.24 | 4.70 | 0.30 | 0.29 |
| no-empty | 18.70 | 4.14 | 0.30 | 0.31 |
| no-unused-labels | 19.10 | 3.95 | 0.31 | 0.32 |
| no-dupe-keys | 20.10 | 6.32 | 3.13 | 3.19 |
| all five in one pass | 21.53 | 12.26 | 3.85 | 3.86 |
| all five, written with the typed API | | | 7.91 | 8.27 |

The node table is built by oxc_semantic outside of the timing. The rules follow oxlint's at default options.

### Cold, project

Before each task a gigabyte of other memory is read, outside of the timing.

| Task | links | spans | oxc AST |
|---|---|---|---|
| visit, lane of types (histogram / call per node) | | 8.36 / 8.62 | `VisitJs` 41.34, `Visit` 41.40 |
| visit, token by token / tree order / typed views | 26.33 / 35.29 / 67.27 | 25.58 / 37.13 / 69.87 | |
| scope analysis | 27.27 | 26.53 | 68.21; oxc_semantic 136.69 |
| print | 18.67 | 17.95 | 52.24 |
| lint, all five (typed API) | 6.45 (11.96) | 6.05 (11.39) | visitor 42.41, node table 21.31 |
| list of functions | 2.06 | 2.09 | |
| build the AST, recursive | 36.59 | 36.99 | `clone_in` 83.86 |

### The other corpora, fresh

| Task | js: links | js: spans | js: AST | min: links | min: spans | min: AST |
|---|---|---|---|---|---|---|
| parse (rd 21.09 on js, 23.33 on min) | 12.40 (1.69x) | 9.83 (2.15x) | | 12.27 (1.93x) | 9.01 (2.62x) | |
| visit, lane of types (histogram / call) | | 7.12 / 7.49 | `VisitJs` 21.70, `Visit` 30.55 | | 8.46 / 8.89 | `VisitJs` 21.94, `Visit` 24.00 |
| visit, token by token | 21.59 | 23.31 | | 23.18 | 25.83 | |
| visit, tree order | 31.12 | 34.22 | | 35.12 | 40.71 | |
| visit, typed views | 59.82 | 64.94 | | 66.43 | 75.55 | |
| scope analysis (oxc_semantic) | 26.58 | 27.55 | 46.01 (124.87) | 18.73 | 19.30 | 35.32 (114.35) |
| print (oxc_codegen) | 17.93 | 17.41 | 37.06 (52.18) | 14.84 | 15.36 | 31.28 (47.27) |
| lint, all five (visitor, node table) | 4.00 | 3.98 | 24.85, 14.42 | 4.89 | 5.20 | 24.26, 15.72 |
| build AST: recursive (`clone_in`) | 39.30 | 39.14 | (55.05) | 38.46 | 40.70 | (46.08) |
| build AST: linear | 41.50 | 43.69 | | 41.16 | 44.70 | |
| build AST: bulk | | 67.50 | | | 66.01 | |

These two corpora are small (11 and 9 files); single rounds of `clone_in`, oxc_semantic and the bulk builder scatter by up to 45%.

### Random access, project

From a call expression to its callee, its arguments, and the function around it. Cycles per query, 107,796 calls of every fifth file, every
variant with its own data. "Direct" is code on the lanes, the others use the typed API.

| | in order, hot: AST, links, spans, spans direct | shuffled, hot | shuffled, cold |
|---|---|---|---|
| callee | 37.0, 73.6, 74.1, 64.2 | 42.4, 107.5, 111.7, 90.8 | 82.9, 112.1, 95.8, 74.7 |
| arguments | 58.5, 101.6, 111.8, 101.6 | 66.9, 166.5, 172.1, 155.6 | 130.8, 208.3, 203.3, 183.5 |
| function around it, by search | 125.5, 909.3, 1298.6, - | 267.6, 1149.6, 1406.8, - | 805.1, 1939.2, 1773.5, - |
| function around it, with the list of functions | 136.5, 109.9, 112.3, 112.4 | 285.2, 129.7, 128.0, 124.2 | 615.4, 181.2, 184.7, 175.8 |
| all three, with the list | 172.4, 194.8, 198.3, 186.6 | 329.9, 384.2, 373.6, 344.1 | 986.6, 625.1, 670.5, 591.9 |

oxc's AST has no parents; its column uses the parent table of oxc_semantic for the third question.

### Memory, bytes per token, project

| | |
|---|---|
| oxc's AST in the parser's arena | 37.61 (35.05 without spare capacity of vectors and dead nodes) |
| links | 7.00 |
| spans | 4.31 (4 lanes of one byte, 0.31 for the closers of long brackets) |
| the lexer's kinds and spans, which the tape needs and the AST does not | 9.00 |
| lane of types, if wanted | 2 and a short list |
| list of functions, if wanted | 0.17 |
| source text, which both need | 4.97 |

So 13.3 against 37.6 bytes. On js the AST takes 37.76, on min 36.73.

## oxc's pointer AST from the tape

All builders are complete (every statement, class, pattern, module form) and exact, not only the core.

| Builder | links | spans | how |
|---|---|---|---|
| recursive (`build.rs`) | **36.65 / 33.75** | **37.00 / 34.45** | recursive descent over roles; links or spans say where things end |
| linear (`linear.rs`) | 38.22 / 34.53 | 39.61 / 35.48 | one forward pass, expressions live in slots, an operator swaps itself into its operand's slot |
| bulk (`bulk.rs`) | | 61.34 / 55.56 | 13 passes over groups of equal tokens, addresses by prefix sums, no decision per token for expressions |
| `clone_in` of oxc's own AST, to compare | | 57.55 / 53.34 | |

(Same run: rd 21.31, v4 9.96. A builder would have to need about 21-29 cycles/token to break even with the 31-39.)

Why it is not much cheaper:

- On react-dom the recursive builder executes 80 instructions per token and mispredicts 0.8 branches (callgrind's model). In loops over one small
  file, which the predictor has memorised, it needs 18-19 cycles; the same file repeated until the data is as large as react-dom 20-22;
  react-dom itself 35-37. So roughly 18 cycles are plain work, 3 memory, 14 mispredictions. I read this as follows: whoever creates a pointer tree has to
  find out what every token is; a parser that writes the AST itself pays for that once, tape and builder together pay twice.
- Avoiding the mispredictions did not help. The bulk builder has fewer (0.66) but 122 instructions, because places, addresses, groups and lists have to
  be written down and read again. By pass (cycles per token): lanes 11.3, rare forms 9.3, names 7.9, operators 6.8, statements 5.3, lists
  2.8, operands 2.8, counting 2.7, numbers 2.6, brackets 2.1, ends 1.6, odd forms 1.3, strings 1.1. Before writing it I had estimated 17-24 in total.
  No pass stands out, so I see no single fix.
- For the brief's "80-138 cycles/token" for a data-parallel builder: mine takes 61 and a recursive one 37. The conclusion drawn from it still holds.

**Parts on request** (`parts.rs`; same run: rd 20.25, v4 9.57, whole AST 35.66 with links, 36.26 with spans):

| Built | tokens in it | links | spans |
|---|---|---|---|
| all top-level statements, one by one | 100% | 34.40 | 35.99 |
| every 4th | 63% | 22.76 | 23.69 |
| every 16th | 55% | 19.45 | 20.26 |

(Top-level statements of real files are few and large, which is why every 16th still holds 55% of the tokens.) What this does not answer: oxc_semantic
needs the whole AST today. A tool that wants scopes and pointers would have to take the scopes from the tape and connect the two; I did not build that.

## Where the tape is better

- Finding nodes by type, by one or two orders of magnitude, because nothing else is touched. This is the main case for a linter.
- Everything that can go through the tokens in order: complete visits, scope analysis, printing.
- After the data has left the cache: with spans the times grow by 3-13% (lane of types 7.4 to 8.4, scope 25.7 to 26.5, print 16.6 to 18.0), those of
  the AST by 67-109%. Lint, which does little more than read, grows by 57% on the tape and 97% on the AST.
- Memory: about a third.
- It knows more: positions of operators, commas and keywords, parentheses around assignment targets, and everything between two tokens.

## Where it is worse

- A visit that needs enter and leave in tree order: 1.7-1.8 times the time of `VisitJs` when fresh (0.9 times when cold).
- Typed views for every node: 3.2-3.4 times. Fine after a scan (all five rules 8 cycles/token), wrong for complete traversals.
- Single hot lookups: callee and arguments take 1.7-2.0 times as many cycles in source order, 2.1-2.6 times shuffled.
- Upward questions need the list of functions (1-1.2 cycles/token to make) or are 4-10 times slower when hot.
- Values of literals are kept by the lexer in token order without an index: reading them in order is cheap, one at random is a count from the
  front.
- Names carry no hash. Hashing and looking up names is about 40% of the tape's scope analysis (warm: 22.3, with names numbered in advance 13.0);
  the pass that numbers them costs more than it saves for one consumer.
- Changing the tree. The tape is read-only here. A transformer or minifier needs side tables, splices or the pointer AST; I did not try.
- Worst cases: `if(a)if(a)…` and `new new …`, hundreds of levels deep without brackets, cost quadratic time in the typed traversal with both formats;
  with spans also `do do …`, and more slowly `a = b = …`, `x => y => …`, `a ? b : c ? …`, `a ** b ** …`, `- - …`.

## What the format should change, and what that costs the parser

| Change | Use | Cost |
|---|---|---|
| Write `NONE` for at least 64 tokens behind the last one, in the automaton and in its fallback | both parsers leave roles of longer files there; every consumer that looks ahead has to clear them itself or will read them (it crashed my scope analysis) | two stores per file |
| Keep exact marks for statements ended by a line break, and the precedence in the level (spans has both, links not) | printing without cleanup code; no table lookup by kind for precedence; statement starts by a comparison of vectors, on which the lane of types rests | none, they exist |
| Do not add links from closers to openers | links has them, spans not. All differences between the formats together: scope +3-4%, print, lint and the recursive builder -3 to +6%, visits +7-10% (min +11-16%), list of functions +0.24 cycles | saves 2.7 bytes a token |
| Do not store long ends of operators in the parser | 2.06% of the tokens (js 1.82, min 3.81) have a right side longer than the 12 tokens that fit in the byte. Searching for them is at most 2% of the instructions of walks, scope analysis and builder, 5% of the typed lint rules (react-dom) | 2.8 cycles/token as a pass of its own, so only on demand against worst cases (it makes the last five of the shapes above linear) |
| Lane of types: on demand | complete visits | 4.3 cycles/token as a pass. The automaton knows the enclosing bracket and could perhaps write most of it with its table step; not tried |
| Do not pack all lanes of a token into 16 bytes | tried: no faster access | 4.1-5.9 cycles/token |
| Do not number names in the parser | see above | 11.4-15.7 cycles/token |
| Perhaps: an index for literal values, a bit per token and a count per 64 tokens | random access to values | not measured |

## What did not work

- The typed traversal cost 83 cycles/token at first (three dispatches per node, every expression walked twice); now 62-66, still the weak spot.
- Typed lint rules cost 35 at first because of a linear search for duplicate keys; now 8.
- The bulk builder, see above. It was the largest single piece of work and the slowest result.
- Branch-free arithmetic for "what is this step applied to" was slower than plain branches.
- Branch-free name hashing and matching on raw roles changed nothing in the builders (under 3%).
- The first lane of types had two separate lanes and a test per token: 9.5 and 13.8 instead of 7.4 and 7.6.
- Three of my measurements were wrong at first. Random access compared warm data of one variant with cold data of others. Separate arenas per
  builder made the builders look 8 cycles/token slower. In the cold mode a task could find in the L3 cache what the one before it had read, which made
  the cold lane of types look 8% faster than it is; all cold numbers above were taken after this was fixed.

## Not proven

- Only JavaScript. TypeScript and JSX need more roles and views; the tape of `lab-ts` was not touched.
- One machine, an Intel Xeon at 2.3 GHz, AVX2 code. On Zen 3 `vpblendvb` is one operation instead of three, which should help the scans and the lane of
  types. Not measured.
- The 31-39 cycles/token of the owner's parser come from the brief. I did not time oxc_parser.
- The consumers on the AST are mine, written with the same care and the same core (resolver, output, rules), but an expert could tune either side.
- That the lint rules agree with oxlint in every case; they were only compared with each other.
- That the parser could write extra lanes more cheaply than my separate passes is an assumption; my numbers are upper bounds.
- Whether people who write rules like the typed API. Nobody but me has used it.

## Problems in shared material

- **v4 in `lab` (commits 4bc6ee0 and dd0ead1) can overwrite memory on valid input.** The notes say that it builds wrong ends silently where brackets nest
  deeper than 127. It also writes in front of a heap buffer: `Far::fill`, `src/spans.rs:193`, `*to.add(free)` with `free` below 0, because the vector code
  counts long brackets with signed comparisons and the scalar loop with unsigned ones. Valgrind reports it on `deep/js/d0.js`-`d4.js`, and a process
  that parses the 300 deep files one after the other dies with a segmentation fault at the third. The fix in `lab-ts` (a56e6dd) removes this, too: ported
  to my copy, valgrind finds nothing on all 300. `lab` still has it, and others build against it.
- `tools/deepgen.py`: 40 of the 300 files in `deep/js` export `w` twice. oxc refuses them, so they test nothing against it.
- v3 and v4 leave roles of an earlier, longer file behind the last token; v4's automaton puts `NONE` at token n, its fallback `EMPTY`.
- v3 refuses 11 valid small programs (`t/cases` u003, u028, u035-u037, u040-u044, u303) and accepts 2 with a wrong tape: u023
  `class A extends { a: 1 }.b {}` and u076 `x = () => {}`, line break, `(b)`.
- v3 before 4bc6ee0 had more: `++a` after a line break without `;` had no link, `class A extends class B {} {}`, `new new.target(1)`, no role for `#!`.
- The older `input.rs::is_module` took two files of the project for the wrong kind.
- The brief describes only v3's format, does not say that the harness drops files under 8 tokens (144 of 3,920), and quotes 80-138 cycles/token for a
  data-parallel builder (see above).
- `Tape::kinds` has 8 entries of padding; scans need `Tape::pad[64..]`.
- `tools/perf` judges the speed of the core but not of the memory: runs with "host=1.03" were 10-35% slower for minutes at a time.

## Rules I broke

- Three of 90 timing commands took longer than the allowed 30 s (35.2, 34.1 and 37.6 s).
- The folder had grown to 3.0 GB (limit 2 GB) before I noticed and removed old build output.

## How to reproduce

```
cd /tmp/claude-0/s/869047970030/scratchpad/swarm/consume
./b.sh nodes trees counts builds scopes lints prints parts access consume count_task long demo    # links, and consumers of both formats
./b4.sh nodes trees counts builds scopes lints prints parts                                       # the checkers for spans
./check.sh                     # all checkers, all corpora; or ./check.sh spans:builds ...; results in t/check.log
./t/deep.sh spans nodes trees  # the deeply nested programs
./t/run.sh x_scope x "parse:rd,parse:v4,scope,print" 3        # a timing through tools/perf; name, corpus, tasks, rounds, [cold]
LIST=1 ./target/release/consume                               # the names of all tasks
./linear.sh "visit:spans typed tree" arrows cond              # instructions per token at three sizes
./cg.sh "build:spans bulk" ../../corpus/js/react-dom.development.js     # instructions and mispredictions by function
TAG=consume EVERY=5 ../../tools/perf ./target/release/access ../../corpus/x
```

The outputs of the final runs are in `t/final/`, the notes made while working in `t/old/REPORT.log.md`. Sources before the three late changes:
`t/before_wrapper/src`, `t/before_parts/src`.

## Code that follows oxc

For the person who decides whether an acknowledgment is due should this ever leave the folder: the scope rules follow oxc_semantic, the five rules
oxlint, the name hash in `build.rs` is that of `oxc_str::Ident`, the builders fill oxc's structs directly. AGENTS.md asks for an issue on GitHub when
code is copied to another project; none was opened, because the brief forbids GitHub.
