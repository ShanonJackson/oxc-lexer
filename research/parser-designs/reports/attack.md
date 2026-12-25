# attack: breaking v5

State: work in progress, last change 2026-12-25 18:50 UTC. New since 18:15: **35** (wrong tree in ordinary declaration files, also in lab7 0c40ac9), 36 to 40.
Copies: `base/` is lab-ts a56e6dd untouched, `lab/` the same with my repairs, `fixes.patch` the difference. Every bug was confirmed on `base/` unless it says otherwise.
"rdt" is the strict recursive descent; v5's fallback is the same source (`rdtm`), so its bugs are v5's bugs too. Numbers are those of `cases/known.tsv`;
`known.sh <verdict binary>` shows all of them.

## Memory

27. **v5 reads outside of its input and crashes on a valid program** (TS, 64 tokens): 29 times `;`, then `a<b.c.c.c.c.c.c.c.c.c.c.c.c.c.c.c.c` (`cases/oob/small.ts`).
    `scan.rs` `lists()`, line 736: `let fits = sure | (follow == 1) | (follow == 2) & breaks(t, j)`. The `&` does not stop `breaks` from being called when there is no stop within
    64 tokens; then `j` is `next + 64` or lies in the sentinels, up to 64 tokens behind the end, `spans[j]` is outside of the buffer, and `src[spans[j].end]` a read
    anywhere within 4 GB. AddressSanitizer reports it as soon as the spans lie in a box of their own. Without it: parse a file whose tokens lie far apart
    (220 MB of blanks between 110 `;`), then this one with the same token buffer: segmentation fault, every time (`after ts big.ts small.ts`).
    With small sources the read mostly stays inside mapped memory, so no fuzzer without AddressSanitizer sees it, and the result is not used: no wrong tree follows.
    Fix: `breaks(t, if short { j } else { i })`. `lab7/src/scan.rs` line 763 has the same expression.
3. **rdt crashes (segmentation fault: follows links that were never written)**, 11 tokens: TSX `e <{[a in{[([])=>`; 25 tokens: `cases/crash1.ts`. The link is whatever
   an earlier file left there, so results can depend on earlier files as well. Causes: (a) as in 2; (b) `async_expr` tries the arguments
   as parameters after an error inside them, and `default` / `computed_key` take the end from a link nobody wrote.
   Fix: (a) restore `known` and `covers` in `try_targs`; (b) write 0 before reading the inside, read again if it is still 0.

27b. `Auto::set(9, 0)`, or the environment variable `STREAMS=9` that `Auto::default` reads: tokens stay unread, valid files are refused; from about the tenth stream on the stack of a stream
    lies in the table of the automaton. A safe function, nothing checks the number. Fix: `.min(STREAMS)`.
27c. `Auto::parse` is safe and checks the length of `out.role`, but not of `out.link`; `rdt::patch`, a safe `pub fn` without any check, writes links unchecked. With an `Out` whose `link` is
    empty `[a]=b` writes out of bounds (shown: `LINK=0 mem -f js cases/oob/pattern.js`). No caller in the lab does that. Fix: `out.link.len() >= t.n + 8` in both asserts.

With 27 and 3 repaired, 402,065 texts (134.8 M tokens; half of them damaged, about a sixth refused by the lexer, a tenth nested 3 to 1000 deep, half filled up to a multiple of 8, 32, 64 or 1024
tokens) ran clean under `mem`: AddressSanitizer, every input in a box of its exact size, random bytes in every lane and list beforehand, everything poisoned that a file of n tokens may not touch.

## Wrong trees in valid programs (smallest input, effect, cause, fix)

"v5 alone": without the fallback, or before it. Since v5 accepts, the fallback never runs, so v5 with its fallback is wrong as well.

35. **v5 alone and with its fallback, ordinary code** (TS, .d.ts): `declare module "m" { import x, { a } from "m" }`, also `import x, * as b from "m"`: the comma ends at the end of the import
    instead of right behind itself (12 instead of 7). Neither of the corpora has a default import with a second clause inside of `declare module`. Also in lab7 0c40ac9.
    Cause: `full_link` (lean.rs:168) asks for `self.frame(i) == 0`. Fix: leave that condition out; `STAR` stands only in imports and exports, the star of a method has a role of its own.
1. **v5 with its fallback.** `x?(y):{b:c<newline>?d:e}` or `a<{b:c<newline>?d:e}` (TS), if anything in the same file makes v5 fall back:
   the `:` ends at the line break (6 instead of 10). Whole program: `a<{b:c\n?d:e}\na<b>\n<c>d`.
   Cause: `rdtm` marks "a statement ends here without `;`" while it tries `(y): Type =>` or `a<Type>`; the attempt fails, the marks stay.
   Fix: take the marks back when an attempt is given up (`give_up` in my patch).
2. **rdt** (v5 alone is right, v5 with fallback wrong if it falls back): `a<{[b in{[([c])=>d]:e}]:f}` (TS): MAPKEY, TREF ... of the failed attempt
   stay where COMPUTED, REF belong. Cause: `try_targs` does not restore `known` ("read up to here"), so the second reading skips the key.
4. **v5 alone** (TS): `let a:-1[]`: `-` ends at 7 instead of 5; the fallback too. Cause: UNARY's bound is 13, `[]` of a type has level 15.
   Fix: TINDEX at level 14, bound 14 for the sign of a type (`UNARY` with CHECK), and the span from the link in `fall_back`.
5. **v5 alone** (TS): `a=class implements b,c{}`: everything in front of the class (ASSIGN, ARROW, SEP, BIN, ...) ends at the comma
   of the `implements` list; the fallback too. Cause: that comma has level 2. Fix: a role of its own for it, with a level that ends nothing outside. Not in my patch.
6. **v5 alone** (TS): `type a=b extends c|infer d extends e|f?g:h`: `|`, `&`, `keyof`, `readonly` and an outer `extends` in front of
   `infer X extends <union or intersection>` end inside of the constraint; the fallback too. Cause: the constraint is no bracket, its operators have the same levels.
   Fix: treat the constraint like the type behind `as`, as a bracket that no token closes. Not in my patch.
7. **v5 alone** (TS): `[<a extends()=>[b,b,b,b,b,b]?c:d>e]=f`: `=>` ends at the end of the conditional type instead of the `?`.
   Cause: `patch` reads a pattern again by recursive descent, which writes TARROW, not TARROW_X; ends more than 12 tokens away are then
   looked for with the wrong bound. Same for TNEW, TLEAD, TIS, TASSERTS, TCOND_C, TCONSTRAINT. Fix: keep the `_X` across `patch` (looks.rs `target`).
8. **v5 alone** (TS): `a?. delete<b>-c` with a gap behind `?.` and any keyword that is no operand: type arguments instead of two comparisons.
   Cause: scan.rs `lists()` (twice) and `angles::at` exclude only `Dot`. Fix: also `OptionalChain`.
9. **v5 alone** (TS): ``a<((b=c)=>d)>`e` ``, `a<(({b=1})=>c)>(d)`: comparisons instead of type arguments (rdt, TypeScript and oxc: type arguments).
   A default value in a function type is only a semantic error. Cause: `angles::list` gives up at `=`. Fix: refuse there instead of deciding for a comparison (`UNSURE`).
17. **v5 alone** (TS): `using<b>-c`: type arguments instead of two comparisons. Cause: `angles::operand` ends its range at KwUnknown, `KwUsing` (206) lies just behind.
18. **v5 alone** (TS): ``a<{[-b]:c}>`d` ``, `a<{[b=c]:d}>(e)`, TSX ``a<{[<b c={d}></b>]:e}>`f` ``: comparisons instead of type arguments.
    Cause: the rules "a sign or `=` is no type" are applied inside of a computed member name, which is an expression. Fix: count the brackets of computed names.
19. **v5 alone** (TS): `let a:b<{[c<d>-1]:f}>`, `<a extends{[b<c>+1]}>()=>f`: type arguments instead of two comparisons (the other way round than 18).
    Cause: `<` inside of a computed name is taken for a list without asking what follows it (`angles::list`, `scan::nested`). Fix: apply `follower` there.
20. **v5 alone** (TS): ``a<[(b:{throw})=>c]>`d` ``: comparisons instead of type arguments. Cause: `list` wants `:`, `?`, `(` or `<` behind a member that is named like a statement keyword.
21. **v5 alone** (TS): `global<newline>{}` where the scan is not sure that a statement starts: `a. default<newline>global<newline>{}`, `switch(a){case a:global<newline>{}}`
    (oxc accepts both), `for(;;)global<newline>{}`, `if(a)global<newline>{}`: a name and a block instead of a declaration. Fix: refuse (BAD) there.
31. **v5 alone** (TS): `if(a)interface as{}`, `if(a);else interface as{}`, `for(;;)namespace as{}`, `while(a)module as{}`, `with(a)...`: a cast `interface as {}` instead of a declaration
    (rdt and TypeScript's parser: a declaration; oxc refuses, as the place is not allowed). Cause: `start()` in `ts_word` does not know `)`, `else`. Fix: BAD if `as` or `satisfies` follows there.
28. **v5 alone** (TS, oxc and TypeScript accept): `class x{in<newline>out<newline>from}`, `class x{const<newline>out<newline>from}`: `out` as a modifier of `from` instead of a field.
    Cause: `out` counts as the modifier of a type parameter behind any `in` or `const`. Fix: step back over `in`/`const`, there has to be a `<` or `,`.
    `class x{@y in<newline>out<newline>a}` is wrong in lab7 0c40ac9 still.
33. **v5 alone** (TS, oxc and TypeScript accept): `class x{const<newline>enum:a}`: MOD instead of KEY; it is a field `const` and a field `enum`. Also in lab7 0c40ac9.
    Cause: `const` in front of `enum` gets the class of `declare` wherever it stands (`classify_ts`). Fix: refuse if a line ends between them.
34. **rdt and v5** (TSX; oxc and TypeScript agree on something else): `x<y><newline><a></a>`, `new a<b><newline><c></c>`, `a.b<c><newline><d></d>`: type arguments and an element as the next statement
    instead of the comparisons `x < y > <a></a>`. TypeScript never takes a list in front of `<` for type arguments, a line break or not. Also in lab7 0c40ac9.
    Cause: `follows_targs` has `JsxLt` among the tokens that a line break makes a new statement. Fix: `JsxLt` next to `Lt` there, and `| JX:ERROR` next to `| LTN:ERROR` in the grammar.
29. **v5 with its fallback** (TS, oxc accepts, TypeScript 6 does not know it): `declare module's'with{}`, `declare module's'with{a:'b'}{}`: the declaration ends at `with` (3 instead of 6).
    v5 alone refuses. Cause: `Ast::stmt_end` (lean.rs) does not step over the attributes. Fix: `if role(j) == WITH { j = link(j + 1) + 1 }`.
24. **rdt** (v5 alone and oxc are right): `async(a=[class<a,>{}.a=a]=a)=>a`: ASSIGN instead of DEFAULT. Not repaired. rdt and v5 agree but oxc differs on
    `async(a=[@a class{}.a=a]=a)=>a` and `async(a=[@a class{}[a],...a]=a)=>a` (literals instead of patterns). Probably an error that `async_expr` swallows.
25. **rdt and v5 agree, TypeScript and oxc differ**: `class a{static<newline>@b c(){}}` (a field `static`, then a decorated method; rdt: a modifier); `await` and `yield` as names in the values of
    an enum and in a namespace (`enum a{b=await(c)}`, `namespace x{await<newline>a}`, `function*a(){enum b{c=yield}}`); `a satisfies()=>asserts b|c` (the union belongs into the function type).
26. **v5 alone**, only in a program TypeScript and oxc refuse (`using` without a value): `declare<newline>using as<newline>{}`: v5 REF, rdt VAR.
10. (fixed by the lead in a56e6dd) wrong links from depth 128 on.
11. Refusal at depth > 200, also with the fallback; rdt accepts. The lead documents it as a limit; it contradicts "accepts exactly what rdt accepts".

## Batches (several files on one tape, as `project BATCH=` measures them)

32. **v5 alone: wrong trees** (TS): in every file but the first of a batch the start of the file is no place where a statement starts: files `a` and `interface as{}` (also `namespace as{}`,
    `module satisfies{}`): a cast instead of a declaration. Refused, though each file is accepted alone: a file that starts with `using a`, `type as=b` or `global{}`.
    Cause: `start()` in `ts_word` asks for token 0 or a `;` in front; in front of a later file stands an `Eof` that ends where the file starts, so there is no line break either.
    Fix: `Eof` next to `Semi` there. (The other way round `async*a` is refused as a file and accepted in a batch: `word` sees a `;` in front of token 0 and takes `async` for a modifier.)
    `project` only checks that batches are accepted. JavaScript: nothing found in 140,000 batches. lab7 0c40ac9 builds no wrong trees there, but refuses the same three.

## Verdicts that differ

12. v5 accepts, rdt and TypeScript refuse: `type a=b extends()=>infer c extends d?e:f`; `let a:()=>keyof is`; `type x=()=>infer is`; `using<{[a in|b]}extends c?d:e>-f`;
    `class a{b=c<newline>[bigint:d]}`; `function f(override this){}` (and the other modifiers); `let x:abstract<newline>new y`; `for(;;)type as a`; `for(;;)using as 1`; `export as module a`.
13. rdt refuses, v5, oxc and TypeScript accept (so v5 with fallback is fine unless it falls back):
    - targets that are a member of a function or class: `[class<a,>{}.b]=c`, `[function<a=a>(){}.b]=c`, `[...async function<a,>(){}.b]=c`, `[class implements a,b{}.c]=d`:
      `element_end` stops at the `,` and `=` of type parameters and behind `implements`. `[function(a=function(){}){}.b]=c` (v5 alone refuses as well): `function_start`.
    - `class a{set b(@c d){}}` (decorator on the parameter of a setter); `class a{@b.#c d}` (private name in a decorator).
    - `a?import((b):c=>d):e`, `a?import(async(b:c)=>d):e`: `import_args` keeps the flag TERN.
36. rdt and v5 refuse, oxc and TypeScript accept: `if(a as number<b){}`: a comparison behind a cast to a type that is a keyword (`any`, `unknown`, `string`, `number`, `bigint`,
    `symbol`, `boolean`, `undefined`, `never`, `object`, `void`), also at the end of a longer type (`as a|any<b`). Those take no type arguments. `x as string<a>-b` builds another tree than TypeScript and oxc. Right in lab7 0c40ac9.
37. rdt and v5 refuse, oxc and TypeScript (its checker too) accept: casts in assignment patterns: `[a as b]=c`, `[...a as b]=c`, `({a:b as c}=d)`, `({...a as b}=c)`, `[a satisfies b]=c`,
    `for([a as b]of c);`. `[a!]=b` and `[<a>b]=c` are accepted. Also in lab7 0c40ac9.
38. rdt and v5 refuse, oxc and TypeScript accept: a pattern without a value in a declaration without values: `declare let {a}`, `export declare const [a]`; with a type (`declare var [a]:b[]`)
    rdt accepts and only v5 alone refuses. Also in lab7 0c40ac9.
39. rdt and v5 refuse, oxc and TypeScript accept: an arrow function whose return type is a literal in parentheses: `():({a:string;b:number})=>y`, `():([a|b])=>y`, `x?():({a:string;b:c})=>y:z`.
    `({` .. `})=>` is a function type only if what is inside is a pattern. Right in lab7 0c40ac9.
40. rdt and v5 refuse, oxc and TypeScript accept: `export default interface<newline>a{}` (a line may end behind `interface` there); `export default interface<newline>a<newline>{}` is read as three statements
    instead of one, a wrong tree in both. Also in lab7 0c40ac9.
30. rdt and v5 refuse, oxc and TypeScript accept: `function f(x):asserts x<newline>is T`: behind `asserts x` a line may end in front of `is` (only the plain `x is T` forbids it).
14. Both refuse, oxc accepts: `import.defer(a)`, `import source a from 'm'`, `import defer * as a from 'm'`; in JavaScript `using`, `accessor`, `export@a class b{}`,
    decorators with private names; decorated class expressions behind `new`, `++`, `--`, `=` and in patterns.

## Lexer (oxc_lexer without a parser)

15. Valid programs refused or read wrongly:
    - JS (V8 accepts them): `({a=(a)**b<newline>/c}=d)`, `export default a?function(){}/a/.5:a`; also `for({a=(a)**a<newline>/a}in a)a`, `a!=function(){a,{a=a()*a<newline>/a}=a}`,
      `export default[class{}/a]`, `export default{a:class{}/a}/ a`: a `/` that divides is taken for the start of a regular expression.
    - TS: `[{a=<a>/(?<n>a)\k<n>/u}=a]`, `[{a=<a>/=/}=a]`, `a<1E-3>/a`, `var a:(a:(a=a--/a)=>a)=>a`, `let x:abstract<newline>/r/g`, `let<newline>null<newline>/r/g`,
      ``function f()<newline>`t`<newline>/ {}``.
    - TS: `>>` split although it shifts: `let a:b<{[c<d<e>>f]:g}>`, `(a:(a=a<<a>>a)=>a)=>a`; `>=` not split behind a gap: `type x<in a >=y`.
    - TSX: an escape in a type parameter: `interface a{<a\u{62}>()}`, `(a:<a\u0061b>()=>a)=>a`.

## Differences without meaning

16. "Same lanes" for automaton and fallback does not hold: spans at PREFIX, META, IMPORT_CALL; TLEAD/TLEAD_X, TARROW/TARROW_X, TCONSTRAINT/_X, TNEW/_X in patterns; the fallback never writes
    the class lane, which keeps what the scan left there. The trees are equal.

## Checks run

| check | result |
|---|---|
| `cmp` on `cases/depth` (702 nested programs), before a56e6dd | 206 wrong trees, 184 refusals |
| `cmp` on `cases/kw` (4,524 keywords as names in front of `<`) | no wrong tree |
| `files` on the TS corpus (8,901 files, 5.8 M tokens), three-way, 5 stream counts, fallback lanes | no difference |
| `files` on the JS corpus (3,954 files, 21.0 M tokens) | no difference |
| `gram` js,jsm: 4.35 M programs, 160 M tokens | no wrong tree, no stream difference |
| `gram` ts, tsx, dts (all series together): 26.1 M programs, 1,080 M tokens | bugs 1 to 9, 17 to 21, 24; no stream difference |
| `window` all pairs of 98 (JS) / 128 (TS) words in 66 / 128 contexts, all line breaks: jsm, jss, tsm, tss, dtsm, tsxm (80 M programs) | 26, 12; JavaScript: nothing at all |
| `window` all triples: jsm (72 M programs) | nothing; v5 never accepts what rdt refuses, V8 nothing that rdt refuses |
| `window` all triples: tsm (268 M programs) | 28, 29, 30, more of 12 |
| `place`: small programs shifted by 0 to 70 tokens, around multiples of 32 and 1024, at the end of the file, 1 to 8 streams, all lanes: 290,592 places, 219 M tokens | nothing |
| `window` RANDOM: random sequences of 2 to 6 words, tsm and tsxm, on lab7 (running) | 33, 34, 28 with a decorator |
| `batch` ts,tsm / js,jsm: batches of 2 to 6 generated files against the same files alone: 271,404 / 140,648 batches, 31.8 / 14.8 M tokens | 32; JavaScript: nothing |
| `mem`: see "Memory" | 27 |
