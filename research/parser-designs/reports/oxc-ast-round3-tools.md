# Third round: the trees in the tools of oxc

> The repairs are in the code, also in `descent-ahead`, which this agent did not have.

## Summary

I wrote a separate test program (sources in $S/ast/r3/work-tools/toolcheck, not in the patch). It parses a text with oxc_parser and with descent, descent-leaves, threaded
and automaton, hands every tree to the same 19 tools and compares everything they return byte by byte. The tools are: every field of every node printed, oxc_semantic with
syntax errors and control flow graph, oxc_codegen with seven sets of options and once with scoping (comments, minified, source map), ESTree JSON, oxc_transformer
(everything, ES2015, types only, React), oxc_minifier (mangling, keeping names, dead code only, after a transformation), oxc_isolated_declarations, the React compiler,
oxc_transformer_plugins, oxc_formatter, oxc_linter with all rules and fixes, CloneIn, and my own changes to every vector, box and string of a tree.
The answer is yes, after four repairs and within limits that belong into the documentation: the trees of descent, descent-leaves and threaded did the same as those of
oxc_parser in all of these tools, and so did those of the automaton for the JavaScript that it accepts.
On 2,373 real files (about 7.5 GB of output per parser) and on 1,989 plus 1,275 short programs no output differed. One real TypeScript file is refused by all of our
parsers because of a lexer bug that is already in lexer-bugs.txt.
The checks so far had missed two faults in the trees and two faults around them.
1. descent and descent-leaves gave an object pattern with a rest element, made from an expression, a vector that claimed room for one element more than it had. A push
then overwrote another node; my test crashed on it, and 4 real files contain such a pattern.
2. descent filled the empty symbol, reference and label cells of names with escapes with Some(0).
3. threaded crashed in parent and child when a process called fork() after parsing a long program.
4. descent and threaded kept about 256 bytes of arena per token that nobody used.
All four are repaired at the root. In accepted timings the old and the new versions differ by at most 3.2 percent, mostly in favour of the new ones, so I see no cost. The
oracle now has a small extra check that finds faults 1 and 2. A fifth, smaller point: the automaton and the in-place builders accepted sources of unknown module kind and
returned the wrong source type; `takes` now says no to them.
Nobody needs the order of node ids: oxc_semantic renumbers all nodes before the linter, the mangler or the React compiler read an id, and with all ids replaced no output
changed on 1,133 valid programs.
What a user does have to know: parentheses are always kept (the formatter panics on them), regular expressions are not parsed (the linter silently reports nothing about
them), and the linter also needs the module record, which these parsers do not make.
AddressSanitizer and valgrind reported nothing on the parts that I ran under them. Dropping the parser first, several trees in one arena, a reset arena, odd addresses,
arenas with little room or fixed size, four threads and raw transfer to JavaScript all worked.
Reading our trees is not slower: a plain visitor took 1 to 4 percent less time on trees of descent and 9 to 21 percent less on those of the other three when the tree was
not in the caches. The semantic analysis took between 11 percent less and 11 percent more, without a clear order.
All 19 tools ran only on a part of the corpora (about 8 percent of the files). The comparison of every field and the check of places and capacities ran on all files up to
1.5 MB.

## Findings

* **descent, descent-leaves**, repaired. js: ({ a, ...b }) => 0   ts: ([a, { b = c, ...d } = {}]) => e. Wrong capacity. ObjectPattern.properties of a pattern with a rest
  element that was made from an expression claimed room for one element more than it had, because the rest element had been in that place. Whoever pushes to this vector
  overwrites another node (memory corruption); my test that changes trees crashed on it. Real files with it: typescript-5.4.5 lib/tsserver.js and files of
  react-native-reanimated, tanstack-router-core and reduxjs-toolkit (4 of about 30,670 files). threaded and automaton do not have it. ContentEq cannot see it.
* **descent**, repaired. js: { using \u0061b = c; }   also   \u0061: for (;;) { break \u0061 }. Names with escapes that are bound, referenced or used as labels had
  symbol_id, reference_id or label_id = Some(0) instead of None before the semantic analysis (which overwrites them). 5 of the 773 programs in cases.txt had it unnoticed.
* **threaded**, repaired. Rust: parse a program of more than about 4,000 tokens, fork(), parse again in parent and child with the same parser. Both processes wrote into
  the same pages (a shared memfd mapping) and both crashed with SIGSEGV. Now the child notices that the window is not its own and makes a new one. An open file descriptor
  and memfd_create are no longer needed.
* **descent, descent-leaves, threaded**, repaired. any program; look at Allocator::used_bytes. The block of about 256 bytes per token stayed reserved after parsing. On
  980 JavaScript files descent took 257.7 and descent-leaves and threaded 293.0 bytes of arena per token, oxc_parser 37.8. Now the unused part goes back to the arena,
  after an error all of it, and descent needs as much as oxc_parser or less.
* **automaton, inplace, inplace-ordered, inplace-uniform**, repaired. js with a SourceType of ModuleKind::Unambiguous: a, b++\n(c). They took such sources and returned
  them with the source type still Unambiguous, where oxc_parser, descent and threaded decide for script or module (533 of the programs that the automaton accepted).
  `takes` now refuses this kind of source. I ran it for the automaton; for the in-place builders I read the code, which is the same.
* **automaton**, not repaired. any program; look at Allocator::used_bytes. It keeps 154 to 183 bytes of arena per token of ordinary JavaScript and at least 256 KB for a
  file, so 547 to 621 bytes per token on many small files (oxc_parser: 37 to 42). It cannot give back as easily because its blocks grow upwards. A matter of
  documentation.
* **all**, not repaired. formatter: (a)   type: type A = (B)   linter: /[/ or any rule about regular expressions. Two options of oxc_parser are missing. The formatter
  needs preserve_parens: false and panics on ParenthesizedExpression and TSParenthesizedType. The linter uses parse_regular_expression: true; without parsed patterns its
  rules about regular expressions silently report nothing. The transformer and the minifier parse patterns themselves. In my program two passes of about 15 lines each
  made up for this, and then all output was equal. `return` outside of functions is accepted only with SourceType::cjs() (the linter allows it everywhere), V8 intrinsics
  never.
* **all**, not repaired. any file in oxc_linter. The linter also needs ParserReturn::module_record (45 files with rules mention it; napi/parser hands it to JavaScript as
  well) and the irregular white space, which Tokens::irregular_whitespaces of the lexer already gives. My program took both from oxc_parser. The README already lists them
  as missing.
* **all (lexer)**, not repaired. ts: const S = <A>() =>\n<\n const B extends c,\n D extends E.F,\n G,\n H =\n | I.J\n | K.L<M<D>>\n>(n: B): O => {}. The only real file
  that our parsers refuse: effect-4.2.2 src/reactivity/AtomRpc.ts. A `const` type parameter at the start of a line is taken for a declaration, so that `>>` is not split.
  It is the known lexer bug of lexer-bugs.txt lines 10 and 11, seen here in real code.
* **threaded, descent**, not repaired. build the crates in a workspace of your own, without -C target-cpu=x86-64-v3. The trees are the same, but threaded took 161.7
  instead of 33.0 cycles per token on minified JavaScript and descent 44.9 instead of 34.5 (two accepted runs over the same files, minutes apart). The flag comes from
  research/parser-designs/.cargo/config.toml, which only counts below that folder.
* **descent, descent-leaves**, not repaired. a thread with 2 MB of stack: 28,906 times `-` in front of a name, or 3,076 parentheses around a type. descent gives up by
  itself only 5 MB below where it was called, so a small stack overflows before that, as it does with oxc_parser. Most kinds of nesting may be deeper than with
  oxc_parser; chains of unary operators (28,906 against 37,109), parenthesized types (3,076 against 5,565), object types (2,318 against 2,440) and conditional types
  (4,979 against 10,741) less deep.
* **none of ours (tools of oxc)**, not repaired. ts module: export interface A {}   given to ModuleRunnerTransform. Some tools panic in the same way with the tree of
  oxc_parser: the plugins on 346 of 1,626 real files, the minifier on 1. For the plugins I checked that `export interface A {}` and `export type A = 1;` are enough: the
  module runner wants JavaScript, and my program gave it TypeScript with its types. I did not check that all 346 are of this kind, and I did not look into the one of the
  minifier.

## Changes

* `ast/common/src/raw.rs`: new function give_back: hands the unused front part of a block back to the arena. used by descent and threaded; memory per token falls from
  about 258 to 36 bytes (descent) and from 293 to 57 (descent-leaves, threaded) on JavaScript
* `ast/descent/src/lib.rs`: gives the rest of its block back after success, all of it after an error. as above; at most 0.1 percent slower, up to 3.2 percent faster than
  before in the accepted runs
* `ast/threaded/src/lib.rs`: the same for the tail-calling parser. as above; at most 1.0 percent slower, up to 2.6 percent faster than before in the accepted runs
* `ast/descent/src/targets.rs`: an object pattern made from an expression with a rest element gets a list whose capacity is its length. pushing to
  ObjectPattern.properties no longer overwrites a node
* `ast/descent/src/leaves.rs`: names with escapes are written field by field instead of through an IdentifierName. symbol_id, reference_id and label_id are None before
  the semantic analysis, as with oxc_parser
* `ast/threaded/src/window.rs`: pages for the lanes come from an anonymous shared mapping and mremap instead of memfd_create; a page that the kernel wipes on fork marks
  whose window it is. parsing works after fork(); no file descriptor stays open; falls back to plain lanes if the kernel refuses
* `ast/oracle/src/hidden.rs`: new, 83 lines: no vector may claim room where a node lies (all files); for texts up to 2,000 bytes no semantic cell may be filled and every
  printed field must be the same as in oxc_parser's tree. finds the first two faults, which ContentEq, spans and ids do not show: 5 of 773 programs in cases.txt and all 5
  of cases.new fail with the old descent, none with the new one
* `ast/oracle/src/lib.rs`: calls the new check when everything else is equal. --check, --cases, --programs and --fuzz are stricter
* `ast/automaton/src/lib.rs`: takes() refuses ModuleKind::Unambiguous. no tree with an undecided source type; no effect on files that ast-bench reads
* `ast/inplace/src/backward/mod.rs, ordered/mod.rs, uniform/mod.rs`: the same line in the three in-place builders. as for the automaton

## Checks

* **All 19 tools on real files, output compared byte by byte (parts of fetched/js, fetched/ts and swarm/tsx/corpus spread over the lists, files up to 400 KB). Two further
  parts were stopped without a result and are not counted.** pass. 2,373 files: descent, descent-leaves, threaded 2,372 same, 0 different, 1 refused (lexer bug);
  automaton 586 same, 0 different, 5 refused. Transformers, minifier etc. ran on the 1,626 files that are not declarations, isolated declarations on the 1,782 TypeScript
  files.
* **All tools on both case lists and the new programs (1,989, of which oxc_parser refuses 670), and on 1,275 programs written for this (142 refused).** pass. 0 different.
  In the 1,989: descent and descent-leaves 1,313 same and 6 refused, threaded 1,317 and 2, automaton 322 and 71.
* **Every field of every node (Debug, contents of cells and numbers of nodes set aside) on whole corpora.** pass. 26,761 TypeScript, TSX and JavaScript files of the
  TypeScript corpora: 26,759 same, 1 refused, 1 not valid for oxc_parser; automaton 4,489 same, 40 refused. 3,911 JavaScript files up to 1.5 MB: all same with all four.
  41,322 short programs (7,640 not valid): 0 different apart from the known kind of comments with U+2028 or U+2029. Done with builds before the last repairs.
* **Places: every node, vector and string lies inside the arena or the text, overlaps nothing, is aligned, and no vector claims foreign room.** pass after the repair.
  3,911 JavaScript files, 26,759 files of the TypeScript corpora (automaton 4,489) and 34,638 short programs (threaded 34,641, automaton 12,770): 0 misplaced. Before the
  repair: 4 real files with descent.
* **Own changes to trees (push, insert, remove, drain, split, append, take, swap, wrap, new strings and boxes in the same arena, two trees after each other) with the
  arena reset, fresh, shared with other trees and starting at an odd place, text at any address, parser and tokens gone.** pass. 0 different in all four modes on 1,989
  short programs; on real files with the arena reset.
* **All ids replaced by others before the tools run (1,133 valid programs).** pass. No tool gives other output. Other damage done on purpose is noticed (without comments:
  85 programs in the fields, 71 in codegen, 77 in the linter); the React compiler noticed none of it, so it is a weak check here.
* **Raw transfer: tree in an arena of fixed size read by the deserializers of napi/parser in node.** pass. 121 files, 12.2 MB of JSON, 397 trees the same, 0 different.
* **Arenas with little room, odd start or fixed size; four threads at once; fork().** pass. 5,418 trees, 1,568 trees, and 20 files three times in both processes. fork()
  crashed threaded before the repair.
* **Texts that the lexer has refused, given to the parsers anyway, then an ordinary program (3,235 programs).** pass for the next program: 0 different. The parsers are
  not made for the refused texts themselves.
* **Source type of unknown module kind (2,048 programs).** pass for descent, descent-leaves and threaded (1,802, 1,802 and 1,803 same, 0 different). The automaton failed
  on 533 and now does not take them.
* **AddressSanitizer with debug assertions and overflow checks.** pass, no report. 3,264 short programs with every field (four modes) and own changes (two modes); 3,085
  of them with the other tools except the linter (time limit); 167 TypeScript/TSX and 25 JavaScript files with four tools.
* **valgrind memcheck.** pass, 0 errors. 300 short programs with fields, own changes, semantic, transformer, minifier; 802 with fields and own changes; 3 real files of 60
  to 90 KB with fields and semantic. One further run was killed because my own tool needed too much memory.
* **ast-bench built from the final code, no warnings: --cases (773), --cases (1,187), new cases (5).** pass. descent, descent-leaves, threaded: 0, 0, 0 not as they should
  be. automaton: 51, 20, 1. in-place builders: 90, 20, 1. automaton+descent: 0, 0, 0.
* **Final code, --check.** pass, different 0. fetched/js up to 250 KB: 3,869 files with all eight designs. fetched/ts: 13,331 files. swarm/tsx/corpus: 4,529 JavaScript
  files (automaton refuses 40, with decorators and the like), 4,586 TypeScript same and 1 refused, 1,258 TSX, 3,056 declarations. The larger JavaScript files (3,920 in
  all) passed with the build before the last change, which only touched takes() and line breaks.
* **Final code, --programs all.programs (39,362 programs, 32,446 valid).** 16 other trees (automaton 8), all of them the known kind of comments with U+2028 or U+2029; no
  crash; otherwise only refusals.
* **Damaged real files, --fuzz.** pass. Final code, seed 27124: 826,142 pieces, 101,311 valid, 0 other trees, no crash. Before the last change: seed 27121 with 3,248,431
  pieces (362,350 valid) and --long seed 27122 with 412,197 pieces (63,457 valid), 0 other trees.
* **The patch applied to the untouched base with patch -p1.** pass, gives the same files as my copy.

## Numbers

* **cycles per token, JavaScript, after / before the repairs.** descent 37.39 / 37.53, threaded 34.13 / 34.55  (`r3-tools/give-back-js-v3`)
* **cycles per token, minified JavaScript, after / before.** descent 34.51 / 34.91, threaded 33.00 / 32.94  (`r3-tools/give-back-js-v3`)
* **cycles per token, TypeScript, after / before.** descent 39.70 / 39.68, threaded 37.47 / 38.47  (`r3-tools/give-back-ts-v3`)
* **cycles per token, TSX, after / before.** descent 36.27 / 37.45, threaded 36.66 / 36.28  (`r3-tools/give-back-ts-v3`)
* **cycles per token, TypeScript declarations, after / before.** descent 35.08 / 35.18, threaded 41.12 / 41.12  (`r3-tools/give-back-ts-v3`)
* **cycles per token, minified JavaScript, built without -C target-cpu=x86-64-v3.** descent 44.89, threaded 161.72  (`r3-tools/give-back-js`)
* **time of a plain visitor (Visit) on a tree that is not in the caches, compared with a tree of oxc_parser; oxc_parser itself was not timed.** descent 0.96 to 0.99,
  descent-leaves 0.81 to 0.88, threaded 0.84 to 0.91, automaton 0.79 to 0.84. Example of one run in ns per token: oxc_parser 13.40, descent 13.13, descent-leaves 10.86,
  threaded 11.30, automaton 10.53  (`r3-tools/walk-js, walk-js-5, walk-js-9, walk-js-9-again, walk-ts, walk-ts-11 (example: walk-js)`)
* **time of SemanticBuilder::build on a tree that is not in the caches, compared with a tree of oxc_parser.** descent 0.96 to 1.05, descent-leaves 0.91 to 1.11, threaded
  0.93 to 1.00, automaton 0.89 to 0.93. In walk-js-9 descent and automaton stood out with 1.32 and 1.19; the repetition with the same files (walk-js-9-again) gave 0.96
  and 0.89, so I leave that run out of the ranges  (`r3-tools/walk-js, walk-js-5, walk-js-9-again, walk-ts, walk-ts-11`)
* **bytes of arena per token before the repair, 980 JavaScript files.** descent 257.7, descent-leaves 293.0, threaded 293.0, automaton 113.1, oxc_parser 37.8  (`counted
  by toolcheck --places, not a timing`)
* **bytes of arena per token now, JavaScript (3,911 files, three parts).** descent 36.0 to 36.6, descent-leaves 56.5 to 57.0, threaded 57.1 to 57.6, automaton 153.8 to
  183.1, oxc_parser 37.3 to 37.7  (`counted by toolcheck --places, not a timing`)
* **bytes of arena per token now, TypeScript corpora (26,759 files, by language and part).** descent 37.8 to 42.6, descent-leaves 60.3 to 70.5, threaded 59.6 to 72.0,
  oxc_parser 40.8 to 55.8; automaton 547 to 621 on the 4,489 mostly small JavaScript files in there  (`counted by toolcheck --places, not a timing`)
* **deepest nesting without a crash in a thread with 2 MB of stack, oxc_parser / descent / descent-leaves / threaded.** (a) 4442 / 21484 / 32421 / more; [a] 2636 / 5859 /
  5370 / more; function f(){b} 1000 / 3612 / 3222 / more; -b 37109 / 28906 / 21484 / more; type (b) 5565 / 3076 / 3076 / 3222; conditional type 10741 / 4979 / 4979 /
  16210  (`tried out by toolcheck --depth 2048, not a timing`)
* **note on the machine.** memory was 1.13 to 1.32 times slower than at best in these runs: compare within a run, the absolute numbers are too high  (`note of tools/perf
  in the runs above`)

## What was tried

* First comparison of old and new code in a workspace of my own: threaded was five times too slow because the build flag of research/parser-designs/.cargo/config.toml did
  not apply there. Repeated with the flag; the difference became a point for the documentation.
* Looking for faults with the existing checks only: ContentEq, spans, ids and the semantic analysis were equal on programs with the wrong capacity and with filled cells.
  Only printing every field and comparing the places of vectors and nodes showed them.
* Giving back memory in the automaton: not done, its blocks grow upwards, so the unused part is not what the arena would hand out next.
* Replacing all node ids before the tools run: no tool noticed, so numbering the nodes in the order of oxc_parser would gain nothing.
* Damaging trees on purpose to see whether the comparison notices: comments, spans, names, statements, module kind and the mark for functions called at once were all
  noticed by several tools, but never by the React compiler on these programs.
* First version of the new oracle check compared the contents of cells as well and reported false differences, because a semantic analysis had filled those of the other
  tree. They are left out now.
* My own tool for changing trees copied copies and needed 12 GB on deeply nested programs. That was a fault of the tool, not of the trees; its growth is limited now.
* Numbers of the semantic analysis scatter: one accepted run showed descent 32 percent slower than oxc_parser's trees, its repetition 4 percent faster. Nothing finer than
  about 10 percent can be read out of them.

## What is missing

* All 19 tools together ran on 2,373 of about 30,700 real files. Every field and the places were compared on all files up to 1.5 MB; the 9 larger JavaScript files went
  only through --check.
* The complete comparisons of every field were done with builds before the last repairs. After the last change I repeated what the brief asks for (cases, --check,
  --programs, --fuzz), not the sweep over all tools.
* AddressSanitizer ran without the linter and only on short programs and 192 real files. No Miri, no MemorySanitizer.
* Only Linux on x86-64. The way around the window in threaded/src/window.rs for kernels that refuse the mapping was not provoked on purpose.
* Limits were read in the code, not run: threaded refuses programs above about 16.7 million tokens; in an arena of fixed size of 2 GB the block of 256 bytes per token
  should allow roughly 7 to 8 million tokens.
* The one panic of the minifier on a real file, which happens with the tree of oxc_parser, too, was not looked into.
* The module record, a list of errors and Flow are still missing for a full replacement of oxc_parser, as the README says.
* The in-place builders were checked only with ast-bench, not with the tools.
* The files kept aside for the final check were not touched.

## Advice

Take the patch (12 files, 413 lines, all below research/parser-designs/ast) and add cases.new to cases.txt. I kept my test program out of the patch because it pulls in
the whole toolchain; its sources are in $S/ast/r3/work-tools/toolcheck, a built copy is $S/ast/r3/work-tools/bin/tc12. If other changes to descent or threaded are merged,
run the stricter `--check` and `--cases` again: the new oracle check covers the two faults in the trees.
Sentences for README.md:
1. Instead of "Whoever relies on their order has to number them anew.": "Those of `oxc_parser` follow the order in which it makes the nodes. Nothing in the toolchain
relies on that: `oxc_semantic` gives every node a new number before the linter, the mangler or the React compiler read one."
2. New paragraph behind "What is missing for a replacement": "**Options of `oxc_parser` that these parsers do not have.** Parentheses are always kept (`preserve_parens:
true`) and patterns of regular expressions stay text (`parse_regular_expression: false`). The formatter wants no parentheses and panics when it meets a
`ParenthesizedExpression` or a `TSParenthesizedType`; the linter wants parsed patterns and silently reports nothing about regular expressions without them. A short pass
over the tree makes up for each. `return` outside of functions is accepted only with `SourceType::cjs()`, `%name()` of V8 never. The linter also needs the module record,
and the irregular white space, which `Tokens::irregular_whitespaces` has."
3. "`descent` and `threaded` find out whether a source of `ModuleKind::Unambiguous` is a script or a module. The automaton and the builders in `inplace/` do not take such
sources."
4. "**Memory.** `descent` and `threaded` ask the arena for one block of about 256 bytes for every token, and more for names and literals, and give back what they did not
use. What stays is 36 to 43 bytes for a token with `descent` (`oxc_parser`: 37 to 56) and 56 to 72 with `descent-leaves` and `threaded`. The automaton gives nothing back:
154 to 183 bytes for a token of ordinary JavaScript and at least 256 KB for a file."
5. "A tree refers only to the source text and to the arena: the parser, the tokens and the zeros behind the text may go before it."
6. "**Stack.** `descent` gives up by itself 5 MB below where it was called. A thread with less stack (Rust gives 2 MB) overflows before that, as it does with
`oxc_parser`; most things may be nested deeper than there, chains of unary operators and nested types less deep."
7. "Whoever takes the crates into a build of their own has to pass `-C target-cpu=x86-64-v3` as `.cargo/config.toml` does here. Without it the trees are the same, but on
minified JavaScript `threaded` took about five times as long and `descent` 1.3 times."
8. "`threaded` refuses programs of more than about 16.7 million tokens. Raw transfer (`napi/parser`) works if the text is the first thing in the arena of fixed size, as
there."
For the write-up I would say: "The trees are not only equal, they can be used: 19 tools of the toolchain gave the same output byte by byte on 2,373 real files. This check
found two faults that comparing trees had not shown, and both are repaired." I would not claim more than "about as fast" for the semantic analysis on our trees, since
those numbers scatter by about 10 percent.
