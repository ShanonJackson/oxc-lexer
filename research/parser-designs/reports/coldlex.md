# coldlex: where the lexer's cycles go when every file is seen once

All times are core cycles per token from accepted `perf` runs. "Once" means every file once per round, as `project` does it. "Loop"
means the file was lexed 4 to 40 times right before. x and js are JavaScript, min is minified, src, tsx and dts are the TypeScript corpora.
Where a value has a range, the binary was linked several times with its functions in random order (`--shuffle-sections`); the value
is the median of these layouts, the range the lowest and the highest of them. One layout proves little: identical code moves by 2-5%.

## 1. Short answer

1. **The numbers are right.** 28-32 cycles per token on x, 32-38 on src, 34-36 on tsx, 48-53 on .d.ts. "About 15" is a mid-sized JavaScript file in a loop.
2. **A loop hides 12-16 cycles per token on TypeScript.** 9-12 of them are mispredicted branches (the loop lets the predictor learn the file by heart), 1-7 are source text that isn't in the cache yet. On x a loop hides about 7, half and half.
3. **Most of the cost is not hidden at all**: the instructions take 21-23 cycles per token, 35 on .d.ts. About half of that is going over every 64 bytes of source five times, comments included. x has 5 bytes per token, src 7.6, .d.ts 12.
4. **Five small patches** (`patches/`, 466 lines added, 168 removed) make the lexer faster on code seen once, with identical output: x 14% (21% when the host's memory is slow), js 8%, min 10%, src 12%, tsx 6%, .d.ts 13%.
   Lexer and `v5` together gain 4-9%, x 10-16%. In loops over single files the corpora gain 2-11%.
5. **They cost something in two places**: files under 1 KB lose 2-5% in a loop (seen once they gain or stay the same), and `v5` runs 0.2-0.4 cycles per token slower behind the patched lexer on TypeScript, which I can't explain. The gains above include that.
6. **A bit per token for line breaks is not worth it**: it costs the lexer 1.4-2.1 cycles on TypeScript and saves `v5` 0.5-1.0. On JavaScript it wins 0.2 cycles.

## 2. The numbers are right, and what loops hide

`project`, lexer line, unmodified crate (out/confirm1.txt, one run each): x 31.6, js 29.1, min 16.1, TS src 32.1, tsx 34.8, .d.ts 47.8
cycles per token. My own harness (`w/bench/src/bin/cold.rs`, no parser in between) gives 25-30 on x, 31-38 on src, 34-36 on tsx,
48-53 on .d.ts. The spread on x is the host: its memory is 1.5 to 2 times slower at some times than at others, and x is read
from memory (section 4).

Same files, same run, different state of the machine (out/modes1.txt):

| corpus | bytes per token | seen once | source in L2 first | source just copied, as after reading a file | source flushed | same file lexed once before | loop |
|---|---|---|---|---|---|---|---|
| x (JS) | 4.97 | 26.3 | 23.7 | 24.9 | 28.0 | 22.4 | 25.8* |
| src (TS) | 7.57 | 35.5 | 31.7 | 31.7 | 38.0 | 25.8 | 22.2 |
| dts | 12.06 | 53.5 | 49.9 | 50.5 | 63.7 | 42.5 | 37.3 |

(* Half of x's tokens are in 18 files of over 1 MB. For those a loop is no faster than the first pass: the file is as big as L2.)

By file size, x, seen once -> loop: under 1 KB 50 -> 29, 1-2 KB 35 -> 21, 2-4 KB 30 -> 19, 4-8 KB 31 -> 20, 8-16 KB 28 -> 17,
16-32 KB 27 -> 17, 32-64 KB 23 -> 15, 64-128 KB 19 -> 13, 128-512 KB 24 -> 21, 0.5-2 MB 23 -> 25, over 2 MB 31 -> 32.
So "about 15" is a mid-sized JavaScript file in a loop. TypeScript in a loop is 21-23, .d.ts 35-37.

A loop hides two things: the branch predictor learns the file by heart (one earlier pass over the same file already saves 10 of 35
cycles on src and 11 of 53 on .d.ts), and the source is in the cache.

## 3. Where the cycles go

Three states of the machine, both lexers, all in the same runs, 6 layouts (`run18.sh`, out/attr.txt): every file seen once; the same with the source read into the cache before the clock starts; and the file lexed
4 to 40 times right before. Instructions and mispredictions, once and in a loop, come from a simulator (`run19.sh`). Cycles per token, original -> patched:

| | x | src | tsx | dts |
|---|---|---|---|---|
| **seen once** | **29.9 -> 23.9** | **37.8 -> 30.3** | **34.9 -> 32.0** | **50.9 -> 43.3** |
| source not in the cache yet | 3.8 -> 1.2 | 6.6 -> 1.7 | 0.9 -> 0.5 | 2.1 -> 0.7 |
| mispredicted branches | 5.5 -> 4.0 | 9.6 -> 7.9 | 11.4 -> 9.4 | 14.0 -> 9.9 |
| instructions | 20.6 -> 18.7 | 21.7 -> 20.7 | 22.5 -> 22.1 | 34.8 -> 32.7 |
| in a loop | 22.8 -> 20.4 | 22.3 -> 21.1 | 23.0 -> 22.5 | 36.5 -> 33.6 |

The instructions of the original again, split by what they do (an estimate, by their number):

| | x | src | tsx | dts |
|---|---|---|---|---|
| going over every 64 bytes of source, comments included | 9.2 | 11.2 | 10.6 | 17.2 |
| per token: openers, strings, comments, operators, keywords, spans, values | 11.3 | 9.8 | 11.0 | 16.3 |
| per file (begin, misc_post, finish: 500-650 cycles) | 0.15 | 0.7 | 0.9 | 1.3 |

So of the gap between "once" and "loop", mispredictions are the larger part on TypeScript (8-12 cycles) and the unread source the smaller one. On x it is about half and half.

How the rows were found:
- **Source not in the cache**: first line of the table minus the same run with the source in the cache. It depends on the host: on src I have seen 1.0 to 6.6 cycles, on x 2.6 to 6.
- **Mispredictions**: their number from the simulator times their price. The simulator (`bpsim` of the rdmax agent) says 15.7 / 30.0 / 30.4 / 44.3 per 100 tokens for the original seen once and 1-6 in a loop (x 12, because half of
  its tokens are in files too large to learn). I checked its counts with the stopwatch for 29 branches (section 5). The price is what "once" costs more than "loop", with the source in the cache both times, per misprediction less: 32 cycles on src, 37 on tsx, 32 on .d.ts.
  For x I took 35, since the simulator's count in loops is too uncertain there.
- **The price, checked a second way** (`w/bench/src/bin/price.rs`, out/price.txt): a branch that is taken at random is put next to a real one; the control runs the same instructions but its branch is never taken. One misprediction costs, on x / src / tsx / dts:
  in the search for an opener 21 / 28 / 36 / 35 cycles, where the opener is told apart 45 / 46 / 51 / 49, in coalesce 47 / 38 / 38 / 32, in compress 25 / 30 / 33 / 25. The noise is about 5. According to the simulator
  these values are 7-10% too low in three of the places (the random branch is guessed a little too often) and 12% too high in the second (its neighbours miss more often).
  So a misprediction in this lexer costs 25 to 50 cycles, not the 15-20 one usually reads. I assumed 22 at first, and was left with 5-6 unexplained cycles on tsx and x. The probable reason is that the next steps need the outcome,
  so nothing useful runs ahead of it; I did not test that.
- **Instructions**: what remains. That makes 0.21-0.23 cycles per instruction on TypeScript and 0.26 on x, where large files don't fit into L2 (section 8). The number is similar for all corpora, which speaks for the split.

**The code itself** is one more cold cost that neither the table nor a loop shows: a parser that runs between two files throws the lexer's code out of the 32 KB L1 cache. With the code evicted before the clock starts (out/code2.txt, three runs), a file costs
550-780 cycles more on src, 600-740 on tsx and 320-480 on .d.ts, that is 0.7-1.2 cycles per token; for the patched lexer 0.5-1.0. `project` contains this. Lexing several files before parsing them would save it.

**The lanes the lexer writes** are not a cold cost. compress and lanes_post, which write them, take 0.7 (x) to 1.2 (.d.ts) cycles more when a file is seen once than in a loop, and their mispredictions
(2.2 / 3.9 / 3.0 / 7.0 per 100 tokens) explain that. The buffers are reused from file to file, so they are in L2.

**What is inherent.** The work over 64-byte blocks belongs to the design: five stages go over each block (classify, misc_pre, carve, coalesce, compress), whatever stands in it. That is why .d.ts, with 12 bytes per token, costs so much more than x with 5.
The first read of the source belongs to whoever reads it first; in a real program that is usually the file read or the UTF-8 check. Mispredictions come from lengths that differ (strings, comments, the distance to the next opener); wider steps make them fewer,
nothing removes them.

## 4. By stage

A clock is read with fences between the stages (`w/bench/src/bin/stages.rs`, out/stages5.txt: 4 layouts, 3 runs seen once, 1 run in loops). The fences
keep stages from overlapping and add about 2 cycles per token, so the sums are a little higher than in section 2. Cycles per token of the original,
seen once / in a loop:

| stage | x | src | tsx | dts |
|---|---|---|---|---|
| classify (the first to read the source) | 6.8 / 3.6 | 8.1 / 4.6 | 5.4 / 4.4 | 10.3 / 7.8 |
| misc_pre | 0.6 / 0.5 | 0.9 / 0.6 | 0.5 / 0.4 | 1.0 / 0.7 |
| carve (strings, comments, templates, regexes, JSX, type lists) | 7.1 / 6.6 | 9.2 / 4.6 | 15.5 / 7.6 | 12.8 / 8.1 |
| coalesce (operators, numbers, keywords, `>>`) | 5.5 / 5.4 | 9.8 / 6.8 | 7.3 / 5.7 | 18.2 / 13.7 |
| compress (kinds and spans) | 3.7 / 3.8 | 4.6 / 4.1 | 4.7 / 4.3 | 6.3 / 5.2 |
| lanes_post (values of numbers and strings) | 3.4 / 2.6 | 1.2 / 0.7 | 1.1 / 0.7 | 0.7 / 0.6 |
| begin, misc_post, finish | 0.6 / 0.5 | 0.8 / 0.6 | 0.8 / 0.8 | 1.1 / 1.1 |

What a loop hides is in classify (the source isn't in the cache yet) and in carve and coalesce (mispredictions). The stages that
write the lanes, compress and lanes_post, differ by 0.7-1.2 cycles.

Original -> patched, seen once: x classify 6.8 -> 3.7, carve 7.1 -> 6.1, coalesce 5.5 -> 4.4; src classify 8.1 -> 6.3, carve 9.2 -> 7.7, coalesce 9.8 -> 8.3;
tsx classify 5.4 -> 5.4, carve 15.5 -> 14.4, coalesce 7.3 -> 6.0; .d.ts classify 10.3 -> 9.0, carve 12.8 -> 9.8, coalesce 18.2 -> 15.1. compress gets 0.2-0.3 cycles slower
although its code is unchanged (0.1-0.2 in loops). I don't know why; `v5` shows the same (section 7).

## 5. Instructions and mispredicted branches, original -> patched

Instructions per token (callgrind on every 6th, 4th, every and every 3rd file; out/cggroup.final.txt):

| | x | src | tsx | dts |
|---|---|---|---|---|
| classify | 12.0 -> 12.3 | 19.8 -> 20.3 | 17.8 -> 18.2 | 31.6 -> 32.4 |
| misc | 1.4 | 1.5 | 0.7 | 1.7 |
| carve: openers, ends of strings and comments, records | 10.8 -> 10.3 | 16.3 -> 15.8 | 27.5 -> 28.8 | 26.4 -> 24.7 |
| deciding what `<`, `>` and `/` are | 0.2 | 7.2 -> 6.7 | 4.1 -> 3.8 | 25.4 -> 21.0 |
| keywords | 3.3 | 6.0 | 4.9 | 5.6 |
| coalesce: masks per block | 12.6 -> 7.6 | 18.6 -> 11.5 | 17.3 -> 10.9 | 26.3 -> 15.0 |
| coalesce: operators and numbers | 3.9 -> 4.0 | 2.9 -> 3.0 | 3.0 | 1.5 |
| compress: kinds per block | 8.8 | 12.7 | 12.6 | 16.3 |
| compress: spans | 7.0 | 8.5 | 8.4 | 9.3 |
| values of numbers and strings | 10.1 | 4.8 | 4.2 | 2.8 |
| memset, memcpy (on x mostly buffers growing once) | 7.5 -> 7.3 | 1.9 -> 1.5 | 1.1 -> 0.9 | 3.1 -> 2.4 |
| rest | 0.6 | 1.8 -> 1.9 | 1.6 | 3.2 -> 3.3 |
| **all** | **78.2 -> 73.0** | **102.0 -> 94.2** | **103.3 -> 98.2** | **153.2 -> 136.0** |

Mispredictions per 100 tokens, modelled (rdmax's Valgrind tool `bpsim`, the files one after the other, each once; out/bpba.final.txt):

| branch | x | src | tsx | dts |
|---|---|---|---|---|
| carve: is there an opener in this window | 2.9 -> 1.9 | 5.4 -> 3.2 | 0 | 6.7 -> 3.3 |
| carve: which opener | 1.0 -> 0.6 | 1.9 -> 1.2 | 2.1 -> 2.0 | 2.3 -> 0.8 |
| block comment: end, `@`, line break | 0.2 -> 0.1 | 2.1 -> 1.4 | 0.8 -> 0.7 | 6.1 -> 3.8 |
| line comment: end | 0.2 | 0.8 | 0.5 | 0.1 |
| strings: end, cooking | 0.9 -> 0.6 | 1.1 -> 0.6 | 1.4 -> 0.8 | 0.6 -> 0.2 |
| comment records | 1.2 -> 0.4 | 2.1 -> 0.6 | 1.2 -> 0.4 | 1.7 -> 0.7 |
| JSX: text, tags, attributes, its own search for openers | | | 12.1 -> 10.8 | |
| deciding what `<`, `>` and `/` are | 0.1 | 3.8 -> 3.2 | 2.4 -> 2.1 | 9.3 -> 7.0 |
| coalesce: anything to do in this block, operators, numbers | 4.2 -> 2.4 | 4.5 -> 2.9 | 4.0 -> 3.0 | 5.6 -> 2.9 |
| compress: is the block empty | 0.2 | 1.7 | 1.0 | 4.7 |
| compress: spans, last block | 0.5 | 1.2 -> 1.1 | 1.1 | 1.9 |
| lanes_post: next value | 1.5 | 1.0 | 0.9 | 0.4 |
| numbers: value | 1.5 | 0.8 | 0.4 | 0 |
| begin, misc, finish | 0.7 | 1.5 -> 1.4 | 0.8 -> 0.7 | 1.8 -> 1.6 |
| rest | 0.8 -> 0.6 | 2.3 -> 2.0 | 1.3 | 2.7 -> 2.5 |
| **all** | **15.7 -> 11.3** | **30.0 -> 21.9** | **30.1 -> 25.7** | **44.1 -> 30.0** |

Counted with the stopwatch in the original (the operand of the branch held back by 48 cycles, against the same instructions off the path;
the source read into the cache first; out/watch2.txt; the noise is 0.5-1 per 100 tokens, on .d.ts 2-4), x / src / dts per 100 tokens. The large ones agree with the model, the
small ones drown in the noise:

| branch | x | src | dts |
|---|---|---|---|
| carve: is there an opener in these 32 bytes | 2.7 | 5.1 | 6.8 |
| carve: which opener | 1.2 | 2.1 | 2.2 |
| carve: does the token end in the bitmap word it starts in (`clear_range`) | 0.7 | 1.1 | 0.9 |
| carve: is the closing quote in these 32 bytes | 0.6 | 0.4 | 0.1 |
| carve: is the end of the block comment in these 32 bytes | 0.0 | 0.8 | 2.1 |
| carve: is there an `@` in these 32 bytes of the comment | 0.0 | 0.7 | 2.3 |
| coalesce: has this block anything to do | 1.1 | 1.6 | 2.5 |
| coalesce: has this block digit runs | 1.4 | 0.5 | 0.5 |
| coalesce: operator run of 2 or 3 | 1.0 | 0.8 | 0.0 |
| compress: is this block empty | 0.5 | 1.0 | 6.1 |
| lanes_post: another value in these 64 kinds | 1.3 | 0.9 | 1.1 |

On tsx (out/watch3.txt, two runs of 30 rounds, noise 1-2 per 100 tokens): the search for openers, JSX's included, 5.7 (model 5.3), the jump table of JSX's JavaScript mode 2.8 (model 2.3), the one of its tags 0.9 (model 1.1),
`clear_range` 1.4 (model 1.9), coalesce's "anything to do" 1.4 and compress's "empty block" 0.8 (model 1.0).

Why the opener search misses so often: the next stop is less than 32 bytes away in 65% / 47% / 46% of the cases (x / src / dts) and 32-63 bytes away
in 12% / 24% / 32%, so a step of 32 bytes is a coin toss in TypeScript. And 36% / 23% / 40% of all stops are angle brackets, which begin
something only as `<!--` and `-->` (counters in w/cnt).

## 6. Per kind of token

Method (`w/bench/src/bin/subst.rs`, out/subst3.txt): in a copy of the real files all tokens of one kind are overwritten by identifiers of the same length (comments by
blanks), only where every other token stays as it was. The difference in time over the same files, divided by the number of tokens replaced, is what the kind costs
beyond an identifier. Seen once, source in the cache, original -> patched. Cycles for each token of the kind, in brackets cycles per token of the corpus.

| kind | x | src | tsx | dts |
|---|---|---|---|---|
| number | 62 -> 58 (4.1 -> 3.8) | 110 -> 80 (1.7 -> 1.3) | 123 -> 87 (1.5 -> 1.0) | 143 -> 122 (1.0 -> 0.8) |
| string | 134 -> 167 (2.7 -> 3.4) | 124 -> 125 (3.3) | 114 -> 102 (4.1 -> 3.7) | 91 -> 102 (2.4 -> 2.7) |
| template part | 37 -> 125 (0.2 -> 0.8) | 156 -> 172 (1.2 -> 1.3) | 202 -> 158 (1.1 -> 0.9) | 152 -> 181 (0.9 -> 1.1) |
| line comment | 88 -> 202 (0.6 -> 1.3) | 223 -> 199 (2.5 -> 2.3) | 252 -> 221 (2.3 -> 2.0) | 322 -> 271 (1.3 -> 1.1) |
| block comment | noise | 295 -> 233 (3.2 -> 2.5) | 275 -> 223 (2.1 -> 1.7) | 239 -> 210 (8.5 -> 7.5) |
| operator of 2 and more characters | 46 (1.6) | 53 (1.2) | 51 (1.3) | 39 -> 56 (0.6 -> 0.8) |
| `<` or `>` | too few | 153 -> 112 (4.6 -> 3.4) | noise | 173 -> 126 (15.5 -> 11.2) |
| `;` | 0 | 0 | 0 | 0 |
| a line break that isn't needed | 0 | 0 | 0 | 0 |
| one more plain token in the same bytes | 4 -> 2 | 6 | 2 -> 0 | not usable, see below |

So a plain token costs 2-6 cycles more than the bytes it is made of, and the money goes to strings, comments, numbers (JavaScript) and angle brackets (.d.ts: a quarter to a third of all cycles).

Limits: one binary, not several layouts; differences under 0.5 cycles per token of the corpus are noise (template, line comment and string on x are examples: the patches don't make
strings slower there, the original's difference is too small). Replacing keywords gives negative costs in TypeScript, because without `extends`, `type` and so on the cheap rule for `>`
fails more often and the expensive one runs. The same happens to "one more plain token" on .d.ts: of the 62 instructions each of them seems to cost there, 53 are the
expensive rule for `>`, not the token.

## 7. The patches

In `patches/`, relative to `crates/oxc_lexer`, to be applied in this order with `patch -p1` (4 needs `Source::step` from 3); `all.patch` is the five in one. 466 lines added, 168 removed.

1. **1-coalesce** (+145 -77). `coalesce` computed its masks block by block and branched on what each block holds. Now it computes the masks of 64 blocks at a time without
   a branch, which LLVM turns into vector code, collects the blocks with something to do, and visits only those. Fewer instructions (x 12.6 -> 7.6, .d.ts 26.3 -> 15.0 per token) and
   fewer mispredictions. The masks (2 KB) live in the `Lexer`; on the stack they had to be cleared for each file, which cost files under 1 KB 6-15%.
2. **2-prefetch** (+6 -1). `classify` asks for the source 4 KB ahead, never past the end of the file.
3. **3-openers** (+96 -19). `carve` searched 32 bytes at a time for the next quote, slash, `<` or `>`. Now 64 bytes at a time, and `<` only counts as `<!`, `>` only as part of `-->`, so
   type arguments and comparisons no longer stop it. With two table lookups that takes 14 vector operations per 64 bytes instead of 22 (modules) or 30 (scripts). `clear_bits` no longer branches on whether a range ends in the word it starts in.
4. **4-block-comments** (+188 -57). The loop looks only for `*/`, 64 bytes at a time; line breaks and `@license` are looked for afterwards.
   Whether a line break stands before or behind a comment is decided from 32 bytes at once instead of byte by byte.
5. **5-type-lists** (+31 -14). The decision about `>` goes from token to token instead of from byte to byte, and doesn't look up keywords for capitalized names.

Patch 2 and the search loops of 3 and 4 are for AVX2 only. Patches 1 and 5 and the shared parts of 3 and 4 change the code for every CPU.

### Together, every file seen once

Original, a second copy of the original as a control, and the patched lexer in one binary, each followed by the same `v5` (labboth/, binary `after`; tools/afteragg.py; out/after5.table.txt).
6 layouts, on x each of them in 3 runs. Median, in brackets the lowest and highest layout:

| | lexer, original | patched | ratio | control | lexer + v5, original | patched | ratio |
|---|---|---|---|---|---|---|---|
| x (JS) | 31.2 | 24.0 | 0.79 (0.76-0.92) | 1.01 | 40.9 | 33.6 | 0.84 (0.81-0.94) |
| js (JS, large files) | 29.9 | 26.7 | 0.92 (0.89-0.94) | 1.00 | 39.1 | 35.8 | 0.93 (0.92-0.95) |
| min | 15.1 | 13.5 | 0.90 (0.90-0.90) | 1.01 | 23.9 | 22.3 | 0.93 (0.93-0.94) |
| src (TS) | 34.3 | 30.0 | 0.88 (0.87-0.89) | 1.00 | 52.0 | 47.9 | 0.93 (0.92-0.94) |
| tsx | 35.7 | 33.4 | 0.94 (0.94-0.96) | 1.01 | 52.8 | 50.7 | 0.96 (0.96-0.98) |
| dts | 49.9 | 42.5 | 0.87 (0.84-0.88) | 1.00 | 71.7 | 64.6 | 0.91 (0.90-0.93) |

- **x depends on the host's memory.** x is read from memory, and the prefetch hides that. With fast memory the ratio is 0.86-0.87 (28.0 -> 23.8, measured on the last but one state of the code), with slow memory 0.78. The machine changes between the two within minutes.
- **`v5` gets 0.2-0.4 cycles slower behind the patched lexer on TypeScript** (src +0.35, all six layouts between +0.25 and +0.51; tsx +0.43; .d.ts +0.32; in a second run +0.27, +0.19 and +0.34; JavaScript 0; the control
  within 0.08). Its code and its input are the same. I tested four explanations, and none holds: where the masks are (out/where3.txt); that the patched `coalesce` prefetches the source
  and the kinds only of blocks with something to do (prefetching all of them changes nothing, out/where4.txt); more mispredictions in `v5` (17.5 and 17.4 per 100 tokens in the simulator); more of `v5`'s code thrown out of L1 (10 lines more per file,
  which is worth 0.03 cycles per token). So it is unexplained. The column "lexer + v5" includes it.

`project` itself, original and patched in two binaries, 4 layouts each (out/projectlay5.txt): x 29.5 -> 23.2, js 28.8 -> 25.6, min 14.8 -> 14.2, src 36.6 -> 30.3, tsx 35.8 -> 33.6, .d.ts 51.2 -> 43.6.
Two binaries can't be paired, so the ranges are wider: x 0.77-0.81, js 0.85-0.94, min 0.86-1.02, src 0.79-0.90, tsx 0.89-1.00, .d.ts 0.78-0.88.

### If the source was just written into the cache

A program that reads a file has its text in the cache when the lexer starts. With the source copied right before (out/final5.txt, 6 layouts): x 25.2 -> 22.7 (0.91, 0.88-0.94),
src 31.7 -> 28.6 (0.90, 0.89-0.92), tsx 34.6 -> 32.2 (0.93, 0.93-0.94), .d.ts 49.7 -> 42.4 (0.84, 0.82-0.88). The prefetch is worth nothing then, the other four patches keep their effect.

### Each patch alone, seen once

Ratio to the original, 4 layouts (out/each.txt), measured before the last changes to patches 1 and 3:

| patch | x | src | tsx | dts |
|---|---|---|---|---|
| 1 coalesce | 0.956 (0.945-0.980) | 0.962 (0.947-0.968) | 0.962 (0.954-0.965) | 0.953 (0.943-0.964) |
| 2 prefetch | 0.956 (0.934-0.969), 0.83 with slow memory | 1.002 (0.960-1.024) | 0.998 (0.989-1.004) | 1.002 (0.953-1.012) |
| 3 openers | 0.980 (0.972-1.011) | 0.972 (0.958-0.981) | 0.979 (0.974-0.984) | 0.959 (0.941-0.964) |
| 4 block comments | 0.998 (0.990-1.003) | 0.982 (0.980-0.993) | 0.986 (0.981-0.992) | 0.980 (0.966-0.988) |
| 5 type lists | 0.998 (0.988-1.007) | 0.992 (0.980-0.999) | 0.995 (0.984-0.998) | 0.968 (0.965-0.970) |

By the brief's rule, differences under 3% count only if repeated: patches 4 and 5 are under it outside of .d.ts. All layouts agree on their sign on src, tsx and .d.ts, but alone they are small.

### Loops over single files

Original -> patched, 6 layouts, js, min and small 4 (out/bysize5.txt): x 22.7 -> 20.8 (0.92, 0.88-1.11), js 26.7 -> 24.2 (0.90, 0.88-0.94), min 14.0 -> 12.4 (0.89, 0.86-0.95), small 16.8 -> 16.4 (0.98, 0.96-0.99),
src 21.0 -> 20.3 (0.97, 0.93-0.98), tsx 22.8 -> 22.3 (0.97, 0.95-0.98), .d.ts 35.6 -> 32.9 (0.92, 0.91-0.94).

**There is a loss: files under 1 KB, in loops.** Measured with more rounds (out/tiny5.txt, 6 layouts): x 29.4 -> 30.4 (1.05, 1.03-1.07), src 27.2 -> 28.2 (1.03, 1.01-1.07), tsx 1.02 (0.99-1.04), .d.ts 1.02 (1.00-1.04).
These files hold 0.5-7% of the tokens. Seen once, files under 2 KB gain: x 0.97, src 0.92, tsx 0.96, .d.ts 0.89. The reason is `carve`: +43, +36 and +22 cycles per file on x, src and .d.ts
(out/stagestiny5.txt). In a loop over a tiny file the predictor knows every branch, so the wider windows are extra work without a use. The table lookups halved that loss (it was +90, +60 and +33); I found no way to remove it.

By size (ratio seen once | in a loop):

| | x | src | tsx | dts |
|---|---|---|---|---|
| under 1 KB | 1.00 \| 1.05 | 0.88 \| 1.03 | 0.95 \| 1.02 | 0.98 \| 1.02 |
| 1-2 KB | 1.03 \| 1.05 | 0.88 \| 0.98 | 0.91 \| 0.99 | 0.89 \| 0.97 |
| 2-4 KB | 0.94 \| 1.00 | 0.90 \| 0.98 | 0.94 \| 0.96 | 0.84 \| 0.94 |
| 4-8 KB | 0.92 \| 1.02 | 0.86 \| 0.97 | 0.91 \| 0.96 | 0.81 \| 0.96 |
| 8-32 KB | 0.86 \| 0.98-0.99 | 0.81-0.83 \| 0.97-0.99 | 0.84-0.90 \| 0.96 | 0.81-0.89 \| 0.94-0.96 |
| 32-128 KB | 0.79-0.83 \| 0.94-1.00 | 0.77-0.81 \| 0.93-0.95 | 0.90 \| 0.97 | 0.82-0.85 \| 0.88-0.94 |
| over 128 KB | 0.75-0.84 \| 0.89-0.93 | 0.82 \| 0.95 | | 0.70 \| 0.85 |

(The classes 1-2 KB on x hold 0.7% of its tokens; their ranges, 0.995-1.12 seen once and 0.96-1.18 in loops, include 1.)

## 8. What is left, and what could still be saved

1. **Deciding what `>>` is, .d.ts.** 21 of 136 instructions per token and 7 of 30 mispredictions, an estimated 7 of 43 cycles. 4,746 runs in the corpus are settled by the tokens
   around them; 149 (344 on src) need the walk through the context, from the nearest anchor or else from the start of the file, at 36,000 to 76,000 instructions each (out/gtrace.txt).
   Deciding by the token that follows the run would be cheap, but gives other tokens for some invalid programs, so I did not do it: the output has to stay identical.
2. **Blocks without tokens.** compress mispredicts "is the block empty" 4.7 times per 100 tokens on .d.ts (comments). Patch p2 removed that branch and lost the gain elsewhere (section 11).
3. **JSX.** 14 cycles in carve on tsx, about half of them mispredictions (11 per 100 tokens in its search for openers, in text and in tags). The wider search of patch 3 gave nothing there (section 11).
4. **Values of numbers and strings.** lanes_post takes 3.4 cycles per token on x and 0.7-1.2 on TypeScript. If a consumer doesn't need the values, computing them on demand would save
   most of that. It would change the interface.
5. **Large files.** 18 files of x over 1 MB hold half of its tokens. Whole 26.9 cycles per token; the same text cut into pieces, each lexed as a file of its own: 1 MB 25.5-28.0,
   500 KB 25.7-26.3, 250 KB 24.7-25.1, 125 KB 23.3-23.5, 60 KB 22.9-25.8 (out/chunks.txt). So running all stages over a window of the file at a time could save at most 13% on such files, about 6% on x and nothing elsewhere.
   It would be a redesign, because the type lists look ahead without a limit. Not tried.
6. **Several files at a time.** Lexing a batch of small files before parsing them would keep the lexer's code in L1 and save 0.5-1 cycle per token on TypeScript (section 3), and perhaps something similar for the parser (a guess). Not tried.

## 9. Line breaks: a bit per token from the lexer is not worth it

Parser side (labnl/, binary `nl`; v5 and v5 with a lane in the same binary, 4-5 layouts, out/nl.txt; the lane is copied into a warm
buffer before the clock starts, as if the lexer had just written it; roles and links identical on 12,832 files):

| cycles per token | x | src | tsx | dts |
|---|---|---|---|---|
| v5 | 9.6 | 18.1 | 17.5 | 21.6 |
| saved with a bit per token | 0.75 (0.61-0.76; 1.43 in a slow phase) | 0.99 (0.72-1.12) | 0.49 (0.34-0.69) | 0.73 (0.68-1.66) |
| saved if 32 classes are settled at once with it | 0.57 | 1.19 | 0.55 | 0.62 |

Lexer side (w/nl: newline mask and trivia mask in classify, a carry chain and `pext` per 64 bytes; checked against the source on all
corpora and 2.1 million mutated pieces; 5 layouts, out/nlcost.txt):

| | x | src | tsx | dts |
|---|---|---|---|---|
| lexer | 27.0 | 31.3 | 33.9 | 48.2 |
| with the lane, ratio | 1.018 | 1.045 | 1.042 | 1.043 |
| cost, cycles per token | 0.49 | 1.4 | 1.4 | 2.1 |
| instructions per token | +4.1 | +5.7 | | +8.2 |

Net: +0.2 cycles per token won on JavaScript, 0.4 lost on src, 0.9 on tsx, 1.4 on .d.ts. The lexer pays per 64 bytes of source,
comments included; the parser only asks where a break can matter. A byte per token instead of a bit was not built: it would be
one more lane through compress, which I expect to cost no less (a guess, not measured).

## 10. Correctness

The final code is `w/new`; the SHA-256 over its sources is in out/new.sha256. Every check below ran on exactly that code (`run6.sh`, out/final-checks.txt, out/cratetest.txt).
The original with the five patches applied is `w/new`, file by file.

**The same output as the original.** `same` lexes every file with both lexers, with all eight combinations of module, TypeScript and JSX, keeps the lexers from file to file, and compares every lane the crate
gives out (kinds, spans, numbers, bigints, strings, cooked bytes, templates, atoms, regex flags, irregular whitespace), the diagnostics and the comments, byte by byte.

| input | files | lexes | different |
|---|---|---|---|
| x, js, min, small | 3,954 | 31,632 | 0 |
| TypeScript: src, tsx, dts | 8,901 | 71,208 | 0 |
| 5 files written for mutants nobody noticed (out/directed) | 5 | 40 | 0 |
| held-out JavaScript (heldout/x) | 32,753 | 262,024 | 0 |
| npm packages in TypeScript | 34,561 | 276,488 | 0 |
| random changes to pieces of x, src, tsx and dts, three seeds | | 16,417,400 | 0 |
| built for a CPU without AVX2 (dispatching at run time, once with AVX2 and once without) against the original with AVX2 | 12,012 | 96,096 | 0 |

No file was refused: the lexer has no such outcome, it reports diagnostics, and those are compared.

**The crate's own tests**, unmodified: 330 passed, 0 failed, after each of the five patches, in a debug build, and with a portable CPU.
An earlier "330 passed" of mine was false: two packages of the same name shared a build folder, and cargo ran the original's tests again. Really compiled, my first version of patch 4 failed
`comment_scans_match_generic` (an unterminated comment). I fixed the kernel; `cratetest.sh` now cleans first and counts a run only if cargo says it compiled the crate. As a control, the old kernel fails one test there.

**Would the checks notice a bug?** 27 deliberate bugs in the patched code (`w/mut`, out/mutants.final.txt): 26 are noticed. 17 of them by the corpora, 25 by the fuzzer; one (a `>` in a string inside a type list) only by a file written for it;
two others took the fuzzer 130,000 and 400,000 lexes. The one that nothing notices (10) changes nothing that can be seen: it leaves out clearing bits that are cleared again before anyone reads them. Without a mutant: 0 different.
A read of masks left over from an earlier file, planted separately, was noticed as well.

Clippy with the repository's settings gives the same single message as for the original; rustfmt changes nothing. Nothing outside of this folder was changed.
Not run: the repository's conformance suites (they test the parser), Miri, AddressSanitizer. The patches add no new `unsafe` (patch 1 merges two existing blocks into one); the new reads are bounds-checked (`Source::step`).

## 11. What did not work, and where I was wrong

Changes measured and dropped:
- **compress without the branch on empty blocks** (`patches/not-proposed/p2.patch`): lists the blocks with tokens first. The simulator confirms that the mispredictions go away (4.0 per 100 tokens on .d.ts), the time does not:
  1.008 / 1.006 / 1.012 / 0.983 on x / src / tsx / dts.
- **lanes_post with a list of values** (p6.patch): collects the tokens with values of 1,024 kinds before computing any. 0.996 / 0.994 / 0.997 / 0.993, noise.
- **The wider opener search in JSX** (p9-jsx-on-top-of-all.patch): 0.931 on tsx with it, 0.927 without.
- **Prefetching the source and kinds of every block in coalesce** (w/newpa, w/newpb): no gain for the lexer, none for `v5` (out/where4.txt).
- **Batch masks on the stack, cleared or not cleared**: cleared costs files under 1 KB 6-15%, not cleared needs `unsafe` and is no faster than masks kept in the lexer.
- **A smaller loss on files under 1 KB**: leaving out any one patch doesn't remove it (out/without1.txt), the old `clear_bits` doesn't help, the table lookups halve it.
- **A prefetch without the clamp to the end of the file**: 1-2% faster in my harness, but only because it fetched the next file of the benchmark.
- **A lane of line breaks** (line-breaks-avx2-only.patch): section 9.

The first three of these patches were made on earlier states of the code and may not apply to the final one.

Mistakes that cost time and could cost others the same:
- **"330 tests passed" was false once.** Section 10.
- **A misprediction is not 20 cycles here.** With 22, the attribution had a hole of 5-6 cycles on tsx and x, which I first explained by a chain of dependent steps in the JSX carver. The stage clocks refuted that: carve on tsx takes 7.6 cycles in a loop
  and 15.5 when a file is seen once.
- **One layout of the binary proves nothing.** Identical code differs by 2-5% between two links. All ratios here come from several random orders of the functions.
- **The memory of this machine has two speeds**, and `perf`'s test for a slow host doesn't notice, because it runs in L1. The prefetch alone gains 4% on x in one phase and 17% in the other.
- **Loops hide small losses and small files hide in sums.** The loss under 1 KB showed only after I had separated the sizes.
- **Runs over the limit.** 5 of my 166 `perf` runs took longer than the 30 s the brief allows (the longest 73 s), and one simulation through `heavy` ran 240 s because I had forgotten to set its limit. Others waited for the lock meanwhile.
- A linear fit of cycles against counts of token kinds can't tell identifiers, keywords and punctuators apart, because they always come together. Replacing tokens in the source (section 6) can.

## 12. Not proven

- **Other CPUs.** Everything was measured on one Intel server CPU (Sapphire or Granite Rapids) in a virtual machine. On the owner's Zen 3 the patches run (they need AVX2 only), but their effect is not measured. A cheaper misprediction there would shrink the gain.
- **NEON and WebAssembly** were never timed. Patches 1 and 5 change them too; patch 1 relies on LLVM turning `fill` into vector code, which it may do less well without AVX2. Patch 3 changes `clear_bits` for all CPUs, and in scripts the search for openers
  stops at every `-` instead of every `>` there. The output is checked for a build without AVX2 (section 10), not for NEON or WebAssembly.
- **Why `v5` and compress are 0.2-0.4 cycles slower** behind the patched stages.
- **The attribution** rests on a simulator's count of mispredictions. The stopwatch agrees with it where the count is large (over 1 per 100 tokens); smaller ones drown in noise. The row "instructions" is what remains, not a measurement.
- **The gain on x** depends on how fast the host's memory is at that moment: 14% in quiet phases, 21-22% in slow ones, 9% if the source is in the cache.
- **Mutants 14 and 11** were noticed late (after 400,000 and 130,000 random lexes), so there may be rarer cases that I have not seen.
- The per-kind table (section 6) comes from one binary.

## 13. How to reproduce

`S=$S`, `M=$S/swarm/coldlex`. All timings go through `$S/tools/perf`, everything else through `$S/tools/heavy`; the scripts do that themselves.

- `run14.sh`: builds the final code in all layouts (`tools/mklay.sh`: the linker orders the functions at random, one seed per layout) into `lay/`.
- `run15.sh`: all timings of section 7. Results in out/after5*.txt, projectlay5.txt, final5.txt, bysize5.txt, tiny5.txt, stages5.txt, stagestiny5.txt. Summaries: `python3 -I tools/afteragg.py`, `projagg.py`, `agg.py`, `sizeagg.py`, `stagesmerge.py <file>`.
- `run16.sh`: instructions and mispredictions by function (`tools/cggroup.py`, `tools/bpba.py`), section 5.
- `run18.sh`, `run19.sh`: the attribution, section 3. `bin/price` (source w/bench/src/bin/price.rs): the price of a misprediction. `bin/stopwatch`: the count of single branches. `bin/cold.code` with `MODES=mem,code`: the price of evicted code.
- `run6.sh`: all correctness checks, section 10. `tools/mutants.sh`, `tools/mutfuzz.sh`: the mutants.
- `run12.sh`, `run20.sh`: the experiments on `v5` behind the patched lexer.
- `python3 -I tools/mkpatches.py`: writes `patches/` from w/base and w/new.
- `w/bench/src/bin/cold.rs` describes its modes (cold, mem, copy, flush, run, code, loop, loopcode), `bin/same` the comparison with the original, `subst.rs` the replacement of tokens.
