# Third round: can the automaton win with `oxc_ast`?

> The repairs are in the code, and since then in the flat automaton `joined::pda`, too: it asks these questions only about files that it has refused at first, so that
> others do not pay for them.

## Summary

I could not refute it. With oxc_ast as the output, the automaton stays slower than both direct parsers, and the measurements show why. All pairs of numbers below are
plain | minified JavaScript, in cycles per token without the lexer.
In the last run on files up to 600 KB (r3-auto/final3-600k) the automaton took 46.4 | 42.3, the tail-calling parser 34.2 | 31.5 and the conventional parser 37.7 | 34.2.
Before changing anything I split the unchanged design into parts (r3-auto/parts2-600k). The automaton's passes take 11.3 | 10.1. Names, literals, comments and the list of
events take 13.9 | 13.0. One empty jump per event takes 9.0 | 8.7. Everything else in the steps takes 10.2 | 12.4. Together that is 44.4 | 44.3.
In the same run the complete tail-calling parser took 32.4 | 33.6. The automaton with steps that do nothing but jump, without writing a single inner node, took 34.2 |
31.9. Three more runs gave the same picture (39.97 | 32.55 against 43.86 | 31.95, 35.5 | 31.8 against 35.0 | 33.0, 40.0 | 33.4 against 42.3 | 33.3). So this kind of
builder has no time left in which to write its nodes.
Even an automaton that costs nothing would not win clearly. With the roles kept from an earlier round, the builder took 34.1 | 33.3 on files up to 600 KB and 41.5 | 35.0
on the usual sample, where the tail-calling parser took 43.9 | 32.0.
The reason is one jump per operator, bracket and keyword that is hard to guess. In the tail-calling parser that jump parses and builds at once. A builder behind an
automaton needs the same jumps and guesses about as many of them wrong. In simulated instructions per token, the steps that only build take 23.2 | 21.2 and those that
parse and build take 24.8 | 24.3. Knowing the grammar therefore saves 2 to 3 instructions, while the automaton costs 17 and the list of events 6 to 7.
I measured seven kinds of changes for speed. None helped by more than the noise of 2 to 3 %, several lost 3 to 12 %, and all are reverted, so the design is as fast as
before. One way is not refuted: a builder that needs no jump per event. To draw level it would have 7.3 | 10.4 cycles per token for all inner nodes in files up to 600 KB,
and my one attempt in that direction lost 5 to 7 %.
Late in the work I printed all kinds of differences instead of the five most frequent, and found valid programs that the automaton refuses and the README does not name.
The most relevant are a line ending in `a++` without a semicolon in front of a label or `default:`, a method called `case`, and `case 1, 2:`. I repaired these in the
reduced automaton. Of 49 new short programs the original got 37 wrong and the final version none. Some rarer gaps remain and are listed. No version showed another tree or
a crash.
The repair showed +2.9 | +0.5 % and +3.0 | +0.3 % in its two runs, with median ratios per round between .98 and 1.00. I cannot tell that from noise, but a small loss on
plain files is possible.
I also added a part `lanes+leaves+jumps`, shown with AST_PARTS=1, so that the floor can be measured again. The patch holds only this part and the repairs.

## Findings

* **automaton**, repaired. js: switch(a){case 1:b++\ndefault:c}   also: i++\nouter:for(;;)break outer   and   async\na:b (same with from, of, as)   and
  function*a(){yield\nb:c}. Valid programs refused. A label or `default` was not recognized if the line before it ends without a semicolon in `++`, `--`, `yield` or one
  of the names async, from, of, as; its colon was taken for that of a conditional. The `++` case is plausible in code without semicolons. Not in the README.
* **automaton**, repaired. js: a={case(b){return b}}   also: class a{case(){}}   class a{case=1}   and as a module: export{case}from'b'. Valid programs refused. `case` as
  the name of a method, getter or field, or in a list of exports, was counted as the start of a clause, so the brackets did not match. Not in the README.
* **automaton**, repaired. js: switch(a){case 1,2:b}   also: switch(a){case'b','c':d}. Valid programs refused. With a comma in the clause and a single token behind it,
  the colon was taken for that of a key in an object. The grammar and the builder already supported the comma. Repaired for clauses in which the `case` stands at most 32
  to 63 tokens before the colon; a conditional in front of the comma (`case b?c:d,e:f`) is still refused.
* **automaton**, repaired. js: {}from:a   also: function a(){}\nof:b. Valid programs refused. A label called `from` or `of` directly behind a closing brace was taken for
  the word of an export or a loop.
* **automaton**, repaired. js: a={async 1n(){}}. Valid program refused. An async method named by a bigint was not known.
* **automaton**, not repaired. js: for(;;){continue break\na}   also: for(;;){break continue\na}. An invalid program is accepted: the second word is taken for a label
  with that name. The original does the same. Probably a short change in `word` in lanes/src/auto.rs (a word that is `break` or `continue` itself is no label); found too
  late to repeat all checks.
* **automaton**, not repaired. js: x;async[a]   also: a,async[b]   and   x;async*a. Valid programs refused. A name `async` in front of `[` or `*` is taken for the
  modifier of a method when it stands at the start of the file or behind `;`, `,`, `{` or `}`. Not in the README.
* **automaton**, not repaired. js: class a extends b{c(){new super.d()}}. Valid program refused. `new` in front of `super` is missing in the grammar of the automaton. Not
  in the README.
* **automaton**, not repaired. js: a?. case   and   class a{case\nb}   and as modules: import{case as a}from'b'   import{break as a}from'b'   export{break as a}from'b'
  and   a,delete as\nb. Rare valid programs that are still refused: `case` behind `?.` with a blank between them, a field `case` that ends with the line, `break` and
  `case` renamed in lists of imports and exports, and `as` as a name behind a word of the language behind a comma.
* **automaton**, not repaired. js: ++[a].b   --'a'.b   ++function(){}.a   --null.a   class a extends import(b){}   class a extends new b{}. The README names only `++(a)`
  and a class that extends a class or a function. In fact `++` and `--` are refused in front of most things that are neither a name nor `this` (tested: brackets,
  literals, functions, new.target), and `extends` also refuses `import(b)`, `new b` and an async function. Only the wording is too narrow.
* **joined::pda (the flat-tree design the lanes come from)**, not repaired. Read research/parser-designs/joined/src/pda/auto.rs, line 544 and the classification around
  it; candidates to try: a++\nb:c   a={case(){}}   switch(a){case 1,2:b}. The same code stands there, so that design very probably has the same gaps. I only read it; I
  did not run or change it.

## Changes

* `ast/automaton/lanes/src/auto.rs`: Recognizes labels and `default` behind `++`, `--`, `yield` and the names async, from, of, as at the end of a line; `case` as a name;
  the colon of `case a, b:`; labels called from and of behind a brace; async methods named by a bigint. 37 of 49 new short programs that were wrong are now right. Speed
  against the original: +2.9 | +0.5 % (r3-auto/final3-600k) and +3.0 | +0.3 % (r3-auto/final3), median ratio per round .98 to 1.00: not to be told from noise, a small
  loss on plain files is possible.
* `ast/automaton/src/lib.rs, build.rs, marks.rs, tables.rs`: A further partial design `lanes+leaves+jumps`, shown only with AST_PARTS in the environment: the automaton,
  names and literals, comments, the list of events, and one jump per event to a step that does nothing. Lets anybody measure the floor again. The design itself is
  unchanged by it: -0.9 | -2.7 % (r3-auto/final-600k) and +1.0 | 0.0 % (r3-auto/final), which is noise.

## Checks

* **ast-bench --check on all JavaScript of t/fetched/js and corpus/{js,min,small}, final version.** 3,894 plain files (13,410,312 tokens) and 60 minified files (7,620,675
  tokens): the same tree in all, different 0, refuses more 0, accepts more 0
* **ast/cases.txt and generator/cases.txt, final version.** 51 and 20 not as they should be, as expected and as in the original
* **New short programs (work-auto/cases.new, 49) with automaton, threaded and descent.** 0 wrong in all three; the original automaton gets 37 wrong
* **Damaged pieces, seeds 9501 to 9510 and one --long run (seed 9511), all kinds of differences printed, final version.** 8,648,522 pieces, 1,205,029 of them valid: no
  other tree, no crash. The remaining refusals are words the design leaves out on purpose or gaps listed under findings. Accepted although invalid: duplicate exports,
  several default exports, a class member `constructor` that is no proper constructor, and `continue break`
* **Programs of the generator, final version: words, operators, bodies, long, and 23,751 programs written from the grammar.** 212,645 programs, 64,558 of them valid: no
  other tree, no crash. Refusals fell from 17,199 to 17,147 (grammar), from 2,603 to 2,584 (bodies) and from 1,907 to 1,905 (long) against the version that had only the
  repair of labels. These are sums, not a comparison program by program
* **Original code before the repair, damaged pieces, seeds 9101 to 9107, only the five most frequent kinds printed.** Refusals of known kinds only among those shown; this
  is why the gaps were not seen earlier
* **Experiments (parts, batches, register kernels, stretches): --check on parts of the corpora.** different 0. Two of my experiments crashed at first (comment marks on
  nodes that did not exist; a wrong order of allocation in the batches). Both were bugs of the experiments, and no number from those runs is used
* **Patch.** Applies to the original in a dry run; the final build shows no warnings; nothing of mine is left running

## Numbers

* **Final version, files up to 600 KB, cycles per token without the lexer, plain | minified: automaton, original automaton, tail-calling, conventional.** 46.36 | 42.29,
  45.06 | 42.07, 34.18 | 31.52, 37.65 | 34.21 (memory 1.27x slower than at best)  (`r3-auto/final3-600k`)
* **Final version, usual sample: automaton, original automaton, tail-calling, conventional.** 53.10 | 46.19, 51.56 | 46.04, 42.12 | 33.76, 45.29 | 34.93 (memory 1.30x)
  (`r3-auto/final3`)
* **Final version, the automaton's passes alone, files up to 600 KB (plain: up to 6 KB / 60 KB / 600 KB).** 11.74 (17.43 / 10.63 / 10.05) | 9.35  (`r3-auto/final3-lanes`)
* **Parts of the original, files up to 600 KB, each including the ones before: automaton alone; + names and literals, comments, list of events; + one empty jump per
  event; whole design; tail-calling parser.** 11.31 | 10.14; 25.19 | 23.17; 34.18 | 31.92; 44.41 | 44.33; 32.44 | 33.55  (`r3-auto/parts2-600k`)
* **The same parts, usual sample.** 12.41 | 10.35; 29.78 | 24.61; 39.97 | 32.55; 53.06 | 42.95; 43.86 | 31.95  (`r3-auto/parts2`)
* **Whole builder with an automaton that costs nothing (roles kept from the first round), files up to 600 KB; tail-calling parser in the same run.** 34.13 | 33.34; 32.44
  | 33.55  (`r3-auto/parts2-600k`)
* **The same, usual sample.** 41.50 | 34.95; 43.86 | 31.95  (`r3-auto/parts2`)
* **Automaton alone, by size of file, plain up to 6 KB / 60 KB / 600 KB | minified up to 60 KB / 600 KB.** 17.32 / 10.09 / 9.53 | 10.08 / 10.12  (`r3-auto/parts2-600k`)
* **Steps that only jump (`lanes+leaves+jumps`) against the complete tail-calling parser, files up to 600 KB.** 35.52 | 31.78 against 34.97 | 32.97 (memory 1.69x)
  (`r3-auto/final-600k`)
* **The same, usual sample.** 40.04 | 33.35 against 42.26 | 33.28  (`r3-auto/final`)
* **Left for all inner nodes if no jump per event were needed, to draw level with the tail-calling parser (tail-calling minus everything up to the list of events).** 7.3
  | 10.4 (files up to 600 KB); 14.1 | 7.3 (usual sample)  (`computed from r3-auto/parts2-600k and r3-auto/parts2`)
* **Instructions per token: automaton design (passes; names and literals; list of events and refill; comments; steps) against tail-calling (names and literals; steps; its
  lookahead lane; comments).** 69.1 | 66.2 (17.4 | 17.2; 19.3 | 21.0; 6.2 | 6.9; 3.0 | 0; 23.2 | 21.2) against 48.3 | 45.6 (18.2 | 18.8; 24.8 | 24.3; 2.6 | 2.4; 2.6 | 0)
  (`callgrind, one pass over about 300,000 plain | 216,576 minified tokens; zeroing of new buffers left out`)
* **Wrong guesses per token, small / large model of the predictor: automaton design, tail-calling parser.** .392 / .328 | .267 / .232 against .339 / .284 | .227 / .189
  (`simulated branch predictor, not measured (no hardware counters)`)
* **Jumps to the next event in the automaton's steps per token, and wrong guesses among them (small / large model), plain; the same if the steps do nothing.** .543 with
  .225 / .196 wrong; .572 with .256 / .200 wrong  (`simulated branch predictor`)
* **Cache lines of the automaton's table (3.1 MB) that serve 90 % of its reads.** 173 | 206; 134 | 159 with the best order of columns I found  (`counted on the corpora,
  not timed`)

## What was tried

* All percentages are against the original design, plain | minified; plus means slower. Noise between equal code was up to about 3 %.
* Fused steps for frequent pairs of events, together with prefetching only in large programs: -0.2 | -0.6 % (r3-auto/v1-600k), -0.1 | -0.8 % (r3-auto/v1). Indirect jumps
  fell from .547 to .438 per token, but wrong guesses did not (.392 to .400 simulated). Reverted.
* Prefetching only in large programs, alone: +0.5 | -0.9 % (r3-auto/v1-600k), -0.1 | -0.8 % (r3-auto/v1). Reverted.
* Calls with up to two simple arguments, `a[b]` and members behind them written kind by kind in batches, without a jump for each: +5.1 | +6.8 % (r3-auto/b0-600k), +6.9 |
  +4.8 % (r3-auto/b0). Simulated, wrong indirect jumps fell from .226 to .191, but wrong conditional ones rose from .164 to .202, and the batches cost 10 instructions per
  token more. Reverted.
* Automaton for one or two streams with the state in a register instead of memory, three thresholds: +6.8, +5.3, +5.8 % on files up to 6 KB (r3-auto/s1-6k); up to 600 KB
  +3.2, +2.7, +2.2 % plain and -0.1, -2.1, +0.5 % minified (r3-auto/s1-600k). Reverted.
* The same with a branch at closing brackets, two variants: +3.7, +2.9 % up to 6 KB (r3-auto/s4-6k); +2.7, +0.1 % | +0.3, +0.3 % up to 600 KB (r3-auto/s4-600k). Reverted.
* More streams for small files (lower thresholds), two variants: -1.0, 0.0 % up to 6 KB (r3-auto/thr-6k); -1.8, +0.6 % | -0.4, +0.4 % up to 600 KB (r3-auto/thr-600k).
  Noise.
* The automaton in stretches of 33,280 / 8,192 / 2,048 tokens just ahead of the builder: +3.9 / +4.4 / +11.3 % | -0.8 / +2.9 / +8.9 % (r3-auto/turns); +8.7 / +8.7 / +12.5
  % | +2.0 / +1.7 / +8.8 % (r3-auto/turns-600k, where small files include some overhead of the experiment). The probable reason is that both push each other's tables and
  data out of the cache; I did not prove that.
* Prefetching the 48 or 96 most used cache lines of the automaton's table for small programs: -2.2 / +1.1 % up to 6 KB (r3-auto/pre-6k); +0.8 / +1.4 % | -2.2 / -0.1 % up
  to 600 KB (r3-auto/pre-600k). Noise.
* Only estimated, not measured: a better order of the table's columns (saves about a quarter of the lines but needs one more instruction per token; I expect at most 1 %);
  constants per operator level (binary operators are 2.9 % of the tokens and take 1.5 instructions per token in all); ends of nodes written at once instead of by a list
  and a sweep, and dropping `key` or `split` (about 1 % or less each).

## What is missing

* The next step's address from a pair of roles was not built as such; I infer from the fused steps and the earlier joined events that it would not help.
* A mix of automaton and tail-calling steps was not built. My reason: the lookahead that an automaton could take over is only 2.4 to 3.5 % of the tail-calling parser's
  time.
* A builder without a jump per event is not refuted. I tried it for calls, index expressions and members only.
* The final version did not run under an address sanitizer. I checked by reading that the new code stays inside the padded arrays.
* New refusals caused by the repair were looked for by kinds and sums, not program by program.
* The gaps marked as not repaired, and the same gaps in `joined`, which I neither ran nor changed.
* All timings come from one machine (Cascade Lake) without hardware counters, and in many runs the memory was 1.1 to 1.7 times slower than at its best. Wrong guesses are
  simulated.
* No consumer that reads only a few of the automaton's results was measured, nor several small files on one tape with oxc_ast.

## Advice

For the write-up: say that the automaton loses with oxc_ast because the builder needs the same hard-to-guess jump per operator, bracket and keyword that a tail-calling
parser uses to parse. The clearest evidence is that the automaton with steps that do nothing costs about as much as the complete tail-calling parser, in four runs. Call
it a floor for builders with one jump per event, not for all builders.
For V8 work: the automaton alone takes about 10 to 12 cycles per token, and 17 to 21 in plain files up to 6 KB. It may pay where a consumer reads only few tokens, such as
function boundaries or declarations. That is an expectation; I did not measure such a consumer.
Take the change in lanes/src/auto.rs for its correctness, not for speed. If even a possible loss of 1 to 3 % on plain files matters, compare it once more on quiet memory.
The new part under AST_PARTS is optional.
Try the short programs in cases.new on `joined::pda` before claiming that it accepts all JavaScript. Add the unrepaired gaps to the README's list of what the automaton
refuses, and widen its wording on `++(a)` and `extends`.
When fuzzing, use `--show 100000`: with the default of five kinds these gaps stayed hidden behind the known refusals of yield, let, static and await.
The variants for repeating the experiments are complete crates in $S/ast/r3/work-auto/ws/v.
