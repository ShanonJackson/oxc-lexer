#!/usr/bin/env -S python3 -I
"""mca.py <disassembly from disfn.py> <from> <to> [per]: llvm-mca over one loop, for this machine's model and Zen 3."""
import subprocess, sys, re
f, a, z = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
per = float(sys.argv[4]) if len(sys.argv) > 4 else 1
body = []
for l in open(f):
    p = l.rstrip('\n').split(None, 2)
    if a <= int(p[0]) <= z:
        t = p[2]
        t = re.sub(r'#.*', '', t).strip()
        if re.match(r'j\w+ ', t): t = t.split()[0] + ' .Lx' if not t.startswith('jmp') else 'nop'
        t = re.sub(r'\[rip\+0x[0-9a-f]+\]', '[rip+64]', t)
        body.append(t)
asm = '.intel_syntax noprefix\n.Lx:\n' + '\n'.join(body) + '\n'
for cpu in ('sapphirerapids', 'znver3'):
    r = subprocess.run(['llvm-mca-18', '-mtriple=x86_64', '-mcpu=' + cpu, '-iterations=200'], input=asm, capture_output=True, text=True)
    m = re.search(r'Total Cycles:\s+(\d+)\nTotal uOps:\s+(\d+)', r.stdout)
    b = re.search(r'Block RThroughput:\s+([\d.]+)', r.stdout)
    if not m: print(r.stderr[:500]); continue
    print(f'{cpu:16} cycles/iteration {int(m.group(1))/200:7.1f}  ({int(m.group(1))/200/per:5.2f} per token)  uops {int(m.group(2))/200:6.1f}  block throughput {b.group(1)}')
