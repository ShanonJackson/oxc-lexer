# Names, literals and comments of oxc_ast

## Summary

Both files are ready to be copied back: $S/ast/work-leaves/ast/common/src/leaves.rs (sha256 18f95237...) and $S/ast/work-leaves/ast/common/src/comments.rs (sha256
e547c587...). I changed nothing in the repository.
They correspond to the shared leaves.rs with sha256 3a2cfefe... and comments.rs with 031db76b..., which were still current at 10:06. Later changes to those have to be
carried over; $S/ast/work-leaves/shared.sha256 checks that.
In the same run, comments + leaves + program are 1.38 times as fast as before on JavaScript, 1.13 minified, 1.51 on TypeScript, 1.64 on TSX and 1.42 on declarations.
Whole parsers gain between 1.04 and 1.18 times.
The interface is unchanged: names, `val`, `bump`, node layouts, ids and `Marks`. New are only `Leaves::stretch` and `STRETCH`. `most` now returns much less than before.
LEAVES: `classify` makes masks for 64 tokens and turns them at once into three lists (names, literals, members). The loops run over 512 tokens (`STRETCH`), so their
mispredicted ends hardly count.
Names are made four at a time, hash included. The spans of the next four are gathered one step ahead, so nothing has to wait for them.
Strings, numbers and words like `this` share one loop without branches. A 64-byte row for each kind of literal says what to add, to leave out and to skip.
Whether a string has escapes is found out afterwards, from the lengths of four at a time. Only then is the decoded text copied; before, all of it was.
`most` counts 34 bytes per token plus what the rarer literals need, instead of 112 per token. That alone gave small files up to 12 %.
Templates and regular expressions are written directly; `rare` handles the special ones and big integers.
COMMENTS: `attach` looks at each comment for itself. Everything unpredictable is calculated with bits instead of jumps, because each wrong guess costs 16 to 20 cycles.
Only rare cases branch (`goes_on`, marks, several comments on one line). `ahead` finds the next token with vectors.
SECOND ENTRY POINT: `stretch(input, from, to)` is for parsers that go from front to back. It takes up to 512 tokens, and `val` can be a small buffer that is moved between
calls. Its comment says what the caller has to respect. `chunk` still works and does the same for 64 tokens.
BUG FIXED: the original leaf pass panics on an unterminated template (a lone backtick) and on a lone `/`. Mine does not.
The address of a `Val` is taken from `Val::new`, so a different `SHIFT` in raw.rs needs no change in leaves.rs.
My test programs (`same`, `pairs`, `parts` in bench/src/bin) and scripts are still in the work folder.

## Checks

* **All corpora against `oxc_parser` (t/fetched/js, t/fetched/ts, swarm/tsx/corpus), leaves and comments (COMMENTS=1)** Clean. Leaves wrong in 0 files, comments different
  in 0 files. Files: 3869 + 4535 JS, 51 + 28 minified, 10369 TS, 2506 TSX, 9356 of 9357 d.ts (`oxc_parser` itself refuses the last one).
* **Byte for byte against the shared version (with only its panic fixed): nodes, `val`, comments and marks, with all lanes and buffers in front of protected pages,
  through `all` and through `chunk`/`stretch` with random lengths** 0 wrong: 1674 broken and odd files, 2842 files with long runs of one kind of token, 1500 JS files,
  3000 TS, 3000 of the TSX corpus, 30,000 damaged pieces, and all 128,064 generated programs in five languages.
* **Counter-test: the same comparison with my older comment loop, which lacks the newer shared rules** Reported as it should be: 157 of 29,696 JS and 124 of 22,272 TSX
  programs.
* **Every pair of 150 tokens with every arrangement of 19 comments, against the shared comments.rs** 14.76 million programs with 30.5 million comments, 0 wrong.
* **descent, descent-leaves, threaded, automaton, inplace-ordered on all corpora, once with the shared files and once with mine** Output identical line by line. The
  refusals that remain appear with both versions, see `shared`.
* **128,064 generated programs through descent, descent-leaves, threaded and automaton with both versions** Same output, no crash. This is a weak check with the final
  files, because only the three most frequent deviations are printed. The byte-for-byte comparison above covers all of these programs for leaves and comments.
* **AddressSanitizer, debug assertions and overflow checks with the final files** No error: broken files, long runs, 400 JS files, 10,000 damaged pieces in all languages,
  792,680 programs with comments. With the same leaves.rs but the previous comments.rs also 700 JS, 2500 TS and 2500 TSX corpus files.
* **Whether a parser depended on the larger `most`** No. descent, automaton and the in-place designs keep leaves and their own nodes apart (read in the code). `threaded`
  never wrote behind its block, on the corpora and on 161 programs built to be dense: at most 112 of the 256 bytes per token reserved for nodes.
* **Address in `Val` shifted by 16 bits (raw.rs of my copy changed for the test, then restored)** 0 wrong on the broken files, the long runs, 500 JS files, 10,000 pieces
  and all of t/fetched/ts.
* **Last change to leaves.rs: one sentence in a comment** Machine code of all functions identical before and after, so checks and timings still hold.
* **Final files built with the parsers as they were in the repository at 10:05** Builds without errors. Corpora checked again: leaves on t/fetched, comments on
  swarm/tsx/corpus, all parsers on corpus/*. Clean.

## Numbers

* **Comments + leaves + program, JavaScript, old and new in one run (final5-js; memory 1.42x slower than at best, so only the ratios count)** 19.31 -> 13.99 cycles/token,
  1.38x. By file size <2K/<6K/<60K/<600K/more: 1.31/1.63/1.77/1.43/1.26. Minified 17.15 -> 15.16, 1.13x
* **The same for TypeScript, TSX, d.ts (final5-ts)** TS 14.63 -> 9.71, 1.51x; TSX 13.29 -> 8.13, 1.64x; d.ts 15.55 -> 10.99, 1.42x
* **Leaves alone (final5)** JS 1.31x (1.34/1.65/1.77/1.33/1.15), minified 1.14x, TS 1.47x, TSX 1.64x, d.ts 1.39x
* **Comments alone (final5)** JS 3.29 -> 1.97 (1.67x), TS 1.75 -> 0.97 (1.80x), TSX 1.69 -> 0.95 (1.78x), d.ts 2.30 -> 1.40 (1.64x)
* **ast-bench --only leaves, final files (bench-final2-js, bench-final3-ts; memory 1.25x and 1.20x slower than at best)** JS 18.86 cycles/token (12.35/11.03/14.59/20.42
  up to 6 KB/60 KB/600 KB/larger), minified 14.98, TS 10.63, TSX 8.85, d.ts 11.76
* **ast-bench --only leaves, original (other runs, quiet memory)** JS 20.59 (17.97/16.45/17.24/21.50), minified 15.07, TS 15.67, TSX 13.59, d.ts 16.38
* **threaded with old and new files in one run (parsers2-js-1, parsers3-ts)** JS 52.96 -> 47.62 (1.12x; 1.13/1.16/1.06/1.11), minified 1.05x, TS 1.10x, TSX 1.16x, d.ts
  1.09x
* **descent-leaves (parsers2-js-2, parsers3-ts; TS, TSX and d.ts calculated from the medians)** JS 52.59 -> 47.79 (1.11x; 1.18/1.21/1.10/1.09), minified 1.04x, TS 1.15x,
  TSX 1.17x, d.ts 1.18x
* **automaton, original `chunk` against my `stretch` (parsers2-js-1, calculated from the medians)** JS 50.60 -> 47.49 (1.07x), minified 46.21 -> 42.49 (1.09x)
* **automaton in an earlier run with three leaf passes (automaton-three)** JS: original 53.51, my `chunk` 51.87 (1.02x), my `stretch` 50.66 (1.05x, calculated as 1.06x
  from the medians). Minified 46.32 / 45.20 / 43.82
* **inplace-ordered (parsers2-js-2, calculated from the medians)** JS 75.58 -> 72.34 (1.04x), minified 1.04x
* **`stretch` with a small `val` against `all`, together with a stand-in for the parser that reads every leaf (ahead-js)** JS 25.39 -> 20.17 (1.26x); above 600 KB 31.07
  -> 23.46 (1.32x); minified 28.85 -> 22.31 (1.29x)
* **Cost of shorter stretches for the pass alone, files up to 60 KB (ahead-js-alone)** 512 tokens 6.99 cycles/token, 256: 7.44, 128: 8.34, 64: 9.86
* **threaded with 128 instead of 256 bytes per token reserved for its own nodes (nodes128-js/-ts; the JS run had disturbed rounds)** JS 1.09x up to 6 KB, 1.14x up to 60
  KB, 1.04x in all; TSX 1.04x; TS 0.99x; d.ts 1.00x; minified 0.99x

## What was tried

* HELPED, comments: a loop that looks at each comment for itself, without unpredictable jumps: 1.7 to 1.8x for that part.
* HELPED, comments: when I carried over the newer shared rules the compiler made jumps of my conditions and the part became about 50 % slower on files up to 60 KB. Four
  rewrites later (all answers as bits, the end of the program through the table, one rare branch) it is as fast as before the new rules.
* HELPED: names four at a time from lists instead of masks. Together with one loop for all literals: 1.01/1.17/1.17/1.14/0.93x by file size at that stage.
* HELPED: spans of the next four names gathered one step ahead: 1.02/1.04/1.05/1.14/1.04x.
* HELPED: masks and lists made in one loop: 1.04 to 1.12x.
* HELPED: one list of long names, member links inside the name loop: 1.05 to 1.15x.
* HELPED: templates and regular expressions written directly instead of through the constructors: 1.02 to 1.14x.
* HELPED: smaller `most` (34 instead of 112 bytes per token): up to 12 % for small files, because the arena then hands out warm memory.
* HELPED: string lengths compared afterwards, four at a time: 1.02 to 1.06x. No clearing of memory beforehand: 1.02 to 1.06x. A 64-byte row per kind of literal: 1 to 6 %.
  Alignment of the nodes: 1 to 2 %.
* HELPED: lists that hold byte offsets, fewer instructions in the name loop: 0.98/1.00/1.02/1.09/1.03x.
* CHOSEN: stretch length 512, the best of 64 to 1024 tokens.
* NO USE: all kinds of leaves four at a time: 5 to 15 % slower.
* NO USE: a separate loop per kind of literal: mixed results.
* NO USE: prefetching ahead of `bump`: worse everywhere in the leaf pass.
* NO USE: name loop in assembler or split in two: 0.94 to 1.02x.
* NO USE: exact count of the memory beforehand: costs more than it brings.
* NO USE: length comparison once per stretch, or literals before names: 0 to 1 % on normal files, 2 to 4 % worse minified.
* NO USE: `?.` handled separately, and looking ahead while listing.
* EXPERIMENT outside of my files: `threaded` with half the memory reserved for nodes. Mixed, see numbers.

## What is missing

* A strict timing of the final files is missing. Since 08:23 the host's memory has been slow, so for the final files only ratios within one run are reliable, not absolute
  numbers.
* Files above 600 KB gain least: the leaves 1.15x, the sum 1.26x; minified code 1.13x. With `all`, their nodes have left the near caches before the parser reads them;
  only `stretch` helps there.
* $S/unseen, $S/unseen_ts and $S/heldout were not looked at, as told.
* The last AddressSanitizer run with the final comments.rs had no whole TS or TSX files, only damaged pieces in these languages. Whole files ran with the previous version
  of comments.rs.
* `stretch` has run in my test program and in the automaton behind its feature `stretch`, in no other parser.
* One freedom the parser has to accept with `chunk` and `stretch`: in `f().b.c`, `c` starts at 0 like `b` if both are made before the parser gets there, but correctly if
  `b` was finished before the next stretch. The comment of `stretch` says so; the parsers checked cope with it.
* The automaton has its own comments.rs and gains nothing from mine.
* Programs of only a few tokens were not timed on their own; the smallest class (below 2 KB) has about 90 tokens per file.
* One TypeScript run of the real parsers (parsers2-ts) and one of the bench (bench-final2-ts) were accepted although the lexer took 1.5 to 2 times as long as usual. I
  repeated both and give the repeated ones.

## Remarks on shared code

* The original common/src/leaves.rs panics on a lone backtick and a lone `/`. Copying my file back fixes that. No parser looks at `tokens.diagnostics()` so far.
* If the shared comments.rs or leaves.rs change before the copy-back, those changes have to be carried over into my files: `sha256sum -c $S/ast/work-leaves/shared.sha256`
  shows it.
* `ast-bench --check --only leaves` checks only `all`, not `chunk` or `stretch`. My bench/src/bin/same.rs checks all three byte for byte and could be taken over.
* `ast-bench --programs` prints only the `--show` most frequent deviations, so a comparison of two versions with a small `--show` can miss rare ones.
* Ids written as raw bytes are read as `u32::MAX - id`; and TemplateElement and ExpressionStatement share the id (token, 3).
* Per file, `Input::new` costs about 143 cycles and `program` about 95, which counts for the many files below 2 KB.
* automaton/src/lib.rs contains a `#[path]` module that points into the scratchpad (feature `stretch`). It has to go before a commit.
* automaton and inplace-ordered refuse 40 JS files of swarm/tsx/corpus/src_js with both versions; for the automaton I sorted the causes: 24 at a decorator, 15 at a
  `using` declaration, 1 at `--(source )._refCount` (rxjs refCount.js).
* descent, descent-leaves and threaded refuse swarm/tsx/corpus/src/effect-4.2.2/src__reactivity__AtomRpc.ts (threaded at token 573, line 153) and accept one d.ts file
  that `oxc_parser` refuses.
* Generated programs: the same three accept a required parameter behind an optional one, `(a?,a)=>a` (about 636 of 23,808 TS programs), and refuse 13 of 29,632 JSX
  programs. The automaton refuses `@a class{}`, `const[await,]=()=>a` and `try{await.a}catch{}`.

## Advice

1. Copy the two files back and run a strict timing (PERF_STRICT=1) once the host's memory is fast again.
2. Parsers that go from front to back should call `stretch` with 256 or 512 tokens and a small `val` buffer that moves along. With a stand-in parser that was worth 1.3x
above 600 KB, where `all` gains least. The automaton is prepared for it; for `threaded` and `descent-leaves` it would be the next larger step on big files.
3. Reserve memory more tightly in the parsers. `threaded` reserves 256 bytes per token for nodes, and the densest program I could construct needs 112. With 128, JS files
up to 60 KB were 1.09 to 1.14x as fast, but in a disturbed run, and TS did not gain. Worth repeating on a quiet host.
4. Let the lexer note the number of tokens in front of each comment. Then `attach` no longer has to search for the token.
5. In the leaf pass itself little is left: the name loop takes about 28 cycles for four names with a floor of about 24, listing takes 71 cycles per 64 tokens, and very
small files pay for mispredicted loop ends. I would look for the next gains in the parsers and in the fixed cost per file.
