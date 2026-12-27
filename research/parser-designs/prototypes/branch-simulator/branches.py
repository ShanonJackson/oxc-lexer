"""branches.py <binary> <out table> <out asm>: conditional and indirect branches, and every instruction's text by offset."""
import re, subprocess, sys
out = subprocess.run(['objdump', '-d', '-M', 'intel', '--no-show-raw-insn', sys.argv[1]], capture_output=True, text=True).stdout
rows = []
for l in out.splitlines():
    m = re.match(r'\s*([0-9a-f]+):\s+(.*)$', l)
    if m:
        rows.append((int(m[1], 16), m[2].split('#')[0].strip()))
with open(sys.argv[2], 'w') as t, open(sys.argv[3], 'w') as a:
    for (o, s), (n, _) in zip(rows, rows[1:] + [(0, '')]):
        op = s.split()[0] if s else ''
        a.write(f'{o:x}\t{s}\n')
        if op.startswith('j') and op != 'jmp':
            t.write(f'{o:x} {n:x} c\n')
        elif op in ('jmp', 'call', 'notrack') and re.search(r'\[|r[a-d]x|r\d+|r[sd]i|rbp', s):
            t.write(f'{o:x} {n:x} i\n')
