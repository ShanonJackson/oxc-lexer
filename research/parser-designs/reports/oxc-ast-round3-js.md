# Third round: a fresh reader of the JavaScript parts

> Everything repaired here is in the code. The new bugs of the lexer are in `generator/lexer-bugs.txt`.

## Summary

I tried to refute that `descent`, `descent-leaves`, `threaded` and `automaton` give the tree of `oxc_parser` for JavaScript and JSX, and that no design (the three of
`inplace` included) crashes, hangs, takes needless quadratic time or leaves its memory. As it stood, the claim was wrong: I found 16 defects in the designs. I found them
by reading the designs next to `oxc_parser` and writing a program for every suspicion, by changing real files, by growing lists, chains and nestings across the fixed
sizes, and with builds that check themselves (assertions, AddressSanitizer).
Three valid programs crashed a parser: one in `threaded`, one in `inplace` (backward) and one in `inplace-uniform`. The one in `threaded` matters most. A run of more than
64 tokens that consists only of patterns such as `{a}` in a parameter list, lying across token 2,048 of a file, used nodes that had not been made yet. `threaded` also
read up to about 100 bytes behind the array of token kinds, for a program that it refuses in the end.
Six defects gave another tree, nearly all with `/*#__PURE__*/`, `/*#__NO_SIDE_EFFECTS__*/` or names with escapes. One refused a valid program, one left random numbers in
a field that the comparison of the bench does not look at, and four made the time grow with the square of unusual nestings or templates. Counting shared defects once per
design, `threaded` had nine, `descent` three, `descent-leaves` two, `automaton` three, and each of the three `inplace` builders three.
All 16 are repaired at the root; one quadratic case is repaired for JavaScript only and remains for a special case of TypeScript. None of the defects changed the tree of
a real file at hand. With the repairs, 3,954 JavaScript files (21.0 million tokens) give the same tree in all designs, and 13,331 TypeScript files (7.8 million tokens) in
the three designs that take TypeScript. AddressSanitizer and the assertion build reported nothing in what I ran of them after the last change to the code.
The other trees that I still know of come from the lexer; two such cases and one refusal caused by it are new and not in `lexer-bugs.txt`. What the designs refuse
although `oxc_parser` accepts it is listed below, and I added the missing entries for JavaScript and JSX to the README.
In the one accepted timing, `threaded` ran at 0.99x of its old speed and `descent` needed 38.83 instead of 38.46 cycles per token, so the repairs cost about one percent
at most, which is within the spread. The last two changes to `threaded` and all changes to `automaton` and `inplace` were not timed.
For the question of the user this means: for ordinary code the statement "the same tree" holds as far as files can show it. But 29 million tokens of real files had not
shown three crashes, so the write-up should say "no other difference known", not "none". The tail-calling parser had the most defects, and several of them sit in the
borders, distances and special paths that its speed comes from.

## Findings

* **threaded**, repaired. js: 1,970 `;` and then `function f({a0},{a1},...,{a39},b){}` (the same with `([{a0},...,{a39},b])=>c`); at the start of a file from 512 such
  parameters on. Crash (SIGSEGV; confirmed with the original code) or property names without a node. A pattern of plain names is recognised by the kinds of its tokens
  alone, so a run of more than 64 tokens of nothing but such patterns went past the leaves, which are made 2,048 tokens at a time.
* **inplace (backward)**, repaired. js: 4,092 `;` and then `const a=/*#__NO_SIDE_EFFECTS__*/b=>c`. Crash (SIGSEGV) if the name in front of the arrow is the last token of
  a block of 4,096.
* **inplace-uniform**, repaired. js `/*#__NO_SIDE_EFFECTS__*/(a)=b` (also `(a.b)++`, `for((a)of b)`, `[(a)]=b` with the comment in front of the parenthesis). Crash
  (SIGSEGV): it looked for a parenthesis node, which the target of an assignment does not have.
* **threaded**, repaired. A damaged program with a parenthesis that is never closed (found with AddressSanitizer in a list of refused programs, not shortened). Read up to
  about 100 bytes behind the array of token kinds while looking for `=>`. The program is refused in any case.
* **threaded, automaton**, repaired. jsm `export/*#__NO_SIDE_EFFECTS__*/ default function(){}`. Another tree: the comment was not applied to the function.
* **descent, descent-leaves, threaded**, repaired. js `class A{c\u006fnstructor(){}}` (also as a string with escapes). Another tree: the method had the kind `method`
  instead of `constructor`.
* **threaded**, repaired. ts `/*#__PURE__*//a/.b()`. Another tree: the comment was not applied if a statement starts with a regular expression. TypeScript only.
* **automaton, inplace, inplace-ordered, inplace-uniform**, repaired. Any source whose type is `unambiguous`. Another tree: the source type of the program stayed
  `unambiguous` instead of script or module. These designs do not take such sources any more.
* **inplace, inplace-ordered, inplace-uniform**, repaired. js `class A{#g\u0065t}`. Another tree: an `IdentifierName` instead of a private name with an escape.
* **inplace-ordered**, repaired. js `({a: /*#__PURE__*/ b().c = d} = e)`. Another tree: the comment was not applied to the call.
* **descent**, repaired. js `l\u0065t`. The numbers of reference and symbol were random (padding copied without being set). It shows only in the Debug text; the
  comparison of the bench does not look at them.
* **threaded**, repaired. js `/*#__PURE__*/async:{}`. Refused a valid program.
* **descent, descent-leaves, threaded**, repaired. js: a tagged template with very many illegal escapes, a`\u${b}\u${b}...`. Time grew with the square of the number of
  parts.
* **automaton**, repaired. js: a`\u${b}\u${b}...`. Time grew with the square of the number of parts: 4 times the parts took about 20 times the time in a growth test (not
  an accepted `perf` run).
* **threaded**, repaired. js `async(async(async(...a...)))`. Time grew with the square of the nesting: 4 times the levels took about 16 times the time in a growth test.
* **threaded**, repaired. js `(b=(b=(b=a)=>c)=>c)=>c` with more than 200 tokens in the parameters. Each level was read once more, so the time grew with the square of the
  nesting. Repaired for JavaScript. In TypeScript it remains for arrow functions with a return type and no other type inside, `(b=...):T=>c`.
* **lexer (all designs)**, not repaired. js as a script: `a<<!--b\nc`. The lexer reads `<` and an HTML-like comment; `oxc_parser` reads `<<`, `!`, `--`. Another tree. Not
  in lexer-bugs.txt.
* **lexer (all designs)**, not repaired. js `//a@license` (also `/*a@license*/`). If `@license` is the very end of a comment that starts with something else, the lexer
  does not call the comment legal, so its content, and for some comments its position and what it is attached to, differ. `// @license` and `/* a @license */` are right.
  Not in lexer-bugs.txt.
* **descent, descent-leaves, threaded**, not repaired. ts `a<(b)<c>>(d)`. Refused, `oxc_parser` accepts it as comparisons and a shift. By the token numbers in the message
  the lexer has split `>>` in two. Found in passing; not in lexer-bugs.txt, where the second group is close to it.
* **descent, descent-leaves, threaded**, not repaired. jsx `<a>{...b, c}</a>`. Refused, `oxc_parser` accepts it. JSX has no such form, so I left it and put it into the
  README.
* **descent, descent-leaves, threaded**, not repaired. source type unambiguous: `await /x/u; export {}`. Refused: the lexer has read divisions, because it does not know
  yet that this is a module. Now in the README.
* **all designs**, not repaired. js `/*#__PURE__*/(/*#__PURE__*/(...a()...))`. Time grows with the square of the nesting. `oxc_parser` does the same.
* **automaton, inplace**, not repaired. js: 8,388,607 `;`. Refused; 8,388,606 are fine. Also refused: 600 nested blocks, `do` or `try`, and arrow functions with 16,384
  parameters with default values (4,097 are fine). The limit of tokens is now in the README.
* **threaded**, not repaired. js: more than 16,764,928 tokens. Refused according to the code; 16,764,928 `;` give the same tree. I did not run a larger file. Now in the
  README.

## Changes

* `ast/threaded/src/rare.rs`: `object_pattern` asks for the leaves with `val`, which makes them if they are missing, instead of `near`. No crash in long runs of patterns
  of plain names. One more comparison for each name in such a pattern; not timed.
* `ast/threaded/src/rare.rs, ast/threaded/src/functions.rs`: `method_kind` compares the cooked name in the key node instead of the source text. `constructor` with escapes
  is a constructor
* `ast/threaded/src/statements.rs`: `export default` looks for a comment behind each of the two words. NO_SIDE_EFFECTS between `export` and `default` is applied
* `ast/threaded/src/expressions.rs`: `mark_statement`: `async:` is a label, and a regular expression is an expression in TypeScript as well. No refusal of a marked label
  called `async`; PURE applies in front of a regular expression. Only statements with such a comment get there.
* `ast/threaded/src/lib.rs`: Illegal template parts are matched with their tags in one forward pass (`untagged`). Linear instead of quadratic time
* `ast/threaded/src/lists.rs, engine.rs, rare.rs, lib.rs`: `Core::closing` remembers where the parentheses inside of the one asked for are closed. Linear time for nested
  `async(...)` and for nested parameters of more than 200 tokens in JavaScript
* `ast/threaded/src/lists.rs`: `far_ahead` ends with the tokens of the file. No read behind the array of kinds
* `ast/descent/src/classes.rs`: `is_constructor` compares the cooked name of the key. `constructor` with escapes is a constructor, also in `descent-leaves`
* `ast/descent/src/leaves.rs`: `disguised` writes the fields one by one instead of copying a node with unset padding. No random reference and symbol numbers
* `ast/descent/src/expressions.rs, lib.rs, statements.rs, parser.rs`: The illegal template parts are a stack, from which a tagged template takes its own. Linear instead
  of quadratic time
* `ast/automaton/src/marks.rs`: `export default` leads to the function behind it. NO_SIDE_EFFECTS between `export` and `default` is applied
* `ast/automaton/src/build.rs`: `find_illegal` is one forward pass with a stack of open templates. Linear instead of quadratic time
* `ast/automaton/src/lib.rs, ast/inplace/src/{backward,ordered,uniform}/mod.rs`: `takes` says no to sources that may be script or module. No program with a wrong source
  type
* `ast/inplace/src/backward/functions.rs, marks.rs, builder.rs`: The node of a function is noted at the token whose turn makes it. No crash at the border of a block
* `ast/inplace/src/uniform/marks.rs`: The value of a group is taken from the lane instead of being searched for along the left operands. No crash for NO_SIDE_EFFECTS in
  front of a parenthesised target
* `ast/inplace/src/ordered/marks.rs`: A target with a default value is told apart from a class, which has the same number elsewhere. PURE is applied in patterns that are
  assigned to
* `ast/inplace/src/uniform/loops.rs, ordered/expressions.rs, backward/expressions.rs`: `key()` knows private names with escapes. Private names stay private names
* `ast/README.md`: The paragraph about what the designs refuse names the JSX form, `await` in front of a regular expression in sources that may be script or module, the
  limits of tokens, and that the automaton has to know script or module. The refusals for JavaScript and JSX that I found are listed

## Checks

* **Build of the final code (18:03 UTC).** No warnings
* **`--cases` with ast/cases.txt, 773 programs.** descent 0, descent-leaves 0, threaded 0, automaton 51 (as expected), automaton+descent 0, inplace 90 each: not as they
  should be
* **`--cases` with the generator's cases.txt, 1,187 programs.** descent 0, descent-leaves 0, threaded 0, automaton 20, automaton+descent 0, inplace 20 each
* **`--cases` with my cases.new, 31 programs.** 0 for descent, descent-leaves, threaded and automaton; 2 for each builder of inplace (labels called `async`, refused as
  before). The original threaded ends with SIGSEGV on both programs with patterns; the original inplace crashed on this list, too.
* **`--check` on JavaScript files: 3,880, 51 minified, and 14 and 9 of two smaller folders; 21.0 million tokens.** different 0 and no refusal in every design. After this
  run only the wording of one comment changed; the smaller part of the files was checked once more with the final build.
* **`--check` on TypeScript: 5,782 ts, 1,248 tsx and 6,301 declaration files, 7.8 million tokens.** different 0 and no refusal in descent, descent-leaves, threaded
* **Scripts of real files joined to 100,824, 396,310, 1,009,349 (minified), 1,056,744 and 3,147,682 tokens, and a jsx file of 111,815 tokens.** Same tree in every design
  that takes them. The files of 1,056,744 and 3,147,682 tokens were run before the last repairs only.
* **Real pieces with changed comments, white space, line ends, names and parentheses, valid programs only, all changes in: js 13,538, jsx 13,948, ts 10,579, tsx 34,408.**
  Other trees only from the lexer (`<<!--`, `@license` at the end, U+2028 in block comments). The refusals of descent and threaded that I looked at were known ones, apart
  from ts `a<(b)<c>>(d)`.
* **AddressSanitizer after the last change to the code, arrays that end exactly where they have to: 4,190 written programs, 162 programs with marked comments, changed
  pieces js 10,708 and jsx 14,551.** No report. Earlier runs gave the read behind the kinds and the crash of inplace-uniform, both repaired.
* **Build with assertions, overflow checks and the feature `checks` of threaded (a border every 128 tokens): changed pieces js 19,505 and jsx 23,737, all designs.** No
  assertion, no crash
* **The same build, threaded only: 957 kinds of lists and chains with 150 pieces.** No assertion in 10 of 12 parts that ran to the end; two parts reached their time limit
  without one
* **576 kinds of lists (patterns, classes, objects, imports, exports, JSX, statements) with 40 and 600 pieces against oxc_parser.** No other tree in any design; only
  automaton and inplace refuse some, such as 600 nested blocks
* **66 kinds of long names, strings, templates, comments and chains with 32,767, 32,768, 65,535 and 65,536 pieces.** Same tree in descent, descent-leaves, threaded
* **236 kinds of nesting with 40,000 levels on a stack of 8 MB, all designs.** No crash. Trees were not compared at this depth.
* **Programs moved through every offset from 0 to 4,159 tokens (js, jsm, jsx), before the last repairs.** No other tree
* **`--fuzz` with the final code, three designs: 237,000 pieces (49,762 valid), and with `--long` 20,840 pieces (4,714 valid).** One difference: `class extends a{}` as a
  statement is refused, which is known
* **A parser that has been used before against a fresh one, also after refused programs.** No difference
* **final.patch applied to the untouched base.** Applies cleanly and gives exactly my copy

## Numbers

* **JavaScript, 2,857 files, 2,528,506 tokens: threaded, old and new code.** 34.77 and 35.26 cycles per token; new against old 0.99x (rounds 0.93 to 1.01)
  (`r3-js/old-new-js (accepted; memory 1.31x slower than at its best, so the ratios are fine and the absolute numbers too high). New code of 17:07, without the last two
  changes to threaded.`)
* **JavaScript, the same files: descent, old and new code.** 38.46 and 38.83 cycles per token  (`r3-js/old-new-js`)
* **JavaScript, minified, 38 files, 1,898,126 tokens: threaded, old and new code.** 32.35 and 32.58 cycles per token; new against old 0.99x (rounds 0.99 to 1.02)
  (`r3-js/old-new-js`)
* **JavaScript, minified, the same files: descent, old and new code.** 34.93 and 35.48 cycles per token  (`r3-js/old-new-js`)

## What was tried

* Reading the code next to oxc_parser with a program for every suspicion found most of the wrong trees; growing lists and chains found the crash in threaded; changed real
  pieces under AddressSanitizer found the crash in inplace-uniform.
* 53 programs with hashbang, byte order mark, directives and empty files: no difference in any design.
* Every end of the text in arrays that end exactly there (608 js programs): no report and no other tree.
* 4,928 programs with marked comments in front of about 100 words and operands (all for js and ts, part of those for modules; the list hit its time limit): no difference
  after the repairs.
* Deep nesting found no crash in any design: the guard against using up the stack works.
* The first lists for AddressSanitizer used one large array of kinds for all programs, which hides reads behind it. Only arrays of exactly the right size showed the read
  in threaded.
* The first joined files were modules with the same export twice, which oxc_parser refuses, so I joined scripts only.
* I left `<a>{...b, c}</a>` refused instead of accepting it, because JSX does not have it.

## What is missing

* Not timed: the last two changes to threaded (names in patterns of plain names, statements with a marked comment) and all changes to automaton and inplace.
* Growth of time: measured for 223 kinds of lists and about 100 of 183 kinds of nesting, before the last repairs. The remaining 84 were queued but did not get their turn.
* The quadratic case of threaded in TypeScript, `(b=...):T=>c` nested with more than 200 tokens, is not repaired.
* 40,000 levels of nesting instead of 100,000, and without comparing the trees at that depth.
* Two of the twelve parts of the lists in the assertion build did not run to the end, and one long list under AddressSanitizer was cut off by its time limit.
* Most of one generated list was not run (parts 2 to 23 of 24; the first two had 64,159 programs), nor the collected fixtures of other parsers.
* The complete files were not run with AddressSanitizer or assertions, only pieces of them.
* No file above 16,764,928 tokens was given to threaded.

## Advice

1. Take the whole patch. If only one change can go in, take the one in `object_pattern` of `threaded/src/rare.rs`: it is a crash on valid JavaScript in the fastest
design.
2. Append `cases.new` to `ast/cases.txt`. Every builder of `inplace` then has two more programs that are not as they should be (labels called `async`).
3. Time the designs again with the final code before publishing speeds; my timing lacks the last two changes to `threaded` and everything in `automaton` and `inplace`.
4. In the write-up, say that no other difference is known, and name the exceptions: the list of refusals in the README and the bugs of the lexer. Do not say that a parser
never takes quadratic time: nested parentheses that each have a PURE comment do so in every design, as in `oxc_parser`.
5. Mention that none of the 16 defects showed in the real files, and that the tail-calling parser had nine of them against three in the conventional one.
6. Add `a<<!--b\nc` (js as a script), `//a@license` (js) and `a<(b)<c>>(d)` (ts) to `lexer-bugs.txt`.
7. Keep the feature `checks` in the routine. It puts a border every 128 tokens instead of every 2,048, so that short lists already reach the places where the crash was.
