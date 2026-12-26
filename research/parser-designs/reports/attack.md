# attack: breaking v5

State: final, 2026-12-25 22:42 UTC.
**Short**: v5 without its fallback builds wrong trees for valid TypeScript, among it ordinary code (35), and so with the fallback too. For JavaScript and JSX no wrong tree was found. One read outside of its input (27) can
crash it on a valid program, statements nested without braces overflow its stack (52), and some valid files make it slow without a limit (51).
Copies: `base/` is lab-ts a56e6dd untouched, `lab/` the same with my repairs, `fixes.patch` the difference. Every bug was confirmed on `base/` unless it says otherwise.
"rdt" is the strict recursive descent; v5's fallback is the same source (`rdtm`), so its bugs are v5's bugs too. Numbers are those of `cases/known.tsv`;
`known.sh <verdict binary>` shows all of them.
`fixes.patch` repairs 1 to 4, 7 to 9, 13 in part, 17 to 21 (20 without the line breaks U+2028 and U+2029), 27, 28, 29 with 43, 30 to 35, 41 and 49, and was tested as the table below says. Not repaired there: 5, 6, 47 (wrong trees
of valid programs, they need a change of the grammar), 24 to 26, 27b, 27c, 36 to 40, 42, 44 to 46, 48, 50 to 52, most of 12, the lexer.

## What is still wrong in lab7

My last runs were made on lab7's working copy of 22:16 UTC: 9d3184b with the changes in `lean.rs`, `looks.rs` and `scan.rs` that went into 14edcc1. No wrong tree was found there. 14edcc1 itself I have not run; the lead runs the whole suite on it.

- **Accepted by the engine, refused by `rdt`, its fallback and oxc** (invalid programs, 53): `class a{@a<b>[c:d]}` and `type a=()=>asserts b<newline>is:c`. Both are
  in 14edcc1 too, as far as I can see without running it: its rule `Decorator` is word for word the one of my copy, in which `states` found the first, and nothing in it touches `asserts`.
- Valid programs refused by engine and fallback: those of the lexer (15), and eight or more constraints of `infer` in each other (L2), a limit like the depth of 200.
- In 25 engine and `rdt` still agree against oxc in three programs.
- `rdt` itself overflows the stack at 200,000 `if(a)` or `for(;;)` without braces; the engine no longer does (52). 51: nested `else` and labels are now refused early (and go to the recursive descent), `case` is linear; the other
  families of 51 were not measured again.

Everything else in `cases/known.tsv` has the right tree or is refused by the engine and read right by the fallback. Two wrong trees were found in 2233e41 and are gone in 9d3184b (308 + 11 programs around them):
- **L2** (engine and fallback): `a as infer b extends infer c extends .. infer h extends m;n`: the last `extends` ended one token too late. The check against it looked at two tokens whose depth never changes.
- **L3** (`rdt` and the fallback, not the engine; came with the list of failed attempts in 1abd8b3): `async<b,c,d,e,f,g,h,i>(n)`, eight or more names: comparisons instead of a call with type arguments, since the attempt at a generic arrow
  function and the one at type arguments begin at the same `<` and shared an entry.

After a change of the grammar `bin/order` has to run again: the grammar has more states (6,168 at 9d3184b) than the table has rows (3,855), and `order.txt`, which says which of them get one, counts only if the number of states is the same, and without it other rare programs
have no row and go to the fallback (seen in my copy: 6 and 47 refused, 43 accepted, all trees right).

## Memory

27. **v5 reads outside of its input and crashes on a valid program** (TS, 64 tokens): 29 times `;`, then `a<b.c.c.c.c.c.c.c.c.c.c.c.c.c.c.c.c` (`cases/oob/small.ts`).
    `scan.rs` `lists()`, line 736: `let fits = sure | (follow == 1) | (follow == 2) & breaks(t, j)`. The `&` does not stop `breaks` from being called when there is no stop within
    64 tokens; then `j` is `next + 64` or lies in the sentinels, up to 64 tokens behind the end, `spans[j]` is outside of the buffer, and `src[spans[j].end]` a read
    anywhere within 4 GB. AddressSanitizer reports it as soon as the spans lie in a box of their own. Without it: parse a file whose tokens lie far apart
    (220 MB of blanks between 110 `;`), then this one with the same token buffer: segmentation fault, every time (`after ts big.ts small.ts`).
    With small sources the read mostly stays inside mapped memory, so no fuzzer without AddressSanitizer sees it, and the result is not used: no wrong tree follows.
    Fix: `breaks(t, if short { j } else { i })`. lab7 had the same expression; in 2233e41 it is written so that this cannot happen (scan.rs:781, read, not run under AddressSanitizer by me).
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

### What the unsafe code assumes (all of `src/{auto,scan,simd,read,spans,looks,angles,cascade,rdt,rdt_types,tape,kernels}.rs` read)

Sizes: one arena of about 75 MB per `Auto`: 64 bytes in front (FRONT), 256 behind (BACK), lanes C, D, R (two bytes per token), KEYS, SPAN, CD one STRIDE (2^23 + 2368) apart, the table of the
automaton at 4096, a stack of 448 bytes for each of 8 streams. Token n is the end of file. "Who" is what makes it true; "-" means nothing does.

| access | assumes | who |
|---|---|---|
| `Auto::parse`, `fall_back`: kinds, spans, role | kinds and spans >= n + 8, role >= n + 64, n < 2^23 | assert (a panic, not a refusal, for longer files) |
| the same: links | link >= n + 8 | **-** (27c); `src`: every span ends inside of it: the lexer |
| `padded_kinds` | 64 entries in front, n + 192 behind | assert |
| `rdt::parse` | role, link, kinds >= n + 8: assert; spans, src: **-**; `rdt::patch`: everything **-**, though it is a safe `pub fn` | |
| rdt: `k!`, `set!`, `link!`, `linked`, `nl`, `is_word`, `is_text` | positions <= n, at most 7 tokens of lookahead; **links that are read have been written** | broken by 3 |
| `breaks(t, j)` | j + 1 inside of `spans`, `spans[j].end` inside of `src` | the caller; broken by 27 |
| `breaks_slow` | the text is UTF-8 (reads two bytes behind a 0xE2) | the lexer's padding would do as well |
| `scan.run` | C and D writable to the end of the last block of 32; `stop` has n / 32 + 8 words with sentinels at n / 32 + 1 to 4; `lists()` reads 64 bits of it from (i + 1) / 32 | `reserve`, `close` |
| `scan::nested`, `raise` | 64 levels of `<`; writes 8 or 32 bytes at a time | checked, refuses above |
| `step` | class < 128; depth of the token before (-1 is written by `close`); stack of 448 bytes: depth <= 200 | the scan refuses above 200 |
| `run`, `resolve` | at most 8 streams; arrays of 256 by depth; `opener_from`, `opener`, `behind`, `walk` read 32 or 33 bytes in front of a token and stop only at a depth of 0 behind n | **-** for the streams (27b); `close` writes the zeros |
| `marks` | 160 bytes of R behind n + 1; kinds, R and role in blocks of 64 up to exactly n + 64; `special` has 128 entries | `close`, assert, `machine` |
| `ends`, `spans.rs` | 32 zero bytes behind R; R, D and KEYS up to 63 tokens behind n; D up to i + 42 | BACK |
| `Far::fill`, `flatten`, `flatten_sparse` | lists n + 64, bits n / 64 + 2; writes up to 64 entries more than it finds | `reserve` |
| `Ast::accessor`, `one`, `opener` | end only at the zero depths behind n | `close`, `fall_back` |
| `looks::before` | 33 bytes in front in the depth lane, 32 in class and key lane; `class(i + 2)`, `role(i - 1)` | FRONT; the patterns begin behind token 0 |
| `Auto::fall_back` | 256 entries behind n in D and SPAN; `asks` has 202 entries by depth | BACK; checked, refuses at 200 |

How much of this room is needed (`room.sh`, bisection with AddressSanitizer in steps of 8 bytes): in front 40 of the 64 bytes, 32 are too few (looks.rs:204 reads 33 in front). For the lanes only single tries were made: 160 bytes behind
the class lane are too few (`close`, scan.rs:833), 192 behind the depth lane too (the fallback clears 256), so BACK = 256 must not become smaller. The bisection for the other lanes was not run (`q/held/40-room.job`).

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
   A consequence for the verdict: the check for `??` next to `&&` or `||` uses those ends, so `[]??new class implements a,b{}&&c` is accepted, which rdt, oxc and TypeScript refuse.
6. **v5 alone** (TS): `type a=b extends c|infer d extends e|f?g:h`: `|`, `&`, `keyof`, `readonly` and an outer `extends` in front of
   `infer X extends <union or intersection>` end inside of the constraint; the fallback too. Cause: the constraint is no bracket, its operators have the same levels.
   Fix: treat the constraint like the type behind `as`, as a bracket that no token closes. Not in my patch.
47. **v5 alone, and the fallback** (TS): the same constraint the other way round: `type x=y extends[infer a extends()=>b extends c?d:e]?f:g`: if the constraint is a function type whose result is
   conditional, `extends` in front of it (TCONSTRAINT) ends at the inner `extends` (13) instead of the end of the conditional type (19). oxc and TypeScript agree with rdt.
   Cause: `infer a extends b extends c?d:e` has to end there, and one level cannot do both. Fix: the bracket of 6 (lab7 has one, class BOUND). Found by `states`. Not in my patch.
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
    Fix: also `}`, `;`, `,` and a line break, all four kinds of them: `angles::newline` does not know U+2028 and U+2029 (``a<[(b:{if<U+2028>c:d})=>e]>`f` ``). Right in lab7.
21. **v5 alone** (TS): `global<newline>{}` where the scan is not sure that a statement starts: `a. default<newline>global<newline>{}`, `switch(a){case a:global<newline>{}}`
    (oxc accepts both), `for(;;)global<newline>{}`, `if(a)global<newline>{}`: a name and a block instead of a declaration. Fix: refuse (BAD) there.
31. **v5 alone** (TS): **`do{}while(a)interface as{}`**, also `namespace as{}`, `module satisfies{}` there (rdt, oxc and TypeScript: a declaration behind the end of `do .. while`); `if(a)interface as{}`, `if(a);else interface as{}`, `for(;;)namespace as{}`, `while(a)module as{}`, `with(a)...`: a cast `interface as {}` instead of a declaration
    (rdt and TypeScript's parser: a declaration; behind `if` and the loops oxc refuses, as the place is not allowed). Cause: `start()` in `ts_word` does not know `)`, `else`. Fix: BAD if `as` or `satisfies` follows there.
28. **v5 alone** (TS, oxc and TypeScript accept): `class x{in<newline>out<newline>from}`, `class x{const<newline>out<newline>from}`: `out` as a modifier of `from` instead of a field.
    Cause: `out` counts as the modifier of a type parameter behind any `in` or `const`. Fix: step back over `in`/`const`, there has to be a `<` or `,`.
    Still wrong in lab7 0c40ac9: `class x{@y in<newline>out<newline>a}`, `class x{a<newline>in<newline>out<newline>b}`, `class x{a;const<newline>out<newline>b}` (anything in front of the `in` or `const`).
33. **v5 alone** (TS, oxc and TypeScript accept): `class x{const<newline>enum:a}`: MOD instead of KEY; it is a field `const` and a field `enum`. Also in lab7 0c40ac9.
    Cause: `const` in front of `enum` gets the class of `declare` wherever it stands (`classify_ts`). Fix: refuse if a line ends between them.
34. **rdt and v5** (TSX; oxc and TypeScript agree on something else): `x<y><newline><a></a>`, `new a<b><newline><c></c>`, `a.b<c><newline><d></d>`: type arguments and an element as the next statement
    instead of the comparisons `x < y > <a></a>`. TypeScript never takes a list in front of `<` for type arguments, a line break or not. Also in lab7 0c40ac9.
    Cause: `follows_targs` has `JsxLt` among the tokens that a line break makes a new statement. Fix: `JsxLt` next to `Lt` there, and `| JX:ERROR` next to `| LTN:ERROR` in the grammar.
29. **v5 with its fallback** (TS, oxc accepts, TypeScript 6 does not know it): `declare module's'with{}`, `declare module's'with{a:'b'}{}`: the declaration ends at `with` (3 instead of 6).
    v5 alone refuses. Cause: `Ast::stmt_end` (lean.rs) does not step over the attributes. Fix: `if role(j) == WITH && role(j + 1) == ATTRS { j = link(j + 1) + 1 }`.
43. **Only with the repair of 29 as I first wrote it, without `ATTRS`; also in lab7 0c40ac9**: `export as namespace a<newline>with(a)b`, `declare module"m"<newline>with<newline>(a);`: the declaration
    swallows the statement `with` behind it (8 instead of 4). Fix: as above. In 73a9320 the engine is right and the fallback still wrong.
41. **v5 alone** (TS): `interface a{[a in b]:c}`: a mapped type instead of a computed name (MAPKEY, rdt and oxc COMPUTED). TypeScript parses it like rdt and complains later. Right in lab7 0c40ac9.
    Fix: `Mapped` only between the braces of a type, not in those of an interface (grammar.txt).
24. **rdt** (v5 alone and oxc are right): `async(a=[class<a,>{}.a=a]=a)=>a`: ASSIGN instead of DEFAULT. Not repaired. rdt and v5 agree but oxc differs on
    `async(a=[@a class{}.a=a]=a)=>a` and `async(a=[@a class{}[a],...a]=a)=>a` (literals instead of patterns). Probably an error that `async_expr` swallows.
25. **rdt and v5 agree, TypeScript and oxc differ**: `class a{static<newline>@b c(){}}` (a field `static`, then a decorated method; rdt: a modifier); `await` and `yield` as names in the values of
    an enum and in a namespace (`enum a{b=await(c)}`, `namespace x{await<newline>a}`, `function*a(){enum b{c=yield}}`); `a satisfies()=>asserts b|c` (the union belongs into the function type).
    Both also refuse `await` as a name in more places where oxc and TypeScript's parser accept it: `namespace a{await:a}`, `declare const await`, `declare function await()`, `declare class await{}`,
    `type a=(await)=>b`, `type a={[await]:b}`, `let a:(a,await)=>b`. Inside of a type `await` and `yield` are always names: `type a={[await(b)]:c}` is a call of `await` (rdt and v5: AWAIT),
    `function*f(){a as{[yield]:b}}` a name (rdt and v5: YIELD). Such names of members are errors for the checker anyway.
26. **v5 alone**, only in programs TypeScript and oxc refuse (`using` without a value): `declare<newline>using as<newline>{}`, `let declare<newline>using as<newline>[]`,
    `do{}while(a)using satisfies<newline>this`: v5 REF (a cast), rdt VAR. Right in lab7.
10. (fixed by the lead in a56e6dd) wrong links from depth 128 on.
11. Refusal at depth > 200, also with the fallback; rdt accepts. The lead documents it as a limit; it contradicts "accepts exactly what rdt accepts".

49. **fallback** (TS), only in programs that TypeScript and oxc refuse, rdt too lenient: `class x extends <a>-b{}`, `class x extends <a>~[]{}`, `class x extends <a>typeof b{}`: the sign ends two tokens
   too far (10 instead of 8). In lab7 still for `<a>~[]` and `<a> delete new set`.

## Time and depth of the fallback (rdt has the same)

44. **rdt, and so the fallback, needs 2^k time for k nested `cond ? ( .. ) : x`** (TS and TSX): `a?(a?(a?( .. ):c):c):c` with 28 levels does not end within 3 seconds, twice the time for each further level;
   v5 alone is linear. Cause: `paren()` (rdt.rs, "Read once more as what it was") tries `( expression ) : Type =>` whenever a `:` follows the closing parenthesis, and reads the whole parenthesis a second
   time if it was none, so every level doubles the work of the levels inside. TypeScript and oxc avoid the second reading, or remember that it failed. **Real code hardly notices** (counted from the trees by
   `twice`): 0.9 % of the tokens of the TSX corpus are read a second time, 0.05 % in `corpus/src`, 0.06 % in the 34,558 files of `npm/x`, never more than two levels deep, so the speed of the baseline is not
   distorted. It matters for hostile input.
   Fix: before trying parameters, see whether what follows the type behind the `:` is `=>` (the scan of a type is cheap), or keep a list of the places where it failed, as TypeScript does (`notParenthesizedArrow`).
   The same growth: `a?(a?b: .. ):c`, `a?(b):c=> ..`, `a?(b, .. ):d`, `a?((b)=> .. ):d`, `a?((b):c=> .. ):e`, `a?async( .. ):c`. And `a<{[a<{[ .. ]:c}>()]:c}>(d)` from about 20 levels on.
   v5 **with** its fallback is exponential on `a?(b,a?(b,a?(b,c):d):d):d`, a valid program that v5 alone refuses from 4 levels on.
45. **Stack overflow (the process ends with signal 11) instead of a refusal, in the fallback** (for v5 itself see 52): `parse_all` gives everything that `parse` refuses to the fallback, and `fall_back` runs the recursive `rdtm::parse_marking`
   before it looks at the depth. A file nested deeper than 200 is always refused, but only after the recursive descent went all the way down. With a stack of 8 MB the process dies between these depths
   (accepted / dies): `(` 57,440 / 59,488; `[` 43,105 / 45,153; `{` 102,493 / 106,589; `a(` 39,000 / 41,057; `` `${ `` 43,105 / 45,153; `x=class{b=` 36,119 / 37,756; `x={a:` 36,933 / 38,979; `<a>` as an element 126,460 / 131,140.
   A file of 60 kB of `[` is enough. The threads of a pool usually have 2 MB, there a quarter of it. rdt dies there as well, which a recursive parser may.
   Fix: `if` the scan found a depth above MAX_DEPTH, refuse without the fallback (the answer is certain).
   (Type arguments nested deeper than 64 are refused by all three, as the lexer no longer splits `>>` there.)
46. **A panic instead of a refusal** for files of 2^23 = 8,388,608 tokens or more (`assert!(t.n < MAX_TOKENS)`, auto.rs:742). A file of 8 MB of `;` does it.

## Time and stack of v5 itself

51. **Hostile input makes v5 slow without a limit.** Instructions per token (callgrind) for n, 2n, 4n pieces, all 139 families of `cost.sh`, repaired v5. The linear ones
    lie around 60, half of them between 34 and 90. All of these are valid programs:

    | program | tokens at 4n | n / 2n / 4n | cause |
    |---|---|---|---|
    | `if(a)if(a)..z;else b;else b;..` (no braces) | 1,122 | 5,436 / 20,949 / 82,384: **the whole is cubic** | looks.rs `second`: every `else` goes back over all `if` of its frame and calls `stmt_end` for each, which walks through everything inside |
    | `a1:a2:a3: .. ;` (labels) | 4,001 at 2n | 13,291 / 26,541 / not measured, too slow | scan.rs `colons`: from every `: name :` back, token by token, over all labels in front (99.6 % of the instructions) |
    | `do do .. z;while(a);while(a);..` | 962 | 334 / 595 / 1,123 | looks.rs `do_while`: `stmt_end` of everything inside, for every `do` |
    | `[a=1,a=1,..]=x` | 16,004 | 1,201 / 2,262 / 4,388 | not looked for |
    | `x=await a+await a+..`; `await await ..`; `yield a,yield a,..` | 12,003; 4,003; 12,011 | 323 / 572 / 1,072; 404 / 655 / 1,155; 288 / 428 / 709 | looks.rs `inside`: from every `await` back to the start of the function or file, 32 tokens at a time |
    | `switch(a){case b:case b:..}` | 12,006 | 210 / 365 / 677 | the same for every `case`, back to the `{` |
    | `[a as b,a as b,..]`; `import{type a as b,..}`; `constructor(private a:b,..)` | 16,005 to 20,009 | 360 / 551 / 925; 274 / 461 / 859; 205 / 360 / 673 | not looked for |

    lab7 had the same loops up to 9d3184b; 14edcc1 remembers the bracket around a token and stops after a limit of work. On the working copy of 22:16 UTC `cases with bodies` costs 172 / 172 / 171, labels and nested `else` are refused early.
    There only the growth counts: `build_for.sh` compiles without `-C target-cpu=x86-64-v3`, so that every AVX2 intrinsic becomes a call. That does not change what the parser computes, so the comparisons of trees made
    with these builds stand. `gen`, from which the numbers above come, is compiled right.
    Which function it is was measured only for the labels, and for `case` in lab7 (`enclosing`, half of the instructions); the other causes are read from the source.
    By these numbers 40 kB of nested `else` cost about 8 * 10^11 instructions and 1 MB of labels 6 * 10^11, a minute or more each (estimated; measured: 200,000 labels did not end within 20 s). For **real code only `case` can matter**: 1,000 cases with a short body each cost 193 instructions
    per token, 4,000 cost 690 (`cases with bodies`), so a large generated `switch` runs at a fraction of the usual speed.
    Slow but linear: `x=a<a<a<..` 8,291 instructions per token, `x=[a<b,a<b,..]` 6,434 (every `<` looks ahead as far as 64 levels go). Limited by the depth of 200: nested patterns with defaults `[a=[a=..]=b]=b` 20,358 at 160 levels,
    nested conditionals 2,210.
    Some families jump at the largest size (`typed arrows` 47 / 47 / 117, `interfaces` 43 / 43 / 74). That is the parser growing its lists for a file larger than all before, not the program: run alone, so that every size is
    the largest so far, `interfaces` costs 108 / 106 / 105 at 18,000 tokens and 103 / 102 / 102 at 72,000.
    Fix: for `else`, `case`, `await`, `yield` keep the innermost open `if`, `switch` body and function in a stack while `looks` goes through its list in order (`default` does that already with `switches`); for labels stop
    after some thousand tokens and refuse.
52. **v5 alone dies of a stack overflow on a valid program that `rdt` accepts** (the process ends, "fatal runtime error: stack overflow"): `do`, 100,000 times `if(a)`, `b;while(c)`, a file of 500 kB, with the 8 MB stack of the main
    thread; with 2 MB, as threads of a pool usually have, at 50,000 (20,000 pass). `rdt` accepts 100,000 and dies at 200,000; on 200,000 times `for(;;)` it dies and v5 does not. Seen in the build for x86-64-v3; the untouched
    version and lab7 2233e41, built without that flag, die at 200,000 and pass 100,000.
    Cause: `Nodes::stmt_end` (lean.rs) calls itself for every nested statement; `if`, `for`, `while`, `do` and labels without braces add no depth, so the limit of 200 does not apply.
    No memory is damaged, there is a guard page. Right in lab7 14edcc1 (tested on its working copy: 200,000 are accepted). Fix: a loop for `if`, `for`, `while`, `with`, `else` and labels, which only step on, or a limit for nested statements.

## Only in lab7 (v6; the state of 19:03 UTC, 0c40ac9 with uncommitted changes); v5 in lab-ts is right here

L1. (right in 2233e41) **Wrong tree, valid and not even strange** (TS): `a?(b):c=>d?(e):f=>g:h`: the first `?` takes the last `:` (rdt, oxc and TypeScript: `a ? (b) : (c => d ? ((e): f => g) : h)`).
    And three `?` with two `:` are accepted: `a?b?a?({b}):c=>d:c:d`, `a?(b:c)=>a?({b}):c=>d:d`.
    Cause: v5 raises the depth between a `?` and its `:` at once, so the search for an outer `?` does not see what is inside. lab7 only notes it in `delta`; `ask` and `behind_function`
    then find the `:` of the return type inside of an inner conditional (class RTO at depth d + 1) and take it for theirs. Fix: both have to jump from an inner `?` (QUES at depth d)
    to its `:` (COLC, already marked, since the questions are answered from the right). Found by `cross ts 2`; `cases/known.tsv` has them as L1.

L2. (wrong up to 2233e41, refused since 9d3184b) **v6 and its fallback: wrong link** (TS, valid, but nobody writes it): 9 constraints of `infer` in each other: `type a=b extends infer c extends infer d extends .. extends l?m:n`: the innermost
   `extends` ends behind the `?` (34 instead of 33). Cause: `ends` (engine.rs) compares four bits of the depth. Its comment only thinks of a depth that rises by 8 within the window, but nine brackets that
   no closer ends (BOUND) can end at one token, so that the depth falls by 9 there. Until 0c40ac9 the automaton refused two of them in each other, so that only the fallback was wrong; now both are.
   Fix: refuse, or call `steep`, where the depth falls by more than 7 at one token (a vector comparison next to `rise`), or let the grammar refuse a constraint in a constraint.

## Batches (several files on one tape, as `project BATCH=` measures them)

32. **v5 alone: wrong trees** (TS): in every file but the first of a batch the start of the file is no place where a statement starts: files `a` and `interface as{}` (also `namespace as{}`,
    `module satisfies{}`): a cast instead of a declaration. Refused, though each file is accepted alone: a file that starts with `using a`, `type as=b` or `global{}`.
    Refused as well: a file that starts with `keyof()` or, behind a line break, with `a?()=>b:c` or `a?(a):b` (these three in the repaired version, too; lab7 0c40ac9 refuses all six).
    Cause: `start()` in `ts_word` asks for token 0 or a `;` in front; in front of a later file stands an `Eof` that ends where the file starts, so there is no line break either.
    Fix: `Eof` next to `Semi` there. (The other way round `async*a` is refused as a file and accepted in a batch: `word` sees a `;` in front of token 0 and takes `async` for a modifier.)
    `project` only checks that batches are accepted. JavaScript: nothing found in 140,000 batches. lab7 0c40ac9 builds no wrong trees there, but refuses the same three.

## Verdicts that differ

12. v5 accepts, rdt and TypeScript refuse: `type a=b extends()=>infer c extends d?e:f`; `let a:()=>keyof is`; `type x=()=>infer is`; `using<{[a in|b]}extends c?d:e>-f`;
    `class a{b=c<newline>[bigint:d]}`; `function f(override this){}` (and the other modifiers); `let x:abstract<newline>new y`; `for(;;)type as a`; `for(;;)using as 1`; `export as module a`;
    `type x=declare new()=>a`; `x<[infer a extends b?]>y` (oxc accepts it inside of the `extends` of a conditional type, TypeScript reports 17019); `<in a>()=>b`; `class a{set b(@c ...d){}}`;
    `x<y><newline><a>()=>b`; `class x{const enum:a}`; `class x{a:abstract<newline>new()}`; `type x={y():infer is}`, `class x{a():readonly is}`; `for(x as y-as<a> of y)z`;
    `class a{constructor(private this){}}`; `class x{@a in<newline>out y}`; ``a?.b<c><newline>`d` ``; `function a(@b<c>{}){}`; `{declare import a=b}`, `declare import a=b.if`; `declare<newline>using satisfies{}`.
    With the fallback v5 accepts all of these, so "accepts exactly what rdt accepts" does not hold for TypeScript. In JavaScript the only exception is the class decorated behind `export` (13).
13. rdt refuses, v5, oxc and TypeScript accept (so v5 with fallback is fine unless it falls back):
    - targets that are a member of a function or class: `[class<a,>{}.b]=c`, `[function<a=a>(){}.b]=c`, `[...async function<a,>(){}.b]=c`, `[class implements a,b{}.c]=d`:
      `element_end` stops at the `,` and `=` of type parameters and behind `implements`. `[function(a=function(){}){}.b]=c` (v5 alone refuses as well): `function_start`.
    - `class a{set b(@c d){}}` (decorator on the parameter of a setter); `class a{@b.#c d}` (private name in a decorator).
    - `a?import((b):c=>d):e`, `a?import(async(b:c)=>d):e`: `import_args` keeps the flag TERN.
    - in JavaScript: `export@a class b{}`, decorators with private names.
36. rdt and v5 refuse, oxc and TypeScript accept: `if(a as number<b){}`: a comparison behind a cast to a type that is a keyword (`any`, `unknown`, `string`, `number`, `bigint`,
    `symbol`, `boolean`, `undefined`, `never`, `object`, `void`), also at the end of a longer type (`as a|any<b`), and `a<any<a>|a>(a)`, `a as number<a>[]`. Those take no type arguments. `x as string<a>-b` builds another tree than TypeScript and oxc. Right in lab7 0c40ac9.
37. rdt and v5 refuse, oxc and TypeScript (its checker too) accept: casts in assignment patterns: `[a as b]=c`, `[...a as b]=c`, `({a:b as c}=d)`, `({...a as b}=c)`, `[a satisfies b]=c`,
    `for([a as b]of c);`. `[a!]=b` and `[<a>b]=c` are accepted. Also in lab7 0c40ac9.
38. rdt and v5 refuse, oxc and TypeScript accept: a pattern without a value in a declaration without values: `declare let {a}`, `export declare const [a]`; with a type (`declare var [a]:b[]`)
    rdt accepts and only v5 alone refuses. Also in lab7 0c40ac9.
39. rdt and v5 refuse, oxc and TypeScript accept: an arrow function whose return type is a literal in parentheses: `():({a:string;b:number})=>y`, `():([a|b])=>y`, `x?():({a:string;b:c})=>y:z`.
    `({` .. `})=>` is a function type only if what is inside is a pattern. Right in lab7 0c40ac9.
40. rdt and v5 refuse, oxc and TypeScript accept: `export default interface<newline>a{}` (a line may end behind `interface` there); `export default interface<newline>a<newline>{}` is read as three statements
    instead of one, a wrong tree in both; so is `export default<newline>interface a{..}` refused. Also in lab7 0c40ac9.
42. rdt and v5 refuse, oxc and TypeScript accept: `@a!.b class a{}`, `@a()! class a{}`: `!` in a decorator. Also in lab7 0c40ac9.
48. rdt and v5 refuse, oxc and TypeScript accept (JavaScript with decorators as well): `class a{set<newline>@b c}`, `class a{get<newline>@b c}`: a field named `set` and a decorated member in the next line.
    (`static` there: 25; all other modifiers are right.)
53. **v5 accepts, `rdt`, its fallback and oxc refuse** (TS, invalid programs, no wrong tree). In lab-ts and in lab7 9d3184b:
    - `class x{@a<b><newline><c>d}`, also behind `@a.b`, `@a()`, in front of a class, on a parameter, in a type (`let x:{(@a<b><newline><c>d):e}`); without the line break all refuse. Cause: rule `Decorator` in `grammar.txt` lets a second list
      of type arguments follow the first; the rules for expressions have `lt:ERROR` there. With it all these are refused (tested in a copy). Fixed in lab7 14edcc1.
    - `class a extends b<c><newline><d>{}`: the same in rule `Heritage`. Fixed in 14edcc1.
    - `class a{@a<b>[c:d]}`, `class a{@a<b>[c:d]:e}`: a list of type arguments and then an index signature in the same line. In lab-ts also in front of any other member in brackets, `class a{@a<b>[c]}`; lab7 has `sq:ERROR` for that, but the
      bracket of an index signature is a class of its own, `LBI`. **Not fixed in 14edcc1.** Fix: `LBI:ERROR` as well (not tested).
    - `type a=()=>asserts b<newline>is:c`, `class x{a():asserts b<newline>is:c}`: `is:` is taken for a label or a member, though `is` belongs to `asserts b`. **Only in lab7**, not fixed in 14edcc1; in lab-ts `rdt` accepts it as well (30).
      Fix: behind `asserts <name>` the word `is` is always IS, whatever follows (not tested).
    TypeScript's parser refuses all four forms.
50. rdt and v5 refuse, oxc accepts, TypeScript parses it and complains in the checker (2784): a parameter `this` of an accessor in a class or an object literal: `class a{get b(this:c){}}`, `x={set b(this:c,d){}}`.
    In interfaces and object types rdt accepts it. Also in lab7.
30. rdt and v5 refuse, oxc and TypeScript accept: `function f(x):asserts x<newline>is T`: behind `asserts x` a line may end in front of `is` (only the plain `x is T` forbids it).
    Where the rest can stand alone, **both accept it with a wrong tree**: `declare function f(b):asserts b<newline>is<newline>c` (oxc and
    TypeScript: one type, `asserts b is c`; rdt and v5: three statements), the same in `type a=(b)=>..` and as a member of a class or an interface. Right in lab7.
14. Both refuse, oxc accepts: `import.defer(a)`, `import source a from 'm'`, `import defer * as a from 'm'`; in JavaScript scripts `using`, in all of JavaScript `accessor`;
    decorated class expressions behind `new`, `++`, `--` and in patterns; `new <C/>.Ctor` (JSX), `typeof super.a` in types; `declare module "x" with {type:"css";"format":"m"}`.
    Both accept, oxc refuses: a spread as the value of an attribute, `<a b={...c}/>`; `type a=object<b>`.

## Lexer (oxc_lexer without a parser)

15. Valid programs refused or read wrongly:
    - JS (V8 accepts them): `({a=(a)**b<newline>/c}=d)`, `export default a?function(){}/a/.5:a`; also `for({a=(a)**a<newline>/a}in a)a`, `a!=function(){a,{a=a()*a<newline>/a}=a}`,
      `export default[class{}/a]`, `export default{a:class{}/a}/ a`: a `/` that divides is taken for the start of a regular expression.
    - TS: `[{a=<a>/(?<n>a)\k<n>/u}=a]`, `[{a=<a>/=/}=a]`, `a<1E-3>/a`, `var a:(a:(a=a--/a)=>a)=>a`, `let x:abstract<newline>/r/g`, `let<newline>null<newline>/r/g`,
      ``function f()<newline>`t`<newline>/ {}``.
    - TS: `>>`, `>>>` and `>=` split although they are operators, in the default value of an object pattern: `let{a=b<c>>d}=e`, `function f({a=b<c>>d}){}`, `({a=b<c>>d})=>e`, `let{a=b<c>=d}=e`
      (with `>>>` a wrong tree: type arguments); in computed names and defaults inside of types: `let a:b<{[c<d<e>>f]:g}>`, `(a:(a=a<<a>>a)=>a)=>a`.
    - TS: type arguments right behind `import('a')` are not seen as such: `let a:import('b')<c<d>>`, `let a:import('b')<<c>()=>d>`, `let a:import('b')<c>=d` are refused (with `.e` in between all is well).
    - TS: a member of an enum named `var`, `const` or `function` with a division behind a line break: `enum a{var=b<newline>/c}`; regular expressions as values of members: `enum as{a=void/r/}`,
      ``enum a{b=await/r/as`t`}``.
    - TS, behind words that can be a name or the last word of a type: `using in a<newline>/b/g` (TypeScript and oxc: divisions), `x as await<newline>/r/g`, `import type a from'm'<newline>/a/g`,
      `import<newline>string<newline>from's'<newline>/r/`, `export import x= asserts<newline>1<newline>/r/g`, `type a=as<newline>type b=c<newline>/b/g`, `let a:infer a<newline>extends a<newline>/r/`,
      `export default - function<newline>from () {}<newline>/r/g<newline>{}`; in computed names of types `<{[void a++/b]}>'s'`, `<{[+a++/ /r/]}>a`; `var{a=<[]>/r/}=a`.
    - TS: `>>` that closes two lists stays one token in `a?(b):a<b>=>c:d`, `a?(b)=>():a<b>=>c:c`, `():x.y<a<b>>=>c`, `a as b<as<<a>()=>c>>`: valid programs refused.
    - TS: `>=` not split behind a gap: `type x<in a >=y`, `():x<a >=>y`; behind `case`: `switch(a){case async():b<c>=>d:}`.
    - TSX: an escape in a type parameter: `interface a{<a\u{62}>()}`, `(a:<a\u0061b>()=>a)=>a`.
    - TS: **`type a=b.number<c<d>>`** (also `any`, `string`, `object`, `never` .. behind a dot in a type, with two or more `>`): `>>` is not split, a valid program is refused by all three.
      Cause: `type_word` (oxc_lexer, `pipeline/disambiguate/context/words.rs`, line 88) sets `no_type_args` for the word `number` without asking whether a `.` stands in front; `type_list.rs` line 131 does ask
      (so `b.object<c<d>>({})` in an expression is right). Fix: `&& !dotted` there.
    - TSX: **`of`, `await` and `yield` with type arguments in a type**: `let a:typeof of<b>`, `ReturnType<typeof of<b>>`, `type a=of<b>`, `function f():of<b>{}`: `<` is taken for the start of an element, the lexer reports
      an element that does not end. In expressions (`of<b>(c)`) and behind `as` all is well, and so are all other words.
    - JS: `({a=(await/ /)}=a)`, `({a=a()?a<newline>/a:a}=a)`, `({a=async()=>await/r/})=>1`: more of the first kind; `import type<newline>from'm'<newline>/r/` (only with that line break).
    - JS, V8 accepts them: **`for(;class a{}/1;)b`**, `for(;function a(){}/1;)b` (also in the third part), and the same at the start of a JSX expression, **`<a>{function b(){}/c}</a>`**, `<a b={class c{}/d}/>`:
      a named function or class is taken for a declaration there, so that the `/` (or `<`) behind its body starts a regular expression (an element). Right in `${}`.
      `for await(async of/r/)a`: `/` divides `of`.

## Differences without meaning

16. "Same lanes" for automaton and fallback does not hold: spans at PREFIX, META, IMPORT_CALL; TLEAD/TLEAD_X, TARROW/TARROW_X, TCONSTRAINT/_X, TNEW/_X in patterns; the fallback never writes
    the class lane, which keeps what the scan left there. The trees are equal.

## Checks run

"Repaired" is `lab/`, lab-ts a56e6dd with `fixes.patch`; the bugs were found on the untouched version and confirmed there, most of the counting was done on the repaired one, so that known bugs do not hide others.
A "gap" (v5 alone refuses, its fallback accepts) is allowed by the claim and not counted. Unless a row says otherwise: three-way (v5, `rdt`, oxc_parser), trees and lanes compared.

| check | result |
|---|---|
| `cmp` on `cases/depth` (702 nested programs), before a56e6dd | 206 wrong trees, 184 refusals (bugs 10, 11) |
| `cmp` on `cases/kw` (4,524 files, keywords as names in front of `<`) | 3,915 same, 0 differ, the rest refused by `rdt` too |
| `files`, TS corpus: 8,901 files, 5.8 M tokens, 5 numbers of streams, fallback lanes; untouched and repaired | no tree differs, one file refused (lexer) |
| `files`, JS corpus: 3,954 files, 21.0 M tokens; untouched and repaired | no difference |
| `files`, the repository's own fixtures: 7,344 files, 1.7 M tokens, `rdt` accepts 6,286 | no wrong tree; refusals of the kinds listed above |
| `gram` js, jsm: 4.35 M programs, 160 M tokens | nothing |
| `gram` ts, tsx, dts, all series: 26.1 M programs, 1,080 M tokens | 1 to 9, 17 to 21, 24; no stream difference |
| `window`, all pairs of 98 (JS) / 128 (TS) words in 66 / 128 contexts, all line breaks, 7 languages: 80 M programs | 26, 12; JavaScript: nothing |
| `window`, all triples: jsm 72 M, tsm 268 M programs | 28, 29, 30, more of 12; JavaScript: nothing |
| `window`, six words, in order from the start, on an old lab7: 56.8 M (tsm), 62.3 M (tsxm), 72.3 M (jsm) | 33, 34, 28 with a decorator, more of 12 |
| `walk`, six words that stay valid: 9.9 M programs (tsm), and 4.8 / 3.5 / 2.7 / 4.5 M on an old lab7 (tsm, dtsm, jsm, jsxm) | 35 to 40, 49 and relatives; JavaScript: only the lexer |
| `cross`, one construct in another, 7 languages: 100,970 programs (tsm) | 41, 42, 43, more of 12 and 15; JavaScript and JSX: nothing |
| `cross`, two around each other, on an old lab7, a sixth of tsm: 2.9 M programs | L1. **Not run on v5 itself** |
| `states`: a program for every step of the automaton's table, then again with other ways, words and line breaks: tsm 4.1 M, tsxm 6.2 M, jsm 13.3 M, jsxm 10.4 M programs | 5, 6, 47, more of 12; JavaScript and JSX: nothing |
| `states` PAIRS=1: each of the 93 kinds of tokens whose link says where an operand or a statement ends, with every step that can come behind it in the same bracket: tsm 46.5 M programs, 918 M tokens; jsxm 31.6 M, 620 M | 5, 6, 47; JSX: nothing |
| the same, 30 % of the operands longer than the window of `ends` (12 tokens), without the words of 5, 6, 47: tsm 33.3 M programs, tsxm 9.4 M, jsm 15.2 M | 26 with `using satisfies`, invalid programs only |
| `splice`, real files cut up and put together anew: 17.4 M programs, about 2,400 M tokens | 5; the lexer, 48, 50 |
| `place`: small programs shifted by 0 to 70 tokens, around multiples of 32 and 1024, at the end of the file, 1 to 8 streams, all lanes: 290,592 places, 219 M tokens | nothing |
| `place` INSIDE=1: up to 100 more items in the brackets of every construct, long chains of names, so that all a pass looks for lies far away; against `rdt` only: tsm 8.5 M texts, tsxm 7.6 M, jsm 9.3 M, jsxm 7.4 M, from the grammar 2.4 M; 5,770 M tokens | 5 and its consequence for `??`, 6, 47; no gap that depends on the distance (looked for in tsm and tsxm) |
| `batch`, 2 to 6 generated files on one tape against the same files alone: 1.4 M batches (TS), 0.97 M (JS) | 32; JavaScript: one refusal, `export@a class a{}` (13) |
| all kinds of line breaks (LF, U+2028, U+2029, in comments) behind type lists and behind keywords as members: 2,588 programs | more of 18 and 20: `angles::newline` does not know U+2028 and U+2029 |
| **lab7, working copy of 22:16 UTC** (9d3184b with most of 14edcc1): `known.sh`, twice, the same output byte for byte | no wrong tree |
| the same, `states`: tsm 2.7 M, tsxm 3.0 M, jsm 4.5 M, jsxm 4.4 M programs, 220 M tokens | no wrong tree; 53 |
| the same, `place` INSIDE=1: 324,894 programs at 1,644,291 places, 331 M tokens | nothing |
| the same, `cross`, one construct in another at random: tsm 2.8 M, tsxm 2.7 M, jsm 3.3 M programs, 94 M tokens | no wrong tree; 53 |
| largest files: 8,388,607 tokens of `a;`, one array, `a<b>(c);`, 6,990,508 of `let a:b;` | right, clean under AddressSanitizer; one token more: a panic (46) |
| `mem`, random texts: 402,065, 134.8 M tokens; 108 tiny texts of 0 to 5 tokens (byte order mark, `#!`, unterminated) in 7 languages | 27, then clean |
| `mem` on every known bug and every one-deep program of `cross`: 4.3 M texts in 5 languages, 46.8 M tokens | clean |
| `after`: files one after the other in the same memory; `mem` compares every run with one in clean memory | 27 (crash), 3; no other dependence on an earlier file |
| `flatten` for avx512vbmi2 against the one for AVX2: 2 M random masks | same lists, no write beyond 64 entries |
| `deep`: nesting until it dies or takes 3 s | 44, 45 |
| `cost.sh` (callgrind): instructions per token at n, 2n, 4n for 139 families of programs, repaired v5 | 100 of them linear. Of the other 39, 14 grow without a limit (51), 9 are limited by the depth of 200, 14 jump only at the largest size, 2 grow a little. The plain list of statements: v5 51 / 50 / 49, `rdt` 65 / 64 / 65, the fallback 214 / 213 / 213 |
| `t/deepstmt.sh`: 1,000 to 200,000 `if(a)`, `for(;;)`, labels without braces inside of `do` | 52 |

## What is covered and what is not

Covered, with the numbers in the table above:
- **The automaton itself.** Of the 104,720 steps in its table 64,883 were taken in a program that v5 accepts, 58,292 of them with the same tree in `rdt`, 60,249 where oxc accepts as well.
  The other 40,000 were taken in no accepted program; those I looked at cannot come out of the scan, but I did not go through all of them.
- **Constructs**: 1,908 pieces in 955 contexts, each one in each context that takes its kind; every operator in front of everything that may end it; the same with operands longer than every window.
- **Places**: relative to blocks of 32 and 1024 tokens, the cuts between 1 to 8 streams, the end of the file; files in a batch.
- **Real code**: both corpora, the repository's fixtures, and their parts put together at random.
- **Memory**: every unsafe access read; every input alone in a box of its exact size, lanes fenced off from each other, random contents before each run.

Not covered:
- **Two constructs around a third** on v5: `cross 2` ran only over a sixth of its programs, and on an old lab7, where it promptly found L1. This is the most likely place for what is left. Three rare constructs in
  each other come up only by chance (`gram`, `splice`).
- **Held-out files and test262** three-way: prepared (`q/held/43-b-heldout-*.job`, `46-t262-*.job`), not run by me. The 67,000 held-out files of the task description were, as far as I can see, compared with `rdt`
  only, which does not show errors that both share, like 25, 34 or 36.
- **Errors that v5, `rdt` and oxc_parser share.** Only where the first three differed did I ask TypeScript or V8.
- **Source regions**: the corpora alone run through 93 % of `scan.rs`, 88 % of `auto.rs`, 81 % of `looks.rs`, 60 % of `angles.rs`; the run of `cov.sh` over all tools together was not finished, so I cannot say which lines no test reaches.
- **Processors without AVX2 or BMI2**: there is no such path in v5; the one for avx512vbmi2 was compared only in `flatten`, on random masks, not in whole files.
- Several `Auto` in several threads at once.

Not finished: the jobs in `q/held/`; `queue.sh` runs them when they lie in `q/`. **On lab7's last versions I did not run** `files`, `pairs`, `gram`, `splice`, `window`, `walk`, `place` at the places of the table above, `batch`, two
constructs around a third, and AddressSanitizer; some of these ran on older states of lab7 (0c40ac9, 73a9320), as the table says. The lead runs the whole suite on 14edcc1.

**A mistake of mine that concerns the lead's validation**: at 21:48:29 UTC I edited `again.sh` while `tools/all7.sh` was running it. That run died right after its build; `$S/t/again.v6.txt` says "again v6 end" all the
same, but **not one of its steps ran**. At 21:49:42 I also deleted its folder `for/last`, which I took for one of mine. The lead knows; nothing of that run may be counted. I also overlooked his notes of 21:53
and 22:06 in `LEAD_FINDINGS.md` (run the whole suite, then `known`, `states`, `gram` and `cross` on 9d3184b) until 22:37: `gram` and the rest of the suite were therefore not run on it.

## Tools (everything in this folder; nothing outside of it was changed)

**`again.sh <name> <lab> <v5|v6> [step ..]`** runs all of it for a later version: it copies that lab, builds the tools against the copy, runs the steps `known files states pairs cross gram splice window walk place
batch cross2 mem` (each alone by its name; together about an hour) and prints per step what is wrong, the worst first (`wrong.py`). The rest by hand:

| tool (`gen/src/bin/`) | what it does |
|---|---|
| `verdict <lang> -t '<text>'`, `b.sh <lang> <text>..` | one text through v5, its fallback, rdt and oxc: verdicts, trees, lanes; `b.sh` only what differs. Languages: js jsx ts tsx dts, with `m` or `s` behind them for module or script |
| `known.sh <verdict binary>`, `known.py` | `cases/known.tsv`: every bug of this report in its smallest form, a line per number |
| `files` | whole files, three-way, with 5 numbers of streams and all lanes |
| `gram` | programs from a grammar written from the specification (`grammar.rs`), some damaged |
| `states`, PAIRS=1 | programs made from the table of the automaton itself: every step; every operator with every step that can come behind it in its bracket |
| `cross` | `cases/cross.txt`: 1908 constructs in 955 contexts of their kinds, one, two or three of them around each other |
| `splice` | real files cut into the parts of their tree and put together anew |
| `window`, `walk` | every sequence of n words in every context; sequences that can still become valid |
| `place`, `batch`, `after` | places relative to 32, 1024 and the cuts between streams; several files on one tape; files one after the other in the same memory |
| `place` with INSIDE=1 | up to 100 more items in every bracket of a program and long chains of names, so that whatever a pass looks for lies far away (step `inside` of `again.sh`); DUMP=1 prints the programs |
| `mem` (built by `mem.sh`), `room.sh` | AddressSanitizer, each input in a box of its exact size, a fence around what a file of n tokens may touch in every lane, random bytes everywhere before each run; `room.sh`: how much room each lane needs |
| `deep`, `cost.sh`, `twice` | stack overflow and exponential time by depth; instructions per token for n, 2n, 4n (callgrind); how much rdt reads twice. **Only with a build for `x86-64-v3`, as in `gen/`; `build_for.sh` does not take over `gen/.cargo/config.toml`**, so counts made with `for/<name>` are far too high (trees and verdicts are not affected) |
| `t/why.sh <bin> <family>`, `t/deepstmt.sh` | in which functions a family of `cost` spends its instructions; statements nested without braces, for `for/base` and `for/lab7` |
| `cov.sh` | which regions of the parser's source the tools run through, and the text of those they do not |
| `js/tsc.mjs`, `js/judge.mjs`, `js/agree.mjs` | TypeScript 6 and V8 as further judges: of one text, of the verdicts in an output of the tools, of the trees |

A new version of the parser only has to keep the interface of `Auto` (or `Engine`); `check.rs` is the only file that knows it. `mem` also needs `instrument.py`, which puts the fences into `scan.rs`, `auto.rs` and
`looks.rs` by patterns and stops if it does not find one.
