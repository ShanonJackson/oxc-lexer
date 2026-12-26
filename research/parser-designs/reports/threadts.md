# threadts: threaded recursive descent for JavaScript, TypeScript and JSX (`rat`)

The final version is `final/` (= `src/`, 26 Dec 09:25). `v1` ... `v4` are earlier states; **`v4` and older refuse some valid programs** (see "Correctness"). `v4-to-final.patch`
(`patch -p1` in a copy of `v4`) holds everything since then, `rdt-fixes.patch` my corrections of lab-ts's `rdt`. The coordinator has brought `v4` to lab7's stricter
grammar himself (`pkg/threaded-ts`); `final` reads the language of lab-ts, see "Not proven".

## Result

`rat` is one source for all languages. It writes the tape of `rdt` (roles, links) and gives the same verdicts. Accepted runs of `project`, cycles per
token of the parser alone, every file once per round. Medians over six orders of the functions in the binary (the layout alone moves a single
result by 5%), in brackets the median of the paired ratios to `rdt`:

| corpus   | rdt   | v5             | v5m            | ra             | rat                |
|----------|-------|----------------|----------------|----------------|--------------------|
| src      | 22.09 | 17.84 (1.24x)  | 16.61 (1.335x) |                | **15.42 (1.42x)**  |
| tsx      | 20.30 | 17.05 (1.19x)  | 15.57 (1.315x) |                | 15.62 (1.315x)     |
| dts      | 14.43 | 21.74 (0.67x)  | 20.41 (0.71x)  |                | **13.46 (1.07x)**  |
| corpus/x | 20.63 | 10.00 (2.12x)* | 8.48 (2.45x)   | 10.93 (1.89x)  | 11.18 (1.875x)     |

(* one run.) The same table for the version of 02:29, which differs only in what "Low addresses" below describes: rat 15.15 (1.435x), 15.79 (1.325x), 13.17 (1.075x), 11.04 (1.875x).
With the lexer, one run of that version: src rdt 54.1, v5m 48.7, rat 47.5; tsx 56.3, 51.4, 51.1; dts 64.4, 70.8, 63.6; corpus/x 48.7, 36.6, 38.9 (ra 39.0).

- The question behind the task: on TypeScript the threaded recursive descent does beat `v5` and `v5m`: `v5m` needs 6 to 8% more on src (`rat` ahead in all twelve
  orders of the two tables) and 52 to 56% more on declaration files; on tsx the two are level. On JavaScript it is as fast as `ra` and needs 30% more than `v5m`.
- It does not beat the newest automatons on ordinary TypeScript. In one binary with agent tsx's `ta` and lab7's `v6m` (one accepted run, some
  disturbance, `v4` of `rat`, lab7 at 0d7d646): src rdt 22.69, `ta` 15.22 (1.47x), `v6m` 17.25 (1.30x), `rat` 15.77 (1.43x); tsx 21.15, 15.05 (1.39x),
  17.09 (1.24x), 15.73 (1.34x); dts 14.33, 16.92 (0.85x), 20.81 (0.70x), 13.15 (1.09x); JavaScript modules of corpus/x 19.34, 9.37 (2.08x), 8.17 (2.39x),
  10.28 (1.89x). So `ta` is 3-4% ahead on src and tsx, `rat` 29% ahead on declaration files.
- Automatons can put many small files on one tape, which `rat` cannot use: `ta` then needs 11.6 cycles on src and 9.9 on tsx (tsx's report). Warm caches would
  give `rat` only 4% there.

## What it is

- Copy of lab-ts (HEAD bafc252). `src/ra.rs`, `ra_roles.rs`: rdmax's `ra`, unchanged but for one `use`, in the same binary for timings only.
- `src/rat.rs` first pass, engine, tables for expressions and statements; `rat_steps.rs` parameters, types, declarations; `rat_class.rs`, `rat_members.rs`,
  `rat_flow.rs`, `rat_jsx.rs`; `rat_lists.rs` whole plain lists by SIMD; `rat_macros.rs`. `rat_rest.rs`: rare constructs as functions. `rat_same.rs`,
  `rat_types.rs`: functions of `rdt` taken over by `scripts/mk_rest.py` with a few replacements. Do not edit these two by hand.
- The first pass writes for every token its usual role (a name is REF, behind a dot NAME, a literal LIT ...) and 16 bits: the class of the token
  behind the simple operand that starts here (or of this token) and how many tokens the operand takes. A step handles one event and jumps
  through a table, one per place of the grammar, with the class of the next event. Address and data of the next step are loaded early, so a
  jump that is predicted rightly costs about nothing.
- Languages differ in data. The first pass is generic over TypeScript, other code asks for the language in rare steps only.
- `(a: b) => c`: the closest `)` is found by SIMD. If `=>` follows and all in between is plain (`a`, `a: T`, `a?: T`, types of one token, up to 31 tokens),
  a dozen vector operations write roles and links of the whole list. Otherwise the kinds of the next tokens decide, and what stays open is
  read as an expression first and as parameters when `=>` or `:` shows up, without reading default values twice (as `rdt` does).
- `a<b>(c)` and lists of plain names are recognised from the neighbouring kinds, everything else is an attempt that can fail, as in `rdt`.
- `<T extends A>(b) => c` is read at once if no `?` outside of brackets follows within 62 tokens; it could be a type assertion with a conditional type.
- It needs the unstable features `explicit_tail_calls` and `rust_preserve_none_cc`.
- **Low addresses.** The stack holds entries (level in the upper half, token in the lower one) and addresses. Only `cut_short`, which looks through it after arguments of
  `async (` that turned out to be none, has to tell them apart, and does it by the upper half. That fails if program or heap lie below 144 GB: at a fixed address, under
  valgrind, in programs for macOS (4 GB). `rat` notices at the start of `parse`, keeps all links at `n` until something ends and needs no such look (`blank`). This way costs
  5% on src and 7% on dts (four orders, `t/log/final.blankcost.txt`); at high addresses nothing changes (new against old: src 1.005, dts 0.995).

## Correctness

The reference is `src/rdt.rs`, `rdt_types.rs`: lab-ts's `rdt` with the fixes listed under "Bugs", all marked `threadts:`. On the corpora both give the same.
The tables and the generators below were run on the version of 02:29, with the same outcome everywhere: no difference in verdict, role or link. (Error positions are not compared.)

**The final version** differs from it only in the way for low addresses (see "What it is") and in one branch per plain list that asks for that way. With it once more, and again without any difference:
- all corpora, the held-out packages (the same 67,309 files as in the table) and 244 M mutants (`t/log/final2.txt`; plain 117 M, `SWAP` 73 M, `WALK` 54 M);
- `cmp` and the fuzzer as programs at a fixed address of 2 MB (`scripts/static.sh`), where the other way is taken: all corpora, 159 M mutants;
- a variant that always takes the other way and compares everything the second reading trusts with what the look through the stack finds (`scripts/blank0.sh`): 303 M programs.
Then a last change to a dozen lines of that other way, to make it linear in the depth of nesting. After it: all corpora, the variant again (131 M programs), and the programs at 2 MB again
(all corpora, 76 M mutants, `t/log/final.static.txt`).

| `cmp`, files | same | refused by both | tokens |
|---|---|---|---|
| JavaScript (`small`, `js`, `min`, `x`) | 3,954 | 0 | 21.0 M |
| src / tsx / dts | 4,586 / 1,258 / 3,056 | 1 / 0 / 0 | 3.7 / 0.8 / 1.3 M |
| held-out JavaScript packages | 32,751 | 2 | 90.1 M |
| held-out TypeScript packages | 34,558 | 3 | 19.3 M |

| my fuzzer, million mutants of real statements and of `fuzz/cases` | js | jsx | ts | tsx | dts |
|---|---|---|---|---|---|
| plain | 59.1 | 60.7 | 56.3 | 41.5 | 64.7 |
| with balanced pieces of other programs in them (`SWAP=1`) | 51.2 | 54.0 | 44.8 | 30.4 | 49.8 |
| going on from what is accepted (`WALK=1`) | 28.5 | 29.4 | 27.9 | 26.4 | 27.6 |
| both | 26.5 | 26.9 | 25.0 | 22.4 | 25.0 |
| several statements in a row (`JOIN=1`) | 20.3 | 12.0 | 16.0 | 18.5 | 19.9 |
| `SWAP`, and `rdt` checked against itself on garbage (`STALE=1`) | 10.7 | 8.9 | 7.9 | 8.1 | 17.9 |
| AddressSanitizer, all buffers cut to their exact size | 7.4 | 6.8 | 7.1 | 7.2 | 7.4 |

- Agent attack's generators with `rat` in the place of `v5` (`scripts/gens.sh 1001 60`, 52 runs of a minute): 1,206 M programs. Whole programs from the grammar, constructs in constructs
  up to 14 deep, every state with every next token, operands with prefixes and suffixes, pieces of real files in each other, random walks, wrong tokens at every place of real programs.
- The memory of failed attempts leaves out short ones, which hides it from small programs. So once more with a variant that remembers all of them (`scripts/memory0.sh`): 286 M programs.
- The output of `rat` always starts as garbage, so that whoever reads what it has not written is found out.

**What my own tests had missed.** Hundreds of millions of mutants, 200 million tokens of held-out code and AddressSanitizer had found nothing wrong with `v4`. Agent
attack's generators, which build programs from the grammar and from pairs of constructs, showed within seconds that it refused valid
programs such as `<a extends infer b extends c?d:e>f`, and one more gap (`<a>-[b]=c` was accepted) with 5 of the first 17 million random walks. They
also showed the mistakes 5-9 of `rdt` below. So mutants of real code are not enough for a parser; use `scripts/gens.sh`. With `BREAK=1` the tools plant errors; they find them.

The way for low addresses taught the same once more. Comparing verdicts and trees of 485 M programs showed its last mistake a single time (`function a(){async(a=()=>a}` was accepted: a link that the
SIMD lists had written ahead). Checking what the way relies on (whatever has not ended has the link `n`) failed within seconds, and with three more kinds of links. Where a shortcut rests on
an invariant, check the invariant and not the outcome.

`targets` (new, `gen/src/bin/targets.rs`) lists every operand with up to two prefixes and two suffixes and every ending (`=`, `=>`, `:`, `of` ...) in every context.
`gen/attempts.txt` is a list for `cross` with only such constructs that are tried as one thing and may turn out to be another.

### Nesting

- Exponential time: `rdt` doubles its work with every level of 39 of 93 tried nestings, such as `a?(a?(b):c):d` (from 16 to 28 levels on, one takes more than 3 seconds). `rat` had the same with
  seven, e.g. `a?(b):c=>a?(b):c=>d`, `a?async(a?async(b):c):d`, `f<{[f<{[a]:b}>c]:d}>e`. Now it remembers attempts that failed (`is_vain`, by place, context and
  kind; only those longer than 16 tokens): none left. This changed no result and costs no time (src 15.18 against 15.28, dts 13.07 against 12.96).
  Growth of the instructions measured with callgrind over 181 families, 178 of them valid programs (`scripts/grow.sh all v5`, final version, `t/grow.final.txt`): all linear except nested
  `<a extends{[..]:b}?c:d>e` (6,000 instructions per token at 1,443 tokens; exponential in `rdt`) and `([([a])])` in types (`rdt` the same), which are quadratic.
- Stack: `rdt` overflows 8 MB at 22,000 to 130,000 levels of nearly everything. `rat` reads 0.8 to 2.1 million levels, the most the test tries, of 34 of 49 nestings (calls,
  groups, arrays, objects, functions, classes, blocks, elements, most types); the rest recurses like `rdt` and ends at 25,000 to 100,000 levels (`async(a)`, `(a):b=>c`,
  `import(a)`, `yield a`, `a<b`, patterns `[a]=b`, `new a`). Only `<a>b` is worse than in `rdt`, which reads it in a loop: 43,000 levels.

## Bugs in shared material

Unmodified lab-ts; "v5" means with its fallback, which is a copy of `rdt`. Smallest inputs; oxc_parser agrees with the verdict I call right.

1. TypeScript, `rdt`, v5, v5m accept `async(a=1=a)=>a`, `async(a=++{})=>a`. When the arguments of `async(` fail, `async_expr` sets `known` to the place of the error and reads
   parameters; `default` trusts the link of a `=` in front of `known` although its value reaches past the error, which is forgotten.
2. TypeScript, `rdt`: the verdict depends on the file before. `async ({ [ = ]: a }) => 1` is accepted if the buffer still holds the links of `async ({ [ b ]: a }) => 1`: `close`
   returns before it links the bracket when its closer is missing, `computed_key` reads the old link.
3. TypeScript, `rdt`, v5, v5m accept two lists of type arguments in `interface a extends b<c><d>{}`, `class a implements b<c><d>{}`: `qualified` has taken the first, `heritage` takes another.
4. TypeScript, `rdt`, v5, v5m accept `a<{[b:c]:{[{}=a]:a}}`. An attempt that fails (type arguments, `infer a extends`) leaves `known` behind; what lies in front counts as read.
   (attack's patched `rdt` still has the `infer` half: `let x:a extends[infer b extends{[a?(b,a?(a?a?async<b>(c=a?(b=a?(b):a=>c:d):c=>d:e):d=>e:b)(b):c):c]}?c:d]?e:f=y`. lab7 has neither.)
5. JavaScript, `rdt` and the fallback refuse `a=function(a=function(){}){}.a=a`. `function_start` takes the parameters of an inner function for those of the outer. (Also found by attack.)
   With types also `[function<a=(b=function(){})=>c>(){}.d]=e`; attack's patch does not cover that and breaks `for(g of function<x=(y:{a:b})=>unknown>(){}[d]??=c)a`. lab7 is right.
6. TypeScript, `rdt` refuses `a?import(<a>()=>a):a`: the arguments of `import(` inherit the middle of the conditional. (Also attack.)
7. TypeScript, `rdt` refuses `(class<a extends{[a()as a]}>{}.a=a)`: `in_front_of_as` looks into type parameters.
8. TypeScript, `rdt` refuses `[class a implements b,c{}.d]=e`, `[function<a,b>(){}.c]=d`: `element_end` stops at their commas. (Also attack.)
9. TypeScript, `rdt` refuses `function f(a):asserts a<newline>is b{}`, `@a.#b class c{}`, `class a{set b(@c d);}`; in TSX it takes `a<b><newline><c/>` for type arguments. (All attack.)
10. Lexer: `let x:a<a<...b>>...>` with 66 levels is refused by every parser here (oxc_parser with its own lexer accepts it), and `x=f<a<...b>>...>(c)` with 66 or 67 gets a wrong
    tree without any error. `crates/oxc_lexer/src/pipeline/coalesce/mod.rs:240` measures the run of `>` in one 64-bit window (`(!y2).trailing_zeros()`), so `gt_run_split` can
    split 64 at most and `munch_walk` joins the rest to `>>` and `>>>`. The proof: `1.5` right in front of the run takes the way through `glue_number`, which measures
    the whole run, and then 300 levels work; so do 1,000 with a space after every tenth `>`. When the window is full the length has to be measured to its end.
11. Lexer: `let x:a<a<...b>>...>` takes the square of its depth: 1,000 / 2,000 / 4,000 levels 4.9 / 17.5 / 66.6 million instructions (callgrind, `scripts/lexq.sh`), 97% of them in
    `Walk::step_word`. `type_atom` and `type_operator` ask `region_index()` (`disambiguate/context/walker.rs:204`) at every name of a type, and that goes down over all open `<`.
    Every run of `>` starts it. With a space between any two `>`, or without closers, no walk is needed and the time is linear.

## What gained what

Every version was timed against the one before in the same binary; from 2c on over six orders of the functions. Rows are different runs, so compare the ratios.

| step | what became steps | src | tsx | dts | corpus/x |
|---|---|---|---|---|---|
| v1  | JavaScript as steps of `ra`, all else functions of `rdt` | 16.90 (1.28x) | 15.73 (1.22x) | 17.20 (0.87x) | 11.16 |
| 2a  | types, parameters, functions, interfaces, aliases | 15.90 (1.37x) | 16.65 (1.26x) | 14.87 (0.95x) | 11.40 |
| 2b  | classes, type parameters, imports, exports, JSX | 15.92 (1.35x) | 15.91 (1.27x) | 14.65 (0.96x) | 10.85 |
| e4  | plain parameter lists and names in braces in one go by SIMD | 15.68 against 16.18 | | | 11.83 against 12.04 |
| e5  | plain parameters in types and signatures; `import("a").b`; `declare` and `export` in d.ts | 15.59 against 15.67 | 15.56 against 15.66 | 13.35 against 14.41 | |
| v3  | ends of statements and blocks laid out for the frequent case | 15.45 (1.415x) | 15.55 (1.32x) | 13.23 (1.075x) | 11.07 (1.865x) |
| v4, final | generic arrow functions; memory of failed attempts | 15.15 (1.435x) | 15.79 (1.325x) | 13.17 (1.075x) | 11.04 (1.875x) |

## What did not help

- Whole plain types by SIMD (`x_plain_type/`, up to 16 tokens at once): dts 13.48 against 12.78, src 15.84 against 15.62. Types of one token are done already
  (per 1,000 tokens of src 27 of 39 types); the longer ones differ too much, so that the question "is it plain" is mispredicted itself.
- Newline checks collected and answered at the end instead of at once: src 16.30 against 16.12, tsx 16.02 against 15.63, dts 15.21 against 14.60.
- `call_open` without a branch: corpus/x 11.43 against 11.39, src 15.63 against 15.59. The misprediction moves into the next jump.
- A pop without a branch in `next_statement!`: 11.25 against 10.91 on corpus/x. It had hidden in a bundle of improvements; since then parts were timed alone.
- Functions ordered by frequency or by who follows whom (linker order files): src 15.14 / 15.35 / 14.99, dts 13.50 / 13.29 / 13.41, corpus/x
  10.73 / 11.39 / 11.23 for default / hot first / chained: nothing beyond the noise of layouts.

## Where the cycles go

- Simulated on src (`scripts/cost.sh`, model: 0.231 cycles per instruction + 33 per misprediction):
  `rat` 19.3 instructions and 0.328 mispredictions per token, `rdt` 38.8 and 0.398, `v5m` 39.5 and 0.163. For `rat` tsx: 18.7 and 0.312; dts 23.4 and 0.234; corpus/x 14.9 and 0.227.
  The model comes within 2% of the measured times of `rat` on src, dts and corpus/x and of `rdt` on src. It is 7% too low for `rat` on tsx and 10 to 13% for `v5m` on src, so it says little about
  `v5m`. By it **70% of rat's time is misprediction** (59% on dts), two thirds of it in the jumps from step to step.
- By event, mispredictions per 100 tokens of src: `(` of a call 3.5, closers 2.3, `;` 1.6, commas 1.2, ends of statements 0.9, blocks 1.4, `if` 0.5. This is what follows
  what in the program, not something the code could avoid.
- Types (this and the next two measured with `v3b`, which was 2% slower than the final version on src): the same code with all types removed costs `rdt` 22.09, `v5m` 12.41, `rat` 13.35 cycles per token. From that every token of type syntax costs about 20 cycles in
  `rat`, 20.6 in `rdt`, 26.6 in `v5m`. On types the design gains nothing over plain recursive descent, on the rest 1.64 times.
- By size of the file (src; rdt / v5m / rat): under 1.5 KB 24.87 / 28.52 / 20.12; 1.5-4 KB 24.26 / 21.72 / 18.63; 4-12 KB 23.62 / 17.49 / 16.64;
  12-40 KB 22.61 / 14.75 / 15.01; above 21.72 / 14.26 / 14.76. `rat` wins the small files, `v5m` the big ones. dts: `rat` wins every size against `v5m`, by 1.75 to 1.47 times.
- What runs untimed before every parse (src; rdt / v5m / rat): nothing 22.21 / 17.17 / 15.70; memory touched 21.73 / 16.69 / 15.29; another file
  21.64 / 16.36 / 15.09; the same file 14.19 / 12.29 / 9.54. So almost 40% of rat's time goes away, but only if the very same file came just before, that is when the processor has the file's
  branches in its memory.
- dts by step (model, cycles per 1,000 tokens of 12,340): `;` in types 863, first pass 850, type arguments 823, `(` in types 565, `>` 476, unions 469, imports 328, commas 326,
  parameters 273, methods 268 ... a long flat tail. No single hot spot is left in any language.

## What is still possible

- With this design 3 to 5% on TypeScript: ordinary functions that are left take 8% of the time on src (`qualified`, `type_operator`, `ty_full`, `binding_list` ...); as steps they
  would save perhaps a third of that. That is an estimate from the cost model.
- More needs fewer mispredictions, which means deciding less token by token: that is what the automatons do, and why they win on JavaScript and in batches.

## How often constructs occur (per 1,000 tokens, `bin/stat`, `st.*.txt`)

- src: TREF 59, ANNOT 32 (60% with a type of one token), TARGS 10.7, TUNION 6.3, EXPORT 6.4 (JavaScript bundles 0.2), OPT 5.5, MOD 4.9, imports 5.3 (tsx 9.2) with about 7 tokens
  each, TINDEX 2.8, TPARAMS 2.2, TAS 2.1, TOBJECT 1.9, TARROW 1.9. d.ts: TREF 177, ANNOT 93, TARGS 32, OPT 24, TUNION 23, EXPORT 18, MOD 18, PARAMS 14, TPARAMS 8.
- Types by the tokens they have: src one token 27.3, longer 12.3 plain and 6.0 with something other than names, `.`, `[]`, `|`, `&`, `<>`; dts 75.7, 35.6, 27.2.
- Plain parameter lists: src 14.7 (of 24.5 steps for parameters), tsx 11.7, dts 23.6. Generic arrow functions: src 0.25, in 155 of 4,586 files.

## Not proven, next steps

- The coordinator's port of `v4` to lab7's stricter grammar (`pkg/threaded-ts`) is the one to use. I have not fuzzed it, only run 344 single programs from my lists and attack's through his tool of
  08:59 (`scripts/package.py`): in the 323 that the lexer takes it always agrees with its own recursive descent, and in 280 with oxc (`final` in 240). Twice it is against oxc where `final` is
  not: it accepts `x={set a(@b c){}}`; and it refuses `let{a=b<c>>>d}=e`, where the lexer wrongly splits the `>>>` (13 tokens; `final` accepts that with a wrong tree). Its answer to low addresses, `assert!(t.n < 1 << 20 || clear(..) && clear(..))`, leaves a gap: a program for macOS on x86-64 is loaded from 4 GB on, where the upper half of an address is 1, a valid
  level, and the lower half can be smaller than `n` in files of less than a million tokens too. Then `cut_short` cuts the link of a token that has ended, and a valid program with a failed
  `async (` can be refused. This I have read and not shown. It is closed if the lower half of every table's address is at least `n` (testing `T_ONE` alone does not say that of the others), or by `blank` as here.
- **The language is lab-ts's, not lab7's.** On agent attack's list of 195 programs (`cases/known.tsv`) `rat` and my `rdt` agree everywhere. Both differ from oxc in 73, of which 26 are the
  lexer's (no. 15). lab7's `rdt` (e44f9fe) has closed 42 of the other 47. By number in attack's report: 12 `declare import a=b.if`; 13 `export@a class b{}`; 14 `import.defer(a)`,
  `import defer * as a from 'm'`, `new@a class{}`; 21, 31 `if(a)global{}`, `if(a)interface as{}`; 24 `async(a=[@a class{}.a=a]=a)=>a`; 36 `if(a as number<b){}`; 37 `[a as b]=c`;
  38 `declare let {a}`; 39 `():({a:string;b:number})=>y`; 40 `export default interface<newline>a{}`; 42 `@a!.b class c{}`; 48 `class a{set<newline>@b c}`; 49 `class x extends <a>-b{}`;
  50 `class a{get b(this:c){}}`. Open in both, all accepted wrongly: 26 `declare<newline>using as<newline>{}`, 35 `namespace x{import x,{a}from"m"}`, 43 `declare module"m"<newline>with<newline>(a);`.
  The other way round lab7's `rdt` accepts `x={set a(@b c){}}` (12), which mine refuses like oxc.
- One machine (Sapphire Rapids class). No measurement on Zen 3. AVX2 only.
- `become` and `preserve_none` are nightly features; without them this design does not exist in Rust.

## How to reproduce

- `scripts/b.sh cmp project` builds from a snapshot of `src`; `scripts/c.sh` compares all corpora; `scripts/gb.sh; scripts/gens.sh <seed>` is the generator suite (an hour);
  `scripts/fb.sh; scripts/f.sh <seconds> <seed> [languages]` fuzzes (`SWAP=1`, `WALK=1`, `JOIN=1`, `STALE=1`), `scripts/rest.sh <seed>` runs the other modes and the held-out packages, `scripts/asan.sh` AddressSanitizer.
  `scripts/final2.sh <seed>` is all of it in a row. `scripts/memory0.sh`, `blank0.sh`: variants that take a rare way always. `scripts/static.sh`: a program at a fixed low address. `scripts/tally.py` adds up the logs.
- `scripts/v.sh <language> <text>` prints the verdicts of `rdt`, `rat` and oxc_parser. `scripts/grow.sh all v5` (`v5` stands for `rat`) measures growth, `deep limits|growth` in `gen` depth and exponential time.
- `scripts/p.sh` is an accepted timing run, `scripts/shuf.sh`/`ps.sh` do it over several orders of the functions, `scripts/both.sh` with `ta` and lab7 (`both/`, set up for lab7 at 7a54c86, not built). `scripts/bp.sh`, `cost.sh`, `costdiff.py`: simulated
  instructions and mispredictions by line, function or step. `scripts/sizes.sh`, `warm.sh`: by size of the file, by what runs before.
- `cd bugs; cargo run --release` shows bugs 1-4 on lab-ts. Raw outputs: `t/log/final.*`.
