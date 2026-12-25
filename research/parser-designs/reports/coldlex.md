# coldlex: where the lexer's cycles go when every file is seen once

Status: working notes, updated as I go. All times are core cycles per token from accepted `perf` runs (host 1.03-1.05) unless a line
says otherwise. "cold" = every file once per round, as `project` does it. "loop" = the file is lexed 4-40 times right before.

## 1. The numbers are right (out/confirm1.txt, out/modes1.txt)

`project`, lexer line: x 31.6, js 29.1, TS src 32.1, tsx 34.8, .d.ts 47.8 (one run each). My own harness `w/bench/src/bin/cold.rs`
(no parser in between): x 26.3, src 35.5, dts 53.5.

By state of the machine (same run, cycles per token):

| corpus | bytes/token | cold | source in cache first (`mem`) | source copied first (`copy`) | source flushed | lexed once before (`run`) | loop |
|---|---|---|---|---|---|---|---|
| x (JS) | 4.97 | 26.3 | 23.7 | 24.9 | 28.0 | 22.4 | 25.8* |
| src (TS) | 7.57 | 35.5 | 31.7 | 31.7 | 38.0 | 25.8 | 22.2 |
| dts | 12.06 | 53.5 | 49.9 | 50.5 | 63.7 | 42.5 | 37.3 |

(* x is dominated by files over 512 KB; for those the loop is no faster than the cold pass.)

By file size, x, cold -> loop: under 1 KB 50 -> 29, 1-2 KB 35 -> 21, 2-4 KB 30 -> 19, 4-8 KB 31 -> 20, 8-16 KB 28 -> 17,
16-32 KB 27 -> 17, 32-64 KB 23 -> 15, 64-128 KB 19 -> 13, 128-512 KB 24 -> 21, 0.5-2 MB 23 -> 25, over 2 MB 31 -> 32.
So the owner's 15 is a mid-sized JavaScript file in a loop.

## 2. By stage (out/stages1.txt; clock read with fences between stages, which costs about 2 cycles per token)

cold / loop:

| stage | x | src | dts |
|---|---|---|---|
| classify | 7.6 / 3.3 | 6.3 / 4.6 | 9.2 / 7.6 |
| misc_pre | 0.6 / 0.5 | 0.9 / 0.6 | 1.0 / 0.7 |
| carve | 7.0 / 6.1 | 9.4 / 4.8 | 13.1 / 7.8 |
| coalesce | 5.5 / 5.3 | 10.0 / 7.5 | 18.8 / 14.5 |
| compress | 3.9 / 3.7 | 5.2 / 4.6 | 7.1 / 5.8 |
| lanes_post | 3.3 / 3.1 | 1.2 / 0.7 | 0.8 / 0.5 |
| begin+misc_post+finish | 0.6 / 0.4 | 0.8 / 0.7 | 1.2 / 1.0 |

## 3. Instructions per token (callgrind, out/cg1.txt): x 81.8, src 98.9, dts 149.7

Block work, the same for every 64 bytes of source: classify 159 instructions a block, coalesce 130-180, compress 80-130.
With 5.0 / 7.6 / 12.1 bytes per token (comments!) that is 37 / 49 / 70 instructions per token. dts also spends about 30 on deciding what `>>` is.

## 4. Mispredicted branches

Modelled (Valgrind tool bpsim of the rdmax agent, out/bp1.txt), per 100 tokens: x 15.7, src 30.0, dts 44.1.

Counted with the stopwatch (operand of the branch held back by 48 cycles against the same instructions off the path, mode `mem`,
Latin square over the files, out/watch2.txt; noise 0.5-1 per 100 tokens), x / src / dts per 100 tokens:

| branch | x | src | dts |
|---|---|---|---|
| carve: is there an opener in these 32 bytes (`find`) | 2.7 | 5.1 | 6.8 |
| carve: which opener is it (`match c`) | 1.2 | 2.1 | 2.2 |
| carve: does the token end in the bitmap word it starts in (`clear_range`) | 0.7 | 1.1 | 0.9 |
| carve: is the closing quote in these 32 bytes | 0.6 | 0.4 | 0.1 |
| carve: is the end of the block comment in these 32 bytes | 0.0 | 0.8 | 2.1 |
| carve: is there an `@` in these 32 bytes of the comment | 0.0 | 0.7 | 2.3 |
| coalesce: has this block anything to do | 1.1 | 1.6 | 2.5 |
| coalesce: has this block digit runs | 1.4 | 0.5 | 0.5 |
| coalesce: operator run of 2 or 3 | 1.0 | 0.8 | 0.0 |
| compress: is this block empty | 0.5 | 1.0 | 6.1 |
| lanes_post: another value in these 64 kinds | 1.3 | 0.9 | 1.1 |

## 5. What the carve stops at (counters, `w/cnt`, `w/bench/src/bin/count.rs`)

Stops per 100 tokens x 5.7, src 6.3, dts 10.0. 36% / 23% / 40% of them are angle brackets, which begin something only as `<!--` and
`-->`. The next stop is less than 32 bytes away in 65% / 47% / 46% of the cases and 32-63 in 12% / 24% / 32%: one step of 32 bytes is
a coin toss in TypeScript.

## 6. Patches, each alone (out/each.txt)

Ratio of cycles per token to the unmodified lexer, cold, median over 4 random orders of the functions in the binary (the linker's
`--shuffle-sections`), lowest and highest order in brackets. One order alone proves nothing: identical code moves by 2%.

| patch | x | src | tsx | dts |
|---|---|---|---|---|
| p1 coalesce: masks of 64 blocks at once, only busy blocks looked at | .956 (.945-.980) | .962 (.947-.968) | .962 (.954-.965) | .953 (.943-.964) |
| p2 compress: only blocks with tokens, only whole groups of 8 | 1.008 (.996-1.014) | 1.006 (.993-1.014) | 1.012 (.997-1.025) | .983 (.971-1.002) |
| p3 prefetch 0 bytes ahead (control) | 1.000 (.984-1.017) | 1.008 (.993-1.013) | 1.003 (.991-1.008) | .997 (.963-1.012) |
| p3 prefetch 2048 ahead | .965 (.955-.976) | 1.007 (.982-1.040) | 1.010 (1.004-1.021) | 1.013 (.962-1.022) |
| p3 prefetch 4096 ahead | .956 (.934-.969) | 1.002 (.960-1.024) | .998 (.989-1.004) | 1.002 (.953-1.012) |
| p4 carve: 64 bytes a step, no stop at `<` and `>` | .980 (.972-1.011) | .972 (.958-.981) | .979 (.974-.984) | .959 (.941-.964) |
| p5 `>` runs: from token to token instead of byte to byte | .998 (.988-1.007) | .992 (.980-.999) | .995 (.984-.998) | .968 (.965-.970) |
| p8 block comments: 64 bytes a step, only the end is looked for | .998 (.990-1.003) | .982 (.980-.993) | .986 (.981-.992) | .980 (.966-.988) |

p2 is dropped: it removes the mispredictions it is meant to remove (dts 4.0 per 100 tokens) and pays for them elsewhere.

## 7. Large files: whole-file passes

18 files of x over 1 MB hold half of its tokens. Whole 26.9 cycles per token; the same text cut into pieces, each lexed as a file of
its own: 1 MB 25.5-28.0, 500 KB 25.7-26.3, 250 KB 24.7-25.1, 125 KB 23.3-23.5, 60 KB 22.9-25.8 (out/chunks.txt, two passes). That is the
upper bound for running all passes over a window of the file at a time: 13% on such files, about 6% on x, nothing elsewhere. It
would be a redesign (type lists look ahead without a limit), so it was not tried.

## 8. Line breaks: a bit per token from the lexer

Parser side (labnl/, `nl`; v5 and v5 with a lane in the same binary, 4-5 function orders, out/nl.txt; the lane is copied into a warm
buffer before the clock starts, as if the lexer had just written it; roles and links identical on 12,832 files):

| | x | src | tsx | dts |
|---|---|---|---|---|
| v5 | 9.6 | 18.1 | 17.5 | 21.6 |
| saved with a bit per token | 0.75 (0.61-0.76; 1.43 in a slow phase) | 0.99 (0.72-1.12) | 0.49 (0.34-0.69) | 0.73 (0.68-1.66) |
| saved if 32 classes are settled at once | 0.57 | 1.19 | 0.55 | 0.62 |

Lexer side (w/nl; newline mask and trivia mask in classify, carry chain and `pext` per 64 bytes; checked against the source on all
corpora and 2.1 million mutated pieces; 5 function orders, out/nlcost.txt):

| | x | src | tsx | dts |
|---|---|---|---|---|
| lexer | 27.0 | 31.3 | 33.9 | 48.2 |
| with the lane | ratio 1.018 | 1.045 | 1.042 | 1.043 |
| cost, cycles per token | 0.49 | 1.4 | 1.4 | 2.1 |
| instructions per token | +4.1 | +5.7 | | +8.2 |

So: +0.2 cycles per token won on JavaScript, 0.4 lost on src, 0.9 on tsx, 1.4 on .d.ts. Not worth a lane. Reason: the lexer pays per 64
bytes of source, comments included, while the parser asks for few tokens.

