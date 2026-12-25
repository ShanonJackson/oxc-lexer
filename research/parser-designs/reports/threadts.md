# threadts: threaded recursive descent for TypeScript and JSX (`rat`)

State: v1 and 2a complete and identical to `rdt`; 2b (classes, type parameters, imports, exports, JSX as steps) being verified.
This file is kept up to date while working.

## Set-up

- Copy of lab-ts (HEAD bafc252) in this folder; `src/ra.rs` and `src/ra_roles.rs` are copies of rdmax's `ra`, unchanged but
  for one `use`, so that `ra` runs in the same binary (for timings only: other role numbers, less strict than `rdt`).
- `src/rat.rs` is the new parser, `rat` in `all()`: first pass, steps and tables. `src/rat_rest.rs`: rare constructs written for it.
  `src/rat_same.rs`, `src/rat_types.rs`: functions of `rdt` taken over by `scripts/mk_rest.py`.
- `scripts/b.sh cmp project` builds, `scripts/c.sh` compares all corpora, `scripts/fb.sh; scripts/f.sh <s> <seed>` fuzzes.
- `fuzz/src/bin/diff.rs`: own fuzzer. Unlike `mutate` it counts every difference of the verdict in both directions, starts the
  output with garbage (stale links show), and `STALE=1` checks `rdt` against itself on garbage.
- `v1/`: first complete version, JavaScript as steps, everything else through functions.

## Bugs in shared material (demonstrated with the unmodified lab-ts: `cd bugs; cargo run --release`)

1. TypeScript: `rdt`, `v5` and `v5m` accept `async (a = 1 = a) => a`, `async (a = ++{}) => a`. oxc_parser refuses.
   When the arguments of `async (` fail, `async_expr` sets `known` to the position of the error and reads the parameters. `default`
   trusts the link of a `=` in front of `known` although its value reaches past the error: the error is forgotten.
2. TypeScript: the verdict of `rdt` depends on the file parsed before. `async ({ [ = ]: a }) => 1` (a syntax error) is accepted if
   the output buffer still holds the links of `async ({ [ b ]: a }) => 1`. `close` returns before it links the bracket when the
   closer is missing, `computed_key` then reads the old link because the `[` lies in front of `known`.
Fixed in my copy of rdt.rs (two places, marked "threadts:"), which is the reference for all checks here.

## Correctness of v1

- `cmp rdt,rat`: js+min+small+x 3954 files, src 4586, tsx 1258, dts 3056: all the same; the one file `rdt` refuses is refused.
- `diff`: 10-16 million mutants in each of js, jsx, ts, tsx, dts: no difference.

## Timings

v1, `project`, cycles per token (median), all in the same run per corpus:

| corpus   | rdt   | rat v1 | v5    | v5m   | ra    |
|----------|-------|--------|-------|-------|-------|
| src      | 21.68 | 16.90  | 17.78 | 16.79 |       |
| tsx      | 19.18 | 15.73  | 16.15 | 14.76 |       |
| dts      | 14.78 | 17.20  | 21.96 | 20.96 |       |
| corpus/x | 19.69 | 11.16  | 9.31  | 8.37  | 10.73 |

## How often constructs occur (per 1,000 tokens, `bin/stat`, roles written by `rdt`)

See `st.src.txt`, `st.tsx.txt`, `st.dts.txt`, `st.x.txt`. The most frequent in src that JavaScript does not have: TREF 59,
ANNOT 32 (60% of them with a type of one token), TARGS 10.7, TUNION 6.3, EXPORT 6.4 (JavaScript bundles 0.2), OPT 5.5,
MOD 4.9, import statements 5.3 (tsx 9.2) with about 7 tokens each, TINDEX 2.8, TPARAMS 2.2, TAS 2.1, TOBJECT 1.9, TARROW 1.9.

## Where v1 lost its time

- By size of the file (src; rdt / v5m / rat, cycles per token): under 1.5 KB 24.94 / 28.79 / 22.82; 1.5-4 KB 23.04 / 20.87 / 19.67;
  4-12 KB 22.38 / 16.61 / 17.52; 12-40 KB 21.53 / 14.12 / 16.03. `rat` wins the small files, `v5m` the big ones.
- `WARM` (what runs untimed before every timed parse; src, rdt / v5m / rat): nothing 22.00 / 16.78 / 16.73; the file's memory touched
  21.74 / 16.60 / 16.93; another file parsed 19.86 / 15.09 / 15.34; the same file parsed 15.29 / 14.91 / 11.91. So of 16.7 cycles of
  v1 1.4 are cold code and tables, 3.4 more are branches nobody can have learned yet, 11.9 remain when everything is learned.
- callgrind (src): 26.0 instructions per token against 38.3 of `rdt`; 8 of them in functions for types, parameters and members.

## 2a: types, parameters, functions, interfaces, aliases as steps (`v2a/`)

`rat_steps.rs`: tables for types (`:` `<` `[` `(` places), one frame for all functions, parameters, members of interfaces.
Identical to `rdt` on all corpora; fuzz seed 12: 4.2 M ts, 5.4 M tsx, 4.8 M dts, 5.3 M js, 4.7 M jsx mutants, no difference.

| corpus   | rdt   | v5m   | rat 2a        | ra    |
|----------|-------|-------|---------------|-------|
| src      | 21.79 | 16.48 | 15.90 (1.37x) |       |
| tsx      | 20.88 | 17.80 | 16.65 (1.26x) |       |
| dts      | 14.20 | 20.14 | 14.87 (0.95x) |       |
| corpus/x | 20.19 | 8.67  | 11.40 (1.77x) | 11.09 |

Simulated (rdmax's bpsim, every 6th file; instructions, then mispredicted branches per token by the simulator's two models):

| corpus | rdt               | rat 2a            |
|--------|-------------------|-------------------|
| src    | 38.8, 0.392/0.343 | 22.9, 0.343/0.289 |
| tsx    | 36.5, 0.375/0.323 | 23.2, 0.342/0.284 |
| dts    | 29.1, 0.237/0.213 | 30.4, 0.249/0.223 |

So on declaration files 2a executed more instructions than recursive descent: classes and type parameters still ran through functions.
