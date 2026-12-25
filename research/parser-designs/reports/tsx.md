# Does the skeleton survive TypeScript and JSX? (agent "tsx", work in progress)

## Setup
- Lab copy in this folder, synced with the lab of 06:08 (hashbang, late, ended fixes). `cmpall` on the copy: rd, rdl, v3 agree on all 3,954 files.
- Corpus (`corpus/`, made by `scripts/fetch.sh` + `scripts/select.py`, npm packages, never executed): 8,901 files.
  src 4,587 files / 3.71 M tokens (.ts sources), tsx 1,258 / 0.77 M (.tsx sources), dts 3,056 / 1.32 M (.d.ts).
- `oracle/` turns oxc_parser's AST into the tape a parser should write (role and link of every token).
  It explains every token of 8,900 of the 8,901 files (the last one is a lexer bug, below) and of 964 JavaScript files,
  where rd and v3 agree with oxc on all 5.56 M tokens. oxc is never timed.
- Tools: `EXT=ts oracle/target/release/oracle self|check|stats|angles <paths>`.

## Facts measured so far (per 1,000 tokens; src / tsx / dts)
See stats_src.txt, stats_tsx.txt, stats_dts.txt.
- tokens inside types 177 / 97 / 675; of these in a region of a value frame 43 / 19 / 99.
- annotations 32 / 15 / 93; type argument lists 10.6 / 6.8 / 32; `as` 1.9 / 1.1 / 0; conditional types 0.5 / 0.1 / 2.1.
- `<`: a token-level scan plus a follower rule (src/angles.rs) agrees with oxc on all 110,554 `<` of the corpus and on all
  `<` of 640 accepted adversarial fixtures.
- `?`: the next token tells optional marks from conditionals except for `name?(`: 0.018 / 0.014 / 0.16 per 1,000.
- `:`: closes a conditional exactly if one waits in its frame; exceptions (return types inside a conditional's middle): 8 in 5.8 M tokens.

## Lexer bug found
`function f<\n  const Id,\n  RM = A<B<C>>\n>(id: Id) { return 1 }`: a `const` type parameter at the start of a line is taken for the
start of a `const` declaration (context/anchor.rs), so `>>` stays one token. Seen in effect-4.2.2 src/reactivity/AtomRpc.ts line 159.

## rdt: recursive descent with TypeScript and JSX (baseline)
`scripts/mk_rdt.py` derives src/rdt.rs from rd.rs, src/rdt_types.rs has types, declarations and JSX. Same tree as oxc's AST (every role and
every link of every token) on src 4,586 of 4,587 files, tsx 1,258 of 1,258, dts 3,055 of 3,055 accepted files, and on 1,011 of the 1,018
adversarial fixtures the converter explains (13 refused, 0 differ). The one refused corpus file is the lexer bug.

## Design of the skeleton for TypeScript (vt), decided from the counts above
- `<`: src/angles.rs marks type lists before the scan; they are then ordinary brackets.
- `? :` cannot be decided in the scan any more (`) :` is a return type 5.9 times per 1,000 tokens). Depth counts real brackets only; a `?`
  finds its `:` in the opener loop (first `:` of the frame, 2.4 searches per 1,000 tokens) and raises the depth of the middle.
- A type annotation is a region of its frame with context TYPE. Its end is one search in the level lane.

## Baseline timings (accepted `perf` runs, `project`: each file parsed once per round; cycles per token of the parse stage)
| corpus | files / tokens | rdt | rdtl (lean) | lexer |
|---|---|---|---|---|
| corpus/src (EXT=ts, 9 rounds) | 4,546 / 3,709,666 | 21.95 | 21.66 (1.02x) | 33.0 |
| corpus/tsx | 1,254 / 768,955 | 19.89 | 19.15 (1.04x) | 35.6 |
| corpus/dts | 2,986 / 1,322,599 | 14.13 | 14.04 (1.00x) | 49.2 |
JavaScript corpus/x (5 rounds): rd 19.93, rdl 19.54, v3 11.28 (1.78x), rdt 19.93 (1.00x), rdtl 19.25: TypeScript support costs recursive descent
nothing on JavaScript.

## vt (src/vt.rs, src/vt_tables.rs): first complete version, 07:50
Checked against oxc's AST: roles of all tokens and the links the lean tape stores (DERIVE=0).
- src: same 4,586 of 4,587 files (3,709,862 tokens), 1 differs (the lexer bug), 0 refused.
- tsx: same 1,258 of 1,258 (768,983 tokens). dts: same 3,055 of 3,055 (1,322,853 tokens).
- oxc's own fixtures (crates, tasks, apps of the repository): 2,113 same, 8 differ, 9 refused; the 8 are `typeof super`, `await`/`yield` as names
  in scripts, HTML comments inside types, one lexer/parser disagreement.

## Held-out files (07:58)
All 34,561 TypeScript files of the 114 downloaded packages (25,660 of them never used while tuning) through vt, against oxc's AST:
first run 34,549 same, 8 differ, 2 refused (2 rejected by oxc). Of these 10, three are the lexer bug above (all in effect-4.2.2) and seven were
real gaps of the rules (`do` without braces and semicolons 2x, methods named `class`/`case` 3x, `as` on a new line in a mapped type 1x,
`keyof readonly` 1x). After fixing them: 34,556 same (19,291,965 tokens), 3 differ (the lexer bug), 0 refused.
The first number is the honest estimate for unseen files: about 1 file in 5,000 had a gap; the second is after tuning on them.

## vt on JavaScript (cmpall rd,vt)
vt refuses scripts by design (they go to v3). Modules: 1,779 same, 11 differ; the 11 are two gaps: `!` behind the head of `if`/`for` taken for a
non-null mark, and `const a = b ? "x" : "y", { c } = d`.

## First timings of vt: correct but slower than recursive descent
`TAG=tsx EXT=ts ONLY=rdt,rdtl,vt PASSES=vt ROUNDS=9 perf target/release/project corpus/<c>`; cycles per token of the parse stage.
| corpus | rdt | rdtl | vt | vt against rdt |
|---|---|---|---|---|
| src (host 1.08x slow) | 21.74 | 21.07 | 25.82 | 0.83x (0.79-0.89) |
| tsx | 19.96 | - | 24.63 | 0.81x (0.80-0.82) |
| dts (host 1.11x slow) | 14.18 | - | 34.14 | 0.41x (0.41-0.42) |
Passes on src: prepare 4.48, scan 2.41, brackets 1.56, ends 1.15, openers 9.47, roles 4.68, operators 1.34, marks 1.20, patches 0.70.
With a trained predictor (WARM=run) on src: rdt 12.77, vt 19.17; only files over 60 KB: rdt 19.75, vt 23.32.
