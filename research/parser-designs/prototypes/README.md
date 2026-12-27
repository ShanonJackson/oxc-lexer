# Every design that was tried

The parsers worth using are one level up (`automaton/`, `joined/`, `threaded-ts/`, `threaded/`, `descent/`). This folder keeps the ones they
grew out of and the ones that lost, as they were at the end of each investigation. They are here because the code says more than a report about why
something failed, and because parts of them may win in another setting: other processors, other trees, a lexer that hands over something else.

All of them read `oxc_lexer`'s tokens and write a flat tree. Numbers are cycles per token of the parse stage on the machine of the time (a virtual
Sapphire Rapids, JavaScript from npm packages), each from a run together with `rd`, the first recursive descent, which needed 19.4 to 20.5.

| folder | design | where | cycles | outcome |
|---|---|---|---|---|
| `first-automatons` | table automaton with one stack array indexed by depth, one stream | `src/vpa` | ~11 | the start of everything that won |
| | the same, 8 places of the file in turn | `src/auto.rs` | 7.6 | became `automaton-5` |
| | "skeleton": SIMD passes find brackets, then roles from neighbours, no walk at all | `src/skel.rs`, `skel2.rs`, `skel3.rs` | 11 | `skeleton` went on with it |
| `skeleton` | the same idea taken to its end, with class numbers found by a solver so that every set is a rectangle | `src/skel4.rs` to `skel7.rs`, `solver/` | 7.0 | fast, but it cannot refuse invalid programs without costing as much as an automaton |
| `bit-planes` | the SIMD passes on bit planes instead of bytes, 256 and 512 bits wide | `src/bits.rs`; `auto/`, `pda/` for automatons | 9.9; 7.2 to 7.5 | logic is cheap, getting into planes and back is not: a tie with bytes |
| `bracket-automatons` | the automaton with the lexer's kinds as columns, in chunks that stay in the cache | `src/pda` | 7.6 | became `joined/`'s `pda`, the page's `single` |
| `windows` | automaton steps over whole words of up to 8 tokens, found by hash in a dictionary learned from other code | `src/wordy.rs`, `dict*.bin` | 12.2 to 14.6 | slower than single steps, and would be with a perfect dictionary |
| `automaton-5` | the automaton for JavaScript, TypeScript and JSX, with angle brackets settled before it runs | `src/auto.rs`, `angles.rs` | | became `automaton/` |
| `typescript-first` | an automaton for TypeScript made separately, for comparison | `src/ta` | | close behind `automaton-5`; its test programs went into `generator/cases.txt` |
| `descent-variants` | twelve steps from ordinary recursive descent to tail calls: `rx`, `ry`, `rm`, `rz`, `rk`, `ra` | `src/r?.rs` | 10.4 (`ra`) | `ra` became `descent/`'s, and the base of `threaded-ts/` |
| | descent over operators that SIMD has settled before (`rh`, `ri`, `rj`), two events per jump (`rb`, `rp`), looking ahead (`rc`) | | 10.5 to 13 | nothing gained over `ra` |
| `stable-tail-calls` | `ra` without unstable features: ordinary calls that the compiler turns into jumps, `asm!`, or a loop; made by scripts | `gen/`, `final/` | 11.1; 11.6; 14 | `final/` became `threaded/` |
| `lanes-as-tree` | what a compiler does with the flat tree: typed access, visitors, scope analysis, printing, lint rules, and three ways to turn it into `oxc_ast` | `src/tree.rs`, `scope.rs`, `print.rs`, `build.rs`, `linear.rs`, `bulk.rs` | | `../reports/consume.md` |
| `against-oxc` | compares a flat tree with `oxc_parser`'s token by token | `src/oracle.rs` | | found most of the early mistakes |
| `branch-simulator` | counts mispredictions with a model of a modern predictor, under valgrind | `trace.c`, `predict.c` | | the page's numbers on mispredictions |

The reports with everything measured and everything that failed: `../reports/skeleton.md`, `bitplane.md`, `vpa.md`, `theory.md` (`windows`),
`rdmax.md` (`descent-variants`), `stable.md`, `tsx.md` (`typescript-first`), `consume.md` (`lanes-as-tree`), `oracle.md` (`against-oxc`), and
`NOTES.md` for `first-automatons` and `automaton-5`.

**Use them as reading matter, or with care.** The mistakes found later (wrong trees for rare programs, invalid programs that pass) were fixed in the
parsers one level up only. Several folders contain copies of the same early files, because every investigation worked on a copy of its own.

## Building

Every folder is a crate of its own that finds `oxc_lexer` in this repository:

```bash
cd research/parser-designs/prototypes/skeleton && RUSTC_BOOTSTRAP=1 cargo build --release
```

The programs in `src/bin` take files or folders with `.js`, `.mjs` and `.cjs` files as arguments (`target/release/bench some/folder`); `../tools/fetch.sh`
gets files like the ones used. The table automatons make their tables when they start, which takes a moment. The tools in `descent-variants/tools` that
read traces need `RDMAX` (the folder of the crate) and `S` (a folder with `corpus/`) set.
