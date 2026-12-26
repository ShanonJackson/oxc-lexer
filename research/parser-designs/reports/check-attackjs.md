# attackjs: breaking the JavaScript and JSX parsers

Own copy of the repository: `repo/` (commit f7fd3c0f, unmodified). Everything below is about that commit. Times are from `tools/perf`, all with `alone=True`, first attempt.

## Result in short

**One file per tape: the trees and verdicts hold.** 298.6 million texts with 14.3 billion tokens (34 million of them valid), 22,766 real files, 22.9 million damaged pieces of
these, every number of tokens around every border: no design builds another tree than its recursive descent or than the AST of `oxc_parser`, none accepts what recursive
descent refuses, none refuses what recursive descent accepts beyond its limits (but see 8 for one that is not named), no state survives from one file to the next, neither AddressSanitizer nor
guard pages between all the lanes of the automatons say anything.

What does not hold:

1. **`automaton` takes quadratic time** for `**` behind a class declaration (`class a{}⏎a**b⏎`, again and again): this look is not counted against the budget that the page
   describes. 5,338 ns per token at 70,000 tokens, where `descent` needs 2.1.
2. **`joined`, `joined-lazy` and `single` take quadratic to cubic time** for `else`, `do`, labels, defaults in patterns, and `await`/`yield` in long functions. They have no budget at all.
   11 KB of `if(a)`.. `else ;`.. take `joined` 2.65 s and `descent` 9 microseconds. The page: "none exponential; see the limits". The limits do not name it.
3. **`joined` and `single` accept broken files on a common tape**: `{` and `}` as two files, `function f(){ a;` and `b; }`. The page says that nothing accepts there what recursive
   descent refuses. `automaton` checks it.
4. **The tables are made at run time**, by the first parser object of every process: 0.77 to 0.84 s for `automaton`, 0.37 s for `joined`, 0.20 s for `single`. No timing contains it, and the page
   does not mention it. Every further object costs 6 to 9 ms and 30 to 46 MB.
5. The page says of the lane `span`: "0 means far, those ends are in a list". Only closers of brackets are. Every other far end is searched on each request, which makes a pass over
   all ends quadratic for `else if` chains and the like.
6. The parsers for JavaScript only do not know **any** decorator, not only those in front of class expressions, and `single` is missing in that sentence.
7. `threaded` panics (an `assert!`) from 8,387,585 tokens on, where the others return an error or go on.
8. Smaller things: a limit of the automaton's fallback that is not named (1 MB of stack: 10,000 labels in a row), flat code that uses up the automaton's budget, a quadratic place in `descent-ts`
   itself, 120 levels and not 119, early errors that are not named, two causes missing in `lexer-bugs.txt`, stacks that overflow earlier than the page says, invalid tokens.

## What I use

`attack/` is my own crate; nothing of `generator/` or `mutator/` is in it. It runs all ten designs on a text and compares verdict and tree with `descent` (JavaScript) or
`descent-ts`, and with `oxc_parser`. The expected role and link of every token are derived from the AST of `oxc_parser` by my own walk (`src/judge.rs`), not by the package's `expect.rs`. My
own generator of programs from the grammar of the specification (`gram.rs`), ways to damage them, enumeration of short token sequences, programs moved so that their brackets
lie at the borders of chunks. `small/`: copies of `joined` and `automaton` with chunks of 128 and 64 tokens, so that small programs cross borders, too. Third judge: acorn 8.18
(`acorn/judge.cjs`). By hand: 1,850 programs for JavaScript and 218 for JSX with the verdict of the specification (`progs*.txt`, `p8.txt`, `p9.txt`).

Build: `cd attack; RUSTC_BOOTSTRAP=1 cargo build --offline --release`; the last build is `bin/a21`, the timings are from `bin/a19`. `bin/asan2`, `bin/asan3`: the same with AddressSanitizer. `bin/checked`: with the standard
library's checks of unsafe calls and with overflow checks.

* `a21 one js,jsm,jsx,jsxm '<program>' ..` verdicts of all designs (jsm, jsxm: as a module); `TREES=1` prints both trees; `lines <langs> <file>` a program per line, `MARKS=1`: with the verdict of the
  specification.
* `a21 tapes js one '<file>' '<file>' ..` several files on one tape; `tapes js <seed>` at random.
* `a21 deep time js <k,k,..> <front> <open> <middle> <close> <back>` ns per token of front + open×k + middle + close×k + back. `a19 ends js ..` the same for a pass over all ends. `a19 first <design>` the
  first parser object. All three only through `tools/perf`.
* `a21 spans '<program>'` what the lane `span` says and what is in the list. `a21 huge '<front>|<piece>|<back>' max-1025,max-1,max` files of about 2^23 tokens. `a19 stack <design> <MB>`.
* `a21 enumerate`, `random`, `slide`, `borders`, `gaps`, `mix`, `hurt`, `long`, `raw`, `tapes`, `pages`, `water`, `deep limits|nest|slow`, `bricks`, `chains`: the searches; every file in `src/tools/` says in its
  first lines what it does. `guard/`: copies of `automaton` and `joined` with protected pages between the lanes (`bin/guard-front`, `bin/guard-end`, `GUARD=1`). `water/`: copies of the threaded ones that tell how much
  of their stacks they used.

## Findings

### 1. `automaton`: quadratic for `**` behind a class declaration

`perf6.sh`, ns per token:

| `class a{}⏎a**b⏎` × | tokens | descent | descent-ts | threaded | threaded-ts | single | joined | automaton |
|---|---|---|---|---|---|---|---|---|
| 10 | 70 | 2.7 | 3.2 | 5.2 | 2.1 | 6.4 | 9.2 | 14.1 |
| 100 | 700 | 2.1 | 2.5 | 1.6 | 1.6 | 3.9 | 7.3 | 59.2 |
| 1,000 | 7,000 | 2.1 | 2.3 | 1.4 | 1.4 | 3.5 | 7.1 | 551.5 |
| 10,000 | 70,000 | 2.1 | 2.3 | 1.4 | 1.4 | 3.5 | 7.3 | 5,337.8 |

The cause is `automaton/src/looks.rs:575-581` (`power`): behind the body of a class it walks back to the next `CLASS_EXPR`. For a declaration there is none, so it goes to the beginning of the
file or to a class expression that has nothing to do with it, and this walk is not given to `spend`. The page says that second looks beyond a fixed amount of work go to recursive descent.

The same walk makes the automaton refuse valid programs: `void class{};class a{}⏎a**b` (alone; the fallback reads it), and on a tape, where there is no fallback, the two good files
`void class{}` and `class a{}⏎a**b`.

Found by `a21 bricks pairs js 0 1`: all pairs of 126 small statements, repeated, at 1,500 and 15,000 tokens: 21,224 families, then 38,757 random ones. This one is the only one that makes `automaton` slow.
Repair: stop at `CLASS_DECL`.

### 2. `joined`, `joined-lazy`, `single`: quadratic to cubic

`perf1.sh`, `perf2.sh`, ns per token. For `automaton` "x + y": it refuses after x, and recursive descent takes y.

| program | k | tokens | descent | threaded | single | joined | automaton |
|---|---|---|---|---|---|---|---|
| `if(a)`×k `;` `else ;`×k | 10 | 61 | 2.2 | 7.9 | 23.3 | 64.9 | 19.5 |
| | 30 | 181 | 1.9 | 3.1 | 124.4 | 422.6 | 103.4 |
| | 100 | 601 | 1.5 | 1.9 | 1,359.5 | 4,390.6 | 61.1 + 12.7 |
| | 1,000 | 6,001 | 1.5 | 1.8 | 132,419 | 441,436 | 42.5 + 10.4 |
| `do `×k `;` ` while(a);`×k | 100 | 601 | 1.1 | 2.2 | 44.1 | 162.3 | 50.4 |
| | 10,000 | 60,001 | 1.2 | 2.2 | 4,204.6 | 15,854.1 | 66.6 + 10.2 |
| `a:`×k `;` | 100 | 201 | 1.4 | 1.9 | 60.7 | 61.0 | 35.1 + 16.5 |
| | 10,000 | 20,001 | 1.3 | 1.2 | 5,455.6 | 5,469.3 | refused, see 8 |
| `({` `a=1,`×k `b}=c)`, one flat pattern | 100 | 407 | 2.2 | 2.9 | 11.9 | 14.6 | 7.2 |
| | 1,000 | 4,007 | 2.0 | 2.4 | 54.0 | 53.8 | 5.4 |
| | 10,000 | 40,007 | 2.0 | 2.4 | 461.0 | 433.7 | 5.2 |
| `async function f(){` `const x=await a.b(c,d);⏎`×k `}`, flat code | 100 | 1,307 | 1.6 | 1.3 | 3.0 | 3.7 | 3.0 |
| | 1,000 | 13,007 | 1.6 | 1.2 | 9.1 | 7.8 | 2.9 |
| | 10,000 | 130,007 | 1.6 | 1.2 | 71.9 | 46.6 | 2.7 |
| `async function f(){` `if(await a){}⏎`×k `}`, flat code (`perf8.sh`, `threaded-ts` for `threaded`) | 300 | 2,107 | 1.7 | 1.4 | 11.2 | 14.8 | 10.9 |
| | 1,200 | 8,407 | 1.7 | 1.4 | 30.0 | 31.1 | 24.3 + 11.1 |
| | 10,000 | 70,007 | 1.6 | 1.4 | 273.0 | 234.5 | 24.1 + 11.0 |

The first line is cubic: 1,000 `if(a)` and as many `else ;` are 11 KB, 6,001 tokens, 2.65 s for `joined` and 9 microseconds for `descent`. (The repeated lines are easy to predict for `descent`; only the
growth counts here, not the ratio.) The cause is `joined/src/jl/looks.rs` and `joined/src/pda/looks.rs`: `second` for ELSE walks back over all `if`s of the frame, each with `stmt_end`; `inside`, DEFAULT,
`do_while` and labels search again for every token. The automaton has a budget there and remembers what it found per depth.

How likely: in 22,756 real files (`a21 chains jsfiles.txt`) the longest `else if` chain has 53 links, and no bracket has more than 20 `await` or `yield`. So this is about programs made to be slow
and about generated code, not about the usual file. 26,637 (`deep slow`) and 120,101 (`bricks`) families: `descent` and the threaded ones never grow; `descent-ts` does in one case, see 8.

### 3. `joined` and `single` accept broken files on a common tape

`a21 tapes js one '{' '}'`:

```
"{": descent no        "}": descent no
single, joined, joined-lazy   accepts the tape     {:BLOCK>1  <EOF>:NONE>0  }:CLOSE>0
automaton, automaton-lazy     refuses the tape: brackets
```

Also `function f(){ a;` + `b; }`, `class A{static{` + `}}`, `if(a){` + `` + `}else b`, `x=()=>{` + `a}`; any files that stand between are read as part of the block. Every file whose innermost open bracket at the
end is a list of statements goes with a later file that closes it. The reason: `machine()` in `joined/src/pda/auto.rs:84-92` (and the same in `jl`) lets an `Eof` lead back to the start wherever the
file might end, and nobody looks at the depth there; `automaton/src/scan.rs:531-534` does (`t.eofs.iter().any(open)`). `joined`'s `Tape` has no `eofs`. Not found by the package's
`group`, because that damages one file at a time and is only run for `automaton`. Repair: the depth behind an `Eof` has to be 0.

Otherwise the tapes hold: 4,374,559 tapes with 5.1 billion tokens in the four languages: where every file passes alone the tape passes, with the same trees. Two exceptions
of the kind of finding 1. (The page's example for a file that is refused on a tape only, `⏎a ? (a) : b`, passes in JavaScript.)

### 4. The tables are made at run time

`perf3.sh`, a process each, three times:

| | first object | every further one | memory per object |
|---|---|---|---|
| `descent`, `threaded-ts` | 0.003 to 0.007 ms | 0 | - |
| `single` | 200 to 204 ms | 5.7 to 6.0 ms | 30 MB |
| `joined` | 367 to 371 ms | 8.7 to 8.8 ms | 46 MB |
| `automaton` | 771 to 838 ms | 6.5 to 7.6 ms | 40 MB |

`automaton/src/engine.rs:86`, `joined/src/jl/auto.rs:79`, `joined/src/pda/auto.rs:82` generate the automaton from the grammar in a `OnceLock`. `reports/vpa.md:195` knows it ("It has to be made at build time; at start it
takes 0.2 s") and says at `:223` that no timing contains it; the page says "The table is generated from a readable grammar" and nothing else. With the page's own numbers (21.5 against 10.4 cycles per token on
JavaScript) 0.77 s at about 4 GHz are won back only after some 280 million tokens, more than the whole corpus of the page (236 million). The memory: each object reserves lanes for 2^23 tokens and touches
them. A tool with a thread per core has one object per thread. Repair: generate at build time (`include_bytes!`), reserve lanes by the size of the file. Until then the page should say it.

### 5. `span`: far ends are not in a list

`a21 spans 'a=b+c+d+e+f+g+h+i;'`: the `=` has span 0, its end is token 17, the list is empty. The list has only closers of brackets (`automaton/src/read.rs` says so itself). Who asks for such an end starts a search, 32
tokens at a time, or statement by statement in `stmt_end`. `perf5.sh`, the parse and then the end of every token once, ns per token:

| program | k | tokens | descent | joined | automaton | the parse alone: joined, automaton |
|---|---|---|---|---|---|---|
| `if(a)b;else `×k `;` | 30 | 211 | 2.9 | 163.7 | 55.8 | 7.4, 5.0 |
| | 300 | 2,101 | 2.6 | 1,583.8 | 453.5 | 6.1, 3.0 |
| | 3,000 | 21,001 | 2.5 | 15,465.1 | 4,475.5 | 5.6, 2.7 |
| `x=` `a?b:`×k `c;` | 300 | 1,204 | 4.3 | 25.7 | 44.8 | 1.8, 2.2 |
| | 3,000 | 12,004 | 3.5 | 185.6 | 363.4 | 1.8, 2.0 |
| `a=`×k `b;` | 3,000 | 6,002 | 3.8 | 38.6 | 111.3 | 1.5, 3.0 |
| `if(a)b;`×k, for comparison | 3,000 | 18,000 | 2.8 | 9.6 | 4.8 | |

`-lazy` makes no difference here. `reports/consume.md:309` knows a part of it.

### 6. Decorators

"JavaScript only. `descent`, `threaded`, `threaded-nightly` and `joined` do not know .. decorators in front of class expressions": they refuse every decorator. `@a class C {}`, `class A { @b c }`, `class A { @b() c() {} }`,
`export @a class C {}`, `@a export class B {}`, `export default @a class C {}`, `(@a class {})`: refused by `descent`, `threaded`, `threaded-nightly`, `single`, `joined`; accepted by `oxc_parser`, `descent-ts`, `threaded-ts` and `automaton`
(some with its fallback). `single` belongs into that list as well. `a21 one js,jsm '@a class C {}' 'class A { @b c }'`.

### 7. `threaded` panics on long files

`a21 huge '|;|' max-1024,max-1023,max`: 8,387,584 tokens pass, from 8,387,585 on: `threaded/src/tail.rs:480:9: assertion failed: t.n <= out.room() && t.spans.len() >= t.n`. `joined` and `single` return an error from 2^23 - 1 on,
`automaton` from 2^23 on, its fallback too. `descent`, `descent-ts`, `threaded-nightly` and `threaded-ts` go on. The page: "`threaded` has the limit of eight million tokens, too".

### 8. Smaller things

* **Flat code uses up the automaton's budget.** `async function f(){` and 1,200 times `if(await a){}⏎`, 8,407 tokens without any nesting, are refused by `automaton` alone (1,000 pass): for an `await` in
  the head or the block of a statement `find_inside` (`automaton/src/looks.rs:375`) walks back to the last token of a low level, and statements that end in `}` have none. So it takes a row of such statements without one that ends in `;`. The same with
  `if(b){await c()}`, `try{await a}catch{}` and `for(const x of await a()){}`; `const x=await a()` and `f(await a)` as statements are fine. The page names the budget, but not that ordinary flat code gets there.
  It costs 24 + 11 ns per token instead of the 1.7 of recursive descent.
* **`descent-ts` is quadratic, too**, for templates behind a `?.` that stands anywhere in front of them: `a?.b;x` `` `t` ``×k `;` (`perf7.sh`): 10.4, 52.2, 379.5, 3,657.9 ns per token for k = 30, 300, 3,000, 30,000; `descent` 2.3 to 1.2, `threaded-ts`
  6.8 to 5.9. `` `${a?.b}` ``×k as well: 3,769 at 150,000 tokens. `automaton/src/rdt.rs:1991`: once a `?.` was seen, `chain_start` walks back over the whole chain for each template (`descent` asks `is_optional`). It is the baseline for TypeScript
  and the automaton's fallback, and the page names only type arguments as quadratic. Nobody writes 1,000 templates in a chain.
* **A limit that is not named.** The automaton's fallback runs recursive descent on 1 MB of stack (`automaton/src/rdt.rs:300`). `a:`×10,000 `;`, 20,001 tokens without one bracket, is refused by `automaton` with its fallback
  (8,000 pass); `rdt::parse` alone reads it. Behind something that needs the fallback the same holds for 16,000 `if(a)b;else `, `a?b:`, `a=`, `a=>`, `a**`, `for(;;)`.
* `joined` goes to **120** levels: `(`×120 passes, ×121 is refused (`MAX_DEPTH: u8 = 120`).
* **Accepted by all designs, refused by `oxc_parser`, not named on the page**: reserved words with escapes (`v\u0061r x`, `th\u0069s`, `var v\u0061r`, `({ v\u0061r })`, `\u0069mport('a')`); `import.meta` in a script; bad escapes in templates
  without a tag (`` `\u` ``, `` `\00` ``); constructors that are fields, accessors, generators or async (`class A { constructor }`, `get constructor(){}`), `static prototype`, `#constructor`; `export { static }` and `export { yield }`
  without `from`; an import attribute twice; `using a` without a value and in a bare `case`; in JSX `<a.b-c/>`, `<>{a, b}</>`, `<a b={c, d}/>`, `<a/> < b`.
* **Refused by all designs, accepted by `oxc_parser`, not named** (the designs are right): `class extends A {}` as a statement, `for (let a = 0 of b)`, `for (var a = 1 of b)`, `for (var [a] = 1 in b)`, `async (a = await b) => a`,
  `with (a) function b() {}`, `while (a) b: function c() {}`.
* **Valid programs that the lexer cuts wrongly, with causes that `generator/lexer-bugs.txt` does not have**: a line break in front of `from`: `import a⏎from'm'⏎/r/`, `import*as a⏎from'm'⏎/r/`, `export*as a⏎from'm'⏎/r/`, JSX
  `import a⏎from'm'⏎<b/>`; a division behind an object in a default of a pattern: `({a=(b)+{}/c}=d)`. `MARKS=1 a21 lines jsxm p9.txt`. The listed `for(⏎var a⏎of/a/)a` has more forms: an element (`for(⏎var a⏎of<b/>);`), `const`, `for await`,
  a comment with a line break in front. That was also what stood behind the only differences between the AST of `oxc_parser` and my reading of a tree.
* "Recursive descent overflows a stack of 8 MB at 35,000 to 130,000 nested constructs": methods in objects at 23,750 levels (`descent`) and 20,937 (`descent-ts`), functions in defaults at 24,687 and 21,562, `a+(` at 32,500 and 29,062.
  `a21 stack descent 8`. The threaded ones overflow as well, which the page does not say: 21 of 59 constructs crash `threaded-nightly` at 100,000 levels, 20 `threaded`, 9 `threaded-ts`; the lowest are `async()=>`×27,500 (`threaded-nightly`),
  `yield `×32,500 (`threaded-ts`), `async()=>`×45,000 (`threaded`). `bash tries.sh threaded 100000 8 0 58`, `a21 stack levels threaded-nightly 8 25000,27500 38`.
* **Invalid tokens.** If the caller does not look at the errors of the lexer, `automaton` accepts `#`, `a;#`, `(#)`, `f(#)`, the threaded ones accept `a.#`; `descent`, `single` and `joined` refuse them. The lexer reported every such token (568,835 texts), so it
  is enough to look at its list, but no file says that the parsers rely on it.
* **What AddressSanitizer cannot see**: the lanes of `automaton`, `joined` and `single` lie side by side in one block that is rounded up to 2 MB, their windows and stacks in another one, and the inner loops are inline
  assembly. A write from one lane into the next, up to 2 MB past the end, or by these loops is not reported, neither in the package's run nor in mine. I looked with guard pages instead (below), and it holds.

## Tried, and it holds

"Holds": the same verdict and the same tree (role and link of every token) as recursive descent for all ten designs, and where `oxc_parser` was asked, its verdict and my reading of its AST.
Everything together: 298,637,403 texts, 14,339,492,933 tokens, 33,966,199 valid (`python3 -I sum.py out/*.txt`), without the runs with guard pages, on tapes and in random order (`mix`).

| what | how much |
|---|---|
| real files, as script and as module | 22,766 files, 202,322,030 tokens, 417,310 trees; of the 18,846 that were kept aside `joined` needs its fallback for 6, as the page says; `automaton` for 6, and it refuses the 5 builds of sql.js that the page names |
| pieces of real files damaged by structure: line breaks moved, groups emptied, doubled, exchanged, given other brackets, words in front and behind, names turned into words with a meaning, cut ends (`hurt`) | 22,902,464 texts, 813 million tokens, 7,805,048 valid |
| every sequence of up to 3 of about 100 words in some 60 contexts, up to 6 with small alphabets, odd white space, escaped keywords (`enumerate`) | 257,986,187 texts, 20,330,476 valid |
| programs from my grammar, whole and with broken tokens (`random`) | 8.7 million texts, 431 million tokens |
| programs moved over the borders of chunks and streams (`slide`), also with chunks of 64 and 128 tokens | 271,414 texts, 2.86 billion tokens |
| every number of tokens from 0 to 2,200 and 70 around 512, 1,024, 2,048, 2,112, 4,096, 4,160, 8,192, 16,896, 33,280, 33,792, 65,536, 66,560, with 25 fillings (`borders counts`) | more than 100,000 texts |
| brackets of 19 kinds that open and close exactly there (`borders pairs`) | 30,883 texts, 840 million tokens |
| line breaks at every distance (`gaps`), 50 kinds of brackets up to 520 levels (`deep limits`), nests up to 20,000 levels (`nest`) | 2,851,083, 171,600 and 110,407 texts |
| one parser object for 260 files of 0 to 214,670 tokens in random order, good and broken, with rubbish in the lanes of the output (`mix`) | 2,519,289 parses, 23.6 billion tokens, all as with a new object |
| very long tokens: 18 kinds, 1 to 32 MB, and 65,534 to 65,537 bytes (`long`) | 4,764 texts |
| texts that the lexer complains about: broken strings, comments, numbers, escapes, any byte (`raw`) | 4.9 million texts, 681 million tokens; differences only for `Invalid` tokens, see 8 |
| several files on one tape (`tapes`) | 4.4 million tapes, 5.1 billion tokens; see 1 and 3 |
| `test262-parser-tests` | 1,981 + 1,981 of `pass` and `pass-explicit` accepted by all; of 731 in `fail` 677 refused, 44 of the other 54 `oxc_parser` accepts as well |
| acorn 8.18 as another judge, short sequences in 66 contexts | 34,020,991 programs, 5,420,369 of them valid: none refused by `descent` but 37 where acorn is wrong about a regular expression behind `of`, and `return` in a module, which my acorn was told to allow |
| my list with the verdict of the specification | 1,850 programs for JavaScript, 218 for JSX: no valid one refused |
| families of programs that could be slow | 26,637 + 120,101 + 4,869: only what 1, 2 and 8 say |

**Memory.** AddressSanitizer with exactly allocated input: 3,772,627 texts with 2.5 billion tokens of the kinds above, 271,062 parses in random order with 2.4 billion tokens, 156,313 tapes, sizes up to 2^23 - 1 tokens, 20,000 levels: no
complaint but a leak of 332 bytes, which are my own word list. A build with the standard library's checks of unsafe calls and with
overflow checks: 2,616,974 texts with 2.2 billion tokens, no panic. For what these cannot see there are copies in `attack/guard/` with a protected page between any two lanes, windows and stacks, in two layouts: in one the windows begin right behind such a
page, in the other they end right in front of one, and `pages` makes files whose lanes end exactly at a page (n + 256, as the code promises). With the pages 128 bytes nearer they are hit at once, so they work.
`pages`, `random`, `raw`, `borders pairs` (JS and JSX), `slide` (two seeds), `hurt` and `mix` ran in both layouts (`guards.sh`): 1,729,640 texts with 9.1 billion tokens and 850,563 parses in random order with 7.6 billion tokens (`out/g.*.txt`), no fault, no other tree.
(The copies take only 2^17 tokens and, like the original, no more than 200 levels; that is what they refuse.)
The stacks of the three threaded parsers have room for 4 (8) entries per token, and nothing checks that. Every sequence of up to 3 of 65 words (JSX: up to 4 of 19) in 12 places, 20 and 40 times without a closer, 9.9 million texts: never more
than 4.00 entries per token (`water`).

**State.** No `static mut`, no cell shared between objects; the only global things are the tables in `OnceLock`s.

## Not done

* Another processor. TypeScript, which another agent has.
* `auto.rs` and `cascade.rs`, `jl/cut.rs`, `jl/columns.rs`, `pda/*` and `threaded-ts/src/rat*.rs` I have read in part only; they were attacked from outside.
* Guard pages for the arena of `threaded` (one block for three lanes).
* The queue of runs (`run3.sh`) was stopped at its limit of two hours when it had nothing left to do; two of the runs under AddressSanitizer in it (`tapes js 7`, `raw 4` and `5`) ran into their time limit without an output,
  and `raw` was repeated with less time. Two of the 29 runs against acorn did not finish (`top.spaces.4`, and element names of 5 tokens in JSX).
* My build directory (`target/`) is deleted, since the disk was nearly full; the binaries in `bin/` are kept.
