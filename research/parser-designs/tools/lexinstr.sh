#!/bin/bash
# lexinstr.sh <file>: the lexer's instructions per token by function (self).
S=/tmp/claude-0/s/869047970030/scratchpad; mkdir -p $S/t/cg; o=$S/t/cg/lex.$(basename $1).$$
n=$($S/tools/heavy valgrind --tool=callgrind --callgrind-out-file=$o $S/lab/target/release/lexonce $1 2>/dev/null | tail -1)
callgrind_annotate --auto=no --threshold=99 $o 2>/dev/null | python3 -I -c "
import sys,re
n=int('$n')*10
print('$(basename $1)', n//10, 'tokens')
rows=[]
for l in sys.stdin:
    m=re.match(r'\s*([\d,]+)\s*\(\s*[\d.]+%\)\s+(\S.*)',l)
    if m: rows.append((int(m.group(1).replace(',',''))/n, m.group(2)))
for v,f in rows[:22]: print(f'{v:7.2f}  {f[:150]}')
"
