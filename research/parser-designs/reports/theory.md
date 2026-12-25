# theory: what is known, which bounds hold, and which design nobody had tried

Units: core cycles per token of the parse stage ("c/t") unless said otherwise. x, js, min = corpus/x (3,776 files, 16.48 M tokens, each file
once per round), corpus/js, corpus/min. "Nx" = times as fast as `rd` in the same binary and run, median of the per-round ratios, in brackets
the 10% and 90% points. Every timing comes from an accepted `tools/perf` run; estimates and models are called that.

## 1. Answer in short

1. In theory nothing about this problem needs sequential work: languages whose brackets are known from the token alone are in NC1. In practice
   every fast design meets the same five costs: classes 0.3-0.7, depths 0.2, roles 1.0-1.8, ends 0.2-0.3, far brackets 0.3-0.6. The floor of
   the design below is about 3.7-3.9 c/t if everything lies in the first-level cache (model), an ideal AVX2 program would need about 2-2.5
   (estimate), the memory traffic alone 0.1. `rd` needs 19.4-20.2.
2. A table automaton is bound by the number of its steps, not by their latency: 8 interleaved streams already hide that. So only two things
   help: fewer steps per token, and less work around the steps. Speculation, run-ahead helpers and bigger steps by dictionary do not.
3. The most different design, an automaton that steps over whole windows of tokens found by hash, is built, correct, and slower: 1.45x where its
   single-step twin has 1.98x in the same run. Even a perfect dictionary would lose.
4. What works: (a) an operand and the punctuation behind it are one step (0.63 steps per token), (b) the lexer numbers its kinds so that the
   number is the table column, (c) several files stand on one tape, (d) the list of far closers is left to whoever needs one.

| parser, all validated, trees equal to rd's on 111 M tokens | x | js | min |
|---|---|---|---|
| rd | 19.82 | 20.13 | 23.13 |
| pda (vpa agent's automaton, one step per token) | 7.84 (2.54x) | 7.32 (2.78x) | 7.24 (3.21x) |
| **jk** = (a)+(b), every lane; nothing else is given | **7.28 (2.74x, 2.69-2.89)** | 6.86 (2.93x) | 6.64 (3.49x) |
| **jn** = (a)+(b)+(d) | **6.43 (3.06x, 3.03-3.14)** | 6.19 (3.26x) | 5.88 (3.97x) |
| **jk+** = jk, files grouped to tapes of 32,768 tokens | **6.62 (2.95x, 2.93-3.00)** | - | - |
| **jn+** = jn, files grouped | **6.00 (3.26x, 3.23-3.38)** | - | - |

   On files up to 100 KB (98% of the files, 13% of the tokens) grouping changes jk from 8.86 (2.20x) to 6.28 (3.13x).
   Not included: a fallback to rd for what the table refuses (section 5), and the renumbering, which a lexer would do in its own tables.
5. The parser is no longer the problem: with the lexer x takes 50.1 (rd), 37.6 (jk), 36.7 (jn), 30.3 (a parser that costs nothing).

## 2. Literature

I looked for the idea, the numbers, and whether it carries over to a tape with about 27 bracket events per 100 tokens and heavy local ambiguity.
"One core" matters: most published gains are on many cores or on a GPU.

### Theory
* Visibly pushdown languages, nested words (Alur, Madhusudan: https://www.cis.upenn.edu/~alur/nw.html , https://www.cis.upenn.edu/%7Ealur/Stoc04.pdf).
  The token says push, pop or neither, so the depth of every token is known without parsing. *Carries over completely*: it is what lets eight
  streams and SIMD passes work on one file. JavaScript's tokens decide it but for a few (`:`, `case`, template pieces), which the class pass settles.
* Such languages are in NC1 (Dymond 1988: https://www.bohrium.com/paper-details/input-driven-languages-are-in-log-n-depth/812676184029528064-2721 ,
  survey https://research.cs.queensu.ca/home/ksalomaa/julk/p47-okhotin.pdf). So no lower bound on time follows from sequence. *Carries over as a statement only.*
* Valiant's algorithm in parallel (Bernardy, Claessen: https://research.chalmers.se/en/publication/187201 , https://research.chalmers.se/en/publication/231831):
  conquer step O(log^3 n), later O(log^2 n) with many processors; I found no timings in the abstracts. *Does not carry over*: the work per token is a
  matrix product over all nonterminals; one core has to do all of it.

### Many cores and GPUs
* Co-dfns (Hsu: https://scholarworks.iu.edu/dspace/items/3ab772c9-92c9-4f59-bd95-40aff99e8c7a/full , https://aplwiki.com/wiki/Co-dfns): trees as depth and
  parent vectors, passes as array operations. *The representation carries over* (depth lane, prefix sums); the speed is claimed against its own kind.
* Voetter 2021, Pareas (https://theses.liacs.nl/pdf/2020-2021-VoetterRobin.pdf , https://dl.acm.org/doi/10.1145/3528416.3530249): 183 MB of source on an RTX 3090: lexing
  24.7 ms, parsing 57.9, tree 24.7. The same code on one CPU thread: 3,689, 9,870 and 7,874 ms, several hundred cycles per byte in all. *Does not
  carry over to one core*: the LLP grammar needs lists of rules per window and several sorts and scans per token.
* PAPAGENO, operator precedence parsing from any point (https://github.com/PAPAGENO-devels/papageno/blob/master/README.md ,
  https://re.public.polimi.it/bitstream/11311/797721/1/full-submitted.pdf): as fast as Bison on one core, near-linear on several.
  *The property carries over* (precedence between neighbours decides locally); "ends" as next smaller value of depth*16+level is the same idea in SIMD.
* Parallel pushdown transducers: Ogden 2013 (https://spiral.imperial.ac.uk/entities/publication/9b0177bc-f1cd-424b-9784-cff67891613d) 2.5 GB/s on 64 cores; GAP
  2017 (https://static.aminer.org/pdf/20170130/pdfs/ppopp/dxck2yh8ep5ak6sbsbfuhgnc9flwgqyr.pdf) asks the grammar which states are possible at a cut: 9.2 -> 1.4 start states per chunk.
  *Carries over, and better*: here the state at a cut can be computed exactly, so not even 1.4.

### SIMD on one core
* simdjson (https://arxiv.org/pdf/1902.08318): 2-3 GB/s. Stage 2, the part that is a parser, costs 19F + 8.7S + 0.31B cycles, 8.7 per structural character
  of a grammar with a handful of states. On-Demand (https://arxiv.org/abs/2312.17149): 70% faster than the DOM by not building it.
  *Stage 1 carries over to lexers, stage 2 does not help*: at 7 c/t we already spend less per token than simdjson per structural character.
  The lesson of On-Demand (leave out what few consumers need) is `jn`.
* Mison (https://www.microsoft.com/en-us/research/publication/mison-fast-json-parser-data-analytics/), JSONSki (https://par.nsf.gov/servlets/purl/10323318 : 12.3x JPStream, 4.8x simdjson,
  one thread): skip more than 95% of the text because the query does not want it. *Does not carry over*: every token of a program is wanted.
* Parabix (https://www2.cs.sfu.ca/~cameron/parabix-study-preprint.pdf): 2-7x over Expat and Xerces; icXML, a complete XML parser
  (https://balisage.net/Proceedings/vol10/html/Cameron01/BalisageVol10-Cameron01.html): 1.3-1.8x on one core. *Carries over for passes that are and/or/shift*; the bitplane agent built it: same speed as the automaton.
* Data-parallel automata (Mytkowicz: https://www.microsoft.com/en-us/research/publication/data-parallel-finite-state-machines/): run all states at once with byte shuffles;
  up to 3x on one core, needs at most 16 states alive. *Does not carry over*: 2,115 states, 506 of them occur, and a stack.
* Hyperscan (https://www.usenix.org/conference/nsdi19/presentation/wang-xiang): the same restriction to small automata.

### Automata and compiled parsers
* LR tables compiled to code: Pennello 1986 6-10x over a table interpreter (https://typeset.io/papers/very-fast-lr-parsing-1beb2idi2w); mule 1995 2.5-6.5x over yacc and bison
  (https://cs.arizona.edu/sites/default/files/TR95-09.pdf), about 59 cycles per token on an Alpha; Menhir's new code back-end up to 20% over its old one
  (https://discuss.ocaml.org/t/ann-new-release-of-menhir-20211230/9077). A comp.compilers discussion notes that caches have shrunk the gain
  (https://groups.google.com/g/comp.compilers/c/ySEWVHo27GA). *Does not carry over*: a jump per token is what recursive descent already pays for in mispredictions.
* langcc 2022 (https://arxiv.org/pdf/2209.08383): a generated LR parser for full Go 1.17.8 needs 15.24 s where Go's own hand-written parser needs 18.28 s, **1.2x**, and
  4.3x against CPython's. *The only published win over recursive descent for a real language on one core that I found.* It compares C++ with a pool
  allocator against Go with garbage collection, so it says little about the method.
* LL(1) against LR(1) in one framework, 22 grammars (June 2026, https://arxiv.org/abs/2606.08465): LL(1) 10-20% faster.
* flap 2023 (https://arxiv.org/abs/2304.05276): lexer and parser fused at compile time, 2-6x over ocamlyacc, JSON at 1.36 GB/s; small grammars. *Fusing carries over in one point*:
  the lexer should write what the parser's table wants. That is worth 0.5 c/t here (section 5).
* Visibly pushdown derivatives (https://arxiv.org/pdf/2109.04258): 3.7x over ANTLR on JSON, 4.8x on XML, slower than the JavaScript engines' JSON parsers.
* Table and tail-call parsers for Protobuf: upb more than 2 GB/s (https://inks.tedunangst.com/l/4868), hyperpb (https://mcyoung.xyz/2025/07/16/hyperpb). *Tail calls carry over*: the rdmax agent got 1.75x from them.
* Practice went the other way: Go left yacc in 2015, 18% less parse time (https://lab.nexedi.com/kirr/go/-/commit/b569b87ca1f6905ed38cafc2bae6e26f4ec416b7); Ruby's Prism 43.6 against 17.0 MB/s
  (https://hn.jakechampion.name/reader/https://eregon.me/blog/2024/10/27/benchmarking-ruby-parsers.html); GCC (https://gcc.gnu.org/ml/gcc/2005-03/msg00744.html);
  tree-sitter-rust says it is 2-3x slower than rustc's parser (https://docs.rs/crate/tree-sitter-rust/0.23.1/source/README.md).

### Trees
* Flat arrays: Zig (https://github.com/ziglang/zig/pull/7920) 22% less time, 26% fewer cycles; Sampson (https://www.cs.cornell.edu/~asampson/blog/flattening.html) 2.4x, 1.5x of it without freeing; Carbon's postorder
  vector and state stack (https://docs.carbon-lang.dev/toolchain/docs/parse.html), no numbers; Cranelift's 32-bit handles into vectors (https://docs.rs/cranelift-entity), no numbers.
  *Carries over*: the tape goes one step further, a node is a token and needs no address at all.
* Red-green trees: Roslyn (https://ericlippert.com/2012/06/08/red-green-trees/), rowan (https://docs.rs/rowan/0.5.5/src/rowan/green.rs.html), rust-analyzer: sharing equal subtrees saves 17% of memory,
  remembering red nodes more than doubles it (https://fuchsia.googlesource.com/third_party/github.com/rust-lang/rust-analyzer/+/HEAD/docs/dev/syntax.md). Built for editing. *Does not carry over*: a hash lookup per node.
* Lazy: V8's preparser (https://v8.dev/blog/preparser) still has to find declarations; no numbers in the text. Here the ends are cheap enough to leave out only the far ones.

**Conclusion.** Apart from langcc's 1.2x under unequal conditions I found no published parser of a real programming language that beats a good
hand-written one on one core. The large factors are for data formats, against table interpreters, or on many cores.

## 3. How much is there to know, and what does it cost

### Information (my `src/bin/entropy.rs`; trained on 4.54 M tokens, tested on 0.59 M of other files)
Given the whole token sequence the tree holds 0 bits. What counts is how far one has to look:

| known | role, bits per token | likeliest role wrong | the same for opening brackets |
|---|---|---|---|
| nothing | 4.53 | 83.8% | 12.2% |
| kind | .896 | 24.5% | 6.5% |
| kind and the token in front | .343 | 11.0% | 3.0% |
| kind and the token behind | .687 | 20.5% | 5.8% |
| two in front, one behind | .135 | 4.0% | .94% |
| the same, role of the frame, role of the bracket just closed | .036 | .63% | .36% |
| kind and state of the automaton | .018 | .30% | .10% |

Distance to the end of what a token opens (up to 12): 3.07 bits blind, 2.35 by kind, 1.11 with three tokens on each side: ends need a search,
not a window. The next token's kind has 1.78 bits even if the state is known, so a step that takes in 8 bits could in theory cover four tokens.

What follows: (1) windows decide 96% of the roles, the frame most of the rest; (2) the token in front leaves half the doubt that the token
behind leaves, so parsing backwards is the harder direction; (3) one state per open frame is nearly all there is to know.

### Price of each kind of dependency (AVX2, measured in passes of these parsers or by other agents, c/t)
| dependency | cheapest way | cost | sequential? |
|---|---|---|---|
| neighbour | shifted load | 0.01-0.02 each (estimate); classes of 128 kinds .45, about .05 if kinds are numbered for it | no |
| depth | prefix sum of bytes | .19-.25 | no, one carry per 32 |
| frame (role of the opener) | a state per depth in memory | part of the step | by frame only |
| | one addition per level and bit | .4-.5 (estimate) | no |
| own bracket or lower level within 8 entries | 8 compares of depth*16+level | .24-.27 | no |
| far bracket (70 per 1000 tokens) | stack or scan, 8 cycles each | .56-.66 | per level |
| role | one table step | 1.65-1.84 measured, 1.03 in L1 (model) | in theory no |
| starting a stream in the middle of a file | replay of the enclosing frames | about 1,350 cycles (24 steps, 17 looks at 32 entries), .5-.6 | - |

### Model of the loops on both machines (llvm-mca, everything in the first-level cache, `mca/`)
| loop, c/t on x | Sapphire Rapids | Zen 3 | measured here |
|---|---|---|---|
| classify | .48 | .36 | .63-.76 |
| squeeze and depths | .45 | .43 | .57-.65 |
| automaton, 8 streams | 1.03 | 1.47 | 1.65-1.84 |
| split into lanes | .23 | .22 | .52-.71 (with marks) |
| ends | .19 | .15 | .24-.27 |
| sum | 2.4 | 2.6 | 3.6-4.2 |

Zen 3 should need about as many cycles as this machine. Its loop is bound by memory operations (5.5 per entry, three per cycle), ours by the
front end. If depth and column shared one 16-bit lane, the model says 2.34 -> 2.01 cycles per entry on Zen 3 and 1.63 -> 1.77 here. I cannot measure Zen 3.

### Bounds and where everybody stands (x)
| | c/t | basis |
|---|---|---|
| read 1 byte, write 3.6 bytes per token, one 32-byte store per cycle | 0.1-0.15 | arithmetic |
| ideal AVX2 program: classes .3, depth .2, roles .8, ends .2, far .3, packing .2 | 2-2.5 | estimate from operation counts |
| floor of the joined automaton: loops above 2.4, settle .25, cuts .3-.5, far .5, looks .2 (without far closers 3.2-3.4) | 3.7-3.9 | model |
| jn+, jk+ | 6.0, 6.6 | measured |
| jn, jk, pda | 6.4, 7.3, 7.5-7.8 | measured |
| skeleton v7 (not validated), v3 (not validated) | 7.9, 11.0-11.5 | other reports |
| tail-call recursive descent of the rdmax agent | 10.3-11.8 | its report |
| rd with every misprediction free (7-8.7 cycles of its 20) | about 11.5 | estimate from its report |
| rd | 19.4-20.2 | measured |

Other formats with the same information: a postorder array has to move 11% operators behind their right side, about +.5-.8 (estimate); a pointer
tree like oxc's is 37.6 bytes per token, at least 1.2-2.4 c/t of stores alone and 36-38 measured (consume agent); roles and depth only
would be about 1.2 cheaper than jk (sum of the passes that fall away) and leave the search for ends to every consumer.

## 4. Designs that are neither recursive descent nor the skeleton, best first

Cost model used: T = classes + e * (step + split + ends) + far + cuts + marks, with e = entries per token.

| # | design | evidence | result |
|---|---|---|---|
| 1 | several files on one tape, an end-of-file token between them (first measured by the vpa agent for pda) | measured | files up to 100 KB: jk 8.86 -> 6.28, pda 9.7 -> 6.5; whole x -.2 to -.4; nothing for big files |
| 2 | joined entries: operand + punctuation is one step, e = .63 | measured | step -30% per token, but joining and squeezing eat it: 1-7% faster alone (`jp`) |
| 3 | the lexer numbers kinds as table columns | measured | classes 1.16 -> .65; with 2: 1.08x pda on x (`jk`) |
| 4 | leave out far closers | measured | -.65 to -.85 (`jn`, `jm`); who needs one scans the depth lane |
| 5 | the lexer hands out a bit per token for line breaks | measured | parser -.4 to -.8 (`jl`), lexer +.49 on x and +1.4 on TypeScript (coldlex agent): not worth it |
| 6 | streams begin where files begin: no cuts at all | estimate | about -.3 for tiny files, below 1% on x |
| 7 | chains `.name` belong to the entry behind them | steps counted | e .631 -> .567 (js .644 -> .575, min .628 -> .545); saves .26, costs about .15 in classes: 2%, not built |
| 8 | states that use the same columns side by side in the table | lines counted | 99% of the steps in 449 instead of 652 cache lines; needs 16-bit columns; at most .1-.2: not built, perhaps for Zen 3 |
| 9 | roles and depth only, consumers find ends | estimate | about 5.4 c/t in groups; moves the cost |
| 10 | no tree: consumer pulls states from the automaton | estimate | gains .3-2 for exactly one consumer, loses with two |
| 11 | rounds by nesting level, innermost frames first, SIMD | estimate | 4.5-5.5 before validation; 84% of the brackets have at most one level inside, but the rest needs many short rounds |
| 12 | guess openers from windows (.94% wrong), spread frames by addition, repeat until stable | estimate | 5.9-6.4, plus validation: no better than 3 |
| 13 | role logic as bit circuits | guess | 1.3 c/t per 1,000 gates; number of gates unknown |
| 14 | one long stretch per stream, worked off in small slices (`jq`) | measured | 7.43 against 7.31: no gain |
| 15 | word automaton: windows by hash x state | measured | 14.59 against 10.70 in one run: loses |

Ruled out without building: speculation checked by the same table (two lookups for one, and the lookups are the bound); shuffles as automaton
(16 states); gathers (3 per 8 tokens, 1.9 c/t); a helper that runs ahead (x86 cannot be told where a jump will go, and at best rd would reach
11.5); parsing backwards (table in section 3).

## 5. Prototypes

Workspace 1 (lab copy): this folder. Workspace 2 (copy of the vpa agent's `v2f`): `m/`.

### Word automaton (`src/wordy.rs`, parser `w4`): the pick that differs most. Clean negative.
Cut the tape at places on which every state agrees, look the word up by a hash of up to 8 kinds, step once per (word, state).
Correct: x (5.2 M words) and js+min, 0 differ. `project x`: rd 19.77, w4 12.19 (1.63x, 1.60-1.65); another run rd 21.27, v4 10.70 (1.98x), w4 14.59 (1.45x).
Kernel on js: single steps 2.71; words with 1/2/4/6 streams 5.14/3.94/3.74/3.98; with a dictionary that knows 99.94% of the words 4.44/3.30/3.17/3.21.
Why: a word step is about 35 instructions for 3.2-3.6 tokens, a single step 8; the pairs that make up 99% of the steps grow from 1,169 to
13,000; 5% of the words are unknown and cost 60 cycles. It would have to cost less than 8.7 cycles per word and costs 12.

### Joined tape (`m/src/jp`, `m/src/jl`; `jk`, `jn`, `jl`, `jm` are the same code with switches)
The table is made from pda's by taking two steps at once: 2,115 states, 2,377 joined, 2,116 after merging, 232 columns. Tape: 5 bytes per entry
(role, operand, depth, key, span), a bit per token, a count per 64.

Final code, one binary per line, validated, all lanes unless said:

| run | rd | pda | jp | jk | jn | jl* | jm* | lexer |
|---|---|---|---|---|---|---|---|---|
| x, 9 rounds | 19.41 | 7.54 (2.61x) | 7.38 (2.64x) | | | 6.39 (3.05x) | 5.67 (3.43x) | 26.6 |
| x, 7 rounds | 19.82 | 7.84 (2.54x) | | 7.28 (2.74x) | 6.43 (3.06x) | | | 30.3 |
| x, 7 rounds, slow phase | 22.55 | 9.29 (2.46x) | | 8.48 (2.67x) | 7.84 (2.90x) | | | 33.3 |
| js, 15 | 20.03 | 7.25 (2.75x) | 7.18 (2.78x) | | | 5.90 (3.41x) | 5.15 (3.89x) | 27.5 |
| js, 15 | 20.13 | 7.32 (2.78x) | 7.24 (2.76x) | 6.86 (2.93x) | 6.19 (3.26x) | 6.04 (3.35x) | | 27.8 |
| min, 25 | 23.17 | 7.44 (3.13x) | 6.97 (3.32x) | | | 6.12 (3.80x) | 5.36 (4.26x) | 14.8 |
| min, 25 | 23.13 | 7.24 (3.21x) | 6.83 (3.40x) | 6.64 (3.49x) | 5.88 (3.97x) | 6.03 (3.82x) | | 14.8 |

(*) line-break bits are given from outside the clock. A lexer pays about .49 c/t for them on x (coldlex), so jl is really 6.9 and jm 6.2.

Passes of jk (js): classify .71, settle 1.00, squeeze .64, cut .61, automaton 1.81, split .52, ends .24, far .63, looks .24, words .04.

Groups (`group`; tapes put together outside the clock, as an appending lexer would leave them):

| files | rd | pda | jk | jl* | jm* | pda+ | jk+ | jn+ | jl+* | jm+* |
|---|---|---|---|---|---|---|---|---|---|---|
| all of x | 19.55 | | | | | 7.14 (2.75x) | 6.62 (2.95x) | 6.00 (3.26x) | | |
| all of x | 19.62 | 7.50 | | 6.31 | 5.66 | 7.28 (2.78x) | | | 6.05 (3.24x) | 5.36 (3.71x) |
| up to 100 KB | 19.55 | 9.71 (2.02x) | 8.86 (2.20x) | | | 6.50 (3.01x) | 6.28 (3.13x) | 5.59 (3.50x) | 5.88 (3.33x) | |
| up to 100 KB | 19.40 | 9.53 (2.04x) | | 8.43 | 7.59 | 6.52 (2.98x) | | | 5.87 (3.30x) | 5.24 (3.76x) |

By size, file by file, before the last fixes: up to 6,000 bytes rd 19.70, pda 13.74 (1.42x), jl 12.04 (1.63x); 6-30 KB 19.35, 8.55, 7.63 (2.57x); 30-100 KB 21.16,
6.69, 5.50 (3.83x); from 100 KB 19.01, 7.17, 5.82 (3.32x). 86% of the files are of the first sort and hold 4% of the tokens.
If each file is parsed twice and the second time counts: rd 18.43, pda 6.85, jl 5.46, jm 4.85; so about 1 c/t of the parser is cold memory and branches.

### Correctness
* `cmp`, every role and every link against rd: x, js, min, small (3,954 files, 21.0 M tokens) jp, jq, jk, jn, jl, jm: 0 differ, 0 refused. Held-out packages (32,753 files, 90.05 M
  tokens): pda, jp, jk, jn, jl, jm 0 differ, 4 refused (below), none accepts what rd refuses (two files, a template and a deliberate syntax error).
* Groups of files, every role and link: x (156 groups) and the held-out files that everybody accepts (31,171 files, 89.8 M tokens, 1,435 groups) for jk+, jn+, jl+, jm+, pda+:
  0 tokens differ, 0 groups refused.
* Mutated files: 24,000 mutants for jk (seed 31, and seed 32 without semicolons): same verdicts as pda, 8,641 trees equal, none different, never accepts what rd refuses,
  refuses 35 that rd accepts. Groups of up to 5 mutants (45,000 mutants, 17,900 groups, jk, jn, jl, jm): a group is accepted exactly if all its files are; 3,275 groups with equal
  trees, none different.
* AddressSanitizer: small and js, 5,000 mutants, 3,252 small files in groups: nothing found.
* 300 generated programs nested 60 to 200 deep: 59 equal, 241 refused (limit 119), none different.
* Refused although valid: `++(a.b)`, `case a, 46:` (both gaps in pda's grammar, 4 files of the held-out corpus), some uses of contextual words as names, nesting from 120 on. A real parser needs a fallback for these.
* Bugs the held-out corpus and the fuzzer found on the way, all fixed: ends one token off in front of `}` without semicolon (jp); the end of a class field in front of `get [x]` without
  semicolon (jp, jl); a label behind a template or regular expression without semicolon, and as second token of a file on a shared tape (jl).

## 6. What is not proven
* Renumbering the kinds is free for a lexer: argued (a bijection in its tables), not built. The numbers of `jk` rest on it. In `project` the renumbered lane is made outside the clock.
* The group numbers need a lexer that appends files to one tape; that lexer does not exist.
* Zen 3 numbers are a model of loops in the first-level cache.
* `jn` leaves the search for far closers (3.5% of the tokens are such brackets) to consumers. I did not measure consumers with it.
* JavaScript only. The lead's own try of joined entries on the TypeScript table (lab6) gained nothing; it had no renumbered kinds.
* Accepted runs differ by up to 5% in the ratio (jk 2.67x and 2.74x on x).

## 7. Reproduce
```
S=/tmp/claude-0/s/869047970030/scratchpad; cd $S/swarm/theory/m
$S/tools/heavy cargo build --release --bin group --bin cmp --bin fuzz --bin project
ONLY=rd,pda,jk,jn,jl,jm $S/tools/heavy target/release/cmp $S/corpus/x
TAG=theory ROUNDS=7 ONLY=rd,pda,jk,jn $S/tools/perf target/release/project $S/corpus/x
TAG=theory CHECK=0 ROUNDS=7 ONLY=rd,pda+,jk+,jn+ $S/tools/perf target/release/group $S/corpus/x     # MAX_BYTES=100000 for the small ones
SEED=31 $S/tools/heavy target/release/fuzz jk 12000 $S/corpus/small      # GROUP=1 for groups, STRIP=1 without semicolons
$S/tools/heavy target/release/chains $S/corpus/x                          # design 7
$S/tools/heavy cargo build --release --features count --target-dir target-count --bin jlines   # design 8
cd ../mca && python3 -I loops.py ../m/target/release/project <symbol>     # models of compiled loops
```
Word automaton: `cd $S/swarm/theory`, `src/bin/{dict,wstat,wsteps}.rs`, dictionary `dict.bin`. Entropies: `src/bin/entropy.rs`, output `entropy.js.txt`.

## 8. Wrong or missing in shared material
* BRIEF: "about 12 of 19.5 cycles are mispredictions". The rdmax agent counts 7-8.7.
* NOTES: "723 states x 80 classes" is an old table; it is 2,115 states now.
* pda's grammar, and every table made from it, refuses `++(a)`, `--(a.b)` and `case a, b:`, all valid; the lab's v4 refuses the last one too (`m/cases/gaps/`).
* The "dictionary of statement shapes" of the brief was weak because it cut at `; { }` and mixed the state into the key; with better cuts 4,096 words cover 98.5% of the
  words of unseen code. It loses all the same.
* `tools/perf` accepts runs with another process at a third of a core (other=0.316); their ratios spread from 2.25 to 2.92. Look at the spread.

## 9. Disclosures
* The dictionary of the word automaton was trained on heldout/x and on `$S/unseen/x`, before BRIEF2 put the latter off limits. Nothing else here touched it, and that design lost.
* This folder was at 3.0 GB for a while; it is below 2 GB again.
* `cases/reduce.py` held the `heavy` lock for about four minutes once.
