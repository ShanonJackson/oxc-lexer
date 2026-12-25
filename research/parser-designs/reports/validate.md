# validate: what does complete validation cost the skeleton parser?

Status: work in progress (this file is updated as results arrive).

## 1. What v3 does not check (first characterisation)

`fuzz/target/release/mutate v3v 20 1` on v3 with only three hang fixes (below); output in first_v3.txt.
Mutants of 1,199 statements cut from the corpus, lexed again, compared with `rd` and with oxc_parser.

| | mutants |
|---|---|
| tried | 2,221,568 |
| lex without error | 2,194,213 |
| refused by `rd` | 1,855,277 |
| refused by oxc_parser | 1,859,432 |
| valid (both accept) | 334,705 |
| accepted by v3 | 1,352,712 |
| **accepted by v3, refused by `rd`** | **1,015,206** (55% of what `rd` refuses) |
| accepted by v3 and `rd`, refused by oxc_parser | 4,027 |
| accepted by all, but v3 builds another tree | 516 |
| valid, refused by v3 (falls back) | 1,226 |

v3 as it stands does not terminate on some invalid input:
- the depth test is a signed compare, so depth -1 (255) passes: `} from './x' export yield {`
- `callee` looks for a class body that need not exist: `new class ( a ) ;`

## 2. `v3v`: v3 with validation (src/skelv.rs, tables in src/vt.rs, boxes in src/vtc.rs)

Principle: every token is checked against an exact relation `legal(state, class, frame)`. The state is what stands in front
of the token, exact enough that the relation decides everything a frame's grammar can decide locally. What the relation
cannot see (matching brackets, line breaks, targets, statement structure) has its own check. Doubt means refusal, and a
refused file goes to `rd`.

First version, relation looked up token by token in scalar code (correctness before speed):

| check | result |
|---|---|
| corpus (3,954 files, 21.0 M tokens) | all accepted, 0 trees differ, 0 refused |
| hand-written cases (fuzz/cases, 5,757 programs) | 0 false accepts, 0 wrong trees |
| all sequences of 2 tokens out of 99, in 53 contexts, with every line break position | 4.2 M programs, 0 false accepts |
| all sequences of 3 tokens, same contexts | 514 M programs (504 M lex), 496 M refused by `rd`; **0 false accepts**, 9 wrong trees (fixed since) |
| random mutants | see section 4 |

`rd` itself turned out to be wrong on one valid program family: `yield of` (it takes `of` for the end of the operand).
v3v and oxc_parser accept it.

## 3. Timing log (all through tools/perf, `project corpus/x`, median of paired ratios, cycles per token)

| version | rd | v3 | v3v | v3v against rd | v3v passes (scan, brackets, openers, roles, neighbours, operators, marks, patches) |
|---|---|---|---|---|---|
| 1: boxes in `roles`, list of the rest | 19.84 | 11.44 | 14.41 | 1.38 (1.34-1.41) | 2.35 1.80 2.58 2.35 1.59 1.46 2.21 0.04 |
| (v3 for comparison) | | | | 1.74 (1.68-1.77) | 2.27 1.71 2.36 2.11 - 1.41 1.28 0.06 |
