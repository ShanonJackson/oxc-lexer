#!/usr/bin/env -S python3 -I
"""Writes the values that no arm of `match w as u8` in ri.rs names into its last arm, so that the match has no default."""
import re, sys
p = sys.argv[1]
s = open(p).read()
c = {}
m = re.search(r'pub mod c \{(.*?)\n\}', s, re.S) or re.search(r'mod c \{(.*?)\n\}', s, re.S)
for n, v in re.findall(r'(\w+) = (\d+)', m.group(1)): c[n] = int(v)
a = s.index('                match w as u8 {'); z = s.index('REST!(x)' if 'REST!(x)' in s else '                    x => {\n                        let had = x >= E;', a)
used = set()
for arm in re.findall(r'^                    ((?:\w+ @ )?\(?(?:(?:c|e)::\w+(?: \| )?|MEMBER|0xFF)+\)?) =>', s[a:z], re.M):
    for q, n in re.findall(r'(c|e)::(\w+)', arm): used.add(c[n] | (128 if q == 'e' else 0))
    if 'MEMBER' in arm: used.add(0x7E)
    if '0xFF' in arm: used.add(255)
rest = [x for x in range(256) if x not in used]
lines, cur = [], ''
for x in rest:
    t = f'{x} | '
    if len(cur) + len(t) > 120: lines.append(cur.rstrip()); cur = ''
    cur += t
lines.append(cur.rstrip(' |'))
new = '                    // All other values, listed so that the jump needs no check of the range.\n                    x @ (' + '\n                        '.join(lines) + ') => {\n                        let had = x >= E;'
s = re.sub(r'(                    // All other values, listed.*?\n)?                    x (?:@ \([^)]*\) )?=> \{\n                        let had = x >= E;', lambda _: new, s, count=1, flags=re.S)
open(p, 'w').write(s)
print(len(used), 'named', len(rest), 'listed')
