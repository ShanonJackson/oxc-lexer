# Five patches for `crates/oxc_lexer`

They make the lexer faster on code that is seen once, and its output stays the same. None of them is applied. From the root of the repository:

```bash
git apply --directory=crates/oxc_lexer research/parser-designs/lexer-patches/all.patch
```

`all.patch` is the five in one. Alone they have to go in in this order (4 needs a function from 3):

| patch | what it changes |
|---|---|
| `1-coalesce` | the masks of 64 blocks at a time without a branch, then only the blocks with something to do. Before, there was a branch for what each block holds |
| `2-prefetch` | asks for the source 4 KB ahead |
| `3-openers` | looks for quotes, slashes, `<!` and `-->` in 64 bytes instead of 32, so type arguments and comparisons no longer stop it |
| `4-block-comments` | looks only for `*/`; line breaks and `@license` afterwards |
| `5-type-lists` | the decision about `>` goes from token to token instead of from byte to byte |

Lexer alone, every file seen once, cycles per token. My own comparison of the whole, over 17,251 files in three builds with different code layouts, both lexers in one program and in turns:

| | JavaScript | minified | TypeScript | TSX | `.d.ts` |
|---|---|---|---|---|---|
| before | 29.1 | 18.9 | 36.0 | 40.9 | 45.1 |
| with `all.patch` | 26.5 | 16.4 | 31.0 | 37.8 | 39.1 |
| times as fast | 1.11 | 1.14 | 1.16 | 1.08 | 1.14 |

Both made the same tokens of every file, and `cargo test -p oxc_lexer` passes with the patches. Not measured: Zen 3, Arm, WebAssembly. Files under 1 KB get 2 to 5 % slower if they are lexed in a loop, and
gain or stay the same when they are seen once. `../reports/coldlex.md` has every patch on its own, and why the lexer costs what it costs.

`not-proposed/` holds four that did not pay or go further than they should.

Left alone, but worth a look: where the tokens around a run of `>` do not settle whether it closes type arguments, the lexer walks through the context,
from the nearest anchor or from the start of the file. That is rare (344 runs in 4,587 TypeScript files) and expensive, tens of thousands of instructions
each: 71 % of all the lexer does for `src/api/Page.ts` of `puppeteer-core` and 67 % for `src.ts/providers/provider.ts` of `ethers`. The same walk decides about a
`/` behind a `}`. Its budget (`LOCAL_WALK_BUDGET`) does what it is there for: the time stays linear, with at most about 0.3 ms on top, which 1.7 KB of
`{}/a/g;` already reach.
