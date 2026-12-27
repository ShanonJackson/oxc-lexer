#!/usr/bin/env -S python3 -I
"""disfn.py <binary> <mangled substring> <out>: disassembly of the longest function whose name matches; loops listed."""
import subprocess, sys, re
b, name, out = sys.argv[1:4]
d = subprocess.run(['objdump', '-d', '--no-show-raw-insn', '-M', 'intel', b], capture_output=True, text=True).stdout
best = []
for f in d.split('\n\n'):
    h = f.split('\n', 1)[0]
    if name in h and len(f.split('\n')) > len(best): best = f.split('\n')
ins = []
for l in best[1:]:
    m = re.match(r'^ *([0-9a-f]+):\t(.*)$', l)
    if m: ins.append((int(m.group(1), 16), re.sub(r'\s*<_R\S*>', '', m.group(2))))
at = {a: i for i, (a, _) in enumerate(ins)}
with open(out, 'w') as f:
    for i, (a, t) in enumerate(ins): f.write(f'{i:5} {a:x}  {t}\n')
print(best[0], len(ins), 'instructions')
for i, (a, t) in enumerate(ins):
    m = re.match(r'^j\w+\s+([0-9a-f]+)', t)
    if m and int(m.group(1), 16) in at and at[int(m.group(1), 16)] <= i:
        print(f'  loop {at[int(m.group(1), 16)]}..{i}  {i - at[int(m.group(1), 16)] + 1} instructions')
