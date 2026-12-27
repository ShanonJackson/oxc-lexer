# Third round: a fresh reader of the TypeScript parts

> Everything repaired here is in the code, in all parsers that had it. The four new bugs of the lexer are in `generator/lexer-bugs.txt`; the third one needs a `<` or `>`
> in the default value to show.

## Summary

I read the TypeScript parts of descent and threaded next to oxc_parser, function by function, and wrote short programs for every suspicion. I then ran kinds of tests that
had not been run before: programs shifted token by token over the border of a stretch of threaded, attempts inside of attempts, cut-off programs, subtrees of real files
exchanged by kind, real files changed in white space, names and comments, deep nesting, and AddressSanitizer on short programs. On the real files all three parsers gave
the tree of oxc_parser. For rare programs the claim was wrong in the state I was given: I found 20 kinds of differences or memory errors and repaired all 20. Nine of them
gave another tree for programs that oxc_parser accepts and that I take for valid; four of these nine only lost what a comment like /* @__PURE__ */ says. Another tree also
came out for `yield` in a namespace inside of a generator, which is a semantic error in TypeScript. Six kinds were wrong refusals of valid programs (two of them overlap
with the nine), one was a wrong refusal of invalid declaration files, four accepted something invalid, and one was a read behind an array. Four of the 20 concerned all
three parsers, the other 16 only threaded. The most serious one also hits plain JavaScript: more than 16 patterns like `{a}` in a row across the border of a stretch of
2,048 tokens gave a broken tree in threaded, and a nested form of it in types crashed the parser. After the last change (17:43 UTC) the benchmark was built without
warnings and all checks of the brief passed again: both lists of cases, the corpora, the fixtures, the generated lists and damaged pieces of files. On 13,331 fetched
TypeScript files, 13,430 files of a second corpus and 3,954 JavaScript files there was no other tree; in the second corpus one .ts file is refused by all because of a
known bug of the lexer, and one .d.ts file is accepted although oxc_parser refuses it. The only other trees left in all final lists come from known bugs of the lexer
(comments with U+2028/2029, `!` and `?` types). The two accepted timings before and after the repairs show no cost: the differences are between -3.8 and +1.3 percent and
go in both directions, from one run each on slow memory. Two weaknesses of threaded stay open: memory grows with the square of the nesting for arrow functions in default
values of arrow functions, and `x=a<b<b<b..` with some thousand levels takes it seconds where descent needs about a tenth of a second (time stamps under load, not a
measurement). I also found four bugs of the lexer that are not in its list. For the question of the user this means: on real files the claim held before and after, and
after the repairs I know of no other tree in valid programs except those that come from the lexer. It is not a proof: tests that looked at a new place still found
something in the last hour, so the write-up should say "no difference known besides the listed ones". "Valid" in this report means that oxc_parser accepts the program and
that the grammar allows it by my reading; I did not run the TypeScript compiler.

## Findings

* **threaded**, repaired. JavaScript and TypeScript: `let[{a},{a}, .. 40 times]=b` or `function f({a}, .. 40 times){}` with about 1,900 to 2,050 `;` in front; TypeScript:
  `type x=({a}:({a}:..a)=>b)=>b` from 500 levels on. More than 16 shorthand patterns in a row, with nothing in between that asks for a value, at the border of a stretch
  of 2,048 tokens: the values were not there yet. Another tree in 47 of 114 and 48 of 114 tested positions; the process that ran the old parser and compared these trees
  crashed with a read of address 0. The nested form in types crashed the parser with a segmentation fault.
* **descent, descent-leaves, threaded**, repaired. JavaScript: `class a{\u0063onstructor(){}}` and `class a{'\x63onstructor'(){}}`. A constructor whose name is written
  with escapes became an ordinary method: another tree.
* **threaded**, repaired. TypeScript: `class x{#a;y(){e&&#a in b as c+d}}` and `class x{#a;y(){#a in b as c+d}}`. The first gave another tree, the second was refused: `#a
  in b` was not treated as an operand of the operators behind `as c`.
* **threaded**, repaired. TypeScript (module or unknown): `export namespace a{await(c)}` and `export namespace a{await c}`. The first gave a call instead of an await
  expression, the second was refused. Behind `export`, `await` keeps its meaning in a namespace.
* **threaded**, repaired. TypeScript: `a<import("b",)>(c)`, `new a<b|import("c",)>(d)`, `a<import("b",{})>(c)`. Read as type arguments although an import type cannot look
  like this; oxc_parser reads comparisons with a call of `import`. `type x=import("a",)` was accepted. Another tree.
* **threaded**, repaired. TypeScript: `export/*#__NO_SIDE_EFFECTS__*/default function(){}`. The comment was not applied to the function: another tree.
* **threaded**, repaired. JavaScript: `a=/*#__NO_SIDE_EFFECTS__*/function(){}`, line break, `b`. The comment was not applied if the statement ends without a semicolon:
  another tree.
* **threaded**, repaired. TypeScript: `/* @__PURE__ */ /a/.b()` as a statement. The comment was not applied to the call because a regular expression starts the statement:
  another tree.
* **threaded**, repaired. TypeScript: `<a>/* @__PURE__ */<b>c()`. A comment between two type assertions was not applied: another tree. The same place had a loop whose
  work grew with the square of the number of assertions in a row; it is gone.
* **descent, descent-leaves, threaded**, repaired. TypeScript: `function*a(){namespace b{yield}}`. `yield` became a name instead of a yield expression, and `yield c` was
  refused. The program is a semantic error in TypeScript, but oxc_parser accepts it.
* **descent, descent-leaves, threaded**, repaired. TypeScript: `class a{[b:string]:c,d:e}`. Refused: a comma may end an index signature of a class.
* **descent, descent-leaves, threaded**, repaired. TypeScript: `class b{declare a:(...c,)=>d}`. Refused: the type of a member with `declare` is read in an ambient
  context, where a comma may follow a rest parameter.
* **threaded**, repaired. TypeScript with unknown source type (every .ts file): `abstract class a extends(await b){}export{}`, `interface a{[await b]:c}`, `type a={[await
  b]:c}`, `let a:(b=await c)=>d`. Refused, because the knowledge that the source may still be a module was lost inside of types and abstract classes.
* **threaded**, repaired. TypeScript: `export default abstract`, line break, `class a{}`; also `export global{}`. Refused although oxc_parser accepts them; in the first
  one `abstract` is a name and the class is a statement of its own.
* **threaded**, repaired. TypeScript, cut off inside of a parenthesis: `a<({` or `a<({b=c}`. AddressSanitizer: a look-ahead (`far_ahead` in lists.rs) read up to about 100
  entries behind the array of token kinds. The tree was right and no crash was seen without the sanitizer. The function also serves JavaScript.
* **threaded**, repaired. JavaScript: `function*a(){try{}catch(yield){}}`; modules: `try{}catch(await){}`; TypeScript scripts: `await as b`. Accepted the first two
  although they are invalid, and treated the last one in another way than oxc_parser.
* **threaded**, repaired. JavaScript: `class b{#a;c(){super.#a}}`; TypeScript: `import type a,{b}from"c"`, `import type a,*as b from"c"`, `type a<out extends b>=c`.
  Accepted although invalid; descent and oxc_parser refuse them.
* **threaded**, repaired. JavaScript: `function a<b>(){}`. Accepted type parameters of functions in JavaScript files.
* **threaded**, repaired. JavaScript: `class a{b.#c(){}}`. Accepted `b.#c` as the name of a method.
* **threaded**, repaired. .d.ts: `const a=function(){const b}.c`. Refused although oxc_parser accepts it (invalid TypeScript: a function body in a file of declarations).
* **descent, descent-leaves**, not repaired. .d.ts: `enum a{b=()=>{const c}}`, `class a{[(()=>{const b}).c]:d}`, `const a=(()=>{const a}).a`. The same refusal stays in
  descent where the function body stands inside of a type, an enum, a class or an object. Invalid TypeScript, therefore left.
* **threaded**, not repaired. JavaScript: `(a=(a=(a=..a)=>c)=>c)=>c`, also `({a=..}:b)=>c`. Memory grows with the square of the nesting: with 3,000 levels (21 KB) the
  process needed 399 MB at its peak, with descent 17 MB. The tree is right. Not repaired: no simple way found that costs nothing on ordinary arrow functions.
* **threaded**, not repaired. TypeScript: `x=a<b<b<b..`, 8,000 levels and more (16 KB). Found at 18:05, not repaired, and the parser before my changes behaves the same.
  Every `<` tries type arguments up to the end of the program, and a failed attempt is only remembered for its first `<`. By the time stamps of result files (machine
  under load, not a measurement) 8,000 levels took about 8 s, 15,000 about 17 s, descent about 0.1 s for each. The tree is right up to at least 15,000 levels; 30,000 are
  refused at once because of the limit of the stack.
* **descent, descent-leaves, threaded**, not repaired. TypeScript: `type x=a extends b?c:d extends b?c:d ..` or `x=a<b<b..`, 300,000 times. Refused although oxc_parser
  accepts them if it gets a large stack: the documented limit of 5 MB of processor stack. `namespace a.b.b..{}`, 300,000 labels and `y?(a):b=>c:..` in this number are
  refused by descent only. No crash of the parsers seen there.
* **descent, descent-leaves, threaded**, not repaired. TypeScript, all refused although oxc_parser accepts: `export as namespace if;`, `let x:({a:b;}?)`, `let
  x:([A.B]?)`, `let x:!asserts a`, `class a implements this{}`, `class implements A{}`, `async function f(){import a=await}`, `()=>void is b`, `if(a)import b=c`, `{import
  h=i}`, `export namespace` + line break + `a{}`. Refusals of odd or invalid programs. Unimportant, left as they are. Only threaded also refuses `abstract class{}`,
  `declare class{}` and `<a>b=c`.
* **descent, descent-leaves, threaded**, not repaired. All accept: `class a{constructor}`, `class a{'constructor'=b}`, `class a{#constructor(){}}`, `yield as a` outside
  of generators in modules. Only descent: `class a{public static{}}`, `class a{accessor b?:c}`, `class a{@b static{}}`, `using a!:b=c`. Only threaded: `async(public
  a)=>b`, `type a={set b(c):d}`, `class a{get b<c>(){}}`, `class a<await>{}` in modules, `@a?.b class c{}`. Accepted although oxc_parser refuses them. For `new<a/>.b()`
  in TSX (refused by oxc_parser) descent and threaded also give different trees. Left as they are.
* **lexer (all parsers)**, not repaired. JavaScript script: `a<<!--b`, line break, `c`. New, not in lexer-bugs.txt: the lexer reads `<` and an HTML comment instead of
  `<<`; all three give another tree. Report only.
* **lexer (all parsers)**, not repaired. TypeScript: `a<new a<b>>(c)`. New, not in lexer-bugs.txt: `>>` is split although it is the operator here; all refuse. Report
  only.
* **lexer (all parsers)**, not repaired. TypeScript: `a<<b>(c=d)=>e>(f)`. New, not in lexer-bugs.txt: `<<` is not split when the function type has a default value (a
  semantic error in TypeScript that oxc_parser accepts); all refuse. Report only.
* **lexer (all parsers)**, not repaired. TypeScript: `type x=a<a<a<..b>>>` with 66 or more levels whose `>` stand next to each other; 65 still work. New, not in
  lexer-bugs.txt: the closing angles are not split; all refuse. Report only.

## Changes

* `ast/common/src/lib.rs`: `are_options` (the options of an import type) moved here from descent/src/types.rs. both parsers use the same rule
* `ast/descent/src/types.rs`: uses `ast_common::are_options`. no change of behaviour
* `ast/descent/src/classes.rs`: `is_constructor` looks at the kind and the decoded text; an index signature only without `get`, `set` and the like in front, and a comma
  may end it; the annotation of a member with `declare` is read as ambient. constructors with escapes, `class a{[b:string]:c,d:e}`, `class b{declare a:(...c,)=>d}`
* `ast/descent/src/declarations.rs`: the body of a namespace keeps the meaning of `yield`. `function*a(){namespace b{yield}}`
* `ast/threaded/src/rare.rs`: `object_pattern` asks for the last value it needs; `method_kind` and `is_constructor` use the decoded text; `pure_assertions` and
  `has_pure_assertion` are new; `surely_awaits` replaces `awaits`; `import type a,` is refused; members with `declare` are ambient; `needs_no_value` is true in files of
  declarations. the broken trees and the crash with many patterns in a row, constructors, comments at assertions, `await` in .ts files, bodies in .d.ts. Possible cost:
  one call more per `{a, b}` pattern and one comparison of the kind per method name
* `ast/threaded/src/expressions.rs`: `await_` decides by what follows; `mark_end` sees the end of a statement without a semicolon; `mark_statement` knows regular
  expressions; `super.#a` is refused. comments with annotations, `await as b`. Cost only where such a comment, `await` or `super` stands
* `ast/threaded/src/typed.rs`: `#a in b` counts as an operand in front of `as`; new function `behind_export`, used by `namespace` and `declare`; the loop over type
  assertions in a row is gone. `#a in b as c+d`, `export namespace a{await c}`, `<a>/* @__PURE__ */<b>c()`
* `ast/threaded/src/statements.rs`: `export default abstract` looks at line breaks, `export global{}`, a comment between `export` and `default` is seen, the name in
  `catch (a)` has to be allowed as a name. the programs of these findings. Cost: one comparison per `catch (a)` and one test per `export default`
* `ast/threaded/src/types.rs`: types keep the knowledge that the source type is undecided; the options of import types are checked with `are_options`; `out extends` is
  refused. `interface a{[await b]:c}` in .ts files, `a<import("b",)>(c)`
* `ast/threaded/src/declarations.rs`: enums keep the same knowledge; a comma may end an index signature of a class. as above
* `ast/threaded/src/functions.rs`: type parameters of functions only in TypeScript. `function a<b>(){}` is refused in JavaScript
* `ast/threaded/src/macros.rs`: `class_key!`: a private name behind a dot is no key. `class a{b.#c(){}}` is refused
* `ast/threaded/src/lists.rs`: `far_ahead` stops at the end of the program. no read behind the array of token kinds. Cost: one minimum per long look-ahead

## Checks

* **Final code (last change 17:43 UTC): build of ast-bench.** no warnings
* **Final code: --cases ast/cases.txt (773) and generator/cases.txt (1,187).** 0 not as they should be for descent, descent-leaves and threaded in both; automaton 51 in
  the first, as expected
* **Final code: my new cases (37) and 80 programs with 40 patterns in a row around the border of a stretch.** 0 not as they should be for all three. Before the changes 7
  of the 37 were wrong in descent and descent-leaves and 34 in threaded
* **Final code: --check on t/fetched/ts: 5,782 .ts, 1,248 .tsx, 6,301 .d.ts files, 7,794,568 tokens.** same tree for all files with all three, different 0, refused 0
* **Final code: --check on swarm/tsx/corpus: 4,510 JavaScript, 19 minified, 4,587 .ts, 1,258 .tsx, 3,056 .d.ts files, 8,480,617 tokens.** different 0; one .ts file
  refused by all three (known bug of the lexer with a `const` type parameter at the start of a line), one .d.ts file accepted that oxc_parser refuses
* **Final code: --check on t/fetched/js, corpus/js, corpus/min, corpus/small: 3,894 files and 60 minified files, 21,030,987 tokens.** same tree for all files with all
  three
* **Final code: --programs on fixtures (39,362 programs, 32,446 valid), types (81,972; 7,044), bodies (158,688; 55,492), operators (6,376; 5,637), words (25,110; 20,388)
  and a generated list for ts, tsx, dts (30,907; 29,153).** other trees only for 16 fixtures in all three, the known bug of the lexer with U+2028/2029 in comments; no
  crash; refusals of the known kinds
* **Final code: --fuzz 25 --seed 90311 on t/fetched/ts: 3,414,054 damaged pieces, 457,565 valid.** no other tree, no crash
* **Final code: my own lists of short programs, 17,758 programs, compared with oxc_parser and descent with threaded also where oxc_parser refuses.** other trees only from
  known bugs of the lexer; descent and threaded differ from each other only for `new<a/>.b()` and its relatives in JSX/TSX, which oxc_parser refuses. Six very deep
  programs overflowed the 8 MB stack of the test process; I did not find out whether in oxc_parser or in the comparison
* **Final code: assertion build (feature checks, stretches of 128 tokens), 7,640 short programs shifted by 0 to 420 tokens, 270,344 programs.** no assertion failed; 6
  programs of known kinds refused by one design
* **State before the last change (which only concerns declarations without a value in .d.ts): 407,192 programs from exchanged subtrees of real files (243,934 valid) and
  22,428 changed real files (16,350 valid).** no new difference; earlier rounds of the same tests on earlier states: about 9.1 million programs from exchanged subtrees
* **State before the last change: all pairs of attempts inside of attempts (109,200 programs).** 63 programs differ or are refused, all because of the two bugs of the
  lexer with `>>` and `<<`
* **State before the last change: AddressSanitizer (feature plain) on short programs, fixtures in new positions (29,366 programs) and 10,164 changed files.** found the
  read behind the array of kinds; clean after the repair as far as it was run
* **State before the last change: nesting with 3, 500 and 3,000 levels (930 runs), and programs with one construct repeated 300,000 times (384 runs).** no crash, no other
  tree; refusals because of the 5 MB limit of the stack, see findings
* **final.patch applied to a copy of the base.** applies and gives exactly my copy

## Numbers

* **.ts files (3,260 files, 2,507,578 tokens), parser alone, before and after the repairs.** threaded 38.43 -> 38.01 cycles per token; descent 40.06 -> 40.43
  (`r3-types/before-after`)
* **.tsx files (1,248 files, 832,038 tokens), before and after.** threaded 37.02 -> 36.65 cycles per token; descent 37.42 -> 37.61  (`r3-types/before-after`)
* **.d.ts files (6,299 files, 2,273,540 tokens), before and after.** threaded 41.72 -> 42.25 cycles per token; descent 36.68 -> 35.29  (`r3-types/before-after`)
* **JavaScript (2,857 files, 2,528,506 tokens), before and after.** threaded 33.38 -> 33.04 cycles per token; descent 37.52 -> 37.27  (`r3-types/before-after-js`)
* **minified JavaScript (38 files, 1,898,126 tokens), before and after.** threaded 31.36 -> 31.26 cycles per token; descent 33.51 -> 33.85  (`r3-types/before-after-js`)
* **State of the machine in both runs.** accepted; memory 1.22 times slower than at its best, so only the ratios within a run count. One run each: differences of a few
  percent are not a result  (`r3-types/before-after and r3-types/before-after-js`)
* **Peak memory for 3,000 nested arrow functions in default values (21 KB).** threaded 399 MB, descent 17 MB  (`none: memory of the process seen by my test tool, not a
  perf run`)

## What was tried

* Damaged pieces of real files (--fuzz): about 9.5 million pieces on the last two states gave nothing except one known bug of the lexer (`R!>>(`). More of this finds
  little.
* Real files changed in white space, line breaks, comments, names and parentheses: more than 200,000 changed files over all rounds gave no finding of their own that the
  short programs had not shown.
* All pairs of attempts inside of attempts, 109,200 programs: only bugs of the lexer. What an attempt leaves behind when it fails seems to be taken back properly.
* What found the most: reading both parsers next to oxc_parser (most findings), programs shifted token by token over the border of a stretch (the rows of patterns,
  comments without a semicolon), subtrees of real files exchanged by kind (comments at assertions, import types between angles), and cut-off programs with
  AddressSanitizer (the read behind the array).
* A first run with programs at the border of a stretch tested nearly nothing because of a wrong setting (about 2,400 programs); it was repeated with 82,619 programs.
* My test tool was built without the processor options of the benchmark until 17:08; all lists were repeated with the right options.

## What is missing

* The two open weaknesses of threaded with deep nesting (memory with nested default values, time with `x=a<b<b..`) are not repaired.
* Not repeated after the very last change, which only lets declarations stand without a value in .d.ts files: AddressSanitizer, exchanged subtrees, changed files,
  attempts inside of attempts, nesting and long programs.
* The list with all beginnings and ends of programs with attempts (21,922 programs) came only about half way on the final code because of the time limit; it was complete
  on the state before the repair of the look-ahead.
* I did not run 40,000 levels of nesting for all constructs: 3,000 for all, up to 300,000 repetitions for the long ones.
* The timings are one run for each language with slow memory; a cost below a few percent cannot be excluded.
* The TypeScript compiler was not run. What is valid TypeScript is my reading of the grammar and what oxc_parser accepts.
* The folders kept aside were not looked at.

## Advice

Take the patch: it repairs wrong trees in valid programs, one of them (rows of patterns) in plain JavaScript. It touches 13 files, so merge it by hand where others
changed the same functions (`object_pattern`, `method_kind`, `mark_end`, `far_ahead`) and repeat the checks after merging. Put cases.new into cases.txt and the four new
bugs into lexer-bugs.txt. In the write-up, do not say that the parsers give the tree of oxc_parser for everything it accepts. Say that no other tree is known in the
tested files and programs besides those caused by listed bugs of the lexer, and name the limit of 5 MB of stack, the known refusals and the two open weaknesses of
threaded. For the slow `x=a<b<b<b..` a possible repair is to remember a failure for every `<` that was open when an attempt at type arguments failed, not only for the
first one; that would be on the path of failed attempts only, but I have not tried it. If there is another round, use new kinds of tests and not more of the old ones,
above all programs shifted over the border of a stretch and cut-off programs under AddressSanitizer.
