#!/usr/bin/env -S python3 -I
"""codesize.py <binary> <module>...: machine code and tables of a parser, from the symbol table"""
import subprocess, sys, re, collections
out = subprocess.run(['nm', '-C', '-S', sys.argv[1]], capture_output=True, text=True).stdout
rows = []
for l in out.splitlines():
    m = re.match(r'^([0-9a-f]+) ([0-9a-f]+) (\w) (.*)$', l)
    if m: rows.append((int(m[2], 16), m[3], m[4]))
for mod in sys.argv[2:]:
    pat = re.compile(r'(^|[^\w])%s::' % mod)
    code = [(s, n) for s, k, n in rows if k in 'tT' and pat.search(n)]
    data = [(s, n) for s, k, n in rows if k in 'rRdDbB' and pat.search(n)]
    print(f'{mod}: code {sum(s for s, _ in code)} bytes in {len(code)} functions; tables {sum(s for s, _ in data)} bytes in {len(data)}')
    for s, n in sorted(code, reverse=True)[:6]: print('    ', s, n[:100])
    for s, n in sorted(data, reverse=True)[:4]: print('     data', s, n[:100])
