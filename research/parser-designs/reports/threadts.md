# threadts: threaded recursive descent for JavaScript, TypeScript and JSX (`rat`)

The final version is `final/` (= `src/`). `v1` ... `v4` are earlier states; **`v4` and older refuse some valid programs** (see "Correctness").

## Result

`rat` is one source for all languages. It writes the tape of `rdt` (roles, links) and gives the same verdicts. Accepted runs of `project`, cycles per
token of the parser alone, every file once per round. Medians over six orders of the functions in the binary (the layout alone moves a single
result by 5%), in brackets the median of the paired ratios to `rdt`:

| corpus   | rdt   | v5             | v5m            | ra             | rat                |
|----------|-------|----------------|----------------|----------------|--------------------|
| src      | 21.77 | 17.50 (1.245x) | 16.13 (1.345x) |                | **15.15 (1.435x)** |
| tsx      | 21.10 | 17.35 (1.18x)  | 15.83 (1.315x) |                | 15.79 (1.325x)     |
| dts      | 14.39 | 21.39 (0.67x)  | 20.51 (0.695x) |                | **13.17 (1.075x)** |
| corpus/x | 20.62 | 10.00 (2.12x)* | 8.52 (2.455x)  | 11.00 (1.88x)  | 11.04 (1.875x)     |

(* one run.) With the lexer, one run: src rdt 54.1, v5m 48.7, rat 47.5; tsx 56.3, 51.4, 51.1; dts 64.4, 70.8, 63.6; corpus/x 48.7, 36.6, 38.9 (ra 39.0).

- The question behind the task: on TypeScript the threaded recursive descent does beat `v5` and `v5m`, by 6% on src and by half on declaration files; on
  tsx it is level with `v5m`. On JavaScript it is as fast as `ra` and 30% slower than `v5m`.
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
- It needs the unstable features `explicit_tail_calls` and `rust_preserve_none_cc`, and addresses above 4 GB (asserted).

## Correctness

The reference is `src/rdt.rs`, `rdt_types.rs`: lab-ts's `rdt` with the fixes listed under "Bugs", all marked `threadts:`. On the corpora both give the same.
All of the following was run on the final version, with the same outcome everywhere: no difference in verdict, role or link.

@@CHECKS@@

**What my own tests had missed.** Hundreds of millions of mutants, 200 million tokens of held-out code and AddressSanitizer had found nothing wrong with `v4`. Agent
attack's generators, which build programs from the grammar and from pairs of constructs, showed within seconds that it refused valid
programs such as `<a extends infer b extends c?d:e>f`, and one more gap (`<a>-[b]=c` was accepted) after 17 million random walks. They also
showed the mistakes 5-9 of `rdt` below. So mutants of real code are not enough for a parser; use `scripts/gens.sh`.

`targets` (new, `gen/src/bin/targets.rs`) lists every operand with up to two prefixes and two suffixes and every ending (`=`, `=>`, `:`, `of` ...) in every context.
`gen/attempts.txt` is a list for `cross` with only such constructs that are tried as one thing and may turn out to be another.

### Nesting

- Exponential time: `rdt` doubles its work with every level of 39 of 93 tried nestings, such as `a?(a?(b):c):d` (28 levels take longer than a second). `rat` had the same with
  seven, e.g. `a?(b):c=>a?(b):c=>d`, `a?async(a?async(b):c):d`, `f<{[f<{[a]:b}>c]:d}>e`. Now it remembers attempts that failed (`is_vain`, by place, context and
  kind; only those longer than 16 tokens): none left. This changed no result and costs no time (src 15.18 against 15.28, dts 13.07 against 12.96).
  Growth measured with callgrind over 180 families: all linear except nested `<a extends{[..]:b}?c:d>e` and `([([a])])` in types, which are quadratic like in `rdt`.
- Stack: `rdt` overflows 8 MB at 22,000 to 130,000 levels. `rat` reads a million levels and more of 33 of 48 nestings (calls, groups, arrays, objects, functions, classes,
  blocks, elements, most types); the rest recurses like `rdt` and ends at 25,000 to 100,000 levels (`async(a)`, `(a):b=>c`, `a<b`, `<a>b`, `yield a`, patterns `[a]=b`, `new a`).

## Bugs in shared material

Unmodified lab-ts; "v5" means with its fallback, which is a copy of `rdt`. Smallest inputs; oxc_parser agrees with the verdict I call right.

1. TypeScript, `rdt`, v5, v5m accept `async(a=1=a)=>a`, `async(a=++{})=>a`. When the arguments of `async(` fail, `async_expr` sets `known` to the place of the error and reads
   parameters; `default` trusts the link of a `=` in front of `known` although its value reaches past the error, which is forgotten.
2. TypeScript, `rdt`: the verdict depends on the file before. `async ({ [ = ]: a }) => 1` is accepted if the buffer still holds the links of `async ({ [ b ]: a }) => 1`: `close`
   returns before it links the bracket when its closer is missing, `computed_key` reads the old link.
3. TypeScript, `rdt`, v5, v5m accept two lists of type arguments in `interface a extends b<c><d>{}`, `class a implements b<c><d>{}`: `qualified` has taken the first, `heritage` takes another.
4. TypeScript, `rdt`, v5, v5m accept `a<{[b:c]:{[{}=a]:a}}`. An attempt that fails (type arguments, `infer a extends`) leaves `known` behind; what lies in front counts as read.
5. JavaScript, `rdt` and the fallback refuse `a=function(a=function(){}){}.a=a`. `function_start` takes the parameters of an inner function for those of the outer. (Also found by attack.)
   With types also `[function<a=(b=function(){})=>c>(){}.d]=e`; attack's patch does not cover that and breaks `for(g of function<x=(y:{a:b})=>unknown>(){}[d]??=c)a`. lab7 is right.
6. TypeScript, `rdt` refuses `a?import(<a>()=>a):a`: the arguments of `import(` inherit the middle of the conditional. (Also attack.)
7. TypeScript, `rdt` refuses `(class<a extends{[a()as a]}>{}.a=a)`: `in_front_of_as` looks into type parameters.
8. TypeScript, `rdt` refuses `[class a implements b,c{}.d]=e`, `[function<a,b>(){}.c]=d`: `element_end` stops at their commas. (Also attack.)
9. TypeScript, `rdt` refuses `function f(a):asserts a<newline>is b{}`, `@a.#b class c{}`, `class a{set b(@c d);}`; in TSX it takes `a<b><newline><c/>` for type arguments. (All attack.)
10. Lexer: a run of more than 65 `>` that closes type arguments is split at its front only, the rest comes as `>>>`: `let x: a<a<...b>>...>` with 66 levels is refused by
    every parser (oxc_parser with its own lexer accepts it). With a space after every tenth `>` 200 levels work. In `gt_run_split`; I have not looked for the line.
11. Lexer: time grows with the square of the depth of open `<`: 30,000 levels 0.13 s, 60,000 0.46 s, 120,000 2.0 s (the parser 1 ms). From the context walk (`walker.rs`) that starts anew for every run of `>`.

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

- Simulated on src (`scripts/cost.sh`, model: 0.231 cycles per instruction + 33 per misprediction; it hits the measured times of all parsers within a few percent):
  `rat` 19.3 instructions and 0.328 mispredictions per token, `rdt` 38.8 and 0.398, `v5m` 39.5 and 0.163. **70% of rat's time is misprediction**, two thirds of
  it in the jumps from step to step. tsx: 18.7 and 0.312; dts 23.4 and 0.234; corpus/x 14.9 and 0.227.
- By event, mispredictions per 100 tokens of src: `(` of a call 3.5, closers 2.3, `;` 1.6, commas 1.2, ends of statements 0.9, blocks 1.4, `if` 0.5. This is what follows
  what in the program, not something the code could avoid.
- Types: the same code with all types removed costs `rdt` 22.09, `v5m` 12.41, `rat` 13.35 cycles per token. From that every token of type syntax costs about 20 cycles in
  `rat`, 20.6 in `rdt`, 26.6 in `v5m`. On types the design gains nothing over plain recursive descent, on the rest 1.64 times.
- By size of the file (src; rdt / v5m / rat): under 1.5 KB 24.87 / 28.52 / 20.12; 1.5-4 KB 24.26 / 21.72 / 18.63; 4-12 KB 23.62 / 17.49 / 16.64;
  12-40 KB 22.61 / 14.75 / 15.01; above 21.72 / 14.26 / 14.76. `rat` wins the small files, `v5m` the big ones. dts: `rat` wins every size against `v5m`, by 1.75 to 1.47 times.
- What runs untimed before every parse (src; rdt / v5m / rat): nothing 22.21 / 17.17 / 15.70; memory touched 21.73 / 16.69 / 15.29; another file
  21.64 / 16.36 / 15.09; the same file 14.19 / 12.29 / 9.54. So 6 of rat's 15.7 cycles are branches that the processor meets for the first time.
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

- **The language is lab-ts's, not lab7's.** Against agent attack's list of 189 programs (`t/known.txt`) `rat` and my `rdt` agree everywhere; both still differ from oxc in 45 that are
  not the lexer's fault, all closed in lab7 since. By number in attack's report: 12 `declare import a=b.if`; 13 `export@a class b{}`; 14 `import.defer(a)`, `import defer * as a from 'm'`,
  `new@a class{}`; 21, 31 `if(a)global{}`, `if(a)interface as{}`; 24 `async(a=[@a class{}.a=a]=a)=>a`; 26 `declare<newline>using as<newline>{}`; 35 imports in a namespace; 36 `if(a as number<b){}`;
  37 `[a as b]=c`; 38 `declare let {a}`; 39 `():({a:string;b:number})=>y`; 40 `export default interface<newline>a{}`; 42 `@a!.b class c{}`; 43 `declare module"m"<newline>with<newline>(a);`;
  48 `class a{set<newline>@b c}`; 49 `class x extends <a>-b{}`; 50 `class a{get b(this:c){}}`.
@@LAB7@@
- One machine (Sapphire Rapids class). No measurement on Zen 3. AVX2 only.
- `become` and `preserve_none` are nightly features; without them this design does not exist in Rust.

## How to reproduce

- `scripts/b.sh cmp project` builds from a snapshot of `src`; `scripts/c.sh` compares all corpora; `scripts/gb.sh; scripts/gens.sh <seed>` is the generator suite (an hour);
  `scripts/fb.sh; scripts/f.sh <seconds> <seed> [languages]` fuzzes (`SWAP=1`, `WALK=1`, `JOIN=1`, `STALE=1`), `scripts/rest.sh <seed>` runs the other modes and the held-out packages, `scripts/asan.sh` AddressSanitizer.
- `scripts/v.sh <language> <text>` prints the verdicts of `rdt`, `rat` and oxc_parser. `scripts/grow.sh all v5` (`v5` stands for `rat`) measures growth, `deep limits|growth` in `gen` depth and exponential time.
- `scripts/p.sh` is an accepted timing run, `scripts/shuf.sh`/`ps.sh` do it over several orders of the functions, `scripts/both.sh` with `ta` and lab7. `scripts/bp.sh`, `cost.sh`, `costdiff.py`: simulated
  instructions and mispredictions by line, function or step. `scripts/sizes.sh`, `warm.sh`: by size of the file, by what runs before.
- `cd bugs; cargo run --release` shows bugs 1-4 on lab-ts. Raw outputs: `t/log/final.*`.
