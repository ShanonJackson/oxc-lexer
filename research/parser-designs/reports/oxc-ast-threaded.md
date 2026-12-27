# Recursive descent in steps that tail-call each other, writing `oxc_ast`

The crate `ast/threaded`: JavaScript, JSX, TypeScript, TSX and `.d.ts`. About 9,400 lines, needs `become` and the calling convention `rust-preserve-none` (`RUSTC_BOOTSTRAP=1` or a nightly
compiler). Cycles are those of the parse stage per token on a Xeon with 2.8 GHz (3.4 under load), every file seen once. The memory of that machine was at times twice as slow as at its best, so only
compare numbers of the same line.

## How it works

1. **Comments** are cut out of the lexer's output, and those that say something (`#__PURE__`, `@__NO_SIDE_EFFECTS__`) are remembered.
2. **Leaves.** Every name, number, string and template becomes a node of 32 bytes, 2,048 tokens at a time, just in front of the third part. Names come out of the lexer hashed, so this is copying.
3. **Lanes.** For every token: the class of what stands behind it (two bytes), and its leaf (eight bytes). Shuffles with AVX2 make them, and tokens that decide nothing are skipped here.
4. **Steps.** One small function for each pair of place and class, 9 arguments, all in registers: the lanes, the spans, the position, the next event, the stack of open operators and brackets, the
   table of the place, and where the next node goes. A step writes its node and jumps to the next step through the table. Types, declarations and everything rare are ordinary functions that a step calls.

Nodes are written from the end of a block towards its start, like the arena of oxc wants it. A node whose end is not known yet is written at once and gets the end later.

## What the time goes to

| cycles per token | JavaScript | TypeScript | `.d.ts` |
|---|---|---|---|
| comments, leaves, lanes | 15 | 10 | 14 |
| steps | 19 to 22 | 22 | 27 |

| per token | tail-calling | conventional (`ast/descent`) |
|---|---|---|
| instructions, JavaScript | 50 | 58 |
| instructions, TypeScript | 58 | 60 |
| wrongly predicted jumps, TypeScript (simulated, two predictors) | 0.36 and 0.31 | 0.42 and 0.36 |
| fresh memory for the tree | 37 bytes | the same |

The steps alone take 19 to 22 cycles, nodes included. The automaton for JavaScript needs 15.8 for its flat lanes on the same machine. Whoever makes `oxc_ast` from those lanes has 3 to 6 cycles left
per token before this parser is faster.

## What made it faster

| change | gain |
|---|---|
| lanes that use the same memory again and again: 4,096 tokens, mapped several times in a row, so that no code has to know about the end | JavaScript 8 %, minified 12 %, TypeScript 1 to 3 % |
| prefetching the memory that the nodes will need, 1,024 bytes ahead | 5 % on files above 60 KB; with the lanes, too, 8 % |
| leaves and lanes made in stretches just ahead of the steps, not for the whole file at once | with the two above. Only large files gain |
| each step looks up the next one first and does its work afterwards, so that a wrong guess is noticed earlier | JavaScript and TypeScript 2 %, nothing measurable elsewhere |
| making leaves in batches, with sizes of names from a table | leaves 1.4 to 1.6 times as fast |

**Large files lose time to memory only.** The same 555 modules take 29.9 cycles per token as single files and 44.4 when they are put together to files of 500 KB. Large pages help every design, `oxc_parser`
surely included: with `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` the same parser takes 15 % less there, together with the prefetching 19 %.

## What did not

| change | result |
|---|---|
| a tenth argument, the token where the operand at hand began | nothing. Fewer loads, but one register less |
| types like `string` use their leaf as their node | 2 to 3 % slower: a size that depends on data costs more than the memory it saves |
| stretches of 512 or 1,024 tokens | nothing |
| counting the memory for leaves exactly in advance | nothing |
| leaves made by the steps, no pass of their own | not built. In the conventional parser it saves 3 % on JavaScript, 2 % on TypeScript, 17 % on `.d.ts` |
| `opt-level` 2 and `s` | nothing, and slower |

## Where it loses

On `.d.ts` files the conventional parser is faster. Nearly everything there is a type, types are read by ordinary functions in both parsers, and this one pays for its lanes and for leaves of words that
turn out to be no names (`string`, `readonly`, `declare`: 12.6 in 100 tokens, 4.2 in `.ts`, 0.4 in JavaScript).

## Things to know if you build one

* **Eleven arguments are the limit.** With twelve integer arguments `become` through a function pointer is compiled wrongly without a warning (rustc 1.100.1, LLVM 23.1.5): the last one travels in `rax`, and
  the address of the jump goes there, too. `tools/twelve-arguments.rs` shows it.
* **Reading on trial** is where the bugs were. Arrow functions, type arguments and JSX in TypeScript have to be undone sometimes: the stack, the lanes that were overwritten, nodes that got their end already,
  comments that had been applied. With lanes that are reused, what has been read may be gone when it is needed again; `ast/threaded` with the feature `checks` looks for that.
* **How they were found.** Real files showed the first ones and then none for a long time, while there still were dozens. Those came up in short programs from the grammar (all pairs of constructs, comments in all
  places), in programs put together until they were longer than a stretch, in damaged pieces of real files, and in lists of every word and every operator in every place.
