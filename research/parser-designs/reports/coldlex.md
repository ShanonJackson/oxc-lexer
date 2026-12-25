# coldlex: where the lexer's cycles go when every file is seen once

All times are core cycles per token from accepted `perf` runs. "Once" means every file once per round, as `project` does it. "Loop"
means the file was lexed 4 to 40 times right before. x and js are JavaScript, min is minified, src/tsx/dts are the TypeScript corpora.
Where a value has a range, the binary was linked several times with its functions in random order (`--shuffle-sections`), the value
is the median of the layouts and the range the lowest and highest of them. One layout proves little: identical code moves by 2%.

## 1. Short answer

1. The numbers are right. 28-32 on x, 32-36 on src, 34-35 on tsx, 48-53 on .d.ts. "About 15" is a mid-sized JavaScript file in a loop.
2. Loops hide two things: the branch predictor learns the file by heart, and the source is in the cache. Everything else costs
   the same in a loop.
3. The largest part is not hidden at all: the lexer goes over every 64 bytes of source several times, comments included. x has 5 bytes
   per token, src 7.6, .d.ts 12.
4. Five small patches (`patches/`, 466 lines added, 168 removed) make the lexer 6-15% faster on code seen once, with identical output.
   In loops they win or change nothing, except for files under 1 KB, which lose 1-5% there.
5. A bit per token for line breaks is not worth it: it costs the lexer more than it saves `v5` on TypeScript, and wins 0.2 cycles on JavaScript.

(Being rewritten: the numbers of the patches are measured again with the final source, see out/new.sha256.)
